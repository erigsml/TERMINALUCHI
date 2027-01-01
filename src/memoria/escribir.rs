//! La nota se escribe ahí mismo, viendo su formato mientras tanto. Se guarda sola y nunca pisa lo que cambió otro.
use super::gestion::{Falla, nombre};
use super::nota::{self, una_linea};
use super::{Almacen, vista::LEER};
use crate::app::{Accion, Rect};
use crate::charla::campo::Campo;
use crate::charla::texto::{Estilo, LETRA, Tono};
use crate::fuentes::{MONO, UI, UI_B};
use crate::interfaz::Grafico;
use crate::lienzo::{Lienzo, mezclar};
use std::time::{Duration, Instant};
use winit::keyboard::{Key, NamedKey};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Parte { Titulo, Resumen, Cuerpo }
use Parte::*;
/// Lo que se espera sin teclear antes de guardar.
const PAUSA: Duration = Duration::from_millis(900);
/// Una nota más grande ya no se podría volver a leer.
const CABE: usize = 200_000;

/// Un campo ya repartido en renglones, y dónde se dibujó.
#[derive(Default)]
struct Hoja { tintas: Vec<(usize, Estilo)>, /** Dónde empieza y cuánto mide cada renglón. */ filas: Vec<(i32, i32)>, h: i32, en: (i32, i32) }
pub struct Escrito {
    /// Sin ella, todavía no se creó.
    pub ruta: Option<String>,
    pub carpeta: String,
    /// La que se veía antes de empezar una nueva.
    pub antes: Option<String>,
    version: String,
    campos: [Campo; 3],
    /// Lo que hay guardado de cada campo.
    dice: [String; 3],
    hojas: [Hoja; 3],
    medido: Option<(i32, i32, f32)>,
    pub foco: Parte,
    /// Cuándo toca guardar.
    pub guarda: Option<Instant>,
    /// Otro cambió la nota: hay que elegir con cuál quedarse.
    pub choque: bool,
    pub falla: Option<String>,
    /// El cursor se movió: que quede a la vista.
    ver: bool,
}
/// Lo que pide una tecla.
#[derive(Debug, PartialEq)]
pub enum Pide { Nada, Copiar(String), Leer, /** No era para el editor. */ Otro }

impl Escrito {
    fn con(ruta: Option<String>, carpeta: String, dice: [String; 3], foco: Parte) -> Self {
        let campos = dice.clone().map(|t| { let mut c = Campo::default(); (c.cur, c.ancla, c.t) = (t.len(), t.len(), t); c });
        Escrito { ruta, carpeta, antes: None, version: String::new(), campos, dice, hojas: Default::default(), medido: None, foco, guarda: None, choque: false, falla: None, ver: true }
    }
    pub fn nuevo(carpeta: String, titulo: String) -> Self {
        let foco = if titulo.is_empty() { Titulo } else { Cuerpo };
        let mut q = Self::con(None, carpeta, [titulo, String::new(), String::new()], foco);
        q.dice[0].clear();
        q
    }
    pub fn abrir(a: &Almacen, r: &str) -> Result<Self, String> {
        let crudo = a.crudo(r)?.0;
        let mut q = Self::con(Some(r.into()), super::gestion::madre(r).into(), partes(r, &crudo), Cuerpo);
        q.version = nota::version(&crudo);
        Ok(q)
    }
    fn campo(&mut self) -> &mut Campo { &mut self.campos[self.foco as usize] }
    /// Hay texto sin guardar. El título va aparte: es el nombre del archivo.
    pub fn sucio(&self) -> bool { self.campos[1].t != self.dice[1] || self.campos[2].t != self.dice[2] }
    fn vacio(&self) -> bool { self.campos.iter().all(|c| c.t.trim().is_empty()) }
    /// Cambió algo: se vuelve a medir y se guarda en un rato.
    fn cambio(&mut self) { (self.medido, self.ver) = (None, true); if !self.choque { self.guarda = Some(Instant::now() + PAUSA); } }
    pub fn poner_cursor(&mut self, p: Parte, i: usize) { self.ir(p); self.campo().poner_cursor(i, false); }
    fn ir(&mut self, p: Parte) { if self.foco != p { self.foco = p; self.cambio(); } }

