//! Las fotos de un mensaje: su dirección va escrita en el texto, donde se pegó, y su miniatura arriba.
use super::{Charla, campo::Campo, es_foto};
use std::path::{Path, PathBuf};
use winit::keyboard::{Key, NamedKey};

/// Cuántos archivos caben en un mensaje.
const TOPE: usize = 20;
/// Letras del nombre de una foto que se enseñan.
const LARGO: usize = 24;

/// Dónde está escrita cada foto: desde, hasta y cuál es.
pub fn tramos(t: &str, adj: &[PathBuf]) -> Vec<(usize, usize, usize)> {
    let mut v: Vec<_> = adj.iter().enumerate().filter(|(_, p)| es_foto(p)).flat_map(|(k, p)| {
        let r = p.to_string_lossy();
        t.match_indices(&*r).map(|(i, s)| (i, i + s.len(), k)).collect::<Vec<_>>()
    }).collect();
    // Si una empieza igual que otra, vale la más larga.
    v.sort_by_key(|q| (q.0, std::cmp::Reverse(q.1)));
    let mut fin = 0;
    v.retain(|q| { let vale = q.0 >= fin; if vale { fin = q.1; } vale });
    v
}
/// Cómo se ve la dirección de una foto: su nombre. Las pegadas se llaman con un código larguísimo, y basta el comienzo.
pub fn corto(p: &Path) -> String {
    let nombre = p.file_name().unwrap_or(p.as_os_str()).to_string_lossy();
    let (raiz, ext) = nombre.rsplit_once('.').map_or((&*nombre, String::new()), |(r, e)| (r, format!(".{e}")));
    if raiz.len() >= 16 && raiz.chars().all(|c| c.is_ascii_hexdigit()) { return format!("{}{ext}", &raiz[..6]); }
    if raiz.chars().count() <= LARGO { return nombre.into_owned(); }
    format!("{}…{ext}", raiz.chars().take(LARGO - 1).collect::<String>())
}
/// Los tramos con lo que se enseña en su lugar.
pub fn vistos(t: &str, adj: &[PathBuf]) -> Vec<(usize, usize, String)> { tramos(t, adj).into_iter().map(|(a, b, k)| (a, b, corto(&adj[k]))).collect() }
/// Lo escrito sin las direcciones: de ahí sale el título de la conversación.
pub fn sin_fotos(t: &str, adj: &[PathBuf]) -> String {
    let (mut s, mut i) = (String::new(), 0);
    for (a, b, _) in tramos(t, adj) { s.push_str(t[i..a].trim_end_matches(' ')); if !s.is_empty() && !s.ends_with('\n') { s.push(' '); } i = b + usize::from(t[b..].starts_with(' ')); }
    s.push_str(&t[i..]);
    s.trim().into()
}

