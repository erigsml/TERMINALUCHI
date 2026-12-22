//! Fuentes: se buscan con fontconfig, se leen con mmap y los glifos ya dibujados quedan en caché.
use crate::lienzo::Lienzo;
use memmap2::Mmap;
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::hash::{BuildHasherDefault, Hasher};
use swash::scale::{Render, ScaleContext, Source, StrikeWith, image::Content};
use swash::zeno::{Format, Vector};
use swash::{CacheKey, FontRef};

#[link(name = "fontconfig")]
unsafe extern "C" {
    fn FcInit() -> c_int;
    fn FcPatternCreate() -> *mut c_void;
    fn FcPatternDestroy(p: *mut c_void);
    fn FcPatternAddString(p: *mut c_void, o: *const c_char, s: *const u8) -> c_int;
    fn FcPatternAddInteger(p: *mut c_void, o: *const c_char, i: c_int) -> c_int;
    fn FcPatternAddCharSet(p: *mut c_void, o: *const c_char, c: *const c_void) -> c_int;
    fn FcCharSetCreate() -> *mut c_void;
    fn FcCharSetAddChar(c: *mut c_void, u: u32) -> c_int;
    fn FcCharSetDestroy(c: *mut c_void);
    fn FcConfigSubstitute(c: *mut c_void, p: *mut c_void, k: c_int) -> c_int;
    fn FcDefaultSubstitute(p: *mut c_void);
    fn FcFontMatch(c: *mut c_void, p: *mut c_void, r: *mut c_int) -> *mut c_void;
    fn FcPatternGetString(p: *mut c_void, o: *const c_char, n: c_int, s: *mut *mut u8) -> c_int;
    fn FcPatternGetInteger(p: *mut c_void, o: *const c_char, n: c_int, i: *mut c_int) -> c_int;
}

/// Pregunta a fontconfig por una fuente; devuelve (ruta, índice).
fn buscar(familia: &str, peso: i32, cursiva: bool, ch: Option<char>) -> Option<(String, usize)> {
    unsafe {
        FcInit();
        let fam = CString::new(familia).ok()?;
        let p = FcPatternCreate();
        FcPatternAddString(p, c"family".as_ptr(), fam.as_ptr() as _);
        FcPatternAddInteger(p, c"weight".as_ptr(), peso);
        FcPatternAddInteger(p, c"slant".as_ptr(), if cursiva { 100 } else { 0 });
        if let Some(ch) = ch {
            let cs = FcCharSetCreate();
            FcCharSetAddChar(cs, ch as u32);
            FcPatternAddCharSet(p, c"charset".as_ptr(), cs);
            FcCharSetDestroy(cs);
        }
        FcConfigSubstitute(std::ptr::null_mut(), p, 0);
        FcDefaultSubstitute(p);
        let mut r = 0;
        let m = FcFontMatch(std::ptr::null_mut(), p, &mut r);
        FcPatternDestroy(p);
        if m.is_null() { return None; }
        let (mut s, mut i) = (std::ptr::null_mut(), 0);
        let res = if FcPatternGetString(m, c"file".as_ptr(), 0, &mut s) == 0 {
            FcPatternGetInteger(m, c"index".as_ptr(), 0, &mut i);
            Some((CStr::from_ptr(s as _).to_string_lossy().into_owned(), (i & 0xffff) as usize))
        } else { None };
        FcPatternDestroy(m);
        res
    }
}

struct Cara { datos: Mmap, offset: u32, key: CacheKey, peso: f32 }
impl Cara {
    fn abrir(ruta: &str, idx: usize, peso: f32) -> Option<Cara> {
        let f = std::fs::File::open(ruta).ok()?;
        let datos = unsafe { Mmap::map(&f).ok()? };
        let r = FontRef::from_index(&datos, idx)?;
        let (offset, key) = (r.offset, r.key);
        Some(Cara { datos, offset, key, peso })
    }
    fn fr(&self) -> FontRef<'_> { FontRef { data: &self.datos, offset: self.offset, key: self.key } }
}

#[derive(Default)]
pub struct Rapido(u64);
impl Hasher for Rapido {
    fn finish(&self) -> u64 { self.0 ^ (self.0 >> 29) }
    fn write(&mut self, b: &[u8]) { for &x in b { self.write_u64(x as u64) } }
    fn write_u64(&mut self, x: u64) { self.0 = (self.0.rotate_left(5) ^ x).wrapping_mul(0x517cc1b727220a95) }
}
type Mapa<V> = HashMap<u64, V, BuildHasherDefault<Rapido>>;

