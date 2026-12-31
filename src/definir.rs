//! «Ir a la definición» con Ctrl: busca en el proyecto dónde se escribe `fn x`, `class x`, `const x =`…
//! Es una búsqueda por texto, sin servidores de lenguaje: gasta casi nada y, si hay varias, deja elegir.
use crate::app::{App, Item, Menu, Orden};
use crate::terminal::Aviso;
use crate::visor::{Contenido, Vista, git};
use std::path::{Path, PathBuf};

/// De menos a más buscada: una variable o un parámetro, un campo, y una función, un tipo o una constante.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Clase { Local, Campo, Fuerte }
/// Cómo está escrita la palabra en la que se hizo clic.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Uso { /** `x()`, `x!()` o `A::x` */ Llamada, /** `a.x` */ Campo, Suelta }
#[derive(Clone, PartialEq, Debug)]
pub struct Sitio { pub ruta: PathBuf, pub linea: usize, pub col: usize, texto: String }
struct Hallazgo { s: Sitio, clase: Clase }

const CABEN: usize = 12;
fn letra(c: char) -> bool { c.is_alphanumeric() || c == '_' || c == '$' }
/// La palabra que hay en un byte: de dónde a dónde.
pub fn palabra(t: &str, b: usize) -> Option<(usize, usize)> {
    let a = t[..b].char_indices().rev().take_while(|c| letra(c.1)).last().map_or(b, |c| c.0);
    let z = t[b..].find(|c| !letra(c)).map_or(t.len(), |i| b + i);
    (a < z && !t[a..].starts_with(|c: char| c.is_ascii_digit())).then_some((a, z))
}
/// Dónde cierra el paréntesis con que empieza `t`.
fn cierra(t: &str) -> Option<usize> {
    let mut n = 0;
    for (i, c) in t.char_indices() { match c { '(' => n += 1, ')' => { n -= 1; if n == 0 { return Some(i); } } _ => {} } }
    None
}
/// ¿En esta línea se define la palabra que va de `a` a `b`?
fn clase_de(t: &str, a: usize, b: usize, ext: &str) -> Option<Clase> {
    let (ini, antes, sigue) = (t.trim_start(), &t[..a], t[b..].trim_start());
    if ["//", "/*", "* ", "--", "<!--"].iter().any(|c| ini.starts_with(c)) || ini.starts_with('#') && !ini.starts_with("#define") && !ini.starts_with("#[") { return None; }
    if antes.contains("// ") || antes.matches('"').count() % 2 == 1 { return None; }
    let pegado = antes.trim_end();
    let previa = pegado.rsplit(|c: char| !letra(c) && !matches!(c, '#' | '!' | '*')).next().unwrap_or("").trim_end_matches('*');
    let separada = antes.len() > pegado.len();
    let iguala = |s: &str| s.starts_with('=') && !s.starts_with("==") && !s.starts_with("=>");
    if separada && matches!(previa, "fn" | "struct" | "enum" | "trait" | "type" | "mod" | "union" | "macro_rules!" | "static" | "const" | "def" | "class" | "function" | "interface" | "namespace" | "func" | "record" | "object" | "fun" | "protocol" | "typedef" | "#define") {
        // En JavaScript una constante metida dentro de una función es de ella; `const x = () =>` cuenta siempre.
        let dentro = previa == "const" && familia(ext) == "js" && t.len() - ini.len() > 0 && !sigue.contains("=>") && !sigue.contains("function");
        return Some(if dentro { Clase::Local } else { Clase::Fuerte });
    }
    // `func (r *Tipo) x(` en Go y `def self.x` en Ruby.
    if pegado.trim_start().strip_prefix("func (").and_then(|r| r.strip_suffix(')')).is_some_and(|r| !r.contains(')')) || pegado.ends_with("def self.") { return Some(Clase::Fuerte); }
    if ext == "sql" { let m = ini.to_lowercase(); return (m.starts_with("create ") && !antes.contains('(') && antes.split_whitespace().count() <= 7 && !m.contains(" on ")).then_some(Clase::Fuerte); }
    let funcion = ["fn ", "function ", "function(", "def ", "func ", "fun ", "=>"].iter().any(|p| t.contains(p));
    let abiertos = antes.matches('(').count() > antes.matches(')').count();
    if funcion && abiertos && !antes.contains('{') && (sigue.starts_with([':', ',', ')']) || iguala(sigue)) && pegado.ends_with(['(', ',', '{', '*', '&']) | (previa == "mut") { return Some(Clase::Local); }
    if separada && matches!(previa, "let" | "var" | "val" | "mut" | "for") { return Some(Clase::Local); }
    if (pegado.ends_with('|') || antes.contains('|') && pegado.ends_with([',', '('])) && sigue.starts_with(['|', ',', ')', ':']) && antes.matches('|').count() % 2 == 1 { return Some(Clase::Local); }
    // `let (a, b) =`, `if let Some(x) =` y `const { a, b } =`.
    if ["let ", "const ", "var "].iter().any(|p| antes.rfind(p).is_some_and(|i| !antes[i..].contains('='))) && pegado.ends_with(['(', ',', '{', '[']) && sigue.contains('=') { return Some(Clase::Local); }
    if sigue.starts_with(':') && !sigue.starts_with("::") && (matches!(previa, "pub" | "public" | "private" | "protected" | "readonly") || pegado.ends_with("pub(crate)") || antes.contains("struct ") || antes.contains("interface ")) { return Some(Clase::Campo); }
    if antes.contains("enum ") && antes.contains('{') && pegado.ends_with(['{', ',', '/']) { return Some(Clase::Campo); }
    if matches!(ext, "py" | "rb" | "sh" | "bash") && pegado.is_empty() && iguala(sigue) { return Some(if separada { Clase::Local } else { Clase::Fuerte }); }
    // Métodos sin palabra clave: `async leer(a) {`, `public void Leer()`.
    if sigue.starts_with('(') && !antes.contains(['(', '=', '.', '!', ':', '|', '{', '"', '\'', '&']) && !matches!(&t[a..b], "if" | "for" | "while" | "switch" | "catch" | "match") {
        let malas = ["return", "new", "await", "match", "if", "while", "for", "in", "else", "throw", "yield", "case", "do", "unsafe", "echo", "print"];
        if antes.split_whitespace().any(|p| malas.contains(&p)) { return None; }
        let cola = sigue[cierra(sigue)? + 1..].trim();
        let tipado = matches!(ext, "c" | "h" | "cc" | "cpp" | "hpp" | "cs" | "java") && !pegado.is_empty() && cola.is_empty();
        if tipado || cola.ends_with('{') && (cola == "{" || cola.starts_with([':', '-']) || ["throws", "const", "async", "override", "noexcept"].iter().any(|p| cola.starts_with(p))) || cola.starts_with('{') && cola.ends_with('}') { return Some(Clase::Fuerte); }
    }
    None
}
/// Los lenguajes que se llaman entre sí.
fn familia(ext: &str) -> &str { match ext { "js" | "jsx" | "ts" | "tsx" | "mjs" | "cjs" | "mts" | "vue" | "svelte" | "astro" => "js", "c" | "h" | "cc" | "cpp" | "hpp" => "c", "kt" | "kts" | "java" => "java", "bash" => "sh", e => e } }
fn ext(p: &Path) -> String { p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }

