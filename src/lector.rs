//! Un archivo Markdown ya dibujado, para leerlo. El mismo archivo se ve y se edita como texto en el visor.
use crate::app::{Accion, App, Rect};
use crate::charla::texto::{Adorno, GRANDES, Hoja, Tono, componer_con, copiar};
use crate::fuentes::UI_B;
use crate::iconos::Icono;
use crate::interfaz::Grafico;
use crate::lienzo::{Lienzo, mezclar};
use crate::visor::{Boton, Contenido, Parte, Vista};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// La letra, un poco más grande que la del chat.
const LEER: f32 = 1.12;
/// Con más ancho cuesta encontrar el renglón siguiente.
const COLUMNA: f32 = 720.0;
/// Uno más grande se abre como texto.
const TOPE: usize = 400_000;
type Sitio = (usize, usize);

/// Una imagen ya reducida a su tamaño en pantalla. `None`: se está leyendo, o no se pudo.
type Foto = Option<(i32, i32, Vec<u8>)>;
#[derive(Default)]
pub struct Lector {
    /// De qué texto, ancho y escala es la hoja.
    sello: Option<(u64, i32, f32)>,
    hoja: Hoja,
    /// Dónde empieza cada letra de cada renglón, y dónde acaba la última.
    xs: Vec<Vec<f32>>,
    fotos: HashMap<PathBuf, ((i32, i32), Foto)>,
    y: f32,
    tope: f32,
    sel: Option<(Sitio, Sitio)>,
    /// Dónde cae la hoja en la ventana.
    en: (i32, i32),
    ancla: Option<String>,
    asa: (f32, f32),
    agarre: (f32, f32),
}
pub fn es_md(p: &Path) -> bool { p.extension().is_some_and(|e| ["md", "markdown", "mdown", "mkd"].iter().any(|x| e.eq_ignore_ascii_case(x))) }

