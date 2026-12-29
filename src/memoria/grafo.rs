//! El grafo de la memoria: un punto por nota y una línea por enlace. Se acomoda solo una vez y luego se queda quieto.
use super::nota::corta;
use super::vista::{Toque, color};
use super::{Clase, Nota};
use crate::app::{Accion, Rect, dentro};
use crate::interfaz::Grafico;
use crate::lienzo::{Lienzo, mezclar};
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

struct Punto { /** La ruta de la nota. Si aún no existe, su nombre tras un «?». */ clave: String, titulo: String, clase: Option<Clase>, x: f32, y: f32, vx: f32, vy: f32, grado: usize }
#[derive(Default)]
pub struct Mapa {
    puntos: Vec<Punto>,
    lazos: Vec<(usize, usize)>,
    huella: u64,
    /// Cuánto se mueve todavía. En cero está quieto y no gasta nada.
    calor: f32,
    /// Lo que se mira: dónde y con cuánto aumento. Sin tocarlo, se ve todo.
    camara: Option<(f32, f32, f32)>,
    /// La de la última vez que se dibujó, el centro de la zona y la escala.
    vista: ((f32, f32, f32), (f32, f32), f32),
    toma: Option<Toma>,
    paso: Option<Instant>,
}
/// Lo que se arrastra: un punto, o el fondo.
struct Toma { punto: Option<usize>, raton: (f32, f32) }
const CUADRO: Duration = Duration::from_millis(25);
/// Por encima de esto, acomodarlo en vivo se notaría: solo se mueve el punto que se arrastra.
const MUCHAS: usize = 1200;
/// Cuántas notas que aún no existen se dibujan.
const FALTAN: usize = 300;