    /// Lo que hay en el disco, si no se ha escrito nada encima.
    fn poner(&mut self, r: &str, crudo: &str) {
        let v = partes(r, crudo);
        for (c, t) in self.campos.iter_mut().zip(&v) { if c.t != *t { let i = c.cur; c.poner(t.clone()); c.poner_cursor(i, false); } }
        (self.dice, self.version, self.medido) = (v, nota::version(crudo), None);
    }
    /// Mira si alguien cambió la nota. `false`: ya no está, y aquí no había nada nuevo.
    pub fn repasar(&mut self, a: &Almacen) -> bool {
        let Some(r) = self.ruta.clone() else { return true };
        match a.crudo(&r) {
            Ok((c, _)) => {
                if nota::version(&c) == self.version { return true; }
                if self.sucio() { (self.choque, self.guarda) = (true, None); }
                else { let t = std::mem::take(&mut self.campos[0]); let otro = t.t != self.dice[0]; self.poner(&r, &c); if otro { self.campos[0] = t; } }
                true
            }
            // Se borró mientras se escribía: al guardar vuelve a crearse.
            Err(_) if self.sucio() && !a.dentro(&r).is_ok_and(|p| p.exists()) => { self.ruta = None; self.cambio(); true }
            Err(_) => self.sucio(),
        }
    }
    /// Guarda lo que falte. Con `todo`, también el título aunque se esté escribiendo. Devuelve la ruta de antes si cambió, y en cuántas notas no se corrigió el enlace.
    pub fn guardar(&mut self, a: &Almacen, todo: bool) -> Result<Option<(String, usize)>, Falla> {
        self.guarda = None;
        if self.choque { return Err(Falla::Cambio); }
        self.falla = None;
        let titulo = todo || self.foco != Titulo;
        let [t, r, c] = [0, 1, 2].map(|i| self.campos[i].t.clone());
        let Some(ruta) = self.ruta.clone() else {
            if self.vacio() || !titulo { return Ok(None); }
            let n = a.nueva(&self.carpeta, &t, &r, &c).map_err(Falla::Otra)?;
            self.version = nota::version(&a.crudo(&n).map_err(Falla::Otra)?.0);
            self.dice = [titulo_de(&n), r, c];
            if self.campos[0].t != self.dice[0] { self.campos[0].poner(self.dice[0].clone()); self.medido = None; }
            self.ruta = Some(n);
            return Ok(Some((String::new(), 0)));
        };
        if self.sucio() {
            match a.reescribir(&ruta, &self.version, &r, &c) {
                Ok(v) => { self.version = v; self.dice[1] = r; self.dice[2] = c; }
                Err(Falla::NoEsta) => { self.ruta = None; return self.guardar(a, true); }
                Err(e) => { self.choque = e == Falla::Cambio; return Err(e); }
            }
        }
        if !titulo || t == self.dice[0] { return Ok(None); }
        if t.trim().is_empty() { self.campos[0].poner(self.dice[0].clone()); self.medido = None; return Ok(None); }
        match a.renombrar(&ruta, &t) {
            Ok((n, mal)) => {
                // Pudo enlazarse a sí misma: su texto también cambió.
                if let Ok((c, _)) = a.crudo(&n) { self.poner(&n, &c); }
                self.ruta = Some(n);
                Ok(Some((ruta, mal)))
            }
            Err(e) => { self.falla = Some(e); Ok(None) }
        }
    }
    /// Lo que se hace si otro cambió la nota: quedarse con lo escrito aquí o con lo suyo.
    pub fn elegir(&mut self, a: &Almacen, mio: bool) -> Result<(), String> {
        let Some(r) = self.ruta.clone() else { return Ok(()) };
        let c = a.crudo(&r)?.0;
        self.choque = false;
        if mio { self.version = nota::version(&c); self.cambio(); } else { self.poner(&r, &c); }
        Ok(())
    }
    /// Lo escrito aquí, en una nota aparte. Devuelve su ruta.
    pub fn aparte(&self, a: &Almacen) -> Result<String, String> { a.nueva(&self.carpeta, &format!("{} (lo mío)", self.dice[0]), &self.campos[1].t, &self.campos[2].t) }
    /// Para el último recurso: todo lo escrito, como un archivo.
    pub fn crudo(&self) -> Option<String> { (!self.vacio() && (self.ruta.is_none() || self.sucio())).then(|| format!("# {}\n\n{}\n\n{}\n", self.campos[0].t, self.campos[1].t, self.campos[2].t)) }

