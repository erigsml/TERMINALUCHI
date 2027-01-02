//! Todo lo que se ve. `cuadro` dibuja la ventana entera y va anotando qué zonas responden al clic;
//! si solo cambió texto de una terminal o avanzó una animación, `pintar` retoca nada más esa parte.
use crate::agentes::{AGENTES, Situacion};
use crate::app::{Accion, App, COLORES, Campo, Con, Grupo, Orden, Propia, Renombre, Item, Rect, corta, dentro};
use crate::atajos::Atajo;
use crate::config::{Config, home};
use crate::fuentes::{Fuentes, MONO, UI, UI_B};
use crate::iconos::{Icono, Iconos};
use crate::lienzo::{Lienzo, mezclar};
use crate::shell::Shell;
use crate::tema::{self, Tema};
use crate::terminal::{self, Fase, Medida};
use crate::uso::{Sesion, corto, duracion, hace, miles};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::{TermDamage, TermMode};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor};
use std::num::NonZeroU32;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

pub struct Grafico {
    pub fuentes: Fuentes,
    ic: Iconos,
    /// Píxeles por unidad: la escala de la pantalla por el zoom.
    pub s: f32,
    pantalla: f32,
    pub px: f32,
    pub celda: (i32, i32, i32),
    pub pad: (i32, i32),
    /// Dónde está el cursor del panel activo, para colgar de ahí el menú de Tab.
    cursor: (i32, i32),
    pub caret: Option<Caret>,
    nuevo: Option<Caret>,
    pub zonas: Vec<(Rect, Accion)>,
    pub contenido: Rect,
    pub divs: Vec<(u32, bool)>,
    pub max_desliza: f32,
    pub raton: (f32, f32),
    /// Bloques visibles del panel bajo el ratón, para saber cuándo repintar.
    pub tramos: Vec<(i32, i32)>,
    /// Lo que significa la marca que hay bajo el ratón, y dónde está.
    pub globo: Option<(Rect, String)>,
    pub t: Tema,
    /// Terminales a la vista: panel, zona y huella de las marcas de bloque que se ven.
    terms: Vec<(u32, Rect, u64)>,
    varias: bool,
    /// Retocando solo una franja: las zonas y avisos ya están al día.
    parcial: bool,
    /// Anillos de «trabajando» a la vista y la hora del cuadro, que marca su giro.
    giros: Vec<Giro>,
    ms: u64,
    /// Horas que se muestran como «hace 5s», para redibujar cuando cambie el texto.
    relojes: Vec<u64>,
}
impl Grafico {
    pub fn new(cfg: &Config, pantalla: f32) -> Self {
        let mut g = Grafico { fuentes: Fuentes::new(&cfg.fuente, &cfg.fuente_ui), ic: Iconos::default(), s: 1.0, pantalla, px: 0.0, celda: (8, 17, 13), pad: (0, 0), cursor: (0, 0), caret: None, nuevo: None, zonas: vec![], contenido: (0, 0, 0, 0), divs: vec![], max_desliza: 0.0, raton: (-1.0, -1.0), tramos: vec![], globo: None, t: tema::actual(), terms: vec![], varias: false, parcial: false, giros: vec![], ms: 0, relojes: vec![] };
        g.ajustar(cfg);
        g
    }
    /// Vuelve a medir todo con el zoom y la letra de la configuración.
    pub fn ajustar(&mut self, cfg: &Config) {
        self.s = self.pantalla * cfg.zoom / 100.0;
        self.fuentes.olvidar();
        self.ic = Iconos::default();
        self.px = cfg.tamano * self.s;
        self.celda = self.fuentes.celda(self.px, cfg.alto_linea);
        self.pad = ((12.0 * self.s) as i32, (4.0 * self.s) as i32);
    }
    pub fn fila_bloque(&self, y: f32) -> usize { self.tramos.iter().position(|t| y >= t.0 as f32 && y < t.1 as f32).unwrap_or(usize::MAX) }
    pub fn p(&self, v: f32) -> i32 { (v * self.s).round() as i32 }
    /// Donde se agarra la barra de una terminal.
    pub fn carril(&self, r: Rect) -> Rect { let an = self.p(14.0); (r.0 + r.2 - an, r.1, an, r.3) }
    /// Registra una zona y dice si el ratón está encima.
    pub fn zona(&mut self, r: Rect, a: Accion) -> bool { self.zonas.push((r, a)); dentro(r, self.raton.0, self.raton.1) }
    /// Cursor de escritura propio, con la misma animación que el de la terminal.
    pub fn fijar_caret(&mut self, l: &mut Lienzo, id: u32, x: i32, y: i32) {
        let r = (x.max(0), y.max(0), self.p(2.0).max(1).min(l.w - x), self.celda.1.min(l.h - y));
        if r.2 <= 0 || r.3 <= 0 { return; }
        let bajo = copia(l.buf, l.w, r);
        l.rect(r.0, r.1, r.2, r.3, self.t.acento);
        let sobre = copia(l.buf, l.w, r);
        let desde = self.caret.as_ref().filter(|c| c.r == r && c.panel == id).map(|c| c.desde).unwrap_or_else(Instant::now);
        self.nuevo = Some(Caret { r, panel: id, bajo, sobre, desde });
    }
    pub fn txt(&mut self, l: &mut Lienzo, t: &str, x: f32, base: f32, tam: f32, c: u32) -> f32 { self.fuentes.texto(l, UI, tam * self.s, t, x, base, c) }
    pub fn txt_b(&mut self, l: &mut Lienzo, t: &str, x: f32, base: f32, tam: f32, c: u32) -> f32 { self.fuentes.texto(l, UI_B, tam * self.s, t, x, base, c) }
    pub fn txt_max(&mut self, l: &mut Lienzo, t: &str, x: f32, base: f32, tam: f32, max: f32, c: u32) { self.fuentes.texto_max(l, UI, tam * self.s, t, x, base, max, c); }
    pub fn der(&mut self, l: &mut Lienzo, t: &str, x: f32, base: f32, tam: f32, c: u32) -> f32 { let w = self.ancho(t, tam); self.txt(l, t, x - w, base, tam, c); w }
    pub fn reloj(&mut self, l: &mut Lienzo, hora: u64, x: f32, base: f32, tam: f32, c: u32) -> f32 { self.relojes.push(hora); self.der(l, &hace(hora), x, base, tam, c) }
    pub fn ancho(&mut self, t: &str, tam: f32) -> f32 { self.fuentes.ancho(UI, tam * self.s, t) }
    pub fn icono(&mut self, l: &mut Lienzo, i: Icono, cx: f32, cy: f32, lado: f32, c: u32) { let c = crate::agentes::visible(c, &self.t); self.ic.dibujar(l, i, cx, cy, lado * self.s, c) }
    /// Cuántas cosas esperan, en la esquina de un botón que acaba en `x`.
    fn numerito(&mut self, l: &mut Lienzo, n: usize, x: i32, y: i32) {
        if n == 0 { return; }
        let s = if n > 9 { "9+".into() } else { n.to_string() };
        let (a, h) = (self.p(if n > 9 { 17.0 } else { 13.0 }), self.p(13.0));
        let q = (x - a + self.p(2.0), y - self.p(1.0));
        l.redondo(q.0, q.1, a, h, h as f32 / 2.0, self.t.acento, 255);
        let w = self.fuentes.ancho(UI_B, 9.0 * self.s, &s);
        self.txt_b(l, &s, q.0 as f32 + (a as f32 - w) / 2.0, q.1 as f32 + 9.7 * self.s, 9.0, self.t.fondo);
    }
    /// Si el ratón está ahí, al final del cuadro se dice qué significa.
    pub fn explica(&mut self, r: Rect, s: impl FnOnce() -> String) { if dentro(r, self.raton.0, self.raton.1) { self.globo = Some((r, s())); } }
    /// Nombre de un botón que solo tiene icono, con su atajo si lo tiene.
    pub fn rotula(&mut self, r: Rect, nombre: &str, atajo: &str) { self.explica(r, || if atajo.is_empty() { nombre.into() } else { format!("{nombre} · {atajo}") }); }
    fn pintar_globo(&mut self, l: &mut Lienzo) {
        let Some((r, s)) = self.globo.clone() else { return };
        let t = self.t;
        let (w, h) = (self.ancho(&s, 11.5) as i32 + self.p(18.0), self.p(24.0));
        let x = (r.0 + r.2 / 2 - w / 2).clamp(self.p(6.0), (l.w - w - self.p(6.0)).max(self.p(6.0)));
        let y = if r.1 + r.3 + self.p(4.0) + h < l.h { r.1 + r.3 + self.p(4.0) } else { r.1 - h - self.p(4.0) };
        l.redondo(x, y, w, h, 6.0 * self.s, t.sobre, 255);
        l.borde(x, y, w, h, 6.0 * self.s, t.linea, 255);
        self.txt(l, &s, (x + self.p(9.0)) as f32, y as f32 + 16.0 * self.s, 11.5, t.texto);
    }
    /// Etiqueta con el nombre de un archivo, para que acompañe al ratón: píxeles con transparencia, ancho, alto y escala.
    pub fn ficha(&mut self, nombre: &str, escala: i32) -> (Vec<u32>, i32, i32, i32) {
        let (e, t) = (escala.max(1), tema::actual());
        let k = e as f32;
        let tx = self.fuentes.ancho(UI, 12.0 * k, nombre).min(220.0 * k);
        // El lado tiene que ser múltiplo de la escala. A la izquierda y arriba, hueco para la flecha.
        let (dx, dy) = (14 * e, 12 * e);
        let (w, h) = (dx + (tx / k) as i32 * e + 21 * e, dy + 27 * e);
        let (mut px, mut forma) = (vec![t.sobre; (w * h) as usize], vec![0u32; (w * h) as usize]);
        Lienzo::new(&mut forma, w, h).redondo(dx, dy, w - dx, h - dy, 6.0 * k, 0xffffff, 255);
        let mut l = Lienzo::new(&mut px, w, h);
        l.borde(dx, dy, w - dx, h - dy, 6.0 * k, t.acento, 255);
        self.fuentes.texto_max(&mut l, UI, 12.0 * k, nombre, (dx + 10 * e) as f32, dy as f32 + 17.6 * k, 221.0 * k, t.texto);
        for (p, f) in px.iter_mut().zip(&forma) { let a = f & 255; *p = a << 24 | mezclar(0, *p & 0xffffff, a); }
        (px, w, h, e)
    }
    /// Trazo curvo y fino, en píxeles desde (x, y).
    pub fn curva(&mut self, l: &mut Lienzo, camino: &str, x: i32, y: i32, w: i32, h: i32, grosor: f32, c: u32) {
        if w <= 0 || h <= 0 { return; }
        let mut b = vec![0u8; (w * h) as usize];
        zeno::Mask::new(camino).size(w as u32, h as u32).style(zeno::Stroke::new(grosor)).render_into(&mut b, None);
        l.mascara(x, y, w, h, &b, c);
    }
    /// Lo que gira debajo de algo que lo tapa ya no se anima.
    pub fn sin_giros(&mut self) { self.giros.clear(); }
    /// Botón cuadrado con icono.
    pub fn boton(&mut self, l: &mut Lienzo, i: Icono, r: Rect, lado: f32, activo: bool, a: Accion) {
        let en = self.zona(r, a);
        if activo || en { l.redondo(r.0, r.1, r.2, r.3, 6.0 * self.s, if activo { self.t.activo } else { self.t.sobre }, 255); }
        let c = if activo || en { self.t.texto } else { self.t.tenue };
        self.icono(l, i, r.0 as f32 + r.2 as f32 / 2.0, r.1 as f32 + r.3 as f32 / 2.0, lado, c);
    }
    pub fn interruptor(&mut self, l: &mut Lienzo, x: i32, y: i32, si: bool, a: Accion) {
        let (w, h) = (self.p(32.0), self.p(18.0));
        self.zona((x, y, w, h), a);
        l.redondo(x, y, w, h, h as f32 / 2.0, if si { self.t.acento } else { self.t.activo }, 255);
        let r = h as f32 / 2.0 - 3.0 * self.s;
        l.circulo(if si { (x + w) as f32 - h as f32 / 2.0 } else { x as f32 + h as f32 / 2.0 }, y as f32 + h as f32 / 2.0, r, if si { self.t.fondo } else { self.t.tenue });
    }
}

#[cfg(feature = "pruebas")]
pub static CUENTA: (std::sync::atomic::AtomicU32, std::sync::atomic::AtomicU32) = (std::sync::atomic::AtomicU32::new(0), std::sync::atomic::AtomicU32::new(0));
/// Retoques comparados con el cuadro entero, y cuántos salieron distintos.
#[cfg(feature = "pruebas")]
pub static COMPARA: (std::sync::atomic::AtomicU32, std::sync::atomic::AtomicU32) = (std::sync::atomic::AtomicU32::new(0), std::sync::atomic::AtomicU32::new(0));
/// Microsegundos en: dibujar, buscar qué filas cambiaron y presentar.
#[cfg(feature = "pruebas")]
pub static TIEMPOS: [std::sync::atomic::AtomicU64; 3] = [const { std::sync::atomic::AtomicU64::new(0) }; 3];
/// El cursor, con lo que hay debajo y encima, para mezclarlos al respirar.
pub struct Caret { r: Rect, panel: u32, bajo: Vec<u32>, sobre: Vec<u32>, desde: Instant }
impl Caret {
    fn poner(&self, b: &mut [u32], ancho: i32, a: u32) {
        // Se encoge desde arriba y desde abajo hacia el centro; el borde va suavizado.
        let alto = self.r.3 as f32 / 2.0;
        let medio = alto * a as f32 / 255.0;
        for f in 0..self.r.3 {
            let a = if a == 0 { 0 } else { ((medio - (f as f32 + 0.5 - alto).abs() + 0.5).clamp(0.0, 1.0) * 255.0) as u32 };
            for q in 0..self.r.2 {
            let i = (f * self.r.2 + q) as usize;
            b[((self.r.1 + f) * ancho + self.r.0 + q) as usize] = if self.bajo[i] == self.sobre[i] { self.sobre[i] } else { mezclar(self.bajo[i], self.sobre[i], a) };
        } }
    }
}
fn copia(b: &[u32], ancho: i32, r: Rect) -> Vec<u32> { (0..r.3).flat_map(|f| { let i = ((r.1 + f) * ancho + r.0) as usize; b[i..i + r.2 as usize].iter().copied() }).collect() }
fn pega(b: &mut [u32], ancho: i32, r: Rect, d: &[u32]) { for (f, d) in d.chunks_exact(r.2 as usize).enumerate() { let i = ((r.1 + f as i32) * ancho + r.0) as usize; b[i..i + r.2 as usize].copy_from_slice(d); } }
/// Anillo que gira, con lo que tiene debajo para poder moverlo sin redibujar nada más.
struct Giro { r: Rect, x: f32, y: f32, fondo: u32, que: Mueve, bajo: Vec<u32>, sobre: Vec<u32> }
#[derive(Clone, Copy)]
enum Mueve { Anillo, /** El punto de «te espera»: desde cuándo y de qué color. */ Late(u64, u32), /** El sonido del micrófono: se mueve cuando llega un nivel, no por tiempo. */ Voz }
impl Giro {
    fn poner(&self, l: &mut Lienzo, s: f32, t: &Tema, ms: u64, voz: &Voz) {
        pega(l.buf, l.w, self.r, &self.bajo);
        let v = l.recortar(self.r.0, self.r.1, self.r.2, self.r.3);
        match self.que {
            Mueve::Late(desde, c) => punto_que_late(l, self.x, self.y, s, self.fondo, c, latido(ms.saturating_sub(desde)).0),
            Mueve::Anillo => anillo(l, self.x, self.y, s, self.fondo, t.texto, ms),
            Mueve::Voz => barras_voz(l, self.x, self.y, s, t.rojo, voz),
        }
        l.clip = v;
    }
}
/// Brillo del punto de «te espera» (0 a 1) y cuánto falta para el siguiente cambio: tres latidos suaves cada medio minuto y, entre medio, fijo.
fn latido(ms: u64) -> (f32, u64) {
    const CADA: u64 = 30_000;
    const UNO: u64 = 1600;
    const VECES: u64 = 3;
    let f = ms % CADA;
    if f >= UNO * VECES { return (1.0, CADA - f); }
    (0.5 + 0.5 * (f as f32 / UNO as f32 * std::f32::consts::TAU).cos(), 33)
}
fn punto_que_late(l: &mut Lienzo, x: f32, y: f32, s: f32, fondo: u32, c: u32, a: f32) {
    l.circulo(x, y, 6.0 * s, mezclar(fondo, c, (80.0 * a) as u32));
    l.circulo(x, y, 3.3 * s, mezclar(fondo, c, (60.0 + 195.0 * a) as u32));
}
fn anillo(l: &mut Lienzo, x: f32, y: f32, s: f32, fondo: u32, tinta: u32, ms: u64) {
    const VUELTA: u64 = 960;
    let fase = (ms % VUELTA) as f32 / VUELTA as f32 * 8.0;
    for i in 0..8 {
        let (sn, cs) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        // La cola se apaga poco a poco y la cabeza se enciende suave.
        let d = (fase - i as f32).rem_euclid(8.0);
        let a = if d > 7.0 { 80.0 + 175.0 * (d - 7.0) } else { 255.0 - 25.0 * d };
        l.circulo(x + cs * 3.5 * s, y + sn * 3.5 * s, 0.85 * s, mezclar(fondo, tinta, a as u32));
    }
}
/// Los últimos niveles del micrófono, de 0 a 1; el más nuevo, al final.
pub type Voz = [f32; 5];
fn barras_voz(l: &mut Lienzo, x: f32, y: f32, s: f32, c: u32, v: &Voz) {
    let (an, paso) = ((2.0 * s).round().max(1.0) as i32, (4.0 * s).round() as i32);
    for (i, n) in v.iter().enumerate() {
        let h = ((3.0 + 13.0 * n) * s).round() as i32;
        l.redondo(x.round() as i32 + (i as i32 - 2) * paso - an / 2, y.round() as i32 - h / 2, an, h, an as f32 / 2.0, c, 255);
    }
}
/// Huella de una fila de píxeles, en cuatro carriles para que el procesador los haga a la vez.
fn huella(h: u64, f: &[u32]) -> u64 {
    const K: u64 = 0x9e3779b97f4a7c15;
    let mut c = [h, h ^ 1, h ^ 2, h ^ 3];
    let mut t = f.chunks_exact(8);
    for p in &mut t { for k in 0..4 { c[k] = (c[k].rotate_left(7) ^ (p[2 * k] as u64 | (p[2 * k + 1] as u64) << 32)).wrapping_mul(K); } }
    for p in t.remainder() { c[0] = (c[0].rotate_left(7) ^ *p as u64).wrapping_mul(K); }
    c.into_iter().fold(0, |h, x| (h.rotate_left(17) ^ x).wrapping_mul(K))
}
type Franja = (i32, i32);
const NADA: Franja = (i32::MAX, i32::MIN);
fn unir(a: Franja, b: Franja) -> Franja { (a.0.min(b.0), a.1.max(b.1)) }
/// El borde pasa de un panel a otro fundiéndose, como en Hyprland.
#[derive(Default)]
pub struct Funde { foco: u32, /** El que lo tenía y desde cuándo se apaga. */ de: Option<(u32, u64)> }
impl Funde {
    const DURA: u64 = 380;
    fn va(&self) -> bool { self.de.is_some() }
    /// Quién tiene el foco en este cuadro. Si el de antes no está a la vista, no hay de dónde venir.
    fn mirar(&mut self, foco: u32, anima: bool, ms: u64) { if self.foco != foco { *self = Funde { foco, de: anima.then_some((self.foco, ms)) }; } }
    /// ¿Queda animación después del cuadro de `ms`?
    fn sigue(&mut self, ms: u64) -> bool { self.de = self.de.filter(|d| ms < d.1 + Self::DURA); self.va() }
    /// Cuánto borde lleva un panel, de 0 a 1.
    fn nivel(&self, id: u32, ms: u64) -> f32 {
        let p = self.de.map_or(1.0, |d| { let q = 1.0 - (ms.saturating_sub(d.1) as f32 / Self::DURA as f32).min(1.0); 1.0 - q * q * q });
        if id == self.foco { p } else if self.de.is_some_and(|d| d.0 == id) { 1.0 - p } else { 0.0 }
    }
}
/// Tamaño del cursor (255 = entero) y cuánto falta para el siguiente cambio. Fijo al escribir; al minuto descansa.
fn respiro(ms: u64) -> (u32, Option<u64>) {
    const QUIETO: u64 = 600;
    const CICLO: u64 = 1350;
    if ms < QUIETO { return (255, Some(QUIETO - ms)); }
    let f = ms - QUIETO;
    if f / CICLO >= 40 { return (255, None); }
    // Se encoge, desaparece un instante, crece y se queda entero.
    let (a, espera) = match f % CICLO {
        x @ 0..320 => (1.0 - x as f32 / 320.0, 16),
        x @ 320..460 => (0.0, 460 - x),
        x @ 460..780 => ((x - 460) as f32 / 320.0, 16),
        x => (1.0, CICLO - x),
    };
    ((255.0 * a * a * (3.0 - 2.0 * a)) as u32, Some(espera.max(10)))
}

