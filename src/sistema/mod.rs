//! Lo que cada sistema operativo hace a su manera. El resto del programa no sabe en cuál está.
#[cfg(unix)]
mod linux;
#[cfg(unix)]
pub use linux::*;
#[cfg(unix)]
mod llevar;
#[cfg(unix)]
pub use llevar::Llevar;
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

/// Una foto ya girada como se tomó: las del celular guardan aparte hacia dónde va el derecho.
pub fn derecha(p: &std::path::Path) -> Option<image::DynamicImage> {
    use image::ImageDecoder;
    let mut d = image::ImageReader::open(p).ok()?.with_guessed_format().ok()?.into_decoder().ok()?;
    let giro = d.orientation().ok()?;
    let mut i = image::DynamicImage::from_decoder(d).ok()?;
    i.apply_orientation(giro);
    Some(i)
}
