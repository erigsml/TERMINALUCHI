//! Mods de Claude Code que trae Terminaluchi. Solo cambian cómo se ve, y solo en sus terminales:
//! se cargan con una variable de entorno, así que la configuración de Claude Code no se toca.
use crate::config::Config;
use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

/// Carpetas que Claude Code carga como mods en esa sesión.
pub const VARIABLE: &str = "CLAUDE_CODE_PLUGIN_DIRS";

struct Mod { nombre: &'static str, archivos: &'static [(&'static str, &'static [u8])] }
macro_rules! archivos {
    ($m:literal: $($a:literal),*) => { [$(($a, include_bytes!(concat!("../mods/", $m, "/", $a)) as &[u8])),*] };
}
#[rustfmt::skip]
static MODS: [Mod; 3] = [
    Mod { nombre: "lectura-clara", archivos: &archivos!("lectura-clara": ".claude-plugin/plugin.json", "hooks/hooks.json", "hooks/paletas.ts", "hooks/partes.ts", "hooks/register.tsx", "types/index.d.ts") },
    Mod { nombre: "image-preview", archivos: &archivos!("image-preview": ".claude-plugin/plugin.json", "LICENSE", "hooks/base64.d.ts", "hooks/chip.tsx", "hooks/hooks.json", "hooks/pixels.ts", "hooks/register.tsx", "hooks/window.ts", "types/index.d.ts") },
    Mod { nombre: "sub-meter", archivos: &archivos!("sub-meter": ".claude-plugin/plugin.json", "LICENSE", "hooks/hooks.json", "hooks/register.tsx", "types/index.d.ts") },
];
/// La paleta de «Lectura clara», para que el mod la lea.
pub const COLORES: &str = "TERMINALUCHI_COLORES";
static PALETA: parking_lot::Mutex<String> = parking_lot::Mutex::new(String::new());
pub fn paleta() -> String { PALETA.lock().clone() }
/// Un bit por mod, en el orden de `MODS`.
static PUESTOS: AtomicU8 = AtomicU8::new(0);

/// Toma de los ajustes cuáles van. Vale para las terminales que se abran después.
pub fn ajustar(c: &Config) {
    let v = [c.mod_lectura, c.mod_fotos, c.mod_uso];
    PUESTOS.store(v.iter().enumerate().fold(0, |b, (i, si)| b | (*si as u8) << i), Relaxed);
    c.mod_colores.clone_into(&mut PALETA.lock());
}
fn dir() -> std::path::PathBuf { crate::config::dir_datos().join("mods") }
/// Los deja en disco. Solo escribe lo que cambió: Claude Code vigila estas carpetas.
pub fn preparar() { escribir(&dir()); }
fn escribir(en: &Path) {
    for m in &MODS {
        for (a, b) in m.archivos {
            let p = en.join(m.nombre).join(a);
            if std::fs::read(&p).ok().as_deref() == Some(*b) { continue; }
            if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
            if let Err(e) = std::fs::write(&p, b) { eprintln!("no se pudo guardar el mod {}: {e}", m.nombre); }
        }
    }
}
/// Lo que va en `VARIABLE`; nada si están todos apagados.
pub fn carpetas() -> Option<String> { juntar(&dir(), PUESTOS.load(Relaxed)) }
fn juntar(en: &Path, puestos: u8) -> Option<String> {
    let v: Vec<_> = MODS.iter().enumerate().filter(|(i, _)| puestos & 1 << i != 0).map(|(_, m)| en.join(m.nombre)).filter(|d| d.is_dir()).collect();
    if v.is_empty() { return None; }
    std::env::join_paths(v).ok()?.into_string().ok()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    /// Cada opción de Ajustes tiene su paleta en el mod.
    #[test]
    fn las_paletas_existen() {
        let Some(crate::config::Tipo::Elige(v)) = crate::config::opcion("mod_colores").map(|o| &o.tipo) else { panic!() };
        let t = include_str!("../mods/lectura-clara/hooks/paletas.ts");
        for (k, _) in *v { assert!(t.contains(&format!("\n  {k}: {{")), "{k}"); }
    }
    #[test]
    fn se_escriben_y_se_eligen() {
        let d = std::env::temp_dir().join(format!("tlu-mods-{}", std::process::id()));
        assert_eq!(juntar(&d, 7), None, "sin escribir no hay nada que cargar");
        escribir(&d);
        for m in &MODS { for a in [".claude-plugin/plugin.json", "hooks/hooks.json", "hooks/register.tsx"] { assert!(d.join(m.nombre).join(a).is_file(), "{} {a}", m.nombre); } }
        let cuales = |b| juntar(&d, b).map(|s| std::env::split_paths(&s).map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>());
        assert_eq!(cuales(7).unwrap(), ["lectura-clara", "image-preview", "sub-meter"]);
        assert_eq!(cuales(5).unwrap(), ["lectura-clara", "sub-meter"]);
        assert_eq!(cuales(0), None);
        // Lo que ya está igual no se toca: si no, Claude Code los recargaría.
        let p = d.join("sub-meter/hooks/register.tsx");
        let antes = std::fs::metadata(&p).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        escribir(&d);
        assert_eq!(std::fs::metadata(&p).unwrap().modified().unwrap(), antes);
        let _ = std::fs::remove_dir_all(&d);
    }
}
