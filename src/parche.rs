//! Los cambios de un commit, a la manera de GitHub: cabecera, lista de archivos y cada archivo en su
//! tarjeta con dos columnas de números, fondo verde o rojo y el trozo exacto que cambió más marcado.
//! También la ventanita que asoma al pasar por un commit.
use crate::app::{Accion, App, Rect, dentro};
use crate::iconos::Icono;
use crate::interfaz::Grafico;
use crate::lienzo::{Lienzo, mezclar};
use crate::visor::{Boton, CAMBIOS, Contenido, Linea, Vista, colorear_codigo, cuando, git, pintar_letras};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tipo { Cabeza(u8), Cuerpo, Indice, Hueco, Nombre(u8), Trozo, Igual, Mas, Menos, Nota }
#[derive(Clone, Copy, Debug)]
pub struct Meta { pub tipo: Tipo, pub arch: u32, a: u32, b: u32, /** bytes que de verdad cambiaron */ marca: (u32, u32) }
#[derive(Clone, Debug)]
pub struct Arch { pub ruta: String, antes: Option<String>, estado: char, mas: u32, menos: u32 }
#[derive(Default)]
pub struct Parche { pub titulo: String, autor: String, fecha: String, t: u64, sha: String, raiz: PathBuf, pub archs: Vec<Arch>, pub metas: Vec<Meta>, pub plegados: HashSet<u32>, /** si no es `None`, solo se ve ese archivo */ pub solo: Option<u32> }
impl Parche {
    pub fn oculta(&self, i: usize) -> bool {
        let m = &self.metas[i];
        match self.solo { Some(s) => m.arch != s || matches!(m.tipo, Tipo::Indice | Tipo::Nombre(_) | Tipo::Hueco), None => self.plegados.contains(&m.arch) && !matches!(m.tipo, Tipo::Nombre(_) | Tipo::Indice) }
    }
    fn total(&self) -> (u32, u32) { self.archs.iter().fold((0, 0), |s, a| (s.0 + a.mas, s.1 + a.menos)) }
}

