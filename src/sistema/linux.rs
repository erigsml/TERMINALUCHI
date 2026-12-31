use super::Escucha;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;

/// Antes de nada: pocas arenas de malloc, que con tantos hilos pequeños se desperdicia memoria.
pub fn preparar() {
    unsafe {
        libc::mallopt(libc::M_ARENA_MAX, 2);
        // Lo grande (una foto abierta) se pide aparte y vuelve al sistema en cuanto se suelta. Sin esto, el límite
        // crece solo y lo que usan los demás hilos se queda retenido: `malloc_trim` no llega hasta ahí.
        libc::mallopt(libc::M_MMAP_THRESHOLD, 1 << 20);
    }
}
/// El escritorio conserva lo que se le entregó: aquí no hace falta.
pub fn pide_pintar(_: &winit::window::Window) -> bool { false }
/// A la papelera del escritorio, de donde se pueden recuperar.
pub fn papelera(v: &[PathBuf]) -> Result<(), String> {
    let o = Command::new("gio").arg("trash").arg("--").args(v).output().map_err(|_| "Hace falta «gio», que viene con GLib".to_string())?;
    if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
}
/// Abre el explorador de archivos con ese ya señalado.
pub fn ver_en_carpeta(p: PathBuf) {
    std::thread::spawn(move || {
        let bien = Command::new("gdbus").args(["call", "--session", "--timeout", "5", "--dest", "org.freedesktop.FileManager1", "--object-path", "/org/freedesktop/FileManager1", "--method", "org.freedesktop.FileManager1.ShowItems", &format!("['{}']", super::llevar::enlace(&p)), ""]).output().is_ok_and(|o| o.status.success());
        if !bien { if let Some(d) = p.parent() { abrir_fuera(&d.to_string_lossy()); } }
    });
}
/// Dónde está el ratón al soltar un archivo, si el sistema no lo dijo ya.
pub fn raton(_: &winit::window::Window) -> Option<(f32, f32)> { None }
pub fn soltar_memoria() { unsafe { libc::malloc_trim(0); } }
pub fn datos_locales() -> Option<std::path::PathBuf> { None }
/// Este proceso no podrá pedir más memoria que esa.
pub fn limitar_memoria(bytes: usize) { let l = libc::rlimit { rlim_cur: bytes as _, rlim_max: bytes as _ }; unsafe { libc::setrlimit(libc::RLIMIT_AS, &l); } }
pub fn sin_prisa() { unsafe { libc::nice(10); } }
/// Con el Baúl abierto, ningún otro programa tuyo puede leer la memoria de Terminaluchi ni quedan volcados si falla.
pub fn reservado(si: bool) {
    let si = si || RESERVA_FIJA.load(std::sync::atomic::Ordering::SeqCst);
    unsafe { libc::prctl(libc::PR_SET_DUMPABLE, if si { 0 } else { 1 }, 0, 0, 0); }
}
static RESERVA_FIJA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Como `reservado(true)`, pero ya no se quita aunque el Baúl se cierre.
pub fn reservado_siempre() { RESERVA_FIJA.store(true, std::sync::atomic::Ordering::SeqCst); reservado(true); }
pub fn bytes_al_azar(b: &mut [u8]) -> std::io::Result<()> { std::io::Read::read_exact(&mut std::fs::File::open("/dev/urandom")?, b) }

