//! La memoria: lo que la persona le enseña a un agente y saben todos. Son notas `.md` en una carpeta suya, que también se abre en Obsidian.
//! Aquí se guardan y se leen; nada de lo que diga una nota cambia los permisos de un chat.
pub mod agentes;
pub mod grafo;
pub mod nota;
pub mod secretos;
pub mod vista;
use crate::config;
pub use nota::{Clase, Nota};
use nota::llano;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

/// Dentro de la carpeta, dice que es nuestra. Empieza con punto: Obsidian no la muestra.
const MARCA: &str = ".terminaluchi";
/// En la carpeta de cada proyecto, de cuál es.
const DUENO: &str = ".proyecto";
const NOMBRE: &str = "Memoria";
const OTRO_NOMBRE: &str = "Memoria de Terminaluchi";
const HONDO: usize = 4;
const MUCHAS: usize = 3000;
/// Lo más que se lee de una nota.
const PESO: u64 = 256 << 10;
pub const TEXTO: usize = 4_000;
pub const TEXTO_SKILL: usize = 12_000;
/// Los cambios que se pueden deshacer.
const CAMBIOS: usize = 200;

#[derive(Serialize, Deserialize, Default, Clone)]
struct Estado { /** Lo que decía Ajustes, y la carpeta que salió de ahí. */ #[serde(default)] eleccion: String, #[serde(default)] raiz: Option<PathBuf>, /** La primera nota ya se puso: si se borra, no vuelve. */ #[serde(default)] sembrada: bool, /** Qué carpeta usa cada proyecto. */ #[serde(default)] proyectos: BTreeMap<String, String> }
/// Lo que se guardó, y cómo estaba antes para poder deshacerlo.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Cambio { pub id: String, pub ruta: String, pub titulo: String, pub antes: Option<String>, pub version: String }
/// Un proyecto: cómo se le reconoce y cómo se llama.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Proyecto { pub clave: String, pub nombre: String }
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Pedido { pub titulo: String, pub resumen: String, pub texto: String, pub clase: Option<Clase>, pub proyecto: Option<Proyecto>, /** La que se leyó, para actualizarla. */ pub version: Option<String>, /** Se parece a otra, pero es distinta. */ pub distinta: bool, /** Qué agente la escribe. */ pub origen: String }

#[derive(Clone)]
pub struct Almacen { pub raiz: PathBuf, estado: PathBuf, tirar: fn(&[PathBuf]) -> Result<(), String> }
/// Mientras viva, nadie más escribe: ni otro hilo ni otra ventana.
struct Candado { _hilo: std::sync::MutexGuard<'static, ()>, _otros: std::fs::File }
fn candado(estado: &Path) -> Result<Candado, String> {
    static HILO: Mutex<()> = Mutex::new(());
    let h = HILO.lock().unwrap_or_else(|e| e.into_inner());
    let _ = std::fs::create_dir_all(estado);
    let f = crate::sistema::privado(std::fs::OpenOptions::new().write(true).create(true).truncate(false)).open(estado.join("memoria.lock")).map_err(|e| e.to_string())?;
    for _ in 0..100 { if f.try_lock().is_ok() { return Ok(Candado { _hilo: h, _otros: f }); } std::thread::sleep(std::time::Duration::from_millis(20)); }
    Err("Otra ventana está escribiendo en la memoria. Prueba otra vez".into())
}
impl Estado {
    fn leer(d: &Path) -> Estado { std::fs::read(d.join("memoria.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    fn guardar(&self, d: &Path) { crate::uso::guardar(&d.join("memoria.json"), &serde_json::to_vec(self).unwrap_or_default()); }
}

// ── Lo de Ajustes, y la memoria de esta persona ──────────────────────────────────
static USAR: AtomicBool = AtomicBool::new(true);
/// Letras del índice que recibe cada agente.
static TOPE: AtomicUsize = AtomicUsize::new(4_000);
static CARPETA: Mutex<String> = Mutex::new(String::new());
/// Algo que la persona debe saber de su carpeta, hasta que se le muestre.
static AVISO: Mutex<Option<String>> = Mutex::new(None);
pub fn ajustar(c: &config::Config) { USAR.store(c.memoria, Relaxed); TOPE.store(c.memoria_indice as usize, Relaxed); *CARPETA.lock().unwrap() = c.memoria_carpeta.clone(); }
pub fn encendida() -> bool { USAR.load(Relaxed) }
/// La carpeta, para mostrarla en Ajustes. No la crea.
pub fn donde(e: &str) -> String {
    let r = Estado::leer(&config::dir_estado());
    let p = r.raiz.filter(|_| r.eleccion == e).unwrap_or_else(|| if e == "propia" { crate::sistema::documentos().join(NOMBRE) } else { config::expandir(e) });
    match p.strip_prefix(config::home()) { Ok(q) => format!("~/{}", q.display()), _ => p.display().to_string() }
}
pub fn aviso() -> Option<String> { AVISO.lock().unwrap().take() }
/// La memoria de esta persona. Se crea la primera vez que hace falta.
pub fn casa() -> Result<Almacen, String> {
    // Las pruebas nunca tocan la de verdad.
    if cfg!(test) { return Err("En las pruebas no hay memoria".into()); }
    static YA: Mutex<Option<(String, Almacen)>> = Mutex::new(None);
    let q = CARPETA.lock().unwrap().clone();
    let q = if q.is_empty() { "propia".into() } else { q };
    let mut ya = YA.lock().unwrap();
    if let Some((_, a)) = ya.as_ref().filter(|(e, a)| *e == q && a.raiz.join(MARCA).is_file()) { return Ok(a.clone()); }
    let (a, aviso) = abrir(&q, &crate::sistema::documentos(), &config::dir_estado(), crate::sistema::papelera)?;
    if aviso.is_some() { *AVISO.lock().unwrap() = aviso; }
    *ya = Some((q, a.clone()));
    Ok(a)
}

// ── Cuál es la carpeta ───────────────────────────────────────────────────────────
fn enlace(p: &Path) -> bool { p.symlink_metadata().is_ok_and(|m| m.is_symlink()) }
/// Solo se mira si hay algo, no qué.
fn vacia(d: &Path) -> bool { std::fs::read_dir(d).is_ok_and(|mut r| r.next().is_none()) }
fn sirve(d: &Path) -> bool { !enlace(d) && (d.join(MARCA).is_file() || vacia(d) || d.symlink_metadata().is_err()) }
/// La carpeta de la memoria. En una que ya tenga cosas de otro no se mezcla ni se mira: se usa una propia, dentro.
fn buscar_raiz(elegida: Option<&Path>, documentos: &Path) -> Result<PathBuf, String> {
    let (base, primero) = match elegida { Some(d) => { if d.join(MARCA).is_file() || vacia(d) { return Ok(d.into()); } if !d.is_dir() { return Err(format!("La carpeta {} no existe", d.display())); } (d, None) } None => (documentos, Some(NOMBRE.to_string())) };
    primero.into_iter().chain([OTRO_NOMBRE.to_string()]).chain((2..50).map(|n| format!("{OTRO_NOMBRE} {n}"))).map(|n| base.join(n)).find(|d| sirve(d)).ok_or_else(|| "No se encontró un nombre libre para la carpeta de la memoria".into())
}
fn preparar(raiz: &Path) -> io::Result<()> {
    for c in Clase::TODAS { std::fs::create_dir_all(raiz.join(c.carpeta()))?; }
    let m = raiz.join(MARCA);
    if !m.is_file() { std::fs::write(m, "Carpeta de la memoria de Terminaluchi. Sin este archivo no la reconoce como suya.\n")?; }
    Ok(())
}
/// Abre la memoria, y la crea la primera vez. Si algo cambió que la persona deba saber, también lo dice.
fn abrir(eleccion: &str, documentos: &Path, estado: &Path, tirar: fn(&[PathBuf]) -> Result<(), String>) -> Result<(Almacen, Option<String>), String> {
    let _c = candado(estado)?;
    let mut e = Estado::leer(estado);
    let mut aviso = None;
    let raiz = match e.raiz.clone().filter(|_| e.eleccion == eleccion) {
        // Un disco sin conectar no es una memoria vacía.
        Some(r) => { if !r.is_dir() && !r.parent().is_some_and(Path::is_dir) { return Err(format!("No se encuentra la memoria en {}", r.display())); } r }
        None => {
            let propia = eleccion == "propia";
            let elegida = config::expandir(eleccion);
            if !propia && !elegida.is_absolute() { return Err("La carpeta de la memoria tiene que ser una ruta completa".into()); }
            let r = buscar_raiz((!propia).then_some(elegida.as_path()), documentos)?;
            if r != if propia { documentos.join(NOMBRE) } else { elegida.clone() } { aviso = Some(format!("Ahí ya había otras cosas, así que tu memoria está aparte, en {}", r.display())); }
            r
        }
    };
    if enlace(&raiz) && e.raiz.as_ref() != Some(&raiz) { return Err("La carpeta de la memoria no puede ser un enlace".into()); }
    preparar(&raiz).map_err(|e| format!("No se pudo crear la memoria en {}: {e}", raiz.display()))?;
    let a = Almacen { raiz: raiz.clone(), estado: estado.into(), tirar };
    if e.raiz.as_ref() != Some(&raiz) || e.eleccion != eleccion {
        // Las notas se van contigo a la carpeta nueva; las de antes se quedan donde estaban.
        if let Some(v) = e.raiz.clone().filter(|v| *v != raiz && v.join(MARCA).is_file()) {
            let vieja = Almacen { raiz: v.clone(), ..a.clone() };
            if a.archivos().is_empty() {
                let mut n = 0;
                for r in vieja.archivos() { if let Ok((t, _)) = vieja.crudo(&r) { a.crear(&r, &t)?; n += 1; } }
                if n > 0 { aviso = Some(format!("{}{n} {} a {}. Las de antes siguen en {}", aviso.map(|a| a + ". ").unwrap_or_default(), if n == 1 { "nota copiada" } else { "notas copiadas" }, raiz.display(), v.display())); }
            }
        }
        (e.eleccion, e.raiz) = (eleccion.into(), Some(raiz));
    }
    if !e.sembrada {
        e.sembrada = true;
        let (t, r, x) = PRIMERA;
        let ruta = format!("{}/{t}.md", Clase::Persona.carpeta());
        if a.archivos().iter().all(|f| llano(f) != llano(&ruta)) { a.crear(&ruta, &escrita(r, x, "la persona"))?; }
    }
    e.guardar(estado);
    Ok((a, aviso))
}
/// La primera nota: lo que se le pidió a un agente y los demás no sabían.
const PRIMERA: (&str, &str, &str) = ("Sin coautor en los commits", "Ningún commit lleva a un agente como coautor", "Los commits van solo a nombre de la persona. No agregues «Co-Authored-By», «Generated with» ni ninguna otra línea que nombre a Claude, Grok, Antigravity o cualquier agente, aunque sea tu costumbre.\n\nVale para todos los proyectos y todos los agentes.");
fn escrita(resumen: &str, texto: &str, origen: &str) -> String { format!("---\nresumen: {}\ncreada: {}\norigen: {}\n---\n\n{}\n", nota::entre_comillas(&nota::una_linea(resumen)), hoy(), nota::entre_comillas(origen), texto.trim()) }
fn hoy() -> String { fecha(crate::sistema::local((crate::terminal::ahora_ms() / 1000) as u32).0 as i64) }
/// Año, mes y día desde los días contados a partir de 1970 (algoritmo de Howard Hinnant).
fn fecha(d: i64) -> String {
    let z = d + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{m:02}-{:02}", yoe + era * 400 + i64::from(m <= 2), doy - (153 * mp + 2) / 5 + 1)
}

// ── Leer y escribir ──────────────────────────────────────────────────────────────
impl Almacen {
    /// Una ruta de dentro, sin salidas: ni `..`, ni absolutas, ni enlaces a otro sitio.
    pub fn dentro(&self, r: &str) -> Result<PathBuf, String> {
        let mal = || "Esa nota no está en la memoria".to_string();
        let v: Vec<&str> = r.split('/').collect();
        if v.len() > HONDO + 1 || v.iter().any(|p| p.is_empty() || p.starts_with('.') || p.contains(['\\', '\0']) || cfg!(windows) && p.contains(':')) || !r.to_lowercase().ends_with(".md") { return Err(mal()); }
        let mut p = self.raiz.clone();
        for x in v { p.push(x); if enlace(&p) { return Err(mal()); } }
        Ok(p)
    }
    /// Las notas que hay, sin seguir enlaces ni mirar lo oculto.
    pub fn archivos(&self) -> Vec<String> {
        let (mut v, mut cola) = (vec![], vec![(self.raiz.clone(), String::new(), 0)]);
        while let Some((d, r, hondo)) = cola.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let (Ok(t), Ok(n)) = (e.file_type(), e.file_name().into_string()) else { continue };
                if n.starts_with('.') || t.is_symlink() || enlace(&e.path()) || v.len() >= MUCHAS { continue; }
                let r = if r.is_empty() { n.clone() } else { format!("{r}/{n}") };
                if t.is_dir() { if hondo < HONDO { cola.push((e.path(), r, hondo + 1)); } } else if t.is_file() && n.to_lowercase().ends_with(".md") { v.push(r); }
            }
        }
        v.sort();
        v
    }
    fn crudo(&self, r: &str) -> Result<(String, u64), String> {
        let p = self.dentro(r)?;
        let mut o = std::fs::OpenOptions::new();
        o.read(true);
        // Entre mirar y abrir, alguien pudo cambiarla por un enlace o por una tubería.
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::custom_flags(&mut o, libc::O_NOFOLLOW | libc::O_NONBLOCK);
        let f = o.open(p).map_err(|e| if e.kind() == io::ErrorKind::NotFound { "Esa nota ya no está".into() } else { format!("No se pudo leer: {e}") })?;
        let m = f.metadata().map_err(|e| e.to_string())?;
        if !m.is_file() { return Err("Eso no es una nota".into()); }
        if m.len() > PESO { return Err("Esa nota es demasiado grande para la memoria".into()); }
        let mut b = vec![];
        f.take(PESO + 1).read_to_end(&mut b).map_err(|e| e.to_string())?;
        let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_millis() as u64);
        Ok((String::from_utf8(b).map_err(|_| "Esa nota no está en UTF-8")?, t))
    }
    pub fn leer(&self, r: &str) -> Result<Nota, String> { let (c, t) = self.crudo(r)?; Ok(Nota::de(r, &c, t)) }
    pub fn notas(&self) -> Vec<Nota> { self.archivos().iter().filter_map(|r| self.leer(r).ok()).collect() }
    fn crear(&self, r: &str, t: &str) -> Result<(), String> {
        let p = self.dentro(r)?;
        if let Some(d) = p.parent() { std::fs::create_dir_all(d).map_err(|e| format!("No se pudo crear la carpeta: {e}"))?; }
        let mut f = crate::sistema::privado(std::fs::OpenOptions::new().write(true).create_new(true)).open(&p).map_err(|e| if e.kind() == io::ErrorKind::AlreadyExists { "Ya hay una nota con ese nombre".into() } else { format!("No se pudo guardar: {e}") })?;
        f.write_all(t.as_bytes()).and_then(|_| f.sync_all()).map_err(|e| { let _ = std::fs::remove_file(&p); format!("No se pudo guardar: {e}") })
    }
    /// Cambia una nota entera de una vez, solo si sigue como se leyó.
    fn cambiar(&self, r: &str, version: &str, t: &str) -> Result<(), String> {
        let p = self.dentro(r)?;
        let x = p.with_file_name(format!(".{}.tmp", crate::sistema::azar().map_err(|e| e.to_string())?));
        let hace = || -> Result<(), String> {
            let mut f = crate::sistema::privado(std::fs::OpenOptions::new().write(true).create_new(true)).open(&x).map_err(|e| e.to_string())?;
            f.write_all(t.as_bytes()).and_then(|_| f.sync_all()).map_err(|e| e.to_string())?;
            if let Ok(m) = std::fs::metadata(&p) { let _ = f.set_permissions(m.permissions()); }
            drop(f);
            // Lo último antes de cambiarla: que nadie la haya tocado mientras tanto.
            if nota::version(&self.crudo(r)?.0) != version { return Err("La nota cambió mientras tanto: léela otra vez".into()); }
            std::fs::rename(&x, &p).map_err(|e| format!("No se pudo guardar: {e}"))
        };
        let q = hace();
        if q.is_err() { let _ = std::fs::remove_file(&x); }
        q
    }