/// Trozo distinto entre dos líneas: lo que queda al quitar el principio y el final comunes.
fn distinto(a: &str, b: &str) -> Option<((u32, u32), (u32, u32))> {
    let p: usize = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).map(|(x, _)| x.len_utf8()).sum();
    let s: usize = a[p..].chars().rev().zip(b[p..].chars().rev()).take_while(|(x, y)| x == y).map(|(x, _)| x.len_utf8()).sum();
    // Si casi no se parecen, marcarlo todo no ayuda.
    if a[..p].trim().len() + a[a.len() - s..].trim().len() < a.trim().len().max(b.trim().len()) / 3 { return None; }
    Some(((p as u32, (a.len() - s) as u32), (p as u32, (b.len() - s) as u32)))
}
/// Lee la salida de `git diff` y añade archivos y líneas.
fn partir(t: &str, p: &mut Parche, v: &mut Vec<Linea>) {
    let pon = |p: &mut Parche, v: &mut Vec<Linea>, tipo, arch, a, b, s: &str| { p.metas.push(Meta { tipo, arch, a, b, marca: (0, 0) }); v.push(Linea { txt: s.into(), tonos: vec![] }); };
    let (mut a, mut b, mut fa, mut fb) = (0u32, 0u32, 0u32, 0u32);
    let mut n = u32::MAX;
    let mut parche = false;
    for l in t.lines().take(60_000) {
        if fa == 0 && fb == 0 && l.starts_with("diff --git ") {
            n = p.archs.len() as u32;
            // «a/ruta b/ruta»: las dos mitades son iguales salvo que se renombre, y entonces hay líneas aparte.
            let r = &l[11..];
            let r = r.get(r.len() / 2 + 3..).unwrap_or(r);
            p.archs.push(Arch { ruta: r.into(), antes: None, estado: 'M', mas: 0, menos: 0 });
            pon(p, v, Tipo::Hueco, n, 0, 0, "");
            pon(p, v, Tipo::Nombre(0), n, 0, 0, "");
            pon(p, v, Tipo::Nombre(1), n, 0, 0, "");
            parche = false;
            continue;
        }
        let Some(ar) = p.archs.last_mut().filter(|_| n != u32::MAX) else { continue };
        if fa == 0 && fb == 0 {
            if let Some(h) = l.strip_prefix("@@ -") {
                let num = |s: &str| { let mut x = s.split(','); let i = x.next().and_then(|x| x.parse().ok()).unwrap_or(0u32); (i, x.next().and_then(|x| x.parse().ok()).unwrap_or(1u32)) };
                let mut x = h.splitn(4, ' ');
                (a, fa) = num(x.next().unwrap_or(""));
                (b, fb) = num(x.next().unwrap_or("").trim_start_matches('+'));
                let ctx = x.nth(1).unwrap_or("").trim();
                // El primer trozo desde la línea 1 no necesita separador.
                if parche || a > 1 || !ctx.is_empty() { pon(p, v, Tipo::Trozo, n, a, b, ctx); }
                parche = true;
            }
            else if l.starts_with("new file") { ar.estado = 'A'; }
            else if l.starts_with("deleted file") { ar.estado = 'D'; }
            else if let Some(r) = l.strip_prefix("rename from ") { ar.estado = 'R'; ar.antes = Some(r.into()); }
            else if let Some(r) = l.strip_prefix("rename to ") { ar.ruta = r.into(); }
            else if let Some(r) = l.strip_prefix("+++ b/").or_else(|| l.strip_prefix("--- a/")) { ar.ruta = r.trim_end_matches('\t').into(); }
            else if l.starts_with("Binary files") { pon(p, v, Tipo::Nota, n, 0, 0, "Archivo binario: no hay texto que comparar"); }
            continue;
        }
        let s = l.get(1..).unwrap_or("");
        match l.as_bytes().first() {
            Some(b'+') => { ar.mas += 1; pon(p, v, Tipo::Mas, n, 0, b, s); b += 1; fb = fb.saturating_sub(1); }
            Some(b'-') => { ar.menos += 1; pon(p, v, Tipo::Menos, n, a, 0, s); a += 1; fa = fa.saturating_sub(1); }
            Some(b'\\') => {}
            _ => { pon(p, v, Tipo::Igual, n, a, b, s); a += 1; b += 1; fa = fa.saturating_sub(1); fb = fb.saturating_sub(1); }
        }
    }
    // Parejas quitada/puesta: se marca solo lo que cambió dentro de la línea.
    let mut i = 0;
    while i < p.metas.len() {
        let q = |i: usize, t: Tipo, p: &Parche| (i..p.metas.len()).take_while(|j| p.metas[*j].tipo == t).count();
        let m = q(i, Tipo::Menos, p);
        if m == 0 { i += 1; continue; }
        let k = q(i + m, Tipo::Mas, p);
        if m == k { for j in 0..m { if let Some((x, y)) = distinto(&v[i + j].txt, &v[i + m + j].txt) { p.metas[i + j].marca = x; p.metas[i + m + j].marca = y; } } }
        i += m + k;
    }
}
const DIF: [&str; 7] = ["--ignore-submodules=dirty", "--no-ext-diff", "--no-textconv", "--no-color", "--src-prefix=a/", "--dst-prefix=b/", "-M"];
/// Un commit, o lo que aún no está en ninguno.
pub fn leer(dir: &Path, sha: &str) -> Contenido {
    let raiz = git(dir, &["rev-parse", "--show-toplevel"]).map(|r| PathBuf::from(r.trim_end())).unwrap_or_else(|| dir.into());
    let mut p = Parche { raiz: raiz.clone(), ..Default::default() };
    let mut v = vec![];
    let (mut cuerpo, mut t) = (String::new(), String::new());
    // «cambios:COMMIT»: todo lo que hizo una tarea desde ahí, con commit o sin él.
    let desde = sha.strip_prefix(CAMBIOS).and_then(|r| r.strip_prefix(':'));
    if sha == CAMBIOS || desde.is_some() {
        p.titulo = if desde.is_some() { "Cambios de la tarea" } else { "Cambios sin confirmar" }.into();
        t = git(&raiz, &[&["--no-optional-locks", "diff"], &DIF[..], &[desde.unwrap_or("HEAD"), "--"]].concat()).unwrap_or_default();
        // Los archivos nuevos no salen en el diff: se añaden como puestos enteros.
        let n = git(&raiz, &["--no-optional-locks", "ls-files", "--others", "--exclude-standard"]).unwrap_or_default();
        for f in n.lines().take(200) {
            t += &format!("diff --git a/{f} b/{f}\nnew file\n");
            let r = raiz.join(f);
            let vale = std::fs::symlink_metadata(&r).is_ok_and(|m| m.is_file() && m.len() < 200_000);
            match vale.then(|| std::fs::read(&r).ok()).flatten() {
                Some(b) if !b.contains(&0) => { let s = String::from_utf8_lossy(&b); let k = s.lines().count(); if k > 0 { t += &format!("@@ -0,0 +1,{k} @@\n"); for l in s.lines() { t.push('+'); t += l; t.push('\n'); } } }
                _ => t += "Binary files\n",
            }
        }
    } else {
        let Some(s) = git(dir, &[&["show", "--no-show-signature", "--diff-merges=first-parent", "--patch", "--date=format-local:%d/%m/%Y %H:%M", "--format=%H%x1f%an%x1f%at%x1f%ad%x1f%s%x1f%b%x1e"], &DIF[..], &[sha, "--"]].concat()) else { return Contenido::Nada("No se pudo leer ese commit".into()) };
        let (c, d) = s.split_once('\x1e').unwrap_or((&s, ""));
        let x: Vec<&str> = c.splitn(6, '\x1f').collect();
        if let [h, an, at, ad, su, bo] = x[..] { p.sha = h.into(); p.autor = an.into(); p.t = at.parse::<u64>().unwrap_or(0) * 1000; p.fecha = ad.into(); p.titulo = su.into(); cuerpo = bo.trim().into(); }
        t += d;
    }
    let mut d = Parche::default();
    let mut dv = vec![];
    partir(&t, &mut d, &mut dv);
    p.archs = d.archs;
    let mut pon = |p: &mut Parche, tipo, arch, s: &str| { p.metas.push(Meta { tipo, arch, a: 0, b: 0, marca: (0, 0) }); v.push(Linea { txt: s.into(), tonos: vec![] }); };
    for i in 0..4 { pon(&mut p, Tipo::Cabeza(i), u32::MAX, ""); }
    for l in cuerpo.lines() { pon(&mut p, Tipo::Cuerpo, u32::MAX, l); }
    if !cuerpo.is_empty() { pon(&mut p, Tipo::Hueco, u32::MAX, ""); }
    if p.archs.is_empty() { pon(&mut p, Tipo::Cuerpo, u32::MAX, "No hay nada pendiente."); }
    if p.archs.len() > 1 { for i in 0..p.archs.len() { let r = p.archs[i].ruta.clone(); pon(&mut p, Tipo::Indice, i as u32, &r); } }
    p.metas.extend(d.metas);
    v.extend(dv);
    // Lo muy grande y lo generado empieza plegado.
    for (i, a) in p.archs.iter().enumerate() { if a.mas + a.menos > 800 || a.ruta.ends_with(".lock") || a.ruta.ends_with("package-lock.json") || a.ruta.ends_with("pnpm-lock.yaml") { p.plegados.insert(i as u32); } }
    Contenido::Parche(Box::new(p), v)
}
/// Colorea el código de cada archivo y lo va entregando: (índice de línea, tonos). Empieza por el que se
/// está mirando; la ventanita (`solo`) no necesita más.
pub fn colores(p: &[Meta], archs: &[Arch], plegados: &HashSet<u32>, v: &[String], ruta: &Path, solo: bool, mut da: impl FnMut(Vec<(usize, Linea)>) -> bool) {
    let mut o: Vec<(usize, &Arch)> = archs.iter().enumerate().filter(|(i, _)| solo || !plegados.contains(&(*i as u32))).collect();
    o.sort_by_key(|x| !ruta.ends_with(&x.1.ruta));
    let mut r = vec![];
    for (n, (i, a)) in o.into_iter().take(if solo { 1 } else { 60 }).enumerate() {
        let q: Vec<usize> = p.iter().enumerate().filter(|(_, m)| m.arch == i as u32 && matches!(m.tipo, Tipo::Igual | Tipo::Mas | Tipo::Menos)).map(|x| x.0).collect();
        if q.is_empty() { continue; }
        let s = q.iter().map(|i| v[*i].as_str()).collect::<Vec<_>>().join("\n");
        if let Some(c) = colorear_codigo(&s, &a.ruta) { r.extend(q.into_iter().zip(c)); }
        if n % 8 == 0 && !da(std::mem::take(&mut r)) { return; }
    }
    da(r);
}

