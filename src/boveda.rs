//! El archivo del Baúl: todo va cifrado con una clave que sale de la clave maestra (Argon2id + XChaCha20-Poly1305).
//!
//! `TLUBAUL1` · memoria, vueltas y carriles de Argon2 (u32 cada uno) · sal (16) · nonce (24) · fichas cifradas.
//! Todo lo que va antes del nonce se autentica junto con las fichas: si alguien lo cambia, no abre.
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use zeroize::{Zeroize, Zeroizing};

/// Texto que se borra de la memoria al soltarlo.
pub type Secreto = Zeroizing<String>;

const MARCA: &[u8; 8] = b"TLUBAUL1";
const CAB: usize = 8 + 12 + 16;
const NONCE: usize = 24;
/// Lo que cuesta probar cada clave: memoria en KiB, vueltas y carriles (RFC 9106, segunda recomendación).
type Costo = (u32, u32, u32);
const COSTO: Costo = (64 * 1024, 3, 4);
/// Un archivo manipulado no puede pedir más que esto.
const TOPE: Costo = (1024 * 1024, 20, 16);
/// Mínimo de caracteres de la clave maestra.
pub const MINIMO: usize = 10;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Tipo { Cuenta, Llave }

/// Una cuenta (sitio, usuario y contraseña) o una API key (variable y llave).
#[derive(Clone, Serialize, Deserialize)]
pub struct Ficha {
    pub tipo: Tipo,
    /// Lo único que verán los agentes.
    pub nombre: String,
    /// El sitio donde sirve la contraseña, o la variable con la que se entrega la llave.
    pub lugar: String,
    pub usuario: Secreto,
    pub secreto: Secreto,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Fallo { Clave, Danado, Cambio, Existe, Disco, Memoria }
impl Fallo {
    pub fn texto(self) -> &'static str {
        match self {
            Fallo::Clave => "Clave incorrecta",
            Fallo::Danado => "El archivo del Baúl está dañado",
            Fallo::Cambio => "El Baúl cambió desde otra ventana. Ciérralo y vuelve a abrirlo",
            Fallo::Existe => "Ya hay un Baúl creado",
            Fallo::Disco => "No se pudo leer o guardar el Baúl",
            Fallo::Memoria => "No hay memoria suficiente para abrirlo",
        }
    }
}

/// Una API key y el único sitio al que se puede mandar.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Vinculo { pub ficha: String, pub proveedor: String, pub direccion: String }

/// El Baúl abierto. Al soltarlo se borran la clave y las fichas.
pub struct Boveda {
    ruta: PathBuf,
    llave: Zeroizing<[u8; 32]>,
    cabecera: [u8; CAB],
    pub fichas: Vec<Ficha>,
    /// El navegador que aprobaste para escribir contraseñas. Va aquí dentro para que nadie más lo pueda cambiar.
    navegador: Option<String>,
    /// La API key que elegiste para pulir el dictado, y adónde puede ir. Está aquí por lo mismo.
    pulir: Option<Vinculo>,
    /// El archivo tal como lo dejamos, para no pisar lo que guarde otra ventana.
    visto: Option<Vec<u8>>,
}
/// Lo que va cifrado. Los primeros archivos solo traían la lista de fichas.
#[derive(Deserialize)]
struct Dentro { fichas: Vec<Ficha>, navegador: Option<String>, pulir: Option<Vinculo> }
#[derive(Serialize)]
struct Guarda<'a> { fichas: &'a [Ficha], navegador: &'a Option<String>, pulir: &'a Option<Vinculo> }
// Sin esto, un `{:?}` descuidado podría enseñar las claves.
impl std::fmt::Debug for Boveda { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("Boveda(…)") } }

pub fn ruta() -> PathBuf { crate::config::dir_datos().join("baul.tlu") }