pub fn orden(programa: &str) -> Command { Command::new(programa) }
pub fn abrir_fuera(que: &str) { let mut c = Command::new("xdg-open"); c.arg(que); crate::app::lanzar(c); }
/// La carpeta de documentos, la que diga el escritorio.
pub fn documentos() -> PathBuf {
    let h = crate::config::home();
    let c = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| h.join(".config"));
    // Si se quitó, el escritorio la apunta a la carpeta personal: eso no es una carpeta de documentos.
    documentos_en(&std::fs::read_to_string(c.join("user-dirs.dirs")).unwrap_or_default(), &h).filter(|p| *p != h)
        .or_else(|| ["Documentos", "Documents"].iter().map(|n| h.join(n)).find(|p| p.is_dir())).unwrap_or(h)
}
fn documentos_en(t: &str, h: &std::path::Path) -> Option<PathBuf> {
    let v = t.lines().rev().find_map(|l| l.trim().strip_prefix("XDG_DOCUMENTS_DIR="))?.trim().trim_matches('"');
    let p = match v.strip_prefix("$HOME") { Some(r) => h.join(r.trim_matches('/')), None => PathBuf::from(v) };
    p.is_absolute().then(|| p.components().collect())
}
/// Solo lo puede leer su dueño.
pub fn privado(o: &mut std::fs::OpenOptions) -> &mut std::fs::OpenOptions { std::os::unix::fs::OpenOptionsExt::mode(o, 0o600) }

/// Llama a `avisa` cada vez que se guarda ese archivo. Duerme hasta que el sistema la despierta: no gasta nada mientras tanto.
pub fn vigilar(ruta: PathBuf, avisa: impl Fn() + Send + 'static) {
    let _ = std::thread::Builder::new().name("vigia".into()).stack_size(64 << 10).spawn(move || unsafe {
        use std::os::unix::ffi::OsStrExt;
        let fd = libc::inotify_init1(libc::IN_CLOEXEC);
        if fd < 0 { return; }
        // Se mira la carpeta, porque muchos editores guardan creando otro archivo. Y si es un enlace, también la del archivo de verdad.
        let v = [Some(ruta.clone()), ruta.canonicalize().ok().filter(|r| *r != ruta)];
        for d in v.iter().flatten().filter_map(|r| r.parent()) {
            if let Ok(c) = std::ffi::CString::new(d.as_os_str().as_bytes()) { libc::inotify_add_watch(fd, c.as_ptr(), libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO); }
        }
        let nombres: Vec<&[u8]> = v.iter().flatten().filter_map(|r| r.file_name()).map(|n| n.as_bytes()).collect();
        let mut b = [0u8; 4096];
        loop {
            let n = libc::read(fd, b.as_mut_ptr() as _, b.len());
            if n <= 0 { if n < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted { continue; } return; }
            let (mut i, mut toca) = (0usize, false);
            while i + 16 <= n as usize {
                let l = u32::from_ne_bytes(b[i + 12..i + 16].try_into().unwrap()) as usize;
                let nom = b[i + 16..(i + 16 + l).min(n as usize)].split(|c| *c == 0).next().unwrap_or(&[]);
                toca |= nombres.contains(&nom);
                i += 16 + l;
            }
            if toca { std::thread::sleep(std::time::Duration::from_millis(40)); avisa(); }
        }
    });
}
/// Abre el diálogo del escritorio para elegir una foto. `Ok(None)` si se canceló.
pub fn elegir_foto() -> Result<Option<PathBuf>, String> { elegir("Elige una foto de fondo", "Fotos", "*.jpg *.jpeg *.png *.webp *.bmp *.JPG *.PNG").map_err(|e| format!("{e} También puedes soltar la foto aquí.")) }
/// Diálogo para elegir un modelo de dictado.
pub fn elegir_modelo() -> Result<Option<PathBuf>, String> { elegir("Elige un modelo de dictado", "Modelos de TinyASR", "*.tzf *.tzf.gz") }
fn elegir(titulo: &str, tipo: &str, formas: &str) -> Result<Option<PathBuf>, String> {
    let desde = crate::config::home().join("");
    let k = || { let mut c = Command::new("kdialog"); c.args(["--title", titulo, "--getopenfilename"]).arg(&desde).arg(format!("{tipo} ({formas})")); c };
    let z = || { let mut c = Command::new("zenity"); c.args(["--file-selection", &format!("--title={titulo}"), &format!("--file-filter={tipo} | {formas}")]); c };
    let kde = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains("KDE"));
    for mut c in if kde { [k(), z()] } else { [z(), k()] } {
        let Ok(o) = c.output() else { continue };
        let s = String::from_utf8_lossy(&o.stdout).trim_end_matches('\n').to_string();
        return Ok((o.status.success() && !s.is_empty()).then(|| s.into()));
    }
    Err("Para elegir con una ventana hace falta kdialog o zenity.".into())
}
/// Diálogo para elegir una carpeta. `Ok(None)` si se canceló.
pub fn elegir_carpeta() -> Result<Option<PathBuf>, String> {
    let desde = crate::config::home().join("");
    let k = || { let mut c = Command::new("kdialog"); c.args(["--title", "Elige una carpeta", "--getexistingdirectory"]).arg(&desde); c };
    let z = || { let mut c = Command::new("zenity"); c.args(["--file-selection", "--directory", "--title=Elige una carpeta"]); c };
    let kde = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains("KDE"));
    for mut c in if kde { [k(), z()] } else { [z(), k()] } {
        let Ok(o) = c.output() else { continue };
        let s = String::from_utf8_lossy(&o.stdout).trim_end_matches('\n').to_string();
        return Ok((o.status.success() && !s.is_empty()).then(|| PathBuf::from(s)).filter(|d| d.is_dir()));
    }
    Err("Para elegirla con una ventana hace falta kdialog o zenity.".into())
}
/// Diálogo para elegir uno o varios archivos. Vacío si se canceló.
pub fn elegir_archivos() -> Result<Vec<PathBuf>, String> {
    let desde = crate::config::home().join("");
    let k = || { let mut c = Command::new("kdialog"); c.args(["--title", "Adjuntar archivos", "--multiple", "--separate-output", "--getopenfilename"]).arg(&desde); c };
    let z = || { let mut c = Command::new("zenity"); c.args(["--file-selection", "--multiple", "--separator=\n", "--title=Adjuntar archivos"]); c };
    let kde = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains("KDE"));
    for mut c in if kde { [k(), z()] } else { [z(), k()] } {
        let Ok(o) = c.output() else { continue };
        return Ok(if o.status.success() { String::from_utf8_lossy(&o.stdout).lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect() } else { vec![] });
    }
    Err("Para elegirlos con una ventana hace falta kdialog o zenity. También puedes soltarlos o pegarlos en el chat.".into())
}
/// ¿Está el escritorio en modo oscuro? `None` si no lo dice.
pub fn oscuro() -> Option<bool> {
    let o = Command::new("gdbus").args(["call", "--session", "--timeout", "3", "--dest", "org.freedesktop.portal.Desktop", "--object-path", "/org/freedesktop/portal/desktop", "--method", "org.freedesktop.portal.Settings.Read", "org.freedesktop.appearance", "color-scheme"]).output().ok()?;
    let t = String::from_utf8_lossy(&o.stdout);
    // 1 es oscuro, 2 claro y 0 «sin preferencia», que los escritorios usan para el claro.
    t.split("uint32 ").nth(1)?.chars().next().map(|c| c == '1')
}

