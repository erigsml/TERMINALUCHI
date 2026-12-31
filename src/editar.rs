//! Escribir directamente en el visor: cursor, selección, deshacer, guardar y volver a colorear.
use crate::terminal::{Aviso, Proxy};
use crate::visor::{Contenido, Linea, Parte, Vista, ancho, colorear_codigo};
use std::time::{Duration, SystemTime};
use winit::keyboard::{Key, NamedKey::{self, *}};

type Pos = (usize, usize);
/// Lo que hay que recordar del archivo para guardarlo igual que estaba.
#[derive(Clone, Debug, Default)]
pub struct Base { pub crlf: bool, pub fecha: Option<SystemTime> }
struct Cambio { a: Pos, quitado: String, puesto: String }
pub struct Edicion {
    pub base: Base,
    /// El archivo cambió en el disco desde que se abrió; guardar otra vez lo reemplaza.
    pub conflicto: bool,
    pub error: Option<String>,
    deshacer: Vec<Cambio>,
    rehacer: Vec<Cambio>,
    /// Cuántos cambios había al guardar.
    guardado: usize,
    version: u64,
    pintada: u64,
    pintando: bool,
    columna: Option<usize>,
}
impl Edicion {
    pub fn nueva(base: Base) -> Edicion { Edicion { base, conflicto: false, error: None, deshacer: vec![], rehacer: vec![], guardado: 0, version: 0, pintada: 0, pintando: false, columna: None } }
    pub fn sucio(&self) -> bool { self.deshacer.len() != self.guardado }
    /// Cambia con cada letra.
    pub fn version(&self) -> u64 { self.version }
}
fn fin_de(a: Pos, s: &str) -> Pos { match s.rfind('\n') { Some(i) => (a.0 + s.matches('\n').count(), s.len() - i - 1), None => (a.0, a.1 + s.len()) } }
fn clase(c: char) -> u8 { if c.is_whitespace() { 0 } else if c.is_alphanumeric() || c == '_' { 1 } else { 2 } }