fn cabecera(c: Costo) -> Result<[u8; CAB], Fallo> {
    let mut b = [0u8; CAB];
    b[..8].copy_from_slice(MARCA);
    for (i, n) in [c.0, c.1, c.2].into_iter().enumerate() { b[8 + i * 4..12 + i * 4].copy_from_slice(&n.to_le_bytes()); }
    crate::sistema::bytes_al_azar(&mut b[20..]).map_err(|_| Fallo::Disco)?;
    Ok(b)
}
fn derivar(clave: &str, cab: &[u8; CAB]) -> Result<Zeroizing<[u8; 32]>, Fallo> {
    let n = |i: usize| u32::from_le_bytes(cab[8 + i * 4..12 + i * 4].try_into().unwrap());
    let (m, t, p) = (n(0), n(1), n(2));
    if &cab[..8] != MARCA || m > TOPE.0 || t > TOPE.1 || p > TOPE.2 { return Err(Fallo::Danado); }
    let a = Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::new(m, t, p, Some(32)).map_err(|_| Fallo::Danado)?);
    let mut k = Zeroizing::new([0u8; 32]);
    a.hash_password_into(clave.as_bytes(), &cab[20..], &mut *k).map_err(|e| if e == argon2::Error::OutOfMemory { Fallo::Memoria } else { Fallo::Danado })?;
    Ok(k)
}
/// Solo «no existe» cuenta como vacío: un error de lectura no debe terminar en un Baúl nuevo encima.
fn leer(r: &Path) -> Result<Option<Vec<u8>>, Fallo> {
    match std::fs::read(r) { Ok(b) => Ok(Some(b)), Err(e) if e.kind() == ErrorKind::NotFound => Ok(None), Err(_) => Err(Fallo::Disco) }
}