/// Alto de la barra de abajo; el pie de la barra izquierda mide lo mismo para que queden en línea.
const PIE: f32 = 32.0;

impl App {
    pub fn pintar(&mut self) {
        // Al volver se redibuja todo. Con esas medidas, las terminales se quedarían en unas pocas columnas.
        if self.minimizada() { self.respiro = None; return; }
        self.aplicar_rueda();
        let (Some(mut g), Some(mut w)) = (self.g.take(), self.win.take()) else { return };
        let tam = w.v.inner_size();
        if let (Some(aw), Some(ah)) = (NonZeroU32::new(tam.width), NonZeroU32::new(tam.height)) {
            let _ = w.sup.resize(aw, ah);
            // Lo que hay en la pantalla puede no ser lo último que se entregó: entonces no basta con lo que cambió.
            let entera = std::mem::take(&mut w.entera) | crate::sistema::pide_pintar(&w.v);
            let (an, al) = (tam.width as i32, tam.height as i32);
            let libre = w.v.is_maximized() || w.v.fullscreen().is_some();
            self.mirar_mural(an, al, g.s);
            g.ms = terminal::ahora_ms();
            let firma = self.firma(&g);
            let mut todo = self.todo.replace(false) || self.funde.va() || w.vista != (an, al, libre) || w.firma != firma;
            (w.vista, w.firma) = ((an, al, libre), firma);
            let mut cambio = NADA;
            if !todo { match self.franja_nueva(&mut g) { Some(f) => cambio = f, None => todo = true } }
            if let Ok(mut b) = w.sup.buffer_mut() {
                #[cfg(feature = "pruebas")]
                let t0 = Instant::now();
                // Este búfer es de hace `age` cuadros: además de lo nuevo, le falta lo que cambió en los de en medio.
                let falta = (b.age() as usize).checked_sub(1).filter(|n| *n <= w.danos.len()).and_then(|n| w.danos.iter().take(n).try_fold(NADA, |a, d| d.map(|d| unir(a, d))));
                let mut danos: Vec<Rect> = vec![];
                match falta.filter(|_| !todo) {
                    Some(f) => {
                        let f = unir(f, cambio);
                        if f.0 < f.1 { self.retocar(&mut self.mural.lienzo(&mut b, an, al), &mut g, f, libre); }
                        if cambio.0 < cambio.1 { danos.push((0, cambio.0, an, cambio.1 - cambio.0)); }
                        let mut l = self.mural.lienzo(&mut b, an, al);
                        for q in &g.giros { q.poner(&mut l, g.s, &g.t, g.ms, &self.dictado.voz); danos.push(q.r); }
                        danos.extend(g.caret.as_ref().map(|c| c.r));
                        for d in &danos { for f in w.filas.iter_mut().skip(d.1 as usize).take(d.3 as usize) { *f = 0; } }
                        if !danos.is_empty() { w.danos.push_front(Some(cambio)); }
                        #[cfg(feature = "pruebas")]
                        CUENTA.0.fetch_add(1, Relaxed);
                    }
                    None => {
                        #[cfg(feature = "pruebas")]
                        CUENTA.1.fetch_add(1, Relaxed);
                        g.t = tema::actual();
                        g.zonas.clear();
                        g.divs.clear();
                        g.tramos.clear();
                        g.giros.clear();
                        g.relojes.clear();
                        g.raton = if self.bienvenida.is_some() || self.menu.is_some() || self.paleta.is_some() { (-1.0, -1.0) } else { self.raton };
                        g.nuevo = None;
                        // Al poner al día el otro búfer, los anillos salen como en el cuadro entero anterior: así se puede comparar.
                        let ms = g.ms;
                        if todo { w.ms = ms } else { g.ms = w.ms }
                        self.cuadro(&mut self.mural.lienzo(&mut b, an, al), &mut g, libre);
                        g.ms = ms;
                        // Si algo los tapa (un menú, una tarjeta), el cursor y los anillos se quedan quietos.
                        g.caret = g.nuevo.take().filter(|c| copia(&b, an, c.r) == c.sobre);
                        g.giros.retain(|q| copia(&b, an, q.r) == q.sobre);
                        // Lo que rodea a las terminales, sin contar animaciones.
                        for q in &g.giros { pega(&mut b, an, q.r, &q.bajo); }
                        let mut z: Vec<Rect> = g.terms.iter().map(|t| t.1).collect();
                        z.sort_unstable();
                        let mut cromo = 0;
                        for (y, f) in b.chunks_exact(an as usize).enumerate() {
                            let mut x = 0;
                            for r in z.iter().filter(|r| (r.1..r.1 + r.3).contains(&(y as i32))) { cromo = huella(cromo, &f[x..(r.0.max(0) as usize).max(x)]); x = x.max((r.0 + r.2).clamp(0, an) as usize); }
                            cromo = huella(cromo, &f[x..]);
                        }
                        { let mut l = self.mural.lienzo(&mut b, an, al); for q in &g.giros { q.poner(&mut l, g.s, &g.t, ms, &self.dictado.voz); } }
                        w.danos.push_front(if !todo && cromo == w.cromo { Some(NADA) } else { None });
                        w.cromo = cromo;
                        w.firma = self.firma(&g);
                    }
                }
                w.danos.truncate(4);
                let (alfa, prox) = g.caret.as_ref().filter(|_| self.cfg.respira && self.enfocada).map(|c| respiro(c.desde.elapsed().as_millis() as u64)).unwrap_or((255, None));
                if let Some(c) = &g.caret { c.poner(&mut b, an, alfa); }
                let lento = if self.enfocada { 33 } else { 66 };
                let giro = g.giros.iter().filter_map(|q| match q.que { Mueve::Anillo => Some(lento), Mueve::Late(d, _) => Some(latido(g.ms.saturating_sub(d)).1.max(lento)), Mueve::Voz => None }).min();
                let funde = self.funde.sigue(g.ms).then_some(16);
                self.respiro = prox.into_iter().chain(giro).chain(funde).min().map(|ms| Instant::now() + Duration::from_millis(ms));
                #[cfg(feature = "pruebas")]
                let t1 = Instant::now();
                if todo || falta.is_none() {
                    // Solo se le avisa al escritorio de las filas que cambiaron.
                    let nuevas: Vec<u64> = b.chunks_exact(an as usize).map(|f| huella(0, f)).collect();
                    let (mut a, mut z) = (0, nuevas.len());
                    if w.filas.len() == nuevas.len() {
                        a = nuevas.iter().zip(&w.filas).position(|(x, y)| x != y).unwrap_or(nuevas.len());
                        z = nuevas.iter().zip(&w.filas).rposition(|(x, y)| x != y).map(|i| i + 1).unwrap_or(a);
                    }
                    w.filas = nuevas;
                    if a < z { danos.push((0, a as i32, an, (z - a) as i32)); }
                    // Con un menú abierto, esas filas son solo de las animaciones: apuntarlas haría que el otro búfer pintara la terminal encima.
                    if !(self.tapado() || g.globo.is_some()) && let Some(Some(d)) = w.danos.front_mut() { *d = (a as i32, z as i32); }
                    // El búfer siempre se entrega: así el otro también se pone al día.
                    if danos.is_empty() { danos.push((0, 0, 1, 1)); }
                }
                #[cfg(feature = "pruebas")]
                let t2 = Instant::now();
                #[cfg(feature = "pruebas")]
                {
                    if !todo && falta.is_some() && std::env::var("TLU_COMPARA").is_ok_and(|v| !v.is_empty()) { self.comparar(&mut g, &b, an, al, libre, alfa); }
                    if let Some(f) = self.foto.take() { guardar_png(&f, &b, tam.width, tam.height); }
                }
                if entera { danos = vec![(0, 0, an, al)]; }
                if !danos.is_empty() {
                    w.v.pre_present_notify();
                    let v: Vec<softbuffer::Rect> = danos.iter().filter_map(|r| Some(softbuffer::Rect { x: r.0 as u32, y: r.1 as u32, width: NonZeroU32::new(r.2 as u32)?, height: NonZeroU32::new(r.3 as u32)? })).collect();
                    let _ = b.present_with_damage(&v);
                }
                #[cfg(feature = "pruebas")]
                for (k, d) in [t1 - t0, t2 - t1, t2.elapsed()].into_iter().enumerate() { TIEMPOS[k].fetch_add(d.as_micros() as u64, Relaxed); }
            } else { self.todo.set(true); }
        }
        // Donde quedó el ratón tras redibujar.
        self.sobre = g.zonas.iter().rposition(|z| dentro(z.0, self.raton.0, self.raton.1)).unwrap_or(usize::MAX);
        // Si la lista se acortó (al plegar algo, o al cerrarse una sesión), no se queda un hueco abajo.
        let corta = self.con_barra() && !self.modo_archivos && self.desliza > g.max_desliza;
        if corta { self.desliza = g.max_desliza; }
        self.win = Some(w);
        self.g = Some(g);
        if corta { self.repintar(); }
    }

