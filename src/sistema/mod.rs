//! Lo que cada sistema operativo hace a su manera. El resto del programa no sabe en cuál está.
#[cfg(unix)]
mod linux;
#[cfg(unix)]
pub use linux::*;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

/// Un puerto en escucha: su proceso (0 si no se sabe), el número y si se entra desde la red.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Escucha { pub pid: i32, pub puerto: u16, pub red: bool }

/// Nombre de un programa sin su carpeta ni la extensión de Windows.
pub fn base(s: &str) -> &str {
    let n = if cfg!(windows) { s.rsplit(['/', '\\']).next() } else { s.rsplit('/').next() }.unwrap_or(s);
    if !cfg!(windows) { return n; }
    match n.rsplit_once('.') { Some((b, e)) if ["exe", "cmd", "bat", "ps1"].iter().any(|x| e.eq_ignore_ascii_case(x)) => b, _ => n }
}

pub fn azar() -> std::io::Result<String> {
    let mut b = [0u8; 16];
    bytes_al_azar(&mut b)?;
    Ok(format!("{:032x}", u128::from_ne_bytes(b)))
}