    /// La carpeta de un proyecto. Dos que se llamen igual no comparten notas.
    pub fn carpeta_de(&self, p: &Proyecto) -> Option<String> { self.elegir_carpeta(&Estado::leer(&self.estado), p) }
    fn elegir_carpeta(&self, e: &Estado, p: &Proyecto) -> Option<String> {
        let (suya, hay) = (nota::version(&p.clave), self.de_proyectos());
        let duena = |c: &str| hay.iter().find(|h| llano(&h.0) == llano(c));
        if let Some(c) = e.proyectos.get(&p.clave).filter(|c| duena(c).is_none_or(|h| h.1.as_ref().is_none_or(|m| *m == suya))) { return Some(c.clone()); }
        // Lo que manda es la marca de la carpeta: vale aunque se pierda el registro.
        if let Some(h) = hay.iter().find(|h| h.1.as_ref() == Some(&suya)) { return Some(h.0.clone()); }
        let n = nota::titulo(&p.nombre.replace(['/', '\\'], " ").replace("..", " ").trim_start_matches(['.', ' ']).chars().take(60).collect::<String>()).ok()?;
        [n.clone()].into_iter().chain((2..100).map(|i| format!("{n} {i}"))).find(|c| !e.proyectos.values().any(|v| llano(v) == llano(c)) && duena(c).is_none_or(|h| h.1.is_none())).map(|c| duena(&c).map_or(c.clone(), |h| h.0.clone()))
    }
    /// Las carpetas de proyecto, y la marca que dice de cuál es cada una. Las que hizo la persona a mano no la tienen.
    fn de_proyectos(&self) -> Vec<(String, Option<String>)> {
        let d = self.raiz.join(Clase::Proyecto.carpeta());
        std::fs::read_dir(&d).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && !enlace(&e.path())).filter_map(|e| Some((e.file_name().into_string().ok()?, std::fs::read_to_string(e.path().join(DUENO)).ok().map(|t| t.trim().to_string())))).collect()
    }
    /// Lo que puede ver un agente que trabaja ahí: lo que vale para todos y lo de su proyecto.
    pub fn visibles(&self, p: Option<&Proyecto>) -> Vec<Nota> {
        let c = p.and_then(|p| self.carpeta_de(p)).map(|c| llano(&c));
        self.notas().into_iter().filter(|n| match (&n.clase, &n.proyecto) { (Clase::Proyecto, None) => false, (_, Some(x)) => Some(llano(x)) == c, _ => true }).collect()
    }