    /// Lo que las terminales muestran fuera de su panel: títulos, carpetas y bloques. Si cambia, toca redibujar todo.
    fn firma(&self, g: &Grafico) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for (id, p) in &self.paneles {
            id.hash(&mut h);
            self.titulo(*id).hash(&mut h);
            let Some(t) = &p.viva else { continue };
            let e = t.comun.estado.lock();
            (&e.cwd, e.fase as u8, e.actual, e.bloques.len(), e.bloques.back().map(|b| (b.dur, b.salida))).hash(&mut h);
        }
        for t in &g.relojes { hace(*t).hash(&mut h); }
        h.finish()
    }

    /// Hay algo dibujado encima de las terminales: retocar solo una franja lo borraría.
    fn tapado(&self) -> bool {
        self.dictado.a_la_vista() || self.pulir.a_la_vista() || self.bienvenida.is_some() || self.menu.is_some() || self.paleta.is_some() || self.asoma.is_some() || self.lupa.is_some() || self.editor.is_some() || self.baul.visible || self.baul.hay_pedidos() || self.confirma.is_some() || self.completa.is_some() || self.selector.is_some() || self.en_enlace.is_some() || self.busca.is_some() || self.puertos.abierto || self.notas.a_la_vista()
    }
    /// Franja de la ventana donde cambió el texto de alguna terminal; `None` si hay que redibujar todo.
    fn franja_nueva(&self, g: &mut Grafico) -> Option<Franja> {
        let (ch, pad) = (g.celda.1, g.pad.1);
        let mut fr = NADA;
        // La barra, si se ve, cambia con cada línea nueva.
        if g.terms.iter().any(|(id, r, _)| self.rodando(*id) || dentro(g.carril(*r), self.raton.0, self.raton.1)) { return None; }
        for (id, r, marcas) in &mut g.terms {
            let Some(v) = self.paneles.get(id).and_then(|p| p.viva.as_ref()) else { return None };
            // Primero se baja la bandera: lo que llegue después pedirá su propio cuadro.
            if !v.comun.sucio.swap(false, Relaxed) { continue; }
            let mut term = v.term.lock();
            let (off, filas) = (term.grid().display_offset(), term.screen_lines() as i32);
            if off > 0 { return None; }
            let m = (0..filas).fold(1u64, |h, f| match terminal::marca_fila(&term, Line(f)) { Some((c, n)) => (h.rotate_left(5) ^ ((f as u64) << 40 | (c as u64) << 32 | n as u64)).wrapping_mul(0x9e3779b97f4a7c15), None => h }) ^ term.mode().contains(TermMode::ALT_SCREEN) as u64;
            let entera = std::mem::replace(marcas, m) != m || v.comun.estado.lock().fase == Fase::Arrancando;
            let (mut a, mut z) = (i32::MAX, -1);
            match term.damage() {
                TermDamage::Full => (a, z) = (0, filas),
                TermDamage::Partial(d) => for x in d { a = a.min(x.line as i32); z = z.max(x.line as i32); },
            }
            term.reset_damage();
            if entera { (a, z) = (0, filas); }
            if z < 0 { continue; }
            // Una fila de más por lado: hay letras y rayas que se salen de la suya.
            let y = |f: i32| r.1 + pad + f * ch;
            fr = unir(fr, (if a <= 1 { r.1 } else { y(a - 1) }, if z >= filas - 2 { r.1 + r.3 } else { y(z + 2) }));
        }
        (fr == NADA || !(self.tapado() || g.globo.is_some())).then_some(fr)
    }

    /// Los paneles que van juntos llevan su borde, y el activo, uno de color. Uno solo arriba o abajo no lo necesita. Al recibir
    /// el foco, el suyo llega desde fuera y se ajusta; el de antes se apaga. Quieto, no se sale del panel.
    fn distinguir(&self, l: &mut Lienzo, g: &Grafico, r: Rect, id: u32) {
        let (n, t, rad) = (self.funde.nivel(id, g.ms), g.t, 9.0 * g.s);
        if self.cfg.atenuar && n < 1.0 { l.rect_a(r.0, r.1, r.2, r.3, t.fondo, (105.0 * (1.0 - n)) as u32); }
        if !self.pestanas.get(self.activa).is_some_and(|p| p.con_borde(id)) { return; }
        l.borde(r.0, r.1, r.2, r.3, rad, mezclar(t.linea, t.texto, 20), 255);
        if n <= 0.0 { return; }
        let k = if id == self.funde.foco { (g.p(4.0) as f32 * (1.0 - n)).round() as i32 } else { 0 };
        let otro = if t.base[5] == t.acento { t.base[6] } else { t.base[5] };
        l.aro(r.0 - k, r.1 - k, r.2 + 2 * k, r.3 + 2 * k, rad + k as f32, g.p(2.0).max(2), (t.acento, otro), (255.0 * n) as u32);
    }

    /// Redibuja una franja de las terminales; lo demás del búfer ya está bien.
    fn retocar(&mut self, l: &mut Lienzo, g: &mut Grafico, f: Franja, libre: bool) {
        let (zonas, tramos, foco) = (g.zonas.len(), g.tramos.len(), self.foco());
        // El cursor de una terminal se redibuja entero o no se toca; el de un cuadro de texto queda fuera de esto.
        let mio = |q: &Caret| g.terms.iter().any(|t| dentro(t.1, q.r.0 as f32, q.r.1 as f32));
        let toca = g.caret.as_ref().filter(|q| mio(q) && q.r.1 < f.1 && q.r.1 + q.r.3 > f.0).map(|q| (q.r.1, q.r.1 + q.r.3));
        let ajeno = g.caret.as_ref().is_some_and(|q| !mio(q));
        let f = unir(f, toca.unwrap_or(NADA));
        l.clip = (0, f.0.max(0), l.w, f.1.min(l.h));
        g.nuevo = None;
        g.parcial = true;
        for (id, r, _) in g.terms.clone() {
            let v = l.recortar(r.0, r.1, r.2, r.3);
            if l.clip.1 < l.clip.3 {
                l.base(r.0, r.1, r.2, r.3, g.t.fondo);
                self.pintar_panel(l, g, id, r, id == foco);
                if g.varias { self.distinguir(l, g, r, id); }
            }
            l.clip = v;
        }
        g.parcial = false;
        g.zonas.truncate(zonas);
        g.tramos.truncate(tramos);
        if !libre { l.borde(0, 0, l.w, l.h, 0.0, g.t.linea, 255); }
        // El cursor vale si se dibujó completo; el de antes, solo si quedó fuera de la franja.
        let c = l.clip;
        let nuevo = g.nuevo.take().filter(|q| q.r.1 >= c.1 && q.r.1 + q.r.3 <= c.3);
        if !ajeno && (nuevo.is_some() || toca.is_some()) { g.caret = nuevo; }
    }

    /// Comprueba que el retoque quedó igual, píxel a píxel, que redibujar todo.
    #[cfg(feature = "pruebas")]
    fn comparar(&mut self, g: &mut Grafico, b: &[u32], an: i32, al: i32, libre: bool, alfa: u32) {
        let mut x = vec![0u32; b.len()];
        let (zonas, tramos, divs, terms) = (std::mem::take(&mut g.zonas), std::mem::take(&mut g.tramos), std::mem::take(&mut g.divs), g.terms.clone());
        let (giros, relojes) = (std::mem::take(&mut g.giros), g.relojes.clone());
        g.nuevo = None;
        g.parcial = true;
        self.cuadro(&mut self.mural.lienzo(&mut x, an, al), g, libre);
        g.parcial = false;
        if let Some(c) = g.nuevo.take().filter(|c| copia(&x, an, c.r) == c.sobre) { c.poner(&mut x, an, alfa); }
        std::thread::sleep(Duration::from_millis(4));
        let quieta = terms.iter().all(|t| self.paneles[&t.0].viva.as_ref().is_some_and(|v| !v.comun.sucio.load(Relaxed)));
        let z = |v: &Vec<(Rect, Accion)>| v.iter().map(|z| z.0).collect::<Vec<_>>();
        if quieta {
            COMPARA.0.fetch_add(1, Relaxed);
            let malos: Vec<usize> = (0..b.len()).filter(|i| b[*i] != x[*i]).collect();
            if !malos.is_empty() || z(&zonas) != z(&g.zonas) {
                let n = COMPARA.1.fetch_add(1, Relaxed);
                let an = an as usize;
                eprintln!("src/ DISTINTO: {} píxeles, x {:?}..{:?}, y {:?}..{:?}, zonas iguales: {}", malos.len(), malos.iter().map(|i| i % an).min(), malos.iter().map(|i| i % an).max(), malos.first().map(|i| i / an), malos.last().map(|i| i / an), z(&zonas) == z(&g.zonas));
                if n == 0 { if let Ok(d) = std::env::var("TLU_COMPARA") { guardar_png(&format!("{d}_retoque.png"), b, an as u32, al as u32); guardar_png(&format!("{d}_entero.png"), &x, an as u32, al as u32); } }
            }
        }
        (g.zonas, g.tramos, g.divs, g.terms, g.giros, g.relojes) = (zonas, tramos, divs, terms, giros, relojes);
    }

    /// Un paso de las animaciones (cursor y anillos): retoca solo sus píxeles. Pasa por el
    /// escritorio, así que se detiene sola si la ventana no se ve.
    pub fn respirar(&mut self) {
        self.respiro = None;
        if self.funde.va() { self.todo.set(true); }
        self.repintar_texto();
    }

    fn cuadro(&mut self, l: &mut Lienzo, g: &mut Grafico, libre: bool) {
        let (w, h) = (l.w, l.h);
        // Lo que queda debajo de la ventanita no reacciona al ratón.
        let raton = g.raton;
        if self.en_lupa(raton.0, raton.1) || self.asoma.as_ref().is_some_and(|a| dentro(a.zona, raton.0, raton.1)) { g.raton = (-1.0, -1.0); }
        g.globo = None;
        l.base(0, 0, w, h, g.t.fondo);
        let alto = g.p(38.0);
        let bx = if self.con_barra() { g.p(self.cfg.ancho_barra).min(w - g.p(200.0)) } else { 0 };
        self.pintar_pestanas(l, g, 0, alto);
        let pie = g.p(PIE);
        g.contenido = (bx, alto, w - bx, h - alto - pie);
        self.pintar_pie(l, g, (bx, h - pie, w - bx, pie));
        {
            let crate::paneles::Reparto { hojas, divs, pie } = self.pestanas.get(self.activa).map(|p| p.repartir(g.contenido, g.s)).unwrap_or_default();
            let foco = self.foco();
            let varias = hojas.len() > 1;
            g.varias = varias;
            self.funde.mirar(foco, varias && hojas.iter().any(|h| h.0 == self.funde.foco), g.ms);
            g.terms.clear();
            for &(id, r) in &hojas {
                let m = Medida { cols: (((r.2 - 2 * g.pad.0) / g.celda.0).max(4)) as usize, filas: (((r.3 - 2 * g.pad.1) / g.celda.1).max(2)) as usize };
                self.asegurar(id, m, (g.celda.0, g.celda.1));
                if let Some(p) = self.paneles.get_mut(&id) { p.zona = r; }
                g.zona(r, Accion::Panel(id));
                let v = l.recortar(r.0, r.1, r.2, r.3);
                let propia = self.paneles.get(&id).and_then(|p| p.propia);
                if propia == Some(Propia::Uso) { self.pintar_uso(l, g, r); }
                else if propia == Some(Propia::Limites) { self.pintar_consumo(l, g, r); }
                else if propia == Some(Propia::Ajustes) { self.pintar_ajustes(l, g, r); }
                else if propia == Some(Propia::Sub) { self.pintar_sub(l, g, r); }
                else if propia == Some(Propia::Memoria) { self.pintar_memoria(l, g, r); }
                else if propia == Some(Propia::Agentes) { self.pintar_conectar(l, g, r); }
                else if self.paneles.get(&id).is_some_and(|p| p.charla.is_some()) {
                    // Lo que se dicta se ve en su campo, sin que quede escrito todavía.
                    let previa = self.previa(id);
                    let era = previa.and_then(|p| self.charla(id).map(|c| { let (era, d) = crate::dictado::previa::prestar(&mut c.campo, &p); c.v.dicta = Some(d); era }));
                    self.pintar_charla(l, g, id, r, id == foco);
                    if let Some(e) = era && let Some(c) = self.charla(id) { (c.campo.t, c.campo.cur, c.campo.ancla) = e; c.v.dicta = None; }
                }
                else if self.paneles.get(&id).is_some_and(|p| p.vista.is_some()) { self.pintar_vista(l, g, id, r); } else { if self.paneles.get(&id).is_some_and(|p| p.viva.is_some()) { g.terms.push((id, r, 0)); } self.pintar_panel(l, g, id, r, id == foco); }
                l.clip = v;
            }
            // Al final: mientras llega, el borde del activo pasa por encima del aire de alrededor.
            if varias { for &(id, r) in &hojas { self.distinguir(l, g, r, id); } }
            if let Some((b, hc, lista)) = pie { self.pintar_abajo(l, g, b, hc, lista); }
            for crate::paneles::Divisor { id, lado, r, .. } in divs {
                g.divs.push((id, lado));
                let k = g.p(1.0);
                let z = if lado { (r.0 - k, r.1, r.2 + 2 * k, r.3) } else { (r.0, r.1 - k, r.2, r.3 + 2 * k) };
                if g.zona(z, Accion::Divisor(id)) {
                    let q = g.p(2.0).max(2);
                    let m = if lado { (r.0 + (r.2 - q) / 2, r.1 + r.3 / 2 - g.p(18.0), q, g.p(36.0)) } else { (r.0 + r.2 / 2 - g.p(18.0), r.1 + (r.3 - q) / 2, g.p(36.0), q) };
                    l.redondo(m.0, m.1, m.2, m.3, q as f32 / 2.0, g.t.acento, 255);
                }
            }
            if self.busca.is_some() { self.pintar_busqueda(l, g); }
        }
        if self.con_barra() { self.pintar_barra(l, g, bx, alto); }
        if !libre { l.borde(0, 0, w, h, 0.0, g.t.linea, 255); }
        g.raton = self.raton;
        self.pintar_completa(l, g);
        self.pintar_selector(l, g);
        self.pintar_enlace(l, g);
        self.pintar_lupa(l, g);
        self.pintar_asoma(l, g, h - pie);
        self.pintar_dictado(l, g, g.contenido);
        self.pintar_pulir(l, g, g.contenido);
        self.pintar_notas(l, g, alto);
        self.pintar_puertos(l, g, h - pie);
        self.pintar_pedido(l, g, alto, h - pie);
        g.pintar_globo(l);
        self.pintar_menu(l, g);
        self.pintar_paleta(l, g);
        self.pintar_editor(l, g);
        self.pintar_editor_pulir(l, g);
        self.pintar_baul(l, g);
        self.pintar_bienvenida(l, g);
        self.pintar_confirma(l, g);
    }

    /// Subraya el enlace bajo el ratón y recuerda cómo abrirlo.
    fn pintar_enlace(&mut self, l: &mut Lienzo, g: &mut Grafico) {
        if self.menu.is_some() || self.paleta.is_some() || self.asoma.is_some() || self.lupa.is_some() || self.completa.is_some() || self.selector.is_some() { return; }
        let Some(e) = &self.en_enlace else { return };
        if !self.pestanas.get(self.activa).is_some_and(|p| p.visibles().contains(&e.id)) { return; }
        let Some(p) = self.paneles.get(&e.id) else { return };
        let Some((off, cols)) = p.viva.as_ref().map(|t| { let t = t.term.lock(); (t.grid().display_offset() as i32, t.columns()) }) else { return };
        let (cw, ch, cb) = g.celda;
        let (ox, oy, z) = (p.zona.0 + g.pad.0, p.zona.1 + g.pad.1, p.zona);
        let t = g.t;
        let ctrl = self.mods.control_key();
        let ant = l.recortar(z.0, z.1, z.2, z.3);
        for f in e.a.line.0..=e.b.line.0 {
            let c0 = if f == e.a.line.0 { e.a.column.0 } else { 0 };
            let c1 = if f == e.b.line.0 { e.b.column.0 + 1 } else { cols };
            l.rect(ox + c0 as i32 * cw, (oy + (f + off) * ch + cb + g.p(2.0)).min(oy + (f + off + 1) * ch - 1), (c1 as i32 - c0 as i32) * cw, g.p(1.0).max(1), if ctrl { t.acento } else { t.tenue });
        }
        l.clip = ant;
        let que = if e.uri.starts_with("file://") { "Ver archivo" } else { "Abrir enlace" };
        let tecla = "Ctrl+clic";
        let (a, b) = (g.ancho(que, 11.5), g.ancho(tecla, 11.0));
        let (w, h) = ((a + b) as i32 + g.p(38.0), g.p(27.0));
        let x = (ox + if e.a.line == e.b.line { e.a.column.0 as i32 * cw } else { 0 }).min(z.0 + z.2 - w - g.p(6.0)).max(z.0 + g.p(4.0));
        // Un hueco de una fila: ahí algunos programas dibujan su propio cartel.
        let arriba = oy + (e.a.line.0 + off) * ch - h - g.p(4.0) - ch;
        let y = if arriba >= z.1 { arriba } else { oy + (e.b.line.0 + off + 2) * ch + g.p(4.0) };
        l.redondo(x, y, w, h, 7.0 * g.s, mezclar(t.fondo, t.texto, 26), 255);
        l.borde(x, y, w, h, 7.0 * g.s, if ctrl { t.acento } else { t.activo }, 255);
        let by = (y + h / 2) as f32 + 4.0 * g.s;
        g.txt(l, que, (x + g.p(10.0)) as f32, by, 11.5, t.texto);
        l.redondo(x + g.p(18.0) + a as i32, y + g.p(5.0), b as i32 + g.p(12.0), h - g.p(10.0), 4.0 * g.s, t.activo, 255);
        g.txt(l, tecla, (x + g.p(24.0)) as f32 + a, by, 11.0, if ctrl { t.acento } else { t.tenue });
    }

    /// Barra fija de abajo: terminales, carpeta y estado del repositorio.
    fn pintar_pie(&mut self, l: &mut Lienzo, g: &mut Grafico, z: Rect) {
        let t = g.t;
        l.barra(z.0, z.1, z.2, z.3, t.barra);
        l.rect(z.0, z.1, z.2, 1, t.linea);
        g.zona(z, Accion::Nada);
        let Some(p) = self.pestanas.get(self.activa) else { return };
        let (h, cy) = (g.p(23.0), (z.1 + z.3 / 2) as f32);
        let y = z.1 + (z.3 - h) / 2 + 1;
        let by = cy + 4.6 * g.s;
        // A la derecha, dividir la terminal.
        let mut x = z.0 + z.2 - g.p(6.0) - h;
        for (i, a) in [(Icono::UnoSobreOtro, Accion::Dividir(false)), (Icono::LadoALado, Accion::Dividir(true))] {
            let (s, k) = if i == Icono::LadoALado { ("Dividir a la derecha", Atajo::DividirLado) } else { ("Dividir abajo", Atajo::DividirAbajo) };
            g.boton(l, i, (x, y, h, h), 14.0, false, a);
            g.rotula((x, y, h, h), s, &self.cfg.atajos.bonito(k));
            x -= h + g.p(2.0);
        }
        if self.aplica(Atajo::Ampliar) {
            let atajo = self.cfg.atajos.bonito(Atajo::Ampliar);
            g.boton(l, Icono::Ampliar, (x, y, h, h), 13.0, p.amplia.is_some(), Accion::Ampliar);
            g.explica((x, y, h, h), || format!("{} · {atajo}", if p.amplia.is_some() { "Volver al mosaico" } else { "Ampliar esta" }));
            x -= h + g.p(2.0);
        }
        // Puertos que usan tus proyectos.
        let np = self.puertos.v.iter().filter(|p| p.proyecto.is_some()).count();
        let s = if np == 0 { "Puertos".to_string() } else { format!("Puertos  {np}") };
        let w = g.ancho(&s, 11.5) as i32 + g.p(33.0);
        x += h - w - g.p(4.0);
        let en = g.zona((x, y, w, h), Accion::Puertos);
        if self.puertos.abierto || en { l.redondo(x, y, w, h, 6.0 * g.s, if self.puertos.abierto { t.activo } else { t.sobre }, 255); }
        g.icono(l, Icono::Enchufe, (x + g.p(13.0)) as f32, cy, 13.0, if np > 0 { t.verde } else { t.tenue });
        g.txt(l, &s, (x + g.p(24.0)) as f32, by, 11.5, if self.puertos.abierto || en { t.texto } else { t.tenue });
        // El Baúl: verde mientras está abierto.
        let w = g.ancho("Baúl", 11.5) as i32 + g.p(33.0);
        x -= w + g.p(4.0);
        let en = g.zona((x, y, w, h), Accion::Baul(crate::baul::Toca::Ver));
        if en { l.redondo(x, y, w, h, 6.0 * g.s, t.sobre, 255); }
        let ab = self.baul.abierto();
        g.icono(l, if ab { Icono::Abierto } else { Icono::Candado }, (x + g.p(13.0)) as f32, cy, 13.0, if ab { t.verde } else { t.tenue });
        g.txt(l, "Baúl", (x + g.p(24.0)) as f32, by, 11.5, if en { t.texto } else { t.tenue });
        if self.cfg.dictado { x = self.pintar_micro(l, g, x - g.p(4.0), y, h); x = if self.dicta_en_barra(g) { self.pintar_controles(l, g, x, y, h) } else { let x = self.pintar_original(l, g, x, y, h); self.pintar_puliendo(l, g, x, y, h) }; }
        let limite = x - g.p(8.0);
        // Terminales de abajo.
        let mut x = z.0 + g.p(6.0);
        if self.aplica(crate::atajos::Atajo::Abajo) {
            let (n, ab) = (p.abajo.as_ref().map_or(0, |a| a.ids().len()), p.abajo_act().is_some());
            let s = if n > 1 { format!("Terminal  {n}") } else { "Terminal".to_string() };
            let w = g.ancho(&s, 11.5) as i32 + g.p(34.0);
            // Si no cabe, queda solo el icono.
            let cabe = x + w <= limite;
            let w = if cabe { w } else { g.p(28.0) };
            let en = g.zona((x, y, w, h), Accion::Abajo);
            if ab || en { l.redondo(x, y, w, h, 6.0 * g.s, if ab { t.activo } else { t.sobre }, 255); }
            let c = if ab || en { t.texto } else { t.tenue };
            g.icono(l, Icono::Terminal, (x + g.p(14.0)) as f32, cy, 13.0, if ab { t.acento } else { c });
            if cabe { g.txt(l, &s, (x + g.p(25.0)) as f32, by, 11.5, c); }
            x += w + g.p(4.0);
        }
        if self.panel().is_some_and(|p| p.propia.is_some()) { return; }
        // Carpeta: clic para ver sus archivos.
        let d = self.panel().filter(|p| p.vista.as_ref().is_some_and(|v| v.commit.as_deref() == Some(crate::visor::CAMBIOS))).and_then(|p| p.vista.as_ref()?.ruta.parent().map(|p| p.to_path_buf())).unwrap_or_else(|| self.cwd(self.foco()));
        if self.repo.0 != d { self.mirar_repo(d.clone()); }
        let s = d.strip_prefix(home()).map(|r| if r.as_os_str().is_empty() { "~".into() } else { format!("~/{}", r.display()) }).unwrap_or_else(|_| d.display().to_string());
        let max = ((limite - x) as f32 * 0.45).max(0.0);
        let w = g.ancho(&s, 11.5).min(max) as i32 + g.p(35.0);
        if x + w > limite { return; }
        let en = g.zona((x, y, w, h), Accion::Modo(true));
        if en { l.redondo(x, y, w, h, 6.0 * g.s, t.sobre, 255); }
        g.icono(l, Icono::Carpeta, (x + g.p(14.0)) as f32, cy, 12.5, t.tenue);
        g.txt_max(l, &s, (x + g.p(25.0)) as f32, by, 11.5, max + 1.0, if en { t.texto } else { t.tenue });
        x += w + g.p(4.0);
        // Rama y cambios: clic para verlos todos.
        let Some(r) = self.repo.1.clone() else { return };
        let mut partes = vec![(r.rama.clone(), t.tenue)];
        if r.subir > 0 { partes.push((format!("↑{}", r.subir), t.acento)); }
        if r.bajar > 0 { partes.push((format!("↓{}", r.bajar), t.ambar)); }
        if r.mas > 0 { partes.push((format!("+{}", miles(r.mas as u64)), t.verde)); }
        if r.menos > 0 { partes.push((format!("−{}", miles(r.menos as u64)), t.rojo)); }
        if r.nuevos > 0 { partes.push((format!("{} {}", r.nuevos, if r.nuevos == 1 { "nuevo" } else { "nuevos" }), t.apagado)); }
        let w = partes.iter().map(|p| g.ancho(&p.0, 11.5) + 8.0 * g.s).sum::<f32>() as i32 + g.p(26.0);
        if x + w > limite { return; }
        let en = g.zona((x, y, w, h), Accion::VerCambios);
        if en { l.redondo(x, y, w, h, 6.0 * g.s, t.sobre, 255); }
        g.icono(l, Icono::Rama, (x + g.p(14.0)) as f32, cy, 12.5, t.tenue);
        let mut tx = (x + g.p(25.0)) as f32;
        for (i, (s, c)) in partes.iter().enumerate() { g.txt(l, s, tx, by, 11.5, if en && i == 0 { t.texto } else { *c }); tx += g.ancho(s, 11.5) + 8.0 * g.s; }
    }

    /// Cabecera, lista y borde del panel de terminales de abajo.
    fn pintar_abajo(&mut self, l: &mut Lienzo, g: &mut Grafico, b: Rect, hc: i32, lista: i32) {
        let t = g.t;
        let Some(a) = self.pestanas.get(self.activa).and_then(|p| p.abajo.as_ref()) else { return };
        // De cada una, su puesto en el grupo y cuántas son.
        let filas: Vec<(u32, usize, usize)> = a.grupos.iter().flat_map(|g| { let v = g.lista(); let n = v.len(); v.into_iter().enumerate().map(move |(i, id)| (id, i, n)) }).collect();
        let (act, marcadas) = (a.act, a.marcadas.clone());
        g.zona((b.0, b.1, b.2, hc), Accion::Nada);
        l.barra(b.0, b.1, b.2, hc, t.barra);
        l.rect(b.0, b.1 + hc - 1, b.2, 1, t.linea);
        let cy = (b.1 + hc / 2) as f32;
        let (ic, c) = self.agente_en(act).map_or((Icono::Terminal, t.tenue), |a| (AGENTES[a as usize].icono, AGENTES[a as usize].color));
        g.icono(l, ic, (b.0 + g.p(18.0)) as f32, cy, 13.0, c);
        let q = g.p(22.0);
        let mut x = b.0 + b.2 - q - g.p(8.0);
        for (i, a) in [(Icono::Abajo, Accion::Abajo), (Icono::Mas, Accion::AbajoNueva)] { g.boton(l, i, (x, b.1 + (hc - q) / 2, q, q), 12.0, false, a); x -= q + g.p(2.0); }
        let s = self.carpeta_corta(act);
        g.txt_max(l, &s, (b.0 + g.p(31.0)) as f32, cy + 4.0 * g.s, 12.0, (x - b.0 - g.p(40.0)) as f32, t.tenue);
        if lista > 0 {
            let (lx, ly) = (b.0 + b.2 - lista, b.1 + hc);
            let clip = l.recortar(lx, ly, lista, b.3 - hc);
            l.barra(lx, ly, lista, b.3 - hc, t.barra);
            l.rect(lx, ly, 1, b.3 - hc, t.linea);
            g.zona((lx, ly, lista, b.3 - hc), Accion::Nada);
            let hf = g.p(26.0);
            // Si no caben todas, la lista acompaña a la elegida.
            let caben = (((b.3 - hc - g.p(8.0)) / hf).max(1)) as usize;
            let ini = (filas.iter().position(|f| f.0 == act).unwrap_or(0) + 1).saturating_sub(caben);
            for (k, &(id, i, n)) in filas.iter().enumerate().skip(ini).take(caben) {
                let r = (lx + g.p(5.0), ly + g.p(4.0) + (k - ini) as i32 * hf, lista - g.p(10.0), hf);
                let en = g.zona(r, Accion::AbajoIr(id));
                let marcada = marcadas.contains(&id);
                if marcada { l.redondo(r.0, r.1 + 1, r.2, r.3 - 2, 6.0 * g.s, mezclar(t.barra, t.acento, if en { 85 } else { 60 }), 255); }
                else if id == act || en { l.redondo(r.0, r.1, r.2, r.3, 6.0 * g.s, if id == act { t.activo } else { t.sobre }, 255); }
                let c = (r.1 + hf / 2) as f32;
                // Las de un grupo van enlazadas por una línea, como en VS Code.
                let sangra = if n > 1 { g.p(13.0) } else { 0 };
                if n > 1 {
                    let (gx, gr, m) = (r.0 + g.p(9.0), g.p(1.0).max(1), r.1 + hf / 2);
                    let (y0, y1) = (if i == 0 { m } else { r.1 }, if i + 1 == n { m + gr } else { r.1 + hf });
                    l.rect(gx, y0, gr, y1 - y0, t.apagado);
                    l.rect(gx, m, g.p(6.0), gr, t.apagado);
                }
                let ix = r.0 + sangra;
                let p = self.paneles.get(&id);
                match p.and_then(|p| p.agente.as_ref()) {
                    Some(v) => { let a = &AGENTES[v.agente as usize]; g.icono(l, a.icono, (ix + g.p(13.0)) as f32, c, 12.0, a.color); }
                    // Punto verde: hay algo corriendo ahí.
                    None => { g.icono(l, Icono::Terminal, (ix + g.p(13.0)) as f32, c, 12.0, t.tenue); if p.and_then(|p| p.viva.as_ref()).is_some_and(|v| v.comun.estado.lock().fase == Fase::Corriendo) { l.circulo((ix + g.p(19.0)) as f32, c - 5.0 * g.s, 2.6 * g.s, t.verde); } }
                }
                let s = self.titulo(id);
                // Si el nombre no dice la carpeta, va a la derecha. Al pasar el ratón, su sitio es de la X.
                let mut fin = r.0 + r.2 - g.p(if en { 24.0 } else { 8.0 });
                let d = corta(&self.cwd(id));
                if !en && d != s { let w = g.ancho(&d, 11.0).min(60.0 * g.s); fin -= w as i32; g.txt_max(l, &d, fin as f32, c + 4.0 * g.s, 11.0, w + 1.0, t.apagado); fin -= g.p(6.0); }
                g.txt_max(l, &s, (ix + g.p(26.0)) as f32, c + 4.0 * g.s, 11.5, (fin - ix - g.p(26.0)) as f32, if id == act || marcada { t.texto } else { t.tenue });
                if en { let q = g.p(18.0); g.boton(l, Icono::Cerrar, (r.0 + r.2 - q - g.p(3.0), r.1 + (hf - q) / 2, q, q), 10.0, false, Accion::AbajoCerrar(id)); }
            }
            l.clip = clip;
        }
        let k = g.p(3.0);
        let en = g.zona((b.0, b.1 - 1 - k, b.2, 2 * k + 1), Accion::BordeAbajo);
        l.rect(b.0, b.1 - 1, b.2, 1, if en { t.acento } else { t.linea });
    }

    /// Los agentes parados hasta que respondas, del que más lleva esperando al último.
    fn esperando(&self) -> Vec<(u64, u32, u8)> {
        let mut v: Vec<_> = self.paneles.iter().filter_map(|(id, p)| match &p.charla { Some(c) => c.permiso.is_some().then(|| (c.desde(), *id, c.agente())), None => p.agente.as_ref().filter(|a| a.sit == Situacion::Espera).map(|a| (a.desde, *id, a.agente)) }).collect();
        v.sort_unstable();
        v
    }
    /// Aviso que insiste hasta que respondas; al tocarlo te lleva a esa terminal. Devuelve dónde terminan las pestañas.
    fn pintar_espera(&self, l: &mut Lienzo, g: &mut Grafico, fin: i32, alto: i32) -> i32 {
        let t = g.t;
        let v = if self.cfg.avisos { self.esperando() } else { vec![] };
        let Some(&(desde, _, a)) = v.first() else { return fin };
        // Si ya estás en uno de ellos, toca el siguiente.
        let ir = v[v.iter().position(|x| x.1 == self.foco()).map_or(0, |i| (i + 1) % v.len())].1;
        let nombre = AGENTES[a as usize].nombre;
        let s = match v.len() {
            // En una ventana angosta mandan las pestañas.
            n if l.w < g.p(700.0) => if n > 1 { n.to_string() } else { String::new() },
            1 => format!("{} te espera", nombre.split(' ').next().unwrap_or(nombre)),
            n => format!("{n} te esperan"),
        };
        let h = g.p(24.0);
        let w = g.p(24.0) + if s.is_empty() { 0 } else { g.ancho(&s, 11.5) as i32 + g.p(9.0) };
        let r = (fin - w, (alto - h) / 2, w, h);
        let fondo = mezclar(t.fondo, t.ambar, if g.zona(r, Accion::IrPanel(ir)) { 70 } else { 40 });
        l.redondo(r.0, r.1, r.2, r.3, h as f32 / 2.0, fondo, 255);
        g.txt(l, &s, (r.0 + g.p(23.0)) as f32, alto as f32 / 2.0 + 4.0 * g.s, 11.5, t.ambar);
        let libre = r.0 - g.p(8.0);
        let (x, y) = ((r.0 + g.p(12.0)) as f32, alto as f32 / 2.0);
        let k = 6.0 * g.s + 1.5;
        let z = ((x - k) as i32, (y - k) as i32, (2.0 * k) as i32 + 1, (2.0 * k) as i32 + 1);
        if !self.cfg.respira { punto_que_late(l, x, y, g.s, fondo, t.ambar, 1.0); return libre; }
        let bajo = copia(l.buf, l.w, z);
        punto_que_late(l, x, y, g.s, fondo, t.ambar, latido(g.ms.saturating_sub(desde)).0);
        let sobre = copia(l.buf, l.w, z);
        g.giros.push(Giro { r: z, x, y, fondo, que: Mueve::Late(desde, t.ambar), bajo, sobre });
        libre
    }

    // ── Pestañas ──────────────────────────────────────────────────────────────
    fn pintar_pestanas(&mut self, l: &mut Lienzo, g: &mut Grafico, bx: i32, alto: i32) {
        let t = g.t;
        l.barra(bx, 0, l.w - bx, alto, t.barra);
        g.zona((bx, 0, l.w - bx, alto), Accion::Mover);
        let tecla = |a| self.cfg.atajos.bonito(a);
        let lado = g.p(26.0);
        let ty = (alto - lado) / 2;
        // Botones de la ventana, a la derecha.
        let mut x = l.w - g.p(6.0) - lado;
        for (i, a) in [(Icono::Cerrar, Accion::Salir), (Icono::Maximizar, Accion::Maximizar), (Icono::Minimizar, Accion::Minimizar)] {
            g.boton(l, i, (x, ty, lado, lado), 14.0, false, a);
            x -= lado + g.p(2.0);
        }
        x -= g.p(8.0);
        g.boton(l, Icono::Campana, (x, ty, lado, lado), 16.0, self.notas.abierta, Accion::Campana);
        if !self.notas.abierta { g.rotula((x, ty, lado, lado), "Notificaciones", ""); }
        let n = self.notas.sin_leer();
        g.numerito(l, n, x + lado, ty);
        x -= lado + g.p(2.0);
        g.boton(l, Icono::Ajustes, (x, ty, lado, lado), 16.0, self.panel().is_some_and(|p| p.propia == Some(Propia::Ajustes)), Accion::VerAjustes);
        g.rotula((x, ty, lado, lado), "Ajustes", &tecla(Atajo::Ajustes));
        x -= lado + g.p(2.0);
        g.boton(l, Icono::Pulso, (x, ty, lado, lado), 16.0, self.panel().is_some_and(|p| p.propia == Some(Propia::Uso)), Accion::Uso);
        g.rotula((x, ty, lado, lado), "Estadísticas", &tecla(Atajo::Uso));
        x -= lado + g.p(2.0);
        g.boton(l, Icono::Medidor, (x, ty, lado, lado), 16.0, self.panel().is_some_and(|p| p.propia == Some(Propia::Limites)), Accion::Limites);
        g.rotula((x, ty, lado, lado), "Uso", "");
        x -= lado + g.p(2.0);
        g.boton(l, Icono::Grafo, (x, ty, lado, lado), 16.0, self.panel().is_some_and(|p| p.propia == Some(Propia::Memoria)), Accion::VerMemoria);
        g.rotula((x, ty, lado, lado), "Memoria", &tecla(Atajo::Memoria));
        // Las pestañas llegan hasta donde quepan después el «+» y su flecha, con aire antes de los botones.
        let fin = self.pintar_espera(l, g, x - g.p(8.0), alto) - lado - g.p(38.0);
        let mut x = bx;
        g.boton(l, Icono::Barra, (x + g.p(8.0), ty, lado, lado), 16.0, false, Accion::AlternarBarra);
        g.rotula((x + g.p(8.0), ty, lado, lado), if self.barra { "Ocultar la barra" } else { "Mostrar la barra" }, &tecla(Atajo::Barra));
        x += lado + g.p(16.0);
        // Un grupo plegado solo enseña la pestaña que estás usando.
        let grupo = |i: usize| self.pestanas[i].grupo.and_then(|g| self.grupos.iter().find(|x| x.id == g));
        let ver: Vec<usize> = (0..self.pestanas.len()).filter(|i| *i == self.activa || !grupo(*i).is_some_and(|g| g.plegado)).collect();
        let nombre_g = |s: &Self, gr: &Grupo| {
            if let Some((Renombre::Grupo(q), t)) = &s.renombra { if *q == gr.id { return format!("{t}▏"); } }
            let n = s.pestanas.iter().filter(|p| p.grupo == Some(gr.id)).count();
            if gr.plegado { format!("{} {n}", gr.nombre).trim().to_string() } else { gr.nombre.clone() }
        };
        // Lo que separa a un grupo de la pestaña suelta que lo sigue.
        const AIRE: f32 = 14.0;
        let mut fichas = 0;
        for gr in &self.grupos { fichas += g.ancho(&nombre_g(self, gr), 11.5) as i32 + g.p(30.0 + AIRE); }
        let an = ((fin - x - fichas) / ver.len().max(1) as i32).clamp(g.p(40.0), g.p(210.0));
        // La pestaña activa resalta por su fondo, su título en negrita y su raya. Se deriva del tema, así vale para todos.
        let fondo_act = mezclar(t.fondo, t.texto, 46);
        // Con grupos a la vista, una suelta no lleva color: el azul del tema es también el de un grupo.
        let suelta = if self.grupos.is_empty() { t.acento } else { t.tenue };
        let mut previo = None;
        for i in 0..self.pestanas.len() {
            if x + g.p(30.0) > fin { break; }
            let gr = grupo(i).cloned();
            let color = gr.as_ref().map(crate::proyectos::color_grupo);
            if let (Some(q), Some(c)) = (&gr, color) {
                if previo != Some(q.id) {
                    let s = nombre_g(self, q);
                    let hc = g.p(20.0);
                    let w = (g.ancho(&s, 11.5) as i32 + g.p(16.0)).max(g.p(14.0));
                    let r = (x + g.p(7.0), (alto - hc) / 2, w, hc);
                    let en = g.zona((x, 0, w + g.p(14.0), alto), Accion::Grupo(q.id));
                    l.redondo(r.0, r.1, r.2, r.3, 6.0 * g.s, if en { mezclar(c, 0xffffff, 40) } else { c }, 255);
                    g.fuentes.texto(l, UI_B, 11.5 * g.s, &s, (r.0 + g.p(8.0)) as f32, alto as f32 / 2.0 + 4.0 * g.s, contraste(c));
                    x += w + g.p(14.0);
                }
            }
            if gr.is_none() && previo.is_some() { x += g.p(AIRE); }
            previo = gr.as_ref().map(|q| q.id);
            if !ver.contains(&i) { continue; }
            if x + an > fin { break; }
            let r = (x, 0, an, alto);
            let en = g.zona(r, Accion::Pestana(i));
            let act = i == self.activa;
            if act { l.rect(x, 0, an, alto, fondo_act); } else if en { l.rect(x, 0, an, alto, t.sobre); }
            l.rect(x + an - 1, if act { 0 } else { g.p(10.0) }, 1, if act { alto } else { alto - g.p(20.0) }, t.linea);
            if act { l.rect(x, 0, an - 1, g.p(3.0).max(2), color.unwrap_or(suelta)); }
            else if let Some(c) = color { l.rect(x, 1, an - 1, g.p(1.0).max(1), mezclar(t.barra, c, 90)); }
            let foco = self.pestanas[i].foco;
            let p = self.paneles.get(&self.pestanas[i].principal());
            let ag = p.and_then(|p| p.quien());
            let sin_ver = { let v = self.pestanas[i].todas(); v.iter().any(|h| self.paneles.get(h).is_some_and(|p| p.sin_ver)) };
            let (cx, cy) = ((x + g.p(18.0)) as f32, alto as f32 / 2.0);
            match ag {
                Some((a, s)) => { let a = &AGENTES[a as usize]; g.icono(l, a.icono, cx, cy, 14.0, a.color); punto_estado(l, g, cx + 7.0 * g.s, cy - 6.0 * g.s, s, if act { fondo_act } else { t.barra }); }
                None => g.icono(l, if let Some(q) = p.and_then(|p| p.propia) { match q { Propia::Uso => Icono::Pulso, Propia::Limites => Icono::Medidor, Propia::Ajustes => Icono::Ajustes, Propia::Sub => Icono::Ramas, Propia::Memoria => Icono::Grafo, Propia::Agentes => Icono::Enchufe } } else if p.is_some_and(|p| p.vista.as_ref().is_some_and(|v| v.sucio())) { Icono::Lapiz } else if p.is_some_and(|p| p.vista.is_some()) { Icono::Archivo } else { Icono::Terminal }, cx, cy, 14.0, if act { t.texto } else { t.apagado }),
            }
            let cerrar = (en || act) && an > g.p(70.0);
            let max = (an - g.p(if cerrar { 58.0 } else { 40.0 })) as f32;
            let (tx, by) = ((x + g.p(31.0)) as f32, cy + 4.0 * g.s);
            match &self.renombra {
                Some((Renombre::Pestana(f), s)) if *f == foco => {
                    l.redondo(x + g.p(27.0), (cy - 10.0 * g.s) as i32, max as i32 + g.p(6.0), g.p(20.0), 4.0 * g.s, t.sobre, 255);
                    l.borde(x + g.p(27.0), (cy - 10.0 * g.s) as i32, max as i32 + g.p(6.0), g.p(20.0), 4.0 * g.s, t.acento, 255);
                    g.txt_max(l, &format!("{s}▏"), tx, by, 12.0, max, t.texto);
                }
                _ => { let s = self.titulo_pestana(i); g.fuentes.texto_max(l, if act { UI_B } else { UI }, 12.0 * g.s, &s, tx, by, max, if act || sin_ver { t.texto } else { t.tenue }); }
            }
            if cerrar { let q = g.p(18.0); g.boton(l, Icono::Cerrar, (x + an - q - g.p(6.0), (alto - q) / 2, q, q), 11.0, false, Accion::CerrarPestana(i)); }
            x += an;
        }
        g.boton(l, Icono::Mas, (x + g.p(6.0), ty, lado, lado), 15.0, false, Accion::NuevaPestana);
        g.rotula((x + g.p(6.0), ty, lado, lado), "Nueva pestaña", &self.cfg.atajos.bonito(Atajo::NuevaPestana));
        g.boton(l, Icono::Abajo, (x + g.p(6.0) + lado, ty, g.p(18.0), lado), 10.0, false, Accion::MenuNueva);
        g.rotula((x + g.p(6.0) + lado, ty, g.p(18.0), lado), "Más para abrir", "");
        l.rect(bx, alto - 1, l.w - bx, 1, t.linea);
    }

    // ── Barra izquierda ───────────────────────────────────────────────────────
    fn pintar_barra(&mut self, l: &mut Lienzo, g: &mut Grafico, bw: i32, alto: i32) {
        let t = g.t;
        let h = l.h;
        l.barra(0, alto, bw, h - alto, t.barra);
        g.zona((0, alto, bw, h - alto), Accion::Nada);
        l.rect(bw - 1, alto, 1, h - alto, t.linea);
        // Archivos, sesiones y buscar; a la derecha, esconder la barra.
        let (m, lado, hc) = (g.p(8.0), g.p(26.0), g.p(38.0));
        let y = alto + (hc - lado) / 2;
        g.boton(l, Icono::Carpeta, (m, y, lado, lado), 16.0, self.modo_archivos, Accion::Modo(true));
        let n = self.paneles.values().filter(|p| p.vista.as_ref().is_some_and(|v| v.sucio())).count();
        g.numerito(l, n, m + lado, y);
        g.rotula((m, y, lado, lado), "Carpetas", "");
        if n > 0 { g.explica((m, y, lado, lado), || format!("{n} {} sin guardar", if n == 1 { "archivo" } else { "archivos" })); }
        g.boton(l, Icono::Chat, (m + lado + g.p(4.0), y, lado, lado), 16.0, !self.modo_archivos, Accion::Modo(false));
        g.rotula((m + lado + g.p(4.0), y, lado, lado), "Sesiones", "");
        g.boton(l, Icono::Buscar, (m + 2 * (lado + g.p(4.0)), y, lado, lado), 15.0, false, Accion::Paleta);
        g.rotula((m + 2 * (lado + g.p(4.0)), y, lado, lado), "Buscar", &self.cfg.atajos.bonito(Atajo::Paleta));
        g.boton(l, Icono::Cerrar, (bw - m - lado, y, lado, lado), 13.0, false, Accion::AlternarBarra);
        g.rotula((bw - m - lado, y, lado, lado), "Ocultar la barra", &self.cfg.atajos.bonito(Atajo::Barra));
        if self.modo_archivos { self.pintar_arbol(l, g, bw, alto + hc); } else { self.pintar_agentes(l, g, bw, alto + hc); }
        let k = g.p(3.0);
        if g.zona((bw - k, alto, 2 * k, h - alto), Accion::AnchoBarra) { l.rect(bw - 1, alto, 1, h - alto, t.acento); }
    }

    fn pintar_agentes(&mut self, l: &mut Lienzo, g: &mut Grafico, bw: i32, alto: i32) {
        let t = g.t;
        let m = g.p(10.0);
        let an = bw - 2 * m;
        let mut y = alto + g.p(4.0);
        let hb = g.p(30.0);
        let base = |y: i32, h: i32, g: &Grafico| (y + h / 2) as f32 + 4.2 * g.s;
        // Nueva sesión; a la derecha, los demás agentes instalados.
        l.redondo(m, y, an, hb, 7.0 * g.s, t.sobre, 255);
        let en = g.zona((m, y, an, hb), Accion::NuevaSesion(0));
        if en { l.redondo(m, y, an, hb, 7.0 * g.s, t.activo, 255); }
        g.icono(l, Icono::Mas, (m + g.p(15.0)) as f32, (y + hb / 2) as f32, 14.0, t.texto);
        g.txt(l, "Nueva sesión", (m + g.p(29.0)) as f32, base(y, hb, g), 12.5, t.texto);
        let mut x = m + an - g.p(3.0);
        for a in self.instalados.iter().rev().copied() {
            let q = g.p(24.0);
            x -= q;
            if x < m + g.p(112.0) { break; }
            let rr = (x, y + (hb - q) / 2, q, q);
            if g.zona(rr, Accion::NuevaSesion(a)) { l.redondo(rr.0, rr.1, q, q, 5.0 * g.s, mezclar(t.activo, t.texto, 24), 255); }
            let d = &AGENTES[a as usize];
            g.icono(l, d.icono, (x + q / 2) as f32, (y + hb / 2) as f32, 13.5, d.color);
            g.rotula(rr, &format!("Nueva sesión de {}", d.nombre), "");
        }
        y += hb + g.p(6.0);
        // Buscador
        g.zona((m, y, an, hb), Accion::Buscador);
        let foco = self.campo == Campo::Barra;
        l.redondo(m, y, an, hb, 7.0 * g.s, t.fondo, 255);
        l.borde(m, y, an, hb, 7.0 * g.s, if foco { t.acento } else { t.linea }, 255);
        g.icono(l, Icono::Buscar, (m + g.p(15.0)) as f32, (y + hb / 2) as f32, 13.0, t.tenue);
        let bx = (m + g.p(29.0)) as f32;
        if self.buscador.is_empty() && !foco { g.txt(l, if self.historial { "Buscar en el historial" } else { "Buscar sesiones" }, bx, base(y, hb, g), 12.5, t.apagado); }
        else {
            let q = self.buscador.clone();
            let fin = g.ancho(&q, 12.5).min((an - g.p(42.0)) as f32);
            g.txt_max(l, &q, bx, base(y, hb, g), 12.5, (an - g.p(40.0)) as f32, t.texto);
            if foco { l.rect((bx + fin + 1.0) as i32, y + g.p(8.0), g.p(1.0).max(1), hb - g.p(16.0), t.acento); }
        }
        y += hb + g.p(8.0);

        // Pie: el historial completo.
        let hp = g.p(PIE);
        let pie = l.h - hp;
        let hy = l.h - hp;
        l.rect(0, hy, bw - 1, 1, t.linea);
        let en = g.zona((0, hy, bw, hp), Accion::Historial);
        if en || self.historial { l.rect(0, hy + 1, bw - 1, hp, t.sobre); }
        g.icono(l, if self.historial { Icono::Volver } else { Icono::Historial }, (m + g.p(9.0)) as f32, (hy + hp / 2) as f32, 14.0, t.tenue);
        g.txt(l, if self.historial { "Volver a los activos" } else { "Todo el historial" }, (m + g.p(24.0)) as f32, base(hy, hp, g), 12.0, t.tenue);
        if !self.historial { let n = self.indice.sesiones.len().to_string(); g.der(l, &n, (bw - m - g.p(4.0)) as f32, base(hy, hp, g), 11.5, t.apagado); }

        if self.historial { self.pintar_historial(l, g, bw, y, pie); return; }

        struct Fila { es_chat: bool, marca: Option<(String, u32)>, proy: String, id: u32, ag: u8, nom: String, det: String, sit: Situacion, desde: u64, fuera: bool, /** El chat que la pidió, y el suyo. */ madre: Option<String>, chat: String, /** Una de Claude en segundo plano. */ fondo: Option<String> }
        let mut v: Vec<Fila> = vec![];
        for p in &self.pestanas {
            let hs = p.todas();
            for id in hs {
                if let Some(c) = self.paneles.get(&id).and_then(|p| p.charla.as_ref()).filter(|c| !c.g.cosas.is_empty()) {
                    v.push(Fila { es_chat: true, marca: self.proyecto_de(&c.g.casa()), proy: corta(&c.g.casa()), id, ag: c.agente(), nom: c.titulo(), det: String::new(), sit: c.situacion(), desde: c.desde(), fuera: false, madre: c.g.madre.clone(), chat: c.g.id.clone(), fondo: None });
                }
                if let Some(a) = self.paneles.get(&id).and_then(|p| p.agente.as_ref()) {
                    v.push(Fila { es_chat: false, marca: p.grupo.and_then(|g| self.grupos.iter().find(|x| x.id == g)).filter(|g| !g.carpetas.is_empty()).map(|g| (g.nombre.clone(), crate::proyectos::color_grupo(g))).or_else(|| self.proyecto_de(&self.cwd(id))), proy: corta(&self.cwd(id)), id, ag: a.agente, nom: if a.nombre.is_empty() { AGENTES[a.agente as usize].nombre.into() } else { a.nombre.clone() }, det: a.detalle.clone(), sit: a.a_la_vista(), desde: a.desde, fuera: false, madre: None, chat: self.madre_terminal(id).unwrap_or_default(), fondo: None });
                }
            }
        }
        // Lo de fuera de esta ventana, solo si es de la carpeta donde estás. Al buscar se ve todo.
        let aqui = self.cwd(self.foco());
        let todo = !self.buscador.is_empty() || aqui == home();
        // La que ya se ve en una terminal de aquí no se repite.
        let vistas: Vec<&str> = self.paneles.values().filter_map(|p| p.agente.as_ref()?.sesion.as_deref()).collect();
        for f in self.externos.iter().filter(|f| !vistas.contains(&f.session_id.as_str())).filter(|f| todo || f.fondo().is_some() || std::path::Path::new(&f.cwd).starts_with(&aqui)) {
            let sit = match f.status.as_deref() { Some("busy" | "shell") => Situacion::Trabajando, Some("idle") | None => Situacion::Listo, _ => Situacion::Espera };
            v.push(Fila { es_chat: false, marca: self.proyecto_de(std::path::Path::new(&f.cwd)), proy: corta(std::path::Path::new(&f.cwd)), id: 0, ag: 0, nom: f.name.clone().unwrap_or_else(|| "Claude Code".into()), det: String::new(), sit, desde: f.status_updated_at.unwrap_or(0), fuera: true, madre: None, chat: String::new(), fondo: f.fondo().map(String::from) });
        }
        let q = self.buscador.to_lowercase();
        v.retain(|f| q.is_empty() || f.nom.to_lowercase().contains(&q) || f.proy.to_lowercase().contains(&q));
        // Lo que pide atención va primero; dentro de cada grupo, lo más reciente.
        let grupo = |f: &Fila| match (f.fuera, f.sit) { (true, _) if f.fondo.is_some() => 3, (true, _) => 4, (_, Situacion::Espera) => 0, (_, Situacion::Trabajando) => 1, _ => 2 };
        v.sort_by_key(|f| (grupo(f), std::cmp::Reverse(f.desde)));
        // Las que abrió otro chat van debajo de él, salvo si te esperan. Buscando se ve todo suelto.
        let abiertos: Vec<String> = v.iter().map(|f| f.chat.clone()).collect();
        let (hijas, mut v): (Vec<Fila>, Vec<Fila>) = v.into_iter().partition(|f| q.is_empty() && f.sit != Situacion::Espera && f.madre.as_ref().is_some_and(|m| abiertos.contains(m)));
        // Si trabaja alguna suya, él también cuenta como trabajando.
        for f in &mut v { if f.sit == Situacion::Listo && hijas.iter().any(|h| h.sit == Situacion::Trabajando && h.madre.as_ref() == Some(&f.chat)) { f.sit = Situacion::Trabajando; } }
        v.sort_by_key(|f| (grupo(f), std::cmp::Reverse(f.desde)));
        let clip = l.recortar(0, y, bw - 1, pie - y);
        let ini = y;
        y -= self.desliza as i32;
        let foco = self.foco();
        let hi = g.p(46.0);
        let der = (bw - m - g.p(3.0)) as f32;
        let tx = (m + g.p(31.0)) as f32;
        // Cada título pliega lo suyo, menos «Te esperan». Buscando se ve todo. Devuelve si está abierta.
        let cabeza = |l: &mut Lienzo, g: &mut Grafico, y: &mut i32, k: u8, s: &str, n: usize, c: u32| {
            *y += g.p(6.0);
            let (y0, y1) = ((*y).max(ini), (*y + g.p(24.0)).min(pie));
            let en = k > 0 && y1 > y0 && g.zona((g.p(5.0), y0, bw - g.p(11.0), y1 - y0), Accion::Seccion(k));
            let cerrada = k > 0 && q.is_empty() && self.plegadas.contains(&k);
            let by = (*y + g.p(16.0)) as f32;
            let w = g.txt_b(l, s, (m + g.p(2.0)) as f32, by, 11.0, if en { t.texto } else { c });
            if k != 4 || cerrada { g.txt(l, &n.to_string(), w + 7.0 * g.s, by, 11.0, t.apagado); }
            // La flecha solo sale cuando hace falta.
            if en || cerrada { g.icono(l, if cerrada { Icono::Derecha } else { Icono::Abajo }, der - 5.0 * g.s, by - 4.0 * g.s, 9.0, if en { t.texto } else { t.apagado }); }
            *y += g.p(25.0);
            !cerrada
        };
        let (c0, c1) = (g.p(5.0), bw - g.p(11.0));
        let caja = |y: i32| (c0, y, c1, hi);
        for (k, (seccion, nombre, color)) in [(0, "Te esperan", t.ambar), (1, "Trabajando", t.texto), (2, "Listos", t.tenue), (5, "En segundo plano", t.tenue), (3, "En otras ventanas", t.tenue)].into_iter().enumerate() {
            let n = v.iter().filter(|f| grupo(f) == k).count();
            if n == 0 { continue; }
            if !cabeza(l, g, &mut y, seccion, nombre, n, color) { continue; }
            for f in v.iter().filter(|f| grupo(f) == k) {
                let r = caja(y);
                let vis = y + hi > ini && y < pie;
                let va = match &f.fondo { Some(j) => Some(Accion::VerFondo(j.clone())), None => (!f.fuera).then_some(Accion::IrPanel(f.id)) };
                let en = vis && va.is_some_and(|a| g.zona((r.0, y.max(ini), r.2, (y + hi).min(pie) - y.max(ini)), a));
                if !f.fuera && f.id == foco { l.redondo(r.0, r.1, r.2, r.3, 8.0 * g.s, t.activo, 255); } else if en { l.redondo(r.0, r.1, r.2, r.3, 8.0 * g.s, t.sobre, 255); }
                let d = &AGENTES[f.ag as usize];
                let (cx, cy) = ((m + g.p(12.0)) as f32, (y + hi / 2) as f32);
                let bajo = if !f.fuera && f.id == foco { t.activo } else if en { t.sobre } else { t.barra };
                icono_sesion(l, g, (cx, cy), f.ag, f.es_chat, if f.fuera { mezclar(t.barra, crate::agentes::visible(d.color, &t), 150) } else { d.color }, bajo);
                punto_estado(l, g, cx + 8.0 * g.s, cy - 7.5 * g.s, f.sit, if !f.fuera && f.id == foco { t.activo } else { t.barra });
                let w = g.reloj(l, f.desde, der, (y + g.p(19.0)) as f32, 10.5, t.apagado);
                g.txt_max(l, &f.nom, tx, (y + g.p(19.0)) as f32, 13.0, der - tx - w - 8.0 * g.s, if f.fuera { mezclar(t.barra, t.texto, 190) } else { t.texto });
                // Segunda línea: el proyecto y qué está pasando.
                let que = match f.sit { Situacion::Trabajando if !f.det.is_empty() => f.det.clone(), Situacion::Trabajando if f.fuera => "trabajando".into(), Situacion::Espera if f.fuera => "te espera".into(), _ => String::new() };
                let by = (y + g.p(35.0)) as f32;
                let der = if f.fuera { der } else { self.pintar_cuenta(l, g, f.id, der, y + g.p(31.0), (ini, pie)) };
                let mitad = if que.is_empty() { der - tx } else { (der - tx) * 0.5 };
                let (s, c) = match &f.marca { Some((n, c)) => { marca(l, g, y, hi, *c); (n, mezclar(*c, t.texto, 40)) } None => (&f.proy, t.tenue) };
                let w = g.ancho(s, 11.0).min(mitad);
                g.txt_max(l, s, tx, by, 11.0, mitad, c);
                // Dentro de un proyecto, en qué carpeta trabaja.
                let que = if f.marca.as_ref().is_some_and(|m| m.0 != f.proy) && que.is_empty() { f.proy.clone() } else { que };
                if !que.is_empty() { g.txt_max(l, &format!("·  {que}"), tx + w + 5.0 * g.s, by, 11.0, der - tx - w - 5.0 * g.s, if f.sit == Situacion::Espera { t.ambar } else { t.apagado }); }
                y += hi + g.p(1.0);
                if !f.fuera { y = self.pintar_subs(l, g, f.id, y, bw, (ini, pie)); }
                for h in hijas.iter().filter(|h| h.madre.as_ref() == Some(&f.chat)) {
                    let hh = g.p(29.0);
                    if y + hh > ini && y < pie {
                        let r = (m + g.p(20.0), y, c0 + c1 - m - g.p(20.0), hh);
                        let en = g.zona((r.0, y.max(ini), r.2, (y + hh).min(pie) - y.max(ini)), Accion::IrPanel(h.id));
                        let este = h.id == foco;
                        l.rect(m + g.p(12.0), y - g.p(1.0), g.p(1.0).max(1), hh, t.linea);
                        if este || en { l.redondo(r.0, r.1, r.2, r.3, 7.0 * g.s, if este { t.activo } else { t.sobre }, 255); }
                        let d = &AGENTES[h.ag as usize];
                        let (cx, cy) = ((r.0 + g.p(14.0)) as f32, (y + hh / 2) as f32);
                        g.icono(l, d.icono, cx, cy, 13.5, d.color);
                        punto_estado(l, g, cx + 7.0 * g.s, cy - 6.0 * g.s, h.sit, if este { t.activo } else { t.barra });
                        let w = g.reloj(l, h.desde, der, cy + 4.0 * g.s, 10.5, t.apagado);
                        let tx = cx + 15.0 * g.s;
                        g.txt_max(l, &h.nom, tx, cy + 4.3 * g.s, 12.0, der - tx - w - 8.0 * g.s, if este { t.texto } else { mezclar(t.barra, t.texto, 200) });
                    }
                    y += hh + g.p(1.0);
                }
                // Las que ya cerraste siguen aquí, con cómo quedaron. Un clic las vuelve a abrir.
                let mut cerradas: Vec<_> = self.paneles.get(&f.id).filter(|_| q.is_empty() && !f.chat.is_empty()).and_then(|p| p.charla.as_ref()).map(|c| c.g.hijas.iter().filter(|h| !abiertos.contains(&h.id)).cloned().collect()).unwrap_or_default();
                cerradas.sort_by_key(|h: &crate::charla::Hija| std::cmp::Reverse(h.t));
                for h in cerradas {
                    let hh = g.p(27.0);
                    if y + hh > ini && y < pie {
                        let r = (m + g.p(20.0), y, c0 + c1 - m - g.p(20.0), hh);
                        let (z0, zh) = (y.max(ini), (y + hh).min(pie) - y.max(ini));
                        let en = g.zona((r.0, z0, r.2, zh), Accion::Charla(f.id, crate::charla::Boton::Abrir(h.id.clone())));
                        l.rect(m + g.p(12.0), y - g.p(1.0), g.p(1.0).max(1), hh, t.linea);
                        if en { l.redondo(r.0, r.1, r.2, r.3, 7.0 * g.s, t.sobre, 255); }
                        let d = &AGENTES[crate::charla::motor::agente(&h.motor) as usize];
                        let (cx, cy) = ((r.0 + g.p(14.0)) as f32, (y + hh / 2) as f32);
                        g.icono(l, d.icono, cx, cy, 13.0, mezclar(t.barra, crate::agentes::visible(d.color, &t), 150));
                        let w = if en {
                            let k = g.p(20.0);
                            let x = g.zona((der as i32 - k, z0, k + g.p(6.0), zh), Accion::Charla(f.id, crate::charla::Boton::OlvidarHija(h.id.clone())));
                            g.icono(l, Icono::Cerrar, der - 6.0 * g.s, cy, 9.0, if x { t.texto } else { t.apagado });
                            k as f32
                        } else { g.reloj(l, h.t, der, cy + 4.0 * g.s, 10.5, t.apagado) };
                        g.icono(l, if h.falla { Icono::Cerrar } else { Icono::Visto }, der - w - 10.0 * g.s, cy, if h.falla { 9.0 } else { 11.0 }, if h.falla { t.rojo } else { t.verde });
                        let tx = cx + 15.0 * g.s;
                        g.txt_max(l, &h.titulo, tx, cy + 4.3 * g.s, 12.0, der - tx - w - 22.0 * g.s, if en { t.texto } else { t.tenue });
                    }
                    y += hh + g.p(1.0);
                }
            }
        }
        // Lo último que cerraste, para retomarlo con un clic.
        let abiertas: Vec<&str> = self.paneles.values().flat_map(|p| [p.agente.as_ref().and_then(|a| a.sesion.as_deref()), p.charla.as_ref().map(|c| c.g.id.as_str())]).flatten().collect();
        // En un proyecto, las de todas sus carpetas.
        let mio = self.proyecto_de(&aqui).map(|p| p.0);
        let de_aqui = |s: &Sesion| s.cwd.starts_with(&aqui) || mio.is_some() && self.proyecto_de(&s.cwd).map(|p| p.0) == mio;
        let rec: Vec<&Sesion> = self.historial_visible().into_iter().filter(|s| !self.indice.fuera.contains(&s.id) && !abiertas.contains(&s.id.as_str()) && (todo || de_aqui(s))).take(if q.is_empty() { 6 } else { 20 }).collect();
        if !rec.is_empty() {
            let s = if todo { "Recientes".into() } else { format!("Recientes en {}", mio.clone().unwrap_or_else(|| corta(&aqui))) };
            let abierta = cabeza(l, g, &mut y, 4, &s, rec.len(), t.tenue);
            for s in rec.iter().filter(|_| abierta) {
                if y + hi > ini && y < pie { self.pintar_vieja(l, g, s, y, bw, (ini, pie), false); }
                y += hi + g.p(1.0);
            }
        }
        if v.is_empty() && rec.is_empty() { g.txt(l, if q.is_empty() { "Aún no hay sesiones en esta carpeta" } else { "Sin resultados" }, (m + g.p(2.0)) as f32, (y + g.p(20.0)) as f32, 12.0, t.tenue); }
        g.max_desliza = ((y + g.p(8.0) + self.desliza as i32 - pie).max(0)) as f32;
        l.clip = clip;
    }

    /// Una sesión que no está abierta aquí: con el color de su proyecto, y el chat distinto de la terminal.
    fn pintar_vieja(&self, l: &mut Lienzo, g: &mut Grafico, s: &Sesion, y: i32, bw: i32, (ini, fin): (i32, i32), fuera: bool) {
        let t = g.t;
        let (m, hi) = (g.p(10.0), g.p(46.0));
        let r = (g.p(5.0), y, bw - g.p(11.0), hi);
        let en = g.zona((r.0, y.max(ini), r.2, (y + hi).min(fin) - y.max(ini)), if fuera { Accion::Nada } else { Accion::Retomar(s.id.clone()) });
        if en && !fuera { l.redondo(r.0, r.1, r.2, r.3, 8.0 * g.s, t.sobre, 255); }
        icono_sesion(l, g, ((m + g.p(12.0)) as f32, (y + hi / 2) as f32), s.agente, s.chat, mezclar(t.barra, crate::agentes::visible(AGENTES[s.agente as usize].color, &t), 200), if en && !fuera { t.sobre } else { t.barra });
        let (tx, der) = ((m + g.p(31.0)) as f32, (bw - m - g.p(3.0)) as f32);
        let (a, b) = ((y + g.p(19.0)) as f32, (y + g.p(35.0)) as f32);
        let w = g.reloj(l, s.t, der, a, 10.5, t.apagado);
        g.txt_max(l, &s.titulo, tx, a, 12.5, der - tx - w - 8.0 * g.s, mezclar(t.barra, t.texto, 215));
        let carpeta = if fuera { "Abierta en otra ventana".into() } else { corta(&s.cwd) };
        let c = if fuera { t.ambar } else { t.apagado };
        match self.proyecto_de(&s.cwd) {
            Some((n, p)) => {
                marca(l, g, y, hi, p);
                let x = tx + g.ancho(&n, 11.0).min(der - tx);
                g.txt_max(l, &n, tx, b, 11.0, der - tx, mezclar(p, t.texto, 40));
                if n != carpeta && der - x > 24.0 * g.s { g.txt_max(l, &format!("·  {carpeta}"), x + 5.0 * g.s, b, 11.0, der - x - 5.0 * g.s, c); }
            }
            None => g.txt_max(l, &carpeta, tx, b, 11.0, der - tx, c),
        }
    }

    /// Todo lo anterior, de las terminales y del chat, con lo más reciente arriba.
    fn pintar_historial(&mut self, l: &mut Lienzo, g: &mut Grafico, bw: i32, ini: i32, fin: i32) {
        let t = g.t;
        let hi = g.p(46.0) + g.p(1.0);
        let clip = l.recortar(0, ini, bw - 1, fin - ini);
        let v = self.historial_visible();
        g.max_desliza = ((v.len() as i32 * hi - (fin - ini)).max(0)) as f32;
        let des = self.desliza.min(g.max_desliza) as i32;
        for (i, s) in v.iter().enumerate().skip((des / hi) as usize).take(((fin - ini) / hi + 2) as usize) {
            let fuera = self.indice.fuera.contains(&s.id) && !self.paneles.values().any(|p| p.agente.as_ref().is_some_and(|a| a.sesion.as_deref() == Some(&s.id)));
            self.pintar_vieja(l, g, s, ini + i as i32 * hi - des, bw, (ini, fin), fuera);
        }
        if v.is_empty() { g.txt(l, "Sin resultados", g.p(12.0) as f32, (ini + g.p(20.0)) as f32, 12.0, t.tenue); }
        l.clip = clip;
    }

    fn pintar_arbol(&mut self, l: &mut Lienzo, g: &mut Grafico, bw: i32, alto: i32) {
        // Siempre el proyecto o la carpeta de lo que está activo, también después de un «cd».
        self.situar_arbol(false);
        self.arbol_al_dia();
        let sucios: Vec<&std::path::PathBuf> = self.paneles.values().filter_map(|p| p.vista.as_ref()).filter(|v| v.sucio()).map(|v| &v.ruta).collect();
        let t = g.t;
        let m = g.p(10.0);
        let ini = alto + g.p(2.0);
        let clip = l.recortar(0, ini, bw - 1, l.h - ini);
        let hf = g.p(23.0);
        g.max_desliza = ((self.arbol.filas.len() as i32 * hf - (l.h - ini) + g.p(8.0)).max(0)) as f32;
        let des = self.desliza.min(g.max_desliza) as i32;
        for (i, f) in self.arbol.filas.iter().enumerate().skip((des / hf) as usize).take(((l.h - ini) / hf + 2) as usize) {
            let y = ini + i as i32 * hf - des;
            let en = g.zona((g.p(5.0), y.max(ini), bw - g.p(11.0), y + hf - y.max(ini)), Accion::Arbol(f.ruta.clone(), f.dir));
            let abierto = !f.dir && self.panel().and_then(|p| p.vista.as_ref()).is_some_and(|v| v.ruta == f.ruta);
            let elegido = self.arbol.sel.contains(&f.ruta);
            if en || abierto || elegido { l.redondo(g.p(5.0), y, bw - g.p(11.0), hf, 5.0 * g.s, if elegido { mezclar(t.barra, t.acento, if en { 80 } else { 58 }) } else if abierto { t.activo } else { t.sobre }, 255); }
            let x = m + g.p(f.prof as f32 * 12.0);
            let cy = (y + hf / 2) as f32;
            let oculto = f.nombre.starts_with('.');
            if f.dir { g.icono(l, if self.arbol.abierto(&f.ruta) { Icono::Abajo } else { Icono::Derecha }, (x + g.p(4.0)) as f32, cy, 10.0, t.apagado); }
            g.icono(l, if f.dir { Icono::Carpeta } else { Icono::Archivo }, (x + g.p(18.0)) as f32, cy, 13.0, if f.dir { mezclar(t.barra, t.acento, if oculto { 120 } else { 210 }) } else { t.apagado });
            let tx = (x + g.p(30.0)) as f32;
            // Escribiendo su nombre.
            let edita = match &self.renombra { Some((Renombre::Archivo(p, e), s)) if *p == f.ruta => Some((s, e.as_str())), Some((Renombre::Nuevo(..), s)) if f.ruta.as_os_str().is_empty() => Some((s, "")), _ => None };
            if let Some((s, e)) = edita {
                let (bx, w) = (tx as i32 - g.p(5.0), bw - g.p(8.0) - tx as i32 + g.p(5.0));
                g.zona((bx, y, w, hf), Accion::Nada);
                l.redondo(bx, y + g.p(1.0), w, hf - g.p(2.0), 4.0 * g.s, t.fondo, 255);
                l.borde(bx, y + g.p(1.0), w, hf - g.p(2.0), 4.0 * g.s, t.acento, 255);
                let fin = (bx + w) as f32 - 6.0 * g.s;
                // Si no cabe, se ve el final, que es donde se escribe.
                let mut v = format!("{s}▏");
                while v.chars().count() > 1 && g.ancho(&v, 12.0) > fin - tx { v.remove(0); }
                let q = g.txt(l, &v, tx, cy + 4.0 * g.s, 12.0, t.texto);
                if !e.is_empty() && q < fin { g.txt_max(l, e, q, cy + 4.0 * g.s, 12.0, fin - q, t.apagado); }
                continue;
            }
            let (est, repo) = (self.arbol.git.de(&f.ruta), self.arbol.git.repo(&f.ruta));
            let fin = crate::estados::pintar(l, g, ((bw - g.p(14.0)) as f32, cy), est, repo, f.dir, sucios.contains(&&f.ruta));
            let (ini_m, fin_m) = (fin as i32, bw - g.p(8.0));
            if fin_m - ini_m > g.p(8.0) && y >= ini {
                // Con su propia zona, para que se redibuje al llegar a la marca; el clic hace lo mismo que en la fila.
                let r = (ini_m, y, fin_m - ini_m, hf);
                g.zona(r, Accion::Arbol(f.ruta.clone(), f.dir));
                g.explica(r, || crate::estados::decir(est, repo, f.dir, sucios.contains(&&f.ruta)));
            }
            if f.prof == 0 { g.fuentes.texto_max(l, UI_B, 12.5 * g.s, &f.nombre, tx, cy + 4.2 * g.s, fin - tx, t.texto); continue; }
            g.txt_max(l, &f.nombre, tx, cy + 4.0 * g.s, 12.0, fin - tx, if let Some(e) = est.filter(|_| repo.is_none()) { crate::estados::color(g, e) } else if oculto { t.apagado } else if f.dir { t.texto } else { mezclar(t.barra, t.texto, 205) });
        }
        if self.arbol.filas.is_empty() { g.txt(l, "Carpeta vacía", (m + g.p(2.0)) as f32, (ini + g.p(16.0)) as f32, 12.0, t.apagado); }
        l.clip = clip;
    }

    // ── Terminal ──────────────────────────────────────────────────────────────
    fn pintar_panel(&mut self, l: &mut Lienzo, g: &mut Grafico, id: u32, r: Rect, foco: bool) {
        let t = g.t;
        let Some(p) = self.paneles.get(&id) else { return };
        let Some(v) = &p.viva else {
            if let Some(e) = &p.error { g.txt(l, e, (r.0 + g.pad.0) as f32, (r.1 + g.p(24.0)) as f32, 13.0, t.rojo); }
            return;
        };
        if !g.parcial { v.comun.sucio.store(false, Relaxed); }
        let mut term = v.term.lock();
        // Al dibujar todo, lo que la terminal tenía apuntado como cambiado ya queda al día.
        if !g.parcial { let _ = term.damage(); term.reset_damage(); }
        let e = v.comun.estado.lock();
        let c = term.renderable_content();
        let (cw, ch, cb) = g.celda;
        let (cols, filas) = (term.columns(), term.screen_lines());
        let off = c.display_offset as i32;
        // Lo que se está dictando, desde el cursor. Si no cabe debajo, todo sube, como haría la terminal al escribirlo.
        let previa = self.previa(id).filter(|_| off == 0).map(|(s, firme)| {
            let sangria = (e.fase != Fase::Prompt).then_some(c.cursor.point.column.0.min(2));
            (crate::dictado::previa::acomodar(&s, c.cursor.point.column.0, cols, sangria), firme)
        });
        let sube = previa.as_ref().map_or(0, |p| (c.cursor.point.line.0 + p.0.1.0 as i32 - filas as i32 + 1).max(0));
        let (ox, oy) = (r.0 + g.pad.0, r.1 + g.pad.1 - sube * ch);
        let alterna = c.mode.contains(TermMode::ALT_SCREEN);
        let rejilla = term.grid();
        let col = |x: Color, tenue: bool| -> u32 {
            let v = match x {
                Color::Spec(c) => (c.r as u32) << 16 | (c.g as u32) << 8 | c.b as u32,
                Color::Indexed(i) => c.colors[i as usize].map(|c| (c.r as u32) << 16 | (c.g as u32) << 8 | c.b as u32).unwrap_or_else(|| t.indexado(i)),
                Color::Named(n) => match c.colors[n].map(|c| (c.r as u32) << 16 | (c.g as u32) << 8 | c.b as u32) {
                    Some(v) => v,
                    None => match n {
                        NamedColor::Foreground | NamedColor::BrightForeground => t.texto,
                        NamedColor::Background => t.fondo,
                        NamedColor::Cursor => t.acento,
                        NamedColor::DimForeground => mezclar(t.fondo, t.texto, 160),
                        n if (n as usize) < 16 => t.base[n as usize],
                        n => mezclar(t.fondo, t.base[(n as usize - NamedColor::DimBlack as usize) & 7], 160),
                    },
                },
            };
            if tenue { mezclar(t.fondo, v, 150) } else { v }
        };

        // Bloques visibles: (id, y inicial, y final, fila de la cabecera)
        let mut bl: Vec<(u32, i32, i32, Option<i32>)> = vec![];
        if !alterna {
            if let Some(n) = terminal::bloque_en(&term, Line(-off)) { bl.push((n, r.1, r.1 + r.3, None)); }
            for f in 0..filas as i32 {
                if let Some((b'p', n)) = terminal::marca_fila(&term, Line(f - off)) {
                    let y = oy + f * ch;
                    match bl.last_mut() {
                        Some(u) if u.0 == n => { if u.3.is_none() && (f == 0 || !matches!(terminal::marca_fila(&term, Line(f - off - 1)), Some((_, m)) if m == n)) { u.3 = Some(y); } }
                        // Más cerca del comando de arriba: debajo van las etiquetas, que son más altas que una fila.
                        // Sin nada encima, el primero empieza arriba del todo: su línea se vería doble con la de las pestañas.
                        None if f < 3 && (0..f).all(|k| rejilla[Line(k - off)].into_iter().all(|c| c.c == ' ')) => bl.push((n, r.1, r.1 + r.3, Some(y))),
                        u => { let corte = y - ch * 9 / 10; if let Some(u) = u { u.2 = corte; } bl.push((n, corte, r.1 + r.3, Some(y))); }
                    }
                }
            }
        }
        let info = |n: u32| e.bloques.iter().rev().find(|b| b.id == n);
        for (i, &(n, y0, y1, _)) in bl.iter().enumerate() {
            let falla = info(n).is_some_and(|b| b.dur.is_some() && b.salida != 0 && b.salida != 130);
            if p.bloque == Some(n) { l.rect_a(r.0, y0, r.2, y1 - y0, t.acento, 38); l.rect(r.0, y0, g.p(3.0), y1 - y0, t.acento); }
            else if falla { l.rect_a(r.0, y0, r.2, y1 - y0, t.rojo, 14); l.rect(r.0, y0, g.p(2.0), y1 - y0, t.rojo); }
            if i > 0 || y0 > r.1 { l.rect(r.0, y0, r.2, 1, t.linea); }
        }

        // En el prompt de ahora, la carpeta se dibuja como etiquetas, en la fila que está justo sobre la flecha.
        // Una ruta larga ocupa varias filas: se quitan todas.
        let etiquetas = bl.last().filter(|b| self.cfg.etiquetas && e.fase == Fase::Prompt && b.0 == e.actual).and_then(|b| b.3).and_then(|y| {
            let f = (y - oy) / ch;
            let flecha = (f..filas as i32).take(5).find(|f| rejilla[Line(f - off)][Column(0)].c == '❯')?;
            (flecha > f).then_some(f..flecha)
        });

        // Celdas: primero los fondos y luego la tinta, para que ningún glifo quede cortado.
        let sel_c = mezclar(t.fondo, t.acento, 92);
        for f in 0..filas as i32 {
            let ln = Line(f - off);
            let fila = &rejilla[ln];
            let y = oy + f * ch;
            if y + 2 * ch <= l.clip.1 || y - ch >= l.clip.3 { continue; }
            let mut q = 0;
            while q < cols {
                let cel = &fila[Column(q)];
                let inv = cel.flags.contains(Flags::INVERSE);
                let sel = c.selection.is_some_and(|s| s.contains(Point::new(ln, Column(q))));
                let fondo = if sel { Some(sel_c) } else if inv { Some(col(cel.fg, false)) } else if cel.bg != Color::Named(NamedColor::Background) { Some(col(cel.bg, false)) } else { None };
                if let Some(b) = fondo { l.rect(ox + q as i32 * cw, y, cw, ch, b); }
                q += 1;
            }
            if etiquetas.as_ref().is_some_and(|q| q.contains(&f)) { continue; }
            let mut salta = usize::MAX;
            for q in 0..cols {
                if q == salta { continue; }
                let cel = &fila[Column(q)];
                let fl = cel.flags;
                let lineas = fl.intersects(Flags::ALL_UNDERLINES | Flags::STRIKEOUT);
                if (cel.c == ' ' && !lineas) || fl.intersects(Flags::WIDE_CHAR_SPACER | Flags::HIDDEN | Flags::LEADING_WIDE_CHAR_SPACER) || cel.c == '\t' { continue; }
                let color = if fl.contains(Flags::INVERSE) { col(cel.bg, false) } else { col(cel.fg, fl.contains(Flags::DIM)) };
                let x = ox + q as i32 * cw;
                let mut an = if fl.contains(Flags::WIDE_CHAR) { 2 * cw } else { cw };
                // Banderas: dos letras regionales seguidas se dibujan como un solo emoji.
                let sig = q + (an / cw) as usize;
                if let Some(b) = (sig < cols).then(|| crate::fuentes::bandera(cel.c, fila[Column(sig)].c)).flatten() {
                    an *= 2;
                    salta = sig;
                    g.fuentes.celda_glifo(l, MONO, g.px, b, x, y + cb, an, color);
                    continue;
                }
                if cel.c != ' ' && !(cel.c as u32 >= 0x2500 && crate::cajas::dibujar(l, cel.c, x, y, an, ch, color)) {
                    let est = MONO + fl.contains(Flags::BOLD) as u8 + 2 * fl.contains(Flags::ITALIC) as u8;
                    g.fuentes.celda_glifo(l, est, g.px, cel.c, x, y + cb, an, color);
                }
                if lineas {
                    let gr = (ch / 16).max(1);
                    if fl.contains(Flags::STRIKEOUT) { l.rect(x, y + ch / 2, an, gr, color); }
                    let uc = cel.underline_color().map(|c| col(c, false)).unwrap_or(color);
                    let uy = (y + cb + 2 * gr).min(y + ch - gr);
                    if fl.contains(Flags::DOUBLE_UNDERLINE) { l.rect(x, uy, an, gr, uc); l.rect(x, (uy - 2 * gr).max(y), an, gr, uc); }
                    else if fl.contains(Flags::UNDERCURL) { for i in 0..an { l.rect(x + i, uy - ((x + i) / 2 % 2) * gr, 1, gr, uc); } }
                    else if fl.intersects(Flags::DOTTED_UNDERLINE | Flags::DASHED_UNDERLINE) { let k = if fl.contains(Flags::DOTTED_UNDERLINE) { 1 } else { 3 }; for i in 0..an { if (x + i) / k % 2 == 0 { l.rect(x + i, uy, 1, gr, uc); } } }
                    else if fl.contains(Flags::UNDERLINE) { l.rect(x, uy, an, gr, uc); }
                }
            }
        }

        if let Some(q) = etiquetas { self.pintar_etiquetas(l, g, id, &e.cwd, (ox, oy + (q.end - 1) * ch), r.0 + r.2 - g.pad.0); }

        // Cabecera de cada bloque: duración, error y botón de copiar.
        let dx = r.0 + r.2;
        for &(n, y0, y1, cab) in &bl {
            if dentro(r, g.raton.0, g.raton.1) { g.tramos.push((y0, y1)); }
            let (Some(y), Some(b)) = (cab, info(n)) else { continue };
            let Some(d) = b.dur else { continue };
            let base = (y + cb) as f32;
            let mut x = (dx - g.pad.0) as f32;
            let falla = b.salida != 0 && b.salida != 130;
            let ms = d.as_millis() as u64;
            let s = if ms < 60_000 { format!("{:.2} s", ms as f32 / 1000.0).replace('.', ",") } else { duracion(ms) };
            let s = if falla { format!("error {} · {s}", b.salida) } else { s };
            x -= g.der(l, &s, x, base, 10.5, if falla { t.rojo } else { t.apagado }) + 8.0 * g.s;
            if dentro((r.0, y0, r.2, y1 - y0), g.raton.0, g.raton.1) {
                let q = ch + g.p(4.0);
                g.boton(l, Icono::Copiar, (x as i32 - q, y + (ch - q) / 2, q, q), 13.0, false, Accion::CopiarSalida(id, n));
            }
        }

        // Sugerencia del historial, en gris después del cursor.
        let mut cur = c.cursor;
        let (mut cx, mut cy) = (ox + cur.point.column.0 as i32 * cw, oy + (cur.point.line.0 + off) * ch);
        if foco { g.cursor = (cx, cy); }
        if foco && !alterna && previa.is_none() {
            if let Some(s) = Self::entrada(&term, &e).and_then(|s| self.sugerencia(&s, &e)) {
                let mut x = cx;
                for k in crate::fuentes::unir(&s).chars() {
                    let an = cw * if crate::fuentes::es_bandera(k) { 2 } else { unicode_width::UnicodeWidthChar::width(k).unwrap_or(0) as i32 };
                    if an == 0 { continue; }
                    if x + an > dx - g.pad.0 { break; }
                    g.fuentes.celda_glifo(l, MONO, g.px, k, x, cy + cb, an, t.apagado);
                    x += an;
                }
            }
        }
        if let Some(((letras, fin), firme)) = previa {
            // Tapa lo que hubiera desde el cursor: suele ser la pista de un campo vacío.
            for f in 0..=fin.0 as i32 { let x = if f == 0 { cx } else { ox }; l.base(x, cy + f * ch, r.0 + r.2 - g.pad.0 - x, ch, t.fondo); }
            let raya = mezclar(t.fondo, t.acento, 120);
            for (i, &(k, f, q)) in letras.iter().enumerate() {
                let (x, y, an) = (ox + q as i32 * cw, cy + f as i32 * ch, cw * unicode_width::UnicodeWidthChar::width(k).unwrap_or(1) as i32);
                if k != ' ' { g.fuentes.celda_glifo(l, MONO, g.px, k, x, y + cb, an, if i < firme { t.texto } else { t.tenue }); }
                l.rect(x, y + ch - g.p(1.0).max(1), an, g.p(1.0).max(1), raya);
            }
            (cx, cy) = (ox + fin.1 as i32 * cw, cy + fin.0 as i32 * ch);
            cur.shape = CursorShape::Beam;
        }
        if cur.shape != CursorShape::Hidden && cur.point.line.0 + off < filas as i32 {
            let an = if rejilla[cur.point].flags.contains(Flags::WIDE_CHAR) { 2 * cw } else { cw };
            let gr = g.p(2.0).max(1);
            if !(foco && self.enfocada) { l.borde(cx, cy, an, ch, 0.0, t.apagado, 255); }
            else {
                let r = (cx.max(0), cy.max(0), an.min(l.w - cx.max(0)), ch.min(l.h - cy.max(0)));
                let bajo = copia(l.buf, l.w, r);
                match cur.shape {
                CursorShape::Beam => l.rect(cx, cy, gr, ch, t.acento),
                CursorShape::Underline => l.rect(cx, cy + ch - gr, an, gr, t.acento),
                CursorShape::HollowBlock => l.borde(cx, cy, an, ch, 0.0, t.acento, 255),
                _ => { l.rect(cx, cy, an, ch, t.acento); let k = rejilla[cur.point].c; if k != ' ' { g.fuentes.celda_glifo(l, MONO, g.px, k, cx, cy + cb, an, t.fondo); } }
                }
                let sobre = copia(l.buf, l.w, r);
                let desde = g.caret.as_ref().filter(|c| c.r == r && c.panel == id).map(|c| c.desde).unwrap_or_else(Instant::now);
                g.nuevo = Some(Caret { r, panel: id, bajo, sobre, desde });
            }
        }
        // Mientras la shell termina de cargar.
        if e.fase == Fase::Arrancando && rejilla.cursor.point == Point::new(Line(0), Column(0)) { g.txt(l, "Abriendo la shell…", ox as f32, (oy + ch + cb) as f32, 12.0, t.apagado); }
        // Al subir por una salida larga, su comando queda fijo arriba (clic: ir a su inicio).
        if off > 0 && !alterna {
            if let Some((n, _, y1, None)) = bl.first().copied() {
                if let Some(b) = info(n).filter(|b| !b.cmd.is_empty()) {
                    let al = ch + g.p(10.0);
                    if y1 - r.1 > al {
                        let en = g.zona((r.0, r.1, r.2, al), Accion::IrInicio(id, n));
                        l.rect(r.0, r.1, r.2, al, if en { t.activo } else { t.sobre });
                        l.rect(r.0, r.1 + al, r.2, 1, t.linea);
                        let mut x = ox;
                        for k in "❯ ".chars().chain(b.cmd.lines().next().unwrap_or("").chars()) {
                            if x + 2 * cw > dx - g.pad.0 { break; }
                            g.fuentes.celda_glifo(l, MONO + 1, g.px, k, x, r.1 + g.p(5.0) + cb, cw, if x == ox { t.acento } else { t.texto });
                            x += cw;
                        }
                    }
                }
            }
            let s = "Volver al final";
            let (w, al) = (g.ancho(s, 12.0) as i32 + g.p(40.0), g.p(28.0));
            let q = (r.0 + (r.2 - w) / 2, r.1 + r.3 - al - g.p(12.0), w, al);
            let en = g.zona(q, Accion::AlFinal(id));
            l.redondo(q.0, q.1, w, al, al as f32 / 2.0, if en { t.activo } else { t.sobre }, 255);
            l.borde(q.0, q.1, w, al, al as f32 / 2.0, t.linea, 255);
            g.txt(l, s, (q.0 + g.p(13.0)) as f32, (q.1 + al / 2) as f32 + 4.2 * g.s, 12.0, t.texto);
            g.icono(l, Icono::Abajo, (q.0 + w - g.p(15.0)) as f32, (q.1 + al / 2) as f32, 11.0, t.tenue);
        }
        // Barra de desplazamiento, siempre a la vista si hay algo que subir; al final del todo, más tenue. Los píxeles del borde son para agrandar la ventana.
        if !alterna {
            let en = g.zona(g.carril(r), Accion::Rodar(id)) || self.rodando(id);
            if term.history_size() > 0 {
                let (y, al) = terminal::asa(r.1, r.3, filas, term.history_size(), off as usize, g.s);
                let an = g.p(if en { 7.0 } else { 4.0 });
                l.redondo(dx - g.p(5.0) - an, y as i32, an, al as i32, an as f32 / 2.0, t.tenue, if en { 200 } else if off > 0 { 130 } else { 90 });
            }
        } else if terminal::rueda_suya(c.mode) {
            // Siempre a la vista, tenue: no depende de lo que haya escrito y no estorba al retocar solo unas filas.
            let en = g.zona(g.carril(r), Accion::Rodar(id)) || self.rodando(id);
            let (y, al) = terminal::asa_suelta(r.1, r.3, self.jalon(id).unwrap_or(0.0), g.s);
            let an = g.p(if en { 7.0 } else { 4.0 });
            l.redondo(dx - g.p(5.0) - an, y as i32, an, al as i32, an as f32 / 2.0, t.tenue, if en { 200 } else { 90 });
        }
    }

    fn pintar_busqueda(&mut self, l: &mut Lienzo, g: &mut Grafico) {
        let t = g.t;
        let Some(b) = &self.busca else { return };
        let z = self.panel().map(|p| p.zona).unwrap_or(g.contenido);
        let (w, h) = (g.p(300.0).min(z.2 - g.p(16.0)), g.p(36.0));
        let (x, y) = (z.0 + z.2 - w - g.p(10.0), z.1 + g.p(8.0));
        g.zona((x, y, w, h), Accion::Nada);
        l.redondo(x, y, w, h, 8.0 * g.s, t.sobre, 255);
        l.borde(x, y, w, h, 8.0 * g.s, if b.hay { t.linea } else { t.rojo }, 255);
        let cy = (y + h / 2) as f32;
        g.icono(l, Icono::Buscar, (x + g.p(16.0)) as f32, cy, 13.0, t.tenue);
        let (tx, max) = ((x + g.p(30.0)) as f32, (w - g.p(112.0)) as f32);
        let s = b.texto.clone();
        if s.is_empty() { g.txt(l, "Buscar", tx, cy + 4.0 * g.s, 12.5, t.apagado); } else { g.txt_max(l, &s, tx, cy + 4.0 * g.s, 12.5, max, t.texto); }
        let fin = g.ancho(&s, 12.5).min(max);
        if self.campo == Campo::Texto { l.rect((tx + fin + 1.0) as i32, y + g.p(10.0), g.p(1.0).max(1), h - g.p(20.0), t.acento); }
        let q = g.p(24.0);
        let mut bx = x + w - q - g.p(6.0);
        for (i, a) in [(Icono::Cerrar, Accion::CerrarBusqueda), (Icono::Abajo, Accion::BuscarOtro(false)), (Icono::Mas, Accion::Nada)] {
            if i == Icono::Mas { break; }
            g.boton(l, i, (bx, y + (h - q) / 2, q, q), 12.0, false, a);
            bx -= q + g.p(1.0);
        }
        // Flecha hacia arriba
        let r = (bx, y + (h - q) / 2, q, q);
        let en = g.zona(r, Accion::BuscarOtro(true));
        if en { l.redondo(r.0, r.1, q, q, 6.0 * g.s, t.activo, 255); }
        g.fuentes.texto(l, UI, 13.0 * g.s, "↑", (bx + q / 2) as f32 - 4.0 * g.s, cy + 4.5 * g.s, if en { t.texto } else { t.tenue });
    }

    fn pintar_menu(&mut self, l: &mut Lienzo, g: &mut Grafico) {
        let t = g.t;
        let Some(m) = &self.menu else { return };
        if self.eligiendo() { let (x, y, id) = (m.x, m.y, m.panel); return self.pintar_modelos(l, g, x, y, id); }
        let m = self.menu.as_ref().unwrap();
        let (hi, hs, pad) = (g.p(25.0), g.p(9.0), g.p(5.0));
        let mut w: f32 = 0.0;
        let mut h = 2 * pad;
        for i in &m.items { match i { Item::Tonos(..) => { h += g.p(30.0); w = w.max(170.0 * g.s); } Item::Sep => h += hs, Item::Proyecto(i) => { h += hi; w = w.max(self.espacios.get(*i).map(|e| g.ancho(&e.nombre, 12.5)).unwrap_or(0.0) + 110.0 * g.s); } Item::Lado(_, n, d, ..) => { h += hi; w = w.max(g.ancho(n, 12.5) + g.ancho(d, 11.0) + 30.0 * g.s); } Item::Colores(_) => { h += g.p(30.0); w = w.max(130.0 * g.s); } Item::Paleta(..) => { h += g.p(60.0); w = w.max(170.0 * g.s); } Item::Modelos => {} Item::Detalle(_, n, d, ..) => { h += g.p(44.0); w = w.max(g.ancho(n, 12.5).max(g.ancho(d, 11.0)) + 26.0 * g.s); } Item::Rueda => { h += g.p(140.0); w = w.max(182.0 * g.s); } Item::Op(n, a, ..) => { h += hi; let k = g.ancho(n, 12.5) + g.ancho(a, 11.0); w = w.max(k); } } }
        // Si alguna opción lleva icono, todos los textos se alinean con las que lo tienen.
        let sangra = g.p(if m.items.iter().any(|i| matches!(i, Item::Detalle(..) | Item::Lado(..)) || matches!(i, Item::Op(_, _, o, _) if icono_menu(o, &t).is_some())) { 34.0 } else { 14.0 });
        let w = w as i32 + g.p(48.0) + sangra;
        let x = (m.x as i32).min(l.w - w - g.p(4.0)).max(0);
        let y = if m.y < 0.0 || m.y as i32 + h > l.h { (m.y.abs() as i32 - h).max(g.p(4.0)).min(l.h - h).max(0) } else { m.y as i32 };
        marco(l, g, (x, y, w, h));
        let mut formas = None;
        let mut yy = y + pad;
        for (fila, i) in m.items.iter().enumerate() {
            let suyas = self.formas.as_ref().is_some_and(|f| f.i == fila);
            if suyas { formas = Some((i, yy)); }
            match i {
                Item::Rueda => { self.tonos.pintar(l, g, x, yy); yy += g.p(140.0); }
                Item::Paleta(id, de) => {
                    let paso = (w - g.p(20.0)) as f32 / 8.0;
                    for (i, c) in crate::dibujo::PALETA.iter().enumerate() {
                        let (cx, cy) = (x as f32 + g.p(10.0) as f32 + paso * ((i % 8) as f32 + 0.5), (yy + g.p(15.0) + (i / 8) as i32 * g.p(29.0)) as f32);
                        let en = g.zona(((cx - paso / 2.0) as i32, cy as i32 - g.p(14.0), paso as i32, g.p(28.0)), Accion::Menu(Orden::Pintar(*id, *de, Some(*c))));
                        l.circulo(cx, cy, 9.0 * g.s, if en { t.texto } else { mezclar(t.fondo, t.texto, 60) });
                        l.circulo(cx, cy, if en { 7.4 } else { 8.0 } * g.s, *c);
                    }
                    yy += g.p(60.0);
                }
                Item::Colores(q) => {
                    let act = self.grupos.iter().find(|x| x.id == *q).filter(|x| x.tono.is_none()).map(|x| x.color);
                    let paso = (w - g.p(20.0)) as f32 / COLORES.len() as f32;
                    for (i, c) in COLORES.iter().enumerate() {
                        let (cx, cy) = (x as f32 + g.p(10.0) as f32 + paso * (i as f32 + 0.5), (yy + g.p(15.0)) as f32);
                        let en = g.zona(((cx - paso / 2.0) as i32, yy, paso as i32, g.p(30.0)), Accion::Menu(Orden::Color(*q, i as u8)));
                        if act == Some(i as u8) || en { l.circulo(cx, cy, 9.0 * g.s, t.texto); l.circulo(cx, cy, 7.6 * g.s, mezclar(t.fondo, t.texto, 20)); }
                        l.circulo(cx, cy, 6.0 * g.s, *c);
                    }
                    yy += g.p(30.0);
                }
                Item::Tonos(r, act) => {
                    // Los colores y, al final, volver al de siempre.
                    let paso = (w - g.p(20.0)) as f32 / (COLORES.len() + 1) as f32;
                    for (i, c) in COLORES.iter().copied().map(Some).chain([None]).enumerate() {
                        let (cx, cy) = (x as f32 + g.p(10.0) as f32 + paso * (i as f32 + 0.5), (yy + g.p(15.0)) as f32);
                        let en = g.zona(((cx - paso / 2.0) as i32, yy, paso as i32, g.p(30.0)), Accion::Menu(Orden::Memoria(crate::memoria::vista::Gesto::Color(r.clone(), c))));
                        if *act == c || en { l.circulo(cx, cy, 9.0 * g.s, t.texto); l.circulo(cx, cy, 7.6 * g.s, mezclar(t.fondo, t.texto, 20)); }
                        match c { Some(c) => l.circulo(cx, cy, 6.0 * g.s, c), None => g.icono(l, Icono::Restablecer, cx, cy, 12.0, t.tenue) }
                    }
                    yy += g.p(30.0);
                }
                Item::Proyecto(i) => {
                    let Some(e) = self.espacios.get(*i) else { continue };
                    let en = g.zona((x, yy, w, hi), Accion::Menu(Orden::Espacio(*i)));
                    if en || suyas { l.redondo(x + pad, yy, w - 2 * pad, hi, 5.0 * g.s, t.activo, 255); }
                    let cy = (yy + hi / 2) as f32;
                    g.icono(l, Icono::Carpeta, (x + g.p(20.0)) as f32, cy, 13.5, self.color_espacio(e));
                    g.txt(l, &e.nombre, (x + g.p(34.0)) as f32, cy + 4.2 * g.s, 12.5, t.texto);
                    // Al pasar por encima sale el lápiz para editarlo.
                    let abierto = self.grupo_de(&e.nombre).is_some();
                    if en && abierto { g.der(l, if e.principal.orden.is_some() { "Nueva sesión" } else { "Nueva terminal" }, (x + w - g.p(36.0)) as f32, cy + 4.2 * g.s, 11.0, t.tenue); }
                    if en { let q = g.p(21.0); g.boton(l, Icono::Lapiz, (x + w - q - g.p(9.0), yy + (hi - q) / 2, q, q), 12.5, false, Accion::Menu(Orden::EditarEspacio(*i))); }
                    else if abierto { g.der(l, "abierto", (x + w - g.p(14.0)) as f32, cy + 4.2 * g.s, 11.0, self.color_espacio(e)); }
                    else { let n = e.carpetas().len(); g.der(l, &format!("{n} carpeta{}", if n == 1 { "" } else { "s" }), (x + w - g.p(14.0)) as f32, cy + 4.2 * g.s, 11.0, t.apagado); }
                    yy += hi;
                }
                Item::Lado(c, n, d, este, o, sub) => {
                    let en = g.zona((x, yy, w, hi), Accion::Menu(o.clone()));
                    if en || suyas { l.redondo(x + pad, yy, w - 2 * pad, hi, 5.0 * g.s, t.activo, 255); }
                    let cy = (yy + hi / 2) as f32;
                    g.icono(l, Icono::Carpeta, (x + g.p(20.0)) as f32, cy, 13.5, *c);
                    g.txt(l, n, (x + sangra) as f32, cy + 4.2 * g.s, 12.5, t.texto);
                    if !sub.is_empty() { g.icono(l, Icono::Derecha, (x + w - g.p(17.0)) as f32, cy, 10.0, t.tenue); }
                    if *este { g.icono(l, Icono::Visto, (x + w - g.p(35.0)) as f32, cy, 12.0, t.acento); } else { g.der(l, d, (x + w - g.p(29.0)) as f32, cy + 4.2 * g.s, 11.0, t.apagado); }
                    yy += hi;
                }
                Item::Modelos => {}
                Item::Detalle(ic, n, d, o, este) => {
                    let ha = g.p(44.0);
                    let en = g.zona((x, yy, w, ha), Accion::Menu(o.clone()));
                    if en || *este { l.redondo(x + pad, yy, w - 2 * pad, ha - g.p(2.0), 6.0 * g.s, if en { t.activo } else { t.sobre }, 255); }
                    g.icono(l, *ic, (x + g.p(20.0)) as f32, (yy + g.p(21.0)) as f32, 15.0, if *este { t.acento } else { t.tenue });
                    g.txt(l, n, (x + sangra) as f32, (yy + g.p(18.0)) as f32, 12.5, t.texto);
                    g.txt(l, d, (x + sangra) as f32, (yy + g.p(33.5)) as f32, 11.0, t.tenue);
                    if *este { g.icono(l, Icono::Visto, (x + w - g.p(19.0)) as f32, (yy + g.p(21.0)) as f32, 12.0, t.acento); }
                    yy += ha;
                }
                Item::Sep => { l.rect(x + g.p(12.0), yy + hs / 2, w - g.p(24.0), 1, t.activo); yy += hs; }
                Item::Op(n, a, o, ok) => {
                    opcion(l, g, (x, yy, w, hi), sangra, n, a, o, *ok);
                    yy += hi;
                }
            }
        }
        // Al lado de la fila señalada, sus opciones.
        let Some((q, fila)) = formas else { return };
        let (v, corte) = match q {
            Item::Proyecto(i) => {
                let v = [("Nueva terminal", Con::Terminal), ("Nuevo chat", Con::Chat)].into_iter().chain(self.instalados.iter().map(|a| (AGENTES[*a as usize].nombre, Con::Agente(*a))));
                (v.map(|(n, c)| (n.to_string(), String::new(), Orden::EspacioCon(*i, c), true)).collect::<Vec<_>>(), 2)
            }
            Item::Lado(.., v) => (v.clone(), usize::MAX),
            _ => return,
        };
        let sangra = g.p(if v.iter().any(|q| icono_menu(&q.2, &t).is_some()) { 34.0 } else { 14.0 });
        let sep = if v.len() > corte { hs } else { 0 };
        let fw = v.iter().map(|q| g.ancho(&q.0, 12.5) + g.ancho(&q.1, 11.0)).fold(0.0, f32::max) as i32 + sangra + g.p(28.0);
        let fh = 2 * pad + v.len() as i32 * hi + sep;
        let fx = if x + w + fw <= l.w { x + w - g.p(3.0) } else { (x - fw + g.p(3.0)).max(0) };
        let fy = (fila - pad).min(l.h - fh - g.p(4.0)).max(0);
        marco(l, g, (fx, fy, fw, fh));
        let mut yy = fy + pad;
        for (n, (s, a, o, ok)) in v.iter().enumerate() {
            if n == corte { l.rect(fx + g.p(12.0), yy + hs / 2, fw - g.p(24.0), 1, t.activo); yy += hs; }
            opcion(l, g, (fx, yy, fw, hi), sangra, s, a, o, *ok);
            yy += hi;
        }
        if let Some(f) = &mut self.formas { f.zona = (fx, fy, fw, fh); }
    }

    // ── Estadísticas ──────────────────────────────────────────────────────────
    /// Ocupa la pestaña entera. Las medidas están pensadas para 1024×586 y crecen con ella.
    fn pintar_uso(&mut self, l: &mut Lienzo, g: &mut Grafico, z: Rect) {
        let t = g.t;
        let (w, h) = (z.2 as f32, z.3 as f32);
        let fy = h / 586.0;
        let k = (w / 1024.0).min(fy).clamp(0.8 * g.s, 1.7 * g.s);
        // Tamaño de letra relativo: `txt` ya multiplica por la escala de la pantalla.
        let e = k / g.s;
        // px y py son posiciones dentro de la pestaña; lx y ly, solo medidas.
        let (lx, ly) = (|v: f32| (v * w / 1024.0) as i32, |v: f32| (v * fy) as i32);
        let (px, py) = (|v: f32| z.0 + lx(v), |v: f32| z.1 + ly(v));
        let oy = z.1 as f32;
        let (x0, x1) = (px(22.5), px(1002.0));
        g.txt_b(l, "Uso de los agentes", x0 as f32, py(14.0) as f32 + 5.0 * k, 12.0 * e, t.texto);
        // Rango de fechas
        let ops = [(7, "7 días"), (30, "30 días"), (90, "90 días"), (0, "Todo")];
        let hb = (22.0 * k) as i32;
        let an: Vec<i32> = ops.iter().map(|o| (g.ancho(o.1, 11.5 * e) + 20.0 * k) as i32).collect();
        let mut bx = x1 - an.iter().sum::<i32>();
        let by = py(21.0) - hb / 2;
        l.redondo(bx, by, an.iter().sum(), hb, 6.0 * k, t.barra, 255);
        let dias = self.uso.as_ref().map(|u| u.dias);
        for (o, a) in ops.iter().zip(&an) {
            let en = g.zona((bx, by, *a, hb), Accion::RangoUso(o.0));
            let act = dias == Some(o.0);
            if act { l.redondo(bx, by + 1, *a, hb - 2, 5.0 * k, t.activo, 255); }
            g.txt(l, o.1, bx as f32 + 10.0 * k, by as f32 + 15.0 * k, 11.5 * e, if act || en { t.texto } else { t.tenue });
            bx += a;
        }
        let Some(u) = &self.uso else { g.txt(l, "Leyendo tus sesiones…", x0 as f32, py(80.0) as f32, 12.0 * e, t.tenue); return };
        g.txt(l, &u.rango, x0 as f32, py(14.0) as f32 + 19.0 * k, 11.5 * e, t.tenue);

        // Tarjetas
        let sep = lx(12.5);
        let cw = (x1 - x0 - 3 * sep) / 4;
        let (cy, ch) = (py(52.0), ly(105.0));
        let gris = mezclar(t.fondo, t.texto, 72);
        let tarj = [
            ("TOKENS DE ENTRADA", corto(u.entrada), format!("{} % desde la caché", u.cache * 100 / u.entrada.max(1)), 0usize),
            ("TOKENS DE SALIDA", corto(u.salida), format!("{} por turno", corto(u.salida / u.turnos.max(1) as u64)), 1),
            ("SESIONES", miles(u.tareas as u64), format!("{} turnos", miles(u.turnos as u64)), 2),
            ("TIEMPO DE AGENTE", duracion(u.ms), format!("{} por día activo", duracion(u.ms / u.activos.max(1) as u64)), 3),
        ];
        for (i, (n, v, sub, q)) in tarj.iter().enumerate() {
            let cx = x0 + (cw + sep) * i as i32;
            l.redondo(cx, cy, cw, ch, 8.0 * k, t.barra, 255);
            l.borde(cx, cy, cw, ch, 8.0 * k, mezclar(t.barra, t.texto, 10), 255);
            let p = (11.0 * k) as i32;
            let tx = (cx + p) as f32;
            let mut max = (cw - 2 * p) as f32;
            let y = cy as f32 + 17.5 * fy;
            if let Some(d) = u.delta[*q] {
                let s = if d > 999 { "+999%".into() } else { format!("{d:+}%") };
                let c = if d >= 0 { t.verde } else { t.rojo };
                let a = g.ancho(&s, 10.0 * e) + 9.0 * k;
                l.redondo(cx + cw - p - a as i32, (y - 7.0 * k) as i32, a as i32, (14.0 * k) as i32, 7.0 * k, c, 36);
                g.txt(l, &s, (cx + cw - p) as f32 - a + 4.5 * k, y + 3.6 * k, 10.0 * e, c);
                max -= a + 4.0 * k;
            }
            g.txt_max(l, n, tx, y + 3.8 * k, 10.5 * e, max, t.tenue);
            g.txt(l, v, tx - k, cy as f32 + 41.0 * fy + 9.0 * k, 26.0 * e, t.texto);
            g.txt_max(l, sub, tx, cy as f32 + 62.5 * fy + 4.0 * k, 11.0 * e, (cw - 2 * p) as f32, t.tenue);
            barras(l, (cx + p, cy + ly(75.0), cw - 2 * p, ly(19.0)), u.serie.iter().map(|s| s[*q]), gris);
        }

        // Tokens por día
        let (dx, corte) = (px(605.0), px(575.0));
        let ty = py(194.0);
        let tot = if u.dias > 0 { format!("{} de {} días", u.activos, u.dias) } else { format!("{} días", u.activos) };
        titulo(l, g, "TOKENS POR DÍA", &format!("{tot} con agentes · {}/día", corto(u.entrada / u.activos.max(1) as u64)), x0, ty, corte - x0, k);
        let (gx, gy, gh) = (px(83.0), py(208.0), ly(92.0));
        let gw = corte - gx;
        let eje = gy + gh * 65 / 100;
        let (me, ms) = (u.serie.iter().map(|s| s[0]).max().unwrap_or(0).max(1), u.serie.iter().map(|s| s[1]).max().unwrap_or(0).max(1));
        g.txt(l, &corto(me), x0 as f32, gy as f32 + 10.0 * k, 11.0 * e, t.texto);
        g.txt(l, "entrada", x0 as f32, gy as f32 + 23.0 * k, 11.0 * e, t.tenue);
        g.txt(l, &corto(ms), x0 as f32, (gy + gh) as f32 - 15.0 * k, 11.0 * e, t.texto);
        g.txt(l, "salida", x0 as f32, (gy + gh) as f32 - 2.0 * k, 11.0 * e, t.acento);
        l.rect(gx, eje, gw, 1, t.linea);
        let paso = gw as f32 / u.serie.len().max(1) as f32;
        let hueco = (paso * 0.34).min(6.0 * k);
        for (i, s) in u.serie.iter().enumerate() {
            let (a, b) = ((gx as f32 + paso * i as f32 + hueco / 2.0).round() as i32, (gx as f32 + paso * (i + 1) as f32 - hueco / 2.0).round() as i32);
            let an = (b - a).max(1);
            let h1 = ((eje - gy) as f64 * s[0] as f64 / me as f64) as i32;
            let h2 = ((gy + gh - eje) as f64 * s[1] as f64 / ms as f64) as i32;
            if s[0] > 0 { l.rect(a, eje - h1.max(1), an, h1.max(1), gris); }
            if s[1] > 0 { l.rect(a, eje + 1, an, h2.max(1), t.acento); }
        }
        let by = (gy + gh) as f32 + 15.0 * k;
        g.txt(l, &u.primer_dia, gx as f32, by, 11.0 * e, t.tenue);
        if u.serie.len() > 6 { let a = g.ancho(&u.medio_dia, 11.0 * e); g.txt(l, &u.medio_dia, gx as f32 + (gw as f32 - a) / 2.0, by, 11.0 * e, t.tenue); }
        g.der(l, "hoy", corte as f32, by, 11.0 * e, t.tenue);

        // Cuándo trabajan
        let pico = (0..7).flat_map(|d| (0..24).map(move |h| (u.calor[d][h], d, h))).max().unwrap_or((0, 0, 0));
        const DIA: [&str; 7] = ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"];
        titulo(l, g, "CUÁNDO TRABAJAN", &if pico.0 > 0 { format!("más activos {} {} h", DIA[pico.1], pico.2) } else { String::new() }, dx, ty, x1 - dx, k);
        let kx = dx + (18.0 * k) as i32;
        let (qw, qh) = ((x1 - kx) as f32 / 24.0, gh as f32 / 7.0);
        let gap = (1.3 * k).round().max(1.0) as i32;
        for d in 0..7 {
            let (b0, b1) = ((gy as f32 + qh * d as f32).round() as i32, (gy as f32 + qh * (d + 1) as f32).round() as i32);
            g.txt(l, ["L", "M", "X", "J", "V", "S", "D"][d], dx as f32, (b0 + b1) as f32 / 2.0 + 3.6 * k, 11.0 * e, t.tenue);
            for h in 0..24 {
                let v = u.calor[d][h];
                let a = if v == 0 { 15 } else { 34 + ((v as f64 / pico.0 as f64).sqrt() * 190.0) as u32 };
                let (a0, a1) = ((kx as f32 + qw * h as f32).round() as i32, (kx as f32 + qw * (h + 1) as f32).round() as i32);
                l.redondo(a0, b0, a1 - a0 - gap, b1 - b0 - gap, 1.5 * k, t.texto, a);
            }
        }
        for h in [0, 6, 12, 18] { g.txt(l, &h.to_string(), kx as f32 + qw * h as f32, by, 11.0 * e, t.tenue); }
        let by = by + 15.0 * k;
        let mut mx = x1 as f32 - g.der(l, "más", x1 as f32, by, 10.5 * e, t.tenue) - 5.0 * k;
        for a in [224, 160, 100, 50] { mx -= 9.0 * k; l.redondo(mx as i32, (by - 8.0 * k) as i32, (8.0 * k) as i32, (8.0 * k) as i32, 1.5 * k, t.texto, a); }
        g.der(l, "menos", mx - 5.0 * k, by, 10.5 * e, t.tenue);

        // Modelos
        let tono = [0xc96a4c, 0x4a7fd6, 0x2f9e7e, 0x8a72d6, 0xd0a03c, 0x7a7a80];
        let (my, corte, dx) = (py(367.0), px(498.0), px(529.0));
        let n = u.modelos.len();
        titulo(l, g, "MODELOS", &format!("{n} modelo{}", if n == 1 { "" } else { "s" }), x0, my, corte - x0, k);
        let total: u64 = u.modelos.iter().map(|q| q.1).sum::<u64>().max(1);
        let hb = (5.0 * k).round() as i32;
        let (sy, g2) = (py(384.0) - hb / 2, (2.0 * k) as i32);
        let vis = u.modelos.iter().take(5).count() as i32;
        let util = (corte - x0 - (vis - 1).max(0) * (g2 + hb)) as f64;
        let (mut bx, mut ex) = (x0, x0 as f32);
        for (i, m) in u.modelos.iter().take(5).enumerate() {
            let a = (util * m.1 as f64 / total as f64) as i32 + if i > 0 { hb } else { 0 };
            l.redondo(bx, sy, a.max(hb), hb, hb as f32 / 2.0, tono[i], 255);
            bx += a.max(hb) + g2;
            let p = m.1 as f64 * 100.0 / total as f64;
            let s = format!("{} {}", m.0, if p < 1.0 { "<1 %".into() } else { format!("{p:.0} %") });
            let a = g.ancho(&s, 11.0 * e);
            if ex + a + 12.0 * k <= corte as f32 {
                l.circulo(ex + 3.5 * k, py(399.0) as f32, 3.0 * k, tono[i]);
                g.txt(l, &s, ex + 11.0 * k, py(399.0) as f32 + 4.0 * k, 11.0 * e, t.tenue);
                ex += a + 24.0 * k;
            }
        }
        let cols = |r: i32| [r as f32 - 114.0 * w / 1024.0, r as f32 - 57.0 * w / 1024.0, r as f32];
        let (ci, cd) = (cols(corte), cols(x1));
        for (q, n) in ["entrada", "salida", "sesiones"].iter().enumerate() { g.der(l, n, ci[q], py(420.0) as f32 + 4.0 * k, 11.0 * e, t.tenue); }
        for (q, n) in ["entrada", "salida", "tiempo"].iter().enumerate() { g.der(l, n, cd[q], py(388.5) as f32 + 4.0 * k, 11.0 * e, t.tenue); }
        let hf = 20.5 * fy;
        let barra = |l: &mut Lienzo, x: i32, a: i32, y: f32, v: u64, max: u64, c: u32| {
            let n = (a as f64 * v as f64 / max as f64) as i32;
            // Lo que casi no se usa queda como una rayita, no como una barra falsa.
            if n < 2 { l.rect(x, (y - 3.0 * k) as i32, (1.0 * k).max(1.0) as i32, (6.0 * k) as i32, c); } else { l.redondo(x, y as i32 - hb / 2, n.max(hb), hb, hb as f32 / 2.0, c, 255); }
        };
        let max = u.modelos.first().map(|q| q.1).unwrap_or(1).max(1);
        let sitio = (((h - 14.0 * fy - 430.0 * fy) / hf) as usize).max(1);
        let caben = if n > sitio { sitio - 1 } else { n };
        for (i, m) in u.modelos.iter().take(caben).enumerate() {
            let y = oy + 440.0 * fy + hf * i as f32;
            let b = y + 4.2 * k;
            let (ic, c) = if m.0.starts_with("gpt") { (Icono::Codex, t.texto) } else if m.0.starts_with("gemini") { (Icono::Gemini, 0x5a8dee) } else if m.0.starts_with("grok") { (Icono::Grok, t.texto) } else { (AGENTES[0].icono, AGENTES[0].color) };
            g.icono(l, ic, x0 as f32 + 6.5 * k, y, 12.0 * e, c);
            g.txt_max(l, &m.0, x0 as f32 + 20.0 * k, b, 12.0 * e, lx(148.0) as f32, t.texto);
            barra(l, px(195.0), lx(124.0), y, m.1, max, tono[i.min(5)]);
            g.der(l, &corto(m.1), ci[0], b, 12.0 * e, t.texto);
            g.der(l, &corto(m.2), ci[1], b, 12.0 * e, t.texto);
            g.der(l, &miles(m.3 as u64), ci[2], b, 12.0 * e, t.tenue);
        }
        if caben < n {
            let r = &u.modelos[caben..];
            let b = oy + 440.0 * fy + hf * caben as f32 + 4.2 * k;
            g.txt(l, &format!("{} más", r.len()), x0 as f32 + 20.0 * k, b, 12.0 * e, t.tenue);
            g.der(l, &corto(r.iter().map(|q| q.1).sum()), ci[0], b, 12.0 * e, t.tenue);
            g.der(l, &corto(r.iter().map(|q| q.2).sum()), ci[1], b, 12.0 * e, t.tenue);
        }

        // Agentes
        titulo(l, g, "AGENTES", if u.filtro.is_some() { "clic de nuevo para verlos todos" } else { "clic en uno para ver solo su uso" }, dx, my, x1 - dx, k);
        let max = u.agentes.iter().map(|q| q.1).max().unwrap_or(1).max(1);
        for (i, (a, en_, sa, ms, _)) in u.agentes.iter().take(8).enumerate() {
            let y = oy + 409.0 * fy + hf * i as f32;
            let b = y + 4.2 * k;
            let ag = &AGENTES[*a as usize];
            let act = u.filtro == Some(*a);
            let m = (7.0 * k) as i32;
            let r = (dx - m, (y - hf / 2.0) as i32, x1 - dx + 2 * m, hf as i32);
            let en = g.zona(r, Accion::FiltroUso(if act { None } else { Some(*a) }));
            if en || act { l.redondo(r.0, r.1, r.2, r.3, 5.0 * k, if act { t.activo } else { t.sobre }, 255); }
            g.icono(l, ag.icono, dx as f32 + 6.5 * k, y, 12.0 * e, ag.color);
            g.txt(l, ag.nombre, dx as f32 + 20.0 * k, b, 12.0 * e, t.texto);
            barra(l, px(692.0), lx(134.0), y, *en_, max, mezclar(t.fondo, t.texto, 140));
            let z = |v: u64| if *en_ == 0 { "—".to_string() } else { corto(v) };
            g.der(l, &z(*en_), cd[0], b, 12.0 * e, t.texto);
            g.der(l, &z(*sa), cd[1], b, 12.0 * e, t.texto);
            g.der(l, &if *ms == 0 { "—".into() } else { duracion(*ms) }, cd[2], b, 12.0 * e, t.tenue);
        }
    }

    /// Menú de Tab, debajo del cursor (o encima si no cabe). El historial va al revés: encima si cabe.
    fn pintar_completa(&mut self, l: &mut Lienzo, g: &mut Grafico) {
        let Some(c) = &self.completa else { return };
        let t = g.t;
        let (cw, ch, _) = g.celda;
        let (hi, m, pie) = (g.p(25.0), g.p(5.0), g.p(22.0));
        let (caben, ini) = (c.filas(), c.desde);
        let ayuda = if c.historia { "Enter ejecuta  ·  Tab edita  ·  escribe para filtrar  ·  Esc cierra" } else { "Tab o Enter elige  ·  ↑ ↓ mueve  ·  Esc cierra" };
        let cuenta = if c.ops.len() > caben { format!("{}/{}", c.sel + 1, c.ops.len()) } else { String::new() };
        let mut w = g.p(if c.historia { 560.0 } else { 260.0 }) as f32;
        for o in c.ops.iter().filter(|_| !c.historia) { let a = g.fuentes.ancho(MONO, 12.0 * g.s, &o.muestra) + g.ancho(&o.detalle, 11.0).min(200.0 * g.s) + 62.0 * g.s; w = w.max(a); }
        // La ayuda y la cuenta del pie no se enciman.
        let w = w.max(g.ancho(ayuda, 10.5) + g.ancho(&cuenta, 10.5) + 44.0 * g.s);
        let w = (w as i32).min(g.p(560.0)).min(l.w - g.p(16.0));
        let h = caben as i32 * hi + 2 * m + pie;
        let quita = c.ops[c.sel].quita as i32;
        let x = (g.cursor.0 - quita * cw - g.p(30.0)).clamp(g.p(8.0), l.w - w - g.p(8.0));
        let encima = g.cursor.1 - h - g.p(4.0);
        let y = if g.cursor.1 + ch + h + g.p(6.0) > l.h || c.historia && encima >= g.p(8.0) { encima.max(g.p(8.0)) } else { g.cursor.1 + ch + g.p(4.0) };
        for i in 1..=7 { l.redondo(x - i, y - i + g.p(3.0), w + 2 * i, h + 2 * i, 9.0 * g.s + i as f32, 0, 13); }
        g.zona((x, y, w, h), Accion::Nada);
        l.redondo(x, y, w, h, 9.0 * g.s, mezclar(t.fondo, t.texto, 18), 255);
        l.borde(x, y, w, h, 9.0 * g.s, t.activo, 255);
        for (i, o) in c.ops.iter().enumerate().skip(ini).take(caben) {
            let r = (x + m, y + m + (i - ini) as i32 * hi, w - 2 * m, hi);
            let en = g.zona(r, Accion::Completar(i));
            if i == c.sel || en { l.redondo(r.0, r.1, r.2, r.3, 6.0 * g.s, if i == c.sel { t.activo } else { t.sobre }, 255); }
            let cy = (r.1 + hi / 2) as f32;
            let col = match o.icono { Icono::Carpeta => t.acento, Icono::Rama | Icono::Codigo => t.verde, Icono::Historial => t.ambar, _ => t.tenue };
            g.icono(l, o.icono, (r.0 + g.p(13.0)) as f32, cy, 12.0, col);
            let tx = (r.0 + g.p(27.0)) as f32;
            let total = (r.2 - g.p(36.0)) as f32;
            let a = g.fuentes.ancho(MONO, 12.0 * g.s, &o.muestra).min(total);
            g.fuentes.texto_max(l, MONO, 12.0 * g.s, &o.muestra, tx, cy + 4.2 * g.s, total, if i == c.sel { t.texto } else { mezclar(t.fondo, t.texto, 205) });
            let resto = total - a - 16.0 * g.s;
            if resto > 40.0 * g.s && !o.detalle.is_empty() { let d = g.ancho(&o.detalle, 11.0).min(resto); g.txt_max(l, &o.detalle, (r.0 + r.2 - g.p(9.0)) as f32 - d, cy + 4.0 * g.s, 11.0, d + 1.0, t.apagado); }
        }
        l.rect(x + 1, y + h - pie, w - 2, 1, t.linea);
        g.txt(l, ayuda, (x + g.p(12.0)) as f32, (y + h) as f32 - 7.0 * g.s, 10.5, t.apagado);
        if !cuenta.is_empty() { g.der(l, &cuenta, (x + w - g.p(12.0)) as f32, (y + h) as f32 - 7.0 * g.s, 10.5, t.apagado); }
    }

    // ── Paleta de comandos ────────────────────────────────────────────────────
    fn pintar_paleta(&mut self, l: &mut Lienzo, g: &mut Grafico) {
        let t = g.t;
        let Some((q, sel)) = self.paleta.clone() else { return };
        let v = self.entradas();
        let (hq, hi, m) = (g.p(46.0), g.p(32.0), g.p(6.0));
        let w = g.p(600.0).min(l.w - g.p(40.0));
        let caben = (((l.h - g.p(150.0) - hq) / hi).clamp(3, 11)) as usize;
        let n = v.len().min(caben).max(1) as i32;
        let h = hq + n * hi + 2 * m;
        let (x, y) = ((l.w - w) / 2, g.p(84.0));
        l.rect_a(0, 0, l.w, l.h, 0, 110);
        g.zonas.clear();
        g.zona((0, 0, l.w, l.h), Accion::Paleta);
        g.zona((x, y, w, h), Accion::Nada);
        for i in 1..=10 { l.redondo(x - i, y - i + g.p(6.0), w + 2 * i, h + 2 * i, 11.0 * g.s + i as f32, 0, 12); }
        l.redondo(x, y, w, h, 11.0 * g.s, mezclar(t.fondo, t.texto, 16), 255);
        l.borde(x, y, w, h, 11.0 * g.s, t.activo, 255);
        let cy = (y + hq / 2) as f32;
        g.icono(l, Icono::Buscar, (x + g.p(22.0)) as f32, cy, 15.0, t.tenue);
        let tx = (x + g.p(42.0)) as f32;
        let max = (w - g.p(60.0)) as f32;
        if q.is_empty() { g.txt(l, "Busca una acción, sesión, tema o comando", tx, cy + 5.0 * g.s, 14.0, t.apagado); } else { g.txt_max(l, &q, tx, cy + 5.0 * g.s, 14.0, max, t.texto); }
        let fin = g.ancho(&q, 14.0).min(max);
        l.rect((tx + fin + 1.0) as i32, y + g.p(14.0), g.p(1.5).max(1), hq - g.p(28.0), t.acento);
        l.rect(x + 1, y + hq, w - 2, 1, t.linea);
        let ini = (sel + 1).saturating_sub(caben);
        for (i, e) in v.iter().enumerate().skip(ini).take(caben) {
            let r = (x + m, y + hq + m + (i - ini) as i32 * hi, w - 2 * m, hi);
            let en = g.zona(r, Accion::Elegir(i));
            if i == sel || en { l.redondo(r.0, r.1, r.2, r.3, 7.0 * g.s, if i == sel { t.activo } else { t.sobre }, 255); }
            let c = (r.1 + hi / 2) as f32;
            g.icono(l, e.icono, (x + g.p(22.0)) as f32, c, 13.0, e.color.unwrap_or(t.tenue));
            let a = g.der(l, &e.detalle, (x + w - g.p(18.0)) as f32, c + 4.0 * g.s, 11.0, t.apagado);
            g.txt_max(l, &e.texto, tx, c + 4.5 * g.s, 13.0, (w - g.p(76.0)) as f32 - a, if i == sel { t.texto } else { mezclar(t.fondo, t.texto, 205) });
        }
        if v.is_empty() { g.txt(l, "Nada coincide con eso", tx, (y + hq + m + hi / 2) as f32 + 4.5 * g.s, 13.0, t.apagado); }
    }
}

