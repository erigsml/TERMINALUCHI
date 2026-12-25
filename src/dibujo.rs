//! Un SVG abierto: qué colores tiene, cambiárselos y sacarlo como PNG o JPG.
use crate::app::{Accion, App, Item, Menu, Orden, Rect, Renombre};
use crate::lienzo::{Lienzo, mezclar};
use crate::interfaz::Grafico;
use crate::visor::{Boton, Contenido, Imagen, Vista};
use resvg::{tiny_skia, usvg};
use std::io;
use std::path::{Path, PathBuf};

pub const PALETA: [u32; 16] = [0xffffff, 0xc4c4cc, 0x8e8e98, 0x4b5563, 0x000000, 0xd97757, 0xf0616d, 0xff9d5c, 0xf0c052, 0x5fd07a, 0x14b8a6, 0x4cb4ff, 0x2563eb, 0xb58af9, 0x7c3aed, 0xf08fc0];
const LADOS: [u32; 5] = [256, 512, 1024, 2048, 4096];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Formato { Png, Jpg, Svg }
impl Formato { fn ext(self) -> &'static str { match self { Formato::Png => "png", Formato::Jpg => "jpg", Formato::Svg => "svg" } } }

pub struct Dibujo {
    pub arbol: usvg::Tree,
    /// Lo mismo escrito de una sola forma, donde cada color sale como «#rrggbb». Vacío si es enorme.
    texto: String,
    /// Los que tiene, del más usado al que menos.
    pub colores: Vec<u32>,
    /// Cada color cambiado y por cuál.
    pub cambios: Vec<(u32, u32)>,
    pintado: Option<usvg::Tree>,
    /// Lado mayor al sacarlo como imagen.
    pub lado: u32,
}
/// La rueda de colores del menú: el ángulo es el tono y la distancia al centro, lo vivo que es. Al lado, la luz.
#[derive(Default)]
pub struct Rueda { id: u32, de: Option<u32>, tono: f32, viveza: f32, luz: f32, /** falta llevarlo al dibujo */ sucia: bool }
fn a_hsv(c: u32) -> (f32, f32, f32) {
    let [r, g, b] = [16, 8, 0].map(|d| (c >> d & 255) as f32 / 255.0);
    let (v, m) = (r.max(g).max(b), r.min(g).min(b));
    let d = v - m;
    if d == 0.0 { return (0.0, 0.0, v); }
    let h = if v == r { (g - b) / d } else if v == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    ((h / 6.0).rem_euclid(1.0), d / v, v)
}
fn de_hsv(h: f32, s: f32, v: f32) -> u32 {
    [5.0, 3.0, 1.0].iter().fold(0, |c, n| { let k = (n + h * 6.0) % 6.0; c << 8 | ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u32 })
}
impl Rueda {
    fn color(&self) -> u32 { de_hsv(self.tono, self.viveza, self.luz) }
    /// Lleva el ratón a un color. `z` es el cuadro de la rueda o el de la luz.
    fn mover(&mut self, z: Rect, luz: bool, x: f32, y: f32) {
        if luz { self.luz = 1.0 - ((y - z.1 as f32) / z.3 as f32).clamp(0.0, 1.0); } else {
            let r = z.2 as f32 / 2.0;
            let (dx, dy) = (x - z.0 as f32 - r, y - z.1 as f32 - r);
            (self.tono, self.viveza) = (dy.atan2(dx).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU, (dx.hypot(dy) / r).min(1.0));
            // Sin luz todo es negro: desde un icono negro la rueda parecería no hacer nada.
            if self.luz < 0.05 { self.luz = 1.0; }
        }
        self.sucia = true;
    }
    pub fn pintar(&self, l: &mut Lienzo, g: &mut Grafico, x: i32, y: i32) {
        let t = g.t;
        let q = g.p(124.0);
        let z = (x + g.p(14.0), y + g.p(8.0), q, q);
        g.zona(z, Accion::Rueda(z, false));
        let r = q as f32 / 2.0;
        for j in 0..q { for i in 0..q {
            let (dx, dy) = (i as f32 + 0.5 - r, j as f32 + 0.5 - r);
            let d = dx.hypot(dy);
            if d < r { l.pixel(z.0 + i, z.1 + j, de_hsv(dy.atan2(dx).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU, d / r, if self.luz < 0.05 { 1.0 } else { self.luz }), ((r - d).min(1.0) * 255.0) as u32); }
        } }
        let (s, c) = (self.tono * std::f32::consts::TAU).sin_cos();
        marca(l, z.0 as f32 + r + c * r * self.viveza, z.1 as f32 + r + s * r * self.viveza, g.s, self.color());
        let b = (z.0 + q + g.p(14.0), z.1, g.p(14.0), q);
        g.zona((b.0 - g.p(5.0), b.1, b.2 + g.p(10.0), b.3), Accion::Rueda(b, true));
        for j in 0..q { l.rect(b.0, b.1 + j, b.2, 1, de_hsv(self.tono, self.viveza, 1.0 - j as f32 / q as f32)); }
        marca(l, (b.0 + b.2 / 2) as f32, b.1 as f32 + (1.0 - self.luz) * q as f32, g.s, self.color());
        let tx = b.0 + b.2 + g.p(14.0);
        l.redondo(tx, z.1 + g.p(38.0), g.p(50.0), g.p(26.0), 6.0 * g.s, self.color(), 255);
        l.borde(tx, z.1 + g.p(38.0), g.p(50.0), g.p(26.0), 6.0 * g.s, mezclar(t.fondo, t.texto, 90), 255);
        g.txt(l, &format!("#{:06x}", self.color()), tx as f32, (z.1 + g.p(80.0)) as f32, 11.0, t.tenue);
    }
}
fn marca(l: &mut Lienzo, x: f32, y: f32, s: f32, c: u32) { l.circulo(x, y, 7.0 * s, 0x101012); l.circulo(x, y, 6.0 * s, 0xffffff); l.circulo(x, y, 4.2 * s, c); }

/// Pasa por cada color del texto; lo que devuelva `f` lo sustituye. Las máscaras y los recortes no son colores que se vean.
fn por_color(t: &str, mut f: impl FnMut(u32) -> Option<u32>) -> String {
    let (mut s, mut i, mut dentro) = (String::with_capacity(t.len()), 0, 0);
    while let Some(j) = t[i..].find(['<', '#']).map(|j| i + j) {
        s.push_str(&t[i..j]);
        let r = &t[j..];
        if ["<mask", "<clipPath"].iter().any(|x| r.starts_with(x)) {
            // Una etiqueta que se cierra sola no tiene nada dentro.
            if !r[..r.find('>').unwrap_or(r.len())].ends_with('/') { dentro += 1; }
        } else if ["</mask", "</clipPath"].iter().any(|x| r.starts_with(x)) { dentro -= 1; }
        let color = (r.starts_with('#') && dentro == 0 && r.as_bytes().get(7) == Some(&b'"') && ["fill=\"", "stroke=\"", "-color=\""].iter().any(|a| t[..j].ends_with(a)))
            .then(|| r.get(1..7).and_then(|h| u32::from_str_radix(h, 16).ok())).flatten();
        if let Some(c) = color { s.push_str(&format!("#{:06x}", f(c).unwrap_or(c))); i = j + 7; } else { s.push_str(&r[..1]); i = j + 1; }
    }
    s.push_str(&t[i..]);
    s
}
impl Dibujo {
    pub fn nuevo(arbol: usvg::Tree, peso: usize) -> Self {
        let texto = if peso < 2_000_000 { arbol.to_string(&usvg::WriteOptions::default()) } else { String::new() };
        let mut n: Vec<(u32, u32)> = vec![];
        por_color(&texto, |c| { match n.iter_mut().find(|x| x.0 == c) { Some(x) => x.1 += 1, None => if n.len() < 256 { n.push((c, 1)) } } None });
        n.sort_by_key(|x| std::cmp::Reverse(x.1));
        Dibujo { arbol, texto, colores: n.into_iter().map(|x| x.0).collect(), cambios: vec![], pintado: None, lado: 1024 }
    }
    pub fn a_la_vista(&self) -> &usvg::Tree { self.pintado.as_ref().unwrap_or(&self.arbol) }
    pub fn color(&self, de: u32) -> u32 { self.cambios.iter().find(|c| c.0 == de).map_or(de, |c| c.1) }
    fn svg(&self) -> String { por_color(&self.texto, |c| Some(self.color(c))) }
    /// Cambia un color, o todos. Sin color nuevo, vuelve el suyo.
    pub fn pintar(&mut self, de: Option<u32>, a: Option<u32>) {
        for c in de.map_or_else(|| self.colores.clone(), |d| vec![d]) {
            self.cambios.retain(|x| x.0 != c);
            if let Some(a) = a.filter(|a| *a != c) { self.cambios.push((c, a)); }
        }
        self.rehacer();
    }
    pub fn rehacer(&mut self) { self.pintado = if self.cambios.is_empty() { None } else { usvg::Tree::from_str(&self.svg(), &usvg::Options::default(), &usvg::Resolvers::default()).ok() }; }
}

fn a_mapa(t: &usvg::Tree, lado: u32) -> Option<image::RgbaImage> {
    let (w, h) = (t.size().width(), t.size().height());
    let e = lado as f32 / w.max(h);
    let mut p = tiny_skia::Pixmap::new(((w * e).round() as u32).max(1), ((h * e).round() as u32).max(1))?;
    let tr = tiny_skia::Transform::from_scale(p.width() as f32 / w, p.height() as f32 / h);
    resvg::render(t, tr, &mut p.as_mut());
    image::RgbaImage::from_raw(p.width(), p.height(), p.pixels().iter().flat_map(|q| { let c = q.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect())
}
fn codificar(m: image::RgbaImage, f: Formato, fondo: u32) -> io::Result<Vec<u8>> {
    let mut b = io::Cursor::new(vec![]);
    if f == Formato::Jpg {
        // JPG no tiene transparencia: lo que falte se rellena.
        let q = [(fondo >> 16) as u8, (fondo >> 8) as u8, fondo as u8];
        let j = image::RgbImage::from_fn(m.width(), m.height(), |x, y| { let p = m.get_pixel(x, y).0; let a = p[3] as u32; image::Rgb(std::array::from_fn(|i| ((p[i] as u32 * a + q[i] as u32 * (255 - a) + 127) / 255) as u8)) });
        j.write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, 93)).map_err(io::Error::other)?;
    } else { m.write_to(&mut b, image::ImageFormat::Png).map_err(io::Error::other)?; }
    Ok(b.into_inner())
}
/// De dónde sale lo que se exporta: del archivo, o de lo que se ve si se cambió algo.
enum Origen { Archivo(PathBuf), Texto(String) }
fn sacar(o: Origen, lado: u32, f: Formato, fondo: u32) -> io::Result<Vec<u8>> {
    let mapa = match o {
        Origen::Texto(t) if f == Formato::Svg => return Ok(t.into_bytes()),
        Origen::Texto(t) => usvg::Tree::from_str(&t, &usvg::Options::default(), &usvg::Resolvers::default()).ok().and_then(|t| a_mapa(&t, lado)),
        Origen::Archivo(p) => match crate::visor::leer(&p, false) {
            Contenido::Imagen(Imagen::Svg(d)) => a_mapa(&d.arbol, lado),
            Contenido::Imagen(Imagen::Mapa(_)) => crate::sistema::derecha(&p).map(|i| i.into_rgba8()),
            Contenido::Nada(e) => return Err(io::Error::other(e)),
            _ => None,
        },
    };
    codificar(mapa.ok_or_else(|| io::Error::other("No se pudo dibujar"))?, f, fondo)
}

impl Vista {
    fn dibujo(&mut self) -> Option<&mut Dibujo> { if let Contenido::Imagen(Imagen::Svg(d)) = &mut self.cont { Some(d) } else { None } }
}
impl App {
    fn vista_de(&mut self, id: u32) -> Option<&mut Vista> { self.paneles.get_mut(&id).and_then(|p| p.vista.as_deref_mut()) }
    pub fn menu_color(&mut self, id: u32, de: Option<u32>) {
        let Some(d) = self.vista_de(id).and_then(|v| v.dibujo()) else { return };
        let cambiado = if let Some(c) = de { d.color(c) != c } else { !d.cambios.is_empty() };
        let (tono, viveza, luz) = a_hsv(d.color(de.or(d.colores.first().copied()).unwrap_or(0)));
        self.tonos = Rueda { id, de, tono, viveza, luz, sucia: false };
        let items = vec![Item::Paleta(id, de), Item::Rueda, Item::Sep, Item::Op("Escribir el color…".into(), String::new(), Orden::EscribirColor(id, de), true), Item::Op(if de.is_some() { "Volver al original" } else { "Volver a los originales" }.into(), String::new(), Orden::Pintar(id, de, None), cambiado)];
        self.menu = Some(Menu { x: self.raton.0, y: self.raton.1, items, panel: id });
    }
    pub fn girar_rueda(&mut self, z: Rect, luz: bool) { self.tonos.mover(z, luz, self.raton.0, self.raton.1); self.repintar(); }
    /// Una vez por cuadro, y no por cada movimiento del ratón: un dibujo grande tarda en rehacerse.
    pub fn aplicar_rueda(&mut self) {
        if !std::mem::take(&mut self.tonos.sucia) { return; }
        let (id, de, c) = (self.tonos.id, self.tonos.de, self.tonos.color());
        self.pintar_color(id, de, Some(c));
        // Ya hay algo que deshacer.
        if let Some(Item::Op(.., ok)) = self.menu.as_mut().and_then(|m| m.items.last_mut()) { *ok = true; }
    }
    pub fn menu_lado(&mut self, id: u32) {
        let items = LADOS.iter().map(|l| Item::Op(format!("{l} px"), String::new(), Orden::Lado(id, *l), true)).collect();
        self.menu = Some(Menu { x: self.raton.0, y: self.raton.1, items, panel: id });
    }
    pub fn poner_lado(&mut self, id: u32, l: u32) { if let Some(d) = self.vista_de(id).and_then(|v| v.dibujo()) { d.lado = l; } }
    pub fn pintar_color(&mut self, id: u32, de: Option<u32>, a: Option<u32>) {
        let Some(v) = self.vista_de(id) else { return };
        if let Some(d) = v.dibujo() { d.pintar(de, a); }
        v.olvidar_dibujado();
        self.repintar();
    }
    /// Con `id`, lo que se ve en esa vista, con sus colores y su tamaño. Al copiar no se guarda junto al original.
    pub fn exportar(&mut self, p: PathBuf, id: Option<u32>, f: Formato, copiar: bool) {
        let (mut o, mut lado, mut fondo) = (Origen::Archivo(p.clone()), 1024, 0xffffff);
        if let Some(v) = id.and_then(|i| self.vista_de(i)).filter(|v| v.ruta == p) {
            if v.oscuro() { fondo = 0x101012; }
            if let Some(d) = v.dibujo() { lado = d.lado; if !d.cambios.is_empty() || f == Formato::Svg { o = Origen::Texto(d.svg()); } }
        }
        let nombre = format!("{}.{}", p.file_stem().map(|n| n.to_string_lossy()).unwrap_or_default(), f.ext());
        let dir = if copiar { crate::config::dir_cache().join("copiado") } else { p.parent().unwrap_or(Path::new(".")).to_path_buf() };
        let px = self.proxy.clone();
        std::thread::spawn(move || {
            let r = sacar(o, lado, f, fondo).and_then(|b| {
                if copiar { std::fs::create_dir_all(&dir)?; let d = dir.join(&nombre); std::fs::write(&d, b)?; return Ok(d); }
                let d = crate::gestor::libre(&dir, &nombre, false);
                io::Write::write_all(&mut std::fs::File::create_new(&d)?, &b)?;
                Ok(d)
            });
            let _ = px.send_event(crate::terminal::Aviso::Exportado(copiar, r.map_err(|e| e.to_string())));
        });
    }
    pub fn exportado(&mut self, copiar: bool, r: Result<PathBuf, String>) {
        match r {
            Ok(p) if copiar => {
                if self.llevar.as_ref().is_some_and(|q| q.copiar(std::slice::from_ref(&p))) { self.avisar_archivos("Imagen copiada", "Ya puedes pegarla donde quieras".into()); }
                else { self.fallo_archivos("No se pudo copiar", "Vuelve a intentarlo".into()); }
            }
            Ok(p) => {
                let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.archivos_listos("", Ok(vec![p]));
                self.avisar_archivos("Imagen guardada", format!("{n}, junto al original"));
            }
            Err(e) => self.fallo_archivos("No se pudo exportar", e),
        }
        self.repintar();
    }
}

/// La barra de abajo: a la izquierda sus colores, a la derecha cómo llevárselo.
pub fn barra(l: &mut Lienzo, g: &mut Grafico, id: u32, z: Rect, d: &Dibujo, escribe: Option<(Option<u32>, &str)>, copia: bool) {
    let t = g.t;
    let (q, cy) = (g.p(25.0), (z.1 + z.3 / 2) as f32);
    let by = z.1 + (z.3 - q) / 2;
    l.rect(z.0, z.1, z.2, 1, t.linea);
    let mut x = z.0 + z.2 - g.p(8.0);
    let mut bot = |l: &mut Lienzo, g: &mut Grafico, s: &str, b: Boton, fuerte: bool| {
        let a = g.ancho(s, 11.5) as i32 + g.p(18.0);
        if x - a < z.0 + g.p(8.0) { return; }
        x -= a;
        let en = g.zona((x, by, a, q), Accion::Vista(id, b));
        if en || fuerte { l.redondo(x, by, a, q, 6.0 * g.s, if en { t.activo } else { t.sobre }, 255); }
        g.txt(l, s, (x + g.p(9.0)) as f32, cy + 4.0 * g.s, 11.5, if en || fuerte { t.texto } else { t.tenue });
        x -= g.p(5.0);
    };
    if !d.cambios.is_empty() { bot(l, g, "SVG", Boton::Sacar(Formato::Svg), true); }
    bot(l, g, "JPG", Boton::Sacar(Formato::Jpg), true);
    bot(l, g, "PNG", Boton::Sacar(Formato::Png), true);
    bot(l, g, "Guardar en:", Boton::Nada, false);
    if copia { bot(l, g, "Copiar imagen", Boton::CopiarPng, true); }
    bot(l, g, &format!("{} px", d.lado), Boton::Lado, false);
    let fin = x - g.p(8.0);
    let mut x = z.0 + g.p(14.0);
    if let Some((de, s)) = escribe {
        let a = g.p(118.0);
        let s = format!("#{s}▏");
        l.redondo(x, by, a, q, 6.0 * g.s, t.fondo, 255);
        l.borde(x, by, a, q, 6.0 * g.s, t.acento, 255);
        let c = crate::tema::hex(s.trim_end_matches('▏')).or(de.map(|c| d.color(c))).unwrap_or(t.tenue);
        l.circulo((x + g.p(14.0)) as f32, cy, 6.0 * g.s, c);
        g.txt_max(l, &s, (x + g.p(27.0)) as f32, cy + 4.2 * g.s, 12.0, a as f32 - 32.0 * g.s, t.texto);
        return;
    }
    if d.colores.is_empty() { return; }
    let a = g.ancho("Color", 11.5) as i32 + g.p(10.0);
    if x + a > fin { return; }
    let varios = d.colores.len() > 1;
    g.txt(l, if varios { "Colores" } else { "Color" }, x as f32, cy + 4.0 * g.s, 11.5, t.tenue);
    x += a + g.p(if varios { 14.0 } else { 2.0 });
    for c in d.colores.iter().take(10) {
        if x + q > fin { return; }
        let en = g.zona((x, by, q, q), Accion::Vista(id, Boton::Color(Some(*c))));
        let m = (x + q / 2) as f32;
        l.circulo(m, cy, 9.0 * g.s, if en { t.texto } else { mezclar(t.fondo, t.texto, 90) });
        l.circulo(m, cy, 7.8 * g.s, t.fondo);
        l.circulo(m, cy, 6.4 * g.s, d.color(*c));
        x += q;
    }
    if varios {
        let a = g.ancho("Todos", 11.5) as i32 + g.p(14.0);
        if x + a > fin { return; }
        let en = g.zona((x, by, a, q), Accion::Vista(id, Boton::Color(None)));
        if en { l.redondo(x, by, a, q, 6.0 * g.s, t.sobre, 255); }
        g.txt(l, "Todos", (x + g.p(7.0)) as f32, cy + 4.0 * g.s, 11.5, if en { t.texto } else { t.tenue });
    }
}
/// Lo que se está escribiendo, si es un color de esta vista.
pub fn escribiendo(r: &Option<(Renombre, String)>, id: u32) -> Option<(Option<u32>, &str)> { if let Some((Renombre::Color(i, de), s)) = r { (*i == id).then_some((*de, s.as_str())) } else { None } }

#[cfg(test)]
mod pruebas {
    use super::*;
    fn de(s: &str) -> Dibujo { Dibujo::nuevo(usvg::Tree::from_str(s, &usvg::Options::default(), &usvg::Resolvers::default()).unwrap(), s.len()) }
    #[test]
    fn colores_de_un_svg() {
        // Sin decir color es negro; «red» y los estilos también cuentan, y lo de la máscara no.
        let mut d = de(r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><mask id="m"><rect width="20" height="10" fill="#fff"/></mask><g mask="url(#m)"><rect width="10" height="10"/><rect x="10" width="10" height="10" style="fill:red"/></g></svg>"##);
        let mut c = d.colores.clone();
        c.sort();
        assert_eq!(c, [0, 0xff0000]);
        d.pintar(Some(0), Some(0x00ff00));
        let m = a_mapa(d.a_la_vista(), 40).unwrap();
        assert_eq!((m.dimensions(), m.get_pixel(5, 5).0, m.get_pixel(35, 5).0), ((40, 20), [0, 255, 0, 255], [255, 0, 0, 255]));
        // Intercambiarlos no los mezcla.
        d.pintar(Some(0), Some(0xff0000));
        d.pintar(Some(0xff0000), Some(0));
        let m = a_mapa(d.a_la_vista(), 40).unwrap();
        assert_eq!((m.get_pixel(5, 5).0, m.get_pixel(35, 5).0), ([255, 0, 0, 255], [0, 0, 0, 255]));
        d.pintar(None, None);
        assert!(d.cambios.is_empty() && d.pintado.is_none());
    }
    #[test]
    fn rueda() {
        for c in PALETA.into_iter().chain([0xff0000, 0x00ff00, 0x0000ff, 0x123456]) { let (h, s, v) = a_hsv(c); assert_eq!(de_hsv(h, s, v), c, "{c:06x}"); }
        // Desde negro, tocar el borde derecho da rojo vivo.
        let mut r = Rueda::default();
        r.mover((0, 0, 100, 100), false, 100.0, 50.0);
        assert_eq!(r.color(), 0xff0000);
        r.mover((0, 0, 10, 100), true, 5.0, 500.0);
        assert_eq!(r.color(), 0);
    }
    #[test]
    fn jpg_sin_transparencia() {
        let m = image::RgbaImage::from_pixel(16, 16, image::Rgba([0, 0, 0, 0]));
        let j = image::load_from_memory(&codificar(m, Formato::Jpg, 0xffffff).unwrap()).unwrap().into_rgb8();
        assert!(j.get_pixel(8, 8).0.iter().all(|c| *c > 250));
    }
}
