//! El campo donde se escribe el mensaje: varios renglones, selección y deshacer.
use super::texto::Medir;
use crate::fuentes::UI;
use winit::keyboard::{Key, NamedKey};

#[derive(Default)]
pub struct Campo { pub t: String, pub cur: usize, pub ancla: usize, antes: Vec<(String, usize)>, luego: Vec<(String, usize)>, seguido: bool, /** Renglones a la vista: dónde empiezan y la x de cada letra. */ pub filas: Vec<Vec<(usize, f32)>>, x: Option<f32> }
impl Campo {
    pub fn rango(&self) -> (usize, usize) { (self.cur.min(self.ancla), self.cur.max(self.ancla)) }
    pub fn seleccion(&self) -> Option<&str> { let (a, b) = self.rango(); (a != b).then(|| &self.t[a..b]) }
    pub fn poner(&mut self, t: String) { self.recordar(false); self.t = t; self.cur = self.t.len(); self.ancla = self.cur; self.filas.clear(); }
    pub fn vaciar(&mut self) -> String { *self = Campo { t: std::mem::take(&mut self.t), ..Default::default() }; std::mem::take(&mut self.t) }
    fn recordar(&mut self, letra: bool) {
        if !(letra && self.seguido) { self.antes.push((self.t.clone(), self.cur)); if self.antes.len() > 100 { self.antes.remove(0); } }
        self.seguido = letra;
        self.luego.clear();
        self.x = None;
    }
    pub fn insertar(&mut self, t: &str) {
        let t: String = t.replace("\r\n", "\n").replace('\r', "\n").chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect();
        self.recordar(t.chars().count() == 1 && !t.contains(char::is_whitespace));
        let (a, b) = self.rango();
        self.t.replace_range(a..b, &t);
        self.cur = a + t.len();
        self.ancla = self.cur;
        // Las medidas eran del texto de antes: hasta volver a pintar no valen.
        self.filas.clear();
    }
    pub fn borrar(&mut self) { if self.cur != self.ancla { self.insertar(""); } }
    fn izq(&self, i: usize, palabra: bool) -> usize {
        let s = &self.t[..i];
        if !palabra { return s.char_indices().next_back().map_or(0, |c| c.0); }
        let q = s.trim_end();
        q.char_indices().rev().find(|c| c.1.is_whitespace()).map_or(0, |c| c.0 + c.1.len_utf8())
    }
    fn der(&self, i: usize, palabra: bool) -> usize {
        let s = &self.t[i..];
        if !palabra { return i + s.chars().next().map_or(0, char::len_utf8); }
        let q = s.trim_start();
        i + s.len() - q.len() + q.find(char::is_whitespace).unwrap_or(q.len())
    }
    pub fn poner_cursor(&mut self, i: usize, sel: bool) { let mut i = i.min(self.t.len()); while !self.t.is_char_boundary(i) { i -= 1; } self.cur = i; if !sel { self.ancla = i; } self.seguido = false; }
    pub fn elegir_palabra(&mut self) { let c = self.cur; self.ancla = self.t[..c].rfind(char::is_whitespace).map_or(0, |i| i + self.t[i..].chars().next().unwrap().len_utf8()); self.cur = self.t[c..].find(char::is_whitespace).map_or(self.t.len(), |i| c + i); }
    /// Reparte en renglones para ese ancho. `piezas`: lo que se ve como una sola cosa, de dónde a dónde y cuánto ocupa.
    pub fn medir(&mut self, ancho: f32, px: f32, piezas: &[(usize, usize, f32)], m: Medir) { self.medir_con(ancho, piezas, &mut |_, c| m(UI, px, c)) }
    /// Igual, si cada letra puede medir distinto según dónde esté.
    pub fn medir_con(&mut self, ancho: f32, piezas: &[(usize, usize, f32)], m: &mut dyn FnMut(usize, char) -> f32) {
        self.filas.clear();
        let mut f = vec![];
        let (mut x, mut esp) = (0.0, None);
        for (i, c) in self.t.char_indices() {
            let pieza = piezas.iter().find(|q| q.0 <= i && i < q.1);
            if pieza.is_some_and(|q| q.0 < i) { continue; }
            f.push((i, x));
            if c == '\n' { self.filas.push(std::mem::take(&mut f)); (x, esp) = (0.0, None); continue; }
            let a = if let Some(q) = pieza { q.2 } else if c == '\t' { 4.0 * m(i, ' ') } else { m(i, c) };
            if x + a > ancho && f.len() > 1 && c != ' ' {
                let k = esp.unwrap_or(f.len() - 1);
                let mut r = f.split_off(k);
                let x0 = r[0].1;
                for q in &mut r { q.1 -= x0; }
                self.filas.push(std::mem::replace(&mut f, r));
                (x, esp) = (x - x0, None);
            }
            x += a;
            if c == ' ' { esp = Some(f.len()); }
        }
        // El final también es un sitio donde poner el cursor.
        f.push((self.t.len(), x));
        self.filas.push(f);
    }
    /// Renglón y x de una posición.
    pub fn donde(&self, i: usize) -> (usize, f32) {
        let f = self.filas.partition_point(|f| f[0].0 <= i).saturating_sub(1);
        (f, self.filas.get(f).and_then(|r| r.iter().rev().find(|q| q.0 <= i)).map_or(0.0, |q| q.1))
    }
    pub fn en(&self, fila: usize, x: f32) -> usize {
        let Some(f) = self.filas.get(fila.min(self.filas.len().saturating_sub(1))) else { return self.t.len() };
        // Entre dos letras gana la mitad más cercana.
        f.iter().enumerate().find(|(k, q)| f.get(k + 1).is_none_or(|n| x < (q.1 + n.1) / 2.0)).map_or(0, |q| q.1.0)
    }
    /// Devuelve si la tecla le servía.
    pub fn tecla(&mut self, k: &Key, texto: Option<&str>, ct: bool, sh: bool, al: bool) -> bool {
        use NamedKey::*;
        let hay = self.cur != self.ancla;
        let (a, b) = self.rango();
        if let Key::Named(n) = k {
            let ir = match n {
                ArrowLeft if hay && !sh && !ct => a,
                ArrowRight if hay && !sh && !ct => b,
                ArrowLeft => self.izq(self.cur, ct),
                ArrowRight => self.der(self.cur, ct),
                ArrowUp | ArrowDown => {
                    let (f, x) = self.donde(self.cur);
                    let x = self.x.unwrap_or(x);
                    let i = if *n == ArrowUp { if f == 0 { 0 } else { self.en(f - 1, x) } } else if f + 1 >= self.filas.len() { self.t.len() } else { self.en(f + 1, x) };
                    self.poner_cursor(i, sh);
                    self.x = Some(x);
                    return true;
                }
                Home if ct => 0,
                End if ct => self.t.len(),
                Home => self.filas.get(self.donde(self.cur).0).map_or(0, |f| f[0].0),
                End => self.filas.get(self.donde(self.cur).0).map_or(self.t.len(), |f| f[f.len() - 1].0),
                Backspace | Delete => {
                    if !hay { self.ancla = if *n == Backspace { self.izq(self.cur, ct) } else { self.der(self.cur, ct) }; }
                    self.borrar();
                    return true;
                }
                Enter => { self.insertar("\n"); return true; }
                Space if !ct && !al => { self.insertar(" "); return true; }
                _ => return false,
            };
            self.x = None;
            self.poner_cursor(ir, sh);
            return true;
        }
        if ct && !al {
            let Key::Character(c) = k else { return false };
            let (de, a) = match (c.to_lowercase().as_str(), sh) { ("a", _) => { (self.ancla, self.cur) = (0, self.t.len()); return true; } ("z", false) => (&mut self.antes, &mut self.luego), ("y", _) | ("z", true) => (&mut self.luego, &mut self.antes), _ => return false };
            if let Some((t, c)) = de.pop() { a.push((std::mem::replace(&mut self.t, t), self.cur)); (self.cur, self.ancla, self.seguido) = (c, c, false); }
            return true;
        }
        let Some(t) = texto.filter(|t| !al && !t.is_empty() && !t.chars().any(char::is_control)) else { return false };
        self.insertar(t);
        true
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn se_escribe_y_se_deshace() {
        let mut c = Campo::default();
        let n = |c: &mut Campo, k: NamedKey, ct: bool, sh: bool| assert!(c.tecla(&Key::Named(k), None, ct, sh, false));
        for l in ["ñ", "a"] { c.tecla(&Key::Character(l.into()), Some(l), false, false, false); }
        c.insertar(" dos\r\ntres\u{1b}");
        assert_eq!(c.t, "ña dos\ntres");
        n(&mut c, NamedKey::Backspace, true, false);
        assert_eq!(c.t, "ña dos\n");
        c.tecla(&Key::Character("z".into()), None, true, false, false);
        assert_eq!(c.t, "ña dos\ntres");
        c.medir(40.0, 1.0, &[], &mut |_, _, _| 10.0);
        // Se parte después del espacio y ninguna letra se pierde.
        assert_eq!(c.filas.iter().map(|f| f[0].0).collect::<Vec<_>>(), [0, 4, 8]);
        n(&mut c, NamedKey::ArrowUp, false, false);
        assert_eq!(c.cur, 7);
        n(&mut c, NamedKey::Home, true, true);
        assert_eq!(c.seleccion(), Some("ña dos"));
        n(&mut c, NamedKey::Delete, false, false);
        assert_eq!((c.t.as_str(), c.cur), ("\ntres", 0));
        c.tecla(&Key::Character("z".into()), None, true, false, false);
        c.medir(1.0, 1.0, &[], &mut |_, _, _| 10.0);
        assert_eq!(c.en(99, 0.0), c.filas.last().unwrap()[0].0);
    }
}