/// La sombra, el fondo y el borde de un menú.
fn marco(l: &mut Lienzo, g: &mut Grafico, (x, y, w, h): Rect) {
    let t = g.t;
    for i in 1..=8 { l.redondo(x - i, y - i + g.p(4.0), w + 2 * i, h + 2 * i, 8.0 * g.s + i as f32, 0, 12); }
    g.zona((x, y, w, h), Accion::Nada);
    l.redondo(x, y, w, h, 8.0 * g.s, mezclar(t.fondo, t.texto, 20), 255);
    l.borde(x, y, w, h, 8.0 * g.s, t.activo, 255);
}
/// Una opción de menú de una línea; `a` va a la derecha, apagado.
fn opcion(l: &mut Lienzo, g: &mut Grafico, r: Rect, sangra: i32, n: &str, a: &str, o: &Orden, ok: bool) {
    let (t, (x, y, w, h), pad) = (g.t, r, g.p(5.0));
    let en = ok && g.zona(r, Accion::Menu(o.clone()));
    if en { l.redondo(x + pad, y, w - 2 * pad, h, 5.0 * g.s, t.acento, 255); }
    let claro = contraste(t.acento);
    let b = (y + h / 2) as f32 + 4.2 * g.s;
    if let Some((i, c)) = icono_menu(o, &t) { g.icono(l, i, (x + g.p(20.0)) as f32, (y + h / 2) as f32, 13.5, if en { claro } else if ok { c } else { t.apagado }); }
    g.txt(l, n, (x + sangra) as f32, b, 12.5, if en { claro } else if ok { t.texto } else { t.apagado });
    g.der(l, a, (x + w - g.p(14.0)) as f32, b, 11.0, if en { claro } else { t.apagado });
}
/// Icono de una opción de menú y su color.
fn icono_menu(o: &Orden, t: &Tema) -> Option<(Icono, u32)> {
    Some(match o {
        Orden::NuevaTerminal | Orden::EspacioCon(_, Con::Terminal) => (Icono::Terminal, t.texto),
        Orden::NuevoChat | Orden::EspacioCon(_, Con::Chat) => (Icono::Chat, t.acento),
        Orden::AjustesChat => (Icono::Ajustes, t.tenue),
        Orden::NuevaCon(Shell::PowerShell) => (Icono::PowerShell, t.acento),
        Orden::NuevaCon(Shell::GitBash) => (Icono::GitBash, 0xf05133),
        Orden::NuevaCon(Shell::Wsl) => (Icono::Linux, t.ambar),
        Orden::NuevaCon(Shell::Bash) => (Icono::Terminal, t.verde),
        Orden::NuevaSesion(a) | Orden::EspacioCon(_, Con::Agente(a)) => { let a = AGENTES.get(*a as usize)?; (a.icono, a.color) }
        Orden::Juntar(_, Some(a)) => { let a = AGENTES.get(*a as usize)?; (a.icono, a.color) }
        Orden::JuntarMarcadas => (Icono::LadoALado, t.acento),
        Orden::SepararMarcadas => (Icono::Terminal, t.tenue),
        Orden::Juntar(_, None) => (Icono::Terminal, t.tenue),
        Orden::NuevoProyecto => (Icono::Mas, t.tenue),
        Orden::Reabrir => (Icono::Restablecer, t.tenue),
        Orden::Conectar => (Icono::Enchufe, t.tenue),
        Orden::Pulir(q) => return crate::pulir::icono(q, t),
        _ => return None,
    })
}
pub fn contraste(c: u32) -> u32 { if (c >> 16 & 255) * 3 + (c >> 8 & 255) * 6 + (c & 255) > 1500 { 0x101012 } else { 0xffffff } }