#[derive(Clone, Copy)]
struct Glifo { off: u32, w: u16, h: u16, izq: i16, arr: i16, av: f32, color: bool }

pub const MONO: u8 = 0; // +1 negrita, +2 cursiva
pub const UI: u8 = 4;
pub const UI_B: u8 = 5;

pub struct Fuentes {
    caras: Vec<Cara>,
    ctx: ScaleContext,
    forma: swash::shape::ShapeContext,
    glifos: Mapa<Glifo>,
    tinta: Vec<u8>,
    respaldo: HashMap<char, Option<u8>>,
    rutas: HashMap<String, u8>,
    lut: [u8; 256],
    emoji: Option<Option<u8>>,
}

fn es_emoji(c: char) -> bool {
    matches!(c as u32, 0x10_0000..=0x10_02a3 | 0x1f000..=0x1faff | 0x231a..=0x231b | 0x23e9..=0x23ec | 0x2705 | 0x274c | 0x274e | 0x2728 | 0x2753..=0x2755
        | 0x2757 | 0x2795..=0x2797 | 0x26a1 | 0x2b50 | 0x2b55 | 0x26d4 | 0x26bd | 0x26be | 0x2614 | 0x2615 | 0x267f | 0x2693 | 0x26c4 | 0x26c5 | 0x26ea | 0x26f2 | 0x26f3 | 0x26f5 | 0x26fa | 0x26fd)
}

/// Dos letras regionales (🇪 + 🇨) forman una bandera. Se guarda como un solo carácter privado.
pub fn bandera(a: char, b: char) -> Option<char> {
    let q = |c: char| (c as u32).checked_sub(0x1f1e6).filter(|n| *n < 26);
    char::from_u32(0x10_0000 + q(a)? * 26 + q(b)?)
}
fn letras(c: char) -> Option<String> {
    let n = (c as u32).checked_sub(0x10_0000).filter(|n| *n < 676)?;
    Some([n / 26, n % 26].iter().filter_map(|x| char::from_u32(0x1f1e6 + x)).collect())
}
pub fn es_bandera(c: char) -> bool { letras(c).is_some() }
pub fn unir(t: &str) -> std::borrow::Cow<'_, str> {
    if !t.contains(|c: char| matches!(c as u32, 0x1f1e6..=0x1f1ff)) { return t.into(); }
    let mut r = String::new();
    let mut it = t.chars().peekable();
    while let Some(c) = it.next() { match it.peek().and_then(|d| bandera(c, *d)) { Some(b) => { r.push(b); it.next(); } None => r.push(c) } }
    r.into()
}

impl Fuentes {
    pub fn new(mono: &str, ui: &str) -> Self {
        // Las rutas se recuerdan entre arranques: así no hay que despertar a fontconfig.
        let cache = crate::config::dir_cache().join("fuentes.json");
        let clave = format!("{mono}|{ui}");
        let guardado: Option<(String, Vec<(String, usize)>)> = std::fs::read(&cache).ok().and_then(|b| serde_json::from_slice(&b).ok());
        const PESOS: [(i32, bool, f32); 6] = [(80, false, 400.0), (200, false, 700.0), (80, true, 400.0), (200, true, 700.0), (80, false, 400.0), (180, false, 600.0)];
        let abrir = |v: &[(String, usize)]| -> Option<Vec<Cara>> {
            v.iter().zip(PESOS).map(|((r, i), p)| Cara::abrir(r, *i, p.2)).collect::<Option<Vec<_>>>().filter(|c| c.len() == 6)
        };
        let caras = guardado.filter(|g| g.0 == clave).and_then(|g| abrir(&g.1)).unwrap_or_else(|| {
            let v: Vec<_> = PESOS.iter().enumerate()
                .map(|(i, p)| buscar(if i < 4 { mono } else { ui }, p.0, p.1, None).expect("no hay ninguna fuente instalada")).collect();
            let _ = std::fs::write(&cache, serde_json::to_vec(&(&clave, &v)).unwrap());
            abrir(&v).expect("no se pudieron abrir las fuentes")
        });
        let mut lut = [0u8; 256];
        for (i, v) in lut.iter_mut().enumerate() { *v = ((i as f32 / 255.0).powf(0.86) * 255.0).round() as u8; }
        Self { caras, ctx: ScaleContext::with_max_entries(8), forma: swash::shape::ShapeContext::new(), glifos: Mapa::default(), tinta: Vec::new(), respaldo: HashMap::new(), rutas: HashMap::new(), lut, emoji: None }
    }