impl Mapa {
    /// Pone al día los puntos. Los que ya estaban se quedan en su sitio.
    pub fn poner(&mut self, notas: &[Nota], lazos: &[(usize, Result<usize, String>)]) {
        let antes: HashMap<String, (f32, f32)> = self.puntos.drain(..).map(|p| (p.clave, (p.x, p.y))).collect();
        let nuevo = |clave: String, titulo: &str, clase| Punto { clave, titulo: titulo.into(), clase, x: f32::NAN, y: 0.0, vx: 0.0, vy: 0.0, grado: 0 };
        let mut v: Vec<Punto> = notas.iter().map(|n| nuevo(n.ruta.clone(), &n.titulo, Some(n.clase))).collect();
        let mut faltan: HashMap<String, usize> = HashMap::new();
        let mut hay = HashSet::new();
        self.lazos.clear();
        for (a, b) in lazos {
            if matches!(b, Err(d) if faltan.len() >= FALTAN && !faltan.contains_key(&d.to_lowercase())) { continue; }
            let b = match b { Ok(b) => *b, Err(d) => *faltan.entry(d.to_lowercase()).or_insert_with(|| { v.push(nuevo(format!("?{d}"), d.rsplit('/').next().unwrap_or(d), None)); v.len() - 1 }) };
            // Si se enlazan las dos, basta una línea.
            if hay.insert((*a.min(&b), *a.max(&b))) { self.lazos.push((*a, b)); v[*a].grado += 1; v[b].grado += 1; }
        }
        for p in &mut v { if let Some(q) = antes.get(&p.clave) { (p.x, p.y) = *q; } }
        // Lo nuevo aparece junto a algo que enlaza; al empezar, en espiral.
        for i in 0..v.len() {
            if !v[i].x.is_nan() { continue; }
            let k = i as f32;
            let c = self.lazos.iter().filter_map(|&(a, b)| if a == i { Some(b) } else if b == i { Some(a) } else { None }).find(|&o| !antes.is_empty() && !v[o].x.is_nan()).map(|o| (v[o].x, v[o].y));
            let r = if c.is_some() { 40.0 } else { 30.0 * k.sqrt() };
            let c = c.unwrap_or_default();
            (v[i].x, v[i].y) = (c.0 + (k * 2.4).cos() * r, c.1 + (k * 2.4).sin() * r);
        }
        let mut h = std::hash::DefaultHasher::new();
        let mut l: Vec<_> = self.lazos.iter().map(|&(a, b)| (&v[a].clave, &v[b].clave)).collect();
        let mut c: Vec<_> = v.iter().map(|p| &p.clave).collect();
        l.sort(); c.sort();
        (l, c).hash(&mut h);
        self.puntos = v;
        self.toma = None;
        if self.huella == h.finish() { return; }
        self.huella = h.finish();
        // Ya colocado antes de verse: no hay animación al abrir.
        let n = self.puntos.len().max(1);
        self.calor = if antes.is_empty() { 1.0 } else { 0.3 };
        for _ in 0..(40_000_000 / (n * n)).clamp(6, if antes.is_empty() { 900 } else { 300 }) { self.acomodar(0.994); }
        self.calor = 0.0;
    }
    /// Los puntos se apartan entre sí, los enlaces los acercan y todo tiende al centro.
    fn acomodar(&mut self, enfria: f32) {
        self.calor *= enfria;
        let (c, v) = (self.calor, &mut self.puntos);
        for i in 0..v.len() {
            let (a, b) = v.split_at_mut(i + 1);
            let a = &mut a[i];
            for b in b {
                let (dx, dy) = (a.x - b.x, a.y - b.y);
                let (dx, dy) = (if dx == 0.0 { 0.1 } else { dx }, if dy == 0.0 { 0.1 } else { dy });
                let d2 = dx * dx + dy * dy;
                let f = 5400.0 / (d2 + 200.0) * c / d2.sqrt();
                a.vx += dx * f; a.vy += dy * f; b.vx -= dx * f; b.vy -= dy * f;
            }
            a.vx -= a.x * 0.010 * c;
            a.vy -= a.y * 0.019 * c;
        }
        for &(i, j) in &self.lazos {
            let (dx, dy) = (v[j].x - v[i].x, v[j].y - v[i].y);
            let d = dx.hypot(dy).max(1.0);
            let f = (d - 70.0) * 0.07 * c / d;
            v[i].vx += dx * f; v[i].vy += dy * f; v[j].vx -= dx * f; v[j].vy -= dy * f;
        }
        let fijo = self.toma.as_ref().and_then(|t| t.punto);
        for (i, p) in v.iter_mut().enumerate() {
            if fijo != Some(i) { p.x += p.vx.clamp(-200.0, 200.0); p.y += p.vy.clamp(-200.0, 200.0); }
            p.vx *= 0.6;
            p.vy *= 0.6;
        }
    }
    #[cfg(test)]
    pub fn cuantos(&self) -> usize { self.puntos.len() }
    /// Cuándo toca el siguiente cuadro. Quieto, nunca.
    pub fn vence(&self) -> Option<Instant> { self.paso }
    pub fn animar(&mut self) {
        for _ in 0..if self.puntos.len() < 400 { 2 } else { 1 } { self.acomodar(0.98); }
        if self.calor > 0.02 { self.paso = Some(Instant::now() + CUADRO); } else { (self.calor, self.paso) = (0.0, None); }
    }
    fn calentar(&mut self, c: f32) { if self.puntos.len() <= MUCHAS { self.calor = self.calor.max(c); self.paso.get_or_insert_with(Instant::now); } }

    // ── Con el ratón ─────────────────────────────────────────────────────────────
    /// Dos clics en el fondo vuelven a mostrarlo todo.
    pub fn tomar(&mut self, punto: Option<usize>, raton: (f32, f32), doble: bool) {
        if punto.is_none() && doble { self.camara = None; return; }
        self.toma = Some(Toma { punto: punto.filter(|i| *i < self.puntos.len()), raton });
    }
    pub fn mover(&mut self, x: f32, y: f32) {
        let Some(t) = &mut self.toma else { return };
        let ((cx, cy, z), centro, s) = self.vista;
        let e = z * s;
        let (dx, dy) = ((x - t.raton.0) / e, (y - t.raton.1) / e);
        t.raton = (x, y);
        match t.punto {
            Some(i) => { let p = &mut self.puntos[i]; (p.x, p.y) = ((x - centro.0) / e - cx, (y - centro.1) / e - cy); self.camara = Some((cx, cy, z)); self.calentar(0.35); }
            None => { self.camara = Some((cx + dx, cy + dy, z)); self.vista.0 = (cx + dx, cy + dy, z); }
        }
    }
    /// Suelta lo que se arrastraba. Si fue solo un clic, devuelve la ruta de la nota, o el nombre de la que falta.
    pub fn soltar(&mut self, clic: bool) -> Option<Result<String, String>> {
        let p = &self.puntos[self.toma.take()?.punto?];
        clic.then(|| match p.clave.strip_prefix('?') { Some(d) if p.clase.is_none() => Err(d.into()), _ => Ok(p.clave.clone()) })
    }
    /// Acerca o aleja, dejando quieto lo que está bajo el ratón.
    pub fn acercar(&mut self, f: f32, x: f32, y: f32) {
        let ((cx, cy, z), c, s) = self.vista;
        let n = (z * f).clamp(z.min(0.3), 4.0);
        let k = (1.0 / n - 1.0 / z) / s;
        self.vista.0 = (cx + (x - c.0) * k, cy + (y - c.1) * k, n);
        self.camara = Some(self.vista.0);
    }

