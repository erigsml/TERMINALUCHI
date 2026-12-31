//! Los modelos que saben transcribir: los de la lista, que se bajan, y los que trae la persona.
//! Para sumar uno a la lista basta una fila en `MODELOS`. Si es de otra familia de motores: un valor en `Familia`,
//! su extensión en `Familia::de` y su `Motor` en `motor.rs`.
use std::fs::File;
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// Con qué biblioteca se lee el modelo. Se sabe por la extensión.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Familia { TinyAsr }
impl Familia { fn de(archivo: &str) -> Option<Familia> { archivo.ends_with(".tzf").then_some(Familia::TinyAsr) } }

#[derive(Debug, PartialEq)]
pub struct Archivo {
    pub nombre: &'static str,
    /// Lo que pesa la descarga, comprimida, y ya abierto.
    baja: u64,
    abierto: u64,
    /// BLAKE2b de la descarga: si no coincide, no se usa.
    huella: &'static str,
}
#[derive(Debug, PartialEq)]
pub struct Modelo { pub nombre: &'static str, pub idiomas: &'static [&'static str], pub voz: Archivo }
/// Uno que trajo la persona. No es de confianza: un proceso aparte lo probó antes de guardarlo.
#[derive(Clone, Debug, PartialEq)]
pub struct Propio { pub archivo: String, pub idiomas: Vec<String>, pub ocupa: u64 }

/// Siempre la misma versión: lo que se publique después no llega solo.
pub const PAGINA: &str = "https://huggingface.co/TelegramMessenger/TinyASR";
const TINYASR: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/";
/// Distingue la voz del silencio. Lo usan todos los de TinyASR.
static SILERO: Archivo = Archivo { nombre: "silero_vad.onnx", baja: 1_936_861, abierto: 2_204_103, huella: "4b333806742970f7e23e023a05728d6dca53e156518c1de0706168ef9e85e08cd08df8535e7545003773c3fd2cfcc6159522dbe5b2e592a1e063120084880e9e" };
#[rustfmt::skip]
pub static MODELOS: &[Modelo] = &[
    Modelo { nombre: "Español, inglés, portugués e italiano", idiomas: &["es", "en", "pt", "it"],
        voz: Archivo { nombre: "en-es-it-pt.tzf", baja: 32_201_841, abierto: 36_923_569, huella: "0cb5c27d786db906e2b75903db32430b9f6e09940caeff551815ebb8e768157fa72438ed05fa6a651f0a2f3dce7b776b441d6e010bbb0bb395a6895dfddf8941" } },
    Modelo { nombre: "Francés y alemán", idiomas: &["fr", "de"],
        voz: Archivo { nombre: "fr-de.tzf", baja: 32_274_593, abierto: 37_013_290, huella: "ae63cdd50b832e884240e69ba91776dbee46b90912745986554220476343faeb6a395bb910cd059db248eaa4f675ebf5af7e993d2464fa5277642c443ac52e38" } },
    Modelo { nombre: "Ruso, ucraniano e inglés", idiomas: &["ru", "uk", "en"],
        voz: Archivo { nombre: "en-ru-uk.tzf", baja: 33_400_935, abierto: 38_257_705, huella: "cfba207f67f0361b0cb09a89c1c1e12ba042095f800e22dd7e018bfa20f88423b926b99874aed852d3cb814ced6ac005f4cda8bc2eb5f22b05ff95573e1df8f6" } },
    Modelo { nombre: "Neerlandés, sueco, noruego, danés, islandés y afrikáans", idiomas: &["nl", "sv", "no-Bokmål", "no-Nynorsk", "da", "is", "af"],
        voz: Archivo { nombre: "nl-sv-no-da-is-af.tzf", baja: 38_278_216, abierto: 42_774_575, huella: "846efa5bafa676760daaadee98cecd7c60e4045500a360523fdaf3a515c4f8f1f659ef5c72f1c184a400eff6a02e8a22fd32df1625879651ec54adbffc88f213" } },
    Modelo { nombre: "Polaco, checo y eslovaco", idiomas: &["pl", "cs", "sk"],
        voz: Archivo { nombre: "pl-cs-sk.tzf", baja: 31_813_763, abierto: 39_697_123, huella: "1f469071743fefb1f3888569340bd0da0891eebb56b63f612cf4e9fec0393c2e4d9df750f231f7dea45219015cd90dbfc4d7c4a3fd603379427d6ed76a9eab5f" } },
    Modelo { nombre: "Chino", idiomas: &["zh-Hans", "zh-Hant"],
        voz: Archivo { nombre: "zh.tzf", baja: 37_248_428, abierto: 49_852_403, huella: "e07b9714549700f21349dc1c2044bed68a4ccb3a800aeb34a95d4e5ee8f110c98cb4874af01652963812c6f2de3a9f24a5a7c121f8ce694071e72a87416e4071" } },
    Modelo { nombre: "Japonés", idiomas: &["ja"],
        voz: Archivo { nombre: "ja.tzf", baja: 38_764_152, abierto: 43_302_166, huella: "cb71455b4bf63e3f24769b9201fb8a42ff602bdfa327f01a903056ade4059f5caf3ad12516d79b50cbb39365eb39c950d90c26cf1e807001a597610c2880016e" } },
    Modelo { nombre: "Coreano", idiomas: &["ko"],
        voz: Archivo { nombre: "ko.tzf", baja: 37_771_646, abierto: 42_241_406, huella: "e3423b44359ff42c1b21cefbbe3f162b4dd9b9fa45a3f115e900b7429e7a9f52ece5e884e4a637af2b0f82ab8ff89cdc3c9c486bcf2ee9c2407b275f88d8be97" } },
];

pub fn carpeta() -> PathBuf { crate::config::dir_datos().join("dictado") }
pub fn de_lista(archivo: &str) -> Option<&'static Modelo> { MODELOS.iter().find(|m| m.voz.nombre == archivo) }
/// El que toca: el elegido, si entiende ese idioma; si no, el primero de la lista que lo entienda.
pub fn toca(elegido: &str, idioma: &str, propios: &[Propio]) -> Option<String> {
    let sabe = |m: &&Modelo| m.idiomas.contains(&idioma);
    if let Some(p) = propios.iter().find(|p| p.archivo == elegido && p.idiomas.iter().any(|i| i == idioma)) { return Some(p.archivo.clone()); }
    de_lista(elegido).filter(sabe).or_else(|| MODELOS.iter().find(sabe)).map(|m| m.voz.nombre.into())
}
pub fn esta(archivo: &str, en: &Path) -> bool {
    SILERO.esta(en) && match de_lista(archivo) { Some(m) => m.voz.esta(en), None => es_propio(archivo) && en.join(archivo).is_file() }
}
/// Con qué se abre: su familia, el modelo y lo que distingue el silencio. Solo nombres nuestros: nunca una ruta.
pub fn rutas(archivo: &str, en: &Path) -> Option<(Familia, PathBuf, PathBuf)> {
    let vale = de_lista(archivo).is_some() || es_propio(archivo) || archivo == EN_PRUEBA;
    vale.then(|| Some((Familia::de(archivo)?, en.join(archivo), SILERO.ruta(en))))?
}
pub fn borrar(archivo: &str, en: &Path) -> std::io::Result<()> {
    if de_lista(archivo).is_none() && !es_propio(archivo) { return Ok(()); }
    std::fs::remove_file(en.join(archivo))?;
    let _ = std::fs::remove_file(en.join(anexo(archivo)));
    sin_sobras(en);
    Ok(())
}
/// Sin ningún modelo, el que distingue el silencio tampoco hace falta.
fn sin_sobras(en: &Path) {
    if !MODELOS.iter().any(|m| m.voz.esta(en)) && propios(en).is_empty() { let _ = std::fs::remove_file(SILERO.ruta(en)); }
}
/// La carpeta de los modelos, solo de su dueño.
fn preparar(en: &Path) -> Result<(), String> {
    let r = std::fs::create_dir_all(en);
    #[cfg(unix)]
    let r = r.and_then(|()| std::fs::set_permissions(en, std::os::unix::fs::PermissionsExt::from_mode(0o700)));
    r.map_err(|e| format!("No se pudo crear la carpeta: {e}"))
}
fn nuevo(p: &Path) -> Result<File, String> { crate::sistema::privado(File::options().write(true).create(true).truncate(true)).open(p).map_err(|e| format!("No se pudo guardar: {e}")) }

impl Archivo {
    pub fn ruta(&self, en: &Path) -> PathBuf { en.join(self.nombre) }
    fn esta(&self, en: &Path) -> bool { std::fs::metadata(self.ruta(en)).is_ok_and(|m| m.len() == self.abierto) }
    fn bajar(&self, en: &Path, corta: &AtomicBool, avanza: impl Fn(u64)) -> Result<(), String> {
        let gz = en.join(format!("{}.baja", self.nombre));
        let r = traer(self, &gz, corta, avanza).and_then(|()| abrir(self, &gz, &self.ruta(en)));
        let _ = std::fs::remove_file(&gz);
        r
    }
}
impl Modelo {
    fn archivos(&self) -> [&Archivo; 2] { [&self.voz, &SILERO] }
    /// Lo que falta por bajar.
    pub fn falta(&self, en: &Path) -> u64 { self.archivos().iter().filter(|a| !a.esta(en)).map(|a| a.baja).sum() }
    /// Lo que ocupa en el disco.
    pub fn ocupa(&self) -> u64 { self.voz.abierto }

    /// Baja lo que falte. `avanza` recibe los bytes que van; con `corta` se deja a medias, sin rastro.
    pub fn bajar(&self, en: &Path, corta: &AtomicBool, avanza: impl Fn(u64)) -> Result<(), String> {
        preparar(en)?;
        let mut antes = 0;
        for a in self.archivos().into_iter().filter(|a| !a.esta(en)) {
            a.bajar(en, corta, |n| avanza(antes + n))?;
            antes += a.baja;
        }
        Ok(())
    }
}

/// Con el `curl` que ya traen Windows y Linux: así el programa no carga con una biblioteca de red.
fn traer(a: &Archivo, gz: &Path, corta: &AtomicBool, avanza: impl Fn(u64)) -> Result<(), String> {
    // `curl` escribe sobre el archivo que ya está y conserva sus permisos.
    nuevo(gz)?;
    let mut c = crate::sistema::orden("curl");
    c.args(["-q", "-fsSL", "--proto", "=https", "--proto-redir", "=https", "--connect-timeout", "20", "--speed-limit", "1000", "--speed-time", "30", "--max-filesize", &a.baja.to_string(), "-o"]).arg(gz).arg(format!("{TINYASR}{}.gz", a.nombre));
    let mut h = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|_| "Hace falta «curl» para descargarlo".to_string())?;
    loop {
        if corta.load(Relaxed) { let _ = h.kill(); let _ = h.wait(); return Err("Cancelado".into()); }
        match h.try_wait() {
            Ok(Some(s)) if s.success() => return Ok(()),
            Ok(Some(_)) => return Err("No se pudo descargar. Revisa tu conexión".into()),
            Ok(None) => {}
            Err(e) => return Err(e.to_string()),
        }
        std::thread::sleep(Duration::from_millis(250));
        avanza(std::fs::metadata(gz).map_or(0, |m| m.len()).min(a.baja));
    }
}
/// Comprueba la descarga, la descomprime y la deja en su sitio de una vez.
fn abrir(a: &Archivo, gz: &Path, destino: &Path) -> Result<(), String> {
    let mut f = File::open(gz).map_err(|e| e.to_string())?;
    if huella(&mut f).and_then(|h| f.rewind().map(|()| h)).map_err(|e| e.to_string())? != a.huella { return Err("La descarga llegó dañada. Inténtalo otra vez".into()); }
    let tmp = destino.with_extension("nuevo");
    let r = volcar(flate2::read::GzDecoder::new(f), &tmp, a.abierto).and_then(|n| if n == a.abierto { std::fs::rename(&tmp, destino).map_err(|e| format!("No se pudo guardar: {e}")) } else { Err("El modelo no es el esperado".into()) });
    if r.is_err() { let _ = std::fs::remove_file(&tmp); }
    r
}
/// Escribe lo que salga de `de`, por partes. Si pasa de `tope` se deja: algo pequeño puede descomprimirse en muchísimo.
fn volcar(de: impl Read, destino: &Path, tope: u64) -> Result<u64, String> {
    let mut f = nuevo(destino)?;
    let n = std::io::copy(&mut de.take(tope + 1), &mut f).and_then(|n| f.sync_all().map(|()| n)).map_err(|e| format!("No se pudo leer o copiar: {e}"))?;
    if n > tope { Err(format!("Es demasiado grande: abierto pasa de {} MB", tope / 1_000_000)) } else { Ok(n) }
}
fn huella(f: &mut File) -> std::io::Result<String> {
    use blake2::{Blake2b512, Digest};
    let (mut h, mut b) = (Blake2b512::new(), vec![0; 64 << 10]);
    loop { match f.read(&mut b)? { 0 => break, n => h.update(&b[..n]) } }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

// ── Los que trae la persona ───────────────────────────────────────────────────
/// Los suyos empiezan así: no se confunden con los de la lista ni con un nombre reservado de Windows.
const PROPIO: &str = "mio-";
/// El mayor de los publicados ocupa 50 MB.
const TOPE: u64 = 200_000_000;
const PLAZO: Duration = Duration::from_secs(60);

fn vale(c: char) -> bool { c.is_alphanumeric() || " -_.()".contains(c) }
fn es_propio(archivo: &str) -> bool { archivo.starts_with(PROPIO) && Familia::de(archivo).is_some() && archivo.chars().all(vale) }
/// Al lado de cada uno, los idiomas que dijo entender: así la ventana no lo abre.
fn anexo(archivo: &str) -> String { format!("{archivo}.idiomas") }
/// Cómo se llama mientras se prueba.
pub const EN_PRUEBA: &str = "importando.tzf";

/// Lo que un modelo dice entender, por si trae algo que no es un idioma.
pub fn es_idioma(s: &str) -> bool { (1..=24).contains(&s.chars().count()) && s.chars().all(|c| c.is_alphanumeric() || "-_".contains(c)) }
/// Los importados que hay en el disco, por nombre.
pub fn propios(en: &Path) -> Vec<Propio> {
    let leer = |e: std::fs::DirEntry| {
        let (archivo, m) = (e.file_name().into_string().ok().filter(|n| es_propio(n))?, e.metadata().ok().filter(|m| m.is_file())?);
        let mut t = String::new();
        File::open(en.join(anexo(&archivo))).ok()?.take(8 << 10).read_to_string(&mut t).ok()?;
        let idiomas: Vec<String> = t.split(',').filter(|i| es_idioma(i)).map(String::from).collect();
        (!idiomas.is_empty()).then_some(Propio { archivo, idiomas, ocupa: m.len() })
    };
    let mut v: Vec<Propio> = std::fs::read_dir(en).into_iter().flatten().flatten().filter_map(leer).collect();
    v.sort_by(|a, b| a.archivo.cmp(&b.archivo));
    v
}
impl Propio { pub fn nombre(&self) -> &str { self.archivo.strip_prefix(PROPIO).and_then(|n| n.strip_suffix(".tzf")).unwrap_or(&self.archivo) } }

/// El nombre con que se guarda: el suyo sin carpetas, sin `.gz` y sin letras raras.
fn nombre_propio(p: &Path) -> Option<String> {
    let n = p.file_name()?.to_string_lossy().to_lowercase();
    let n = n.strip_suffix(".gz").unwrap_or(&n).strip_suffix(".tzf")?;
    let n: String = n.chars().map(|c| if vale(c) { c } else { '_' }).take(40).collect();
    (!n.trim().is_empty()).then(|| format!("{PROPIO}{}.tzf", n.trim()))
}
/// Copia un modelo del equipo a la carpeta de la app. `prueba` lo abre por primera vez, lejos de la ventana, y dice qué
/// idiomas entiende; si algo falla no queda nada.
pub fn importar(p: &Path, en: &Path, prueba: impl Fn() -> Result<Vec<String>, String>) -> Result<(), String> {
    let archivo = nombre_propio(p).ok_or("Tiene que ser un modelo de TinyASR: un archivo .tzf o .tzf.gz")?;
    let destino = en.join(&archivo);
    if destino.exists() { return Err("Ya importaste uno con ese nombre. Bórralo antes, o cámbiale el nombre al archivo".into()); }
    preparar(en)?;
    let tmp = en.join(EN_PRUEBA);
    let r = traer_de(p, &tmp).and_then(|()| if SILERO.esta(en) { Ok(()) } else { SILERO.bajar(en, &AtomicBool::new(false), |_| {}) }).and_then(|()| prueba()).and_then(|idiomas| {
        // Primero el anexo: un modelo a la vista siempre tiene el suyo.
        nuevo(&en.join(anexo(&archivo))).and_then(|mut f| f.write_all(idiomas.join(",").as_bytes()).and_then(|()| std::fs::rename(&tmp, &destino)).map_err(|e| format!("No se pudo guardar: {e}")))
    });
    if r.is_err() { for a in [EN_PRUEBA, &anexo(&archivo)] { let _ = std::fs::remove_file(en.join(a)); } sin_sobras(en); }
    r
}
fn traer_de(p: &Path, destino: &Path) -> Result<(), String> {
    // Una tubería o un dispositivo no se acabarían nunca.
    if !std::fs::metadata(p).is_ok_and(|m| m.is_file()) { return Err("No se pudo leer ese archivo".into()); }
    let mut f = File::open(p).map_err(|e| format!("No se pudo leer ese archivo: {e}"))?;
    let mut b = [0; 2];
    let gz = f.read_exact(&mut b).is_ok() && b == [0x1f, 0x8b];
    f.rewind().map_err(|e| e.to_string())?;
    if gz { volcar(flate2::read::GzDecoder::new(f), destino, TOPE) } else { volcar(f, destino, TOPE) }?;
    let mut b = [0; 4];
    let bien = File::open(destino).and_then(|mut f| f.read_exact(&mut b)).is_ok() && b.starts_with(b"TZF") && (b'1'..=b'7').contains(&b[3]);
    if bien { Ok(()) } else { Err("Ese archivo no es un modelo de TinyASR".into()) }
}
/// Abre el que se está importando en un proceso aparte: si está dañado o hecho con mala idea, el que se cae es ese.
pub fn probar() -> Result<Vec<String>, String> {
    let no = || "El modelo no se pudo abrir: está dañado o es de otra versión".to_string();
    let mut h = crate::sistema::orden(&crate::charla::orquesta::programa()).args(["dictar", PROBAR]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| format!("No se pudo probar: {e}"))?;
    // Mientras se tenga, el proceso sabe que la ventana sigue ahí.
    let (_vivo, desde) = (h.stdin.take(), Instant::now());
    loop {
        match h.try_wait() {
            Ok(Some(s)) if s.success() => break,
            Ok(None) if desde.elapsed() < PLAZO => std::thread::sleep(Duration::from_millis(50)),
            Ok(Some(_)) => return Err(no()),
            _ => { let _ = h.kill(); let _ = h.wait(); return Err("El modelo tarda demasiado en abrir".into()); }
        }
    }
    let mut t = String::new();
    h.stdout.take().ok_or_else(no)?.take(64 << 10).read_to_string(&mut t).map_err(|_| no())?;
    let v: Vec<String> = serde_json::from_str::<Vec<String>>(&t).map_err(|_| no())?.into_iter().filter(|i| es_idioma(i)).take(256).collect();
    if v.is_empty() { Err(no()) } else { Ok(v) }
}
pub const PROBAR: &str = "--probar";

#[cfg(test)]
mod pruebas {
    use super::*;
    fn carpeta_de(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("tlu-dictado-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    fn gz(b: &[u8]) -> Vec<u8> { let mut e = flate2::write::GzEncoder::new(vec![], Default::default()); e.write_all(b).unwrap(); e.finish().unwrap() }
    fn archivo(d: &Path, b: &[u8], abierto: u64) -> Archivo { std::fs::write(d.join("gz"), b).unwrap(); Archivo { nombre: "a", baja: b.len() as u64, abierto, huella: huella(&mut File::open(d.join("gz")).unwrap()).unwrap().leak() } }
    fn pon(a: &Archivo, d: &Path) { File::create(a.ruta(d)).unwrap().set_len(a.abierto).unwrap(); }
    fn hay(d: &Path) -> Vec<String> { let mut v: Vec<String> = std::fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect(); v.sort(); v }

    #[test]
    fn el_elegido_manda_si_entiende_el_idioma() {
        let p = [Propio { archivo: "mio-x.tzf".into(), idiomas: vec!["es".into(), "am".into()], ocupa: 1 }];
        let t = |m: &str, i: &str| toca(m, i, &p);
        // Sin elegir, como siempre: por el idioma.
        assert_eq!(t("por_idioma", "es").as_deref(), Some("en-es-it-pt.tzf"));
        assert_eq!(t("por_idioma", "en").as_deref(), Some("en-es-it-pt.tzf"));
        assert_eq!(t("en-ru-uk.tzf", "en").as_deref(), Some("en-ru-uk.tzf"));
        assert_eq!(t("en-ru-uk.tzf", "de").as_deref(), Some("fr-de.tzf"));
        assert_eq!(t("mio-x.tzf", "es").as_deref(), Some("mio-x.tzf"));
        assert_eq!(t("mio-x.tzf", "fr").as_deref(), Some("fr-de.tzf"));
        // Se borró por fuera, o nadie entiende ese idioma.
        assert_eq!(toca("mio-x.tzf", "es", &[]).as_deref(), Some("en-es-it-pt.tzf"));
        assert_eq!(t("por_idioma", "am"), None);
        for m in MODELOS { assert_eq!(m.voz.huella.len(), 128); assert!(m.idiomas.iter().all(|i| es_idioma(i)) && Familia::de(m.voz.nombre).is_some()); }
    }
    #[test]
    fn solo_entra_lo_que_coincide() {
        let d = carpeta_de("huella");
        let (b, dest) = (gz(b"hola"), d.join("a"));
        let mal = Archivo { huella: "00", ..archivo(&d, &b, 4) };
        assert!(abrir(&mal, &d.join("gz"), &dest).is_err());
        // Más grande de lo que dice ser: tampoco.
        assert!(abrir(&archivo(&d, &b, 3), &d.join("gz"), &dest).is_err());
        assert_eq!(hay(&d), ["gz"]);
        let bien = archivo(&d, &b, 4);
        abrir(&bien, &d.join("gz"), &dest).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"hola");
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&dest).unwrap().permissions()) & 0o777, 0o600);
        assert!(bien.esta(&d));
        std::fs::write(&dest, b"ho").unwrap();
        assert!(!bien.esta(&d));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn cancelar_no_deja_rastro() {
        let d = carpeta_de("corta");
        assert_eq!(MODELOS[0].bajar(&d, &AtomicBool::new(true), |_| {}), Err("Cancelado".into()));
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn al_borrar_se_queda_lo_compartido() {
        let d = carpeta_de("borra");
        for m in &MODELOS[..2] { pon(&m.voz, &d); }
        pon(&SILERO, &d);
        assert_eq!(MODELOS[0].falta(&d), 0);
        borrar("en-es-it-pt.tzf", &d).unwrap();
        assert!(!esta("en-es-it-pt.tzf", &d) && esta("fr-de.tzf", &d));
        assert_eq!(MODELOS[0].falta(&d), MODELOS[0].voz.baja);
        borrar("fr-de.tzf", &d).unwrap();
        assert_eq!(hay(&d), [""; 0]);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn importar_uno_y_que_no_pise_otro() {
        let (d, en) = (carpeta_de("importa"), carpeta_de("importados"));
        pon(&SILERO, &en);
        let (bien, mal) = (|| Ok(vec!["es".to_string(), "no-Bokmål".into()]), || Err::<Vec<String>, _>("no abre".to_string()));
        std::fs::write(d.join("Mi modelo;$(x).TZF.gz"), gz(b"TZF7 y lo demas")).unwrap();
        importar(&d.join("Mi modelo;$(x).TZF.gz"), &en, bien).unwrap();
        let v = propios(&en);
        assert_eq!(v, [Propio { archivo: "mio-mi modelo__(x).tzf".into(), idiomas: vec!["es".into(), "no-Bokmål".into()], ocupa: 15 }]);
        assert_eq!(v[0].nombre(), "mi modelo__(x)");
        assert!(esta(&v[0].archivo, &en) && rutas(&v[0].archivo, &en).is_some());
        let antes = hay(&en);
        assert!(importar(&d.join("Mi modelo;$(x).TZF.gz"), &en, bien).unwrap_err().starts_with("Ya importaste"));
        // Lo que no abre, lo que no es un modelo y lo que no es ni un archivo: sin rastro.
        for (n, b) in [("a.tzf", &b"TZF7"[..]), ("b.tzf", b"TZF9"), ("c.tzf", b""), ("d.tzf.gz", &gz(b"hola")), ("e.tzf.gz", &gz(b"TZF7 hola")[..12])] {
            std::fs::write(d.join(n), b).unwrap();
            assert!(importar(&d.join(n), &en, mal).is_err(), "{n}");
            assert_eq!(hay(&en), antes, "{n}");
        }
        for n in ["no-esta.tzf", "a.onnx", ".tzf", "..", "a.tzf.gz.sh"] { assert!(importar(&d.join(n), &en, bien).is_err(), "{n}"); }
        borrar(&v[0].archivo, &en).unwrap();
        assert_eq!(hay(&en), [""; 0]);
        for x in [d, en] { std::fs::remove_dir_all(x).unwrap(); }
    }
    #[test]
    fn una_bomba_no_llena_el_disco() {
        let d = carpeta_de("bomba");
        let b = gz(&vec![0; 5_000_000]);
        assert!(b.len() < 10_000);
        assert!(volcar(flate2::read::GzDecoder::new(&b[..]), &d.join("x"), 1_000_000).unwrap_err().starts_with("Es demasiado grande"));
        assert_eq!(std::fs::metadata(d.join("x")).unwrap().len(), 1_000_001);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn solo_se_abren_nombres_nuestros() {
        let d = Path::new("/x");
        for n in ["../mio-a.tzf", "mio-../a.tzf", "mio-a\\b.tzf", "/etc/passwd", "mio-a.onnx", "otro.tzf", "", "silero_vad.onnx"] { assert_eq!(rutas(n, d), None, "{n}"); assert!(!esta(n, d)); }
        assert!(rutas("mio-a.tzf", d).is_some() && rutas("fr-de.tzf", d).is_some());
    }
}
