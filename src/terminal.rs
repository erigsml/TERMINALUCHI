//! Una terminal viva: la shell, su hilo de lectura y los bloques por comando.
//!
//! Los bloques se marcan dentro de la propia rejilla: las celdas del prompt llevan un
//! hipervínculo interno `tl-…:p:N` y las del comando `tl-…:c:N`. Así las marcas sobreviven al
//! desplazamiento y al cambio de tamaño sin llevar cuentas aparte.
use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::{Flags, Hyperlink as EnlaceCelda};
use alacritty_terminal::term::{Config as CfgTerm, Term, TermMode};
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
    /// Lo que va oyendo el dictado, y de cuál es.
    Dictado(u64, crate::dictado::Dicho),
    /// Cuánto se ha bajado del modelo de dictado, o cómo acabó.
    BajaDictado(u64, Option<Result<(), String>>),
    /// Cómo acabó de importarse un modelo de dictado.
    ImportaDictado(Result<(), String>),
    /// Los micrófonos que hay.
    Microfonos(Vec<String>),
    /// Lo dictado, ya pulido, y de qué encargo es.
    Pulido(u64, Result<String, String>),
    /// Los modelos del proveedor que pule, y de qué pregunta son.
    ModelosPulir(u64, Result<Vec<String>, String>),
    /// Un proceso pide algo del Baúl, o dejó de esperarlo.
    #[cfg_attr(windows, allow(dead_code))]
    Pide(Box<crate::pedidos::Pedido>),
    #[cfg_attr(windows, allow(dead_code))]
    Retira(u64),
    /// Terminó de agregarse el Baúl a un agente.
    #[cfg_attr(windows, allow(dead_code))]
    Conecta(u8, Result<(), String>),
    /// Terminó de probarse la clave maestra.
    Baul(u64, Box<Result<crate::boveda::Boveda, crate::boveda::Fallo>>),
    Fin(u32),
    Portapapeles(String),
    /// Archivos soltados en la ventana y dónde, sin contar la escala de la pantalla.
    #[cfg_attr(windows, allow(dead_code))]
    Suelta(Vec<std::path::PathBuf>, f32, f32, /** Salió de esta misma ventana. */ bool),
    /// Un dibujo sacado como imagen, y si era para copiarlo.
    Exportado(bool, Result<std::path::PathBuf, String>),
    /// Terminó algo con archivos: qué decir si falló, y lo que quedó hecho.
    Archivos(&'static str, Result<Vec<std::path::PathBuf>, String>),
    Mensaje(u32, String),
    /// Lo que dice el agente de un chat: panel, qué arranque y qué.
    Charla(u32, u64, Box<crate::charla::motor::Evento>),
    /// Archivos para adjuntar a un chat; si no hay, el texto que se pegó.
    Adjuntos(u32, Result<Vec<std::path::PathBuf>, String>, String),
    /// Lo que pasó con la copia aparte de un chat.
    Tarea(u32, crate::charla::Hecho),
    /// Lo que va diciendo un `!orden` de un chat y, si ya terminó, con qué código.
    Orden(u32, std::sync::Arc<std::sync::atomic::AtomicBool>, String, Option<i32>),
    /// La carpeta elegida para un chat, si no se canceló, y si es para seguir ahí la misma conversación.
    CarpetaMemoria(Result<Option<std::path::PathBuf>, String>),
    CarpetaChat(u32, bool, Result<Option<std::path::PathBuf>, String>),
    /// El agente de un chat le pide algo a la app: abrir otra sesión, saber cómo va…
    Orquesta(u32, String, serde_json::Value, std::sync::mpsc::Sender<Result<String, String>>),
    /// Lo mismo, pedido por un proceso de una terminal.
    #[cfg(unix)]
    OrquestaDe(i32, String, serde_json::Value, std::sync::mpsc::Sender<Result<String, String>>),
    /// Los archivos de la carpeta de un chat, para mencionarlos con «@».
    Listado(u32, Vec<String>),
    Consumo(&'static str, Result<crate::charla::consumo::Cuenta, String>),
    /// Lo que gastó cada agente: hoy, en 7 días y en 30.
    Gastado(crate::charla::consumo::Gastos),
    /// Los que ofrece ahora, por su id.
    Modelos(&'static str, Vec<String>),
    FotoCharla(u32, std::path::PathBuf, Option<image::RgbaImage>),
    /** La imagen del visor, entera. */ FotoLupa(std::path::PathBuf, Option<image::RgbaImage>),
    ComandoIniciado(u32),
    ComandoTerminado(u32),
    /// La shell de un panel cambió de carpeta.
    Carpeta(u32),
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
    /// Carpeta, su repositorio y la versión de Node si es un proyecto que lo usa.
    /// Lo que se halló tras un Ctrl + clic: panel, archivo, línea, palabra, sitios y dónde se tocó.
    Definido(u32, std::path::PathBuf, usize, String, Vec<crate::definir::Sitio>, (f32, f32)),
    Estados(Box<crate::estados::Estados>, std::time::Duration),
    Git(std::path::PathBuf, Option<crate::visor::Repo>, Option<String>),
    Vista(u32, u32, Box<crate::visor::Parte>),
    /// Se guardó config.toml.
    Config,
    /// El escritorio está en modo oscuro (o claro).
    Oscuro(bool),
    /// Foto de fondo lista, con su tamaño.
    Mural(Result<Vec<u32>, String>, i32, i32),
    Mini(std::path::PathBuf, Vec<u32>),
    /// Foto elegida en el diálogo, o por qué no se pudo abrir.
    Foto(Result<std::path::PathBuf, String>),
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
    /// La última vez que se le mandó algo al programa: teclas, ratón, foco u otro tamaño. Lo que conteste enseguida no es trabajo suyo.
    pub toque: AtomicU64,
    /// Hasta cuándo repasar las marcas de la pantalla (ver `remarcar`).
    repaso: AtomicU64,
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

fn opciones(historial: usize, cursor: CursorShape) -> CfgTerm { CfgTerm { scrolling_history: historial, kitty_keyboard: true, default_cursor_style: CursorStyle { shape: cursor, blinking: false }, ..Default::default() } }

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
            salida: Mutex::new(Vec::new()), sucio: AtomicBool::new(false), ultima_salida: AtomicU64::new(0), toque: AtomicU64::new(0), repaso: AtomicU64::new(0), clave: format!("k={clave};"),
            tam: Mutex::new(WindowSize { num_lines: a.medida.filas as u16, num_cols: a.medida.cols as u16, cell_width: a.celda.0 as u16, cell_height: a.celda.1 as u16 }),
            proxy,
        });
        let term = Arc::new(Mutex::new(Term::new(opciones(a.historial, a.cursor), &a.medida, Oyente(comun.clone()))));
        let (t, c) = (term.clone(), comun.clone());
        std::thread::Builder::new().name("terminal".into()).stack_size(256 << 10).spawn(move || {
            hilo(&t, &c, lazo);
            let _ = c.proxy.send_event(Aviso::Fin(c.id.load(Relaxed)));
        })?;
        Ok(Terminal { term, comun, pty, pid, medida: a.medida })
    }

    /// Convierte la shell de reserva en una pestaña de verdad.
    /// Cambia el historial y el cursor de una terminal ya abierta.
    pub fn configurar(&self, historial: usize, cursor: CursorShape) { self.term.lock().set_options(opciones(historial, cursor)); }
    pub fn activar(&mut self, cwd: &Path, pendiente: Option<String>) {
        // La shell responde en cuanto recibe su carpeta: el estado tiene que estar listo antes.
        let mut e = self.comun.estado.lock();
        if self.pty.activar(cwd) { e.cwd = cwd.to_path_buf(); e.pendiente = pendiente; }
    }

    pub fn escribir(&self, b: &[u8]) {
        if b.is_empty() { return; }
        self.comun.toque.store(ahora_ms(), Relaxed);
        self.comun.empujar(b);
        self.pty.despertar();
    }

    pub fn redimensionar(&mut self, m: Medida, celda: (i32, i32)) {
        if (m.cols, m.filas) == (self.medida.cols, self.medida.filas) { return; }
        self.medida = m;
        self.term.lock().resize(m);
        *self.comun.tam.lock() = WindowSize { num_lines: m.filas as u16, num_cols: m.cols as u16, cell_width: celda.0 as u16, cell_height: celda.1 as u16 };
        self.comun.repaso.store(ahora_ms() + 2000, Relaxed);
        self.comun.toque.store(ahora_ms(), Relaxed);
        self.pty.redimensionar(m, celda);
    }

    /// Proceso que está al frente ahora mismo (la shell, vim, claude…).
    pub fn al_frente(&self) -> i32 { self.pty.al_frente() }
}

