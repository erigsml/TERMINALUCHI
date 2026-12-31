//! Etiquetas del prompt: Node, carpeta, rama y cambios. Las de la carpeta y la rama abren un selector para ir a otra.
use crate::app::{Accion, App};
use crate::config::home;
use crate::fuentes::MONO;
use crate::iconos::Icono;
use crate::interfaz::Grafico;
use crate::lienzo::{Lienzo, mezclar};
use crate::shell::Shell;
use crate::terminal::Fase;
use crate::uso::miles;
use alacritty_terminal::grid::Scroll;
use std::path::{Path, PathBuf, MAIN_SEPARATOR};
use winit::keyboard::{Key, NamedKey};

const ARRIBA: &str = "..";
const CABEN: usize = 9;
/// Una carpeta con más que esto no se recorre a mano.
const TOPE: usize = 3000;

/// La lista abierta desde el prompt: las carpetas de `base` o las ramas de su repositorio.
pub struct Selector { panel: u32, ramas: bool, base: PathBuf, filtro: String, todas: Vec<String>, sel: usize, desde: usize, x: i32, y: (i32, i32) }
impl Selector {
    fn sube(&self) -> bool { !self.ramas && self.base.parent().is_some() }
    fn filas(&self) -> Vec<&str> {
        let f = self.filtro.to_lowercase();
        let sube = self.sube() && ARRIBA.starts_with(&f);
        let (empiezan, resto): (Vec<&str>, Vec<&str>) = self.todas.iter().map(String::as_str).filter(|n| n.to_lowercase().contains(&f)).partition(|n| n.to_lowercase().starts_with(&f));
        sube.then_some(ARRIBA).into_iter().chain(empiezan).chain(resto).collect()
    }
    fn elegir(&mut self, i: usize) {
        self.sel = i.min(self.filas().len().saturating_sub(1));
        self.desde = self.desde.clamp((self.sel + 1).saturating_sub(CABEN), self.sel);
    }
    fn filtrar(&mut self, f: String) {
        self.filtro = f;
        self.desde = 0;
        // Al buscar, lo primero que coincide; sin buscar, la primera carpeta y no «..».
        let i = usize::from(self.filtro.is_empty() && self.filas().len() > 1 && self.sube());
        self.elegir(i);
    }
}

/// Subcarpetas por nombre; las ocultas, al final.
fn subcarpetas(d: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(d).into_iter().flatten().flatten().take(TOPE)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir() || t.is_symlink() && e.path().is_dir()))
        .filter_map(|e| e.file_name().into_string().ok())
        // Un salto de línea en el nombre ejecutaría lo que venga después.
        .filter(|n| !n.contains(char::is_control)).collect();
    v.sort_by_cached_key(|n| (n.starts_with('.'), n.to_lowercase()));
    v
}
/// Las otras ramas, de la más reciente a la más vieja. Las que solo están en el remoto van con su nombre a secas: `git switch` las crea.
fn otras_ramas(d: &Path) -> Vec<String> {
    let s = crate::visor::git(d, &["for-each-ref", "--sort=-committerdate", "--format=%(HEAD)%(refname)", "refs/heads", "refs/remotes"]).unwrap_or_default();
    nombres_de_ramas(&s)
}
fn nombres_de_ramas(s: &str) -> Vec<String> {
    let actual = s.lines().find_map(|l| l.strip_prefix("*refs/heads/"));
    let mut v: Vec<String> = vec![];
    for l in s.lines() {
        let r = l.trim_start_matches([' ', '*']);
        let Some(n) = r.strip_prefix("refs/heads/").or_else(|| r.strip_prefix("refs/remotes/").and_then(|r| r.split_once('/')).map(|r| r.1)) else { continue };
        if n != "HEAD" && Some(n) != actual && !v.iter().any(|x| x == n) { v.push(n.into()); }
        if v.len() >= TOPE { break; }
    }
    v
}
/// La orden para entrar en una subcarpeta, escrita para cada shell.
fn orden_cd(shell: Shell, nombre: &str) -> String {
    // «-x» parecería una opción y «~x», la casa de otro usuario.
    let n = if nombre.starts_with(['-', '~']) { format!("./{nombre}") } else { nombre.to_string() };
    // En PowerShell los corchetes son comodines.
    let literal = if shell == Shell::PowerShell && n.contains(['[', ']', '`']) { "-LiteralPath " } else { "" };
    format!("cd {literal}{}", shell.citar(&n))
}
/// La ruta con `~`; si no cabe, se queda con el final, que es lo que distingue una carpeta de otra.
fn ruta_corta(d: &Path, cabe: impl Fn(&str) -> bool) -> String {
    let s = match d.strip_prefix(home()) { Ok(r) if r.as_os_str().is_empty() => "~".into(), Ok(r) => format!("~{MAIN_SEPARATOR}{}", r.display()), Err(_) => d.display().to_string() };
    if cabe(&s) { return s; }
    let partes: Vec<&str> = s.split(MAIN_SEPARATOR).filter(|p| !p.is_empty()).collect();
    (1..partes.len()).map(|i| format!("…{MAIN_SEPARATOR}{}", partes[i..].join(&MAIN_SEPARATOR.to_string()))).find(|c| cabe(c)).unwrap_or_else(|| partes.last().map_or(s.clone(), |p| p.to_string()))
}