    // ── Teclado y ratón ──────────────────────────────────────────────────────────
    pub fn teclear(&mut self, k: &Key, texto: Option<&str>, (ct, sh, al): (bool, bool, bool), pega: Option<String>) -> Pide {
        use NamedKey::*;
        let foco = self.foco;
        if let Some(t) = pega { self.insertar(&t); return Pide::Nada; }
        if let Key::Named(n) = k {
            let c = self.campo();
            let fila = c.donde(c.cur).0;
            match n {
                Escape => return Pide::Leer,
                Tab if sh => { self.ir(if foco == Cuerpo { Resumen } else { Titulo }); return Pide::Nada; }
                Tab if foco != Cuerpo => { self.ir(if foco == Titulo { Resumen } else { Cuerpo }); return Pide::Nada; }
                Tab => { self.insertar("\t"); return Pide::Nada; }
                Enter if foco != Cuerpo => { self.poner_cursor(Cuerpo, 0); return Pide::Nada; }
                // Las flechas pasan de un campo al siguiente.
                ArrowDown if foco != Cuerpo && !sh && fila + 1 >= c.filas.len() => { self.poner_cursor(if foco == Titulo { Resumen } else { Cuerpo }, 0); return Pide::Nada; }
                ArrowUp if foco != Titulo && !sh && fila == 0 => { self.poner_cursor(if foco == Cuerpo { Resumen } else { Titulo }, usize::MAX); return Pide::Nada; }
                PageUp | PageDown => { let k = Key::Named(if *n == PageUp { ArrowUp } else { ArrowDown }); for _ in 0..12 { c.tecla(&k, None, false, sh, false); } self.ver = true; return Pide::Nada; }
                _ => {}
            }
        }
        if ct && !al && let Key::Character(q) = k {
            match q.to_lowercase().as_str() {
                "c" => return self.campo().seleccion().map_or(Pide::Nada, |s| Pide::Copiar(s.into())),
                "x" => { let Some(s) = self.campo().seleccion().map(String::from) else { return Pide::Nada }; self.campo().borrar(); self.cambio(); return Pide::Copiar(s); }
                "s" => { self.guarda = Some(Instant::now()); return Pide::Nada; }
                _ => {}
            }
        }
        // Lo que no cabe no entra; borrar sí se puede.
        let escribe = texto.is_some() && !ct && !matches!(k, Key::Named(Backspace | Delete));
        if escribe && self.lleno(1) { return Pide::Nada; }
        let antes = self.campo().t.len();
        let c = self.campo();
        let sirve = c.tecla(k, texto, ct, sh, al);
        if !sirve { return if ct || al { Pide::Otro } else { Pide::Nada }; }
        if antes != c.t.len() || escribe || ct && matches!(k, Key::Character(_)) { self.cambio(); } else { self.ver = true; }
        Pide::Nada
    }
    fn lleno(&mut self, mas: usize) -> bool { let si = self.campo().t.len() + mas > CABE; if si { self.falla = Some("La nota llegó a su tope: lo que falta va en otra".into()); } si }
    pub fn insertar(&mut self, t: &str) {
        if self.lleno(t.len()) { return; }
        let t = if self.foco == Cuerpo { t.to_string() } else { t.replace(['\r', '\n'], " ") };
        self.campo().insertar(&t);
        self.cambio();
    }
    pub fn seleccion(&mut self) -> Option<String> { self.campo().seleccion().map(String::from) }
    pub fn todo(&mut self) { let c = self.campo(); (c.ancla, c.cur) = (0, c.t.len()); }
    /// La letra que está ahí, en el campo donde se escribe.
    fn letra_en(&self, x: f32, y: f32) -> usize {
        let h = &self.hojas[self.foco as usize];
        let y = y as i32 - h.en.1;
        self.campos[self.foco as usize].en(h.filas.partition_point(|f| f.0 + f.1 <= y), x - h.en.0 as f32)
    }
    pub fn pulsar(&mut self, p: Parte, x: f32, y: f32, veces: u8, sh: bool) {
        let sh = sh && self.foco == p;
        self.ir(p);
        let i = self.letra_en(x, y);
        let c = self.campo();
        c.poner_cursor(i, sh);
        match veces {
            2 => c.elegir_palabra(),
            3 => { c.ancla = c.t[..i].rfind('\n').map_or(0, |k| k + 1); c.cur = c.t[i..].find('\n').map_or(c.t.len(), |k| i + k); }
            _ => {}
        }
    }
    /// La nota del enlace donde está el cursor.
    pub fn enlace(&self) -> Option<String> {
        let c = &self.campos[self.foco as usize];
        let (a, b) = c.t.split_at(c.cur);
        let d = format!("{}{}", &a[a.rfind("[[")? + 2..], &b[..b.find("]]")?]);
        (!d.contains(['\n', '[', ']'])).then(|| nota::enlaces(&format!("[[{d}]]")).into_iter().next()).flatten()
    }
    pub fn arrastrar(&mut self, x: f32, y: f32) { let i = self.letra_en(x, y); self.campo().poner_cursor(i, true); self.ver = true; }

