//! Los modelos que saben transcribir: cuáles hay, dónde quedan y cómo se bajan.
//! Para sumar uno basta una fila en `MODELOS`; si es de otra familia, también su `Motor` en `motor.rs`.
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

/// Con qué biblioteca se lee el modelo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Familia { TinyAsr }

#[derive(Debug, PartialEq)]
pub struct Archivo {
    pub nombre: &'static str,
    remoto: &'static str,
    /// Lo que pesa la descarga, comprimida, y ya abierto.
    baja: u64,
    abierto: u64,
    /// BLAKE2b de la descarga: si no coincide, no se usa.
    huella: &'static str,
}
#[derive(Debug, PartialEq)]
pub struct Modelo { pub nombre: &'static str, pub familia: Familia, pub idiomas: &'static [&'static str], pub voz: Archivo, /** Distingue la voz del silencio. Lo comparten varios modelos. */ pub silencio: &'static Archivo }

/// Siempre la misma versión: lo que se publique después no llega solo.
const TINYASR: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/";
static SILERO: Archivo = Archivo { nombre: "silero_vad.onnx", remoto: "silero_vad.onnx.gz", baja: 1_936_861, abierto: 2_204_103, huella: "4b333806742970f7e23e023a05728d6dca53e156518c1de0706168ef9e85e08cd08df8535e7545003773c3fd2cfcc6159522dbe5b2e592a1e063120084880e9e" };
#[rustfmt::skip]
pub static MODELOS: &[Modelo] = &[
    Modelo { nombre: "Español, inglés, portugués e italiano", familia: Familia::TinyAsr, idiomas: &["es", "en", "pt", "it"], silencio: &SILERO,
        voz: Archivo { nombre: "en-es-it-pt.tzf", remoto: "en-es-it-pt.tzf.gz", baja: 32_201_841, abierto: 36_923_569, huella: "0cb5c27d786db906e2b75903db32430b9f6e09940caeff551815ebb8e768157fa72438ed05fa6a651f0a2f3dce7b776b441d6e010bbb0bb395a6895dfddf8941" } },
    Modelo { nombre: "Francés y alemán", familia: Familia::TinyAsr, idiomas: &["fr", "de"], silencio: &SILERO,
        voz: Archivo { nombre: "fr-de.tzf", remoto: "fr-de.tzf.gz", baja: 32_274_593, abierto: 37_013_290, huella: "ae63cdd50b832e884240e69ba91776dbee46b90912745986554220476343faeb6a395bb910cd059db248eaa4f675ebf5af7e993d2464fa5277642c443ac52e38" } },
];

pub fn para(idioma: &str) -> Option<&'static Modelo> { MODELOS.iter().find(|m| m.idiomas.contains(&idioma)) }
pub fn carpeta() -> PathBuf { crate::config::dir_datos().join("dictado") }

impl Archivo {
    pub fn ruta(&self, en: &Path) -> PathBuf { en.join(self.nombre) }
    fn esta(&self, en: &Path) -> bool { std::fs::metadata(self.ruta(en)).is_ok_and(|m| m.len() == self.abierto) }
}
impl Modelo {
    fn archivos(&self) -> [&Archivo; 2] { [&self.voz, self.silencio] }
    pub fn esta(&self, en: &Path) -> bool { self.archivos().iter().all(|a| a.esta(en)) }
    /// Lo que falta por bajar.
    pub fn falta(&self, en: &Path) -> u64 { self.archivos().iter().filter(|a| !a.esta(en)).map(|a| a.baja).sum() }
    /// Lo que ocupa en el disco.
    pub fn ocupa(&self) -> u64 { self.archivos().iter().map(|a| a.abierto).sum() }