/// La letra de la terminal, en negrita.
const LETRA: u8 = MONO + 1;

struct Etiqueta { icono: Icono, color: u32, partes: Vec<(String, u32)>, accion: Accion }

impl App {
    /// Dibuja las etiquetas sobre la fila de la carpeta, que empieza en (x, y).
    pub fn pintar_etiquetas(&self, l: &mut Lienzo, g: &mut Grafico, id: u32, cwd: &Path, (x, y): (i32, i32), fin: i32) {
        let t = g.t;
        let mut v = vec![];
        // De Node y git solo se sabe en la carpeta del panel activo.
        let aqui = self.foco() == id && self.repo.0 == cwd;
        if let Some(n) = self.node.as_ref().filter(|_| aqui) { v.push(Etiqueta { icono: Icono::Node, color: t.verde, partes: vec![(n.clone(), t.verde)], accion: Accion::Nada }); }
        let carpeta = v.len();
        v.push(Etiqueta { icono: Icono::Carpeta, color: t.acento, partes: vec![(String::new(), mezclar(t.acento, t.texto, 150))], accion: Accion::Carpetas(id) });
        if let Some(r) = self.repo.1.as_ref().filter(|_| aqui) {
            let morado = t.base[5];
            v.push(Etiqueta { icono: Icono::Rama, color: morado, partes: vec![(r.rama.clone(), morado)], accion: Accion::Ramas(id) });
            let mut p = vec![];
            if r.mas > 0 { p.push((format!("+{}", miles(r.mas as u64)), t.verde)); }
            if r.menos > 0 { p.push((format!("−{}", miles(r.menos as u64)), t.rojo)); }
            if r.nuevos > 0 { p.push((format!("{} {}", r.nuevos, if r.nuevos == 1 { "nuevo" } else { "nuevos" }), t.ambar)); }
            if p.is_empty() { p.push(("sin cambios".into(), t.tenue)); }
            v.push(Etiqueta { icono: Icono::Cambios, color: t.tenue, partes: p, accion: Accion::VerCambios });
        }
        let (tam, hueco, alto) = (g.px * 0.94, g.p(8.0), g.celda.1 + g.p(4.0));
        let fijo = g.p(31.0) as f32;
        let sep = 7.0 * g.s;
        let ancho = |g: &mut Grafico, e: &Etiqueta| fijo + e.partes.iter().map(|p| g.fuentes.ancho(LETRA, tam, &p.0)).sum::<f32>() + sep * e.partes.len().saturating_sub(1) as f32;
        // La carpeta se queda con el espacio que dejan las demás.
        let otras: f32 = v.iter().enumerate().filter(|(i, _)| *i != carpeta).map(|(_, e)| ancho(g, e) + hueco as f32).sum();
        let libre = ((fin - x) as f32 - otras - fijo).max(80.0 * g.s);
        let celda = std::cell::RefCell::new(&mut *g);
        let ruta = ruta_corta(cwd, |s| celda.borrow_mut().fuentes.ancho(LETRA, tam, s) <= libre);
        v[carpeta].partes[0].0 = ruta;
        // La fila de arriba del prompt está vacía: se sube un poco para no tocar lo que se escribe.
        let (y, mut x) = (y - g.p(9.0), x);
        for e in &v {
            let w = ancho(g, e) as i32;
            if x + w > fin { break; }
            let r = (x, y, w, alto);
            let abierta = self.selector.as_ref().is_some_and(|s| e.accion == if s.ramas { Accion::Ramas(s.panel) } else { Accion::Carpetas(s.panel) });
            // La de Node solo informa: el clic sigue siendo de la terminal.
            let en = e.accion != Accion::Nada && g.zona(r, e.accion.clone());
            l.redondo(x, y, w, alto, 5.0 * g.s, if en || abierta { t.activo } else { t.sobre }, 255);
            l.borde(x, y, w, alto, 5.0 * g.s, if en || abierta { mezclar(t.linea, e.color, 120) } else { t.linea }, 255);
            let cy = (y + alto / 2) as f32;
            g.icono(l, e.icono, (x + g.p(13.0)) as f32, cy, 13.5, e.color);
            let mut tx = (x + g.p(23.0)) as f32;
            for (s, c) in &e.partes { g.fuentes.texto(l, LETRA, tam, s, tx, cy + tam * 0.35, *c); tx += g.fuentes.ancho(LETRA, tam, s) + sep; }
            x += w + hueco;
        }
    }

