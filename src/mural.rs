//! Foto de fondo. Se prepara en otro hilo, ya mezclada con el color del tema: al dibujar solo se copian filas.
use crate::lienzo::mezclar;
use crate::tema::Tema;
use image::{DynamicImage, ImageDecoder, ImageReader, imageops::{FilterType, fast_blur}};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub type Lamina = (Arc<Vec<u32>>, i32, i32);
/// Todo lo que cambia el resultado: si es igual, no hay nada que rehacer.
#[derive(Clone, PartialEq)]
pub struct Pedido { pub ruta: PathBuf, pub w: i32, pub h: i32, pub fuerza: f32, pub borroso: f32, pub legible: bool, pub tema: Tema }
#[derive(Default)]
pub struct Mural {
    pub listo: Option<Lamina>,
    pub pedido: Option<Pedido>,
    pub ocupado: bool,
    pub error: Option<String>,
    /// Miniaturas para los Ajustes; `None` mientras se preparan.
    pub minis: HashMap<PathBuf, Option<Arc<Vec<u32>>>>,
}
impl Mural {
    pub fn lienzo<'a>(&self, b: &'a mut [u32], w: i32, h: i32) -> crate::lienzo::Lienzo<'a> { let mut l = crate::lienzo::Lienzo::new(b, w, h); l.mural = self.listo.clone(); l }
}
pub const MINI: (i32, i32) = (320, 180);

pub fn es_foto(p: &Path) -> bool { p.extension().is_some_and(|e| ["jpg", "jpeg", "png", "webp", "bmp", "gif"].iter().any(|x| e.eq_ignore_ascii_case(x))) }
pub fn dir() -> PathBuf { crate::config::dir_config().join("fondos") }
/// Las fotos que haya en la carpeta `fondos`.
pub fn propias() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| es_foto(p)).collect();
    v.sort();
    v
}

const LADO: u32 = 16_384;
fn abrir(p: &Path) -> Result<DynamicImage, String> {
    let e = |e: image::ImageError| e.to_string();
    let mut d = ImageReader::open(p).and_then(|r| r.with_guessed_format()).map_err(|_| "No se encuentra la foto".to_string())?.into_decoder().map_err(e)?;
    // Las del celular suelen venir giradas y lo dicen aparte.
    let giro = d.orientation().map_err(e)?;
    // Un archivo diminuto puede decir que mide millones de píxeles: se mira antes de pedir la memoria.
    let mut lim = image::Limits::default();
    (lim.max_image_width, lim.max_image_height) = (Some(LADO), Some(LADO));
    lim.reserve(d.total_bytes()).map_err(|_| "La foto es demasiado grande")?;
    d.set_limits(lim).map_err(|_| "La foto es demasiado grande")?;
    let mut i = DynamicImage::from_decoder(d).map_err(e)?;
    i.apply_orientation(giro);
    Ok(i)
}
/// Abrir una foto de cámara tarda casi un segundo: la primera vez se deja una copia al tamaño de la pantalla.
fn reducida(p: &Path, w: i32) -> Result<DynamicImage, String> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let lado = if w > 2560 { 3840 } else { 2560 };
    let m = std::fs::metadata(p).map_err(|_| "No se encuentra la foto".to_string())?;
    let mut h = DefaultHasher::new();
    (p, m.len(), m.modified().ok(), lado).hash(&mut h);
    let d = crate::config::dir_cache().join("fondos");
    let c = d.join(format!("{:016x}.jpg", h.finish()));
    if let Ok(i) = abrir(&c) { return Ok(i); }
    let i = abrir(p)?;
    if i.width().max(i.height()) <= lado { return Ok(i); }
    let i = DynamicImage::ImageRgb8(i.resize(lado, lado, FilterType::Triangle).into_rgb8());
    let mut b = vec![];
    if std::fs::create_dir_all(&d).is_ok() && i.write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, 92)).is_ok() { crate::uso::guardar(&c, &b); }
    Ok(i)
}
/// Recorta por el centro para llenar `w`×`h` sin deformar.
fn llenar(i: &DynamicImage, w: i32, h: i32) -> image::RgbImage {
    let (iw, ih, r) = (i.width() as f32, i.height() as f32, w as f32 / h as f32);
    let (cw, ch) = if iw / ih > r { (ih * r, ih) } else { (iw, iw / r) };
    let (cw, ch) = ((cw as u32).max(1), (ch as u32).max(1));
    i.crop_imm((i.width() - cw.min(i.width())) / 2, (i.height() - ch.min(i.height())) / 2, cw, ch).resize_exact(w as u32, h as u32, FilterType::Triangle).into_rgb8()
}
fn color(p: &image::Rgb<u8>) -> u32 { (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32 }

struct Luz([f32; 256]);
impl Luz {
    fn nueva() -> Self { Luz(std::array::from_fn(|i| { let c = i as f32 / 255.0; if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) } })) }
    /// Luminancia relativa, como la define la norma de accesibilidad WCAG.
    fn de(&self, c: u32) -> f32 { 0.2126 * self.0[(c >> 16 & 255) as usize] + 0.7152 * self.0[(c >> 8 & 255) as usize] + 0.0722 * self.0[(c & 255) as usize] }
}
fn contraste(a: f32, b: f32) -> f32 { (a.max(b) + 0.05) / (a.min(b) + 0.05) }

