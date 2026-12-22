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
use parking_lot::{Mutex, MutexGuard};
use std::collections::VecDeque;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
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
    IrDesdeAviso(u32, Option<String>),
    /// Color de marca de cada proyecto; con nombre vacío, el del diálogo abierto.
    Marcas(Vec<(String, u32)>),
    Puertos(Vec<crate::procesos::Puerto>),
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
    despertar: OwnedFd,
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
    maestro: Arc<OwnedFd>,
    pub pid: i32,
    medida: Medida,
    reserva: Option<OwnedFd>,
}

pub fn ahora_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn tuberia() -> std::io::Result<(OwnedFd, OwnedFd)> {
    let mut f = [0; 2];
    if unsafe { libc::pipe2(f.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } != 0 { return Err(std::io::Error::last_os_error()); }
    unsafe { Ok((OwnedFd::from_raw_fd(f[0]), OwnedFd::from_raw_fd(f[1]))) }
}

pub struct Arranque<'a> {
    pub id: u32,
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
        let ws = libc::winsize { ws_row: a.medida.filas as u16, ws_col: a.medida.cols as u16, ws_xpixel: 0, ws_ypixel: 0 };
        let (mut m, mut s) = (0, 0);
        if unsafe { libc::openpty(&mut m, &mut s, std::ptr::null_mut(), std::ptr::null_mut(), &ws as *const _ as *mut _) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        let (maestro, esclavo) = unsafe { (OwnedFd::from_raw_fd(m), OwnedFd::from_raw_fd(s)) };
        unsafe {
            libc::fcntl(m, libc::F_SETFD, libc::FD_CLOEXEC);
            libc::fcntl(s, libc::F_SETFD, libc::FD_CLOEXEC);
            libc::fcntl(m, libc::F_SETFL, libc::O_NONBLOCK);
            // Con IUTF8, borrar una tilde borra la letra entera.
            let mut t = std::mem::zeroed::<libc::termios>();
            if libc::tcgetattr(m, &mut t) == 0 { t.c_iflag |= libc::IUTF8; libc::tcsetattr(m, libc::TCSANOW, &t); }
        }
        let mut cmd = match a.programa {
            Some(p) => { let mut c = Command::new(&p[0]); c.args(&p[1..]); c }
            None => { let mut c = Command::new("/bin/bash"); c.arg("--rcfile").arg(crate::config::dir_datos().join("integracion.bash")).arg("-i"); c }
        };
        // La shell no debe heredar el rastro de la terminal o del agente que nos abrió.
        for (k, _) in std::env::vars_os() {
            let k = k.to_string_lossy();
            if k.starts_with("WARP") || k.starts_with("CLAUDE") || k.starts_with("VTE_") || k.starts_with("KONSOLE") || k.starts_with("ANTIGRAVITY_")
                || matches!(&*k, "COLORFGBG" | "WINDOWID" | "TMUX" | "AI_AGENT" | "NO_COLOR" | "TERM_SESSION_ID") { cmd.env_remove(&*k); }
        }
        cmd.env("TERM", "xterm-256color").env("COLORTERM", "truecolor").env("TERM_PROGRAM", "terminaluchi")
            .env("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION"));
        let clave = azar()?;
        cmd.env("TLU_CLAVE", &clave);
        let cwd = if a.cwd.is_dir() { a.cwd.to_path_buf() } else { crate::config::home() };
        cmd.current_dir(&cwd).env("PWD", &cwd);
        cmd.stdin(Stdio::from(esclavo.try_clone()?)).stdout(Stdio::from(esclavo.try_clone()?)).stderr(Stdio::from(esclavo));
        let mut reserva = None;
        let mut lado_hijo = None;
        if a.reserva {
            let (r, w) = tuberia()?;
            unsafe { libc::fcntl(r.as_raw_fd(), libc::F_SETFL, 0) };
            cmd.env("TLU_RESERVA", "1");
            reserva = Some(w);
            lado_hijo = Some(r);
        }
        let fd3 = lado_hijo.as_ref().map(|r| r.as_raw_fd());
        unsafe {
            cmd.pre_exec(move || {
                libc::setsid();
                libc::ioctl(0, libc::TIOCSCTTY as _, 0);
                for s in [libc::SIGCHLD, libc::SIGHUP, libc::SIGINT, libc::SIGQUIT, libc::SIGTERM, libc::SIGPIPE, libc::SIGALRM] { libc::signal(s, libc::SIG_DFL); }
                if let Some(f) = fd3 {
                    if f == 3 { libc::fcntl(3, libc::F_SETFD, 0); } else { libc::dup2(f, 3); }
                }
                Ok(())
            });
        }
        let mut hijo = cmd.spawn()?;
        drop(cmd);
        drop(lado_hijo);
        let pid = hijo.id() as i32;

        let (lee, escribe) = tuberia()?;
        let comun = Arc::new(Comun {
            id: AtomicU32::new(a.id),
            estado: Mutex::new(Estado { titulo: String::new(), cwd, bloques: VecDeque::new(), fase: if a.programa.is_some() { Fase::Corriendo } else { Fase::Arrancando }, actual: 0, pendiente: a.pendiente }),
            salida: Mutex::new(Vec::new()), despertar: escribe, sucio: AtomicBool::new(false), ultima_salida: AtomicU64::new(0), clave: format!("k={clave};"),
            tam: Mutex::new(WindowSize { num_lines: a.medida.filas as u16, num_cols: a.medida.cols as u16, cell_width: a.celda.0 as u16, cell_height: a.celda.1 as u16 }),
            proxy,
        });
        let cfg = CfgTerm { scrolling_history: a.historial, kitty_keyboard: true, default_cursor_style: CursorStyle { shape: a.cursor, blinking: false }, ..Default::default() };
        let term = Arc::new(Mutex::new(Term::new(cfg, &a.medida, Oyente(comun.clone()))));
        let maestro = Arc::new(maestro);
        let (t, c, m) = (term.clone(), comun.clone(), maestro.clone());
        std::thread::Builder::new().name("terminal".into()).stack_size(256 << 10).spawn(move || {
            hilo(&t, &c, &m, &lee);
            let _ = hijo.wait();
            let _ = c.proxy.send_event(Aviso::Fin(c.id.load(Relaxed)));
        })?;
        Ok(Terminal { term, comun, maestro, pid, medida: a.medida, reserva })
    }

    /// Convierte la shell de reserva en una pestaña de verdad.
    pub fn activar(&mut self, cwd: &Path, pendiente: Option<String>) {
        if let Some(fd) = self.reserva.take() {
            let mut e = self.comun.estado.lock();
            e.cwd = cwd.to_path_buf();
            e.pendiente = pendiente;
            let mut b = cwd.as_os_str().as_encoded_bytes().to_vec();
            b.push(b'\n');
            unsafe { libc::write(fd.as_raw_fd(), b.as_ptr() as _, b.len()) };
        }
    }

    pub fn escribir(&self, b: &[u8]) {
        if b.is_empty() { return; }
        self.comun.empujar(b);
        despierta(&self.comun);
    }

    pub fn redimensionar(&mut self, m: Medida, celda: (i32, i32)) {
        if (m.cols, m.filas) == (self.medida.cols, self.medida.filas) { return; }
        self.medida = m;
        self.term.lock().resize(m);
        *self.comun.tam.lock() = WindowSize { num_lines: m.filas as u16, num_cols: m.cols as u16, cell_width: celda.0 as u16, cell_height: celda.1 as u16 };
        let ws = libc::winsize { ws_row: m.filas as u16, ws_col: m.cols as u16, ws_xpixel: (m.cols as i32 * celda.0) as u16, ws_ypixel: (m.filas as i32 * celda.1) as u16 };
        unsafe { libc::ioctl(self.maestro.as_raw_fd(), libc::TIOCSWINSZ as _, &ws) };
    }

    /// Proceso que está al frente ahora mismo (la shell, vim, claude…).
    pub fn al_frente(&self) -> i32 { unsafe { libc::tcgetpgrp(self.maestro.as_raw_fd()) } }
}
impl Drop for Terminal {
    fn drop(&mut self) {
        // SIGHUP a la sesión, como hace cualquier terminal al cerrarse.
        let g = self.al_frente();
        unsafe {
            if g > 1 && g != self.pid { libc::kill(-g, libc::SIGHUP); }
            libc::kill(-self.pid, libc::SIGHUP);
        }
    }
}