    pub fn abrir_selector(&mut self, id: u32, ramas: bool) {
        if self.selector.take().is_some_and(|s| s.panel == id && s.ramas == ramas) { self.repintar(); return; }
        let i = self.activa;
        if let Some(p) = self.pestanas.get_mut(i) { p.enfocar(id); }
        let a = if ramas { Accion::Ramas(id) } else { Accion::Carpetas(id) };
        let Some(r) = self.g.as_ref().and_then(|g| g.zonas.iter().find(|z| z.1 == a).map(|z| z.0)) else { return };
        let base = self.cwd(id);
        let mut s = Selector { panel: id, ramas, todas: if ramas { otras_ramas(&base) } else { subcarpetas(&base) }, base, filtro: String::new(), sel: 0, desde: 0, x: r.0, y: (r.1, r.1 + r.3) };
        s.filtrar(String::new());
        self.selector = Some(s);
        self.repintar();
    }
    pub fn elegir_fila(&mut self, i: usize) {
        let Some(s) = self.selector.take() else { return };
        self.repintar();
        let Some(n) = s.filas().get(i).map(|n| n.to_string()) else { return };
        let Some(p) = self.panel().filter(|_| self.foco() == s.panel) else { return };
        let Some(t) = &p.viva else { return };
        t.term.lock().scroll_display(Scroll::Bottom);
        // Si mientras tanto empezó un comando o cambió de carpeta, la lista ya no vale.
        if { let e = t.comun.estado.lock(); e.fase != Fase::Prompt || e.cwd != s.base } { return; }
        let shell = p.shell;
        let vacio = self.prompt().is_some_and(|p| p.0.is_empty());
        // Con algo a medio escribir no se borra nada: se añade el nombre o la ruta.
        let texto = if vacio && s.ramas { format!("git switch {}\r", shell.citar(&n)) } else if vacio { orden_cd(shell, &n) + "\r" } else if s.ramas { shell.citar(&n) } else {
            let d = if n == ARRIBA { s.base.parent().map(PathBuf::from).unwrap_or(s.base) } else { s.base.join(&n) };
            shell.citar(&d.to_string_lossy())
        };
        self.teclear(texto.as_bytes());
    }
    /// Devuelve `false` si la tecla no era para el selector.
    pub fn teclear_selector(&mut self, k: &Key, texto: Option<&str>, combinada: bool) -> bool {
        let Some(s) = &mut self.selector else { return false };
        let n = s.filas().len();
        match k {
            Key::Named(NamedKey::Escape) => self.selector = None,
            Key::Named(NamedKey::Enter | NamedKey::Tab) => { let i = s.sel; self.elegir_fila(i); }
            Key::Named(NamedKey::ArrowDown) if n > 0 => s.elegir((s.sel + 1) % n),
            Key::Named(NamedKey::ArrowUp) if n > 0 => s.elegir((s.sel + n - 1) % n),
            Key::Named(NamedKey::PageDown) => s.elegir(s.sel + CABEN),
            Key::Named(NamedKey::PageUp) => s.elegir(s.sel.saturating_sub(CABEN)),
            Key::Named(NamedKey::Backspace) => { let mut f = std::mem::take(&mut s.filtro); if combinada { f.clear(); } else { f.pop(); } s.filtrar(f); }
            _ if combinada => { self.selector = None; self.repintar(); return false; }
            _ => if let Some(x) = texto.filter(|x| !x.contains(char::is_control)) { let f = format!("{}{x}", s.filtro); s.filtrar(f); },
        }
        self.repintar();
        true
    }
    pub fn girar_selector(&mut self, n: i32) {
        if let Some(s) = &mut self.selector { let i = (s.sel as i32 - n).max(0) as usize; s.elegir(i); }
        self.repintar();
    }
    pub fn pintar_selector(&mut self, l: &mut Lienzo, g: &mut Grafico) {
        if self.selector.as_ref().is_some_and(|s| s.panel != self.foco()) { self.selector = None; }
        let Some(s) = &self.selector else { return };
        let t = g.t;
        let filas = s.filas();
        let (hi, m, cab) = (g.p(25.0), g.p(5.0), g.p(33.0));
        let w = g.p(360.0).min(l.w - g.p(16.0));
        let h = cab + 2 * m + filas.len().clamp(1, CABEN) as i32 * hi;
        let x = s.x.min(l.w - w - g.p(8.0)).max(0);
        let y = if s.y.1 + h + g.p(8.0) > l.h { (s.y.0 - h - g.p(4.0)).max(0) } else { s.y.1 + g.p(4.0) };
        for i in 1..=7 { l.redondo(x - i, y - i + g.p(3.0), w + 2 * i, h + 2 * i, 8.0 * g.s + i as f32, 0, 13); }
        g.zona((x, y, w, h), Accion::Nada);
        l.redondo(x, y, w, h, 8.0 * g.s, mezclar(t.fondo, t.texto, 18), 255);
        l.borde(x, y, w, h, 8.0 * g.s, t.activo, 255);
        let cy = (y + cab / 2) as f32;
        g.icono(l, Icono::Buscar, (x + g.p(17.0)) as f32, cy, 12.5, t.tenue);
        let tx = (x + g.p(32.0)) as f32;
        if s.filtro.is_empty() { g.txt(l, if s.ramas { "Buscar ramas…" } else { "Buscar carpetas…" }, tx + 3.0 * g.s, cy + 4.2 * g.s, 12.5, t.apagado); } else { g.txt_max(l, &s.filtro, tx, cy + 4.2 * g.s, 12.5, (w - g.p(46.0)) as f32, t.texto); }
        let fin = g.ancho(&s.filtro, 12.5).min((w - g.p(46.0)) as f32);
        l.rect((tx + fin) as i32, y + g.p(9.0), g.p(1.0).max(1), cab - g.p(18.0), t.acento);
        l.rect(x + 1, y + cab, w - 2, 1, t.linea);
        if filas.is_empty() { g.txt(l, if !s.ramas { "No hay carpetas con ese nombre" } else if s.todas.is_empty() { "No hay otras ramas" } else { "No hay ramas con ese nombre" }, tx, (y + cab + m + hi / 2) as f32 + 4.2 * g.s, 12.0, t.apagado); }
        for (i, n) in filas.iter().enumerate().skip(s.desde).take(CABEN) {
            let r = (x + m, y + cab + m + (i - s.desde) as i32 * hi, w - 2 * m, hi);
            let en = g.zona(r, Accion::ElegirFila(i));
            let act = i == s.sel;
            if act || en { l.redondo(r.0, r.1, r.2, r.3, 5.0 * g.s, if act { t.acento } else { t.sobre }, 255); }
            let claro = crate::interfaz::contraste(t.acento);
            let oculta = n.starts_with('.');
            let tono = if s.ramas { t.base[5] } else { t.acento };
            let (icono, texto) = if *n == ARRIBA { (Icono::Subir, ".. (carpeta de arriba)") } else { (if s.ramas { Icono::Rama } else { Icono::Carpeta }, *n) };
            let cy = (r.1 + hi / 2) as f32;
            g.icono(l, icono, (r.0 + g.p(12.0)) as f32, cy, 12.5, if act { claro } else if oculta { t.tenue } else { tono });
            g.txt_max(l, texto, (r.0 + g.p(27.0)) as f32, cy + 4.2 * g.s, 12.5, (r.2 - g.p(36.0)) as f32, if act { claro } else if oculta { t.tenue } else { t.texto });
        }
    }
}