fn cinco(l: &mut Lienzo, g: &Grafico, x: i32, cy: i32, mas: u32, menos: u32) {
    let n = (mas + menos).max(1);
    let v = if mas + menos == 0 { 0 } else { ((mas * 5 + n / 2) / n).clamp((mas > 0) as u32, 5 - (menos > 0) as u32) };
    for i in 0..5 { l.redondo(x + i * g.p(9.0), cy - g.p(3.5), g.p(7.0), g.p(7.0), 1.5 * g.s, if mas + menos == 0 { g.t.activo } else if (i as u32) < v { g.t.verde } else { g.t.rojo }, 255); }
}
/// «+43 −2 ▪▪▪▪▪» alineado a la derecha. Devuelve lo que ocupa.
fn cuenta(l: &mut Lienzo, g: &mut Grafico, der: i32, cy: i32, mas: u32, menos: u32) -> i32 {
    let b = cy as f32 + 4.0 * g.s;
    let mut x = der - g.p(45.0);
    cinco(l, g, x, cy, mas, menos);
    x -= g.p(8.0);
    let (v, r) = (g.t.verde, g.t.rojo);
    if menos > 0 { x -= g.der(l, &format!("−{menos}"), x as f32, b, 11.5, r) as i32 + g.p(6.0); }
    if mas > 0 { x -= g.der(l, &format!("+{mas}"), x as f32, b, 11.5, v) as i32 + g.p(6.0); }
    der - x
}
fn retrato(l: &mut Lienzo, g: &mut Grafico, cx: i32, cy: i32, r: f32, quien: &str) {
    let h = quien.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    let c = crate::app::COLORES[h as usize % 7];
    l.circulo(cx as f32, cy as f32, r * g.s, mezclar(g.t.fondo, c, 70));
    let s = quien.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    let (tam, x) = (r * 1.05, cx as f32);
    let a = g.ancho(&s, tam);
    g.txt_b(l, &s, x - a / 2.0, cy as f32 + tam * 0.36 * g.s, tam, c);
}
/// Autor, título y fecha: igual en la pestaña y en la ventanita.
fn cabeza(l: &mut Lienzo, g: &mut Grafico, r: Rect, p: &Parche) {
    let t = g.t;
    let cy = r.1 + r.3 / 2;
    let (mas, menos) = p.total();
    let mut tx = r.0;
    if !p.autor.is_empty() { retrato(l, g, r.0 + g.p(17.0), cy, 17.0, &p.autor); tx += g.p(45.0); }
    let ancho = cuenta(l, g, r.0 + r.2, cy - g.p(9.0), mas, menos);
    let n = p.archs.len();
    g.der(l, &format!("{n} archivo{}", if n == 1 { "" } else { "s" }), (r.0 + r.2) as f32, cy as f32 + 13.0 * g.s, 11.0, t.tenue);
    let max = (r.0 + r.2 - ancho.max(g.p(70.0)) - g.p(12.0) - tx) as f32;
    // El título va en negrita si cabe entero; si no, se recorta.
    if g.ancho(&p.titulo, 14.0) * 1.08 < max { g.txt_b(l, &p.titulo, tx as f32, cy as f32 - 4.0 * g.s, 14.0, t.texto); } else { g.txt_max(l, &p.titulo, tx as f32, cy as f32 - 4.0 * g.s, 14.0, max, t.texto); }
    let s = if p.titulo == "Cambios de la tarea" { "Todo lo que hizo desde que se separó de tu rama".to_string() } else if p.sha.is_empty() { "Lo que has tocado desde el último commit".to_string() } else { format!("{}  ·  {}  ·  {}  ·  {}", p.autor, cuando(p.t), p.fecha, &p.sha[..7.min(p.sha.len())]) };
    g.txt_max(l, &s, tx as f32, cy as f32 + 13.5 * g.s, 11.5, max, t.tenue);
}

