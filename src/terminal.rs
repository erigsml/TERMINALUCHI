//! Una terminal viva: la shell, su hilo de lectura y los bloques por comando.
//!
//! Los bloques se marcan dentro de la propia rejilla: las celdas del prompt llevan un
//! hipervínculo interno `tl-…:p:N` y las del comando `tl-…:c:N`. Así las marcas sobreviven al
//! desplazamiento y al cambio de tamaño sin llevar cuentas aparte.
use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::{Flags, Hyperlink as EnlaceCelda};
use alacritty_terminal::term::{Config as CfgTerm, Term};
use alacritty_terminal::vte::ansi::{CursorShape, CursorStyle, Handler, Hyperlink, Processor, Rgb};
use crate::pty;
use crate::shell::Shell;
use crate::sistema::azar;
use parking_lot::{Mutex, MutexGuard};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

#[derive(Debug)]
pub enum Aviso {
    Cambio,
    Fin(u32),
    Portapapeles(String),
    Mensaje(u32, String),
    ComandoIniciado(u32),
    ComandoTerminado(u32),
    Indice(Box<crate::uso::Indice>),
    Resumen(Box<crate::uso::Resumen>),
    /// Clic en un aviso del escritorio: panel y permiso para traer la ventana al frente.
    #[cfg_attr(windows, allow(dead_code))]
    IrDesdeAviso(u32, Option<String>),
    /// Color de marca de cada proyecto; con nombre vacío, el del diálogo abierto.
    Marcas(Vec<(String, u32)>),
    Puertos(Vec<crate::procesos::Puerto>),
    /// Historial de una shell que hay que pedir aparte (el de WSL).
    #[cfg_attr(unix, allow(dead_code))]
    Historia(Shell, Vec<u8>),
    Git(std::path::PathBuf, Option<crate::visor::Repo>),
    Vista(u32, u32, Box<crate::visor::Parte>),
}
pub type Proxy = winit::event_loop::EventLoopProxy<Aviso>;

#[derive(Clone, Copy)]
pub struct Medida { pub cols: usize, pub filas: usize }
impl Dimensions for Medida {
    fn total_lines(&self) -> usize { self.filas }
    fn screen_lines(&self) -> usize { self.filas }
    fn columns(&self) -> usize { self.cols }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fase { Arrancando, Prompt, Corriendo }

pub struct Bloque { pub id: u32, pub cmd: String, pub cwd: PathBuf, pub inicio: Instant, pub dur: Option<Duration>, pub salida: i32 }

pub struct Estado {
    pub titulo: String,
    pub cwd: PathBuf,
    pub bloques: VecDeque<Bloque>,
    pub fase: Fase,
    pub actual: u32,
    /// Comando a escribir en cuanto la shell muestre su primer prompt.
    pub pendiente: Option<String>,
}

pub struct Comun {
    pub id: AtomicU32,
    pub estado: Mutex<Estado>,
    salida: Mutex<Vec<u8>>,
    pub sucio: AtomicBool,
    pub ultima_salida: AtomicU64,
    /// Va en cada marca de bloque: así un archivo cualquiera no puede inventarlas al mostrarse.
    clave: String,
    tam: Mutex<WindowSize>,
    proxy: Proxy,
}
impl Comun {
    fn empujar(&self, b: &[u8]) { self.salida.lock().extend_from_slice(b); }
}

#[derive(Clone)]
pub struct Oyente(Arc<Comun>);
impl EventListener for Oyente {
    fn send_event(&self, e: Event) {
        let c = &self.0;
        match e {
            Event::Title(t) => c.estado.lock().titulo = t,
            Event::ResetTitle => c.estado.lock().titulo.clear(),
            Event::PtyWrite(t) => c.empujar(t.as_bytes()),
            Event::ClipboardStore(_, t) => { let _ = c.proxy.send_event(Aviso::Portapapeles(t)); }
            Event::ColorRequest(i, f) => {
                let t = crate::tema::actual();
                let v = match i { 256 => t.texto, 257 => t.fondo, 258 => t.acento, i => t.indexado(i as u8) };
                let col = Rgb { r: (v >> 16) as u8, g: (v >> 8) as u8, b: v as u8 };
                c.empujar(f(col).as_bytes());
            }
            Event::TextAreaSizeRequest(f) => { let t = *c.tam.lock(); c.empujar(f(t).as_bytes()); }
            _ => {}
        }
    }
}

pub type T = Term<Oyente>;
pub struct Terminal {
    pub term: Arc<Mutex<T>>,
    pub comun: Arc<Comun>,
    pty: pty::Pty,
    pub pid: i32,
    medida: Medida,
}

pub fn ahora_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub struct Arranque<'a> {
    pub id: u32,
    pub shell: Shell,
    pub cwd: &'a Path,
    pub medida: Medida,
    pub celda: (i32, i32),
    pub historial: usize,
    /// Programa a ejecutar en lugar de la shell.
    pub programa: Option<&'a [String]>,
    pub pendiente: Option<String>,
    /// Shell que se queda cargada, esperando a que se abra una pestaña.
    pub reserva: bool,
    pub cursor: CursorShape,
}

