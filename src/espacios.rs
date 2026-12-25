//! Espacios de trabajo: las carpetas de un proyecto que se abren juntas.
//! Se leen de ~/.config/terminaluchi/espacios/*.yaml y también de las «launch configurations» de Warp.
use crate::config::home;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sitio { pub carpeta: PathBuf, pub orden: Option<String> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Espacio {
    pub nombre: String,
    pub color: Option<u8>,
    /// Color exacto, si se eligió uno (`color: "#rrggbb"`).
    pub tono: Option<u32>,
    pub archivo: Option<PathBuf>,
    /// Lo que va en grande: normalmente el agente.
    pub principal: Sitio,
    /// Las terminales del panel de abajo.
    pub abajo: Vec<Sitio>,
}
impl Espacio {
    /// Carpetas sin repetir, empezando por la principal.
    pub fn carpetas(&self) -> Vec<PathBuf> {
        let mut v = vec![self.principal.carpeta.clone()];
        for s in &self.abajo { if !v.contains(&s.carpeta) { v.push(s.carpeta.clone()); } }
        v
    }
}

pub fn dir() -> PathBuf { crate::config::dir_config().join("espacios") }
/// `--add-dir` para cada carpeta que no sea la actual: así Claude Code conoce el proyecto entero.
pub fn add_dir(carpetas: &[PathBuf], actual: &Path, shell: crate::shell::Shell) -> String {
    carpetas.iter().filter(|c| *c != actual).map(|c| format!(" --add-dir {}", shell.citar(&c.to_string_lossy()))).collect()
}
fn ruta(s: &str) -> PathBuf {
    match s.strip_prefix('~') { Some(r) => home().join(r.trim_start_matches('/')), None => s.into() }
}
fn color(s: &str) -> Option<u8> {
    Some(match s.to_lowercase().as_str() { "blue" | "azul" | "cyan" | "celeste" => 0, "green" | "verde" => 1, "yellow" | "amarillo" => 2, "orange" | "naranja" => 3, "red" | "rojo" => 4, "pink" | "rosa" => 5, "magenta" | "purple" | "morado" => 6, "gray" | "gris" | "white" | "black" => 7, _ => return None })
}

/// Lector del subconjunto de YAML que usan estos archivos (el nuestro y el de Warp).
pub fn leer(t: &str) -> Option<Espacio> {
    let mut tono = None;
    let (mut nombre, mut col, mut agente) = (String::new(), None, Some("claude".to_string()));
    let mut sitios: Vec<Sitio> = vec![];
    let (mut warp, mut en_carpetas, mut sigue) = (false, false, false);
    for l in t.lines() {
        let mut s = l.trim();
        if s.is_empty() || s == "---" || s.starts_with('#') { continue; }
        let lista = s.starts_with("- ");
        while let Some(r) = s.strip_prefix("- ") { s = r.trim_start(); }
        let limpio = |v: &str| { let v = v.trim(); let v = if v.starts_with(['"', '\'']) { v } else { v.split(" #").next().unwrap_or(v).trim() }; v.trim_matches(['"', '\'']).to_string() };
        let clave = s.split_once(':').filter(|(k, v)| !k.is_empty() && k.chars().all(|c| c.is_alphanumeric() || c == '_') && (v.is_empty() || v.starts_with(' ')));
        let Some((k, v)) = clave else {
            // Una línea sin clave es una carpeta de la lista o la continuación de un comando largo.
            if lista && en_carpetas { sitios.push(Sitio { carpeta: ruta(&limpio(s)), orden: None }); sigue = false; }
            else if sigue { if let Some(o) = sitios.last_mut().and_then(|x| x.orden.as_mut()) { o.push(' '); o.push_str(&limpio(s)); } }
            continue;
        };
        let v = limpio(v);
        sigue = false;
        match k {
            "name" | "nombre" => if nombre.is_empty() { nombre = v },
            "color" => if col.is_none() { tono = v.strip_prefix('#').filter(|h| h.len() == 6).and_then(|h| u32::from_str_radix(h, 16).ok()); col = color(&v) },
            "agente" => agente = if v.is_empty() || v == "ninguno" { None } else { Some(v) },
            "carpetas" | "folders" => en_carpetas = true,
            "cwd" => { warp = true; sitios.push(Sitio { carpeta: ruta(&v), orden: None }); }
            "exec" | "comando" => if let Some(x) = sitios.last_mut() {
                x.orden = Some(match x.orden.take() { Some(o) => format!("{o} && {v}"), None => v });
                sigue = true;
            },
            _ => {}
        }
        if !matches!(k, "carpetas" | "folders" | "comando") { en_carpetas = false; }
    }
    if nombre.is_empty() || sitios.is_empty() { return None; }
    if warp {
        // En grande va el panel del agente; el resto, abajo.
        let i = sitios.iter().position(|s| s.orden.as_deref().is_some_and(|o| crate::agentes::AGENTES.iter().any(|a| a.bins.iter().any(|b| o.split_whitespace().next() == Some(b))))).unwrap_or(0);
        let principal = sitios.remove(i);
        return Some(Espacio { nombre, color: col, tono, archivo: None, principal, abajo: sitios });
    }
    let raiz = sitios[0].carpeta.clone();
    let todas: Vec<PathBuf> = sitios.iter().map(|s| s.carpeta.clone()).collect();
    let orden = agente.map(|a| if a == "claude" { a + &add_dir(&todas, &raiz, crate::shell::preferida()) } else { a });
    Some(Espacio { nombre, color: col, tono, archivo: None, principal: Sitio { carpeta: raiz, orden }, abajo: sitios })
}

pub fn todos() -> Vec<Espacio> {
    let mut v: Vec<Espacio> = vec![];
    // Los de la Terminaluchi de siempre también valen; si se cambian aquí, se guardan aparte.
    for d in [dir(), crate::config::dir_config().with_file_name("terminaluchi").join("espacios"), home().join(".local/share/warp-terminal/launch_configurations")] {
        let Ok(r) = std::fs::read_dir(d) else { continue };
        let mut fs: Vec<PathBuf> = r.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "yaml" || e == "yml")).collect();
        fs.sort();
        for e in fs.iter().filter_map(|p| leer(&std::fs::read_to_string(p).ok()?).map(|e| Espacio { archivo: Some(p.clone()), ..e })) { if !v.iter().any(|x| x.nombre == e.nombre) { v.push(e); } }
    }
    v
}