impl Charla {
    /// Un cambio en lo escrito. La foto cuya dirección se borra deja de ir en el mensaje, y vuelve si se deshace.
    pub fn con_campo<R>(&mut self, f: impl FnOnce(&mut Campo) -> R) -> R {
        let antes = self.escritas();
        let cur = self.campo.cur;
        let r = f(&mut self.campo);
        let ahora = self.escritas();
        let fuera: Vec<PathBuf> = antes.into_iter().filter(|p| !ahora.contains(p)).collect();
        self.adj.retain(|p| !fuera.contains(p));
        self.sueltas.extend(fuera);
        let vuelven = tramos(&self.campo.t, &self.sueltas);
        for (_, _, k) in vuelven { let p = self.sueltas[k].clone(); if !self.adj.contains(&p) && self.adj.len() < TOPE { self.adj.push(p); } }
        let adj = &self.adj;
        self.sueltas.retain(|p| !adj.contains(p));
        self.ordenar();
        self.fuera_de_fotos(cur);
        r
    }
    /// En pantalla cada dirección es una sola pieza: el cursor pasa de un lado al otro, nunca queda dentro.
    pub fn fuera_de_fotos(&mut self, antes: usize) {
        let v = tramos(&self.campo.t, &self.adj);
        let en = |i: usize| v.iter().find(|q| q.0 < i && i < q.1);
        let solo = self.campo.cur == self.campo.ancla;
        if let Some(q) = en(self.campo.cur) { self.campo.cur = if self.campo.cur < antes { q.0 } else { q.1 }; }
        if solo { self.campo.ancla = self.campo.cur; }
        else if let Some(q) = en(self.campo.ancla) { self.campo.ancla = if self.campo.ancla < self.campo.cur { q.0 } else { q.1 }; }
    }
    fn escritas(&self) -> Vec<PathBuf> { tramos(&self.campo.t, &self.adj).into_iter().map(|q| self.adj[q.2].clone()).collect() }
    /// Las fotos van en el orden en que se leen; lo que no está escrito, detrás.
    fn ordenar(&mut self) {
        let v = self.escritas();
        self.adj.sort_by_key(|p| v.iter().position(|q| q == p).unwrap_or(usize::MAX));
    }
    pub fn adjuntar(&mut self, v: Vec<PathBuf>) {
        for p in v {
            if !self.adj.contains(&p) { if self.adj.len() >= TOPE { continue; } self.adj.push(p.clone()); }
            if es_foto(&p) { self.escribir_foto(&p); }
        }
        self.ordenar();
    }
    fn escribir_foto(&mut self, p: &Path) {
        // Nunca en medio de otra dirección.
        if self.campo.cur == self.campo.ancla && let Some(q) = tramos(&self.campo.t, &self.adj).into_iter().find(|q| q.0 < self.campo.cur && self.campo.cur < q.1) { self.campo.poner_cursor(q.1, false); }
        self.con_campo(|c| {
            let a = c.rango().0;
            let junto = c.t[..a].chars().next_back().is_some_and(|c| !c.is_whitespace());
            c.insertar(&format!("{}{} ", if junto { " " } else { "" }, p.to_string_lossy()));
        });
    }
    /// La × de una miniatura: también se va su dirección.
    pub fn quitar(&mut self, i: usize) {
        if i >= self.adj.len() { return; }
        let v: Vec<_> = tramos(&self.campo.t, &self.adj).into_iter().filter(|q| q.2 == i).collect();
        if v.is_empty() { self.adj.remove(i); return; }
        self.con_campo(|c| {
            let mut cur = c.cur;
            for (a, b, _) in v.into_iter().rev() {
                let b = b + usize::from(c.t[b..].starts_with(' '));
                (c.ancla, c.cur) = (a, b);
                c.borrar();
                cur = if cur >= b { cur - (b - a) } else { cur.min(a) };
            }
            c.poner_cursor(cur, false);
        });
    }
    /// Devuelve si la tecla le servía al campo. Una dirección se borra entera, no letra a letra.
    pub fn tecla_campo(&mut self, k: &Key, texto: Option<&str>, ct: bool, sh: bool, al: bool) -> bool {
        let c = &self.campo;
        if c.cur == c.ancla && let Key::Named(n @ (NamedKey::Backspace | NamedKey::Delete)) = k {
            let atras = *n == NamedKey::Backspace;
            // Con Ctrl se salta los espacios, como al borrar una palabra.
            let i = match (ct, atras) { (false, _) => c.cur, (_, true) => c.t[..c.cur].trim_end().len(), _ => c.t.len() - c.t[c.cur..].trim_start().len() };
            let q = tramos(&c.t, &self.adj).into_iter().find(|q| if atras { q.0 < i && i <= q.1 } else { q.0 <= i && i < q.1 });
            if let Some((a, b, _)) = q { let cur = c.cur; (self.campo.ancla, self.campo.cur) = (a.min(cur), b.max(cur)); }
        }
        self.con_campo(|c| c.tecla(k, texto, ct, sh, al))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::charla::Guardada;
    fn nueva() -> Charla { Charla::con(Guardada::default()) }
    fn p(s: &str) -> PathBuf { s.into() }
    fn pulsa(c: &mut Charla, k: NamedKey) { assert!(c.tecla_campo(&Key::Named(k), None, false, false, false)); }

    #[test]
    fn se_escriben_en_orden() {
        let mut c = nueva();
        c.campo.insertar("mira");
        c.adjuntar(vec![p("/f/uno.png")]);
        c.campo.insertar("y");
        c.adjuntar(vec![p("/mis fotos/dos.jpg"), p("/f/nota.txt")]);
        assert_eq!(c.campo.t, "mira /f/uno.png y /mis fotos/dos.jpg ");
        // Una pegada al principio pasa a ser la primera; los demás archivos no se escriben.
        c.campo.poner_cursor(0, false);
        c.adjuntar(vec![p("/f/tres.png")]);
        assert_eq!(c.adj, [p("/f/tres.png"), p("/f/uno.png"), p("/mis fotos/dos.jpg"), p("/f/nota.txt")]);
        assert_eq!(sin_fotos(&c.campo.t, &c.adj), "mira y");
        // En medio de otra dirección no se mete.
        c.campo.poner_cursor(4, false);
        c.adjuntar(vec![p("/f/cuatro.png")]);
        assert!(c.campo.t.starts_with("/f/tres.png /f/cuatro.png "), "{}", c.campo.t);
    }
    #[test]
    fn se_borran_enteras_y_vuelven() {
        let mut c = nueva();
        c.campo.insertar("a ");
        c.adjuntar(vec![p("/f/uno.png"), p("/f/dos.png")]);
        pulsa(&mut c, NamedKey::Backspace);
        assert_eq!(c.adj.len(), 2);
        pulsa(&mut c, NamedKey::Backspace);
        assert_eq!((c.campo.t.as_str(), c.adj.as_slice()), ("a /f/uno.png ", &[p("/f/uno.png")][..]));
        c.tecla_campo(&Key::Character("z".into()), None, true, false, false);
        assert_eq!(c.adj, [p("/f/uno.png"), p("/f/dos.png")]);
        c.quitar(0);
        assert_eq!((c.campo.t.as_str(), c.adj.as_slice()), ("a /f/dos.png", &[p("/f/dos.png")][..]));
        assert_eq!(c.campo.cur, c.campo.t.len());
        // Ctrl + Retroceso, con el espacio de detrás.
        c.tecla_campo(&Key::Named(NamedKey::Backspace), None, true, false, false);
        assert!(c.campo.t == "a " && c.adj.is_empty());
    }
    #[test]
    fn se_ven_cortas_y_de_una_pieza() {
        assert_eq!(corto(Path::new("/x/35ef56b90e539a64ea3132c6eea83edd.png")), "35ef56.png");
        assert_eq!(corto(Path::new("/x/mi foto.jpg")), "mi foto.jpg");
        assert_eq!(corto(Path::new("/x/Captura de pantalla 2026-12-28 140312.png")), "Captura de pantalla 202….png");
        let mut c = nueva();
        c.campo.insertar("a ");
        c.adjuntar(vec![p("/f/mi foto.png")]);
        let v: Vec<_> = vistos(&c.campo.t, &c.adj).into_iter().map(|(a, b, q)| (a, b, q.chars().count() as f32 * 10.0)).collect();
        assert_eq!(v, [(2, 16, 110.0)]);
        c.campo.medir(500.0, 1.0, &v, &mut |_, _, _| 10.0);
        // Dentro no hay sitio para el cursor, ni con las flechas ni con el ratón.
        assert_eq!(c.campo.filas, [vec![(0, 0.0), (1, 10.0), (2, 20.0), (16, 130.0), (17, 140.0)]]);
        pulsa(&mut c, NamedKey::ArrowLeft);
        assert_eq!(c.campo.cur, 16);
        pulsa(&mut c, NamedKey::ArrowLeft);
        assert_eq!((c.campo.cur, c.campo.ancla), (2, 2));
        c.tecla_campo(&Key::Named(NamedKey::ArrowRight), None, false, true, false);
        assert_eq!(c.campo.seleccion(), Some("/f/mi foto.png"));
        // Si no cabe, baja entera.
        c.campo.medir(120.0, 1.0, &v, &mut |_, _, _| 10.0);
        assert_eq!(c.campo.filas[1][0], (2, 0.0));
    }
    #[test]
    fn lo_que_no_esta_escrito_se_queda() {
        let mut c = nueva();
        c.adj = vec![p("/f/vieja.png"), p("/f/nota.txt")];
        c.tecla_campo(&Key::Character("a".into()), Some("a"), false, false, false);
        assert_eq!(c.adj.len(), 2);
        c.quitar(0);
        assert_eq!((c.adj.as_slice(), c.campo.t.as_str()), (&[p("/f/nota.txt")][..], "a"));
        // Una dirección que empieza igual que otra no la tapa.
        assert_eq!(tramos("/a.png.png", &[p("/a.png"), p("/a.png.png")]), [(0, 10, 1)]);
    }
}
