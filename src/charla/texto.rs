//! De Markdown a renglones ya medidos, listos para dibujar y para seleccionar con el ratón.
use crate::fuentes::{MONO, UI, UI_B};
use std::path::PathBuf;

/// Cuánto avanza una letra: cara, tamaño en píxeles y letra.
pub type Medir<'a> = &'a mut dyn FnMut(u8, f32, char) -> f32;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tono { Texto, Tenue, Apagado, Acento, Azul, Verde, Rojo, /** Dentro de una caja de código: para `Tema::tono`. */ Codigo(u8) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Estilo { pub cara: u8, pub tam: f32, pub tono: Tono, /** Su número en `Hoja::enlaces`. */ pub enlace: Option<u16>, pub codigo: bool }
pub const LETRA: f32 = 13.5;
impl Estilo {
    pub fn de(cara: u8, tam: f32, tono: Tono) -> Self { Estilo { cara, tam, tono, enlace: None, codigo: false } }
    pub fn normal() -> Self { Self::de(UI, LETRA, Tono::Texto) }
}
#[derive(Debug)]
pub struct Trozo { pub x: f32, pub w: f32, pub e: Estilo, pub t: String }
/// `sigue`: lo que va entre este renglón y el siguiente al copiar.
#[derive(Debug)]
pub struct Linea { pub y: i32, pub h: i32, pub base: i32, pub trozos: Vec<Trozo>, pub sigue: &'static str }
impl Linea {
    pub fn letras(&self) -> usize { self.trozos.iter().map(|t| t.t.chars().count()).sum() }
    /// Dónde cae en horizontal la letra número `n`.
    pub fn x_de(&self, n: usize, s: f32, m: Medir) -> f32 {
        let mut k = 0;
        let mut x = self.trozos.first().map_or(0.0, |t| t.x);
        for t in &self.trozos { x = t.x; for c in t.t.chars() { if k == n { return x; } x += m(t.e.cara, t.e.tam * s, c); k += 1; } }
        x
    }
    /// La letra más cercana a esa posición.
    pub fn letra_en(&self, px: f32, s: f32, m: Medir) -> usize {
        let mut k = 0;
        for (i, t) in self.trozos.iter().enumerate() { let mut x = t.x; let mut letras = t.t.chars().peekable(); while let Some(c) = letras.next() {
            let mut a = m(t.e.cara, t.e.tam * s, c);
            // La última llega hasta el trozo siguiente, igual que se pinta: tras la viñeta de una lista hay un hueco.
            if letras.peek().is_none() && let Some(q) = self.trozos.get(i + 1) { a = q.x - x; }
            if px < x + a / 2.0 { return k; } x += a; k += 1;
        } }
        k
    }
}
#[derive(Debug, PartialEq)]
pub enum Adorno { /** Caja de código, y su texto en `Hoja::codigos`. */ Codigo(usize), Cita, Raya, Celda, Foto(PathBuf) }
#[derive(Default, Debug)]
pub struct Hoja { pub lineas: Vec<Linea>, pub adornos: Vec<((i32, i32, i32, i32), Adorno)>, pub enlaces: Vec<String>, pub codigos: Vec<String>, pub h: i32 }

impl Hoja {
    /// De lo escrito como código, solo se puede tocar lo que `existe`, que da su ruta completa.
    pub fn rutas(&mut self, existe: &mut dyn FnMut(&str) -> Option<String>) {
        let mut vistos: std::collections::HashMap<u16, bool> = Default::default();
        for t in self.lineas.iter_mut().flat_map(|l| &mut l.trozos).filter(|t| t.e.codigo) {
            let Some(n) = t.e.enlace else { continue };
            let u = &mut self.enlaces[n as usize];
            if *vistos.entry(n).or_insert_with(|| existe(u).map(|r| *u = r).is_some()) { t.e.tono = Tono::Acento; } else { t.e.enlace = None; }
        }
    }
}
fn parece_ruta(t: &str) -> bool { t.len() < 400 && (t.contains('/') || cfg!(windows) && t.contains('\\')) && !t.contains("://") && t.contains(char::is_alphanumeric) }

type Tramo = (String, Estilo);
/// Reparte en renglones por los espacios. `x`: dónde empiezan; `alto`: el de cada uno.
fn fluir(h: &mut Hoja, p: &[Tramo], x: f32, ancho: f32, alto: i32, s: f32, fin: &'static str, m: Medir) {
    let c: Vec<(char, usize, f32)> = p.iter().enumerate().flat_map(|(i, (t, e))| t.chars().filter(|c| !c.is_control()).map(move |c| (c, i, e.cara, e.tam)).collect::<Vec<_>>()).map(|(c, i, cara, tam)| (c, i, m(cara, tam * s, c))).collect();
    let mut i = 0;
    loop {
        let (mut j, mut a, mut esp) = (i, 0.0, None);
        while j < c.len() && (a + c[j].2 <= ancho || j == i) { if c[j].0 == ' ' { esp = Some(j); } a += c[j].2; j += 1; }
        // Una palabra que no cabe pasa entera al siguiente, salvo que ella sola sea más ancha que todo.
        let hasta = if j == c.len() || c[j].0 == ' ' { j } else { esp.filter(|e| *e > i && c[i..*e].iter().any(|q| q.0 != ' ')).unwrap_or(j) };
        let (mut trozos, mut px): (Vec<Trozo>, f32) = (vec![], x);
        let mut de = usize::MAX;
        for q in &c[i..hasta] {
            if q.1 != de { de = q.1; trozos.push(Trozo { x: px, w: 0.0, e: p[de].1, t: String::new() }); }
            let u = trozos.last_mut().unwrap();
            u.t.push(q.0);
            u.w += q.2;
            px += q.2;
        }
        i = hasta;
        let mut espacio = false;
        while i < c.len() && c[i].0 == ' ' { i += 1; espacio = true; }
        let acaba = i >= c.len();
        h.lineas.push(Linea { y: h.h, h: alto, base: (alto as f32 * 0.5 + LETRA * 0.36 * s).round() as i32, trozos, sigue: if acaba { fin } else if espacio { " " } else { "" } });
        h.h += alto;
        if acaba { return; }
    }
}
/// Negritas, código y enlaces dentro de un renglón.
fn dentro(h: &mut Hoja, t: &str, e: Estilo) -> Vec<Tramo> {
    let mut v: Vec<Tramo> = vec![];
    let mut suelto = String::new();
    let mut neg = false;
    let mut r = t;
    let mut antes = ' ';
    let est = |neg: bool| if neg { Estilo { cara: UI_B, ..e } } else { e };
    while let Some(c) = r.chars().next() {
        let resto = &r[c.len_utf8()..];
        let mut sale = |v: &mut Vec<Tramo>, neg: bool| if !suelto.is_empty() { v.push((std::mem::take(&mut suelto), est(neg))); };
        match c {
            '\\' if resto.starts_with(|c: char| c.is_ascii_punctuation()) => { suelto.push(resto.as_bytes()[0] as char); r = &resto[1..]; antes = 'x'; continue; }
            '`' => {
                let n = r.len() - r.trim_start_matches('`').len();
                if let Some(q) = r[n..].find(&r[..n]) { sale(&mut v, neg); let k = r[n..n + q].trim(); let ruta = parece_ruta(k).then(|| { h.enlaces.push(k.into()); h.enlaces.len() as u16 - 1 }); v.push((if k.is_empty() { r[n..n + q].into() } else { k.into() }, Estilo { cara: MONO, tam: e.tam - 1.0, codigo: true, enlace: ruta, ..e })); r = &r[2 * n + q..]; antes = 'x'; continue; }
            }
            '*' if resto.starts_with('*') && (neg || resto[1..].contains("**")) => { sale(&mut v, neg); neg = !neg; r = &resto[1..]; continue; }
            // Las cursivas se quedan en letra normal, sin los asteriscos.
            '*' if resto.starts_with(|c: char| !c.is_whitespace() && c != '*') && !antes.is_alphanumeric() => if let Some(q) = resto.find('*').filter(|q| !resto[..*q].ends_with(' ')) { suelto.push_str(&resto[..q]); r = &resto[q + 1..]; antes = 'x'; continue; },
            // Una imagen que no se puede ver queda como enlace, sin su marca.
            '!' if resto.starts_with('[') && enlace(resto).is_some() => { r = resto; continue; }
            '[' => if let Some((txt, url, k)) = enlace(r) {
                sale(&mut v, neg);
                h.enlaces.push(url);
                v.push((txt.replace(['`', '*'], ""), Estilo { tono: Tono::Acento, enlace: Some(h.enlaces.len() as u16 - 1), ..est(neg) }));
                r = &r[k..];
                antes = 'x';
                continue;
            },
            'h' if !antes.is_alphanumeric() && (r.starts_with("https://") || r.starts_with("http://")) => {
                let u = r.split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '`' | '*' | '|')).next().unwrap_or(r);
                let mut u = u.trim_end_matches(['.', ',', ';', ':', '!', '?', '\'']);
                if u.ends_with(')') && !u.contains('(') { u = u.trim_end_matches(')'); }
                sale(&mut v, neg);
                h.enlaces.push(u.into());
                v.push((u.into(), Estilo { tono: Tono::Acento, enlace: Some(h.enlaces.len() as u16 - 1), ..est(neg) }));
                r = &r[u.len()..];
                antes = 'x';
                continue;
            }
            _ => {}
        }
        suelto.push(c);
        antes = c;
        r = resto;
    }
    if !suelto.is_empty() { v.push((suelto, est(neg))); }
    v
}
/// `[texto](destino)`: el texto, el destino y cuánto ocupa.
fn enlace(r: &str) -> Option<(String, String, usize)> {
    let a = r.find("](").filter(|a| !r[..*a].contains('\n'))?;
    let mut hondo = 1;
    let b = r[a + 2..].find(|c| { match c { '(' => hondo += 1, ')' => hondo -= 1, _ => {} } hondo == 0 })? + a + 2;
    let u = r[a + 2..b].trim().split(" \"").next().unwrap_or_default().trim_matches(['<', '>']);
    (a > 1 && !u.is_empty()).then(|| (r[1..a].into(), u.into(), b + 1))
}
fn celdas(l: &str) -> Vec<String> { l.trim().trim_start_matches('|').trim_end_matches('|').replace("\\|", "\u{1}").split('|').map(|c| c.trim().replace('\u{1}', "|")).collect() }
fn es_raya_de_tabla(l: &str) -> bool { l.contains('-') && l.contains('|') && l.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')) }

/// Una línea de código, partida donde cambia el color.
fn tenido(l: &crate::visor::Linea) -> Vec<Tramo> {
    let mut v = vec![];
    let (mut a, mut e) = (0, Estilo::de(MONO, 12.5, Tono::Codigo(crate::tinta::TEXTO)));
    for &(b, c, n) in &l.tonos {
        if b as usize > a { v.push((l.txt[a..b as usize].into(), e)); }
        (a, e) = (b as usize, Estilo::de(MONO + n, 12.5, Tono::Codigo(c)));
    }
    v.push((l.txt[a..].into(), e));
    v
}
/// Una respuesta entera. `foto`: el tamaño con que se verá una imagen del equipo, si es una.
pub fn componer(t: &str, ancho: f32, s: f32, foto: &mut dyn FnMut(&str) -> Option<(PathBuf, i32, i32)>, m: Medir) -> Hoja { componer_con(t, ancho, s, &CHICOS, foto, m) }
/// Títulos de primer, segundo y tercer nivel: letra, alto del renglón y aire de encima.
type Titulos = [(f32, f32, f32); 3];
const CHICOS: Titulos = [(18.0, 28.0, 5.0), (16.0, 26.0, 5.0), (14.0, 23.0, 5.0)];
/// Los de un documento.
pub const GRANDES: Titulos = [(25.0, 36.0, 12.0), (19.5, 30.0, 14.0), (15.5, 25.0, 8.0)];
pub fn componer_con(t: &str, ancho: f32, s: f32, titulos: &Titulos, foto: &mut dyn FnMut(&str) -> Option<(PathBuf, i32, i32)>, m: Medir) -> Hoja {
    let mut h = Hoja::default();
    let p = |v: f32| (v * s).round() as i32;
    let alto = p(21.0);
    let ls: Vec<&str> = t.lines().collect();
    let mut i = 0;
    let mut hueco = false;
    while i < ls.len() {
        let l = ls[i].trim_end();
        let u = l.trim_start();
        let sangra = l.len() - u.len();
        if u.is_empty() { hueco = true; i += 1; continue; }
        if std::mem::take(&mut hueco) && !h.lineas.is_empty() { h.h += p(9.0); if let Some(l) = h.lineas.last_mut() { l.sigue = "\n\n"; } }
        // Código: en su caja, con la letra de la terminal.
        if let Some(marca) = ["```", "~~~"].into_iter().find(|q| u.starts_with(q)) {
            let mut c = vec![];
            let lenguaje = u.trim_start_matches(&marca[..1]);
            i += 1;
            while i < ls.len() && !ls[i].trim_start().starts_with(marca) { let q = ls[i]; c.push(q.get(sangra..).filter(|_| q[..sangra].trim().is_empty()).unwrap_or(q).replace('\t', "    ")); i += 1; }
            i += 1;
            let y = h.h;
            h.h += p(9.0);
            let todo = c.join("\n");
            let tintas = crate::tinta::bloque(&todo, lenguaje);
            for (k, q) in c.iter().enumerate() {
                let p0 = match &tintas { Some(v) => tenido(&v[k]), None => vec![(q.clone(), Estilo::de(MONO, 12.5, Tono::Texto))] };
                fluir(&mut h, &p0, p(12.0) as f32, ancho - p(24.0) as f32, p(18.0), s, "\n", m);
            }
            h.h += p(9.0);
            h.codigos.push(todo);
            let n = h.codigos.len() - 1;
            h.adornos.push(((0, y, ancho as i32, h.h - y), Adorno::Codigo(n)));
            h.h += p(4.0);
            continue;
        }
        if u.starts_with('|') && ls.get(i + 1).is_some_and(|l| es_raya_de_tabla(l)) {
            let mut filas = vec![celdas(u)];
            i += 2;
            while i < ls.len() && ls[i].trim_start().starts_with('|') { filas.push(celdas(ls[i])); i += 1; }
            tabla(&mut h, &filas, ancho, s, m);
            h.h += p(4.0);
            continue;
        }
        i += 1;
        if u.len() >= 3 && ["-", "*", "_"].iter().any(|c| u.replace([' '], "").replace(c, "").is_empty()) { h.adornos.push(((0, h.h + p(6.0), ancho as i32, 1), Adorno::Raya)); h.h += p(13.0); continue; }
        if u.starts_with("![") { if let Some((_, r, n)) = enlace(&u[1..]) { if n + 1 == u.len() { if let Some((ruta, w, a)) = foto(&r) { h.adornos.push(((0, h.h + p(3.0), w, a), Adorno::Foto(ruta))); h.h += a + p(8.0); continue; } } } }
        let tit = u.trim_start_matches('#');
        if tit.len() < u.len() && u.len() - tit.len() <= 6 && tit.starts_with(' ') {
            let (tam, al, aire) = titulos[(u.len() - tit.len()).min(3) - 1];
            if !h.lineas.is_empty() { h.h += p(aire); }
            let de = h.lineas.len();
            let v = dentro(&mut h, tit.trim().trim_end_matches('#').trim_end(), Estilo::de(UI_B, tam, Tono::Texto));
            fluir(&mut h, &v, 0.0, ancho, p(al), s, "\n", m);
            // Los del chat ya van bien con el renglón de siempre.
            if tam > 19.0 { for l in &mut h.lineas[de..] { l.base += ((tam - LETRA) * 0.36 * s) as i32; } }
            h.h += p(2.0);
            continue;
        }
        if let Some(q) = u.strip_prefix('>') {
            let y = h.h;
            let v = dentro(&mut h, q.trim(), Estilo::de(UI, LETRA, Tono::Tenue));
            fluir(&mut h, &v, p(14.0) as f32, ancho - p(14.0) as f32, alto, s, "\n", m);
            h.adornos.push(((0, y, p(3.0), h.h - y), Adorno::Cita));
            continue;
        }
        // Listas: la marca cuelga y el texto queda alineado.
        let num = u.bytes().take_while(u8::is_ascii_digit).count();
        let (marca, resto) = if let Some(r) = ["- ", "* ", "+ "].iter().find_map(|m| u.strip_prefix(m)) {
            match r.get(..4) { Some("[ ] ") => ("☐".to_string(), &r[4..]), Some("[x] " | "[X] ") => ("☑".to_string(), &r[4..]), _ => ("•".to_string(), r) }
        } else if num > 0 && num < 4 && (u[num..].starts_with(". ") || u[num..].starts_with(") ")) { (format!("{}.", &u[..num]), &u[num + 2..]) } else { (String::new(), u) };
        let nivel = (sangra / 2).min(6) as f32 * 16.0 * s;
        if marca.is_empty() {
            let v = dentro(&mut h, resto, Estilo::normal());
            let x = if sangra >= 2 && matches!(h.lineas.last(), Some(l) if l.trozos.first().is_some_and(|t| t.x > 0.0 || matches!(t.t.as_str(), "•" | "☐" | "☑"))) { nivel.max(18.0 * s) } else { 0.0 };
            fluir(&mut h, &v, x, ancho - x, alto, s, "\n", m);
        } else {
            let e = Estilo::de(UI, LETRA, Tono::Tenue);
            let w: f32 = marca.chars().map(|c| m(UI, LETRA * s, c)).sum();
            let x = nivel + (w + 7.0 * s).max(18.0 * s);
            let v = dentro(&mut h, resto, Estilo::normal());
            let k = h.lineas.len();
            fluir(&mut h, &v, x, ancho - x, alto, s, "\n", m);
            h.lineas[k].trozos.insert(0, Trozo { x: nivel, w, e, t: format!("{marca} ") });
            h.h += p(2.0);
        }
    }
    h
}
fn tabla(h: &mut Hoja, filas: &[Vec<String>], ancho: f32, s: f32, m: Medir) {
    let p = |v: f32| (v * s).round() as i32;
    let n = filas.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let aire = p(9.0) as f32;
    let est = |f: usize| Estilo::de(if f == 0 { UI_B } else { UI }, 12.5, Tono::Texto);
    let mut anchos = vec![0f32; n];
    for (f, c) in filas.iter().enumerate() { for (j, t) in c.iter().enumerate() { let w: f32 = dentro(&mut Hoja::default(), t, est(f)).iter().flat_map(|(t, e)| t.chars().map(|c| (c, *e)).collect::<Vec<_>>()).map(|(c, e)| m(e.cara, e.tam * s, c)).sum(); anchos[j] = anchos[j].max(w + 2.0 * aire + 1.0); } }
    // Si no caben, las angostas se respetan y las anchas se reparten lo que queda.
    let total: f32 = anchos.iter().sum();
    if total > ancho {
        let justo = ancho / n as f32;
        let chicas: f32 = anchos.iter().filter(|w| **w <= justo).sum();
        let grandes: f32 = anchos.iter().filter(|w| **w > justo).sum();
        for w in &mut anchos { if *w > justo { *w = (*w / grandes * (ancho - chicas)).max(2.0 * aire + p(20.0) as f32); } }
    }
    for (f, c) in filas.iter().enumerate() {
        let (y, mut x, mut baja) = (h.h, 0.0, h.h);
        for (j, w) in anchos.iter().enumerate() {
            h.h = y + p(4.0);
            let v = dentro(h, c.get(j).map_or("", |t| t), est(f));
            fluir(h, &v, x + aire, w - 2.0 * aire, p(19.0), s, if j + 1 == n { "\n" } else { "\t" }, m);
            baja = baja.max(h.h + p(4.0));
            x += w;
        }
        h.h = baja;
        let mut x = 0.0;
        for w in &anchos { h.adornos.push(((x as i32, y, (x + w) as i32 - x as i32 + 1, baja - y + 1), Adorno::Celda)); x += w; }
    }
    h.h += 1;
}
/// Texto tal cual, sin Markdown.
pub fn plano(t: &str, ancho: f32, e: Estilo, alto: i32, s: f32, m: Medir) -> Hoja {
    con_azul(t, &[], ancho, e, alto, s, m)
}
/// Lo mismo, con esos trozos en azul: desde y hasta dónde.
pub fn con_azul(t: &str, azul: &[(usize, usize, String)], ancho: f32, e: Estilo, alto: i32, s: f32, m: Medir) -> Hoja {
    let (mut h, mut ini) = (Hoja::default(), 0);
    for l in t.split_inclusive('\n') {
        let (mut i, fin) = (ini, ini + l.lines().next().unwrap_or_default().len());
        let mut v: Vec<Tramo> = vec![];
        for &(a, b, ref ve) in azul.iter().filter(|q| q.0 >= ini && q.1 <= fin) {
            v.push((t[i..a].replace('\t', "    "), e));
            v.push((ve.clone(), Estilo { tono: Tono::Azul, ..e }));
            i = b;
        }
        v.push((t[i..fin].replace('\t', "    "), e));
        fluir(&mut h, &v, 0.0, ancho, alto, s, "\n", m);
        ini += l.len();
    }
    h
}
/// Lo seleccionado, de una letra a otra: (renglón, letra).
pub fn copiar(h: &Hoja, a: (usize, usize), b: (usize, usize)) -> String {
    let mut r = String::new();
    for (i, l) in h.lineas.iter().enumerate().take(b.0 + 1).skip(a.0) {
        let desde = if i == a.0 { a.1 } else { 0 };
        let hasta = if i == b.0 { b.1 } else { usize::MAX };
        r.extend(l.trozos.iter().flat_map(|t| t.t.chars()).enumerate().filter(|(k, _)| *k >= desde && *k < hasta).map(|q| q.1));
        if i < b.0 { r.push_str(l.sigue); }
    }
    r
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn ver(t: &str, ancho: f32) -> Hoja { componer(t, ancho, 1.0, &mut |r| r.ends_with(".png").then(|| (r.into(), 40, 30)), &mut |_, _, _| 10.0) }
    fn todo(h: &Hoja) -> String { let n = h.lineas.len() - 1; copiar(h, (0, 0), (n, usize::MAX)) }
    #[test]
    fn direcciones_en_azul() {
        let t = "ve\r\nmira /f/a.png ya";
        let h = con_azul(t, &[(9, 17, t[9..17].into())], 999.0, Estilo::normal(), 20, 1.0, &mut |_, _, _| 10.0);
        assert_eq!(h.lineas[1].trozos.iter().map(|q| (q.t.as_str(), q.e.tono == Tono::Azul)).collect::<Vec<_>>(), [("mira ", false), ("/f/a.png", true), (" ya", false)]);
        assert_eq!(todo(&h), "ve\nmira /f/a.png ya");
    }
    #[test]
    fn parte_por_palabras() {
        let h = ver("uno dos tres", 80.0);
        assert_eq!(h.lineas.iter().map(|l| l.trozos[0].t.as_str()).collect::<Vec<_>>(), ["uno dos", "tres"]);
        // Al copiar vuelve a ser un solo renglón; una palabra larga no gana espacios.
        assert_eq!(todo(&h), "uno dos tres");
        assert_eq!(todo(&ver("abcdefghijklmnop", 80.0)), "abcdefghijklmnop");
        assert_eq!(copiar(&h, (0, 4), (1, 2)), "dos tr");
    }
    #[test]
    fn entiende_markdown() {
        let h = ver("# T\n**a** `b` *c* 2 * 3 * 4 [x](https://e.com/a_(b)) y https://f.com.\n\n- [x] h\n1. n\n![i](/a.png)\n---\n```rs\n  k\n```\n> q", 900.0);
        assert_eq!(todo(&h), "T\na b c 2 * 3 * 4 x y https://f.com.\n\n☑ h\n1. n\n  k\nq");
        assert_eq!(h.enlaces, ["https://e.com/a_(b)", "https://f.com"]);
        assert_eq!(h.codigos, ["  k"]);
        assert!(h.adornos.iter().any(|a| matches!(&a.1, Adorno::Foto(r) if r.ends_with("a.png"))));
        assert_eq!(todo(&ver("ve ![la foto](/no.gif) ya", 900.0)), "ve la foto ya");
        // Marcas sin pareja y cosas a medio escribir se quedan como están.
        for t in ["a ` b", "**a", "[x](", "[]()", "\\", "| a |", "```", "ñ*ñ", "![", "*"] { ver(t, 200.0); }
        assert_eq!(todo(&ver("a ` b ** c", 900.0)), "a ` b ** c");
    }
    #[test]
    fn el_codigo_lleva_colores() {
        use crate::tinta::{COMENTARIO, SIGNO, TEXTO};
        let t = "```js\nlet ñ = 1; // hola\n\n  ya\n```";
        let h = ver(t, 900.0);
        let v: Vec<_> = h.lineas[0].trozos.iter().map(|q| (q.t.as_str(), q.e.tono)).collect();
        assert_eq!(v, [("let ", Tono::Codigo(5)), ("ñ ", Tono::Codigo(TEXTO)), ("= ", Tono::Codigo(SIGNO)), ("1", Tono::Codigo(9)), ("; ", Tono::Codigo(SIGNO)), ("// hola", Tono::Codigo(COMENTARIO))]);
        // Copiar da lo mismo con colores o sin ellos, también si el renglón se parte.
        for a in [900.0, 90.0] { assert_eq!(todo(&ver(t, a)), todo(&ver(&t.replace("js", ""), a))); }
        assert_eq!(h.codigos, ["let ñ = 1; // hola\n\n  ya"]);
        assert!(ver("```\nlet a\n```", 900.0).lineas[0].trozos.iter().all(|q| q.e.tono == Tono::Texto), "sin decir el lenguaje, sin colores");
    }
    #[test]
    fn rutas_en_codigo() {
        let mut h = ver("Está en `~/a b/c`, no en `x/y`, `ls` ni `/`", 100.0);
        h.rutas(&mut |r| (r == "~/a b/c").then(|| "/casa/a b/c".into()));
        let v: Vec<_> = h.lineas.iter().flat_map(|l| &l.trozos).filter(|t| t.e.codigo).map(|t| (t.t.as_str(), t.e.enlace.map(|n| h.enlaces[n as usize].as_str()))).collect();
        // Partida en dos renglones, los dos trozos llevan al mismo sitio.
        assert_eq!(v, [("~/a b/c", Some("/casa/a b/c")), ("x/y", None), ("ls", None), ("/", None)]);
    }
    #[test]
    fn tablas_que_caben() {
        let h = ver("| a | b |\n|---|:-:|\n| 1 | dos tres cuatro cinco seis siete |\n| solo |", 260.0);
        assert!(todo(&h).starts_with("a\tb\n1\t"));
        assert!(h.adornos.iter().all(|a| a.0.0 + a.0.2 <= 262));
    }
}
