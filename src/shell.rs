//! Las shells que se pueden abrir. En Linux, bash; en Windows, PowerShell, Git Bash y WSL.
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shell { Bash, PowerShell, GitBash, Wsl }
pub const TODAS: [Shell; 4] = [Shell::Bash, Shell::PowerShell, Shell::GitBash, Shell::Wsl];

impl Shell {
    /// Cómo se guarda en config.toml y en las pestañas.
    pub fn clave(self) -> &'static str { ["bash", "powershell", "gitbash", "wsl"][self as usize] }
    /// ¿Sabe quedarse cargada, esperando a que se abra una pestaña?
    pub fn con_reserva(self) -> bool { matches!(self, Shell::Bash | Shell::PowerShell) }
    pub fn nombre(self) -> &'static str { ["bash", "PowerShell", "Git Bash", "WSL"][self as usize] }
    pub fn de(s: &str) -> Option<Shell> { TODAS.into_iter().find(|x| x.clave() == s) }
    /// Donde recuerda los comandos usados: cada shell tiene los suyos.
    pub fn memoria(self) -> &'static str { ["comandos.txt", "comandos-powershell.txt", "comandos-gitbash.txt", "comandos-wsl.txt"][self as usize] }

    /// Escribe una ruta o un texto como un solo argumento.
    pub fn citar(self, s: &str) -> String {
        let s = if self == Shell::Wsl { a_wsl(s) } else { s.to_string() };
        if s.chars().all(|c| c.is_alphanumeric() || "/._-+~@%".contains(c)) && !(self == Shell::PowerShell && s.starts_with(['@', '%'])) { return s; }
        if self == Shell::PowerShell {
            // Para PowerShell, las comillas tipográficas también cierran.
            let mut r = String::from("'");
            for c in s.chars() { if matches!(c, '\'' | '\u{2018}'..='\u{201b}') { r.push(c); } r.push(c); }
            return r + "'";
        }
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

static INSTALADAS: std::sync::OnceLock<Vec<Shell>> = std::sync::OnceLock::new();
/// Posición en `TODAS`; fuera de rango es que no se ha elegido ninguna.
static PREFERIDA: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(usize::MAX);
/// Las que se ofrecen en el menú. Preguntarle a WSL tarda: hasta que conteste, no sale.
pub fn disponibles() -> Vec<Shell> { INSTALADAS.get().cloned().unwrap_or_else(|| vec![preferida()]) }
/// Con la que se abren las terminales nuevas.
pub fn preferida() -> Shell { TODAS.get(PREFERIDA.load(std::sync::atomic::Ordering::Relaxed)).copied().unwrap_or(if cfg!(windows) { Shell::PowerShell } else { Shell::Bash }) }
/// Usa la que pide la configuración, si está instalada.
pub fn preferir(clave: &str) {
    #[cfg(unix)]
    let _ = clave;
    #[cfg(windows)]
    if let Some(s) = Shell::de(clave).filter(|s| programa(*s).is_some()) { PREFERIDA.store(s as usize, std::sync::atomic::Ordering::Relaxed); }
}
/// Toma la de la configuración y busca las demás sin hacer esperar.
pub fn preparar(clave: &str) {
    preferir(clave);
    #[cfg(windows)]
    {
        std::thread::spawn(|| { let _ = INSTALADAS.set([Shell::PowerShell, Shell::GitBash, Shell::Wsl].into_iter().filter(|s| programa(*s).is_some() && (*s != Shell::Wsl || hay_linux())).collect()); });
    }
}
/// wsl.exe viene con Windows aunque no haya ninguna distribución instalada.
#[cfg(windows)]
fn hay_linux() -> bool {
    let Some(p) = programa(Shell::Wsl) else { return false };
    crate::sistema::orden(&p.to_string_lossy()).args(["-l", "-q"]).env("WSL_UTF8", "1").output().is_ok_and(|o| o.status.success() && o.stdout.iter().any(|c| c.is_ascii_alphanumeric()))
}

/// Busca un programa por su nombre, solo en las carpetas del PATH con ruta completa.
#[cfg(windows)]
pub fn en_path(n: &str) -> Option<PathBuf> {
    if n.contains(['/', '\\', ':']) { return None; }
    std::env::split_paths(&std::env::var_os("PATH")?).filter(|d| d.is_absolute()).map(|d| d.join(n)).find(|p| p.is_file())
}
#[cfg(windows)]
pub fn programa(s: Shell) -> Option<PathBuf> {
    let var = |v: &str, r: &str| std::env::var_os(v).map(|d| PathBuf::from(d).join(r)).filter(|p| p.exists());
    match s {
        Shell::Bash => None,
        Shell::PowerShell => en_path("pwsh.exe").or_else(|| var("ProgramFiles", r"PowerShell\7\pwsh.exe")).or_else(|| var("SystemRoot", r"System32\WindowsPowerShell\v1.0\powershell.exe")),
        // No sirve cualquier «bash.exe» del PATH: el de System32 es el de WSL.
        Shell::GitBash => var("ProgramFiles", r"Git\bin\bash.exe").or_else(|| var("LOCALAPPDATA", r"Programs\Git\bin\bash.exe"))
            .or_else(|| en_path("git.exe")?.ancestors().skip(1).take(4).map(|d| d.join(r"bin\bash.exe")).find(|p| p.exists() && p.parent().and_then(Path::parent).is_some_and(|g| g.join("usr").is_dir()))),
        Shell::Wsl => var("SystemRoot", r"System32\wsl.exe"),
    }
}

/// `C:\Users\x` → `/mnt/c/Users/x`; `\\wsl.localhost\Ubuntu\home` → `/home`.
#[cfg_attr(unix, allow(dead_code))]
fn a_wsl(s: &str) -> String {
    let b = s.as_bytes();
    if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b.get(2), None | Some(b'\\' | b'/')) {
        return format!("/mnt/{}{}", (b[0] as char).to_ascii_lowercase(), s[2..].replace('\\', "/"));
    }
    if let Some(r) = s.strip_prefix(r"\\wsl.localhost\").or_else(|| s.strip_prefix(r"\\wsl$\")) { return match r.split_once('\\') { Some((_, r)) => format!("/{}", r.replace('\\', "/")), None => "/".into() }; }
    s.into()
}
/// La carpeta que anuncia la shell, como ruta de Windows. Cualquier programa puede anunciar una, así que
/// las de red se descartan: solo mirarlas mandaría tus credenciales a ese equipo.
fn a_windows(s: &str) -> Option<String> {
    let unidad = |r: &str| {
        let b = r.as_bytes();
        (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b.get(2), None | Some(b'\\' | b'/')))
            .then(|| format!("{}:\\{}", (b[0] as char).to_ascii_uppercase(), r[2..].trim_start_matches(['\\', '/']).replace('/', "\\")))
    };
    let montada = |r: &str| { let (l, r) = r.split_once('/').unwrap_or((r, "")); if l.len() == 1 { unidad(&format!("{l}:/{r}")) } else { None } };
    if let Some(r) = s.strip_prefix("wsl://") {
        let (d, r) = r.split_once('/')?;
        if d.is_empty() || d.starts_with('.') || !d.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) { return None; }
        if let Some(w) = r.strip_prefix("mnt/").and_then(montada) { return Some(w); }
        return Some(format!(r"\\wsl.localhost\{d}\{}", r.trim_start_matches('/').replace('/', "\\")));
    }
    unidad(s.strip_prefix('/').unwrap_or(s)).or_else(|| montada(s.strip_prefix('/')?))
}
/// ¿Está `d` en la carpeta `c`, o es ella misma? Windows no distingue mayúsculas; dentro de WSL sí cuentan.
pub fn contiene(c: &Path, d: &Path) -> bool {
    if d.starts_with(c) { return true; }
    if !cfg!(windows) || c.as_os_str().is_empty() || c.to_string_lossy().starts_with(r"\\") { return false; }
    let bajo = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
    bajo(d).starts_with(bajo(c))
}
/// Carpeta que anunció la shell con OSC 7.
pub fn carpeta(r: &str) -> Option<PathBuf> {
    // Se acepta tanto una ruta simple como file://equipo/ruta
    let r = r.strip_prefix("file://").map(|x| x.find('/').map(|i| &x[i..]).unwrap_or("/")).unwrap_or(r);
    if cfg!(windows) { a_windows(r).map(PathBuf::from) } else { r.starts_with('/').then(|| r.into()) }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn rutas_de_ida_y_vuelta() {
        let w = |s| a_windows(s);
        assert_eq!(w("C:/Users/ana").as_deref(), Some(r"C:\Users\ana"));
        assert_eq!(w(r"d:\").as_deref(), Some(r"D:\"));
        assert_eq!(w("/c/Users").as_deref(), Some(r"C:\Users"));
        assert_eq!(w("/C:/Users").as_deref(), Some(r"C:\Users"));
        assert_eq!(w("wsl://Ubuntu-24.04/home/ana").as_deref(), Some(r"\\wsl.localhost\Ubuntu-24.04\home\ana"));
        assert_eq!(w("wsl://Ubuntu/mnt/c/x").as_deref(), Some(r"C:\x"));
        // Nada de equipos de la red.
        for s in ["//malo/x", r"\\malo\x", "/", "wsl:///x", r"wsl://a\b/x", "wsl://../x", "relativa"] { assert_eq!(w(s), None, "{s}"); }
        assert_eq!(a_wsl(r"C:\Mis cosas"), "/mnt/c/Mis cosas");
        assert_eq!(a_wsl(r"\\wsl.localhost\Ubuntu\home\ana"), "/home/ana");
    }
    #[test]
    fn dentro_de_una_carpeta() {
        let c = |a: &str, b: &str| contiene(Path::new(a), Path::new(b));
        assert!(c("/r/App", "/r/App/src") && c("/r/App", "/r/App") && !c("/r/App", "/r/App2") && !c("/r/App/src", "/r/App"));
        assert_eq!(c("/r/App", "/r/app/src"), cfg!(windows));
        #[cfg(windows)]
        assert!(c(r"C:\Mis Ñandúes", r"c:\mis ñandúes\src") && !c(r"\\wsl.localhost\U\App", r"\\wsl.localhost\U\app"));
    }
    #[test]
    fn comillas() {
        assert_eq!(Shell::Bash.citar("it's"), r"'it'\''s'");
        assert_eq!(Shell::PowerShell.citar("it's $x"), "'it''s $x'");
        assert_eq!(Shell::PowerShell.citar("a\u{2019};b"), "'a\u{2019}\u{2019};b'");
        assert_eq!(Shell::Wsl.citar(r"C:\a b"), "'/mnt/c/a b'");
    }
}
