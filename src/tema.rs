//! Temas. Acepta los mismos archivos `.yaml` que Warp: basta con dejarlos en
//! ~/.config/terminaluchi/temas/ (también se leen los que ya tengas en Warp).
use crate::lienzo::mezclar;
use parking_lot::RwLock;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tema {
    pub fondo: u32, pub barra: u32, pub texto: u32, pub acento: u32,
    pub linea: u32, pub sobre: u32, pub activo: u32, pub tenue: u32, pub apagado: u32,
    pub verde: u32, pub rojo: u32, pub ambar: u32,
    pub base: [u32; 16],
    /// Foto de fondo que trae el tema, y su intensidad.
    pub foto: Option<(&'static str, u8)>,
}
impl Tema {
    /// Los tonos de la interfaz se derivan del fondo y el texto, así cualquier tema se ve coherente.
    pub const fn nuevo(fondo: u32, texto: u32, acento: u32, base: [u32; 16]) -> Tema {
        Tema { fondo, texto, acento, base, barra: 0, linea: 0, sobre: 0, activo: 0, tenue: 0, apagado: 0, verde: base[2], rojo: base[1], ambar: base[3], foto: None }
    }
    pub fn derivar(mut self) -> Tema {
        let m = |a| mezclar(self.fondo, self.texto, a);
        (self.barra, self.sobre, self.linea, self.activo, self.apagado, self.tenue) = (m(8), m(18), m(26), m(32), m(98), m(150));
        self
    }
    /// Sobre una foto, los textos secundarios van más marcados.
    pub fn con_foto(mut self) -> Tema { (self.apagado, self.tenue) = (mezclar(self.fondo, self.texto, 140), mezclar(self.fondo, self.texto, 190)); self }
    /// El color de un tono del código.
    pub fn tono(&self, i: u8) -> u32 {
        match i { 0..=15 => self.base[i as usize], crate::tinta::COMENTARIO => self.tenue, crate::tinta::SIGNO => mezclar(self.fondo, self.texto, 180), _ => self.texto }
    }
    pub fn indexado(&self, i: u8) -> u32 {
        match i {
            0..=15 => self.base[i as usize],
            16..=231 => {
                let i = i as u32 - 16;
                let f = |v: u32| if v == 0 { 0 } else { 55 + 40 * v };
                f(i / 36) << 16 | f(i / 6 % 6) << 8 | f(i % 6)
            }
            _ => { let v = 8 + 10 * (i as u32 - 232); v << 16 | v << 8 | v }
        }
    }
}

#[rustfmt::skip]
const INCLUIDOS: &[(&str, Tema)] = &[
    ("Medianoche", Tema::nuevo(0x050506, 0xe8e8ea, 0x4cb4ff, [0x1d1d20,0xf0616d,0x5fd07a,0xf0c052,0x5fa8ff,0xc58af9,0x4fd0d6,0xd4d4d8,0x6b6b73,0xff8791,0x86e39c,0xffd677,0x8cc3ff,0xdab0ff,0x80e6ea,0xffffff])),
    ("Tokyo Night", Tema::nuevo(0x1a1b26, 0xc0caf5, 0x7aa2f7, [0x15161e,0xf7768e,0x9ece6a,0xe0af68,0x7aa2f7,0xbb9af7,0x7dcfff,0xa9b1d6,0x565f89,0xf7768e,0x9ece6a,0xe0af68,0x7aa2f7,0xbb9af7,0x7dcfff,0xc0caf5])),
    ("Catppuccin Mocha", Tema::nuevo(0x1e1e2e, 0xcdd6f4, 0x89b4fa, [0x45475a,0xf38ba8,0xa6e3a1,0xf9e2af,0x89b4fa,0xf5c2e7,0x94e2d5,0xbac2de,0x6c7086,0xf38ba8,0xa6e3a1,0xf9e2af,0x89b4fa,0xf5c2e7,0x94e2d5,0xffffff])),
    ("Dracula", Tema::nuevo(0x282a36, 0xf8f8f2, 0xbd93f9, [0x21222c,0xff5555,0x50fa7b,0xf1fa8c,0xbd93f9,0xff79c6,0x8be9fd,0xf8f8f2,0x6272a4,0xff6e6e,0x69ff94,0xffffa5,0xd6acff,0xff92df,0xa4ffff,0xffffff])),
    ("Gruvbox", Tema::nuevo(0x282828, 0xebdbb2, 0xfe8019, [0x3c3836,0xfb4934,0xb8bb26,0xfabd2f,0x83a598,0xd3869b,0x8ec07c,0xd5c4a1,0x928374,0xfb4934,0xb8bb26,0xfabd2f,0x83a598,0xd3869b,0x8ec07c,0xfbf1c7])),
    ("Nord", Tema::nuevo(0x2e3440, 0xd8dee9, 0x88c0d0, [0x3b4252,0xbf616a,0xa3be8c,0xebcb8b,0x81a1c1,0xb48ead,0x88c0d0,0xe5e9f0,0x616e88,0xbf616a,0xa3be8c,0xebcb8b,0x81a1c1,0xb48ead,0x8fbcbb,0xeceff4])),
    ("Rosé Pine", Tema::nuevo(0x191724, 0xe0def4, 0xebbcba, [0x26233a,0xeb6f92,0x9ccfd8,0xf6c177,0x31748f,0xc4a7e7,0xebbcba,0xe0def4,0x6e6a86,0xeb6f92,0x9ccfd8,0xf6c177,0x31748f,0xc4a7e7,0xebbcba,0xffffff])),
    ("Solarized", Tema::nuevo(0x002b36, 0xa9b7b8, 0x268bd2, [0x073642,0xdc322f,0x859900,0xb58900,0x268bd2,0xd33682,0x2aa198,0xeee8d5,0x586e75,0xcb4b16,0x93a70a,0xc99a10,0x4aa3e0,0x6c71c4,0x35bdb2,0xfdf6e3])),
    ("Claro", Tema::nuevo(0xfafafa, 0x242428, 0x0a78d1, [0x242428,0xc9303e,0x25803b,0x9a6700,0x0a64c2,0x8a3fc4,0x0f7b83,0x6a6a72,0x55555c,0xd8404e,0x2f9149,0xb07a08,0x2478d6,0x9c55d3,0x1a8f98,0x242428])),
];

static ACTUAL: RwLock<Tema> = RwLock::new(INCLUIDOS[0].1);
pub fn actual() -> Tema { *ACTUAL.read() }
pub fn poner(t: Tema) { *ACTUAL.write() = t; }

pub fn hex(s: &str) -> Option<u32> {
    let h = &s[s.find('#')? + 1..];
    let h: String = h.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    match h.len() {
        6 | 8 => u32::from_str_radix(&h[..6], 16).ok(),
        3 => u32::from_str_radix(&h.chars().flat_map(|c| [c, c]).collect::<String>(), 16).ok(),
        _ => None,
    }
}
/// Lee el YAML sencillo de los temas de Warp. Un degradado se queda con su primer color.
pub fn leer_yaml(t: &str) -> Option<Tema> {
    let (mut fondo, mut texto, mut acento, mut nombre_sec, mut grupo) = (None, None, None, String::new(), 0usize);
    let mut base = INCLUIDOS[0].1.base;
    let mut foto: Option<(&'static str, u8)> = None;
    for l in t.lines() {
        let s = l.trim();
        if s.is_empty() || s.starts_with('#') { continue; }
        let Some((k, v)) = s.split_once(':') else { continue };
        let sangria = l.len() - l.trim_start().len();
        if sangria == 0 { nombre_sec = k.into(); }
        match k { "normal" => grupo = 0, "bright" => grupo = 8, _ => {} }
        if nombre_sec == "background_image" {
            let v = v.trim().trim_matches(['"', '\'']);
            match k { "path" if !v.is_empty() => foto = Some((fija(v.into()), foto.map_or(30, |f| f.1))), "opacity" => foto = foto.map(|f| (f.0, v.parse::<f32>().map_or(30, |o| o.clamp(0.0, 100.0) as u8))), _ => {} }
            continue;
        }
        let Some(c) = hex(v) else { continue };
        match nombre_sec.as_str() {
            "background" => { fondo.get_or_insert(c); }
            "foreground" => texto = Some(c),
            "accent" => { acento.get_or_insert(c); }
            "terminal_colors" => if let Some(i) = ["black", "red", "green", "yellow", "blue", "magenta", "cyan", "white"].iter().position(|x| *x == k) { base[grupo + i] = c; },
            _ => {}
        }
    }
    Some(Tema { foto, ..Tema::nuevo(fondo?, texto?, acento?, base).derivar() })
}
/// Dónde está la foto de un tema. Un tema puede venir de internet: si la foto apunta a la red no se toca,
/// porque en Windows solo mirarla ya le manda tus credenciales a ese equipo.
fn ruta_foto(tema: &std::path::Path, foto: &str) -> Option<PathBuf> {
    let f = crate::config::expandir(foto);
    (!crate::visor::de_red(foto) && !crate::visor::de_red(&f.to_string_lossy())).then(|| tema.with_file_name(f))
}
/// Los temas se releen a menudo: cada ruta se guarda una sola vez.
fn fija(s: String) -> &'static str {
    static V: parking_lot::Mutex<Vec<&'static str>> = parking_lot::Mutex::new(vec![]);
    let mut v = V.lock();
    if let Some(x) = v.iter().find(|x| **x == s) { return x; }
    let x: &'static str = Box::leak(s.into_boxed_str());
    v.push(x);
    x
}

pub fn dir_temas() -> PathBuf { crate::config::dir_config().join("temas") }
pub fn todos() -> Vec<(String, Tema)> {
    let mut v: Vec<(String, Tema)> = INCLUIDOS.iter().map(|(n, t)| (n.to_string(), t.derivar())).collect();
    fn leer(d: PathBuf, prof: u8, v: &mut Vec<(String, Tema)>) {
        let Ok(r) = std::fs::read_dir(d) else { return };
        let mut fs: Vec<PathBuf> = r.flatten().map(|e| e.path()).collect();
        fs.sort();
        for p in fs {
            if p.is_dir() { if prof < 3 { leer(p, prof + 1, v) } continue; }
            if !p.extension().is_some_and(|e| e == "yaml" || e == "yml") { continue; }
            let Ok(txt) = std::fs::read_to_string(&p) else { continue };
            let Some(mut t) = leer_yaml(&txt) else { continue };
            // La ruta de la foto puede ser relativa a la carpeta del tema.
            t.foto = t.foto.and_then(|f| Some((fija(ruta_foto(&p, f.0)?.to_string_lossy().into_owned()), f.1)));
            // Si el archivo trae nombre se usa ese; si no, el del archivo.
            let propio = txt.lines().find_map(|l| l.strip_prefix("name:")).map(|n| n.trim().trim_matches(['"', '\'']).to_string()).filter(|n| !n.is_empty());
            let n: String = if let Some(n) = propio { n } else { p.file_stem().unwrap_or_default().to_string_lossy().split(['_', '-']).map(|w| { let mut c = w.chars(); c.next().map(|x| x.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }).collect::<Vec<_>>().join(" ") };
            if !v.iter().any(|x| x.0 == n) { v.push((n, t)); }
        }
    }
    leer(dir_temas(), 0, &mut v);
    leer(crate::config::home().join(".local/share/warp-terminal/themes"), 0, &mut v);
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn foto_de_un_tema() {
        let y = "background: '#000000'\naccent: '#61413d'\nforeground: '#ffffff'\nbackground_image:\n  path: a b.jpg\n  opacity: 45\n";
        assert_eq!(leer_yaml(y).unwrap().foto, Some(("a b.jpg", 45)));
        let r = |f| ruta_foto(std::path::Path::new("/t/x.yaml"), f);
        assert_eq!(r("a.jpg"), Some("/t/a.jpg".into()));
        assert_eq!(r("/f/a.jpg"), Some("/f/a.jpg".into()));
        for f in ["//h/x.jpg", r"\\h\x.jpg", r"/\h\x.jpg", r"\??\UNC\h\x.jpg", " //h/x.jpg"] { assert_eq!(r(f), None, "{f}"); }
        assert!(r("~///h/x.jpg").is_none_or(|p| !crate::visor::de_red(&p.to_string_lossy())));
    }
}