/// Lo que se busca: la palabra, desde qué línea y cómo se usa ahí.
pub struct Busca { nombre: String, ruta: PathBuf, linea: usize, uso: Uso, /** `self.x` o `this.x` */ propia: bool, /** `modulo` en `modulo::x` */ de: Option<String> }
fn en_lineas<'a>(nombre: &str, ruta: &Path, lineas: impl Iterator<Item = (usize, &'a str)>, v: &mut Vec<Hallazgo>) {
    let e = ext(ruta);
    for (n, t) in lineas {
        // Una línea enorme es código comprimido.
        if t.len() > 5000 { continue; }
        for (a, _) in t.match_indices(nombre) {
            if palabra(t, a) != Some((a, a + nombre.len())) { continue; }
            if let Some(clase) = clase_de(t, a, a + nombre.len(), &e) { v.push(Hallazgo { s: Sitio { ruta: ruta.into(), linea: n, col: a, texto: t.trim().chars().take(70).collect() }, clase }); break; }
        }
    }
}
fn elegir(b: &Busca, mut v: Vec<Hallazgo>) -> Vec<Sitio> {
    let f = ext(&b.ruta);
    v.retain(|h| familia(&ext(&h.s.ruta)) == familia(&f));
    if b.uso == Uso::Suelta || b.uso == Uso::Llamada && !v.iter().any(|h| h.clase == Clase::Fuerte) {
        // Una variable es la más cercana hacia arriba.
        if let Some(h) = v.iter().filter(|h| h.clase == Clase::Local && h.s.ruta == b.ruta && h.s.linea <= b.linea).max_by_key(|h| h.s.linea) { return vec![h.s.clone()]; }
    }
    let orden = if b.uso == Uso::Campo { [Clase::Campo, Clase::Fuerte] } else { [Clase::Fuerte, Clase::Campo] };
    let Some(c) = orden.into_iter().find(|c| v.iter().any(|h| h.clase == *c)) else { return vec![] };
    v.retain(|h| h.clase == c);
    let mejor = |v: &mut Vec<Hallazgo>, f: &dyn Fn(&Hallazgo) -> bool| if v.iter().any(f) { v.retain(f); };
    if let Some(d) = &b.de { mejor(&mut v, &|h| h.s.ruta.file_stem().is_some_and(|s| *s == **d) || h.s.ruta.parent().and_then(|p| p.file_name()).is_some_and(|s| *s == **d)); }
    if b.propia { mejor(&mut v, &|h| h.s.ruta == b.ruta); }
    v.sort_by_key(|h| h.s.ruta != b.ruta);
    v.into_iter().map(|h| h.s).collect()
}
/// Busca en todo el repositorio; sin repositorio, solo en el archivo abierto, que se mira tal como está en pantalla.
fn buscar(b: &Busca, abierto: &str) -> Vec<Sitio> {
    let mut v = vec![];
    en_lineas(&b.nombre, &b.ruta, abierto.lines().enumerate(), &mut v);
    if let Some(raiz) = b.ruta.ancestors().skip(1).find(|d| d.join(".git").exists()) {
        let s = git(raiz, &["grep", "-n", "-I", "-z", "-F", "--untracked", "--no-color", "--no-recurse-submodules", "-e", &b.nombre]).unwrap_or_default();
        for l in s.lines().take(50_000) {
            let mut x = l.splitn(3, '\0');
            let (Some(r), Some(n), Some(t)) = (x.next(), x.next().and_then(|n| n.parse::<usize>().ok()), x.next()) else { continue };
            let r = raiz.join(r);
            if r != b.ruta { en_lineas(&b.nombre, &r, std::iter::once((n.saturating_sub(1), t)), &mut v); }
        }
    }
    elegir(b, v)
}