/// El agente de una sesión. El chat lleva un globo pequeño en la esquina; la terminal, nada.
fn icono_sesion(l: &mut Lienzo, g: &mut Grafico, (x, y): (f32, f32), agente: u8, chat: bool, c: u32, fondo: u32) {
    g.icono(l, AGENTES[agente as usize].icono, x, y, 17.0, c);
    if !chat { return; }
    let (x, y) = (x + 9.5 * g.s, y + 8.5 * g.s);
    l.circulo(x, y, 7.0 * g.s, fondo);
    g.icono(l, Icono::Globo, x, y + 0.5 * g.s, 11.0, mezclar(fondo, g.t.texto, 225));
}
/// Verde: listo. Ámbar: te espera. Anillo de puntos que gira: trabajando.
/// Franja del color del proyecto, a la izquierda de cada sesión.
fn marca(l: &mut Lienzo, g: &Grafico, y: i32, h: i32, c: u32) { l.redondo(g.p(1.0), y + g.p(9.0), g.p(3.0), h - g.p(18.0), 1.5 * g.s, c, 255); }
/// Anillo que gira mientras se trabaja.
pub fn giro(l: &mut Lienzo, g: &mut Grafico, x: f32, y: f32) { let f = g.t.fondo; giro_en(l, g, x, y, f); }
pub fn giro_en(l: &mut Lienzo, g: &mut Grafico, x: f32, y: f32, fondo: u32) { punto_estado(l, g, x, y, Situacion::Trabajando, fondo); }
pub fn punto_estado(l: &mut Lienzo, g: &mut Grafico, x: f32, y: f32, s: Situacion, fondo: u32) {
    l.circulo(x, y, 5.0 * g.s, fondo);
    if s == Situacion::Trabajando {
        let k = 4.35 * g.s + 0.5;
        let (x0, y0) = (((x - k) as i32).max(l.clip.0), ((y - k) as i32).max(l.clip.1));
        let r = (x0, y0, ((x + k) as i32 + 1).min(l.clip.2) - x0, ((y + k) as i32 + 1).min(l.clip.3) - y0);
        if r.2 <= 0 || r.3 <= 0 { return; }
        let bajo = copia(l.buf, l.w, r);
        anillo(l, x, y, g.s, fondo, g.t.texto, g.ms);
        let sobre = copia(l.buf, l.w, r);
        g.giros.push(Giro { r, x, y, fondo, que: Mueve::Anillo, bajo, sobre });
    } else { l.circulo(x, y, 3.0 * g.s, if s == Situacion::Espera { g.t.ambar } else { g.t.verde }); }
}
/// Lo que oye el micrófono, en unas barras que se mueven sin redibujar nada más.
pub fn pintar_voz(l: &mut Lienzo, g: &mut Grafico, x: f32, y: f32, fondo: u32, v: &Voz) {
    let (a, h) = (11.0 * g.s, 9.0 * g.s);
    let r = ((x - a) as i32, (y - h) as i32, (2.0 * a) as i32 + 1, (2.0 * h) as i32 + 1);
    if r.0 < 0 || r.1 < 0 || r.0 + r.2 > l.w || r.1 + r.3 > l.h { return; }
    let bajo = copia(l.buf, l.w, r);
    barras_voz(l, x, y, g.s, g.t.rojo, v);
    let sobre = copia(l.buf, l.w, r);
    g.giros.push(Giro { r, x, y, fondo, que: Mueve::Voz, bajo, sobre });
}
fn titulo(l: &mut Lienzo, g: &mut Grafico, a: &str, b: &str, x: i32, y: i32, w: i32, k: f32) {
    let (t, e, base) = (g.t, k / g.s, y as f32 + 4.0 * k);
    let fin = (g.txt(l, a, x as f32, base, 10.5 * e, t.tenue) + 8.0 * k) as i32;
    let q = (g.der(l, b, (x + w) as f32, base, 11.0 * e, t.tenue) + 8.0 * k) as i32;
    if x + w - q > fin { l.rect(fin, y, x + w - q - fin, 1, t.linea); }
}
fn barras(l: &mut Lienzo, r: Rect, v: impl Iterator<Item = u64> + Clone, c: u32) {
    let max = v.clone().max().unwrap_or(0).max(1);
    let n = v.clone().count().max(1) as f32;
    let paso = r.2 as f32 / n;
    for (i, q) in v.enumerate() {
        let h = (r.3 as f64 * q as f64 / max as f64) as i32;
        l.rect(r.0 + (paso * i as f32) as i32, r.1 + r.3 - h, ((paso * 0.76) as i32).max(1), h, c);
    }
    l.rect_a(r.0, r.1 + r.3, r.2, 1, c, 150);
}

#[cfg(feature = "pruebas")]
fn guardar_png(ruta: &str, b: &[u32], w: u32, h: u32) {
    let d: Vec<u8> = b.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
    let mut e = png::Encoder::new(std::fs::File::create(ruta).unwrap(), w, h);
    e.set_color(png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(&d).unwrap();
}

#[cfg(test)]
mod pruebas_latido {
    #[test]
    fn late_y_descansa() {
        use super::latido;
        assert_eq!(latido(0), (1.0, 33));
        assert!(latido(800).0 < 0.01);
        // Entre latidos no se repinta nada hasta el siguiente.
        assert_eq!(latido(4800), (1.0, 25_200));
        assert_eq!(latido(30_000), latido(0));
    }
}