impl Vista {
    pub fn sucio(&self) -> bool { self.ed.as_ref().is_some_and(|e| e.sucio()) }
    fn hojas(&mut self) -> &mut Vec<Linea> { match &mut self.cont { Contenido::Texto(t) => t, _ => unreachable!("solo se edita texto") } }
    fn renglon(&self, l: usize) -> &str { self.lineas().get(l).map(|l| l.txt.as_str()).unwrap_or("") }
    pub fn texto(&self) -> String { self.lineas().iter().map(|l| l.txt.as_str()).collect::<Vec<_>>().join("\n") }
    pub fn acotar(&self, p: Pos) -> Pos {
        let l = p.0.min(self.lineas().len().saturating_sub(1));
        let t = self.renglon(l);
        let mut b = p.1.min(t.len());
        while !t.is_char_boundary(b) { b -= 1; }
        (l, b)
    }
    fn rango(&self) -> (Pos, Pos) { let (a, b) = self.sel.unwrap_or_default(); if a <= b { (a, b) } else { (b, a) } }
    fn entre(&self, a: Pos, b: Pos) -> String {
        if a.0 == b.0 { return self.renglon(a.0)[a.1..b.1].into(); }
        let mut s = self.renglon(a.0)[a.1..].to_string();
        for i in a.0 + 1..b.0 { s.push('\n'); s += self.renglon(i); }
        s.push('\n');
        s + &self.renglon(b.0)[..b.1]
    }
    fn poner_cursor(&mut self, p: Pos, extiende: bool) {
        let a = self.sel.filter(|_| extiende).map(|s| s.0).unwrap_or(p);
        self.sel = Some((a, p));
        self.linea = Some(p.0);
        self.seguir = true;
    }
    /// Sustituye el texto entre `a` y `b` sin apuntarlo en el historial.
    fn sustituir(&mut self, a: Pos, b: Pos, nuevo: &str) -> String {
        let quitado = self.entre(a, b);
        let t = self.hojas();
        let cola = {
            let l = &t[b.0];
            let i = l.tonos.partition_point(|q| q.0 as usize <= b.1);
            let vivo = if i > 0 { l.tonos[i - 1] } else { (0, 255, 0) };
            (l.txt[b.1..].to_string(), std::iter::once((0, vivo.1, vivo.2)).chain(l.tonos[i..].iter().map(|q| (q.0 - b.1 as u32, q.1, q.2))).collect::<Vec<_>>())
        };
        let mut v: Vec<Linea> = nuevo.split('\n').map(|s| Linea { txt: s.into(), tonos: vec![] }).collect();
        let l = &t[a.0];
        v[0].txt.insert_str(0, &l.txt[..a.1]);
        v[0].tonos = l.tonos.iter().filter(|q| (q.0 as usize) < a.1 || q.0 == 0).copied().collect();
        let u = v.last_mut().unwrap();
        let d = u.txt.len() as u32;
        u.txt += &cola.0;
        u.tonos.extend(cola.1.into_iter().map(|q| (q.0 + d, q.1, q.2)));
        let n = v.len();
        t.splice(a.0..=b.0, v);
        // Las líneas tocadas ya no son de ningún commit.
        let g = &mut self.git.lineas;
        if b.0 < g.len() { g.splice(a.0..=b.0, std::iter::repeat_n(u32::MAX, n)); }
        crate::carril::retocar(&mut self.marcas, a.0, b.0, n);
        self.cols = 0;
        if let Some(e) = &mut self.ed { e.version += 1; e.error = None; }
        quitado
    }
    fn cambiar(&mut self, a: Pos, b: Pos, nuevo: &str) {
        if a == b && nuevo.is_empty() { return; }
        let quitado = self.sustituir(a, b, nuevo);
        let Some(e) = &mut self.ed else { return };
        e.rehacer.clear();
        if e.guardado > e.deshacer.len() { e.guardado = usize::MAX; }
        // Lo escrito de corrido se deshace por palabras, no letra a letra.
        let une = quitado.is_empty() && nuevo.chars().count() == 1 && nuevo != "\n" && e.deshacer.len() != e.guardado;
        match e.deshacer.last_mut() {
            Some(u) if une && u.quitado.is_empty() && fin_de(u.a, &u.puesto) == a && !(nuevo != " " && u.puesto.ends_with([' ', '\n'])) => u.puesto += nuevo,
            _ => e.deshacer.push(Cambio { a, quitado, puesto: nuevo.into() }),
        }
        e.columna = None;
        self.previa = false;
        self.poner_cursor(fin_de(a, nuevo), false);
    }
    fn mover_historial(&mut self, atras: bool) {
        let Some(e) = &mut self.ed else { return };
        let Some(c) = (if atras { e.deshacer.pop() } else { e.rehacer.pop() }) else { return };
        let (sale, entra) = if atras { (&c.puesto, &c.quitado) } else { (&c.quitado, &c.puesto) };
        let (a, b, p) = (c.a, fin_de(c.a, sale), fin_de(c.a, entra));
        self.sustituir(a, b, entra);
        let e = self.ed.as_mut().unwrap();
        if atras { e.rehacer.push(c); } else { e.deshacer.push(c); }
        e.columna = None;
        // Deshecho todo, vuelve a ser lo que hay en el disco.
        if !e.sucio() { self.marcas = self.en_disco.clone(); }
        self.poner_cursor(p, false);
    }
    pub fn insertar(&mut self, s: &str) {
        if self.ed.is_none() || self.leyendo() { return; }
        let (a, b) = self.rango();
        self.cambiar(a, b, &s.replace("\r\n", "\n").replace('\r', "\n"));
    }
    pub fn cortar(&mut self) { if self.ed.is_some() && self.seleccion().is_some() { self.insertar(""); } }