pub fn dibujar(l: &mut Lienzo, g: &mut Grafico, id: u32, z: Rect, v: &mut Vista) {
    let t = g.t;
    let (cw, ch, cb) = g.celda;
    let Contenido::Parche(p, _) = &v.cont else { return };
    let dig = p.metas.iter().map(|m| m.a.max(m.b)).max().unwrap_or(0).max(100).to_string().len() as i32;
    let corto = p.solo.is_some();
    // En la ventanita basta una columna de números.
    let numeros = if corto { dig * cw + g.p(14.0) } else { 2 * dig * cw + g.p(28.0) };
    let borde = if corto { 0 } else { g.p(14.0) };
    v.margen = borde + numeros + 2 * cw + g.p(4.0);
    v.pad = g.p(18.0);
    v.celda = (cw, ch);
    v.envolver(((z.2 - v.margen - borde - g.p(8.0)) / cw).max(8) as usize);
    v.bajar(0.0);
    let Contenido::Parche(p, lineas) = &v.cont else { return };
    let ini = v.desliza as usize;
    let sel = v.sel.map(|(a, b)| if a <= b { (a, b) } else { (b, a) });
    let (cx0, cx1) = (z.0 + borde, z.0 + z.2 - borde);
    let nombre = |l: &mut Lienzo, g: &mut Grafico, y: i32, i: u32| {
        let a = &p.archs[i as usize];
        let r = (cx0, y, cx1 - cx0, 2 * ch);
        let en = g.zona(r, Accion::Vista(id, Boton::Plegar(i)));
        l.rect(r.0, r.1, r.2, r.3, t.fondo);
        l.redondo(r.0, r.1, r.2, r.3, 7.0 * g.s, mezclar(t.fondo, t.texto, if en { 30 } else { 22 }), 255);
        l.borde(r.0, r.1, r.2, r.3, 7.0 * g.s, t.activo, 255);
        let cy = y + ch;
        g.icono(l, if p.plegados.contains(&i) { Icono::Derecha } else { Icono::Abajo }, (r.0 + g.p(15.0)) as f32, cy as f32, 11.0, t.tenue);
        let mut der = cx1 - g.p(12.0);
        der -= cuenta(l, g, der, cy, a.mas, a.menos) + g.p(6.0);
        if a.estado != 'D' {
            let s = "Abrir archivo";
            let w = g.ancho(s, 11.0) as i32 + g.p(14.0);
            der -= w;
            if en { let e = g.zona((der, y, w, 2 * ch), Accion::Vista(id, Boton::Abrir(p.raiz.join(&a.ruta)))); g.txt(l, s, (der + g.p(7.0)) as f32, cy as f32 + 4.0 * g.s, 11.0, if e { t.acento } else { t.tenue }); }
        }
        ruta(l, g, a, r.0 + g.p(28.0), cy, der);
    };
    let mut visto = None;
    for (k, &(ln, b0)) in v.filas.iter().enumerate().skip(ini).take((z.3 / ch + 1) as usize) {
        let y = z.1 + (k - ini) as i32 * ch;
        let ln = ln as usize;
        let (m, li) = (&p.metas[ln], &lineas[ln]);
        visto = visto.or(Some(m));
        let fin = v.filas.get(k + 1).filter(|n| n.0 as usize == ln).map(|n| n.1 as usize).unwrap_or(li.txt.len());
        let cy = y + ch / 2;
        match m.tipo {
            // Los bloques de varias filas se dibujan una vez, desde la primera que se ve.
            Tipo::Cabeza(i) => if i == 0 || k == ini { cabeza(l, g, (z.0 + g.p(18.0), y - i as i32 * ch + g.p(4.0), z.2 - g.p(36.0), 4 * ch - g.p(8.0)), p); },
            Tipo::Nombre(i) => if i == 0 { nombre(l, g, y, m.arch) } else if k == ini { nombre(l, g, y - ch, m.arch) },
            Tipo::Cuerpo => { pintar_letras(l, g, li, (b0 as usize, fin), z.0 + v.pad, y, |b| sel.is_some_and(|(p, q)| (ln, b) >= p && (ln, b) < q).then_some(mezclar(t.fondo, t.acento, 92))); }
            Tipo::Indice => {
                let a = &p.archs[m.arch as usize];
                let r = (cx0, y, cx1 - cx0, ch);
                if g.zona(r, Accion::Vista(id, Boton::IrArchivo(m.arch))) { l.redondo(r.0, r.1, r.2, r.3, 5.0 * g.s, t.sobre, 255); }
                let w = cuenta(l, g, cx1 - g.p(12.0), cy, a.mas, a.menos);
                if b0 == 0 { ruta(l, g, a, r.0 + g.p(4.0), cy, cx1 - g.p(20.0) - w); }
            }
            Tipo::Hueco => {}
            Tipo::Nota => { g.txt(l, &li.txt, (cx0 + g.p(16.0)) as f32, cy as f32 + 4.0 * g.s, 12.0, t.tenue); }
            Tipo::Trozo => {
                l.rect_a(cx0, y, cx1 - cx0, ch, t.acento, 22);
                if b0 == 0 { let s = format!("línea {}", m.b.max(m.a)); let a = g.txt(l, &s, (cx0 + g.p(10.0)) as f32, cy as f32 + 4.0 * g.s, 11.0, mezclar(t.fondo, t.acento, 190)); let x = a.max((z.0 + v.margen) as f32) + 4.0 * g.s; g.txt_max(l, &li.txt, x, cy as f32 + 4.0 * g.s, 11.0, cx1 as f32 - x - 8.0 * g.s, t.tenue); }
            }
            Tipo::Igual | Tipo::Mas | Tipo::Menos => {
                let c = match m.tipo { Tipo::Mas => Some((t.verde, "+")), Tipo::Menos => Some((t.rojo, "−")), _ => None };
                if let Some((c, s)) = c {
                    l.rect_a(cx0, y, cx1 - cx0, ch, c, 30);
                    l.rect_a(cx0, y, numeros, ch, c, 28);
                    if b0 == 0 { g.txt(l, s, (cx0 + numeros + cw / 2 + g.p(1.0)) as f32, (y + cb) as f32, 13.0, c); }
                }
                if b0 == 0 {
                    let (n1, n2, n3) = (cx0 + g.p(7.0), cx0 + g.p(17.0) + dig * cw, m.b.max(m.a));
                    let mut num = |n: u32, x: i32| if n > 0 { let s = n.to_string(); let mut x = x + (dig - s.len() as i32) * cw; for q in s.chars() { g.fuentes.celda_glifo(l, crate::fuentes::MONO, g.px, q, x, y + cb, cw, c.map(|c| mezclar(t.apagado, c.0, 110)).unwrap_or(t.apagado)); x += cw; } };
                    if corto { num(n3, n1); } else { num(m.a, n1); num(m.b, n2); }
                }
                pintar_letras(l, g, li, (b0 as usize, fin), z.0 + v.margen, y, |b| if sel.is_some_and(|(p, q)| (ln, b) >= p && (ln, b) < q) { Some(mezclar(t.fondo, t.acento, 92)) } else { c.filter(|_| (m.marca.0 as usize..m.marca.1 as usize).contains(&b)).map(|c| mezclar(t.fondo, c.0, 108)) });
            }
        }
    }
    // El nombre del archivo se queda arriba mientras se recorren sus cambios.
    if let Some(m) = visto.filter(|m| !corto && matches!(m.tipo, Tipo::Trozo | Tipo::Igual | Tipo::Mas | Tipo::Menos | Tipo::Nota)) {
        let sig = v.filas.iter().skip(ini).take(4).position(|f| p.metas[f.0 as usize].tipo == Tipo::Nombre(0)).map(|i| i as i32 * ch).unwrap_or(i32::MAX);
        let y = z.1 + (sig - 2 * ch).min(0);
        l.rect(z.0, y, z.2, 2 * ch, t.fondo);
        nombre(l, g, y, m.arch);
    }
    let (n, c) = (v.filas.len() as f32, v.caben() as f32);
    if n > c {
        let al = (z.3 as f32 * c / n).max(24.0 * g.s);
        let y = z.1 as f32 + (z.3 as f32 - al) * (v.desliza / (n - c + 3.0)).min(1.0);
        l.redondo(z.0 + z.2 - g.p(6.0), y as i32, g.p(4.0), al as i32, 2.0 * g.s, t.tenue, 110);
    }
}
fn ruta(l: &mut Lienzo, g: &mut Grafico, a: &Arch, x: i32, cy: i32, der: i32) {
    let t = g.t;
    let c = match a.estado { 'A' => t.verde, 'D' => t.rojo, 'R' => t.acento, _ => t.ambar };
    let b = cy as f32 + 4.2 * g.s;
    let e = a.estado.to_string();
    let w = g.ancho(&e, 11.0);
    g.txt_b(l, &e, (x + g.p(9.0)) as f32 - w / 2.0, b, 11.0, c);
    let tx = (x + g.p(22.0)) as f32;
    let (d, n) = a.ruta.rsplit_once('/').map(|(d, n)| (format!("{d}/"), n)).unwrap_or((String::new(), &a.ruta));
    let max = der as f32 - tx - 6.0 * g.s;
    let ad = g.ancho(&d, 12.0);
    if ad + g.ancho(n, 12.0) > max { g.txt_max(l, n, tx, b, 12.0, max, t.texto); return; }
    let x = if d.is_empty() { tx } else { g.txt(l, &d, tx, b, 12.0, t.tenue).max(tx + ad) };
    let x = g.txt(l, n, x, b, 12.0, t.texto).max(x + g.ancho(n, 12.0));
    if let Some(q) = &a.antes { g.txt_max(l, &format!("antes {q}"), x + 10.0 * g.s, b, 11.0, der as f32 - x - 16.0 * g.s, t.apagado); }
}