impl Boveda {
    pub fn crear(ruta: &Path, clave: &str) -> Result<Boveda, Fallo> { Self::crear_con(ruta, clave, COSTO) }
    fn crear_con(ruta: &Path, clave: &str, c: Costo) -> Result<Boveda, Fallo> {
        if leer(ruta)?.is_some() { return Err(Fallo::Existe); }
        let cabecera = cabecera(c)?;
        let mut b = Boveda { ruta: ruta.into(), llave: derivar(clave, &cabecera)?, cabecera, fichas: vec![], navegador: None, pulir: None, visto: None };
        b.guardar()?;
        Ok(b)
    }
    pub fn abrir(ruta: &Path, clave: &str) -> Result<Boveda, Fallo> {
        let b = leer(ruta)?.ok_or(Fallo::Disco)?;
        if b.len() < CAB + NONCE + 16 { return Err(Fallo::Danado); }
        let cabecera: [u8; CAB] = b[..CAB].try_into().unwrap();
        let llave = derivar(clave, &cabecera)?;
        let nonce = XNonce::try_from(&b[CAB..CAB + NONCE]).map_err(|_| Fallo::Danado)?;
        let c = XChaCha20Poly1305::new_from_slice(&*llave).map_err(|_| Fallo::Danado)?;
        // Una clave equivocada y un archivo tocado se ven igual desde aquí: ninguno autentica.
        let claro = Zeroizing::new(c.decrypt(&nonce, Payload { msg: &b[CAB + NONCE..], aad: &cabecera }).map_err(|_| Fallo::Clave)?);
        let (fichas, navegador, pulir) = if claro.first() == Some(&b'[') { (serde_json::from_slice(&claro).map_err(|_| Fallo::Danado)?, None, None) }
            else { let d: Dentro = serde_json::from_slice(&claro).map_err(|_| Fallo::Danado)?; (d.fichas, d.navegador, d.pulir) };
        Ok(Boveda { ruta: ruta.into(), llave, cabecera, fichas, navegador, pulir, visto: Some(b) })
    }
    /// Pasa todo a una clave maestra nueva, con otra sal.
    pub fn cambiar_clave(&mut self, nueva: &str) -> Result<(), Fallo> { self.cambiar_con(nueva, COSTO) }
    fn cambiar_con(&mut self, nueva: &str, c: Costo) -> Result<(), Fallo> {
        let cab = cabecera(c)?;
        let antes = (std::mem::replace(&mut self.llave, derivar(nueva, &cab)?), std::mem::replace(&mut self.cabecera, cab));
        let r = self.guardar();
        if r.is_err() { (self.llave, self.cabecera) = antes; }
        r
    }
    /// Cambia las fichas y guarda; si no se pudo guardar, las deja como estaban.
    pub fn editar(&mut self, f: impl FnOnce(&mut Vec<Ficha>)) -> Result<(), Fallo> {
        let antes = (self.fichas.clone(), self.pulir.clone());
        f(&mut self.fichas);
        // Otra llave que se guarde luego con ese nombre no hereda el permiso.
        if self.pulir.as_ref().is_some_and(|v| self.llave(&v.ficha).is_none()) { self.pulir = None; }
        let r = self.guardar();
        if r.is_err() { (self.fichas, self.pulir) = antes; }
        r
    }
    pub fn navegador(&self) -> Option<&str> { self.navegador.as_deref() }
    pub fn aprobar_navegador(&mut self, n: &str) -> Result<(), Fallo> {
        let antes = self.navegador.replace(n.into());
        let r = self.guardar();
        if r.is_err() { self.navegador = antes; }
        r
    }
    fn llave(&self, ficha: &str) -> Option<&Secreto> { self.fichas.iter().find(|f| f.tipo == Tipo::Llave && f.nombre == ficha).map(|f| &f.secreto) }
    /// Deja que esa llave se use para pulir el dictado, solo en ese sitio.
    pub fn ligar(&mut self, v: Vinculo) -> Result<(), Fallo> {
        let antes = self.pulir.replace(v);
        let r = self.guardar();
        if r.is_err() { self.pulir = antes; }
        r
    }
    /// La llave, si es justo la que elegiste para ese sitio.
    pub fn ligada(&self, v: &Vinculo) -> Option<&Secreto> { self.llave(&v.ficha).filter(|_| self.pulir.as_ref() == Some(v)) }
    fn guardar(&mut self) -> Result<(), Fallo> {
        if leer(&self.ruta)? != self.visto { return Err(Fallo::Cambio); }
        // Con sitio de sobra desde el principio, el búfer no se muda dejando copias sin borrar.
        let n: usize = self.fichas.iter().map(|f| 6 * (f.nombre.len() + f.lugar.len() + f.usuario.len() + f.secreto.len()) + 100).sum();
        let mut claro = Zeroizing::new(Vec::with_capacity(n + 6 * (self.navegador.as_ref().map_or(0, |n| n.len()) + self.pulir.as_ref().map_or(0, |v| v.ficha.len() + v.proveedor.len() + v.direccion.len())) + 160));
        serde_json::to_writer(&mut *claro, &Guarda { fichas: &self.fichas, navegador: &self.navegador, pulir: &self.pulir }).map_err(|_| Fallo::Disco)?;
        // Un nonce nuevo cada vez que se guarda.
        let mut nonce = [0u8; NONCE];
        crate::sistema::bytes_al_azar(&mut nonce).map_err(|_| Fallo::Disco)?;
        let c = XChaCha20Poly1305::new_from_slice(&*self.llave).map_err(|_| Fallo::Disco)?;
        let cifrado = c.encrypt(&XNonce::from(nonce), Payload { msg: &claro, aad: &self.cabecera }).map_err(|_| Fallo::Disco)?;
        let todo = [&self.cabecera[..], &nonce, &cifrado].concat();
        escribir(&self.ruta, &todo).map_err(|_| Fallo::Disco)?;
        self.visto = Some(todo);
        Ok(())
    }
}
/// Escribe al lado y cambia de nombre: un corte de luz deja el archivo viejo o el nuevo, nunca uno a medias.
fn escribir(r: &Path, b: &[u8]) -> std::io::Result<()> {
    if let Some(d) = r.parent() { std::fs::create_dir_all(d)?; }
    let t = r.with_extension(format!("tmp{}", std::process::id()));
    let x = (|| {
        let _ = std::fs::remove_file(&t);
        let mut f = crate::sistema::privado(std::fs::OpenOptions::new().write(true).create_new(true)).open(&t)?;
        f.write_all(b)?;
        f.sync_all()?;
        std::fs::rename(&t, r)
    })();
    if x.is_err() { let _ = std::fs::remove_file(&t); }
    x
}

/// Añade texto sin dejar copias viejas en la memoria: si no cabe, se muda y se borra lo anterior.
pub fn sumar(s: &mut Secreto, t: &str) {
    if s.len() + t.len() > s.capacity() {
        let mut n = Zeroizing::new(String::with_capacity(((s.len() + t.len()) * 2).max(128)));
        n.push_str(s);
        *s = n;
    }
    s.push_str(t);
}

/// Contraseña al azar, con cada carácter igual de probable.
pub fn inventar(n: usize) -> std::io::Result<Secreto> {
    const L: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789-_.!@#%+=?";
    let justo = 256 - 256 % L.len();
    let mut s = Zeroizing::new(String::with_capacity(n));
    let mut b = [0u8; 64];
    while s.len() < n {
        crate::sistema::bytes_al_azar(&mut b)?;
        for x in b.iter().filter(|x| (**x as usize) < justo) { if s.len() < n { s.push(L[*x as usize % L.len()] as char); } }
    }
    b.zeroize();
    Ok(s)
}