    // ── Dibujo ───────────────────────────────────────────────────────────────────
    fn medir(&mut self, g: &mut Grafico, titulo: i32, an: i32) {
        let e = g.s * LEER;
        if self.medido == Some((titulo, an, e)) { return; }
        self.medido = Some((titulo, an, e));
        for (i, (c, h)) in self.campos.iter_mut().zip(&mut self.hojas).enumerate() {
            let (tintas, altos) = match i { 0 => (vec![(0, Estilo::de(UI_B, 25.0 / LEER, Tono::Texto))], vec![(0, 35.0 / LEER)]), 1 => (vec![(0, Estilo::de(UI, 14.5 / LEER, Tono::Tenue))], vec![(0, 20.3 / LEER)]), _ => tintar(&c.t) };
            let mut k = 0;
            c.medir_con(if i == 0 { titulo } else { an } as f32, &[], &mut |p, q| {
                while tintas.get(k + 1).is_some_and(|t| t.0 <= p) { k += 1; }
                let q = if q == '\n' { ' ' } else { q };
                g.fuentes.ancho(tintas[k].1.cara, tintas[k].1.tam * e, q.encode_utf8(&mut [0; 4]))
            });
            let mut y = 0;
            h.filas = c.filas.iter().map(|f| { let al = (altos[altos.partition_point(|a| a.0 <= f[0].0).saturating_sub(1)].1 * e).round() as i32; y += al; (y - al, al) }).collect();
            (h.h, h.tintas) = (y, tintas);
        }
    }
    /// Pinta los tres campos. `baja`: cuánto se recorrió. Devuelve hasta dónde se puede.
    pub fn pintar(&mut self, l: &mut Lienzo, g: &mut Grafico, r: Rect, (x0, arriba): (i32, i32), (titulo, an): (i32, i32), baja: &mut f32, activo: bool, rotulo: &mut dyn FnMut(&mut Lienzo, &mut Grafico, i32)) -> f32 {
        self.medir(g, titulo, an);
        let y1 = arriba + self.hojas[0].h + g.p(8.0);
        let y2 = y1 + g.p(36.0);
        let y3 = y2 + self.hojas[1].h + g.p(26.0);
        let ys = [arriba, y2, y3];
        let tope = (y3 + self.hojas[2].h + g.p(90.0) - r.1 - r.3).max(0) as f32;
        if std::mem::take(&mut self.ver) {
            let (i, c) = (self.foco as usize, &self.campos[self.foco as usize]);
            if let Some(f) = self.hojas[i].filas.get(c.donde(c.cur).0) {
                let (a, m) = ((ys[i] + f.0 - r.1) as f32, g.p(24.0) as f32);
                *baja = baja.max(a + f.1 as f32 + m - r.3 as f32 + if self.choque || self.falla.is_some() { g.p(76.0) } else { 0 } as f32).min((a - m).max(0.0));
            }
        }
        *baja = baja.clamp(0.0, tope);
        let d = *baja as i32;
        rotulo(l, g, y1 - d);
        l.rect(x0, y3 - g.p(14.0) - d, an, 1, g.t.linea);
        for (i, p) in [Titulo, Resumen, Cuerpo].into_iter().enumerate() {
            let h = self.hojas[i].h;
            let z = match p { Titulo => (x0, ys[0] - d, titulo, h), Resumen => (x0, ys[1] - g.p(4.0) - d, an, h + g.p(8.0)), Cuerpo => (r.0, ys[2] - g.p(8.0) - d, r.2, h.max(r.3) + g.p(8.0)) };
            g.zona(z, Accion::Memoria(super::vista::Toque::Escribe(p)));
            self.hojas[i].en = (x0, ys[i] - d);
            self.pintar_campo(l, g, i, r, activo && self.foco == p);
        }
        tope
    }
    fn pintar_campo(&self, l: &mut Lienzo, g: &mut Grafico, i: usize, r: Rect, activo: bool) {
        let (t, e, c, h) = (g.t, g.s * LEER, &self.campos[i], &self.hojas[i]);
        let (x0, y0) = h.en;
        let base = |tam: f32, al: i32| (al as f32 * 0.5 + tam.max(LETRA * 0.9) * 0.36 * e + if i == 0 { 0.0 } else { 0.5 }) as i32;
        if c.t.is_empty() { let q = h.tintas[0].1; g.fuentes.texto_max(l, q.cara, q.tam * e, ["Título", "Resumen: en una línea, de qué trata", "Escribe aquí"][i], x0 as f32, (y0 + base(q.tam, h.filas[0].1)) as f32, (r.0 + r.2 - x0) as f32, t.apagado); }
        let (a, b) = c.rango();
        for (f, &(fy, al)) in c.filas.iter().zip(&h.filas) {
            let y = y0 + fy;
            if y + al < r.1 { continue; }
            if y > r.1 + r.3 { break; }
            let fin = f[f.len() - 1];
            // La selección, y un poco más si sigue en el otro renglón.
            if activo && a != b && a <= fin.0 && b >= f[0].0 {
                let x_de = |i: usize| f.iter().find(|q| q.0 >= i).map_or(fin.1, |q| q.1);
                let (xa, xb) = (x_de(a), if b > fin.0 { fin.1 + 5.0 * g.s } else { x_de(b) });
                l.rect_a(x0 + xa as i32, y, (xb - xa) as i32, al, t.acento, 90);
            }
            let mut k = h.tintas.partition_point(|q| q.0 <= f[0].0).saturating_sub(1);
            let mut j = 0;
            while j < f.len() {
                while h.tintas.get(k + 1).is_some_and(|q| q.0 <= f[j].0) { k += 1; }
                let q = h.tintas[k].1;
                let hasta = h.tintas.get(k + 1).map_or(usize::MAX, |q| q.0);
                let n = j + f[j..].iter().take_while(|p| p.0 < hasta).count();
                let ult = f[n - 1].0;
                let s = &c.t[f[j].0..ult + c.t[ult..].chars().next().map_or(0, char::len_utf8)];
                let px = x0 as f32 + f[j].1;
                if q.codigo && !s.trim().is_empty() { let w = f.get(n).map_or(fin.1, |p| p.1) - f[j].1; l.redondo(px as i32, y + g.p(2.5), w as i32, al - g.p(5.0), 4.0 * g.s, t.sobre, 255); }
                let col = match q.tono { Tono::Texto if q.cara == UI_B => t.texto, Tono::Texto => mezclar(t.tenue, t.texto, 150), Tono::Tenue => t.tenue, Tono::Apagado => t.apagado, Tono::Acento => t.acento, Tono::Azul => t.base[4], Tono::Verde => t.verde, Tono::Rojo => t.rojo, Tono::Codigo(n) => t.tono(n) };
                // Un tabulador mide como cuatro espacios: lo que sigue se coloca aparte.
                let mut m = 0;
                for p in s.split('\t') {
                    if let Some(z) = f.iter().find(|z| z.0 == f[j].0 + m) { g.fuentes.texto(l, q.cara, q.tam * e, p.trim_end_matches('\n'), x0 as f32 + z.1, (y + base(q.tam, al)) as f32, col); }
                    m += p.len() + 1;
                }
                j = n;
            }
        }
        if activo {
            let (f, x) = c.donde(c.cur);
            if let Some(&(fy, al)) = h.filas.get(f) { l.rect(x0 + x as i32, y0 + fy + g.p(3.0), g.p(1.5).max(1), al - g.p(6.0), t.acento); }
        }
    }
}
fn titulo_de(r: &str) -> String { let n = nombre(r); n.get(..n.len().saturating_sub(3)).unwrap_or(n).into() }
/// El título, el resumen y el texto de una nota. El resumen solo si lo escribió alguien: el que sale de la primera línea no es suyo.
fn partes(r: &str, crudo: &str) -> [String; 3] {
    let (p, c) = nota::partir(crudo);
    [titulo_de(r), una_linea(&nota::propiedad(p.unwrap_or_default(), "resumen").join(" ")), c.replace("\r\n", "\n").trim_matches('\n').into()]
}