impl Lector {
    pub fn olvidar(&mut self) { self.sello = None; self.sel = None; }
    fn sitio(&self, x: f32, y: f32) -> Option<Sitio> {
        let y = y as i32 - self.en.1;
        let n = self.hoja.lineas.len().checked_sub(1)?;
        // En una tabla hay varios renglones a la misma altura: vale el que empieza más cerca, a la izquierda.
        let x = x - self.en.0 as f32;
        let i = self.hoja.lineas.iter().enumerate().filter(|(_, l)| y >= l.y && y < l.y + l.h).filter(|(i, _)| self.xs[*i][0] <= x + 9.0).map(|q| q.0).next_back()
            .or_else(|| self.hoja.lineas.iter().position(|l| y < l.y + l.h)).unwrap_or(n);
        let v = &self.xs[i];
        Some((i, v.windows(2).position(|w| x < (w[0] + w[1]) / 2.0).unwrap_or(v.len() - 1)))
    }
    fn rango(&self) -> Option<(Sitio, Sitio)> { self.sel.map(|(a, b)| if a <= b { (a, b) } else { (b, a) }).filter(|(a, b)| a != b) }
    pub fn seleccion(&self) -> Option<String> { self.rango().map(|(a, b)| copiar(&self.hoja, a, b)) }
    pub fn bajar(&mut self, px: f32) { self.y = (self.y + px).clamp(0.0, self.tope); }
    pub fn todo(&mut self) { if let Some(n) = self.hoja.lineas.len().checked_sub(1) { self.sel = Some(((0, 0), (n, self.xs[n].len() - 1))); } }
    pub fn pulsar(&mut self, x: f32, y: f32, k: u32, extiende: bool) {
        let Some(p) = self.sitio(x, y) else { return };
        let letras: Vec<char> = self.hoja.lineas[p.0].trozos.iter().flat_map(|t| t.t.chars()).collect();
        self.sel = Some(match k {
            2 => {
                let es = |c: &char| c.is_alphanumeric() || *c == '_';
                let a = letras[..p.1].iter().rev().take_while(|c| es(c)).count();
                let b = letras[p.1..].iter().take_while(|c| es(c)).count();
                ((p.0, p.1 - a), (p.0, p.1 + b))
            }
            3 => ((p.0, 0), (p.0, letras.len())),
            _ if extiende => (self.sel.map_or(p, |s| s.0), p),
            _ => (p, p),
        });
    }
    pub fn arrastrar(&mut self, x: f32, y: f32, z: Rect) {
        if y < z.1 as f32 { self.bajar(-20.0); } else if y > (z.1 + z.3) as f32 { self.bajar(20.0); }
        if let (Some(p), Some(s)) = (self.sitio(x, y), &mut self.sel) { s.1 = p; }
    }
    /// Lo busca en el texto que se lee, aunque siga en el renglón de abajo.
    pub fn buscar(&mut self, q: &str, atras: bool, nuevo: bool, alto: i32) -> bool {
        let min = |c: char| c.to_lowercase().next().unwrap_or(c);
        let q: Vec<char> = q.chars().map(min).collect();
        if q.is_empty() { return true; }
        let (mut t, mut de): (Vec<char>, Vec<Sitio>) = (vec![], vec![]);
        for (i, l) in self.hoja.lineas.iter().enumerate() {
            for (k, c) in l.trozos.iter().flat_map(|t| t.t.chars()).enumerate() { t.push(min(c)); de.push((i, k)); }
            let n = l.letras();
            for c in l.sigue.chars() { t.push(c); de.push((i, n)); }
        }
        let hay: Vec<usize> = t.windows(q.len()).enumerate().filter(|(_, w)| *w == &q[..]).map(|w| w.0).collect();
        let ahora = self.rango().map_or((0, 0), |r| r.0);
        let i = if atras { hay.iter().rev().find(|i| de[**i] < ahora).or(hay.last()) } else { hay.iter().find(|i| de[**i] > ahora || nuevo && de[**i] == ahora).or(hay.first()) };
        let Some(&i) = i else { return false };
        let b = de[i + q.len() - 1];
        self.sel = Some((de[i], (b.0, b.1 + 1)));
        let l = &self.hoja.lineas[de[i].0];
        if (l.y as f32) < self.y || (l.y + l.h) as f32 > self.y + alto as f32 - 60.0 { self.y = 0.0; self.bajar(l.y as f32 - alto as f32 / 3.0); }
        true
    }
    pub fn agarrar(&mut self, y: f32, z: Rect) {
        let (de, al) = self.asa;
        let por_px = self.tope / (z.3 as f32 - al).max(1.0);
        if y < de || y >= de + al { self.y = 0.0; self.bajar((y - z.1 as f32 - al / 2.0) * por_px); }
        self.agarre = (y, self.y);
    }
    pub fn tirar(&mut self, y: f32, z: Rect) {
        let por_px = self.tope / (z.3 as f32 - self.asa.1).max(1.0);
        self.y = 0.0;
        self.bajar(self.agarre.1 + (y - self.agarre.0) * por_px);
    }
    /// Baja hasta el título de un enlace `#titulo`.
    pub fn ir_a(&mut self, ancla: &str) { self.ancla = Some(llano(ancla)); }
    fn altura(&self, ancla: &str) -> Option<i32> {
        let (mut t, mut y) = (String::new(), 0);
        for l in &self.hoja.lineas {
            if !l.trozos.first().is_some_and(|t| t.e.cara == UI_B && GRANDES.iter().any(|g| g.0 == t.e.tam)) { t.clear(); continue; }
            if t.is_empty() { y = l.y; }
            for q in &l.trozos { t += &q.t; }
            t += if l.sigue.starts_with('\n') { "\n" } else { l.sigue };
            if t.ends_with('\n') { if llano(t.trim()) == ancla { return Some(y); } t.clear(); }
        }
        None
    }
    pub fn poner_foto(&mut self, p: PathBuf, w: i32, h: i32, f: Vec<u8>) { if let Some(q) = self.fotos.get_mut(&p).filter(|q| q.0 == (w, h)) { q.1 = Some((w, h, f)); } }
    pub fn codigo(&self, n: usize) -> Option<String> { self.hoja.codigos.get(n).cloned() }
    pub fn parte(&self) -> f32 { if self.tope > 0.0 { self.y / self.tope } else { 0.0 } }
}
/// El título como lo escribe GitHub en sus enlaces.
fn llano(t: &str) -> String { t.trim().to_lowercase().chars().filter_map(|c| if c == ' ' { Some('-') } else { (c.is_alphanumeric() || matches!(c, '-' | '_')).then_some(c) }).collect() }

impl Vista {
    /// ¿Se está leyendo ya dibujado, y no como texto?
    pub fn leyendo(&self) -> bool { !self.codigo && self.se_lee() }
    /// ¿Se puede leer dibujado?
    pub fn se_lee(&self) -> bool { self.commit.is_none() && es_md(&self.ruta) && self.peso < TOPE as u64 && matches!(self.cont, Contenido::Texto(_)) }
    /// Pasa de lo dibujado al texto, o al revés, más o menos a la misma altura.
    pub fn poner_lectura(&mut self, si: bool) {
        if si == self.leyendo() || !self.se_lee() { return; }
        if si {
            let n = self.filas.len().max(1) as f32;
            self.lector.y = -(self.desliza / n).clamp(0.0, 1.0);
        } else {
            self.al_dia();
            self.desliza = 0.0;
            self.bajar(self.lector.parte() * self.filas.len() as f32);
        }
        self.codigo = !si;
    }
}