impl Vista {
    /// La palabra del código que hay justo bajo el ratón: línea y de qué byte a cuál.
    pub fn palabra_en(&self, x: f32, y: f32) -> Option<(usize, usize, usize)> {
        if self.leyendo() || !matches!(self.cont, Contenido::Texto(_)) { return None; }
        let (l, b) = self.letra_en(x, y)?;
        let (a, z) = palabra(&self.lineas()[l].txt, b)?;
        Some((l, a, z))
    }
    fn a_buscar(&self, (l, a, z): (usize, usize, usize)) -> Busca {
        let t = &self.lineas()[l].txt;
        let (antes, sigue) = (&t[..a], &t[z..]);
        let uso = if sigue.starts_with(['(', '!']) && !sigue.starts_with("!=") || sigue.starts_with("::<") || antes.ends_with("::") { Uso::Llamada } else if antes.ends_with('.') && !antes.ends_with("..") { Uso::Campo } else { Uso::Suelta };
        let de = antes.strip_suffix("::").or_else(|| antes.strip_suffix('.')).and_then(|q| palabra(q, q.len()).map(|(i, f)| q[i..f].to_string()));
        Busca { nombre: t[a..z].into(), ruta: self.ruta.clone(), linea: l, uso, propia: matches!(de.as_deref(), Some("self" | "this" | "Self")), de: de.filter(|_| antes.ends_with("::")) }
    }
}
impl App {
    /// Con Ctrl apretado, señala la palabra bajo el ratón. Devuelve si hay alguna.
    pub fn mirar_palabra(&mut self) -> bool {
        let (x, y) = self.raton;
        let en = if self.mods.control_key() && self.menu.is_none() && !self.arrastrando() { match self.zona_en(x, y) { Some((crate::app::Accion::Panel(id), _)) => Some(id), _ => None } } else { None };
        let (mut hay, mut cambia) = (false, false);
        for (id, p) in self.paneles.iter_mut() {
            let Some(v) = &mut p.vista else { continue };
            let q = if Some(*id) == en { v.palabra_en(x, y) } else { None };
            hay |= q.is_some();
            if v.apunta != q { v.apunta = q; cambia = true; }
        }
        if cambia { self.repintar(); }
        hay
    }
    /// Ctrl + clic en una palabra: se busca en otro hilo.
    pub fn definir(&mut self, id: u32, q: (usize, usize, usize)) {
        let Some(v) = self.paneles.get(&id).and_then(|p| p.vista.as_ref()) else { return };
        let (b, t, px, (x, y)) = (v.a_buscar(q), v.texto(), self.proxy.clone(), self.raton);
        let _ = std::thread::Builder::new().name("definir".into()).spawn(move || { let s = buscar(&b, &t); let _ = px.send_event(Aviso::Definido(id, b.ruta, b.linea, b.nombre, s, (x, y))); });
    }
    pub fn llega_definicion(&mut self, id: u32, ruta: PathBuf, linea: usize, nombre: String, mut v: Vec<Sitio>, (x, y): (f32, f32)) {
        // Mientras se buscaba pudo irse a otra parte.
        if !self.paneles.get(&id).is_some_and(|p| p.vista.as_ref().is_some_and(|v| v.ruta == ruta)) || self.foco() != id { return; }
        let estaba = v.len();
        if v.len() > 1 { v.retain(|s| s.ruta != ruta || s.linea != linea); }
        if let [s] = &v[..] { if s.ruta != ruta || s.linea != linea { let s = s.clone(); self.ir_a_sitio(id, s); return; } }
        let nota = |s: String| Item::Op(s, String::new(), Orden::Copiar, false);
        let raiz = ruta.ancestors().skip(1).find(|d| d.join(".git").exists()).map(PathBuf::from).unwrap_or_default();
        let items = match v.len() {
            0 => vec![nota(format!("No encontré dónde se define «{nombre}»"))],
            1 if estaba == 1 => vec![nota(format!("«{nombre}» se define aquí mismo"))],
            n => {
                let mut i: Vec<Item> = v.into_iter().take(CABEN).map(|s| { let d = format!("{}:{}", s.ruta.strip_prefix(&raiz).unwrap_or(&s.ruta).display(), s.linea + 1); Item::Op(s.texto.clone(), d, Orden::IrASitio(id, s), true) }).collect();
                if n > CABEN { i.push(nota(format!("y {} más", n - CABEN))); }
                i
            }
        };
        self.menu = Some(Menu { x, y: y + 12.0, items, panel: id });
        self.repintar();
    }
    pub fn ir_a_sitio(&mut self, de: u32, s: Sitio) {
        // El archivo del que se sale se queda abierto, para poder volver.
        if let Some(v) = self.paneles.get_mut(&de).and_then(|p| p.vista.as_mut()).filter(|v| v.ruta != s.ruta) { v.previa = false; }
        self.ver_archivo(s.ruta, None, false);
        let f = self.foco();
        if let Some(v) = self.paneles.get_mut(&f).and_then(|p| p.vista.as_mut()) { v.codigo |= crate::lector::es_md(&v.ruta); v.destino = Some((s.linea, s.col)); }
        self.repintar();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn es(t: &str, n: &str, e: &str) -> Option<Clase> { t.match_indices(n).filter(|(a, _)| palabra(t, *a) == Some((*a, a + n.len()))).find_map(|(a, _)| clase_de(t, a, a + n.len(), e)) }
    #[test]
    fn reconoce_definiciones() {
        for (t, e) in [("    pub fn dato(&mut self) {", "rs"), ("struct dato;", "rs"), ("macro_rules! dato {", "rs"), ("export async function dato(a) {", "ts"), ("export const dato = () => {", "tsx"), ("  const dato = async (a) => {", "ts"), ("  async dato(a, b) {", "js"), ("  dato(a: string): Promise<void> {", "ts"), ("def dato(self):", "py"), ("dato = 3", "py"), ("func (s *Srv) dato(w http.W) error {", "go"), ("\u{3000}\u{a0}func (s *Srv) dato() {", "go"), ("    public async Task<int> dato(int a)", "cs"), ("CREATE TABLE IF NOT EXISTS dato (", "sql"), ("dato() {", "sh"), ("#define dato 3", "c"), ("export default class dato extends X {", "js")] { assert_eq!(es(t, "dato", e), Some(Clase::Fuerte), "{t}"); }
        for (t, e) in [("let dato = 1;", "rs"), ("let (a, dato) = x;", "rs"), ("if let Some(dato) = x {", "rs"), ("fn a(b: u8, dato: u8) {", "rs"), ("v.map(|dato| 1)", "rs"), ("for dato in v {", "rs"), ("  const { a, dato } = x;", "js"), ("  const dato = 3;", "js"), ("def a(b, dato=1):", "py")] { assert_eq!(es(t, "dato", e), Some(Clase::Local), "{t}"); }
        for (t, e) in [("    pub dato: u8,", "rs"), ("struct A { a: u8, dato: u8 }", "rs"), ("enum A { B, dato(u8) }", "rs"), ("  private dato: string;", "ts")] { assert_eq!(es(t, "dato", e), Some(Clase::Campo), "{t}"); }
        for (t, e) in [("self.dato();", "rs"), ("// fn dato()", "rs"), ("if dato(a) {", "rs"), ("match dato(a) {", "rs"), ("  dato(() => {", "js"), ("  return dato(a)", "js"), ("import dato from 'x';", "js"), ("A { dato: 1 }", "rs"), ("if (dato == 1) {", "js"), ("# def dato()", "py"), ("let x = \"fn dato\";", "rs"), ("println!(\"{}\", dato);", "rs")] { assert_eq!(es(t, "dato", e), None, "{t}"); }
    }
    #[test]
    fn encuentra_en_el_proyecto() {
        let d = std::env::temp_dir().join(format!("tlu-definir-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("src")).unwrap();
        assert!(crate::sistema::orden("git").arg("-C").arg(&d).args(["init", "-q"]).status().unwrap().success());
        std::fs::write(d.join("src/otro.rs"), "\nimpl A {\n    pub fn leer(&self) {}\n    pub fn propio(&self) {}\n}\n").unwrap();
        std::fs::write(d.join("src/tres.rs"), "pub fn leer() {}\n").unwrap();
        std::fs::write(d.join("x.js"), "function leer() {}\n").unwrap();
        let t = "fn propio() {}\nfn a(n: u8) {\n    let leer = 1;\n    self.leer(leer, n);\n    otro::leer();\n    self.propio();\n    nadie();\n}";
        let mut v = Vista::nueva(d.join("src/uno.rs"), None, false);
        v.recibir_texto(t.lines().map(|l| crate::visor::Linea { txt: l.into(), tonos: vec![] }).collect(), None);
        let ve = |l: usize, b: usize| { let (a, z) = palabra(&v.lineas()[l].txt, b).unwrap(); buscar(&v.a_buscar((l, a, z)), t).into_iter().map(|s| (s.ruta.file_name().unwrap().to_string_lossy().into_owned(), s.linea, s.col)).collect::<Vec<_>>() };
        let s = |r: &str, l, c| (r.to_string(), l, c);
        assert_eq!(ve(3, 10), [s("otro.rs", 2, 11), s("tres.rs", 0, 7)], "varias, y ninguna de otro lenguaje");
        assert_eq!(ve(3, 15), [s("uno.rs", 2, 8)], "la variable");
        assert_eq!(ve(3, 20), [s("uno.rs", 1, 5)], "el parámetro");
        assert_eq!(ve(4, 11), [s("otro.rs", 2, 11)], "la del módulo que dice");
        assert_eq!(ve(5, 10), [s("uno.rs", 0, 3)], "con self, la de este archivo");
        assert!(ve(6, 5).is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
