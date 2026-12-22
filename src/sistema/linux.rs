use super::Escucha;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;

/// Antes de nada: pocas arenas de malloc, que con tantos hilos pequeños se desperdicia memoria.
pub fn preparar() { unsafe { libc::mallopt(libc::M_ARENA_MAX, 2); } }
pub fn soltar_memoria() { unsafe { libc::malloc_trim(0); } }
pub fn sin_prisa() { unsafe { libc::nice(10); } }
pub fn bytes_al_azar(b: &mut [u8]) -> std::io::Result<()> { std::io::Read::read_exact(&mut std::fs::File::open("/dev/urandom")?, b) }

pub fn orden(programa: &str) -> Command { Command::new(programa) }
pub fn abrir_fuera(que: &str) { let mut c = Command::new("xdg-open"); c.arg(que); crate::app::lanzar(c); }
/// Solo lo puede leer su dueño.
pub fn privado(o: &mut std::fs::OpenOptions) -> &mut std::fs::OpenOptions { std::os::unix::fs::OpenOptionsExt::mode(o, 0o600) }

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