// ── La ventanita ──────────────────────────────────────────────────────────────
pub const ASOMA: u32 = u32::MAX;
pub struct Asoma { pub v: Box<Vista>, ancla: Rect, pub zona: Rect, sha: String, /** se abrió con un clic: no se va sola */ pub fijo: bool }
/// Commit sobre el que está el ratón, a la espera de abrir su ventanita.
pub struct Espera { pub cuando: Instant, sha: String, ruta: PathBuf, ancla: Rect }

impl App {
    pub fn asomar(&mut self, ruta: PathBuf, sha: String, ancla: Rect, fijo: bool) {
        self.espera = None;
        if let Some(a) = self.asoma.as_mut().filter(|a| a.sha == sha) { a.fijo |= fijo; return; }
        let mut v = Box::new(Vista::nueva(ruta, Some(sha.clone()), true));
        v.asoma = true;
        v.pedir(ASOMA, &self.proxy);
        self.asoma = Some(Asoma { v, ancla, zona: (0, 0, 0, 0), sha, fijo });
        self.repintar();
    }
    /// El ratón se movió: abre dentro de un momento la ventanita del commit que tiene debajo, o cierra la que dejó atrás.
    pub fn rondar(&mut self, x: f32, y: f32, z: Option<(Accion, Rect)>) {
        if let Some(a) = self.asoma.as_ref().filter(|a| !a.fijo && a.zona.2 > 0) {
            let m = self.g.as_ref().map(|g| g.p(14.0)).unwrap_or(14);
            let cerca = |r: Rect| dentro((r.0 - m, r.1 - m, r.2 + 2 * m, r.3 + 2 * m), x, y);
            if !cerca(a.zona) && !cerca(a.ancla) { self.asoma = None; self.repintar(); }
        }
        match z {
            Some((Accion::Vista(id, Boton::Ver(sha)), r)) if self.asoma.as_ref().is_none_or(|a| !a.fijo && a.sha != sha) => {
                if self.espera.as_ref().is_some_and(|e| e.sha == sha && e.ancla == r) { return; }
                let Some(ruta) = self.paneles.get(&id).and_then(|p| p.vista.as_ref()).map(|v| v.ruta.clone()) else { return };
                self.espera = Some(Espera { cuando: Instant::now() + Duration::from_millis(420), sha, ruta, ancla: r });
            }
            _ => self.espera = None,
        }
    }
    pub fn fin_espera(&mut self) { if let Some(e) = self.espera.take() { self.asoma = None; self.asomar(e.ruta, e.sha, e.ancla, false); } }