/// Dónde va el asa de la barra en un panel que empieza en `y` y mide `alto`: su comienzo y su largo.
pub fn asa(y: i32, alto: i32, filas: usize, historial: usize, sube: usize, s: f32) -> (f32, f32) {
    let al = (alto as f32 * filas as f32 / (historial + filas).max(1) as f32).max(24.0 * s).min(alto as f32);
    (y as f32 + (alto as f32 - al) * (1.0 - sube as f32 / historial.max(1) as f32), al)
}
/// Al revés: cuántas líneas hay que subir para que el asa empiece en `en`.
pub fn sube_hasta(en: f32, y: i32, alto: i32, al: f32, historial: usize) -> usize {
    let libre = (alto as f32 - al).max(1.0);
    ((1.0 - (en - y as f32) / libre).clamp(0.0, 1.0) * historial as f32).round() as usize
}

/// ¿El programa lleva su propio historial y se mueve con la rueda? Pasa a pantalla completa, como Claude Code o `less`:
/// no dice cuánto hay ni por dónde va.
pub fn rueda_suya(m: TermMode) -> bool { m.contains(TermMode::ALT_SCREEN) && m.intersects(TermMode::MOUSE_MODE | TermMode::ALTERNATE_SCROLL) }
/// El asa para esos programas: descansa en el centro, se jala hacia un lado y al soltarla vuelve. `d`: cuánto se jaló.
pub fn asa_suelta(y: i32, alto: i32, d: f32, s: f32) -> (f32, f32) {
    let al = (alto as f32 * 0.16).max(24.0 * s).min(alto as f32);
    let libre = (alto as f32 - al) / 2.0;
    (y as f32 + libre + d.clamp(-libre, libre), al)
}
/// Pasos de rueda por segundo según cuánto se jaló: más lejos, más rápido. Positivo es hacia arriba.
pub fn prisa(d: f32, alto: i32, al: f32, s: f32) -> f32 {
    if d.abs() < 3.0 * s { return 0.0; }
    let k = (d.abs() / ((alto as f32 - al) / 2.0).max(1.0)).min(1.0);
    -d.signum() * (3.0 + 42.0 * k * k)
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
            if cfg!(windows) { let e = c.estado.lock(); if c.repaso.load(Relaxed) > ahora_ms() || sin_marca(&t, &e) { remarcar(&mut t, &e); } }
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
        if let Some(p) = crate::shell::carpeta(r).filter(|p| *p != e.cwd) { e.cwd = p; let _ = c.proxy.send_event(Aviso::Carpeta(c.id.load(Relaxed))); }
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
                        marcar_comando(t, n, ini, fin);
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
            // Ctrl+C o Enter sin nada escrito: el prompt que viene es otro, con su propio bloque.
            Some(b'D') if e.fase == Fase::Prompt => e.fase = Fase::Arrancando,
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

fn marcar_comando<L>(t: &mut Term<L>, n: u32, ini: Point, fin: Point) {
    let enlace = EnlaceCelda::new(Some(n), format!("{}c:{n}", interno()));
    let mut p = ini;
    while p <= fin {
        let cel = &mut t.grid_mut()[p];
        if p.column == Column(0) || cel.c != ' ' { cel.set_hyperlink(Some(enlace.clone())); cel.flags.insert(Flags::BOLD); }
        p = siguiente(t, p);
    }
}

/// Con el prompt ya dibujado, ¿le falta su marca?
fn sin_marca<L>(t: &Term<L>, e: &Estado) -> bool {
    if e.fase != Fase::Prompt || t.grid().cursor.template.hyperlink().is_some() { return false; }
    let l = t.grid().cursor.point.line.0;
    !(0..=l).rev().any(|i| marca_fila(t, Line(i)) == Some((b'p', e.actual)))
}
/// La consola de Windows redibuja la pantalla entera al cambiar de tamaño, y las marcas se pierden con lo que había.
/// Se vuelven a poner donde está nuestra flecha, de abajo hacia arriba, comparando con los comandos que se usaron.
fn remarcar<L>(t: &mut Term<L>, e: &Estado) {
    // Entre las marcas A y B el prompt se está escribiendo: se marca solo.
    if t.grid().cursor.template.hyperlink().is_some() { return; }
    let prompt = e.fase == Fase::Prompt;
    let mut faltan: Vec<(u32, Option<&str>)> = e.bloques.iter().rev().map(|b| (b.id, Some(b.cmd.lines().next().unwrap_or("")))).collect();
    if prompt { faltan.insert(0, (e.actual, None)); }
    let mut i = 0;
    // Número del prompt más cercano por debajo.
    let mut abajo = u32::MAX;
    let cur = t.grid().cursor.point.line;
    // El prompt de ahora solo vale en la línea donde se escribe (que puede ocupar varias filas): más arriba,
    // o si algo escribió debajo, una «❯» puede ser salida de un programa y acabaría en el historial.
    let mut escribe = cur;
    while escribe > Line(0) && t.grid()[escribe - 1i32][t.last_column()].flags.contains(Flags::WRAPLINE) { escribe -= 1i32; }
    for l in (0..=cur.0).rev().map(Line) {
        if l < escribe && faltan.get(i).is_some_and(|f| f.1.is_none()) { i += 1; }
        let fila = &t.grid()[l];
        let flecha = t.columns() >= 3 && fila[Column(0)].c == '❯' && fila[Column(1)].c == ' ';
        let puesta = marca_fila(t, l).map(|m| m.1);
        // Los números bajan hacia arriba. Si uno se repite, esta fila se marcó a medio redibujar, cuando parecía la última.
        let mala = flecha && puesta.is_some_and(|n| n >= abajo);
        if let Some(n) = puesta.filter(|_| !mala) {
            if flecha { abajo = n; }
            while faltan.get(i).is_some_and(|f| f.0 >= n) { i += 1; }
            continue;
        }
        if !flecha { continue; }
        let txt: String = (2..t.columns()).map(|c| &fila[Column(c)]).filter(|c| !c.flags.contains(Flags::WIDE_CHAR_SPACER)).map(|c| c.c).collect();
        let llena = !txt.ends_with(' ');
        let txt = txt.trim_end();
        let va = |f: &(u32, Option<&str>)| match f.1 { None => true, Some(c) => !txt.is_empty() && (c.trim_end() == txt || llena && c.starts_with(txt)) };
        let Some(k) = (if faltan.get(i).is_some_and(|f| f.1.is_none()) { (l == escribe).then_some(i) } else { (i..faltan.len()).find(|k| va(&faltan[*k])) }) else { continue };
        let (n, cmd) = faltan[k];
        i = k + 1;
        abajo = n;
        let enlace = EnlaceCelda::new(Some(n), format!("{}p:{n}", interno()));
        for c in 0..2 { t.grid_mut()[l][Column(c)].set_hyperlink(Some(enlace.clone())); }
        // La fila de arriba es la de la carpeta.
        if l > Line(0) && marca_fila(t, l - 1i32).is_none_or(|m| mala && Some(m.1) == puesta) {
            for c in 0..t.columns() { let cel = &mut t.grid_mut()[l - 1i32][Column(c)]; if cel.c == ' ' { break; } cel.set_hyperlink(Some(enlace.clone())); }
        }
        if let Some(cmd) = cmd {
            let ini = Point::new(l, Column(2));
            let mut fin = ini;
            let ancho = unicode_width::UnicodeWidthStr::width(cmd.trim_end());
            for _ in 1..ancho { let q = siguiente(t, fin); if q.line > t.bottommost_line() { break; } fin = q; }
            marcar_comando(t, n, ini, fin);
        }
    }
}

pub fn siguiente<L>(t: &Term<L>, p: Point) -> Point {
    if p.column >= t.last_column() { Point::new(p.line + 1i32, Column(0)) } else { Point::new(p.line, p.column + 1) }
}

/// Comienzo de los hipervínculos internos. Cambia en cada arranque, para que ningún programa pueda imitarlos.
pub fn interno() -> &'static str {
    static P: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    P.get_or_init(|| format!("tl-{}:", azar().expect("sin números al azar")))
}