/// Mezcla la foto con el fondo del tema. Con `legible`, ningún píxel deja el texto por debajo del contraste mínimo.
pub fn mezcla(px: &mut [u32], t: &Tema, fuerza: f32, legible: bool) {
    let mut a = (fuerza / 100.0 * 255.0).clamp(0.0, 255.0);
    if !legible { for p in px { *p = mezclar(t.fondo, *p, a as u32); } return; }
    let luz = Luz::nueva();
    let (lf, lt, ln) = (luz.de(t.fondo), luz.de(t.texto), luz.de(t.tenue));
    // 7:1 para el texto y 4,5:1 para el tenue. Si el tema solo no llega, casi lo que él mismo da.
    let (ct, cn) = ((contraste(lt, lf) * 0.85).min(7.0), (contraste(ln, lf) * 0.85).min(4.5));
    let oscuro = lt > lf;
    let tope = if oscuro { ((lt + 0.05) / ct).min((ln + 0.05) / cn) - 0.05 } else { ((lt + 0.05) * ct).max((ln + 0.05) * cn) - 0.05 };
    let pasa = |l: f32| if oscuro { l <= tope } else { l >= tope };
    // Primero se baja toda la foto hasta que quepa casi entera, para no aplastar sus luces…
    let muestra: Vec<u32> = px.iter().step_by(97).copied().collect();
    while a > 8.0 && muestra.iter().filter(|c| !pasa(luz.de(mezclar(t.fondo, **c, a as u32)))).count() * 100 > muestra.len() * 6 { a *= 0.92; }
    // …y luego se corrigen, uno a uno, los puntos que aún se pasan.
    for p in px {
        let c = mezclar(t.fondo, *p, a as u32);
        *p = if pasa(luz.de(c)) { c } else {
            let (mut bien, mut mal) = (0, 255);
            while mal - bien > 1 { let m = (bien + mal) / 2; if pasa(luz.de(mezclar(t.fondo, c, m))) { bien = m } else { mal = m } }
            mezclar(t.fondo, c, bien)
        };
    }
}
/// La última foto a la medida de la ventana. Solo se guarda en Ajustes, para que los controles respondan al momento.
static A_MANO: parking_lot::Mutex<Option<(PathBuf, i32, i32, image::RgbImage)>> = parking_lot::Mutex::new(None);
/// `true` si había algo que soltar.
pub fn olvidar() -> bool { A_MANO.try_lock().is_some_and(|mut a| a.take().is_some()) }
pub fn hacer(p: &Pedido) -> Result<Vec<u32>, String> {
    #[cfg(feature = "pruebas")]
    let t0 = std::time::Instant::now();
    let mut mano = A_MANO.lock();
    if !mano.as_ref().is_some_and(|m| m.0 == p.ruta && (m.1, m.2) == (p.w, p.h)) { *mano = Some((p.ruta.clone(), p.w, p.h, llenar(&reducida(&p.ruta, p.w)?, p.w, p.h))); }
    let mut i = mano.as_ref().unwrap().3.clone();
    drop(mano);
    #[cfg(feature = "pruebas")]
    eprintln!("src/ foto abierta en {:?}", t0.elapsed());
    if p.borroso > 0.0 { i = fast_blur(&i, p.borroso); }
    let mut v: Vec<u32> = i.pixels().map(color).collect();
    drop(i);
    mezcla(&mut v, &p.tema, p.fuerza, p.legible);
    #[cfg(feature = "pruebas")]
    eprintln!("src/ foto lista en {:?}", t0.elapsed());
    Ok(v)
}
/// De una en una: abrir varias fotos de cámara a la vez gastaría cientos de MB.
static TURNO: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
pub fn mini(p: &Path) -> Vec<u32> { let _t = TURNO.lock(); reducida(p, 0).map(|i| llenar(&i, MINI.0, MINI.1).pixels().map(color).collect()).unwrap_or_default() }

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn siempre_se_lee() {
        let luz = Luz::nueva();
        for (n, t) in crate::tema::todos() {
            let t = t.con_foto();
            // Una foto con de todo: blanco, negro, grises y colores vivos.
            let mut v: Vec<u32> = (0..40_000u32).map(|i| i.wrapping_mul(2_654_435_761) >> 8).chain([0xffffff, 0, 0x808080, 0xffff00]).collect();
            mezcla(&mut v, &t, 100.0, true);
            let c = |a: u32| v.iter().map(|p| contraste(luz.de(a), luz.de(*p))).fold(f32::MAX, f32::min);
            let f = |a: u32| contraste(luz.de(a), luz.de(t.fondo)) * 0.85;
            assert!(c(t.texto) >= f(t.texto).min(7.0) - 0.05, "{n}: texto {}", c(t.texto));
            assert!(c(t.tenue) >= f(t.tenue).min(4.5) - 0.05, "{n}: tenue {}", c(t.tenue));
            // Sin intensidad no hay foto.
            let mut v = vec![0xffffff, 0x123456];
            mezcla(&mut v, &t, 0.0, false);
            assert_eq!(v, [t.fondo; 2]);
        }
    }
    #[test]
    fn no_abre_fotos_trucadas() {
        // Un BMP de 54 bytes que dice medir 30000×30000, y otro de 16000×16000.
        for (n, lado) in [30_000u32, 16_000].into_iter().enumerate() {
            let mut b = b"BM".to_vec();
            b.extend([54u32, 0, 54, 40, lado, lado].iter().flat_map(|v| v.to_le_bytes()));
            b.extend([1, 0, 24, 0]);
            b.resize(54, 0);
            let p = std::env::temp_dir().join(format!("tlu-trucada-{}-{n}.bmp", std::process::id()));
            std::fs::write(&p, b).unwrap();
            let r = abrir(&p);
            let _ = std::fs::remove_file(&p);
            assert_eq!(r.err().as_deref(), Some("La foto es demasiado grande"));
        }
    }
    #[test]
    fn llena_sin_deformar() {
        let mut i = image::RgbImage::new(400, 100);
        for (x, _, p) in i.enumerate_pixels_mut() { if (150..250).contains(&x) { *p = image::Rgb([255, 255, 255]); } }
        let r = llenar(&DynamicImage::ImageRgb8(i), 50, 50);
        assert_eq!(r.dimensions(), (50, 50));
        assert!(r.pixels().all(|p| p[0] == 255));
    }
}