    /// Baja lo que falte. `avanza` recibe los bytes que van; con `corta` se deja a medias, sin rastro.
    pub fn bajar(&self, en: &Path, corta: &AtomicBool, avanza: impl Fn(u64)) -> Result<(), String> {
        std::fs::create_dir_all(en).map_err(|e| format!("No se pudo crear la carpeta: {e}"))?;
        let mut antes = 0;
        for a in self.archivos().into_iter().filter(|a| !a.esta(en)) {
            let gz = en.join(format!("{}.baja", a.nombre));
            let r = traer(a, &gz, corta, |n| avanza(antes + n)).and_then(|()| abrir(a, &gz, &a.ruta(en)));
            let _ = std::fs::remove_file(&gz);
            r?;
            antes += a.baja;
        }
        Ok(())
    }
    pub fn borrar(&self, en: &Path) -> std::io::Result<()> {
        std::fs::remove_file(self.voz.ruta(en))?;
        if MODELOS.iter().any(|m| m.silencio == self.silencio && m.voz.esta(en)) { return Ok(()); }
        std::fs::remove_file(self.silencio.ruta(en))
    }
}

/// Con el `curl` que ya traen Windows y Linux: así el programa no carga con una biblioteca de red.
fn traer(a: &Archivo, gz: &Path, corta: &AtomicBool, avanza: impl Fn(u64)) -> Result<(), String> {
    let mut c = crate::sistema::orden("curl");
    c.args(["-q", "-fsSL", "--proto", "=https", "--proto-redir", "=https", "--connect-timeout", "20", "--speed-limit", "1000", "--speed-time", "30", "-o"]).arg(gz).arg(format!("{TINYASR}{}", a.remoto));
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
    let b = std::fs::read(gz).map_err(|e| e.to_string())?;
    if huella(&b) != a.huella { return Err("La descarga llegó dañada. Inténtalo otra vez".into()); }
    let mut v = Vec::with_capacity(a.abierto as usize);
    flate2::read::GzDecoder::new(&b[..]).take(a.abierto + 1).read_to_end(&mut v).map_err(|e| e.to_string())?;
    if v.len() as u64 != a.abierto { return Err("El modelo no es el esperado".into()); }
    let tmp = destino.with_extension("nuevo");
    std::fs::write(&tmp, v).and_then(|()| std::fs::rename(&tmp, destino)).map_err(|e| { let _ = std::fs::remove_file(&tmp); format!("No se pudo guardar: {e}") })
}
fn huella(b: &[u8]) -> String {
    use blake2::{Blake2b512, Digest};
    Blake2b512::digest(b).iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::io::Write;
    fn carpeta_de(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("tlu-dictado-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    fn gz(b: &[u8]) -> Vec<u8> { let mut e = flate2::write::GzEncoder::new(vec![], Default::default()); e.write_all(b).unwrap(); e.finish().unwrap() }
    fn archivo(b: &[u8], abierto: u64) -> Archivo { Archivo { nombre: "a", remoto: "", baja: b.len() as u64, abierto, huella: huella(b).leak() } }

    #[test]
    fn cada_idioma_de_ajustes_tiene_su_modelo() {
        let Some(crate::config::Tipo::Elige(v)) = crate::config::opcion("dictado_idioma").map(|o| &o.tipo) else { panic!() };
        for (k, _) in *v { assert!(para(k).is_some(), "{k}"); }
        assert_eq!(para("xx"), None);
        for m in MODELOS { for a in m.archivos() { assert_eq!(a.huella.len(), 128); } }
    }
    #[test]
    fn solo_entra_lo_que_coincide() {
        let d = carpeta_de("huella");
        let (b, dest) = (gz(b"hola"), d.join("a"));
        std::fs::write(d.join("gz"), &b).unwrap();
        let mal = Archivo { huella: "00", ..archivo(&b, 4) };
        assert!(abrir(&mal, &d.join("gz"), &dest).is_err());
        // Más grande de lo que dice ser: tampoco.
        assert!(abrir(&archivo(&b, 3), &d.join("gz"), &dest).is_err());
        assert!(!dest.exists());
        let bien = archivo(&b, 4);
        abrir(&bien, &d.join("gz"), &dest).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"hola");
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
        let pon = |a: &Archivo| std::fs::File::create(a.ruta(&d)).unwrap().set_len(a.abierto).unwrap();
        for m in MODELOS { pon(&m.voz); }
        pon(&SILERO);
        assert_eq!(MODELOS[0].falta(&d), 0);
        MODELOS[0].borrar(&d).unwrap();
        assert!(!MODELOS[0].esta(&d) && MODELOS[1].esta(&d));
        assert_eq!(MODELOS[0].falta(&d), MODELOS[0].voz.baja);
        MODELOS[1].borrar(&d).unwrap();
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0);
        std::fs::remove_dir_all(d).unwrap();
    }
}
