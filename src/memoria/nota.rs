//! Una nota: un `.md` normal, con el formato de Obsidian. Arriba, si las tiene, sus propiedades en YAML; dentro, `[[enlaces]]`.
use std::collections::HashSet;

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Clase { Persona, Metodologia, Skill, Proyecto, /** Suelta, o en una carpeta que hizo la persona. */ Otra }
impl Clase {
    pub const TODAS: [Clase; 4] = [Clase::Persona, Clase::Metodologia, Clase::Skill, Clase::Proyecto];
    pub fn carpeta(self) -> &'static str { match self { Clase::Persona => "Persona", Clase::Metodologia => "Metodologías", Clase::Skill => "Skills", Clase::Proyecto => "Proyectos", Clase::Otra => "" } }
    /// Como la llaman los agentes.
    pub fn clave(self) -> &'static str { match self { Clase::Persona => "persona", Clase::Metodologia => "metodologia", Clase::Skill => "skill", Clase::Proyecto => "proyecto", Clase::Otra => "otra" } }
    pub fn de_clave(s: &str) -> Option<Clase> { let s = llano(s); Clase::TODAS.into_iter().find(|c| s == c.clave() || s == llano(c.carpeta())) }
}
#[derive(Clone, Debug)]
pub struct Nota {
    /// Dónde está dentro de la memoria, siempre con `/`.
    pub ruta: String,
    pub titulo: String,
    pub clase: Clase,
    /// La carpeta de su proyecto. Sin ella vale en todas partes.
    pub proyecto: Option<String>,
    pub resumen: String,
    /// Otros nombres con los que se la enlaza.
    pub alias: Vec<String>,
    pub cuerpo: String,
    pub enlaces: Vec<String>,
    /// Cambia con el contenido: sirve para no pisar lo que otro escribió.
    pub version: String,
    /// Cuándo se tocó, en milisegundos.
    pub t: u64,
    /// Parece tener una clave escrita: no se entrega a los agentes.
    pub secreta: bool,
}
impl Nota {
    pub fn de(ruta: &str, crudo: &str, t: u64) -> Nota {
        let (props, cuerpo) = partir(crudo);
        let v: Vec<&str> = ruta.split('/').collect();
        let titulo = v.last().map(|n| sin_md(n)).unwrap_or_default().to_string();
        let clase = if v.len() < 2 { Clase::Otra } else { Clase::TODAS.into_iter().find(|c| llano(c.carpeta()) == llano(v[0])).unwrap_or(Clase::Otra) };
        let proyecto = (clase == Clase::Proyecto && v.len() > 2).then(|| v[1].to_string());
        let props = props.unwrap_or_default();
        let resumen = propiedad(props, "resumen").join(" ");
        let resumen = if resumen.trim().is_empty() { primera_linea(cuerpo) } else { una_linea(&resumen) };
        let mut enlaces = enlaces(cuerpo);
        for e in self::enlaces(props) { if !enlaces.contains(&e) { enlaces.push(e); } }
        Nota { ruta: ruta.into(), titulo, clase, proyecto, resumen, alias: propiedad(props, "aliases"), cuerpo: cuerpo.trim_matches('\n').into(), enlaces, version: version(crudo), t, secreta: super::secretos::parece(ruta).or_else(|| super::secretos::parece(crudo)).is_some() }
    }
    /// Dónde vale, dicho para la persona.
    pub fn donde(&self) -> String { match (self.clase, &self.proyecto) { (Clase::Proyecto, Some(p)) => format!("Proyecto {p}"), (Clase::Otra, _) => "Vale en todos los proyectos".into(), (c, _) => format!("{} · vale en todos los proyectos", c.carpeta()) } }
}