/// Marca de la fila: ('p' o 'c', bloque).
pub fn marca_fila<L>(t: &Term<L>, l: Line) -> Option<(u8, u32)> {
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

#[cfg(test)]
mod pruebas_marcas {
    use super::*;
    use alacritty_terminal::event::VoidListener;
    #[test]
    fn se_reponen_al_redibujar() {
        let b = |id, cmd: &str| Bloque { id, cmd: cmd.into(), cwd: PathBuf::new(), inicio: Instant::now(), dur: None, salida: 0 };
        let e = Estado { titulo: String::new(), cwd: PathBuf::new(), bloques: [b(1, "viejo"), b(2, "echo hola"), b(3, "echo un-comando-largo")].into(), fase: Fase::Prompt, actual: 4, pendiente: None };
        let mut t = Term::new(CfgTerm::default(), &Medida { cols: 18, filas: 14 }, VoidListener);
        // Lo que llega tras cambiar de tamaño: solo texto. La «❯ otra» es salida de un programa.
        let mut p: Processor = Processor::new();
        p.advance(&mut t, "\r\n~/a  main\r\n❯ echo hola\r\nhola\r\n❯ otra\r\n\r\n~/a\r\n❯ echo un-comando-largo\r\nfin\r\n\r\n~/a\r\n❯ ec".as_bytes());
        assert!(sin_marca(&t, &e));
        remarcar(&mut t, &e);
        assert!(!sin_marca(&t, &e));
        let v: Vec<_> = (0..14).filter_map(|l| marca_fila(&t, Line(l)).map(|(k, n)| (l, k as char, n))).collect();
        assert_eq!(v, [(1, 'p', 2), (2, 'p', 2), (6, 'p', 3), (7, 'p', 3), (8, 'c', 3), (11, 'p', 4), (12, 'p', 4)]);
        // Una flecha que escribió un programa no pasa por el prompt: el cursor está más abajo.
        for falso in ["❯ ec\r\n❯ falso\r\n", "❯ ec\r\n❯ falso\r\nalgo"] {
            let mut t = Term::new(CfgTerm::default(), &Medida { cols: 18, filas: 14 }, VoidListener);
            p.advance(&mut t, falso.as_bytes());
            remarcar(&mut t, &e);
            assert!((0..14).all(|l| marca_fila(&t, Line(l)).is_none()), "{falso:?}");
        }
        // Un comando partido en varias filas sí se reconoce.
        let mut l = Term::new(CfgTerm::default(), &Medida { cols: 18, filas: 14 }, VoidListener);
        p.advance(&mut l, "~/a\r\n❯ echo una-linea-que-no-cabe".as_bytes());
        remarcar(&mut l, &e);
        assert_eq!(marca_fila(&l, Line(1)), Some((b'p', 4)));
        // El redibujado puede llegar partido justo en un comando viejo, que por un momento parece el prompt de ahora.
        let mut c = Term::new(CfgTerm::default(), &Medida { cols: 30, filas: 14 }, VoidListener);
        for parte in ["~/a\r\n❯ echo hola", "\r\nhola\r\n\r\n~/a\r\n❯ echo un-comando-largo", "\r\nfin\r\n\r\n~/a\r\n❯ ec"] { p.advance(&mut c, parte.as_bytes()); remarcar(&mut c, &e); }
        let v: Vec<_> = (0..14).filter_map(|l| marca_fila(&c, Line(l)).filter(|m| m.0 == b'p').map(|m| (l, m.1))).collect();
        assert_eq!(v, [(0, 2), (1, 2), (4, 3), (5, 3), (8, 4), (9, 4)]);
        // Repetirlo no cambia nada.
        remarcar(&mut t, &e);
        assert_eq!((0..14).filter(|l| marca_fila(&t, Line(*l)).is_some()).count(), 7);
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
        panic!("{que}: fase {:?}, carpeta {:?}, entrada {:?}, bloques {v:?}, pantalla:\n{}", e.fase, e.cwd, crate::app::App::entrada(&g, &e), g.bounds_to_string(Point::new(g.topmost_line(), Column(0)), Point::new(g.bottommost_line(), g.last_column())));
    }

    #[test]
    fn shells_de_windows() {
        for (n, b) in [("integracion.ps1", &include_bytes!("../shell/integracion.ps1")[..]), ("integracion.bash", &include_bytes!("../shell/integracion.bash")[..])] { std::fs::write(crate::config::dir_datos().join(n), b).unwrap(); }
        let el = winit::event_loop::EventLoop::<Aviso>::with_user_event().with_any_thread(true).build().unwrap();
        // A la vez y sin que el fallo de una tape el de la otra.
        let v: Vec<_> = [Shell::PowerShell, Shell::GitBash].into_iter().filter(|s| crate::shell::programa(*s).is_some())
            .map(|s| { let p = el.create_proxy(); std::thread::Builder::new().name(s.nombre().into()).spawn(move || recorrido(s, p)).unwrap() }).collect();
        assert!(!v.is_empty(), "no hay ninguna shell");
        // winit no deja crear dos bucles en un mismo proceso: la reserva se prueba con este.
        let p = el.create_proxy();
        let r = std::thread::Builder::new().name("reserva".into()).spawn(move || reserva(p)).unwrap();
        let mal = v.into_iter().chain([r]).map(|h| h.join()).filter(|r| r.is_err()).count();
        assert_eq!(mal, 0, "shells que fallaron; el detalle está arriba");
    }
    /// La de reserva espera callada, y al activarla aparece en su carpeta con lo que ya se hubiera tecleado.
    fn reserva(proxy: Proxy) {
        let dir = std::env::temp_dir().join("terminaluchi reserva ñ [1]");
        std::fs::create_dir_all(&dir).unwrap();
        let abrir = |cwd: &Path, reserva| Terminal::abrir(Arranque { id: 1, shell: Shell::PowerShell, cwd, medida: Medida { cols: 100, filas: 30 }, celda: (8, 17), historial: 500, programa: None, pendiente: None, reserva, cursor: CursorShape::Beam }, proxy.clone()).unwrap();
        let en_dir = |g: &T, e: &Estado| e.cwd.canonicalize().ok() == dir.canonicalize().ok() && crate::app::App::entrada(g, e).as_deref() == Some("");
        let ini = Instant::now();
        let fria = abrir(&dir, false);
        espera("desde cero", &fria, en_dir);
        let cero = ini.elapsed();
        drop(fria);

        let mut t = abrir(&crate::config::home(), true);
        std::thread::sleep(Duration::from_secs(8).max(cero * 3));
        assert!(t.comun.estado.lock().fase == Fase::Arrancando, "la reserva no esperó");
        t.redimensionar(Medida { cols: 90, filas: 25 }, (8, 17));
        let ini = Instant::now();
        t.activar(&dir, None);
        espera("ya cargada", &t, en_dir);
        eprintln!("PowerShell desde cero: {cero:?}; de reserva: {:?}", ini.elapsed());
        t.escribir(b"echo (pwd).Path ([Environment]::CurrentDirectory)\r");
        espera("la carpeta de verdad", &t, |g, e| e.fase == Fase::Prompt && e.bloques.back().is_some_and(|b| b.salida == 0 && b.dur.is_some() && salida_de(g, b.id).matches("reserva ñ [1]").count() == 2));

        // Recién abierta, todavía cargando, y con un comando esperando su primer prompt.
        let mut t = abrir(&crate::config::home(), true);
        t.activar(&dir, Some("echo listo".into()));
        espera("activada antes de tiempo", &t, |g, e| e.fase == Fase::Prompt && e.bloques.back().is_some_and(|b| b.cmd == "echo listo" && b.dur.is_some() && salida_de(g, b.id) == "listo"));
    }
    fn recorrido(s: Shell, proxy: Proxy) {
        let escrito = |s: &'static str| move |g: &T, e: &Estado| crate::app::App::entrada(g, e).as_deref() == Some(s);
        {
            // Una subcarpeta: Git Bash llama /tmp a la temporal, y encima de /tmp está su propia raíz.
            let dir = std::env::temp_dir().join(format!("terminaluchi-shell-{}", s as usize));
            std::fs::create_dir_all(&dir).unwrap();
            let mut t = Terminal::abrir(Arranque { id: 1, shell: s, cwd: &dir, medida: Medida { cols: 100, filas: 30 }, celda: (8, 17), historial: 500, programa: None, pendiente: None, reserva: false, cursor: CursorShape::Beam }, proxy).unwrap();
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
            // La consola de MSYS a veces se come la primera tecla tras cambiar de tamaño, por mucho que se espere.
            // Aquí se mira que los bloques sigan bien, así que va una de sobra y se borra por si llegó.
            t.escribir(b"x\x15");
            t.escribir(b"echo otra");
            espera(&format!("{n}: tras cambiar de tamaño"), &t, escrito("echo otra"));
            t.escribir(b"\r");
            espera(&format!("{n}: bloque tras cambiar de tamaño"), &t, |_, e| e.fase == Fase::Prompt && e.bloques.back().is_some_and(|b| b.cmd == "echo otra" && b.salida == 0));
            // Los bloques de antes también se conservan.
            espera(&format!("{n}: bloques de antes"), &t, |g, e| e.bloques.iter().find(|b| b.cmd == "no-existe-abc").is_some_and(|b| limites(g, b.id).is_some()));
        }
    }
}

#[cfg(test)]
mod pruebas_barra {
    use super::{asa, asa_suelta, prisa, rueda_suya, sube_hasta, TermMode};
    #[test]
    fn llega_a_los_dos_extremos() {
        for (historial, filas) in [(1, 40), (300, 40), (50_000, 40)] {
            for sube in [0, historial / 2, historial] {
                let (a, al) = asa(38, 700, filas, historial, sube, 1.0);
                assert!(a >= 38.0 && a + al <= 738.5 && al >= 24.0);
                assert!(sube_hasta(a, 38, 700, al, historial).abs_diff(sube) <= 1, "agarrarla no mueve nada");
            }
            let al = asa(38, 700, filas, historial, 0, 1.0).1;
            assert_eq!((sube_hasta(-900.0, 38, 700, al, historial), sube_hasta(9000.0, 38, 700, al, historial)), (historial, 0));
        }
    }
    #[test]
    fn la_suelta_descansa_en_el_centro_y_no_se_sale() {
        let (a, al) = asa_suelta(38, 700, 0.0, 1.0);
        assert_eq!(a + al / 2.0, 388.0);
        assert_eq!((asa_suelta(38, 700, -9000.0, 1.0).0, asa_suelta(38, 700, 9000.0, 1.0).0 + al), (38.0, 738.0));
        assert_eq!(prisa(0.0, 700, al, 1.0), 0.0);
        assert!(prisa(-50.0, 700, al, 1.0) > 0.0 && prisa(50.0, 700, al, 1.0) < 0.0, "hacia arriba sube");
        assert!(prisa(-200.0, 700, al, 1.0) > prisa(-50.0, 700, al, 1.0) && prisa(-9000.0, 700, al, 1.0) == 45.0);
        assert!(prisa(-9.0, 10, asa_suelta(0, 10, 0.0, 1.0).1, 1.0).is_finite(), "en un panel mínimo");
        assert!(rueda_suya(TermMode::ALT_SCREEN | TermMode::MOUSE_REPORT_CLICK) && !rueda_suya(TermMode::MOUSE_REPORT_CLICK) && !rueda_suya(TermMode::ALT_SCREEN));
    }
}