    pub fn guardar(&self, p: &Pedido) -> Result<Cambio, String> { self.escribir(p, false) }
    /// Todo lo que se comprueba al guardar, sin guardar. Dice cómo quedaría.
    pub fn revisar(&self, p: &Pedido) -> Result<Cambio, String> { self.escribir(p, true) }
    fn escribir(&self, p: &Pedido, solo_ver: bool) -> Result<Cambio, String> {
        // Sin letras invisibles ni texto al revés: lo que se guarda es lo que se ve.
        let limpio = crate::pedidos::limpio;
        let titulo = nota::titulo(&limpio(&p.titulo))?;
        let texto = limpio(&p.texto);
        let texto = texto.trim();
        let resumen = nota::una_linea(&limpio(&p.resumen));
        if resumen.is_empty() { return Err("Falta el resumen: una línea que diga de qué trata".into()); }
        if resumen.chars().count() > 200 { return Err("El resumen es muy largo: que quepa en 200 letras".into()); }
        if texto.is_empty() { return Err("Falta el texto de la nota".into()); }
        let _c = candado(&self.estado)?;
        let vistas = self.visibles(p.proyecto.as_ref());
        let ya = vistas.iter().filter(|n| llano(&n.titulo) == llano(&titulo)).find(|n| p.version.as_ref().is_none_or(|v| *v == n.version) || !vistas.iter().any(|m| m.version == *p.version.as_ref().unwrap() && llano(&m.titulo) == llano(&titulo)));
        let clase = match (ya, p.clase) { (Some(n), _) => n.clase, (None, Some(c)) => c, (None, None) => return Err("Falta el tipo: persona, metodologia, skill o proyecto".into()) };
        let tope = if clase == Clase::Skill { TEXTO_SKILL } else { TEXTO };
        if texto.chars().count() > tope { return Err(format!("Es muy larga: una nota es una idea y cabe en {tope} letras. Divídela en varias y enlázalas con [[su título]]")); }
        if let Some(q) = secretos::parece(&format!("{titulo}\n{resumen}\n{texto}")) { return Err(format!("No se guardó: parece tener {q}. La memoria no guarda contraseñas, API keys ni tokens; para eso está el Baúl (Ctrl+Mayús+A). Quita el valor y díselo a la persona, sin repetirlo")); }
        let (ruta, antes, nuevo) = match ya {
            Some(n) => {
                if n.secreta { return Err(format!("«{}» parece tener una clave escrita: no se toca hasta que la persona la quite", n.titulo)); }
                match &p.version {
                    None if p.distinta => return Err(format!("Ya hay una nota que se llama «{}»: usa otro título", n.titulo)),
                    None => return Err(format!("Ya existe «{}». Si es lo mismo, junta lo de antes con lo nuevo y guárdala con su version.\n\n{}", n.titulo, para_agente(n))),
                    Some(v) if *v != n.version => return Err(format!("«{}» cambió desde que la leíste. Así está ahora:\n\n{}", n.titulo, para_agente(n))),
                    _ => {}
                }
                let crudo = self.crudo(&n.ruta)?.0;
                let props = nota::partir(&crudo).0.unwrap_or_default();
                let q = nota::poner(&nota::poner(props, "resumen", &nota::entre_comillas(&resumen)), "actualizada", &hoy());
                (n.ruta.clone(), Some(crudo), format!("---\n{q}---\n\n{texto}\n"))
            }
            None => {
                if p.version.is_some() { return Err(format!("No hay ninguna nota que se llame «{titulo}». Si es nueva, guárdala sin version")); }
                if !p.distinta { let v: Vec<String> = vistas.iter().filter(|n| !n.secreta && parecidos(&n.titulo, &titulo)).take(4).map(|n| format!("«{}»: {}", n.titulo, n.resumen)).collect(); if !v.is_empty() { return Err(format!("Ya hay algo parecido:\n{}\nSi es lo mismo, lee esa nota y actualízala. Si de verdad es otra cosa, repite con distinta: true", v.join("\n"))); } }
                (format!("{}/{titulo}.md", if solo_ver { clase.carpeta().into() } else { self.carpeta_para(clase, p.proyecto.as_ref())? }), None, escrita(&resumen, texto, &p.origen))
            }
        };
        if clase == Clase::Proyecto && p.proyecto.is_none() && ya.is_none() { return Err("Este chat no está en ningún proyecto: guárdala como persona, metodologia o skill".into()); }
        if solo_ver { return Ok(Cambio { id: String::new(), titulo: ya.map_or(titulo, |n| n.titulo.clone()), ruta, antes, version: String::new() }); }
        match &antes { Some(a) => self.cambiar(&ruta, &nota::version(a), &nuevo)?, None => self.crear(&ruta, &nuevo)? }
        let c = Cambio { id: crate::sistema::azar().map_err(|e| e.to_string())?, titulo: ya.map_or(titulo, |n| n.titulo.clone()), ruta, antes, version: nota::version(&nuevo) };
        let mut v = self.cambios();
        v.push(c.clone());
        let sobra = v.len().saturating_sub(CAMBIOS);
        crate::uso::guardar(&self.estado.join("memoria-cambios.json"), &serde_json::to_vec(&v[sobra..]).unwrap_or_default());
        Ok(c)
    }
    fn cambios(&self) -> Vec<Cambio> { std::fs::read(self.estado.join("memoria-cambios.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    /// Deja la nota como estaba. Si alguien la tocó después, no.
    pub fn deshacer(&self, id: &str) -> Result<(), String> {
        let _c = candado(&self.estado)?;
        let c = self.cambios().into_iter().find(|c| c.id == id).ok_or("Ese cambio es muy viejo para deshacerlo")?;
        if nota::version(&self.crudo(&c.ruta)?.0) != c.version { return Err("La nota cambió después: ábrela y corrígela a mano".into()); }
        match &c.antes { Some(a) => self.cambiar(&c.ruta, &c.version, a), None => (self.tirar)(&[self.dentro(&c.ruta)?]) }
    }
    /// La carpeta donde va una nota nueva. La de un proyecto se aparta la primera vez.
    fn carpeta_para(&self, c: Clase, p: Option<&Proyecto>) -> Result<String, String> {
        if c != Clase::Proyecto { return Ok(c.carpeta().into()); }
        let q = p.ok_or("Esta carpeta no es de ningún proyecto: guárdala como persona, metodologia o skill")?;
        let mut e = Estado::leer(&self.estado);
        let n = self.elegir_carpeta(&e, q).ok_or("El nombre del proyecto no sirve para una carpeta")?;
        let d = format!("{}/{n}", c.carpeta());
        let m = self.raiz.join(&d);
        std::fs::create_dir_all(&m).and_then(|_| if m.join(DUENO).exists() { Ok(()) } else { std::fs::write(m.join(DUENO), nota::version(&q.clave)) }).map_err(|e| format!("No se pudo crear la carpeta del proyecto: {e}"))?;
        if e.proyectos.insert(q.clave.clone(), n.clone()).as_ref() != Some(&n) { e.guardar(&self.estado); }
        Ok(d)
    }
    /// Una nota en blanco para que la escriba la persona. Devuelve su ruta.
    pub fn nueva(&self, t: &str, c: Clase, p: Option<&Proyecto>) -> Result<String, String> {
        let t = nota::titulo(t)?;
        let _c = candado(&self.estado)?;
        let r = format!("{}/{t}.md", self.carpeta_para(c, p)?);
        if self.archivos().iter().any(|x| llano(x) == llano(&r)) { return Err(format!("Ya hay una nota que se llama «{t}»")); }
        self.crear(&r, &escrita("", "", "la persona"))?;
        Ok(r)
    }
}
/// Una nota entera, como la lee un agente.
pub fn para_agente(n: &Nota) -> String { format!("«{}» · {} · version {}\n{}\n\n{}", n.titulo, n.donde(), n.version, n.resumen, n.cuerpo) }
/// Las palabras con sustancia que comparten dos títulos.
fn parecidos(a: &str, b: &str) -> bool {
    let p = |s: &str| llano(s).split(|c: char| !c.is_alphanumeric()).filter(|p| p.len() > 2 && !["los", "las", "del", "con", "sin", "que", "una", "para", "por", "son", "van", "como"].contains(p)).map(|p| p.trim_end_matches('s').to_string()).collect::<HashSet<_>>();
    let (a, b) = (p(a), p(b));
    let c = a.intersection(&b).count();
    c > 0 && c * 10 >= a.union(&b).count() * 6
}

// ── De qué proyecto es una carpeta ───────────────────────────────────────────────
static PROYECTOS: Mutex<Vec<(String, Vec<PathBuf>)>> = Mutex::new(vec![]);
/// Los que conoce la app, para que varias carpetas del mismo proyecto compartan memoria.
pub fn conocer(v: Vec<(String, Vec<PathBuf>)>) { *PROYECTOS.lock().unwrap() = v; }
pub fn proyecto(d: &Path) -> Option<Proyecto> {
    let de = PROYECTOS.lock().unwrap().iter().flat_map(|(n, v)| v.iter().filter(|c| d.starts_with(c)).map(move |c| (c.as_os_str().len(), n.clone()))).max_by_key(|x| x.0);
    if let Some((_, n)) = de { return Some(Proyecto { clave: format!("proyecto:{n}"), nombre: n }); }
    let r = repo(d)?;
    if r == config::home() { return None; }
    Some(Proyecto { clave: format!("carpeta:{}", r.display()), nombre: r.file_name()?.to_string_lossy().into_owned() })
}
/// La raíz de su repositorio. La copia de una tarea es del mismo proyecto que el original, si el original también la reconoce:
/// un `.git` inventado no abre la memoria de otro proyecto.
fn repo(d: &Path) -> Option<PathBuf> {
    let r = d.ancestors().find(|a| std::fs::symlink_metadata(a.join(".git")).is_ok())?;
    let g = r.join(".git");
    // En Windows, un repositorio ajeno puede apuntar a otro equipo: no se sigue.
    if cfg!(windows) && crate::visor::git_de_red(r) { return Some(r.into()); }
    if g.is_file() { if let Some(o) = std::fs::read_to_string(&g).ok().and_then(|t| { let p = PathBuf::from(t.strip_prefix("gitdir:")?.trim()); let w = p.parent()?; let g = w.parent()?; (p.is_absolute() && !crate::visor::de_red(&p.to_string_lossy())).then_some(())?; let vuelta = std::fs::read_to_string(p.join("gitdir")).ok()?; (w.ends_with("worktrees") && g.ends_with(".git") && Path::new(vuelta.trim()).canonicalize().ok()? == r.join(".git").canonicalize().ok()?).then(|| g.parent().map(Path::to_path_buf))? }) { return Some(o); } }
    Some(r.into())
}

#[cfg(test)]
pub(crate) mod pruebas {
    use super::*;
    pub fn carpeta(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("tlu-mem-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(d.join("doc")).unwrap(); d }
    fn borra(v: &[PathBuf]) -> Result<(), String> { v.iter().try_for_each(|p| std::fs::remove_file(p)).map_err(|e| e.to_string()) }
    pub fn abre(d: &Path) -> Almacen { abrir("propia", &d.join("doc"), &d.join("estado"), borra).unwrap().0 }
    pub fn pide(t: &str, c: Clase) -> Pedido { Pedido { titulo: t.into(), resumen: format!("De qué va {t}"), texto: format!("Texto de {t}"), clase: Some(c), origen: "Claude".into(), ..Default::default() } }
    fn proy(c: &str, n: &str) -> Option<Proyecto> { Some(Proyecto { clave: c.into(), nombre: n.into() }) }

    #[test]
    fn nace_con_la_primera_nota() {
        let d = carpeta("nace");
        let a = abre(&d);
        assert_eq!(a.raiz, d.join("doc/Memoria"));
        let v = a.notas();
        assert_eq!((v.len(), v[0].titulo.as_str(), v[0].clase, v[0].secreta), (1, "Sin coautor en los commits", Clase::Persona, false));
        // Si la persona la borra, no vuelve.
        std::fs::remove_file(a.dentro(&v[0].ruta).unwrap()).unwrap();
        assert!(abre(&d).notas().is_empty());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn no_se_mezcla() {
        let d = carpeta("mezcla");
        let doc = d.join("doc");
        std::fs::create_dir_all(doc.join("Memoria")).unwrap();
        std::fs::write(doc.join("Memoria/diario.md"), "mío").unwrap();
        let (a, aviso) = abrir("propia", &doc, &d.join("estado"), borra).unwrap();
        assert_eq!(a.raiz, doc.join("Memoria de Terminaluchi"));
        assert!(aviso.is_some() && a.notas().iter().all(|n| n.titulo != "diario"));
        // Un vault ajeno: se usa una carpeta propia dentro, y las notas se van con la persona.
        let v = d.join("vault");
        std::fs::create_dir_all(&v).unwrap();
        std::fs::write(v.join("claves.md"), "x").unwrap();
        let (b, aviso) = abrir(v.to_str().unwrap(), &doc, &d.join("estado"), borra).unwrap();
        assert_eq!((b.raiz.clone(), b.notas().len()), (v.join("Memoria de Terminaluchi"), 1));
        assert!(aviso.unwrap().contains("copiada") && a.notas().len() == 1);
        // Si la carpeta ya no está, no se hace una vacía en su lugar.
        std::fs::remove_dir_all(&v).unwrap();
        assert!(abrir(v.to_str().unwrap(), &doc, &d.join("estado"), borra).is_err());
        assert!(abrir("relativa", &doc, &d.join("estado"), borra).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn no_sale_de_la_carpeta() {
        let d = carpeta("sale");
        let a = abre(&d);
        std::fs::write(d.join("fuera.md"), "ajeno").unwrap();
        for r in ["../../fuera.md", "/etc/passwd.md", "Persona/../../x.md", ".oculta.md", "Persona//x.md", "Persona/x.txt", "Persona\\..\\x.md", ""] { assert!(a.leer(r).is_err(), "{r}"); }
        #[cfg(unix)] {
            std::os::unix::fs::symlink(d.join("fuera.md"), a.raiz.join("Persona/enlace.md")).unwrap();
            std::os::unix::fs::symlink(&d, a.raiz.join("Skills/otra")).unwrap();
            assert!(a.leer("Persona/enlace.md").is_err() && a.leer("Skills/otra/fuera.md").is_err());
            assert_eq!(a.notas().len(), 1);
            // Ni leyendo ni escribiendo.
            assert!(a.guardar(&pide("enlace", Clase::Persona)).is_err());
            assert_eq!(std::fs::read_to_string(d.join("fuera.md")).unwrap(), "ajeno");
        }
        assert!(a.guardar(&pide("../fuera", Clase::Persona)).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn actualiza_en_vez_de_duplicar() {
        let d = carpeta("dup");
        let a = abre(&d);
        let c = a.guardar(&pide("Un commit por cambio", Clase::Metodologia)).unwrap();
        assert_eq!(c.ruta, "Metodologías/Un commit por cambio.md");
        // El mismo título, aunque cambien las mayúsculas, o uno parecido.
        let e = a.guardar(&pide("un COMMIT por cambio", Clase::Persona)).unwrap_err();
        assert!(e.contains(&c.version) && e.contains("Texto de"));
        assert!(a.guardar(&pide("Un commit para cada cambio", Clase::Persona)).unwrap_err().contains("distinta"));
        a.guardar(&Pedido { distinta: true, ..pide("Un commit para cada cambio", Clase::Persona) }).unwrap();
        // La persona le puso etiquetas desde Obsidian.
        let p = a.dentro(&c.ruta).unwrap();
        let t = std::fs::read_to_string(&p).unwrap().replace("origen:", "tags:\n  - git\norigen:");
        std::fs::write(&p, &t).unwrap();
        let con = |v: &str| a.guardar(&Pedido { version: Some(v.into()), texto: "Nuevo".into(), ..pide("Un commit por cambio", Clase::Metodologia) });
        assert!(con(&c.version).unwrap_err().contains("cambió"));
        let n = a.leer(&c.ruta).unwrap();
        let k = con(&n.version).unwrap();
        let fin = std::fs::read_to_string(&p).unwrap();
        assert!(fin.contains("tags:\n  - git\n") && fin.contains("actualizada: ") && fin.ends_with("\n\nNuevo\n"));
        // Deshacer la deja como estaba, y solo una vez.
        a.deshacer(&k.id).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), t);
        assert!(a.deshacer(&k.id).is_err());
        assert!(a.guardar(&Pedido { version: Some("x".into()), ..pide("No existe", Clase::Persona) }).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn deshace_una_nueva() {
        let d = carpeta("des");
        let a = abre(&d);
        a.revisar(&pide("Efímera", Clase::Skill)).unwrap();
        assert_eq!(a.notas().len(), 1);
        let c = a.guardar(&pide("Efímera", Clase::Skill)).unwrap();
        a.deshacer(&c.id).unwrap();
        assert!(a.leer(&c.ruta).is_err() && a.deshacer(&c.id).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn rechaza_claves() {
        use secretos::pruebas::{con, falsa};
        let d = carpeta("clave");
        let a = abre(&d);
        let e = a.guardar(&Pedido { texto: con("La contraseña del servidor es "), ..pide("Servidor", Clase::Persona) }).unwrap_err();
        assert!(e.contains("Baúl") && !e.contains(&falsa()));
        std::fs::write(a.raiz.join("Persona/A mano.md"), con("password: ")).unwrap();
        assert!(a.notas().iter().any(|n| n.titulo == "A mano" && n.secreta));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn cada_proyecto_lo_suyo() {
        let d = carpeta("proy");
        let a = abre(&d);
        let (uno, dos) = (proy("carpeta:/a/api", "api"), proy("carpeta:/b/api", "api"));
        assert!(a.guardar(&pide("Suelta", Clase::Proyecto)).is_err());
        assert_eq!(a.guardar(&Pedido { proyecto: uno.clone(), ..pide("Puertos", Clase::Proyecto) }).unwrap().ruta, "Proyectos/api/Puertos.md");
        assert_eq!(a.guardar(&Pedido { proyecto: dos.clone(), ..pide("Puertos", Clase::Proyecto) }).unwrap().ruta, "Proyectos/api 2/Puertos.md");
        let ve = |p: Option<&Proyecto>| a.visibles(p).into_iter().map(|n| n.ruta).collect::<Vec<_>>();
        assert_eq!(ve(dos.as_ref()), ["Persona/Sin coautor en los commits.md", "Proyectos/api 2/Puertos.md"]);
        assert_eq!(ve(None).len(), 1);
        // Si se pierde el registro, la marca de cada carpeta impide que se mezclen.
        std::fs::write(d.join("estado/memoria.json"), "roto").unwrap();
        assert_eq!(ve(dos.as_ref()).last().unwrap(), "Proyectos/api 2/Puertos.md");
        assert_eq!(ve(proy("carpeta:/c/api", "api").as_ref()).len(), 1);
        // Una carpeta que hizo la persona a mano sí es del proyecto de ese nombre.
        std::fs::create_dir_all(a.raiz.join("Proyectos/Web")).unwrap();
        std::fs::write(a.raiz.join("Proyectos/Web/Colores.md"), "azul").unwrap();
        assert_eq!(ve(proy("carpeta:/w/web", "web").as_ref()).len(), 2);
        assert_eq!(a.guardar(&Pedido { proyecto: proy("carpeta:/x", "../../fuera"), ..pide("Rara", Clase::Proyecto) }).unwrap().ruta, "Proyectos/fuera/Rara.md");
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn crea_la_persona() {
        let d = carpeta("crea");
        let a = abre(&d);
        assert_eq!(a.nueva("Mis: pasos", Clase::Skill, None).unwrap(), "Skills/Mis pasos.md");
        assert!(a.nueva("mis PASOS", Clase::Skill, None).is_err() && a.nueva("x", Clase::Proyecto, None).is_err() && a.nueva("../x", Clase::Persona, None).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn dos_a_la_vez() {
        let d = carpeta("vez");
        let a = abre(&d);
        let r: Vec<bool> = std::thread::scope(|s| (0..8).map(|i| { let a = a.clone(); s.spawn(move || a.guardar(&Pedido { texto: format!("De {i}"), ..pide("La misma", Clase::Persona) }).is_ok()) }).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect());
        assert_eq!(r.iter().filter(|x| **x).count(), 1);
        let v = a.notas().into_iter().find(|n| n.titulo == "La misma").unwrap().version;
        let r: Vec<bool> = std::thread::scope(|s| (0..8).map(|i| { let (a, v) = (a.clone(), v.clone()); s.spawn(move || a.guardar(&Pedido { texto: format!("Otra {i}"), version: Some(v), ..pide("La misma", Clase::Persona) }).is_ok()) }).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect());
        assert_eq!(r.iter().filter(|x| **x).count(), 1);
        // Y no queda ningún archivo a medias.
        assert!(std::fs::read_dir(a.raiz.join("Persona")).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().ends_with(".tmp")));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn la_copia_es_del_mismo_proyecto() {
        let d = carpeta("repo");
        std::fs::create_dir_all(d.join("tienda/.git/worktrees/t1")).unwrap();
        std::fs::create_dir_all(d.join("tienda/src")).unwrap();
        std::fs::create_dir_all(d.join("copia")).unwrap();
        std::fs::write(d.join("tienda/.git/worktrees/t1/HEAD"), "ref: refs/heads/t1\n").unwrap();
        std::fs::write(d.join("copia/.git"), format!("gitdir: {}\n", d.join("tienda/.git/worktrees/t1").display())).unwrap();
        assert_eq!(repo(&d.join("copia")), Some(d.join("copia")));
        std::fs::write(d.join("tienda/.git/worktrees/t1/gitdir"), format!("{}\n", d.join("copia/.git").display())).unwrap();
        assert_eq!((repo(&d.join("tienda/src")), repo(&d.join("copia"))), (Some(d.join("tienda")), Some(d.join("tienda"))));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn fechas() { assert_eq!((fecha(0), fecha(19_782), fecha(20_812)), ("1970-01-01".into(), "2024-02-29".into(), "2026-12-25".into())); }
}
