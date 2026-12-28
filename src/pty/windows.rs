//! ConPTY, con la conexión que ya trae `alacritty_terminal`.
use super::{ENTORNO, Pedido};
use crate::shell::{self, Shell};
use crate::terminal::Medida;
use alacritty_terminal::event::{OnResize, WindowSize};
use alacritty_terminal::tty::{self, EventedPty, EventedReadWrite};
use parking_lot::Mutex;
use polling::{Event, Events, PollMode, Poller};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

struct Comun { sondeo: Arc<Poller>, medida: Mutex<Option<WindowSize>>, cerrar: AtomicBool }
pub struct Pty { c: Arc<Comun>, pub pid: i32 }
pub struct Lazo { c: Arc<Comun>, pty: tty::Pty }

fn medidas(m: Medida, celda: (i32, i32)) -> WindowSize {
    WindowSize { num_lines: m.filas.max(1) as u16, num_cols: m.cols.max(1) as u16, cell_width: celda.0 as u16, cell_height: celda.1 as u16 }
}

pub fn abrir(a: &Pedido) -> std::io::Result<(Pty, Lazo)> {
    let datos = crate::config::dir_datos();
    let texto = |p: &Path| p.to_string_lossy().into_owned();
    let mut env: std::collections::HashMap<String, String> = ENTORNO.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    if let Some(m) = crate::mods::carpetas() { env.insert(crate::mods::VARIABLE.into(), m); env.insert(crate::mods::COLORES.into(), crate::mods::paleta()); }
    let (prog, args): (String, Vec<String>) = match a.programa {
        Some(p) => {
            // Con el nombre a secas, Windows miraría primero en la carpeta actual, que puede ser la de un repositorio ajeno.
            let ruta = if Path::new(&p[0]).is_absolute() { Some(p[0].clone().into()) } else { shell::en_path(&p[0]).or_else(|| shell::en_path(&format!("{}.exe", p[0]))) };
            let ruta = ruta.ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, format!("no se encontró {}", p[0])))?;
            (texto(&ruta), p[1..].to_vec())
        }
        None => {
            env.insert("TLU_CLAVE".into(), a.clave.into());
            let prog = shell::programa(a.shell).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, format!("{} no está instalado", a.shell.nombre())))?;
            let args: Vec<String> = match a.shell {
                Shell::PowerShell => {
                    env.insert("TLU_RC".into(), texto(&datos.join("integracion.ps1")));
                    // Tu perfil se carga antes, como siempre. La política de ejecución del equipo no se toca.
                    ["-NoLogo", "-NoExit", "-Command", "Invoke-Expression (Get-Content -Raw -LiteralPath $env:TLU_RC)"].map(String::from).into()
                }
                Shell::Wsl => {
                    env.insert("TLU_RC".into(), texto(&datos.join("integracion.bash")));
                    // Qué variables pasan a Linux; con «p», la ruta se traduce.
                    let ya = std::env::var("WSLENV").unwrap_or_default();
                    env.insert("WSLENV".into(), format!("{ya}{}TLU_CLAVE/u:TLU_RC/up:COLORTERM/u:TERM_PROGRAM/u:TERM_PROGRAM_VERSION/u:CLAUDE_CODE_PLUGIN_DIRS/ul:TERMINALUCHI_COLORES/u", if ya.is_empty() || ya.ends_with(':') { "" } else { ":" }));
                    let mut v: Vec<String> = if a.cwd == crate::config::home() { vec!["--cd".into(), "~".into()] } else { vec![] };
                    // De login primero, para tener el PATH completo. Con IFS vacío la ruta no se parte en los espacios.
                    v.extend(["--exec", "bash", "-lc", "IFS=; exec bash --rcfile $TLU_RC -i"].map(String::from));
                    v
                }
                _ => vec!["--rcfile".into(), texto(&datos.join("integracion.bash")).replace('\\', "/"), "-i".into()],
            };
            (texto(&prog), args)
        }
    };
    // Entre comillas: con «C:\Program Files\…» a secas, Windows probaría antes con «C:\Program».
    let prog = format!("\"{}\"", prog.trim_matches('"'));
    let o = tty::Options { shell: Some(tty::Shell::new(prog, args)), working_directory: Some(a.cwd.to_path_buf()), drain_on_exit: true, env, escape_args: true };
    let pty = tty::new(&o, medidas(a.medida, a.celda), 0)?;
    let pid = pty.child_watcher().pid().map_or(0, |p| p.get() as i32);
    let c = Arc::new(Comun { sondeo: Arc::new(Poller::new()?), medida: Mutex::new(None), cerrar: AtomicBool::new(false) });
    Ok((Pty { c: c.clone(), pid }, Lazo { c, pty }))
}