impl Terminal {
    pub fn abrir(a: Arranque, proxy: Proxy) -> std::io::Result<Terminal> {
        let clave = azar()?;
        let cwd = if a.cwd.is_dir() { a.cwd.to_path_buf() } else { crate::config::home() };
        let (pty, lazo) = pty::abrir(&pty::Pedido { shell: a.shell, programa: a.programa, cwd: &cwd, medida: a.medida, celda: a.celda, clave: &clave, reserva: a.reserva })?;
        let pid = pty.pid;
        let comun = Arc::new(Comun {
            id: AtomicU32::new(a.id),
            estado: Mutex::new(Estado { titulo: String::new(), cwd, bloques: VecDeque::new(), fase: if a.programa.is_some() { Fase::Corriendo } else { Fase::Arrancando }, actual: 0, pendiente: a.pendiente }),
            salida: Mutex::new(Vec::new()), sucio: AtomicBool::new(false), ultima_salida: AtomicU64::new(0), clave: format!("k={clave};"),
            tam: Mutex::new(WindowSize { num_lines: a.medida.filas as u16, num_cols: a.medida.cols as u16, cell_width: a.celda.0 as u16, cell_height: a.celda.1 as u16 }),
            proxy,
        });
        let cfg = CfgTerm { scrolling_history: a.historial, kitty_keyboard: true, default_cursor_style: CursorStyle { shape: a.cursor, blinking: false }, ..Default::default() };
        let term = Arc::new(Mutex::new(Term::new(cfg, &a.medida, Oyente(comun.clone()))));
        let (t, c) = (term.clone(), comun.clone());
        std::thread::Builder::new().name("terminal".into()).stack_size(256 << 10).spawn(move || {
            hilo(&t, &c, lazo);
            let _ = c.proxy.send_event(Aviso::Fin(c.id.load(Relaxed)));
        })?;
        Ok(Terminal { term, comun, pty, pid, medida: a.medida })
    }

    /// Convierte la shell de reserva en una pestaña de verdad.
    pub fn activar(&mut self, cwd: &Path, pendiente: Option<String>) {
        // La shell responde en cuanto recibe su carpeta: el estado tiene que estar listo antes.
        let mut e = self.comun.estado.lock();
        if self.pty.activar(cwd) { e.cwd = cwd.to_path_buf(); e.pendiente = pendiente; }
    }

    pub fn escribir(&self, b: &[u8]) {
        if b.is_empty() { return; }
        self.comun.empujar(b);
        self.pty.despertar();
    }

    pub fn redimensionar(&mut self, m: Medida, celda: (i32, i32)) {
        if (m.cols, m.filas) == (self.medida.cols, self.medida.filas) { return; }
        self.medida = m;
        self.term.lock().resize(m);
        *self.comun.tam.lock() = WindowSize { num_lines: m.filas as u16, num_cols: m.cols as u16, cell_width: celda.0 as u16, cell_height: celda.1 as u16 };
        self.pty.redimensionar(m, celda);
    }

    /// Proceso que está al frente ahora mismo (la shell, vim, claude…).
    pub fn al_frente(&self) -> i32 { self.pty.al_frente() }
}