    // ── Dibujo ───────────────────────────────────────────────────────────────────
    /// `sobre` es la nota que se señala fuera del grafo; `hay`, las que coinciden con lo que se busca; `tono`, el color que la persona le puso a una ruta.
    pub fn pintar(&mut self, l: &mut Lienzo, g: &mut Grafico, r: Rect, abierta: Option<usize>, sobre: Option<usize>, hay: Option<&HashSet<usize>>, tono: &dyn Fn(&str) -> Option<u32>) {
        let (t, s, v) = (g.t, g.s, &self.puntos);
        if v.is_empty() || r.2 <= 0 || r.3 <= 0 { return; }
        let corte = l.recortar(r.0, r.1, r.2, r.3);
        let centro = (r.0 as f32 + r.2 as f32 / 2.0, r.1 as f32 + r.3 as f32 / 2.0);
        let cam = self.camara.unwrap_or_else(|| {
            let (a, b) = v.iter().fold(((f32::MAX, f32::MAX), (f32::MIN, f32::MIN)), |(a, b), p| ((a.0.min(p.x), a.1.min(p.y)), (b.0.max(p.x), b.1.max(p.y))));
            let z = (r.2 as f32 / s / (b.0 - a.0 + 150.0)).min(r.3 as f32 / s / (b.1 - a.1 + 110.0)).min(1.7);
            (-(a.0 + b.0) / 2.0, -(a.1 + b.1) / 2.0, z)
        });
        self.vista = (cam, centro, s);
        let z = cam.2;
        let veo = |p: &Punto| ((p.x + cam.0) * z * s + centro.0, (p.y + cam.1) * z * s + centro.1);
        let radio = |p: &Punto| (3.2 + (p.grado as f32).sqrt() * 1.7) * z.sqrt() * s;
        let a_la_vista = |(x, y): (f32, f32), m: f32| x > r.0 as f32 - m && x < (r.0 + r.2) as f32 + m && y > r.1 as f32 - m && y < (r.1 + r.3) as f32 + m;
        // Primero qué se toca: el último de la lista gana, igual que al hacer clic.
        g.zona(r, Accion::Memoria(Toque::Mapa(None)));
        let mut encima = None;
        for (i, p) in v.iter().enumerate() {
            let (q, m) = (veo(p), radio(p) + 5.0 * s);
            if !a_la_vista(q, m) { continue; }
            let (x0, y0) = (((q.0 - m) as i32).max(r.0), ((q.1 - m) as i32).max(r.1));
            let c = (x0, y0, ((q.0 + m) as i32).min(r.0 + r.2) - x0, ((q.1 + m) as i32).min(r.1 + r.3) - y0);
            if c.2 > 0 && c.3 > 0 && g.zona(c, Accion::Memoria(Toque::Mapa(Some(i)))) { encima = Some(i); }
        }
        if !dentro(r, g.raton.0, g.raton.1) { encima = None; }
        let sobre = match &self.toma { Some(t) => t.punto, None => encima.or(sobre) };
        let mut cerca: HashSet<usize> = sobre.into_iter().collect();
        if let Some(q) = sobre { for &(a, b) in &self.lazos { if a == q { cerca.insert(b); } if b == q { cerca.insert(a); } } }
        let vivo = |i: usize| (sobre.is_none() || cerca.contains(&i)) && hay.is_none_or(|h| h.contains(&i));
        for luz in [false, true] { for &(a, b) in &self.lazos {
            let on = sobre.is_some_and(|q| q == a || q == b);
            if on != luz { continue; }
            let (p, q) = (veo(&v[a]), veo(&v[b]));
            linea(l, p, q, mezclar(t.fondo, t.texto, if on { 165 } else { 58 }), if sobre.is_some() && !on || hay.is_some_and(|h| !h.contains(&a) || !h.contains(&b)) { 90 } else { 255 });
        } }
        for (i, p) in v.iter().enumerate() {
            let (q, r) = (veo(p), radio(p));
            if !a_la_vista(q, r + 6.0 * s) { continue; }
            // El de una nota que todavía no existe va tenue.
            let c = p.clase.map_or(mezclar(t.fondo, t.texto, 70), |c| tono(&p.clave).unwrap_or(color(&t, c)));
            l.circulo(q.0, q.1, r, if vivo(i) { c } else { mezclar(t.fondo, c, 46) });
            if abierta == Some(i) { anillo(l, q, r + 3.5 * s, 1.5 * s, t.texto); }
        }
        // Los nombres: primero el señalado y el abierto, luego los más enlazados. Uno que choca no se escribe.
        let mut orden: Vec<usize> = (0..v.len()).filter(|&i| (z >= 1.15 || v[i].grado >= 4 || abierta == Some(i) || cerca.contains(&i)) && a_la_vista(veo(&v[i]), 60.0 * s)).collect();
        orden.sort_by_key(|&i| (sobre != Some(i), abierta != Some(i), !cerca.contains(&i), std::cmp::Reverse(v[i].grado)));
        let mut cajas: Vec<[f32; 4]> = vec![];
        for i in orden {
            let (p, q) = (&v[i], veo(&v[i]));
            let n = corta(&p.titulo, 30);
            let (w, y) = (g.ancho(&n, 12.0) / 2.0 + 4.0 * s, q.1 + radio(p) + if abierta == Some(i) { 19.0 } else { 15.0 } * s);
            // Cerca del borde se corre hacia adentro, para leerlo entero.
            let (iz, de) = (r.0 as f32 + w, (r.0 + r.2) as f32 - w);
            let x = if iz < de { q.0.clamp(iz, de) } else { q.0 };
            let k = [x - w, y - 11.0 * s, x + w, y + 4.0 * s];
            let fijo = sobre == Some(i) || abierta == Some(i);
            if cajas.iter().any(|b| k[0] < b[2] && k[2] > b[0] && k[1] < b[3] && k[3] > b[1]) { continue; }
            if !fijo && v.iter().enumerate().any(|(j, m)| { let (c, r) = (veo(m), radio(m)); j != i && c.0 + r > k[0] && c.0 - r < k[2] && c.1 + r > k[1] && c.1 - r < k[3] }) { continue; }
            cajas.push(k);
            let c = if fijo { t.texto } else { mezclar(t.fondo, t.texto, 165) };
            g.txt(l, &n, x - w + 4.0 * s, y, 12.0, if vivo(i) { c } else { mezclar(t.fondo, c, 46) });
            if cajas.len() >= 150 { break; }
        }
        l.clip = corte;
    }
}
/// Una línea de un píxel, con los bordes suavizados.
fn linea(l: &mut Lienzo, a: (f32, f32), b: (f32, f32), c: u32, alfa: u32) {
    let alta = (b.1 - a.1).abs() > (b.0 - a.0).abs();
    // Se recorre por el lado más largo, y solo lo que se ve.
    let g = |p: (f32, f32)| if alta { (p.1 - 0.5, p.0 - 0.5) } else { (p.0 - 0.5, p.1 - 0.5) };
    let (a, b) = (g(a), g(b));
    let (a, b) = if a.0 > b.0 { (b, a) } else { (a, b) };
    let k = if b.0 - a.0 < 0.01 { return } else { (b.1 - a.1) / (b.0 - a.0) };
    let (d, h) = if alta { (l.clip.1, l.clip.3) } else { (l.clip.0, l.clip.2) };
    for i in (a.0.round() as i32).max(d)..=(b.0.round() as i32).min(h - 1) {
        let o = a.1 + (i as f32 - a.0) * k;
        let (j, f) = (o.floor() as i32, o - o.floor());
        for (j, f) in [(j, 1.0 - f), (j + 1, f)] { let (x, y) = if alta { (j, i) } else { (i, j) }; l.pixel(x, y, c, (f * alfa as f32) as u32); }
    }
}
fn anillo(l: &mut Lienzo, (cx, cy): (f32, f32), r: f32, grueso: f32, c: u32) {
    let m = r + grueso;
    for y in (cy - m) as i32..=(cy + m) as i32 { for x in (cx - m) as i32..=(cx + m) as i32 {
        let d = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
        let f = (grueso / 2.0 + 0.5 - (d - r).abs()).clamp(0.0, 1.0);
        if f > 0.0 { l.pixel(x, y, c, (f * 255.0) as u32); }
    } }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn nota(r: &str, t: &str) -> Nota { Nota::de(r, t, 0) }
    #[test]
    fn se_acomoda_y_se_queda_quieto() {
        let v = [nota("Persona/a.md", "[[b]] [[c]]"), nota("Persona/b.md", "[[a]]"), nota("Skills/d.md", "")];
        let lazos = vec![(0, Ok(1)), (0, Err("c".into())), (1, Ok(0))];
        let mut m = Mapa::default();
        m.poner(&v, &lazos);
        // La que falta también es un punto, y dos que se enlazan llevan una sola línea.
        assert_eq!((m.puntos.len(), m.lazos.len(), m.vence()), (4, 2, None));
        for (i, a) in m.puntos.iter().enumerate() { for b in &m.puntos[..i] { assert!((a.x - b.x).hypot(a.y - b.y) > 30.0); } }
        // Sin cambios, nada se mueve; con una nota más, las otras siguen cerca de donde estaban.
        let antes: Vec<_> = m.puntos.iter().map(|p| (p.x, p.y)).collect();
        m.poner(&v, &lazos);
        assert_eq!(antes, m.puntos.iter().map(|p| (p.x, p.y)).collect::<Vec<_>>());
        // Se arrastra uno, los demás lo siguen y todo vuelve a parar.
        m.vista = ((0.0, 0.0, 1.0), (0.0, 0.0), 1.0);
        m.tomar(Some(0), (0.0, 0.0), false);
        assert_eq!(m.vence(), None);
        m.mover(300.0, 0.0);
        let mut n = 0;
        while m.vence().is_some() { m.animar(); n += 1; assert!(n < 200); }
        assert_eq!((m.puntos[0].x, m.puntos[0].y), (300.0, 0.0));
        assert!((m.puntos[1].x, m.puntos[1].y) != antes[1]);
        assert_eq!(m.soltar(false), None);
        // Un clic abre la nota, o dice cuál falta.
        m.tomar(Some(1), (0.0, 0.0), false);
        assert_eq!(m.soltar(true), Some(Ok("Persona/b.md".into())));
        m.tomar(Some(3), (0.0, 0.0), false);
        assert_eq!(m.soltar(true), Some(Err("c".into())));
        assert_eq!(m.soltar(true), None);
        // Si la carpeta cambia a mitad de un arrastre, no se queda agarrado a otro punto.
        m.tomar(Some(3), (0.0, 0.0), false);
        m.poner(&v[..1], &[]);
        m.mover(9.0, 9.0);
        assert_eq!((m.soltar(true), m.puntos.len()), (None, 1));
        m.poner(&[], &[]);
        assert!(m.puntos.is_empty());
    }
    #[test]
    fn acercar_deja_quieto_lo_que_se_mira() {
        let mut m = Mapa::default();
        m.vista = ((5.0, -3.0, 1.0), (100.0, 80.0), 2.0);
        let mundo = |m: &Mapa| { let ((cx, cy, z), c, s) = m.vista; ((130.0 - c.0) / z / s - cx, (50.0 - c.1) / z / s - cy) };
        let a = mundo(&m);
        m.acercar(1.5, 130.0, 50.0);
        let b = mundo(&m);
        assert!((a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01);
        for _ in 0..99 { m.acercar(1.5, 0.0, 0.0); }
        assert_eq!(m.vista.0.2, 4.0);
    }
    #[test]
    fn muchas_no_lo_traban() {
        let v: Vec<Nota> = (0..900).map(|i| nota(&format!("Persona/n{i}.md"), "")).collect();
        let lazos: Vec<_> = (1..900).map(|i| (i, Ok(i / 7))).collect();
        let mut m = Mapa::default();
        m.poner(&v, &lazos);
        assert!(m.puntos.iter().all(|p| p.x.is_finite() && p.y.is_finite()));
    }
}