/// Cómo se ve cada trozo mientras se escribe, con las marcas atenuadas; y cuánto mide el renglón de cada línea.
fn tintar(t: &str) -> (Vec<(usize, Estilo)>, Vec<(usize, f32)>) {
    let (mut v, mut altos): (Vec<(usize, Estilo)>, Vec<(usize, f32)>) = (vec![], vec![]);
    let mut pon = |i: usize, e: Estilo| { match v.last_mut() { Some(u) if u.0 == i => u.1 = e, Some(u) if u.1 == e => {} _ => v.push((i, e)) } };
    let normal = Estilo::normal();
    let marca = |e: Estilo| Estilo { tono: Tono::Apagado, ..e };
    let (mut ini, mut cerca) = (0, false);
    for l in t.split_inclusive('\n') {
        let i0 = ini;
        ini += l.len();
        let s = l.trim_end_matches('\n');
        let u = s.trim_start();
        let i1 = i0 + s.len() - u.len();
        let es_marca = u.starts_with("```") || u.starts_with("~~~");
        if es_marca || cerca {
            cerca ^= es_marca;
            altos.push((i0, 18.0));
            pon(i0, Estilo::de(MONO, 12.5, if es_marca { Tono::Apagado } else { Tono::Texto }));
            continue;
        }
        let n = u.len() - u.trim_start_matches('#').len();
        if (1..=6).contains(&n) && u[n..].starts_with(' ') {
            let (tam, al) = match n { 1 => (18.0, 28.0), 2 => (16.0, 26.0), _ => (14.0, 23.0) };
            altos.push((i0, al));
            let e = Estilo::de(UI_B, tam, Tono::Texto);
            pon(i0, marca(e));
            por_dentro(&u[n + 1..], i1 + n + 1, e, &mut pon);
            continue;
        }
        altos.push((i0, 21.0));
        pon(i0, normal);
        if u.len() >= 3 && ["-", "*", "_"].iter().any(|c| u.replace([' '], "").replace(c, "").is_empty()) { pon(i0, marca(normal)); continue; }
        let num = u.bytes().take_while(u8::is_ascii_digit).count();
        let (n, e) = if u.starts_with('>') { (1, Estilo { tono: Tono::Tenue, ..normal }) }
            else if ["- ", "* ", "+ "].iter().any(|m| u.starts_with(m)) { (if ["[ ] ", "[x] ", "[X] "].iter().any(|m| u[2..].starts_with(m)) { 5 } else { 1 }, normal) }
            else if num > 0 && num < 4 && (u[num..].starts_with(". ") || u[num..].starts_with(") ")) { (num + 1, normal) } else { (0, normal) };
        if n > 0 { pon(i1, Estilo { tono: Tono::Acento, ..normal }); }
        por_dentro(&u[n..], i1 + n, e, &mut pon);
    }
    if altos.is_empty() || t.ends_with('\n') { altos.push((t.len(), if cerca { 18.0 } else { 21.0 })); pon(t.len(), if cerca { Estilo::de(MONO, 12.5, Tono::Texto) } else { normal }); }
    (v, altos)
}
/// Negritas, código y enlaces dentro de una línea.
fn por_dentro(t: &str, i: usize, e: Estilo, pon: &mut dyn FnMut(usize, Estilo)) {
    let mut neg = false;
    let mut k = 0;
    let est = |neg: bool| if neg { Estilo { cara: UI_B, ..e } } else { e };
    let marca = Estilo { tono: Tono::Apagado, ..e };
    pon(i, e);
    while let Some(c) = t[k..].chars().next() {
        let r = &t[k..];
        // Dónde acaba cada trozo: la marca de abrir, lo de dentro y la de cerrar.
        let trozo = if r.starts_with("[[") { r.find("]]").map(|f| (2, f, f + 2, Estilo { tono: Tono::Acento, ..est(neg) })) }
            else if c == '[' { r.find("](").and_then(|a| Some((1, a, a + r[a..].find(')')? + 1, Estilo { tono: Tono::Acento, ..est(neg) }))) }
            else if c == '`' { let n = r.len() - r.trim_start_matches('`').len(); r[n..].find(&r[..n]).map(|q| (n, n + q, 2 * n + q, Estilo { cara: MONO, tam: e.tam - 1.0, codigo: true, ..e })) }
            else { None };
        if let Some((a, b, z, q)) = trozo {
            pon(i + k, marca);
            pon(i + k + a, q);
            pon(i + k + b, marca);
            k += z;
            pon(i + k, est(neg));
        } else if r.starts_with("**") && (neg || r[2..].contains("**")) {
            pon(i + k, Estilo { cara: UI_B, ..marca });
            neg = !neg;
            k += 2;
            pon(i + k, est(neg));
        } else if (r.starts_with("https://") || r.starts_with("http://")) && !t[..k].ends_with(char::is_alphanumeric) {
            pon(i + k, Estilo { tono: Tono::Acento, ..est(neg) });
            k += r.find(char::is_whitespace).unwrap_or(r.len());
            pon(i + k, est(neg));
        } else if c == '`' { k += r.len() - r.trim_start_matches('`').len(); } else { k += c.len_utf8(); }
    }
}