fn sin_md(s: &str) -> &str { match s.len().checked_sub(3).filter(|n| s.is_char_boundary(*n)) { Some(n) if s[n..].eq_ignore_ascii_case(".md") => &s[..n], _ => s } }
/// Lo que se ve de una línea: sin saltos ni caracteres de control.
pub fn una_linea(s: &str) -> String { s.split(|c: char| c.is_whitespace() || c.is_control()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ") }
pub fn corta(s: &str, n: usize) -> String { if s.chars().count() <= n { s.into() } else { s.chars().take(n.saturating_sub(1)).chain(['…']).collect() } }
fn primera_linea(c: &str) -> String { corta(&una_linea(c.lines().map(|l| l.trim_start_matches(['#', '-', '*', '>', ' ']).trim()).find(|l| !l.is_empty()).unwrap_or("")), 160) }
pub fn version(crudo: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    crudo.hash(&mut h);
    format!("{:016x}", h.finish())
}
/// Para comparar: sin mayúsculas ni tildes, estén escritas de una pieza o en dos (así las guarda macOS).
pub fn llano(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).filter(|c| !('\u{300}'..='\u{36f}').contains(c)).map(|c| match c { 'á' | 'à' | 'ä' | 'â' | 'ã' => 'a', 'é' | 'è' | 'ë' | 'ê' => 'e', 'í' | 'ì' | 'ï' | 'î' => 'i', 'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o', 'ú' | 'ù' | 'ü' | 'û' => 'u', 'ñ' => 'n', 'ç' => 'c', _ => c }).collect()
}

/// Separa las propiedades del texto. Solo cuentan si empiezan en la primera línea y se cierran.
pub fn partir(t: &str) -> (Option<&str>, &str) {
    let t = t.strip_prefix('\u{feff}').unwrap_or(t);
    let Some(l) = t.split_inclusive('\n').next().filter(|l| l.trim_end() == "---" && l.ends_with('\n')) else { return (None, t) };
    let mut i = l.len();
    for x in t[i..].split_inclusive('\n') {
        if x.trim_end() == "---" { return (Some(&t[l.len()..i]), &t[i + x.len()..]); }
        i += x.len();
    }
    (None, t)
}
/// La clave de una línea de primer nivel, y lo que sigue.
fn clave(l: &str) -> Option<(&str, &str)> { if l.starts_with([' ', '\t', '-', '#']) { return None; } let (k, v) = l.split_once(':')?; Some((k.trim(), v.trim())) }
fn valor(v: &str) -> String {
    let v = v.trim();
    if v.len() > 1 && v.starts_with('"') && v.ends_with('"') { return serde_json::from_str(v).unwrap_or_else(|_| v[1..v.len() - 1].into()); }
    if v.len() > 1 && v.starts_with('\'') && v.ends_with('\'') { return v[1..v.len() - 1].replace("''", "'"); }
    v.split(" #").next().unwrap_or(v).trim().into()
}
/// Lo que dice una propiedad: un valor, o los de su lista.
pub fn propiedad(props: &str, k: &str) -> Vec<String> {
    let mut l = props.lines().skip_while(|l| clave(l).is_none_or(|(c, _)| c != k));
    let Some((_, v)) = l.next().and_then(clave) else { return vec![] };
    let resto = l.take_while(|l| clave(l).is_none());
    let limpia = |v: Vec<String>| v.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>();
    if v.is_empty() { return limpia(resto.filter_map(|l| l.trim().strip_prefix('-')).map(valor).collect()); }
    if v.starts_with(['>', '|']) { return limpia(vec![resto.map(str::trim).collect::<Vec<_>>().join(" ")]); }
    if let Some(d) = v.strip_prefix('[').and_then(|v| v.strip_suffix(']')).filter(|d| !d.starts_with('[')) { return limpia(d.split(',').map(valor).collect()); }
    limpia(vec![valor(v)])
}
/// Cambia una propiedad sin tocar las demás: las que ponga la persona se quedan como estaban.
pub fn poner(props: &str, k: &str, v: &str) -> String {
    let (mut s, mut hecho, mut salta) = (String::new(), false, false);
    for l in props.lines() {
        if let Some((c, _)) = clave(l) { salta = c == k; if salta { if !hecho { s += &format!("{k}: {v}\n"); } hecho = true; } }
        if !salta { s += l; s.push('\n'); }
    }
    if !hecho { s += &format!("{k}: {v}\n"); }
    s
}
pub fn entre_comillas(s: &str) -> String { serde_json::to_string(s).unwrap_or_default() }

/// A qué notas enlaza un texto. Lo que va como código no cuenta.
/// Nadie enlaza tantas desde una nota: es para que un archivo raro no trabe la app.
pub const LAZOS: usize = 100;
pub fn enlaces(t: &str) -> Vec<String> {
    let (mut v, mut vistos, mut cerca) = (vec![], HashSet::new(), false);
    let mut suma = |d: &str| {
        let d = una_linea(sin_md(d.split(['#', '^']).next().unwrap_or("").trim()));
        let ajeno = d.rsplit_once('.').is_some_and(|(_, e)| ["png", "jpg", "jpeg", "webp", "gif", "svg", "bmp", "pdf", "mp3", "mp4", "canvas", "base"].contains(&e.to_lowercase().as_str()));
        if v.len() < LAZOS && !d.is_empty() && !ajeno && vistos.insert(llano(&d)) { v.push(d); }
    };
    for l in t.lines() {
        let q = l.trim_start();
        if q.starts_with("```") || q.starts_with("~~~") { cerca = !cerca; continue; }
        if cerca { continue; }
        // Con las comillas de código emparejadas, lo de dentro son los trozos impares.
        let n = l.matches('`').count();
        for (i, p) in l.split('`').enumerate() {
            if i % 2 == 1 && i < n { continue; }
            let mut r = p;
            while let Some(i) = r.find("[[") { let Some(f) = r[i..].find("]]") else { break }; suma(r[i + 2..i + f].split('|').next().unwrap_or("").trim_end_matches('\\')); r = &r[i + f + 2..]; }
            let mut r = p;
            while let Some(i) = r.find("](") { let Some(f) = r[i..].find(')') else { break }; let d = r[i + 2..i + f].trim_matches(['<', '>']); if !d.contains(':') && d.split('#').next().unwrap_or("").to_lowercase().ends_with(".md") { suma(d.replace("%20", " ").trim_start_matches("./")); } r = &r[i + f + 1..]; }
        }
    }
    v
}
/// Cambia a qué notas lleva un texto, sin tocar nada más. `f` recibe cada nombre y dice el nuevo. `None`: no cambió nada.
pub fn reenlazar(t: &str, f: &mut dyn FnMut(&str) -> Option<String>) -> Option<String> {
    let (mut s, mut cerca, mut hecho) = (String::with_capacity(t.len()), false, false);
    for l in t.split_inclusive('\n') {
        let q = l.trim_start();
        let marca = q.starts_with("```") || q.starts_with("~~~");
        cerca ^= marca;
        if cerca || marca { s += l; continue; }
        let n = l.matches('`').count();
        for (i, p) in l.split('`').enumerate() {
            if i > 0 { s.push('`'); }
            let mut r = p;
            while i % 2 == 0 || i >= n {
                let Some(i) = [r.find("[["), r.find("](")].into_iter().flatten().min() else { break };
                let nuestro = r[i..].starts_with("[[");
                s += &r[..i + 2];
                r = &r[i + 2..];
                let Some(fin) = r.find(if nuestro { "]]" } else { ")" }) else { continue };
                let d = &r[..fin];
                let (abre, d) = d.strip_prefix('<').filter(|_| !nuestro).map_or(("", d), |q| ("<", q));
                let n = d.find(if nuestro { &['|', '#', '^'][..] } else { &['#', '>'] }).unwrap_or(d.len());
                let n = d[..n].trim_end_matches('\\').len();
                let nuevo = if nuestro { f(&una_linea(sin_md(d[..n].trim()))) }
                    else if d[..n].contains(':') || !d[..n].to_lowercase().ends_with(".md") { None }
                    else { f(&una_linea(sin_md(d[..n].replace("%20", " ").trim_start_matches("./")))).map(|x| format!("{abre}{}.md", if abre.is_empty() { x.replace(' ', "%20") } else { x })) };
                if let Some(x) = nuevo { s += &x; s += &d[n..]; r = &r[fin..]; hecho = true; }
            }
            s += r;
        }
    }
    hecho.then_some(s)
}
/// La nota a la que apunta un enlace, como lo decide Obsidian: por su nombre o por el final de su ruta. Si hay varias, la que esté menos adentro.
pub fn resolver(v: &[Nota], d: &str) -> Option<usize> {
    let d = d.trim().trim_start_matches('/');
    let cuadra = |n: &Nota, f: &dyn Fn(&str) -> String| { let (r, q) = (f(sin_md(&n.ruta)), f(d)); r == q || r.ends_with(&format!("/{q}")) || n.alias.iter().any(|a| f(a) == q) };
    let busca = |f: &dyn Fn(&str) -> String| v.iter().enumerate().filter(|(_, n)| cuadra(n, f)).min_by_key(|(_, n)| (n.ruta.matches('/').count(), n.ruta.len())).map(|x| x.0);
    busca(&|s| s.to_lowercase()).or_else(|| busca(&llano))
}

/// Un título que sirve de nombre de archivo en cualquier sistema y no rompe los enlaces.
pub fn titulo(s: &str) -> Result<String, String> {
    if s.contains(['/', '\\']) || s.contains("..") || s.trim_start().starts_with('.') { return Err("El título es el nombre de la nota: no puede llevar barras, «..» ni empezar con un punto".into()); }
    if s.chars().any(char::is_control) { return Err("El título va en una sola línea".into()); }
    let t = una_linea(&sin_md(s.trim()).replace("%%", " ").replace(['#', '^', '[', ']', '|', ':', '<', '>', '"', '?', '*'], " "));
    let t = t.trim_end_matches(['.', ' ']).to_string();
    let base = t.split('.').next().unwrap_or("").trim().to_uppercase();
    if t.is_empty() { return Err("Falta el título".into()); }
    if t.chars().count() > 80 { return Err("El título es muy largo: que quepa en 80 letras".into()); }
    if ["CON", "PRN", "AUX", "NUL"].contains(&base.as_str()) || base.len() == 4 && (base.starts_with("COM") || base.starts_with("LPT")) && base.ends_with(|c: char| c.is_ascii_digit()) { return Err(format!("«{t}» es un nombre reservado de Windows: usa otro título")); }
    Ok(t)
}
/// Como `titulo`, pero siempre da uno: por el nombre no se pierde una nota.
pub fn titulo_libre(s: &str) -> String { titulo(&una_linea(&s.replace(['/', '\\'], " ").replace("..", " ")).trim_start_matches(['.', ' ']).chars().take(80).collect::<String>()).unwrap_or_else(|_| "Sin título".into()) }

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn lee_como_obsidian() {
        let n = Nota::de("Proyectos/tienda/Precios sin IVA.md", "---\ntags: [ventas, \"dos\"]\naliases:\n  - IVA\n  - 'Los precios'\nresumen: \"El IVA va \\\"aparte\\\": al pagar\"\n---\n\nVer [[Carrito#Pasos|el carrito]], ![[foto.png]] y [[carpeta/Otra.md]].\n`[[no]]` [x](Con%20espacio.md) [y](https://a.md)\n```\n[[tampoco]]\n```\n", 5);
        assert_eq!((n.titulo.as_str(), n.clase, n.proyecto.as_deref(), n.resumen.as_str()), ("Precios sin IVA", Clase::Proyecto, Some("tienda"), "El IVA va \"aparte\": al pagar"));
        assert_eq!(n.enlaces, ["Carrito", "carpeta/Otra", "Con espacio"]);
        assert_eq!(n.alias, ["IVA", "Los precios"]);
        // Sin propiedades, el resumen es la primera línea con algo.
        let n = Nota::de("Suelta.md", "# Hola\n\ntexto", 0);
        assert_eq!((n.clase, n.resumen.as_str(), n.cuerpo.as_str()), (Clase::Otra, "Hola", "# Hola\n\ntexto"));
        // Una raya suelta no son propiedades, y si no se cierran tampoco.
        assert_eq!(partir("texto\n---\na: 1\n---\n").0, None);
        assert_eq!(partir("---\na: 1\n").0, None);
        assert_eq!(partir("---\r\na: 1\r\n---\r\nx").0, Some("a: 1\r\n"));
        // Una carpeta sin tildes, o con ellas partidas, es la misma.
        assert_eq!(Nota::de("metodologias/a.md", "", 0).clase, Clase::Metodologia);
        assert_eq!(Nota::de("Metodologi\u{301}as/a.md", "", 0).clase, Clase::Metodologia);
    }
    #[test]
    fn respeta_lo_demas() {
        let p = "tags:\n  - uno\nresumen: >\n  viejo\n  largo\ncolor: azul # mío\n";
        assert_eq!(poner(p, "resumen", "\"nuevo\""), "tags:\n  - uno\nresumen: \"nuevo\"\ncolor: azul # mío\n");
        assert_eq!(propiedad(p, "resumen"), ["viejo largo"]);
        assert_eq!(propiedad(p, "color"), ["azul"]);
        assert_eq!(poner("a: 1\n", "b", "2"), "a: 1\nb: 2\n");
    }
    #[test]
    fn resuelve_enlaces() {
        let v = ["Proyectos/a/Precios.md", "Precios.md", "Persona/Cómo son.md"].map(|r| Nota::de(r, "", 0));
        assert_eq!((resolver(&v, "precios"), resolver(&v, "a/Precios"), resolver(&v, "como son"), resolver(&v, "nada")), (Some(1), Some(0), Some(2), None));
    }
    #[test]
    fn titulos() {
        for m in ["../fuera", "/etc/passwd", "a/b", "a\\b", "..", ".oculta", "", "CON", "com1", "a\nb", "###", &"x".repeat(81)] { assert!(titulo(m).is_err(), "{m}"); }
        assert_eq!(titulo("  Commits: [[sin]] coautor.md ").unwrap(), "Commits sin coautor");
        assert_eq!(titulo("¿Cómo?").unwrap(), "¿Cómo");
    }
}