/// Busca secuencias OSC de nuestro interés sin importar cómo vengan cortadas.
#[derive(Default)]
struct Lector { modo: u8, buf: Vec<u8> }
impl Lector {
    /// Llama a `f(fin, osc)` por cada OSC completa; `fin` es la posición tras su terminador.
    fn pasar(&mut self, b: &[u8], mut f: impl FnMut(usize, &[u8])) {
        let mut i = 0;
        while i < b.len() {
            match self.modo {
                0 => match memchr::memchr(0x1b, &b[i..]) { Some(p) => { self.modo = 1; i += p + 1; } None => return },
                1 => { self.modo = if b[i] == b']' { self.buf.clear(); 2 } else { 0 }; if b[i] != 0x1b { i += 1 } else { self.modo = 1; i += 1 } }
                2 => {
                    if b[i] == 7 { self.modo = 0; f(i + 1, &self.buf); }
                    else if b[i] == 0x1b { self.modo = 3; }
                    else if self.buf.len() < 4096 { self.buf.push(b[i]); }
                    i += 1;
                }
                _ => { self.modo = 0; if b[i] == b'\\' { i += 1; f(i, &self.buf); } }
            }
        }
    }
}

fn hilo(term: &Mutex<T>, c: &Comun, lazo: pty::Lazo) {
    let mut proc: Processor = Processor::new();
    let mut lector = Lector::default();
    lazo.correr(&c.salida, |b| {
        if let Some(b) = b {
            let mut t = term.lock();
            let mut desde = 0;
            lector.pasar(b, |fin, osc| {
                if osc.starts_with(b"133;") || osc.starts_with(b"7;") || osc.starts_with(b"9;") || osc.starts_with(b"777;") {
                    proc.advance(&mut *t, &b[desde..fin]);
                    desde = fin;
                    marca(&mut t, c, osc);
                }
            });
            proc.advance(&mut *t, &b[desde..]);
            MutexGuard::unlock_fair(t);
            c.ultima_salida.store(ahora_ms(), Relaxed);
        } else { proc.stop_sync(&mut *term.lock()); }
        avisar(c);
        proc.sync_timeout().sync_timeout()
    });
}

fn avisar(c: &Comun) {
    if !c.sucio.swap(true, Relaxed) { let _ = c.proxy.send_event(Aviso::Cambio); }
}

fn marca(t: &mut T, c: &Comun, osc: &[u8]) {
    let txt = String::from_utf8_lossy(osc);
    let mut e = c.estado.lock();
    if let Some(r) = txt.strip_prefix("7;") {
        if let Some(p) = crate::shell::carpeta(r) { e.cwd = p; }
    } else if let Some(r) = txt.strip_prefix("9;") {
        if !r.starts_with("4;") { let _ = c.proxy.send_event(Aviso::Mensaje(c.id.load(Relaxed), r.into())); }
    } else if let Some(r) = txt.strip_prefix("777;notify;") {
        let _ = c.proxy.send_event(Aviso::Mensaje(c.id.load(Relaxed), r.replace(';', ": ")));
    } else if let Some(r) = txt.strip_prefix("133;").and_then(|r| r.strip_prefix(&c.clave)) {
        match r.as_bytes().first() {
            Some(b'A') => {
                if e.fase != Fase::Prompt { e.actual += 1; }
                e.fase = Fase::Prompt;
                let n = e.actual;
                t.set_hyperlink(Some(Hyperlink { id: Some(n.to_string()), uri: format!("{}p:{n}", interno()) }));
            }
            Some(b'B') => {
                t.set_hyperlink(None);
                if let Some(p) = e.pendiente.take() { c.empujar(p.as_bytes()); c.empujar(b"\r"); }
            }
            Some(b'C') if e.fase == Fase::Prompt => {
                let n = e.actual;
                let mut cmd = String::new();
                if let Some(ini) = inicio_entrada(t, n) {
                    let fin = Point::new(t.grid().cursor.point.line - 1i32, t.last_column());
                    if ini <= fin {
                        cmd = t.bounds_to_string(ini, fin).trim_end().to_string();
                        let enlace = EnlaceCelda::new(Some(n), format!("{}c:{n}", interno()));
                        let mut p = ini;
                        while p <= fin {
                            let cel = &mut t.grid_mut()[p];
                            if p.column == Column(0) || cel.c != ' ' { cel.set_hyperlink(Some(enlace.clone())); cel.flags.insert(Flags::BOLD); }
                            p = siguiente(t, p);
                        }
                    }
                }
                // PowerShell manda además el comando: ConPTY a veces redibuja la línea y se pierde dónde empezaba.
                if let Some(x) = r.strip_prefix("C;").and_then(|x| base64::Engine::decode(&base64::engine::general_purpose::STANDARD, x).ok()).and_then(|x| String::from_utf8(x).ok()).filter(|x| !x.is_empty()) { cmd = x.trim_end().replace("\r\n", "\n"); }
                let cwd = e.cwd.clone();
                e.fase = Fase::Corriendo;
                // El título que dejó la shell (usuario@equipo) no es el del programa que empieza.
                e.titulo.clear();
                if e.bloques.len() > 1500 { e.bloques.pop_front(); }
                e.bloques.push_back(Bloque { id: n, cmd, cwd, inicio: Instant::now(), dur: None, salida: 0 });
                let _ = c.proxy.send_event(Aviso::ComandoIniciado(c.id.load(Relaxed)));
            }
            Some(b'D') if e.fase == Fase::Corriendo => {
                if let Some(b) = e.bloques.back_mut() {
                    b.dur = Some(b.inicio.elapsed());
                    b.salida = r.split(';').nth(1).and_then(|x| x.parse().ok()).unwrap_or(0);
                }
                let _ = c.proxy.send_event(Aviso::ComandoTerminado(c.id.load(Relaxed)));
            }
            _ => {}
        }
    }
}