impl Pty {
    /// Hay algo nuevo que escribirle a la shell.
    pub fn despertar(&self) { let _ = self.c.sondeo.notify(); }
    pub fn redimensionar(&self, m: Medida, celda: (i32, i32)) { *self.c.medida.lock() = Some(medidas(m, celda)); self.despertar(); }
    /// Windows no dice quién está al frente: es el agente que cuelgue de la shell o, si no hay, lo último que abrió.
    pub fn al_frente(&self) -> i32 {
        let v = crate::sistema::Arbol::leer().descendientes(self.pid);
        v.iter().copied().find(|p| crate::agentes::reconocer(*p).is_some()).or(v.last().copied()).unwrap_or(self.pid)
    }
    pub fn activar(&mut self, _: &Path) -> bool { false }
}
impl Drop for Pty { fn drop(&mut self) { self.c.cerrar.store(true, Relaxed); self.despertar(); } }

/// Claves con que `alacritty_terminal` registra el fin del proceso y la lectura.
const FIN: usize = 1;
const DATOS: usize = 2;

impl Lazo {
    /// Lee hasta que la shell termine. `f` recibe lo que llega, o `None` si venció el plazo que devolvió antes.
    pub fn correr(mut self, salida: &Mutex<Vec<u8>>, mut f: impl FnMut(Option<&[u8]>) -> Option<Instant>) {
        let s = self.c.sondeo.clone();
        let mut interes = Event::readable(0);
        if unsafe { self.pty.register(&s, interes, PollMode::Level) }.is_err() { return; }
        let mut buf = vec![0u8; 64 << 10];
        let mut plazo: Option<Instant> = None;
        let mut ev = Events::new();
        'fuera: loop {
            ev.clear();
            if s.wait(&mut ev, plazo.map(|t| t.saturating_duration_since(Instant::now()))).is_err_and(|e| e.kind() != std::io::ErrorKind::Interrupted) { break; }
            if self.c.cerrar.load(Relaxed) { break; }
            if plazo.is_some_and(|t| t <= Instant::now()) { plazo = f(None); }
            let m = self.c.medida.lock().take();
            if let Some(m) = m { self.pty.on_resize(m); }
            let mut fin = false;
            for e in ev.iter() {
                if e.key == FIN && self.pty.next_child_event().is_some() { fin = true; }
                if e.key != DATOS || !e.readable { continue; }
                // Por tandas, para no dejar esperando lo que se teclea.
                for _ in 0..16 {
                    match self.pty.reader().read(&mut buf) { Ok(0) => break, Ok(n) => plazo = f(Some(&buf[..n])), Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break, Err(_) => break 'fuera }
                }
            }
            if fin {
                // Lo último que escribió puede venir todavía en camino.
                let hasta = Instant::now() + Duration::from_millis(150);
                while Instant::now() < hasta {
                    match self.pty.reader().read(&mut buf) { Ok(0) => std::thread::sleep(Duration::from_millis(10)), Ok(n) => { f(Some(&buf[..n])); } Err(_) => break }
                }
                break;
            }
            let falta = {
                let mut q = salida.lock();
                while !q.is_empty() { match self.pty.writer().write(&q) { Ok(n) if n > 0 => { q.drain(..n); } _ => break } }
                !q.is_empty()
            };
            // Se vuelve a registrar cada vez que queda algo por escribir o por leer.
            interes.writable = falta;
            if self.pty.reregister(&s, interes, PollMode::Level).is_err() { break; }
        }
        let _ = self.pty.deregister(&s);
    }
}