fn despierta(c: &Comun) { unsafe { libc::write(c.despertar.as_raw_fd(), [1u8].as_ptr() as _, 1) }; }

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

fn hilo(term: &Mutex<T>, c: &Comun, maestro: &OwnedFd, lee: &OwnedFd) {
    let mut proc: Processor = Processor::new();
    let mut lector = Lector::default();
    let mut buf = vec![0u8; 64 << 10];
    loop {
        let quiere = if c.salida.lock().is_empty() { 0 } else { libc::POLLOUT };
        let mut p = [
            libc::pollfd { fd: maestro.as_raw_fd(), events: libc::POLLIN | quiere, revents: 0 },
            libc::pollfd { fd: lee.as_raw_fd(), events: libc::POLLIN, revents: 0 },
        ];
        let espera = proc.sync_timeout().sync_timeout().map(|t| t.saturating_duration_since(Instant::now()).as_millis() as i32 + 1).unwrap_or(-1);
        let n = unsafe { libc::poll(p.as_mut_ptr(), 2, espera) };
        if n < 0 { continue; }
        if n == 0 && espera >= 0 { proc.stop_sync(&mut *term.lock()); avisar(c); }
        if p[1].revents != 0 {
            let mut x = [0u8; 256];
            unsafe { while libc::read(lee.as_raw_fd(), x.as_mut_ptr() as _, 256) == 256 {} }
        }
        if p[0].revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0 {
            let n = unsafe { libc::read(maestro.as_raw_fd(), buf.as_mut_ptr() as _, buf.len()) };
            if n <= 0 {
                let e = std::io::Error::last_os_error().raw_os_error();
                if n < 0 && matches!(e, Some(libc::EAGAIN) | Some(libc::EINTR)) { continue; }
                return;
            }
            let b = &buf[..n as usize];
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
            avisar(c);
        }
        let mut s = c.salida.lock();
        if !s.is_empty() {
            let n = unsafe { libc::write(maestro.as_raw_fd(), s.as_ptr() as _, s.len()) };
            if n > 0 { s.drain(..n as usize); }
        }
    }
}

fn avisar(c: &Comun) {
    if !c.sucio.swap(true, Relaxed) { let _ = c.proxy.send_event(Aviso::Cambio); }
}

fn marca(t: &mut T, c: &Comun, osc: &[u8]) {
    let txt = String::from_utf8_lossy(osc);
    let mut e = c.estado.lock();
    if let Some(r) = txt.strip_prefix("7;") {
        // Se acepta tanto una ruta simple como file://equipo/ruta
        let r = r.strip_prefix("file://").map(|x| x.find('/').map(|i| &x[i..]).unwrap_or("/")).unwrap_or(r);
        if r.starts_with('/') { e.cwd = r.into(); }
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

fn azar() -> std::io::Result<String> {
    let mut b = [0u8; 16];
    std::io::Read::read_exact(&mut std::fs::File::open("/dev/urandom")?, &mut b)?;
    Ok(format!("{:032x}", u128::from_ne_bytes(b)))
}
/// Comienzo de los hipervínculos internos. Cambia en cada arranque, para que ningún programa pueda imitarlos.
pub fn interno() -> &'static str {
    static P: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    P.get_or_init(|| format!("tl-{}:", azar().expect("sin /dev/urandom")))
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