    /// (ancho, alto, línea base) de la celda de la terminal.
    pub fn celda(&self, px: f32) -> (i32, i32, i32) {
        let f = self.caras[0].fr();
        let m = f.metrics(&[]).scale(px);
        let av = f.glyph_metrics(&[]).scale(px).advance_width(f.charmap().map('M'));
        let alto = ((m.ascent + m.descent) * 1.02).ceil();
        let base = ((alto - m.ascent - m.descent) / 2.0 + m.ascent).round();
        (av.round().max(1.0) as i32, alto as i32, base as i32)
    }

    fn cara_para(&mut self, pref: u8, c: char) -> Option<u8> {
        let emoji = es_emoji(c);
        if !emoji && self.caras[pref as usize].fr().charmap().map(c) != 0 { return Some(pref); }
        if let Some(r) = self.respaldo.get(&c) { return *r; }
        let mut r = None;
        if emoji {
            if self.emoji.is_none() {
                // Si pones tu propia fuente de emojis en «Emoji.ttf», se usa en lugar de Noto.
                let abrir = |n: &str| Cara::abrir(&crate::config::dir_datos().join(n).to_string_lossy(), 0, 400.0);
                self.emoji = Some(abrir("Emoji.ttf").or_else(|| abrir("NotoColorEmoji.ttf")).map(|k| { self.caras.push(k); (self.caras.len() - 1) as u8 }));
            }
            let base = letras(c).and_then(|l| l.chars().next()).unwrap_or(c);
            r = self.emoji.flatten().filter(|&e| self.caras[e as usize].fr().charmap().map(base) != 0);
        }
        if r.is_none() && self.caras.len() < 60 {
            if let Some((ruta, idx)) = buscar(if pref < 4 { "monospace" } else { "sans-serif" }, 80, false, Some(c)) {
                let k = format!("{ruta}#{idx}");
                let n = self.rutas.get(&k).copied().or_else(|| {
                    self.caras.push(Cara::abrir(&ruta, idx, 400.0)?);
                    let n = (self.caras.len() - 1) as u8;
                    self.rutas.insert(k, n);
                    Some(n)
                });
                r = n.filter(|&n| self.caras[n as usize].fr().charmap().map(c) != 0);
            }
        }
        self.respaldo.insert(c, r);
        r
    }