    pub fn pintar_asoma(&mut self, l: &mut Lienzo, g: &mut Grafico, alto: i32) {
        let Some(mut a) = self.asoma.take() else { return };
        let t = g.t;
        let (w, m) = (g.p(640.0).min(l.w - g.p(24.0)), g.p(16.0));
        let (cab, pie) = (g.p(62.0), g.p(48.0));
        // Crece hasta donde haga falta para enseñar el cambio, sin pasarse.
        let filas = match &a.v.cont { Contenido::Cargando => 4, Contenido::Parche(..) if a.v.filas.is_empty() => 4, _ => a.v.filas.len().clamp(2, 15) } as i32;
        let arriba = a.ancla.1 - g.p(6.0);
        let abajo = alto - (a.ancla.1 + a.ancla.3) - g.p(6.0);
        let sitio = abajo.max(arriba) - g.p(8.0);
        let h = (cab + filas * g.celda.1 + g.p(8.0) + pie).min(sitio);
        if h < cab + pie + g.celda.1 { return; }
        let x = a.ancla.0.min(l.w - w - g.p(12.0)).max(g.p(12.0));
        let y = if abajo >= h || abajo >= arriba { a.ancla.1 + a.ancla.3 + g.p(4.0) } else { arriba - h + g.p(2.0) };
        let r = (x, y, w, h);
        crate::avisos::caja(l, g, r);
        g.zona(r, Accion::Nada);
        let cuerpo = (x + 1, y + cab, w - 2, h - cab - pie);
        let py = y + h - pie;
        match &a.v.cont {
            Contenido::Parche(p, _) => cabeza(l, g, (x + m, y + g.p(6.0), w - 2 * m, cab - g.p(12.0)), p),
            Contenido::Nada(s) => { g.txt(l, s, (x + m) as f32, (y + g.p(34.0)) as f32, 12.5, t.tenue); }
            _ => { g.txt(l, "Leyendo el commit…", (x + m) as f32, (y + g.p(34.0)) as f32, 12.5, t.tenue); }
        }
        l.rect(cuerpo.0, cuerpo.1, cuerpo.2, cuerpo.3, t.fondo);
        l.rect(cuerpo.0, cuerpo.1, cuerpo.2, 1, t.linea);
        l.rect(cuerpo.0, py, cuerpo.2, 1, t.linea);
        let ant = l.recortar(cuerpo.0, cuerpo.1 + 1, cuerpo.2, cuerpo.3 - 1);
        a.v.zona = cuerpo;
        dibujar(l, g, ASOMA, cuerpo, &mut a.v);
        l.clip = ant;
        // Botón y, a la izquierda, de qué archivo es lo que se ve.
        let s = "Ver todos los detalles";
        let an = g.ancho(s, 12.0) as i32 + g.p(24.0);
        let b = (x + w - an - g.p(10.0), py + (pie - g.p(28.0)) / 2, an, g.p(28.0));
        let en = g.zona(b, Accion::Detalles);
        l.redondo(b.0, b.1, b.2, b.3, 7.0 * g.s, if en { mezclar(t.acento, 0xffffff, 40) } else { t.acento }, 255);
        g.txt(l, s, (b.0 + g.p(12.0)) as f32, (b.1 + b.3 / 2) as f32 + 4.2 * g.s, 12.0, crate::interfaz::contraste(t.acento));
        if let Contenido::Parche(p, _) = &a.v.cont { if let Some(q) = p.solo.and_then(|i| p.archs.get(i as usize)) { ruta(l, g, q, x + g.p(8.0), py + pie / 2, b.0 - g.p(8.0)); } }
        a.zona = r;
        self.asoma = Some(a);
    }
    /// De la ventanita a la pestaña con el commit entero.
    pub fn detalles(&mut self) { if let Some(a) = self.asoma.take() { self.ver_archivo(a.v.ruta.clone(), Some(a.sha), false); } }
}
impl Vista {
    /// Al llegar un commit a la ventanita se deja solo el archivo desde el que se miró.
    pub fn enfocar_archivo(&mut self) {
        let Contenido::Parche(p, _) = &mut self.cont else { return };
        let Ok(r) = self.ruta.strip_prefix(&p.raiz).map(|r| r.to_string_lossy().into_owned()) else { p.solo = (!p.archs.is_empty()).then_some(0); return };
        p.solo = p.archs.iter().position(|a| a.ruta == r).or((!p.archs.is_empty()).then_some(0)).map(|i| i as u32);
        if let Some(s) = p.solo { p.plegados.remove(&s); }
    }
    pub fn ir_archivo(&mut self, i: u32) {
        let Contenido::Parche(p, _) = &mut self.cont else { return };
        if p.plegados.remove(&i) { self.cols = 0; }
        self.al_dia();
        let Contenido::Parche(p, _) = &self.cont else { return };
        if let Some(k) = self.filas.iter().position(|f| { let m = &p.metas[f.0 as usize]; m.arch == i && m.tipo == Tipo::Nombre(0) }) { self.desliza = 0.0; self.bajar(k as f32); }
    }
    pub fn plegar(&mut self, i: u32) {
        let Contenido::Parche(p, _) = &mut self.cont else { return };
        let cierra = p.plegados.insert(i);
        if !cierra { p.plegados.remove(&i); }
        self.cols = 0;
        // Si se pliega a mitad del archivo, se vuelve a su nombre.
        if cierra {
            self.al_dia();
            let Contenido::Parche(p, _) = &self.cont else { return };
            if let Some(k) = self.filas.iter().position(|f| { let m = &p.metas[f.0 as usize]; m.arch == i && m.tipo == Tipo::Nombre(0) }) { if (k as f32) < self.desliza { self.desliza = k as f32; } }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn parte_un_diff() {
        let t = "diff --git a/src/a b.ts b/src/a b.ts\nindex 1..2 100644\n--- a/src/a b.ts\t\n+++ b/src/a b.ts\t\n@@ -8,3 +8,4 @@ fn x\n igual\n-const a = 1;\n--- raro\n+const a = 22;\n+++ raro\n+más\n\\ No newline at end of file\ndiff --git a/v.png b/v.png\nnew file mode 100644\nBinary files /dev/null and b/v.png differ\ndiff --git a/x b/y\nsimilarity index 100%\nrename from x\nrename to y\n";
        let (mut p, mut v) = (Parche::default(), vec![]);
        partir(t, &mut p, &mut v);
        assert_eq!(p.metas.len(), v.len());
        let r: Vec<_> = p.archs.iter().map(|a| (a.ruta.as_str(), a.estado, a.mas, a.menos)).collect();
        assert_eq!(r, [("src/a b.ts", 'M', 3, 2), ("v.png", 'A', 0, 0), ("y", 'R', 0, 0)]);
        let m = p.metas.iter().filter(|m| m.tipo == Tipo::Mas).map(|m| m.b).collect::<Vec<_>>();
        assert_eq!(m, [9, 10, 11]);
        assert_eq!(distinto("const a = 1;", "const a = 22;"), Some(((10, 11), (10, 12))));
    }
}