    fn izquierda(&self, p: Pos, palabra: bool) -> Pos {
        let t = &self.renglon(p.0)[..p.1];
        if t.is_empty() { return if p.0 > 0 { (p.0 - 1, self.renglon(p.0 - 1).len()) } else { p }; }
        if !palabra { return (p.0, t.char_indices().next_back().unwrap().0); }
        let s = t.trim_end();
        let Some(c) = s.chars().next_back().map(clase) else { return (p.0, 0) };
        (p.0, s.trim_end_matches(|x| clase(x) == c).len())
    }
    fn derecha(&self, p: Pos, palabra: bool) -> Pos {
        let t = &self.renglon(p.0)[p.1..];
        let Some(c) = t.chars().next() else { return if p.0 + 1 < self.lineas().len() { (p.0 + 1, 0) } else { p } };
        if !palabra { return (p.0, p.1 + c.len_utf8()); }
        let s = t.trim_start_matches(|x| clase(x) == clase(c));
        let s = if clase(c) == 0 { s } else { s.trim_start() };
        (p.0, p.1 + t.len() - s.len())
    }
    /// Sube o baja filas de pantalla conservando la columna.
    fn vertical(&mut self, p: Pos, n: i32) -> Pos {
        self.al_dia();
        let k = self.filas.partition_point(|f| (f.0 as usize, f.1 as usize) <= p).saturating_sub(1);
        let ini = self.filas[k].1 as usize;
        let col = self.ed.as_ref().and_then(|e| e.columna).unwrap_or_else(|| self.renglon(p.0)[ini..p.1].chars().fold(0, |c, x| c + ancho(x, c)));
        if let Some(e) = &mut self.ed { e.columna = Some(col); }
        let q = k as i32 + n;
        if q < 0 { return (0, 0); }
        let Some(&(l, i)) = self.filas.get(q as usize) else { let u = self.lineas().len() - 1; return (u, self.renglon(u).len()) };
        let (l, i) = (l as usize, i as usize);
        let sigue = self.filas.get(q as usize + 1).filter(|f| f.0 as usize == l).map(|f| f.1 as usize);
        let t = &self.renglon(l)[i..sigue.unwrap_or(self.renglon(l).len())];
        let (mut c, mut b) = (0, i);
        for x in t.chars() {
            let a = ancho(x, c);
            // El final de una fila partida ya es el principio de la siguiente.
            if c + a > col || sigue == Some(b + x.len_utf8()) { break; }
            c += a;
            b += x.len_utf8();
        }
        (l, b)
    }
    /// Con qué se sangra este archivo.
    fn sangria(&self) -> String {
        for l in self.lineas().iter().take(2000) {
            if l.txt.starts_with('\t') { return "\t".into(); }
            let n = l.txt.len() - l.txt.trim_start_matches(' ').len();
            if n >= 2 && n < l.txt.len() && !l.txt.trim_start().starts_with('*') { return " ".repeat(if n % 4 == 0 { 4 } else { 2 }); }
        }
        "  ".into()
    }
    fn sangrar(&mut self, quita: bool) {
        let (a, b) = self.rango();
        let u = self.sangria();
        if a.0 == b.0 && !quita { self.insertar(&u); return; }
        // La última línea no cuenta si la selección termina justo en su principio.
        let fin = if b.1 == 0 && b.0 > a.0 { b.0 - 1 } else { b.0 };
        let v: Vec<String> = (a.0..=fin).map(|i| {
            let t = self.renglon(i);
            if !quita { if t.is_empty() { String::new() } else { format!("{u}{t}") } }
            else if let Some(r) = t.strip_prefix('\t') { r.into() }
            else { t[(t.len() - t.trim_start_matches(' ').len()).min(u.len().max(2))..].to_string() }
        }).collect();
        let s = v.join("\n");
        if s == self.entre((a.0, 0), (fin, self.renglon(fin).len())) { return; }
        let d = v[0].len() as i64 - self.renglon(a.0).len() as i64;
        self.cambiar((a.0, 0), (fin, self.renglon(fin).len()), &s);
        if a.0 == b.0 { let p = self.acotar((a.0, (b.1 as i64 + d).max(0) as usize)); self.poner_cursor(p, false); }
        else { self.poner_cursor((a.0, 0), false); self.poner_cursor((fin, self.renglon(fin).len()), true); }
    }
    /// Una tecla sobre un archivo editable. Devuelve si la usó.
    pub fn escribir(&mut self, k: &Key, texto: Option<&str>, ct: bool, sh: bool, al: bool) -> bool {
        if self.leyendo() { return self.tecla(k, ct); }
        if self.ed.is_none() || !matches!(self.cont, Contenido::Texto(_)) { return false; }
        let (_, p) = self.sel.unwrap_or_default();
        let (a, b) = self.rango();
        let hay = a != b;
        let pag = (self.caben() as i32 - 2).max(1);
        if let Key::Named(n) = k {
            if matches!(n, ArrowUp | ArrowDown | PageUp | PageDown) {
                if ct && matches!(n, ArrowUp | ArrowDown) { self.bajar(if *n == ArrowDown { 1.0 } else { -1.0 }); return true; }
                let q = self.vertical(p, match n { ArrowUp => -1, ArrowDown => 1, PageUp => -pag, _ => pag });
                self.poner_cursor(q, sh);
                return true;
            }
            let ir = match n {
                ArrowLeft if hay && !sh && !ct => Some(a),
                ArrowRight if hay && !sh && !ct => Some(b),
                ArrowLeft => Some(self.izquierda(p, ct)),
                ArrowRight => Some(self.derecha(p, ct)),
                Home if ct => Some((0, 0)),
                End if ct => { let u = self.lineas().len() - 1; Some((u, self.renglon(u).len())) }
                Home => { let t = self.renglon(p.0); let i = t.len() - t.trim_start().len(); Some((p.0, if p.1 == i { 0 } else { i })) }
                End => Some((p.0, self.renglon(p.0).len())),
                _ => None,
            };
            if let Some(q) = ir { if let Some(e) = &mut self.ed { e.columna = None; } self.poner_cursor(q, sh); return true; }
            match n {
                Escape => self.sel = Some((p, p)),
                Backspace | Delete => { let (a, b) = if hay { (a, b) } else if *n == Backspace { (self.izquierda(p, ct), p) } else { (p, self.derecha(p, ct)) }; self.cambiar(a, b, ""); }
                Enter => {
                    let t = &self.renglon(a.0)[..a.1];
                    let mut s = format!("\n{}", &t[..t.len() - t.trim_start().len()]);
                    if t.trim_end().ends_with(['{', '(', '[']) { s += &self.sangria(); }
                    self.insertar(&s);
                }
                NamedKey::Tab if !ct => self.sangrar(sh),
                Space if !ct && !al => self.insertar(" "),
                _ => return false,
            }
            return true;
        }
        if ct {
            let Key::Character(c) = k else { return false };
            match c.to_lowercase().as_str() {
                "z" => self.mover_historial(!sh),
                "y" => self.mover_historial(false),
                "a" => { let u = self.lineas().len() - 1; self.sel = Some(((0, 0), (u, self.renglon(u).len()))); }
                _ => return false,
            }
            return true;
        }
        let Some(t) = texto.filter(|t| !al && !t.is_empty() && !t.chars().any(|c| c.is_control())) else { return false };
        self.insertar(t);
        true
    }