#[cfg(test)]
mod pruebas {
    use super::super::pruebas::{abre, carpeta};
    use super::*;
    fn escribe(q: &mut Escrito, t: &str) { for c in t.chars() { let s = c.to_string(); let k = match c { '\n' => Key::Named(NamedKey::Enter), ' ' => Key::Named(NamedKey::Space), _ => Key::Character(s.as_str().into()) }; assert_eq!(q.teclear(&k, Some(&s), (false, false, false), None), Pide::Nada); } }
    fn tecla(q: &mut Escrito, n: NamedKey) -> Pide { q.teclear(&Key::Named(n), None, (false, false, false), None) }

    #[test]
    fn de_nueva_a_guardada() {
        let d = carpeta("escribe");
        let a = abre(&d);
        let mut q = Escrito::nuevo("Skills".into(), String::new());
        assert!(q.guardar(&a, true).unwrap().is_none() && a.archivos().is_empty());
        escribe(&mut q, "Ñandú y café");
        // Con el título a medias todavía no hay archivo.
        assert!(q.guardar(&a, false).unwrap().is_none() && a.archivos().is_empty());
        tecla(&mut q, NamedKey::Tab);
        escribe(&mut q, "de aves");
        tecla(&mut q, NamedKey::Enter);
        escribe(&mut q, "# Así\n- uno");
        assert!(q.guarda.is_some());
        q.guardar(&a, false).unwrap();
        let n = a.leer("Skills/Ñandú y café.md").unwrap();
        assert_eq!((n.resumen.as_str(), n.cuerpo.as_str(), q.sucio()), ("de aves", "# Así\n- uno", false));
        // Cambiar el título renombra al salir de él, no a cada letra.
        q.poner_cursor(Titulo, usize::MAX);
        escribe(&mut q, " 2");
        assert!(q.guardar(&a, false).unwrap().is_none());
        q.poner_cursor(Cuerpo, usize::MAX);
        assert_eq!(q.guardar(&a, false).unwrap().unwrap().0, "Skills/Ñandú y café.md");
        assert_eq!(a.archivos(), ["Skills/Ñandú y café 2.md"]);
        // Deshacer también cuenta como escribir.
        q.teclear(&Key::Character("z".into()), None, (true, false, false), None);
        assert!(q.sucio());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn si_otro_la_cambia_no_se_pisa() {
        let d = carpeta("choque");
        let a = abre(&d);
        let r = a.nueva("Persona", "Tono", "", "corto").unwrap();
        let mut q = Escrito::abrir(&a, &r).unwrap();
        let p = a.dentro(&r).unwrap();
        // Sin nada escrito, se ve lo nuevo.
        std::fs::write(&p, "de Grok").unwrap();
        assert!(q.repasar(&a) && !q.choque && q.campos[2].t == "de Grok");
        q.poner_cursor(Cuerpo, usize::MAX);
        escribe(&mut q, " y mío");
        std::fs::write(&p, "de Claude").unwrap();
        assert_eq!(q.guardar(&a, true), Err(Falla::Cambio));
        assert!(q.choque && std::fs::read_to_string(&p).unwrap() == "de Claude" && q.crudo().unwrap().contains("Grok y mío"));
        assert_eq!(a.leer(&q.aparte(&a).unwrap()).unwrap().cuerpo, "de Grok y mío");
        q.elegir(&a, true).unwrap();
        q.guardar(&a, true).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "de Grok y mío\n");
        escribe(&mut q, "!");
        std::fs::write(&p, "último").unwrap();
        assert!(q.repasar(&a) && q.choque);
        q.elegir(&a, false).unwrap();
        assert_eq!((q.campos[2].t.as_str(), q.sucio()), ("último", false));
        // Si la borran mientras se escribe, vuelve; si no había nada nuevo, se cierra.
        std::fs::remove_file(&p).unwrap();
        assert!(!q.repasar(&a));
        q.poner_cursor(Cuerpo, usize::MAX);
        escribe(&mut q, "?");
        assert!(q.repasar(&a));
        q.guardar(&a, true).unwrap();
        assert_eq!(a.leer(&r).unwrap().cuerpo, "último?");
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn las_marcas_no_cambian_el_texto() {
        let t = "# Tí`x`\n**a** `b` [[c|d]] [e](f) https://g.h ñ\n> q\n- [x] h\n12. i\n---\n```rs\nk\n```\n**suelta `y [[esto";
        let (v, al) = tintar(t);
        assert!(v.windows(2).all(|w| w[0].0 < w[1].0) && v.iter().all(|q| t.is_char_boundary(q.0)));
        assert_eq!(al.len(), t.lines().count());
        let mut q = Escrito::nuevo(String::new(), "x".into());
        q.insertar(t);
        for (s, d) in [("|d", Some("c")), ("c|d", Some("c")), ("e](", None), ("esto", None)] { q.poner_cursor(Cuerpo, t.find(s).unwrap()); assert_eq!(q.enlace().as_deref(), d, "{s}"); }
        let en = |s: &str| { let i = t.find(s).unwrap(); v[v.partition_point(|q| q.0 <= i) - 1].1 };
        assert_eq!((en("Tí").tam, en("a** `").cara, en("b` [").codigo, en("c|d").tono, en("f) h").tono, en("ñ\n>").tono), (18.0, UI_B, true, Tono::Acento, Tono::Apagado, Tono::Texto));
        assert_eq!((en("k\n").cara, en("suelta").cara, en("esto").tono), (MONO, UI, Tono::Texto));
        for t in ["", "\n", "`", "``", "[", "**", "[](", "#", "# ", "- ", ">", "é`", "```"] { let (v, al) = tintar(t); assert!(!v.is_empty() && !al.is_empty(), "{t}"); }
    }
}