pub fn siguiente(t: &T, p: Point) -> Point {
    if p.column >= t.last_column() { Point::new(p.line + 1i32, Column(0)) } else { Point::new(p.line, p.column + 1) }
}

/// Comienzo de los hipervínculos internos. Cambia en cada arranque, para que ningún programa pueda imitarlos.
pub fn interno() -> &'static str {
    static P: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    P.get_or_init(|| format!("tl-{}:", azar().expect("sin números al azar")))
}

/// Marca de la fila: ('p' o 'c', bloque).
pub fn marca_fila(t: &T, l: Line) -> Option<(u8, u32)> {
    let c = &t.grid()[l][Column(0)];
    c.extra.as_ref()?;
    let h = c.hyperlink()?;
    let (k, n) = h.uri().strip_prefix(interno())?.split_once(':')?;
    Some((*k.as_bytes().first()?, n.parse().ok()?))
}

/// Primera celda después del prompt, donde empieza lo que se escribe.
pub fn inicio_entrada(t: &T, id: u32) -> Option<Point> {
    let mut l = t.grid().cursor.point.line;
    let tope = t.topmost_line();
    loop {
        if marca_fila(t, l) == Some((b'p', id)) {
            let f = &t.grid()[l];
            let mut col = 0;
            for i in 0..t.columns() {
                if f[Column(i)].hyperlink().is_some_and(|h| h.uri().strip_prefix(interno()).is_some_and(|r| r.starts_with("p:"))) { col = i } else if i > col + 1 { break }
            }
            return Some(siguiente(t, Point::new(l, Column(col))));
        }
        if l <= tope { return None; }
        l -= 1i32;
    }
}

/// Bloque al que pertenece una fila.
pub fn bloque_en(t: &T, mut l: Line) -> Option<u32> {
    let tope = t.topmost_line();
    loop {
        if let Some((_, n)) = marca_fila(t, l) { return Some(n); }
        if l <= tope { return None; }
        l -= 1i32;
    }
}

/// (primera fila, última fila del comando, última fila de la salida)
pub fn limites(t: &T, id: u32) -> Option<(Line, Line, Line)> {
    let (tope, fondo) = (t.topmost_line(), t.bottommost_line());
    let (mut ini, mut cmd, mut fin) = (None, None, fondo);
    let mut l = fondo;
    loop {
        match marca_fila(t, l) {
            Some((_, n)) if n == id => { if cmd.is_none() { cmd = Some(l) } ini = Some(l); }
            Some((_, n)) if n > id => { if ini.is_none() { fin = l - 1i32 } }
            Some(_) => break,
            None => {}
        }
        if l <= tope { break; }
        l -= 1i32;
    }
    let (ini, cmd) = (ini?, cmd?);
    // Se descartan las filas vacías del final.
    while fin > cmd && t.grid()[fin].into_iter().all(|c| c.c == ' ') { fin -= 1i32; }
    Some((ini, cmd, fin.max(cmd)))
}

pub fn salida_de(t: &T, id: u32) -> String {
    match limites(t, id) {
        Some((_, cmd, fin)) if fin > cmd => t.bounds_to_string(Point::new(cmd + 1i32, Column(0)), Point::new(fin, t.last_column())).trim_end().to_string(),
        _ => String::new(),
    }
}

