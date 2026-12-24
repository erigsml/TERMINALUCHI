//! Buscar fuentes en Windows, que no tiene fontconfig: se leen los nombres de las instaladas.
use resvg::usvg::fontdb::{Database, Family, Query, Source, Stretch, Style, Weight};
use std::sync::OnceLock;

fn todas() -> &'static Database {
    static D: OnceLock<Database> = OnceLock::new();
    D.get_or_init(|| { let mut d = Database::new(); d.load_system_fonts(); d })
}

/// Devuelve (ruta, índice). Los pesos vienen en la escala de fontconfig.
pub fn buscar(familia: &str, reserva: &str, peso: i32, cursiva: bool, ch: Option<char>) -> Option<(String, usize)> {
    let d = todas();
    let peso = Weight(match peso { ..=80 => 400, 81..=180 => 600, _ => 700 });
    // Si la que pides no está, las que Windows trae de fábrica.
    let mono = reserva == "monospace" || ["mono", "code", "consol"].iter().any(|x| familia.to_lowercase().contains(x));
    let fabrica: &[&str] = if mono { &["Cascadia Mono", "Consolas", "Courier New"] } else { &["Segoe UI Variable Text", "Segoe UI", "Arial"] };
    let raras: &[&str] = if ch.is_some() { &["Segoe UI Symbol", "Segoe UI", "Segoe Fluent Icons", "Cambria Math", "Microsoft YaHei", "Yu Gothic", "MS Gothic", "Malgun Gothic", "Nirmala UI", "Leelawadee UI", "Ebrima"] } else { &[] };
    let lugar = |id| {
        let c = d.face(id)?;
        match &c.source { Source::File(p) | Source::SharedFile(p, _) => Some((p.to_string_lossy().into_owned(), c.index as usize)), Source::Binary(_) => None }
    };
    let tiene = |id, ch: char| d.with_face_data(id, |b, i| swash::FontRef::from_index(b, i as usize).is_some_and(|f| f.charmap().map(ch) != 0)).unwrap_or(false);
    for n in [familia].iter().chain(fabrica).chain(raras) {
        let q = Query { families: &[Family::Name(n)], weight: peso, stretch: Stretch::Normal, style: if cursiva { Style::Italic } else { Style::Normal } };
        if let Some(r) = d.query(&q).filter(|id| ch.is_none_or(|c| tiene(*id, c))).and_then(lugar) { return Some(r); }
    }
    match ch {
        // Las Nerd Fonts y demás: cualquiera que traiga ese símbolo.
        Some(c) => d.faces().find(|f| tiene(f.id, c)).and_then(|f| lugar(f.id)),
        None => d.faces().find_map(|f| lugar(f.id)),
    }
}

/// Nombres de las letras instaladas; con `fijas`, solo las de ancho fijo.
pub fn familias(fijas: bool) -> Vec<String> { todas().faces().filter(|f| !fijas || f.monospaced).filter_map(|f| f.families.first()).map(|f| f.0.clone()).collect() }