/// Deja un nombre en minúsculas y sin espacios, para poder pedirlo: «Lata Admin» → «lata-admin».
pub fn nombre_corto(s: &str) -> String {
    let mut r = String::new();
    for c in s.trim().to_lowercase().chars() { if c.is_alphanumeric() || matches!(c, '.' | '_') { r.push(c); } else if !r.is_empty() && !r.ends_with('-') { r.push('-'); } }
    r.trim_end_matches('-').into()
}
/// Solo el servidor: «https://www.lata.com/entrar» → «www.lata.com». `None` si no parece un sitio.
pub fn servidor(s: &str) -> Option<String> {
    let s = s.trim().to_lowercase();
    let r = s.split_once("://").map_or(s.as_str(), |x| x.1);
    let r = r.split(['/', '?', '#']).next()?;
    let (h, puerto) = r.split_once(':').map_or((r, None), |(h, p)| (h, Some(p)));
    let bien = (h == "localhost" || h.contains('.')) && h.split('.').all(|p| !p.is_empty() && !p.starts_with('-') && p.chars().all(|c| c.is_alphanumeric() || c == '-'));
    (bien && puerto.is_none_or(|p| p.parse::<u16>().is_ok_and(|p| p > 0))).then(|| r.to_string())
}
/// Nombre de variable: «groq» → «GROQ_API_KEY». `None` si no sirve.
pub fn variable(s: &str, nombre: &str) -> Option<String> {
    let v = if s.trim().is_empty() { format!("{}_API_KEY", nombre.to_uppercase().replace(['-', '.'], "_")) } else { s.trim().to_string() };
    (v.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).then_some(v)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    /// Barato, para que las pruebas no tarden.
    const POCO: Costo = (64, 1, 1);
    struct Carpeta(PathBuf);
    impl Carpeta { fn nueva() -> Self { let d = std::env::temp_dir().join(format!("tlu-baul-{}", crate::sistema::azar().unwrap())); std::fs::create_dir(&d).unwrap(); Carpeta(d) } fn ruta(&self) -> PathBuf { self.0.join("baul.tlu") } }
    impl Drop for Carpeta { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    fn ficha(n: &str) -> Ficha { Ficha { tipo: Tipo::Cuenta, nombre: n.into(), lugar: "ejemplo.com".into(), usuario: Zeroizing::new("ana@ejemplo.com".into()), secreto: Zeroizing::new("contraseña \"rara\" 🔑".into()) } }

    #[test]
    fn guarda_y_abre() {
        let d = Carpeta::nueva();
        let mut b = Boveda::crear_con(&d.ruta(), "la maestra", POCO).unwrap();
        b.editar(|f| f.push(ficha("lata-admin"))).unwrap();
        let a = Boveda::abrir(&d.ruta(), "la maestra").unwrap();
        assert_eq!((a.fichas.len(), a.fichas[0].nombre.as_str(), a.fichas[0].secreto.as_str()), (1, "lata-admin", "contraseña \"rara\" 🔑"));
        assert_eq!(Boveda::abrir(&d.ruta(), "la maestrá").unwrap_err(), Fallo::Clave);
        assert_eq!(Boveda::abrir(&d.ruta(), "").unwrap_err(), Fallo::Clave);
    }
    #[test]
    fn el_archivo_no_ensena_nada() {
        let d = Carpeta::nueva();
        let mut b = Boveda::crear_con(&d.ruta(), "la maestra", POCO).unwrap();
        b.editar(|f| f.push(ficha("lata-admin"))).unwrap();
        let uno = std::fs::read(d.ruta()).unwrap();
        for s in ["lata-admin", "ejemplo", "ana@", "contrase", "la maestra", "Cuenta"] { assert!(memchr::memmem::find(&uno, s.as_bytes()).is_none(), "se lee {s}"); }
        // Guardar lo mismo da otro archivo: el nonce no se repite.
        b.editar(|_| ()).unwrap();
        assert_ne!(uno[CAB..], std::fs::read(d.ruta()).unwrap()[CAB..]);
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(d.ruta()).unwrap().permissions()) & 0o777, 0o600);
        assert_eq!(std::fs::read_dir(&d.0).unwrap().count(), 1, "quedó un archivo temporal");
        assert_eq!(format!("{b:?}"), "Boveda(…)");
    }
    #[test]
    fn un_byte_cambiado_no_abre() {
        let d = Carpeta::nueva();
        Boveda::crear_con(&d.ruta(), "la maestra", POCO).unwrap().editar(|f| f.push(ficha("x"))).unwrap();
        let bien = std::fs::read(d.ruta()).unwrap();
        // Los costos se saltan aquí: un número enorme se comprueba abajo.
        for i in (0..8).chain(20..bien.len()) {
            let mut b = bien.clone();
            b[i] ^= 1;
            std::fs::write(d.ruta(), &b).unwrap();
            assert!(Boveda::abrir(&d.ruta(), "la maestra").is_err(), "abrió con el byte {i} cambiado");
        }
        for n in 0..bien.len() { std::fs::write(d.ruta(), &bien[..n]).unwrap(); assert!(Boveda::abrir(&d.ruta(), "la maestra").is_err(), "abrió cortado en {n}"); }
        for i in [8, 12, 16] { let mut b = bien.clone(); b[i..i + 4].fill(255); std::fs::write(d.ruta(), &b).unwrap(); assert_eq!(Boveda::abrir(&d.ruta(), "la maestra").unwrap_err(), Fallo::Danado); }
    }
    #[test]
    fn nunca_pisa_otro_baul() {
        let d = Carpeta::nueva();
        let mut a = Boveda::crear_con(&d.ruta(), "la maestra", POCO).unwrap();
        assert_eq!(Boveda::crear_con(&d.ruta(), "otra", POCO).unwrap_err(), Fallo::Existe);
        let mut b = Boveda::abrir(&d.ruta(), "la maestra").unwrap();
        b.editar(|f| f.push(ficha("de-b"))).unwrap();
        assert_eq!(a.editar(|f| f.push(ficha("de-a"))).unwrap_err(), Fallo::Cambio);
        assert!(a.fichas.is_empty(), "quedó en pantalla algo que no se guardó");
        assert_eq!(Boveda::abrir(&d.ruta(), "la maestra").unwrap().fichas[0].nombre, "de-b");
        // Si alguien borra el archivo, tampoco se reescribe a ciegas.
        std::fs::remove_file(d.ruta()).unwrap();
        assert_eq!(b.editar(|_| ()).unwrap_err(), Fallo::Cambio);
    }
    #[test]
    fn cambia_la_clave_maestra() {
        let d = Carpeta::nueva();
        let mut b = Boveda::crear_con(&d.ruta(), "la vieja", POCO).unwrap();
        b.editar(|f| f.push(ficha("x"))).unwrap();
        b.cambiar_con("la nueva", POCO).unwrap();
        b.editar(|f| f.push(ficha("y"))).unwrap();
        assert_eq!(Boveda::abrir(&d.ruta(), "la vieja").unwrap_err(), Fallo::Clave);
        assert_eq!(Boveda::abrir(&d.ruta(), "la nueva").unwrap().fichas.len(), 2);
    }
    /// Con el costo de verdad: que abra y que probar una clave no salga barato.
    #[test]
    fn el_costo_real_funciona() {
        let d = Carpeta::nueva();
        Boveda::crear(&d.ruta(), "la maestra").unwrap();
        assert_eq!(std::fs::read(d.ruta()).unwrap()[8..20], [0, 0, 1, 0, 3, 0, 0, 0, 4, 0, 0, 0]);
        assert!(Boveda::abrir(&d.ruta(), "la maestra").is_ok());
    }
    #[test]
    fn inventa_y_suma() {
        let (a, b) = (inventar(24).unwrap(), inventar(24).unwrap());
        assert!(a.len() == 24 && *a != *b);
        let mut s = Secreto::default();
        for _ in 0..300 { sumar(&mut s, "ñ"); }
        assert_eq!(s.chars().count(), 300);
    }
    #[test]
    fn entiende_nombres_sitios_y_variables() {
        assert_eq!(nombre_corto("  Lata  Admin! "), "lata-admin");
        assert_eq!(nombre_corto("🔑"), "");
        for (s, r) in [("https://www.Lata.com/entrar?x=1", Some("www.lata.com")), ("lata.com", Some("lata.com")), ("localhost:3000", Some("localhost:3000")), ("lata", None), ("", None), ("lata..com", None), ("ana@lata.com", None), ("lata.com:x", None), ("lata.com evil", None)] { assert_eq!(servidor(s).as_deref(), r, "{s}"); }
        assert_eq!(variable("", "groq").as_deref(), Some("GROQ_API_KEY"));
        assert_eq!(variable("MI_LLAVE", "x").as_deref(), Some("MI_LLAVE"));
        for s in ["1X", "A-B", "A B", "A=B", "ñ"] { assert_eq!(variable(s, "x"), None, "{s}"); }
    }
    #[test]
    fn la_llave_solo_vale_donde_se_eligio() {
        let d = Carpeta::nueva();
        let mut b = Boveda::crear_con(&d.ruta(), "la maestra", POCO).unwrap();
        let llave = |n: &str| Ficha { tipo: Tipo::Llave, ..ficha(n) };
        let v = |f: &str, p: &str, d: &str| Vinculo { ficha: f.into(), proveedor: p.into(), direccion: d.into() };
        b.editar(|f| f.extend([llave("groq"), llave("otra"), ficha("cuenta")])).unwrap();
        let bien = v("groq", "groq", "https://api.groq.com");
        assert!(b.ligada(&bien).is_none());
        b.ligar(bien.clone()).unwrap();
        let mut b = Boveda::abrir(&d.ruta(), "la maestra").unwrap();
        assert!(b.ligada(&bien).is_some());
        for x in [v("otra", "groq", "https://api.groq.com"), v("groq", "otro", "https://api.groq.com"), v("groq", "groq", "https://evil.com")] { assert!(b.ligada(&x).is_none(), "{x:?}"); }
        // Una contraseña no es una API key.
        b.ligar(v("cuenta", "otro", "https://x.com")).unwrap();
        assert!(b.ligada(&v("cuenta", "otro", "https://x.com")).is_none());
        // Al borrarla se pierde el permiso, aunque vuelva otra con ese nombre.
        b.ligar(bien.clone()).unwrap();
        b.editar(|f| f.retain(|f| f.nombre != "groq")).unwrap();
        b.editar(|f| f.push(llave("groq"))).unwrap();
        assert!(b.ligada(&bien).is_none());
    }
    #[test]
    fn recuerda_el_navegador_y_abre_los_de_antes() {
        let r = std::env::temp_dir().join(format!("tlu-baul-nav-{}.tlu", std::process::id()));
        let _ = std::fs::remove_file(&r);
        let mut b = Boveda::crear_con(&r, "una clave larga", (64, 1, 1)).unwrap();
        b.aprobar_navegador("uno").unwrap();
        assert_eq!(Boveda::abrir(&r, "una clave larga").unwrap().navegador(), Some("uno"));
        // Uno guardado cuando adentro solo iba la lista.
        let f = [Ficha { tipo: Tipo::Llave, nombre: "groq".into(), lugar: "G".into(), usuario: Default::default(), secreto: Zeroizing::new("s".into()) }];
        let c = XChaCha20Poly1305::new_from_slice(&*b.llave).unwrap();
        let msg = serde_json::to_vec(&f[..]).unwrap();
        let cif = c.encrypt(&XNonce::from([7u8; NONCE]), Payload { msg: &msg, aad: &b.cabecera }).unwrap();
        std::fs::write(&r, [&b.cabecera[..], &[7u8; NONCE], &cif].concat()).unwrap();
        let v = Boveda::abrir(&r, "una clave larga").unwrap();
        assert_eq!((v.fichas[0].nombre.as_str(), v.navegador()), ("groq", None));
        // Y uno de cuando no se pulía el dictado.
        let msg = serde_json::to_vec(&serde_json::json!({"fichas": &f[..], "navegador": "uno"})).unwrap();
        let cif = c.encrypt(&XNonce::from([8u8; NONCE]), Payload { msg: &msg, aad: &b.cabecera }).unwrap();
        std::fs::write(&r, [&b.cabecera[..], &[8u8; NONCE], &cif].concat()).unwrap();
        let v = Boveda::abrir(&r, "una clave larga").unwrap();
        assert_eq!((v.fichas[0].nombre.as_str(), v.navegador(), &v.pulir), ("groq", Some("uno"), &None));
        let _ = std::fs::remove_file(&r);
    }
}