/// La versión de Node, si la carpeta es de un proyecto que lo usa.
pub fn version_node(d: &Path) -> Option<String> {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static ULTIMA: Mutex<Option<(Instant, Option<String>)>> = Mutex::new(None);
    // Las rutas de red y las de adentro de WSL usan otro Node.
    if d.to_string_lossy().starts_with(r"\\") { return None; }
    // Se busca hasta la raíz del repositorio.
    let mut raiz = false;
    if !d.ancestors().take_while(|p| !std::mem::replace(&mut raiz, p.join(".git").exists())).any(|p| p.join("package.json").is_file()) { return None; }
    let mut u = ULTIMA.lock().ok()?;
    if let Some((_, v)) = u.as_ref().filter(|u| u.0.elapsed() < Duration::from_secs(60)) { return v.clone(); }
    let v = crate::sistema::orden("node").arg("--version").current_dir(home()).output().ok().filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|v| v.starts_with('v') && v.len() < 20);
    *u = Some((Instant::now(), v.clone()));
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn cd_seguro_en_cada_shell() {
        assert_eq!(orden_cd(Shell::PowerShell, ".."), "cd ..");
        assert_eq!(orden_cd(Shell::PowerShell, "Mis cosas"), "cd 'Mis cosas'");
        assert_eq!(orden_cd(Shell::PowerShell, "a[b]"), "cd -LiteralPath 'a[b]'");
        assert_eq!(orden_cd(Shell::GitBash, "a;rm b"), "cd 'a;rm b'");
        assert_eq!(orden_cd(Shell::Bash, "-x"), "cd ./-x");
        assert_eq!(orden_cd(Shell::Bash, "~ana"), "cd ./~ana");
        assert_eq!(orden_cd(Shell::Wsl, "a b"), "cd 'a b'");
    }
    #[test]
    fn filtra_y_ordena() {
        let mut s = Selector { panel: 1, ramas: false, base: home().join("x"), filtro: String::new(), todas: ["certs", "db", "docs", "src"].map(String::from).into(), sel: 0, desde: 0, x: 0, y: (0, 0) };
        s.filtrar(String::new());
        assert_eq!((s.filas(), s.sel), (vec!["..", "certs", "db", "docs", "src"], 1));
        // Primero lo que empieza así y luego lo que lo contiene.
        s.filtrar("S".into());
        assert_eq!((s.filas(), s.sel), (vec!["src", "certs", "docs"], 0));
        s.filtrar("nada".into());
        assert!(s.filas().is_empty());
        s.elegir(5);
        assert_eq!(s.sel, 0);
    }
    #[test]
    fn ramas_sin_repetir() {
        let s = "*refs/heads/main\n refs/remotes/origin/main\n refs/heads/arreglo\n refs/remotes/origin/HEAD\n refs/remotes/origin/arreglo\n refs/remotes/origin/ana/nueva\n";
        assert_eq!(nombres_de_ramas(s), ["arreglo", "ana/nueva"]);
        assert!(nombres_de_ramas("").is_empty());
    }
    #[test]
    fn la_ruta_conserva_el_final() {
        let d = home().join("uno").join("dos").join("tres");
        let b = MAIN_SEPARATOR;
        assert_eq!(ruta_corta(&d, |_| true), format!("~{b}uno{b}dos{b}tres"));
        assert_eq!(ruta_corta(&d, |s| s.chars().count() <= 10), format!("…{b}dos{b}tres"));
        assert_eq!(ruta_corta(&d, |_| false), "tres");
        assert_eq!(ruta_corta(&home(), |_| true), "~");
    }
}
