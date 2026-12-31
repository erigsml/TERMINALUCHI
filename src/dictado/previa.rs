//! Lo dictado, a la vista donde está el cursor antes de quedar escrito. El programa de la terminal no se entera
//! hasta el final: no hay nada que borrar si el texto cambia, y nada se ejecuta a medias.
use crate::app::App;
use crate::charla::campo::Campo;
use unicode_width::UnicodeWidthChar;

/// El texto y cuántas de sus letras son ya seguras.
pub type Previa = (String, usize);

/// Dónde cae cada letra desde la columna `col`, en renglones de `cols`: letra, renglón y columna. Al final, dónde queda
/// el cursor. Con `sangria` pasa de renglón por palabras, como los programas con su propia caja; sin ella, como la shell.
pub fn acomodar(s: &str, col: usize, cols: usize, sangria: Option<usize>) -> (Vec<(char, usize, usize)>, (usize, usize)) {
    let (mut v, mut f, mut q) = (vec![], 0, col.min(cols));
    let ini = sangria.unwrap_or(0).min(cols / 2);
    for p in s.split_inclusive(' ') {
        let an: usize = p.trim_end().chars().filter_map(|c| c.width()).sum();
        if sangria.is_some() && q + an > cols && q > ini && an <= cols - ini { (f, q) = (f + 1, ini); }
        for c in p.chars() {
            let an = c.width().unwrap_or(0);
            if an == 0 { continue; }
            if q + an > cols { (f, q) = (f + 1, ini); if c == ' ' && sangria.is_some() { continue; } }
            v.push((c, f, q));
            q += an;
        }
    }
    (v, (f, q))
}

impl App {
    /// Lo que un panel enseña en su cursor: lo que se oye, o lo que se está puliendo para él.
    pub fn previa(&self, id: u32) -> Option<Previa> {
        if let Some(t) = self.puliendo_en(id) { return Some((t, 0)); }
        let d = &self.dictado;
        (d.activo() && !d.va.is_empty() && self.foco() == id).then(|| (d.va.clone(), if d.fase == super::Fase::Cierra { 0 } else { d.firme }))
    }
    /// Si lo dictado se ve en ese panel. Donde no, lo enseña la barra del dictado.
    pub fn se_ve_en(&self, id: u32) -> bool {
        self.paneles.get(&id).is_some_and(|p| p.charla.is_some() || p.viva.as_ref().is_some_and(|v| v.term.lock().grid().display_offset() == 0))
    }
}
/// Lo pone en el campo del chat mientras se dibuja. Devuelve lo que había, para dejarlo igual después, y dónde
/// quedó: desde dónde, hasta dónde es seguro y hasta dónde llega.
pub fn prestar(c: &mut Campo, (s, firme): &Previa) -> ((String, usize, usize), (usize, usize, usize)) {
    let (a, b) = c.rango();
    let sep = if c.t[..a].chars().next_back().is_some_and(|c| !c.is_whitespace()) { " " } else { "" };
    let t = format!("{}{sep}{s}{}", &c.t[..a], &c.t[b..]);
    let era = (std::mem::replace(&mut c.t, t), c.cur, c.ancla);
    c.cur = a + sep.len() + s.len();
    c.ancla = c.cur;
    let ini = a + sep.len();
    (era, (ini, ini + s.char_indices().nth(*firme).map_or(s.len(), |q| q.0), c.cur))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn filas(s: &str, col: usize, cols: usize, sangria: Option<usize>) -> Vec<String> {
        let (v, fin) = acomodar(s, col, cols, sangria);
        assert!(v.iter().all(|x| x.2 < cols) && fin.1 <= cols);
        let mut r = vec![String::new(); fin.0 + 1];
        for (c, f, _) in v { r[f].push(c); }
        r
    }
    #[test]
    fn cae_donde_lo_pondra_el_programa() {
        // La shell corta donde se acaba el renglón; un programa con su caja, entre palabras y con su sangría.
        assert_eq!(filas("hola mundo", 2, 8, None), ["hola m", "undo"]);
        assert_eq!(filas("hola mundo", 2, 8, Some(2)), ["hola ", "mundo"]);
        assert_eq!(acomodar("hola mundo", 2, 8, Some(2)).1, (1, 7));
        // Una palabra que no cabe entera se parte, y las letras anchas ocupan dos.
        assert_eq!(filas("abcdefghij", 0, 4, Some(0)), ["abcd", "efgh", "ij"]);
        assert_eq!(filas("日本語", 0, 5, None), ["日本", "語"]);
        assert_eq!(acomodar("", 3, 8, None), (vec![], (0, 3)));
    }
    #[test]
    fn el_campo_del_chat_queda_como_estaba() {
        let mut c = Campo::default();
        c.insertar("mira esto ya");
        (c.ancla, c.cur) = (5, 9);
        let (era, donde) = prestar(&mut c, &("lo dictádo".into(), 8));
        assert_eq!((c.t.as_str(), c.cur, donde), ("mira lo dictádo ya", 16, (5, 14, 16)));
        (c.t, c.cur, c.ancla) = era;
        assert_eq!((c.t.as_str(), c.cur, c.ancla), ("mira esto ya", 9, 5));
    }
}