/// (día local desde 1970, día de la semana con lunes = 0, hora, mes, día del mes)
pub fn local(ts: u32) -> (i32, usize, usize, u32, u32) {
    unsafe {
        let mut t = std::mem::zeroed::<libc::tm>();
        libc::localtime_r(&(ts as libc::time_t), &mut t);
        (((ts as i64 + t.tm_gmtoff).div_euclid(86400)) as i32, (t.tm_wday as usize + 6) % 7, t.tm_hour as usize, t.tm_mon as u32, t.tm_mday as u32)
    }
}

/// Nombre del proceso y sus argumentos.
pub fn proceso(pid: i32) -> Option<(String, Vec<String>)> {
    let b = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let a = b.split(|c| *c == 0).filter(|a| !a.is_empty()).map(|a| String::from_utf8_lossy(a).into_owned()).collect();
    Some((std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default().trim().to_string(), a))
}
pub fn existe(pid: i32) -> bool { std::path::Path::new(&format!("/proc/{pid}")).exists() }
pub fn carpeta(pid: i32) -> PathBuf { std::fs::read_link(format!("/proc/{pid}/cwd")).unwrap_or_default() }
/// El archivo donde escribe lo que dice, si es uno.
pub fn salida(pid: i32) -> Option<PathBuf> { std::fs::read_link(format!("/proc/{pid}/fd/1")).ok().filter(|p| p.is_file()) }
pub fn terminar(pid: i32) { if pid > 1 { unsafe { libc::kill(pid, libc::SIGTERM); } } }