impl App {
    pub fn pintar_lector(&mut self, l: &mut Lienzo, g: &mut Grafico, id: u32, z: Rect, v: &mut Vista) {
        let t = g.t;
        let s = g.s * LEER;
        let barra = g.p(12.0);
        let margen = g.p(if z.2 < g.p(460.0) { 18.0 } else { 40.0 });
        let an = (z.2 - 2 * margen).clamp(1, g.p(COLUMNA));
        let x0 = z.0 + (z.2 - an) / 2;
        let version = v.ed.as_ref().map_or(0, |e| e.version());
        if v.lector.sello != Some((version, an, s)) { self.armar_lector(g, id, v, version, an, s); }
        let q = &mut v.lector;
        let (arriba, abajo) = (g.p(26.0), g.p(60.0));
        q.tope = (q.hoja.h + arriba + abajo - z.3).max(0) as f32;
        // Al venir del texto llega la parte recorrida, en negativo.
        if q.y < 0.0 { q.y *= -q.tope; }
        if let Some(a) = q.ancla.take() { if let Some(y) = q.altura(&a) { q.y = (y + arriba - g.p(14.0)) as f32; } }
        q.bajar(0.0);
        q.en = (x0, z.1 + arriba - q.y as i32);
        let (_, y0) = q.en;
        let se_ve = |y: i32, h: i32| y + h >= z.1 && y <= z.1 + z.3;
        let zona = |x: i32, y: i32, w: i32, h: i32| { let (a, b) = (y.max(z.1), (y + h).min(z.1 + z.3)); (x, a, w, (b - a).max(0)) };
        let raton = g.raton;
        for ((ax, ay, w, h), a) in &q.hoja.adornos {
            let r = (x0 + ax, y0 + ay, *w, *h);
            if !se_ve(r.1, r.3) { continue; }
            match a {
                Adorno::Codigo(n) => {
                    l.redondo(r.0, r.1, r.2, r.3, 9.0 * g.s, mezclar(t.fondo, t.texto, 14), 255);
                    l.borde(r.0, r.1, r.2, r.3, 9.0 * g.s, t.linea, 255);
                    if crate::app::dentro(zona(r.0, r.1, r.2, r.3), raton.0, raton.1) {
                        let k = g.p(24.0);
                        let c = (r.0 + r.2 - k - g.p(5.0), r.1 + g.p(5.0), k, k);
                        if zona(c.0, c.1, k, k).3 == k { g.boton(l, Icono::Copiar, c, 13.0, false, Accion::Vista(id, Boton::CopiarCodigo(*n))); g.rotula(c, "Copiar", ""); }
                    }
                }
                Adorno::Cita => l.redondo(r.0, r.1, r.2, r.3, 1.5 * g.s, t.activo, 255),
                Adorno::Raya => l.rect(r.0, r.1, r.2, 1, t.linea),
                Adorno::Celda => l.borde(r.0, r.1, r.2, r.3, 0.0, t.linea, 255),
                Adorno::Foto(p) => {
                    if let Some((_, Some((w, h, f)))) = q.fotos.get(p) { l.imagen(r.0, r.1, *w, *h, f); }
                    else { l.redondo(r.0, r.1, r.2, r.3, 9.0 * g.s, mezclar(t.fondo, t.texto, 14), 255); }
                    g.zona(zona(r.0, r.1, r.2, r.3), Accion::Vista(id, Boton::Abrir(p.clone())));
                }
            }
        }
        let sel = q.rango();
        for (i, f) in q.hoja.lineas.iter().enumerate() {
            let y = y0 + f.y;
            if !se_ve(y, f.h) { continue; }
            for r in f.trozos.iter().filter(|r| r.e.codigo) { l.redondo((x0 as f32 + r.x - 2.0 * g.s) as i32, y + g.p(2.5), (r.w + 4.0 * g.s) as i32, f.h - g.p(5.0), 4.0 * g.s, t.sobre, 255); }
            if let Some((a, b)) = sel.filter(|(a, b)| (a.0..=b.0).contains(&i)) {
                let (v, n) = (&q.xs[i], q.xs[i].len() - 1);
                let x = v[if i == a.0 { a.1.min(n) } else { 0 }];
                let w = if i == b.0 { v[b.1.min(n)] } else { v[n] + 5.0 * g.s } - x;
                if w > 0.0 { l.rect_a(x0 + x as i32, y, w.ceil() as i32, f.h, t.acento, 80); }
            }
            for r in &f.trozos {
                let c = match r.e.tono { Tono::Texto if r.e.cara == UI_B || r.e.codigo => t.texto, Tono::Texto => mezclar(t.tenue, t.texto, 190), Tono::Tenue => t.tenue, Tono::Apagado => t.apagado, Tono::Acento => t.acento, Tono::Azul => t.base[4], Tono::Verde => t.verde, Tono::Rojo => t.rojo, Tono::Codigo(n) => t.tono(n) };
                let x = x0 as f32 + r.x;
                g.fuentes.texto(l, r.e.cara, r.e.tam * s, &r.t, x, (y + f.base) as f32, c);
                let Some(u) = r.e.enlace.and_then(|n| q.hoja.enlaces.get(n as usize)) else { continue };
                let k = zona(x as i32, y, r.w.ceil() as i32, f.h);
                if g.zona(k, Accion::Vista(id, Boton::Enlace(u.clone()))) { l.rect(x as i32, y + f.base + g.p(3.0), r.w as i32, 1, c); }
                // Un enlace puede decir una cosa y llevar a otra: se ve adónde va antes de tocarlo.
                if *u != r.t { g.explica(k, || if u.chars().count() > 90 { u.chars().take(89).chain(['…']).collect() } else { u.clone() }); }
            }
        }
        if q.tope > 0.0 {
            let b = (z.0 + z.2 - barra, z.1, barra, z.3);
            let al = (z.3 as f32 * z.3 as f32 / (z.3 as f32 + q.tope)).max(24.0 * g.s);
            q.asa = (z.1 as f32 + (z.3 as f32 - al) * q.parte(), al);
            let en = g.zona(b, Accion::Vista(id, Boton::Carril));
            l.redondo(b.0 + g.p(3.0), q.asa.0 as i32, barra - g.p(6.0), al as i32, 3.0 * g.s, t.tenue, if en { 170 } else { 90 });
        }
    }
    fn armar_lector(&mut self, g: &mut Grafico, id: u32, v: &mut Vista, version: u64, an: i32, s: f32) {
        let dir = v.ruta.parent().unwrap_or(Path::new(".")).to_path_buf();
        let texto = preparar(&v.texto());
        let (alto, q) = (g.p(560.0), &mut v.lector);
        let parte = q.parte();
        let antes = q.sello.replace((version, an, s));
        let mut pide = vec![];
        let f = &mut g.fuentes;
        let mut m = |cara: u8, px: f32, c: char| f.ancho(cara, px, c.encode_utf8(&mut [0; 4]));
        let fotos = &mut q.fotos;
        // Solo imágenes que ya están junto al archivo: leer un documento no avisa a ningún sitio.
        let mut foto = |r: &str| {
            let p = junto(&dir, r)?;
            let (w, h) = image::ImageReader::open(&p).ok()?.with_guessed_format().ok()?.into_dimensions().ok()?;
            let e = (an as f32 / w as f32).min(alto as f32 / h as f32).min(s);
            let k = (((w as f32 * e) as i32).max(1), ((h as f32 * e) as i32).max(1));
            if fotos.get(&p).is_none_or(|q| q.0 != k) { fotos.insert(p.clone(), (k, None)); pide.push((p.clone(), k)); }
            Some((p, k.0, k.1))
        };
        q.hoja = componer_con(&texto, an as f32, s, &GRANDES, &mut foto, &mut m);
        q.hoja.rutas(&mut |r| junto(&dir, r).map(|_| r.to_string()));
        q.xs = q.hoja.lineas.iter().map(|l| {
            let (mut v, mut x) = (vec![], 0.0);
            for t in &l.trozos { x = t.x; for c in t.t.chars() { v.push(x); x += m(t.e.cara, t.e.tam * s, c); } }
            v.push(x);
            v
        }).collect();
        q.sel = None;
        // Al cambiar el ancho se sigue en la misma parte.
        if antes.is_some_and(|a| a.1 != an || a.2 != s) { q.y = -parte; }
        if pide.is_empty() { return; }
        let px = self.proxy.clone();
        let _ = std::thread::Builder::new().name("lector".into()).spawn(move || for (p, (w, h)) in pide {
            let Some(im) = image::ImageReader::open(&p).ok().and_then(|r| r.with_guessed_format().ok()).and_then(|r| r.decode().ok()) else { continue };
            let im = im.resize_exact(w as u32, h as u32, image::imageops::FilterType::Triangle).into_rgba8().into_raw();
            if px.send_event(crate::terminal::Aviso::Vista(id, 0, Box::new(Parte::Foto(p, w, h, im)))).is_err() { return; }
        });
    }
    /// Un enlace del documento: una web, otra parte de él o un archivo de al lado.
    pub fn enlace_lector(&mut self, id: u32, u: &str) {
        if crate::charla::es_web(u) { crate::app::abrir_fuera(u); return; }
        let Some(v) = self.paneles.get_mut(&id).and_then(|p| p.vista.as_mut()) else { return };
        let (r, ancla) = u.split_once('#').unwrap_or((u, ""));
        if r.is_empty() { v.lector.ir_a(&sin_por(ancla)); return; }
        let Some(p) = v.ruta.parent().and_then(|d| junto(d, r)) else { return self.avisar_archivos("No está ese archivo", u.into()) };
        if p.is_dir() { crate::app::abrir_fuera(&p.to_string_lossy()); return; }
        self.ver_archivo(p.clone(), None, false);
        if !ancla.is_empty() { if let Some(v) = self.paneles.values_mut().filter_map(|q| q.vista.as_mut()).find(|v| v.ruta == p && v.commit.is_none()) { v.lector.ir_a(&sin_por(ancla)); } }
    }
}
fn sin_por(t: &str) -> String {
    let (b, mut v, mut i) = (t.as_bytes(), vec![], 0);
    while i < b.len() {
        let h = (b[i] == b'%').then(|| t.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        v.push(h.unwrap_or(b[i]));
        i += if h.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&v).into_owned()
}
/// Lo que hay en esa ruta, contada desde el documento. Ni rutas completas ni de red: en Windows mandarían tus credenciales.
fn junto(dir: &Path, r: &str) -> Option<PathBuf> {
    let r = sin_por(r.split(['#', '?']).next()?);
    if r.is_empty() || r.contains(':') || r.starts_with(['/', '\\', '~']) || r.contains("\\\\") { return None; }
    let p = r.split(['/', '\\']).fold(dir.to_path_buf(), |mut p, x| { match x { "" | "." => {} ".." => { p.pop(); } x => p.push(x) } p });
    p.exists().then_some(p)
}

// ── De lo que se escribe en un archivo a lo que entiende el chat ──────────────
/// Un salto que sí se respeta dentro de un párrafo.
const SALTO: char = '\u{2}';
/// Junta los renglones de cada párrafo y pasa a Markdown el HTML de siempre.
fn preparar(t: &str) -> String {
    let t = t.trim_start_matches('\u{feff}').replace('\r', "");
    let mut s = String::new();
    let mut r = &t[..];
    // Los datos del principio, en su caja.
    if let Some(q) = r.strip_prefix("---\n") { if let Some(n) = q.find("\n---").filter(|n| q[n + 4..].is_empty() || q[n + 4..].starts_with('\n')) { s = format!("```yaml\n{}\n```\n\n", &q[..n]); r = &q[n + 4..]; } }
    // Lo que va entre cajas de código no se toca.
    let (mut suelto, mut caja): (String, Option<(char, usize)>) = (String::new(), None);
    let mut trozos: Vec<(bool, String)> = vec![];
    for l in r.lines() {
        let u = l.trim_start();
        let c = u.chars().next().unwrap_or(' ');
        let n = u.chars().take_while(|q| *q == c).count();
        match caja {
            Some((q, k)) => if c == q && n >= k && u.trim_end().chars().all(|x| x == q) { caja = None; trozos.last_mut().unwrap().1 += "```"; } else { let v = trozos.last_mut().unwrap(); v.1 += &if u.starts_with("```") || u.starts_with("~~~") { format!("\u{200b}{l}\n") } else { format!("{l}\n") }; },
            None if matches!(c, '`' | '~') && n >= 3 && !u[n..].contains('`') => { trozos.push((false, std::mem::take(&mut suelto))); trozos.push((true, format!("{}```{}\n", &l[..l.len() - u.len()], u[n..].trim()))); caja = Some((c, n)); }
            None => { suelto += l; suelto.push('\n'); }
        }
    }
    if caja.is_some() { trozos.last_mut().unwrap().1 += "```"; }
    trozos.push((false, suelto));
    let mut refs = HashMap::new();
    for q in trozos.iter_mut().filter(|q| !q.0) { q.1 = sin_refs(&q.1, &mut refs); }
    for (codigo, q) in trozos { if codigo { s += &q; s += "\n\n"; } else { s += &juntar(&enlazar(&sin_html(&q), &refs)); } }
    s
}
/// Quita las líneas `[nombre]: destino` y las apunta.
fn sin_refs(t: &str, refs: &mut HashMap<String, String>) -> String {
    let mut s = String::new();
    for l in t.lines() {
        if let Some((n, u)) = l.trim_start().strip_prefix('[').and_then(|r| r.split_once("]: ")).filter(|(n, _)| !n.is_empty() && !n.contains(['[', ']']) && !n.starts_with('^')) {
            if let Some(u) = u.split_whitespace().next() { refs.insert(n.to_lowercase(), u.trim_matches(['<', '>']).into()); continue; }
        }
        s += l;
        s.push('\n');
    }
    s
}
/// Fuera de lo que va entre comillas invertidas, `f` cambia el texto.
fn fuera_de_codigo(t: &str, mut f: impl FnMut(&str) -> String) -> String {
    let (mut s, mut r) = (String::new(), t);
    while let Some(i) = r.find('`') {
        let n = r[i..].len() - r[i..].trim_start_matches('`').len();
        let Some(k) = r[i + n..].find(&r[i..i + n]).filter(|k| !r[i + n..i + n + k].contains("\n\n")) else { s += &f(&r[..i]); s += &r[i..i + n]; r = &r[i + n..]; continue };
        s += &f(&r[..i]);
        s += &r[i..i + 2 * n + k];
        r = &r[i + 2 * n + k..];
    }
    s + &f(r)
}
/// Pone el destino a los `[texto][nombre]`, y a una insignia el enlace que la rodea.
fn enlazar(t: &str, refs: &HashMap<String, String>) -> String {
    let mut t = t.to_string();
    // `[![nombre](imagen)](destino)`: queda `[nombre](destino)`.
    let mut i = 0;
    while let Some(a) = t[i..].find("[![").map(|a| a + i) {
        i = a + 3;
        let Some(b) = t[a..].find("](").map(|b| b + a) else { break };
        let Some(c) = t[b..].find(')').map(|c| c + b) else { break };
        if t[c + 1..].starts_with("](") && !t[a..c].contains('\n') { let n = t[a + 3..b].to_string(); let n = if n.is_empty() { "imagen".into() } else { n }; t.replace_range(a..c + 1, &format!("[{n}")); i = a + 1; }
    }
    if refs.is_empty() { return t; }
    fuera_de_codigo(&t, |t| {
        let (mut s, mut r) = (String::new(), t);
        while let Some(a) = r.find('[') {
            s += &r[..a];
            r = &r[a..];
            let Some(b) = r.find(']') else { break };
            let (n, tras) = (&r[1..b], &r[b + 1..]);
            let (nombre, fin) = match tras.strip_prefix('[').and_then(|q| q.find(']').map(|k| (&q[..k], b + k + 3))) { Some(("", f)) => (n, f), Some((k, f)) => (k, f), None => (n, b + 1) };
            match refs.get(&nombre.to_lowercase()).filter(|_| !tras.starts_with('(')) { Some(u) => { s += &format!("[{n}]({u})"); r = &r[fin..]; } None => { s.push('['); r = &r[1..]; } }
        }
        s + r
    })
}
fn atributo(e: &str, n: &str) -> Option<String> {
    let m = e.to_ascii_lowercase();
    let mut i = 0;
    loop {
        let a = m[i..].find(n)? + i;
        i = a + n.len();
        if !m[..a].ends_with(|c: char| c.is_whitespace()) { continue; }
        let Some(r) = e[i..].trim_start().strip_prefix('=').map(str::trim_start) else { continue };
        let c = r.chars().next()?;
        return Some(if matches!(c, '"' | '\'') { r[1..].split(c).next()?.into() } else { r.split(|c: char| c.is_whitespace() || c == '>').next()?.into() }).map(|t: String| t.split_whitespace().collect::<Vec<_>>().join(" "));
    }
}
/// Solo las etiquetas que se conocen: `<carpeta>` en un texto se queda como está.
fn sin_html(t: &str) -> String {
    let mut enlaces: Vec<Option<String>> = vec![];
    let t = fuera_de_codigo(t, |t| {
        let (mut s, mut r) = (String::new(), t);
        while let Some(i) = r.find('<') {
            s += &r[..i];
            r = &r[i..];
            if r.starts_with("<!--") { match r.find("-->") { Some(k) => { r = &r[k + 3..]; continue; } None => break } }
            let cierra = r[1..].starts_with('/');
            let n: String = r[1 + cierra as usize..].chars().take_while(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
            let sigue = r[1 + cierra as usize + n.len()..].chars().next();
            let fin = r.find('>').filter(|_| matches!(sigue, Some('>' | '/' | ' ' | '\n' | '\t')));
            let (Some(k), false) = (fin, n.is_empty()) else { s.push('<'); r = &r[1..]; continue };
            let e = &r[..k + 1];
            let pone: String = match (n.as_str(), cierra) {
                ("br", _) => SALTO.into(),
                ("hr", _) => "\n\n---\n\n".into(),
                ("img", _) => atributo(e, "src").map_or(String::new(), |u| format!("![{}]({u})", atributo(e, "alt").unwrap_or_default().replace(['[', ']'], ""))),
                ("a", false) => { let u = atributo(e, "href"); let hay = u.is_some(); enlaces.push(u); if hay { "[".into() } else { String::new() } }
                ("a", true) => enlaces.pop().flatten().map_or(String::new(), |u| format!("]({u})")),
                ("b" | "strong", _) => "**".into(),
                ("i" | "em", _) => "*".into(),
                ("code" | "kbd" | "samp" | "tt", _) => "`".into(),
                ("summary", false) => "\n\n**".into(),
                ("summary", true) => "**\n\n".into(),
                ("h1" | "h2" | "h3" | "h4" | "h5" | "h6", false) => format!("\n\n{} ", "#".repeat(n[1..].parse().unwrap_or(3))),
                ("li", false) => "\n- ".into(),
                ("blockquote", false) => "\n\n> ".into(),
                ("td" | "th", true) => "  ".into(),
                ("tr", true) => SALTO.into(),
                ("p" | "div" | "details" | "table" | "ul" | "ol" | "center" | "section" | "picture" | "pre" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote", _) => "\n\n".into(),
                ("li" | "td" | "th" | "tr" | "thead" | "tbody" | "span" | "sub" | "sup" | "small" | "font" | "u" | "s" | "del" | "ins" | "mark" | "source" | "video" | "figure" | "figcaption" | "caption" | "colgroup" | "col", _) => String::new(),
                _ => { s.push('<'); r = &r[1..]; continue; }
            };
            // Un espacio antes de cerrar la negrita la dejaría abierta.
            if cierra && pone.starts_with("**") { s.truncate(s.trim_end().len()); }
            s += &pone;
            r = &r[k + 1..];
            if matches!(n.as_str(), "b" | "strong" | "summary" | "li" | "a" | "blockquote") && !cierra { r = r.trim_start(); }
        }
        s += r;
        for (a, b) in [("&nbsp;", " "), ("&middot;", "·"), ("&copy;", "©"), ("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#39;", "'"), ("&amp;", "&")] { if s.contains('&') { s = s.replace(a, b); } }
        s
    });
    t.replace("~~", "")
}
/// `_así_` y `__así__` valen lo mismo que con asteriscos.
fn rayas(t: &str) -> String {
    if !t.contains('_') { return t.into(); }
    fuera_de_codigo(t, |t| {
        let (mut s, mut r) = (String::new(), t);
        while let Some(i) = r.find('_') {
            s += &r[..i];
            r = &r[i..];
            let m = if r.starts_with("__") { "__" } else { "_" };
            let d = &r[m.len()..];
            let abre = s.chars().next_back().is_none_or(|c| c.is_whitespace() || matches!(c, '(' | '*' | '"' | '«')) && d.starts_with(|c: char| !c.is_whitespace() && c != '_');
            let k = d.find(m).filter(|k| abre && *k > 0 && !d[..*k].ends_with(' ') && !d[k + m.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'));
            match k { Some(k) => { let a = if m == "__" { "**" } else { "*" }; s += &format!("{a}{}{a}", &d[..k]); r = &d[k + m.len()..]; } None => { s += m; r = d; } }
        }
        s + r
    })
}
#[derive(PartialEq, Clone, Copy)]
enum Era { Nada, Parrafo, Lista, Cita, Otro }
fn juntar(t: &str) -> String {
    let mut v: Vec<String> = vec![];
    let (mut era, mut en_lista, mut caja) = (Era::Nada, false, false);
    let corte = |l: &str| l.ends_with("  ") || l.ends_with('\\');
    let mut cortada = false;
    for l in t.lines() {
        let u = l.trim();
        let sangra = l.len() - l.trim_start().len();
        if u.is_empty() { if caja || v.last().is_some_and(|l| !l.is_empty()) { v.push(String::new()); } if era != Era::Nada { cortada = false; } era = Era::Nada; continue; }
        // Código con cuatro espacios.
        let codigo = (l.starts_with("    ") || l.starts_with('\t')) && !en_lista && (caja || era == Era::Nada);
        if codigo { if !caja { v.push("```".into()); caja = true; } v.push(l.strip_prefix('\t').or_else(|| l.strip_prefix("    ")).unwrap_or(l).into()); era = Era::Nada; continue; }
        if std::mem::take(&mut caja) { while v.last().is_some_and(|l| l.is_empty()) { v.pop(); } v.push("```".into()); v.push(String::new()); }
        let num = u.bytes().take_while(u8::is_ascii_digit).count();
        let lista = ["- ", "* ", "+ "].iter().any(|m| u.starts_with(m)) || num > 0 && num < 4 && (u[num..].starts_with(". ") || u[num..].starts_with(") "));
        // Un título subrayado.
        if era == Era::Parrafo && (u.chars().all(|c| c == '=') || u.len() > 1 && u.chars().all(|c| c == '-')) { let p = v.last_mut().unwrap(); *p = format!("{} {p}", if u.starts_with('=') { "#" } else { "##" }); era = Era::Otro; continue; }
        let raya = u.len() >= 3 && ["-", "*", "_"].iter().any(|c| u.replace(' ', "").replace(c, "").is_empty());
        let titulo = u.starts_with('#') && u.trim_start_matches('#').starts_with(' ');
        let foto = u.starts_with("![") && u.ends_with(')');
        let mut l = l.to_string();
        if !u.starts_with('|') { l = rayas(&l); }
        let duro = corte(&l);
        if duro { l = l.trim_end().trim_end_matches('\\').into(); }
        let nueva = if raya || titulo || u.starts_with('|') || foto { Era::Otro } else if u.starts_with('>') { Era::Cita } else if lista { Era::Lista } else { Era::Parrafo };
        if nueva != Era::Parrafo || era == Era::Nada && sangra == 0 { en_lista = nueva == Era::Lista || en_lista && sangra >= 2; }
        let junta = !cortada && match nueva { Era::Parrafo => matches!(era, Era::Parrafo | Era::Lista | Era::Cita), Era::Cita => era == Era::Cita && u.trim_start_matches('>').trim_start().starts_with(|c: char| c.is_alphanumeric() || matches!(c, '*' | '`' | '[' | '(' | '«' | '"')), _ => false };
        if junta { let p = v.last_mut().unwrap(); p.push(' '); p.push_str(if nueva == Era::Cita { l.trim_start().trim_start_matches('>').trim() } else { l.trim() }); }
        else { v.push(l); }
        if !junta { era = nueva; }
        cortada = duro;
    }
    if caja { v.push("```".into()); }
    let mut s = String::new();
    for l in &v {
        // Un `<br>`, y las imágenes que van con otras: cada una en su renglón.
        for q in l.split(SALTO) { s += &fotos_aparte(q); s.push('\n'); }
    }
    s
}
fn fotos_aparte(l: &str) -> String {
    let u = l.trim();
    if !u.starts_with("![") || u.matches("![").count() < 2 { return if u.starts_with("![") { u.into() } else { l.into() }; }
    let solo_fotos = u.split("![").skip(1).all(|p| p.trim_end().ends_with(')'));
    if solo_fotos { u.split("![").skip(1).map(|p| format!("![{}", p.trim())).collect::<Vec<_>>().join("\n") } else { l.into() }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn p(t: &str) -> String { preparar(t).trim().to_string() }
    #[test]
    fn junta_los_parrafos() {
        assert_eq!(p("uno\ndos\n\ntres  \ncuatro"), "uno dos\n\ntres\ncuatro");
        assert_eq!(p("- uno\n  sigue\n- dos\n1. tres"), "- uno sigue\n- dos\n1. tres");
        assert_eq!(p("> uno\n> dos\n>\n> - tres"), "> uno dos\n>\n> - tres");
        assert_eq!(p("Hola\n====\ntexto\n\nOtro\n---"), "# Hola\ntexto\n\n## Otro");
        assert_eq!(p("| a | b |\n|---|---|\n| 1 | 2 |"), "| a | b |\n|---|---|\n| 1 | 2 |");
    }
    #[test]
    fn la_caja_dice_su_lenguaje() {
        for (t, q) in [("```ts\na\n```", "```ts\na\n```"), ("~~~~ js x\na\n~~~~", "```js x\na\n```"), ("---\na: 1\n---\n", "```yaml\na: 1\n```")] { assert!(preparar(t).starts_with(q), "{t}"); }
    }
    #[test]
    fn el_codigo_no_se_toca() {
        let t = "```html\n<b>no</b>\nsigue\n\n    _igual_\n```";
        assert_eq!(p(t), t);
        assert_eq!(p("a\n\n    let x = 1;\n\n    let y = _z_;\n\nb"), "a\n\n```\nlet x = 1;\n\nlet y = _z_;\n```\n\nb");
        assert_eq!(p("usa `<b>` y `a_b_c`"), "usa `<b>` y `a_b_c`");
        // Una caja con otra adentro.
        assert_eq!(p("````\n```\nx\n```\n````"), "```\n\u{200b}```\nx\n\u{200b}```\n```");
        assert_eq!(p("---\ntitulo: x\n---\n\nHola"), "```yaml\ntitulo: x\n```\n\nHola");
    }
    #[test]
    fn entiende_el_html_de_un_readme() {
        assert_eq!(p("<p align=\"center\">\n  <img src=\"a.png\" width=\"49%\" alt=\"Uno\">\n  <img src=\"b.png\" alt=\"Dos\">\n</p>"), "![Uno](a.png)\n![Dos](b.png)");
        assert_eq!(p("<a href=\"https://x.com\"><img src=\"i.svg\" alt=\"Versión\"></a>"), "[Versión](https://x.com)");
        assert_eq!(p("[![CI](https://x/i.svg)](https://x/ci)"), "[CI](https://x/ci)");
        assert_eq!(p("<details>\n<summary><b>Más</b></summary>\n\nAlgo<br>más\n</details>").replace("****", "**"), "**Más**\n\nAlgo\nmás");
        assert_eq!(p("Pulsa <kbd>Ctrl</kbd>&nbsp;<!-- nota --> ya"), "Pulsa `Ctrl`   ya".replace("   ", "  "));
        assert_eq!(p("cd <carpeta> y Vec<T> y 1 < 2"), "cd <carpeta> y Vec<T> y 1 < 2");
    }
    #[test]
    fn enlaces_y_rayas() {
        assert_eq!(p("Ve [aquí][x] o [Y][] y [z]\n\n[x]: https://a.com \"t\"\n[y]: b.md"), "Ve [aquí](https://a.com) o [Y](b.md) y [z]");
        assert_eq!(p("__uno__ y _dos_, no a_b_c"), "**uno** y *dos*, no a_b_c");
        assert_eq!(llano("¿Qué es `esto`?"), "qué-es-esto");
    }
    #[test]
    fn solo_lo_de_al_lado() {
        let d = std::env::temp_dir();
        for r in ["/etc/passwd", "\\\\equipo\\x", "//equipo/x", "file:///etc/passwd", "C:\\x", "~/x", "", "#a", "no-existe-nada.md"] { assert_eq!(junto(&d, r), None, "{r}"); }
        assert_eq!(junto(&d, "./"), Some(d.clone()));
    }
    #[test]
    fn lo_raro_no_lo_rompe() {
        for t in ["", "```", "<", "<a", "<a href=", "[", "[![", "[![a](", "`", "``a`", "_", "__", "~~~\nx", "<img src='ñ", "---\n", "&amp;lt;", "ñ<b>ñ</b>ñ_ñ_", "|", ">", "- ", "</a>", "[a][", "\u{2}"] { preparar(t); }
    }
}