    fn glifo(&mut self, cara: u8, px: f32, c: char, sub: u8, max_w: i32) -> Glifo {
        let k = c as u64 | (cara as u64) << 21 | ((px * 4.0) as u64) << 27 | (sub as u64) << 40 | (max_w as u64) << 43;
        if let Some(g) = self.glifos.get(&k) { return *g; }
        if self.tinta.len() > 3 << 20 { self.tinta = Vec::new(); self.glifos.clear(); }
        let mut g = Glifo { off: 0, w: 0, h: 0, izq: 0, arr: 0, av: px * 0.5, color: false };
        if let Some(n) = self.cara_para(cara, c) {
            let k = &self.caras[n as usize];
            let f = k.fr();
            let mut id = f.charmap().map(c);
            if let Some(par) = letras(c) {
                let mut sh = self.forma.builder(f).build();
                sh.add_str(&par);
                let mut v = vec![];
                sh.shape_with(|q| v.extend(q.glyphs.iter().map(|x| x.id)));
                id = v.first().copied().unwrap_or(0);
            }
            g.av = f.glyph_metrics(&[]).scale(px).advance_width(id);
            let mut tam = px;
            // Un glifo de respaldo más ancho que su celda se encoge para no pisar al vecino.
            if n != cara && max_w > 0 && g.av > max_w as f32 { tam = px * max_w as f32 / g.av; }
            let mut sc = self.ctx.builder(f).size(tam).hint(cara < 4).variations(&[("wght", k.peso)]).build();
            let img = Render::new(&[Source::ColorBitmap(StrikeWith::BestFit), Source::ColorOutline(0), Source::Outline])
                .format(Format::Alpha).offset(Vector::new(sub as f32 / 4.0, 0.0)).render(&mut sc, id);
            if let Some(img) = img {
                let p = img.placement;
                g.off = self.tinta.len() as u32;
                if img.content == Content::Color && p.width > 0 {
                    // Mapa de bits grande: se reduce promediando al tamaño de la celda.
                    let lado = if max_w > 0 { (max_w as f32).min(px * 1.25) } else { px * 1.15 };
                    let e = (lado / p.width as f32).min(1.0);
                    let (w, h) = (((p.width as f32 * e) as u32).max(1), ((p.height as f32 * e) as u32).max(1));
                    for y in 0..h { for x in 0..w {
                        let (x0, y0) = (x * p.width / w, y * p.height / h);
                        let (x1, y1) = (((x + 1) * p.width / w).max(x0 + 1), ((y + 1) * p.height / h).max(y0 + 1));
                        let mut s = [0u32; 4];
                        for yy in y0..y1 { for xx in x0..x1 {
                            let i = ((yy * p.width + xx) * 4) as usize;
                            let a = img.data[i + 3] as u32;
                            for q in 0..3 { s[q] += img.data[i + q] as u32 * a; }
                            s[3] += a;
                        } }
                        let (n, d) = ((x1 - x0) * (y1 - y0), s[3].max(1));
                        self.tinta.extend([(s[0] / d) as u8, (s[1] / d) as u8, (s[2] / d) as u8, (s[3] / n) as u8]);
                    } }
                    g = Glifo { w: w as u16, h: h as u16, izq: if max_w > 0 { ((max_w - w as i32) / 2) as i16 } else { 0 }, arr: (h as f32 * 0.82) as i16, color: true, av: w as f32 + 1.0, ..g };
                } else {
                    self.tinta.extend(img.data.iter().map(|&a| self.lut[a as usize]));
                    g = Glifo { w: p.width as u16, h: p.height as u16, izq: p.left as i16, arr: p.top as i16, ..g };
                }
            }
        }
        self.glifos.insert(k, g);
        g
    }

    fn estampar(&self, l: &mut Lienzo, g: Glifo, x: i32, y: i32, color: u32) {
        let (w, h) = (g.w as i32, g.h as i32);
        let n = (w * h) as usize * if g.color { 4 } else { 1 };
        let m = &self.tinta[g.off as usize..g.off as usize + n];
        if g.color { l.imagen(x + g.izq as i32, y - g.arr as i32, w, h, m) } else { l.mascara(x + g.izq as i32, y - g.arr as i32, w, h, m, color) }
    }

    /// Un carácter de la terminal, pegado a su celda.
    pub fn celda_glifo(&mut self, l: &mut Lienzo, estilo: u8, px: f32, c: char, x: i32, base: i32, ancho: i32, color: u32) {
        let g = self.glifo(estilo, px, c, 0, ancho);
        if g.w > 0 { self.estampar(l, g, x, base, color); }
    }

    pub fn ancho(&mut self, cara: u8, px: f32, t: &str) -> f32 {
        unir(t).chars().map(|c| self.glifo(cara, px, c, 0, 0).av).sum()
    }
    /// Texto de la interfaz; devuelve la x final.
    pub fn texto(&mut self, l: &mut Lienzo, cara: u8, px: f32, t: &str, x: f32, base: f32, color: u32) -> f32 {
        let mut x = x;
        for c in unir(t).chars() {
            let sub = ((x - x.floor()) * 4.0) as u8 & 3;
            let g = self.glifo(cara, px, c, sub, 0);
            if g.w > 0 { self.estampar(l, g, x.floor() as i32, base.round() as i32, color); }
            x += g.av;
        }
        x
    }
    /// Igual que `texto`, pero corta con «…» si no cabe.
    pub fn texto_max(&mut self, l: &mut Lienzo, cara: u8, px: f32, t: &str, x: f32, base: f32, max: f32, color: u32) -> f32 {
        if self.ancho(cara, px, t) <= max { return self.texto(l, cara, px, t, x, base, color); }
        let p = self.ancho(cara, px, "…");
        if max < p { return x; }
        let (mut w, mut fin) = (0.0, 0);
        for (i, c) in t.char_indices() {
            let a = self.glifo(cara, px, c, 0, 0).av;
            if w + a + p > max { break; }
            w += a;
            fin = i + c.len_utf8();
        }
        self.texto(l, cara, px, &format!("{}…", t[..fin].trim_end()), x, base, color)
    }
    pub fn olvidar(&mut self) { self.glifos.clear(); self.tinta = Vec::new(); }
}