/// Árbol de procesos: de cada uno, su padre y su sesión.
pub struct Arbol;
impl Arbol {
    pub fn leer() -> Arbol { Arbol }
    pub fn padre(&self, pid: i32) -> Option<(i32, i32)> {
        let s = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let mut c = s.rsplit_once(')')?.1.split_whitespace().skip(1);
        let p = c.next()?.parse().ok()?;
        Some((p, c.nth(1)?.parse().ok()?))
    }
    /// Los que abrió directamente, desde cualquiera de sus hilos.
    pub fn hijos(&self, pid: i32) -> Vec<i32> {
        std::fs::read_dir(format!("/proc/{pid}/task")).into_iter().flatten().flatten().filter_map(|t| std::fs::read_to_string(t.path().join("children")).ok()).flat_map(|s| s.split_whitespace().filter_map(|p| p.parse().ok()).collect::<Vec<i32>>()).collect()
    }
}

/// Filas en escucha de `/proc/net/tcp`: inodo → (puerto, abierto a la red).
fn filas(t: &str, v6: bool) -> Vec<(u64, u16, bool)> {
    t.lines().skip(1).filter_map(|l| {
        let c: Vec<&str> = l.split_whitespace().collect();
        if c.get(3) != Some(&"0A") { return None; }
        let (d, p) = c[1].rsplit_once(':')?;
        let local = if v6 { d == "00000000000000000000000001000000" || d.starts_with("0000000000000000FFFF0000") && d.ends_with("7F") } else { d.ends_with("7F") };
        Some((c.get(9)?.parse().ok()?, u16::from_str_radix(p, 16).ok()?, !local))
    }).collect()
}
pub fn escuchas() -> Vec<Escucha> {
    let mut v = filas(&std::fs::read_to_string("/proc/net/tcp").unwrap_or_default(), false);
    v.extend(filas(&std::fs::read_to_string("/proc/net/tcp6").unwrap_or_default(), true));
    // De qué proceso es cada conexión; de los de otros usuarios no se puede saber.
    let mut dueno: HashMap<u64, i32> = HashMap::new();
    for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|n| n.parse::<i32>().ok()) else { continue };
        for f in std::fs::read_dir(e.path().join("fd")).into_iter().flatten().flatten() {
            if let Some(i) = std::fs::read_link(f.path()).ok().and_then(|l| l.to_str()?.strip_prefix("socket:[")?.strip_suffix(']')?.parse().ok()) { if v.iter().any(|x| x.0 == i) { dueno.insert(i, pid); } }
        }
    }
    v.into_iter().map(|(i, puerto, red)| Escucha { pid: dueno.get(&i).copied().unwrap_or(0), puerto, red }).collect()
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn la_memoria_sigue_protegida() {
        let hay = || unsafe { libc::prctl(libc::PR_GET_DUMPABLE, 0, 0, 0, 0) };
        super::reservado_siempre();
        super::reservado(false);
        assert_eq!(hay(), 0);
    }
}

#[cfg(test)]
mod pruebas_documentos {
    #[test]
    fn lee_xdg() {
        let h = std::path::Path::new("/home/ana");
        let d = |t: &str| super::documentos_en(t, h);
        assert_eq!(d("# x\nXDG_DOCUMENTS_DIR=\"$HOME/Mis cosas\"\n"), Some("/home/ana/Mis cosas".into()));
        assert_eq!(d("XDG_DOCUMENTS_DIR=\"$HOME/\""), Some(h.into()));
        assert_eq!((d("XDG_DOCUMENTS_DIR=\"/datos/doc\""), d(""), d("XDG_DOCUMENTS_DIR=\"raro\"")), (Some("/datos/doc".into()), None, None));
    }
}