/// Abre las shells de verdad. Solo en Windows: ahí es donde la consola se mete en medio y redibuja.
#[cfg(all(test, windows))]
mod pruebas {
    use super::*;
    use winit::platform::windows::EventLoopBuilderExtWindows;

    fn espera(que: &str, t: &Terminal, f: impl Fn(&T, &Estado) -> bool) {
        let ini = Instant::now();
        while ini.elapsed() < Duration::from_secs(40) {
            { let g = t.term.lock(); let e = t.comun.estado.lock(); if f(&g, &e) { return; } }
            std::thread::sleep(Duration::from_millis(40));
        }
        let g = t.term.lock();
        let e = t.comun.estado.lock();
        let v: Vec<_> = e.bloques.iter().map(|b| (&b.cmd, b.salida, b.dur)).collect();
        panic!("{que}: fase {:?}, entrada {:?}, bloques {v:?}, pantalla:\n{}", e.fase, crate::app::App::entrada(&g, &e), g.bounds_to_string(Point::new(g.topmost_line(), Column(0)), Point::new(g.bottommost_line(), g.last_column())));
    }

    #[test]
    fn shells_de_windows() {
        for (n, b) in [("integracion.ps1", &include_bytes!("../shell/integracion.ps1")[..]), ("integracion.bash", &include_bytes!("../shell/integracion.bash")[..])] { std::fs::write(crate::config::dir_datos().join(n), b).unwrap(); }
        let el = winit::event_loop::EventLoop::<Aviso>::with_user_event().with_any_thread(true).build().unwrap();
        let escrito = |s: &'static str| move |g: &T, e: &Estado| crate::app::App::entrada(g, e).as_deref() == Some(s);
        let mut abiertas = 0;
        for s in [Shell::PowerShell, Shell::GitBash] {
            if crate::shell::programa(s).is_none() { continue; }
            abiertas += 1;
            let dir = std::env::temp_dir();
            let mut t = Terminal::abrir(Arranque { id: 1, shell: s, cwd: &dir, medida: Medida { cols: 100, filas: 30 }, celda: (8, 17), historial: 500, programa: None, pendiente: None, reserva: false, cursor: CursorShape::Beam }, el.create_proxy()).unwrap();
            let n = s.nombre();
            espera(&format!("{n}: prompt vacío"), &t, escrito(""));
            t.escribir(b"echo hola");
            espera(&format!("{n}: lo escrito"), &t, escrito("echo hola"));
            t.escribir(b"\r");
            espera(&format!("{n}: primer bloque"), &t, |g, e| e.fase == Fase::Prompt && e.bloques.back().is_some_and(|b| b.cmd == "echo hola" && b.salida == 0 && b.dur.is_some() && salida_de(g, b.id) == "hola"));
            t.escribir(b"cd ..\r");
            espera(&format!("{n}: carpeta"), &t, |_, e| e.fase == Fase::Prompt && e.bloques.len() == 2 && e.cwd.canonicalize().ok().as_deref() == dir.canonicalize().unwrap().parent());
            // Como el historial: se vacía la línea y se escribe otra encima.
            t.escribir(b"no-existe-xyz");
            espera(&format!("{n}: segunda entrada"), &t, escrito("no-existe-xyz"));
            t.escribir(b"\x15no-existe-abc");
            espera(&format!("{n}: Ctrl+U"), &t, escrito("no-existe-abc"));
            t.escribir(b"\r");
            espera(&format!("{n}: error"), &t, |_, e| e.fase == Fase::Prompt && e.bloques.back().is_some_and(|b| b.cmd == "no-existe-abc" && b.salida != 0));
            t.redimensionar(Medida { cols: 80, filas: 24 }, (8, 17));
            t.escribir(b"echo otra");
            espera(&format!("{n}: tras cambiar de tamaño"), &t, escrito("echo otra"));
            t.escribir(b"\r");
            espera(&format!("{n}: bloque tras cambiar de tamaño"), &t, |_, e| e.fase == Fase::Prompt && e.bloques.back().is_some_and(|b| b.cmd == "echo otra" && b.salida == 0));
        }
        assert!(abiertas > 0, "no hay ninguna shell");
    }
}