    /// Guarda en el mismo archivo. Si alguien lo cambió mientras tanto, avisa antes de pisarlo.
    pub fn guardar(&mut self) -> bool {
        if !self.sucio() { return true; }
        let fecha = |r: &std::path::Path| std::fs::metadata(r).and_then(|m| m.modified()).ok();
        let ruta = self.ruta.clone();
        let mut s = self.texto();
        let Some(e) = &mut self.ed else { return true };
        if e.base.crlf { s = s.replace('\n', "\r\n"); }
        if fecha(&ruta) != e.base.fecha && !e.conflicto { e.conflicto = true; return false; }
        if let Err(x) = std::fs::write(&ruta, s) { e.error = Some(format!("No se pudo guardar: {x}")); return false; }
        e.conflicto = false;
        e.error = None;
        e.base.fecha = fecha(&ruta);
        e.guardado = e.deshacer.len();
        // Para que los autores y el historial se pongan al día.
        self.git_viejo = true;
        self.recargar();
        true
    }
    /// Descarta lo escrito y vuelve a leer el archivo.
    pub fn descartar(&mut self) { if let Some(b) = self.ed.take().map(|e| e.base) { self.ed = Some(Edicion::nueva(b)); } self.marcas = self.en_disco.clone(); self.recargar(); }
    /// Si otro programa cambió el archivo y aquí no hay nada pendiente, se vuelve a leer.
    pub fn mirar_disco(&mut self) {
        let Some(e) = self.ed.as_ref().filter(|e| !e.sucio()) else { return };
        if std::fs::metadata(&self.ruta).and_then(|m| m.modified()).ok() != e.base.fecha { self.git_viejo = true; self.recargar(); }
    }
    pub fn recibir_texto(&mut self, v: Vec<Linea>, base: Option<Base>) {
        if self.sucio() { return; }
        let igual = self.ed.is_some() && base.is_some() && v.len() == self.lineas().len() && v.iter().zip(self.lineas()).all(|(a, b)| a.txt == b.txt);
        self.cont = Contenido::Texto(v);
        self.lector.olvidar();
        self.cols = 0;
        match (base, &mut self.ed) {
            (Some(b), Some(e)) if igual => e.base = b,
            (b, _) => self.ed = b.map(Edicion::nueva),
        }
        if self.ed.is_some() { let s = self.sel.unwrap_or_default(); self.sel = Some((self.acotar(s.0), self.acotar(s.1))); self.linea = self.sel.map(|s| s.1.0); }
    }