/// Escribe un proyecto. Si se editaba uno propio, va al mismo archivo y conserva los comandos de cada carpeta;
/// los de Warp no se tocan: se guarda una copia nuestra, que tiene prioridad.
pub fn escribir(original: Option<&Espacio>, nombre: &str, tono: Option<u32>, agente: Option<&str>, carpetas: &[PathBuf]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir())?;
    let p = original.and_then(|e| e.archivo.clone()).filter(|p| p.starts_with(dir())).unwrap_or_else(|| {
        let f: String = nombre.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
        (0..).map(|n| dir().join(if n == 0 { format!("{f}.yaml") } else { format!("{f}-{n}.yaml") })).find(|p| !p.exists()).unwrap()
    });
    let sin = |s: &str| s.replace(['"', '\n'], "");
    let mut t = format!("# Proyecto de Terminaluchi. Se abre con Ctrl+Mayús+L o desde el botón +.\nnombre: \"{}\"\n", sin(nombre));
    if let Some(c) = tono { t += &format!("color: \"#{c:06x}\"\n"); }
    t += &format!("agente: {}\ncarpetas:            # el agente conoce todas; cada una tiene su terminal abajo\n", agente.unwrap_or("ninguno"));
    for c in carpetas {
        t += &match c.strip_prefix(home()) { Ok(r) => format!("  - \"~/{}\"\n", r.display()), Err(_) => format!("  - \"{}\"\n", c.display()) };
        if let Some(o) = original.and_then(|e| e.abajo.iter().find(|s| s.carpeta == *c)).and_then(|s| s.orden.as_ref()) { t += &format!("    comando: {}\n", o.replace('\n', " ")); }
    }
    if !t.contains("    comando:") { t += "    # comando: npm run dev      ← opcional: se ejecuta solo en la carpeta de arriba\n"; }
    crate::uso::guardar(&p, t.as_bytes());
    if p.exists() { Ok(()) } else { Err(std::io::ErrorKind::Other.into()) }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn warp() {
        let e = leer("---\nname: Tienda\nwindows:\n- tabs:\n  - title: Tienda\n    color: green\n    layout:\n      panes:\n      - cwd: /g/back\n        commands:\n        - exec: claude --add-dir ../front --add-dir\n            ../admin\n      - split_direction: vertical\n        panes:\n        - cwd: /g/back\n        - cwd: /g/front\n").unwrap();
        assert_eq!(e.principal.orden.as_deref(), Some("claude --add-dir ../front --add-dir ../admin"));
        assert_eq!((e.nombre.as_str(), e.color, e.abajo.len(), e.carpetas().len()), ("Tienda", Some(1), 2, 2));
    }
    #[test]
    fn propio() {
        let e = leer("nombre: Mi web # x\ncolor: rojo\nagente: claude  # o codex\ncarpetas:   # todas\n  - /g/a\n    comando: npm run dev\n  - /g/b c\n").unwrap();
        assert_eq!(e.principal.orden.as_deref(), Some("claude --add-dir '/g/b c'"));
        assert_eq!(e.abajo, vec![Sitio { carpeta: "/g/a".into(), orden: Some("npm run dev".into()) }, Sitio { carpeta: "/g/b c".into(), orden: None }]);
    }
}
