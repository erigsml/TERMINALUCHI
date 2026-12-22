//! Configuración: ~/.config/terminaluchi/config.toml (formato simple `clave = valor`).
use std::path::PathBuf;

pub struct Config {
    pub fuente: String,
    pub fuente_ui: String,
    pub tamano: f32,
    pub historial: usize,
    pub ancho_barra: f32,
    pub avisos: bool,
    pub tema: String,
    pub cursor: String,
    pub atenuar: bool,
    pub respira: bool,
    pub confirmar: bool,
    pub restaurar: bool,
    /// Shell de las terminales nuevas. Solo se elige en Windows.
    pub shell: String,
    pub atajos: crate::atajos::Atajos,
}

pub fn home() -> PathBuf {
    if cfg!(windows) { return PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_else(|| "C:\\".into())); }
    PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| "/".into()))
}
fn xdg(var: &str, def: &str) -> PathBuf {
    // En Windows todo va en %LOCALAPPDATA%\Terminaluchi, menos la configuración, que está donde en Linux.
    if let Some(d) = std::env::var_os("LOCALAPPDATA").filter(|_| cfg!(windows) && def != ".config") {
        let p = PathBuf::from(d).join("Terminaluchi").join(if def == ".cache" { "cache" } else { "datos" });
        let _ = std::fs::create_dir_all(&p);
        return p;
    }
    let p = std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(def)).join("terminaluchi");
    let _ = std::fs::create_dir_all(&p);
    p
}
pub fn dir_config() -> PathBuf { xdg("XDG_CONFIG_HOME", ".config") }
pub fn dir_cache() -> PathBuf { xdg("XDG_CACHE_HOME", ".cache") }
pub fn dir_estado() -> PathBuf { xdg("XDG_STATE_HOME", ".local/state") }
pub fn dir_datos() -> PathBuf { xdg("XDG_DATA_HOME", ".local/share") }

const DEFECTO: &str = r##"# Terminaluchi. Casi todo se cambia desde Ajustes (Ctrl+,); aquí queda guardado.
fuente = "JetBrains Mono"
fuente_ui = "Inter"
tamano = 13              # tamaño del texto de la terminal
tema = "Medianoche"      # también sirven los temas .yaml de Warp en ./temas/
cursor = "barra"         # barra, bloque o linea
confirmar = true         # preguntar antes de cerrar algo que sigue en marcha
respira = true           # el cursor se encoge hacia el centro cuando no escribes
atenuar = true           # apagar un poco los paneles que no estás usando
historial = 5000         # líneas que recuerda cada terminal (más líneas = más RAM)
avisos = true            # avisar cuando un agente termina o te espera
restaurar = true         # volver a abrir las pestañas de la última vez
"##;

impl Config {
    pub fn cargar() -> Self {
        let mut c = Config { fuente: "JetBrains Mono".into(), fuente_ui: "Inter".into(), tamano: 13.0, historial: 5000, ancho_barra: 236.0, avisos: true, tema: "Medianoche".into(), cursor: "barra".into(), atenuar: true, respira: true, confirmar: true, restaurar: true, shell: "powershell".into(), atajos: Default::default() };
        let ruta = dir_config().join("config.toml");
        let _ = std::fs::create_dir_all(crate::tema::dir_temas());
        let txt = match std::fs::read_to_string(&ruta) { Ok(t) => t, Err(_) => { let _ = std::fs::write(&ruta, format!("{DEFECTO}{}", if cfg!(windows) { "shell = \"powershell\"     # powershell, gitbash o wsl\n" } else { "" })); return c; } };
        for l in txt.lines() {
            let Some((k, v)) = l.split_once('=') else { continue };
            let v = v.trim();
            // Con comillas se toma lo que hay dentro; sin comillas, hasta el comentario.
            let v = match v.strip_prefix('"') { Some(r) => r.split('"').next().unwrap_or(""), None => v.split('#').next().unwrap_or("").trim() };
            let num = v.parse::<f32>().ok();
            match k.trim() {
                "fuente" if !v.is_empty() => c.fuente = v.into(),
                "fuente_ui" if !v.is_empty() => c.fuente_ui = v.into(),
                "tamano" => if let Some(n) = num { c.tamano = n.clamp(7.0, 40.0) },
                "historial" => if let Some(n) = num { c.historial = (n as usize).clamp(100, 100_000) },
                "tema" => c.tema = v.into(),
                "cursor" => c.cursor = v.into(),
                "confirmar" => c.confirmar = v == "true",
                "respira" => c.respira = v == "true",
                "atenuar" => c.atenuar = v == "true",
                "avisos" => c.avisos = v == "true",
                "restaurar" => c.restaurar = v == "true",
                "shell" => c.shell = v.into(),
                k => if let Some(a) = k.strip_prefix("atajo.") { c.atajos.poner(a, v) },
            }
        }
        c
    }
}

/// Cambia una sola clave de config.toml respetando el resto del archivo y sus comentarios.
pub fn guardar_clave(clave: &str, valor: &str) {
    let ruta = dir_config().join("config.toml");
    let txt = std::fs::read_to_string(&ruta).unwrap_or_default();
    let mut hecho = false;
    let mut v: Vec<String> = txt.lines().map(|l| {
        if l.split_once('=').is_some_and(|(k, _)| k.trim() == clave) {
            hecho = true;
            let com = l.split_once(" #").filter(|(a, _)| a.matches('"').count() % 2 == 0).map(|(_, c)| format!("  #{c}")).unwrap_or_default();
            format!("{clave} = {valor}{com}")
        } else { l.into() }
    }).collect();
    if !hecho { v.push(format!("{clave} = {valor}")); }
    crate::uso::guardar(&ruta, (v.join("\n") + "\n").as_bytes());
}