    /// Vuelve a colorear un momento después de escribir, sin bloquear el teclado.
    pub fn tintar(&mut self, id: u32, prox: &Proxy) {
        let Some(e) = &mut self.ed else { return };
        if e.pintando || e.pintada == e.version { return; }
        e.pintando = true;
        let prox = prox.clone();
        let _ = std::thread::Builder::new().name("tinta".into()).spawn(move || { std::thread::sleep(Duration::from_millis(220)); let _ = prox.send_event(Aviso::Vista(id, 0, Box::new(Parte::Tinta))); });
    }
    pub fn tinta(&mut self, id: u32, prox: &Proxy) {
        let s = self.texto();
        let Some(e) = self.ed.as_ref().filter(|e| e.pintando) else { return };
        let (n, r, prox) = (e.version, self.ruta.clone(), prox.clone());
        let _ = std::thread::Builder::new().name("tinta".into()).spawn(move || { let _ = prox.send_event(Aviso::Vista(id, 0, Box::new(Parte::Tonos(n, colorear_codigo(&s, &r.to_string_lossy()).unwrap_or_default())))); });
    }
    pub fn tenida(&mut self, n: u64, v: Vec<Linea>, id: u32, prox: &Proxy) {
        let Some(e) = &mut self.ed else { return };
        e.pintando = false;
        e.pintada = n;
        if e.version == n { for (l, x) in self.hojas().iter_mut().zip(v) { if l.txt == x.txt { l.tonos = x.tonos; } } }
        self.tintar(id, prox);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn v(s: &str) -> Vista {
        let mut v = Vista::nueva("/no/existe.txt".into(), None, false);
        v.recibir_texto(s.split('\n').map(|l| Linea { txt: l.into(), tonos: vec![(0, 2, 0)] }).collect(), Some(Base::default()));
        v.ult = 10;
        v
    }
    fn t(v: &mut Vista, k: NamedKey, ct: bool, sh: bool) { v.escribir(&Key::Named(k), None, ct, sh, false); }
    fn e(v: &mut Vista, s: &str) { for c in s.chars() { let s = c.to_string(); v.escribir(&Key::Character(s.as_str().into()), Some(&s), false, false, false); } }
    #[test]
    fn escribe_y_deshace() {
        let mut q = v("fn a() {\n  uno\n}\n");
        t(&mut q, End, false, false);
        t(&mut q, Enter, false, false);
        e(&mut q, "ñandú x");
        assert_eq!(q.texto(), "fn a() {\n  ñandú x\n  uno\n}\n");
        assert!(q.sucio());
        t(&mut q, Backspace, true, false);
        t(&mut q, Backspace, false, false);
        assert_eq!(q.texto(), "fn a() {\n  ñandú\n  uno\n}\n");
        for _ in 0..10 { q.escribir(&Key::Character("z".into()), None, true, false, false); }
        assert_eq!(q.texto(), "fn a() {\n  uno\n}\n");
        assert!(!q.sucio());
        for _ in 0..10 { q.escribir(&Key::Character("y".into()), None, true, false, false); }
        assert_eq!(q.texto(), "fn a() {\n  ñandú\n  uno\n}\n");
    }
    #[test]
    fn seleccion_y_sangria() {
        let mut q = v("  a\n  b\nc");
        t(&mut q, ArrowDown, false, true);
        t(&mut q, ArrowRight, false, true);
        t(&mut q, NamedKey::Tab, false, false);
        assert_eq!(q.texto(), "    a\n    b\nc");
        t(&mut q, NamedKey::Tab, false, true);
        q.escribir(&Key::Character("a".into()), None, true, false, false);
        q.insertar("x\r\ny");
        assert_eq!(q.texto(), "x\ny");
        t(&mut q, Home, true, false);
        t(&mut q, Delete, false, false);
        t(&mut q, Delete, false, false);
        assert_eq!(q.texto(), "y");
    }
    #[test]
    fn filas_partidas() {
        let mut q = v("0123456789abcdefghij\nfin");
        t(&mut q, ArrowDown, false, false);
        assert_eq!(q.sel.unwrap().1, (0, 10));
        t(&mut q, ArrowDown, false, false);
        assert_eq!(q.sel.unwrap().1, (1, 0));
        t(&mut q, ArrowUp, false, false);
        assert_eq!(q.sel.unwrap().1, (0, 10));
    }
    #[test]
    fn guarda_sin_pisar() {
        let p = std::env::temp_dir().join(format!("tlu-editar-{}.txt", std::process::id()));
        std::fs::write(&p, "a\r\nb\r\n").unwrap();
        let (c, b) = crate::visor::leer_texto(&p);
        let Contenido::Texto(l) = c else { panic!() };
        let mut q = Vista::nueva(p.clone(), None, false);
        q.recibir_texto(l, b);
        e(&mut q, "x");
        assert!(q.guardar() && !q.sucio());
        assert_eq!(std::fs::read(&p).unwrap(), b"xa\r\nb\r\n");
        // Otro programa lo cambia: el primer intento avisa y no lo toca.
        std::fs::write(&p, "otro").unwrap();
        std::fs::File::options().write(true).open(&p).unwrap().set_modified(SystemTime::UNIX_EPOCH).unwrap();
        e(&mut q, "y");
        assert!(!q.guardar());
        assert_eq!(std::fs::read(&p).unwrap(), b"otro");
        assert!(q.guardar());
        assert_eq!(std::fs::read(&p).unwrap(), b"xya\r\nb\r\n");
        std::fs::remove_file(&p).unwrap();
    }
}
