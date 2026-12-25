//! `!orden` en el chat: se ejecuta en su carpeta, con tu shell, y la salida queda en la conversación.
//! El agente la ve con tu siguiente mensaje.
use crate::shell::{self, Shell};
use crate::terminal::{Aviso, Proxy};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Como quien escribe estas cosas en la conversación: ni la persona ni un agente.
pub const DE: &str = "!";
/// Lo que se guarda del principio y del final de una salida larga.
const INICIO: usize = 4_000;
const FINAL: usize = 8_000;
/// Lo que se retiene mientras corre: algo que no para de escribir no puede llenar la memoria.
const TOPE: usize = 4 << 20;
/// Separa lo que imprima el arranque de la shell de lo que imprime la orden.
const MARCA: char = '\u{1e}';

fn orden(que: &str) -> Command {
    let s = shell::preferida();
    #[cfg(windows)]
    let prog = shell::programa(s).map(|p| p.to_string_lossy().into_owned());
    #[cfg(unix)]
    let prog: Option<String> = None;
    let mut c = crate::sistema::orden(prog.as_deref().unwrap_or("bash"));
    let bash = format!("exec 2>&1\nprintf '\\036'\n{que}");
    match s {
        // Interactiva, para que valgan tus alias y tu PATH.
        Shell::Bash => { c.args(["-ic", &bash]); }
        Shell::GitBash => { c.args(["-lc", &bash]); }
        Shell::Wsl => { c.args(["-e", "bash", "-lc", &bash]); }
        Shell::PowerShell => { c.args(["-NoProfile", "-NonInteractive", "-Command", &format!("[Console]::OutputEncoding=[Text.Encoding]::UTF8; {que}")]); }
    }
    for (k, v) in [("TERM", "dumb"), ("NO_COLOR", "1"), ("PAGER", "cat"), ("GIT_PAGER", "cat"), ("GIT_TERMINAL_PROMPT", "0")] { c.env(k, v); }
    c
}
/// Sin colores ni barras de progreso a medio pintar, y sin pasarse de largo.
pub fn limpiar(b: &[u8]) -> String {
    let t = String::from_utf8_lossy(b);
    let t = t.split_once(MARCA).map_or(&*t, |p| p.1);
    let mut s = String::with_capacity(t.len());
    let mut it = t.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\x1b' => match it.next() {
                Some('[') => { for c in it.by_ref() { if ('@'..='~').contains(&c) { break; } } }
                Some(']') => { while let Some(c) = it.next() { if c == '\x07' { break; } if c == '\x1b' { it.next(); break; } } }
                _ => {}
            },
            // Lo que se vuelve a escribir encima se queda solo con lo último.
            '\r' => if it.peek().is_some_and(|c| *c != '\n') { let i = s.rfind('\n').map_or(0, |i| i + 1); s.truncate(i); },
            c if c.is_control() && c != '\n' && c != '\t' => {}
            c => s.push(c),
        }
    }
    let s = s.trim_end().trim_start_matches('\n');
    let n = s.chars().count();
    if n <= INICIO + FINAL { return s.into(); }
    let (a, z): (String, String) = (s.chars().take(INICIO).collect(), s.chars().skip(n - FINAL).collect());
    format!("{a}\n\n[… {} caracteres omitidos …]\n\n{z}", n - INICIO - FINAL)
}
/// La salida como se ve en la conversación.
pub fn mostrar(salida: &str, fin: Option<i32>) -> String {
    let marca = if salida.lines().any(|l| l.trim_start().starts_with("```")) { "~~~" } else { "```" };
    let mut s = if salida.is_empty() { String::new() } else { format!("{marca}\n{salida}\n{marca}") };
    let nota = match fin { Some(0) if salida.is_empty() => "Listo, sin salida.".into(), Some(0) | None => String::new(), Some(PARADA) => "Detenido.".into(), Some(c) => format!("Terminó con error {c}.") };
    if !nota.is_empty() { if !s.is_empty() { s.push_str("\n\n"); } s.push_str(&nota); }
    s
}
pub const PARADA: i32 = i32::MIN;

/// La que está corriendo. Al soltarla se detiene, con todo lo que haya abierto.
pub struct Corre { pub para: Arc<AtomicBool>, #[cfg(unix)] pid: i32 }
impl Corre {
    pub fn parar(&self) {
        if self.para.swap(true, Relaxed) { return; }
        #[cfg(unix)]
        // Como al cerrar una terminal: la shell se va con lo que abrió, sin seguir con lo que falte ni quejarse.
        unsafe { libc::killpg(self.pid, libc::SIGHUP); }
    }
}

pub fn lanzar(panel: u32, que: &str, cwd: &Path, px: Proxy) -> Result<Corre, String> {
    let (mut lee, escribe) = std::io::pipe().map_err(|e| e.to_string())?;
    let mut c = orden(que);
    c.current_dir(cwd).stdin(Stdio::null());
    // Lo que se queje la shell al arrancar no interesa; la orden ya manda sus errores a la salida.
    if shell::preferida() == Shell::PowerShell { c.stderr(escribe.try_clone().map_err(|e| e.to_string())?); } else { c.stderr(Stdio::null()); }
    c.stdout(escribe);
    // En su propia sesión: ni pide claves en una terminal ajena ni deja nada suelto al pararla.
    #[cfg(unix)]
    unsafe { std::os::unix::process::CommandExt::pre_exec(&mut c, || { libc::setsid(); Ok(()) }); }
    let mut p = c.spawn().map_err(|e| format!("No se pudo ejecutar: {e}"))?;
    drop(c);
    let para = Arc::new(AtomicBool::new(false));
    let corre = Corre { para: para.clone(), #[cfg(unix)] pid: p.id() as i32 };
    let junta = Arc::new(Mutex::new((Vec::<u8>::new(), false)));
    let j = junta.clone();
    std::thread::spawn(move || {
        let mut b = [0u8; 8192];
        while let Ok(n) = lee.read(&mut b) {
            let mut q = j.lock().unwrap();
            if n == 0 { q.1 = true; break; }
            q.0.extend_from_slice(&b[..n]);
            if q.0.len() > TOPE { let sobra = q.0.len() - TOPE / 2; q.0.drain(INICIO * 4..INICIO * 4 + sobra); }
        }
        j.lock().unwrap().1 = true;
    });
    std::thread::spawn(move || {
        let (mut visto, mut pinta, mut pidio) = (0, Instant::now(), None::<Instant>);
        let fin = loop {
            match p.try_wait() { Ok(Some(e)) => break e.code().unwrap_or(-1), Err(_) => break -1, _ => {} }
            if para.load(Relaxed) && pidio.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(if cfg!(windows) { 0 } else { 800 }) {
                #[cfg(unix)]
                unsafe { libc::killpg(p.id() as i32, libc::SIGKILL); }
                super::motor::tirar(&mut p);
                break PARADA;
            }
            // Lo que va saliendo se enseña unas pocas veces por segundo.
            if pinta.elapsed() > Duration::from_millis(250) {
                pinta = Instant::now();
                let q = junta.lock().unwrap();
                if q.0.len() != visto { visto = q.0.len(); let s = limpiar(&q.0); drop(q); let _ = px.send_event(Aviso::Orden(panel, para.clone(), s, None)); }
            }
            std::thread::sleep(Duration::from_millis(25));
        };
        // Si dejó algo de fondo, la salida no se cierra: no se espera por él.
        for _ in 0..20 { if junta.lock().unwrap().1 { break; } std::thread::sleep(Duration::from_millis(10)); }
        let s = limpiar(&junta.lock().unwrap().0);
        let fin = if para.load(Relaxed) { PARADA } else { fin };
        let _ = px.send_event(Aviso::Orden(panel, para, s, Some(fin)));
    });
    Ok(corre)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn salida_limpia() {
        assert_eq!(limpiar("ruido\u{1e}\x1b[31mhola\x1b[0m\r\n 10%\r 90%\r100%\nfin\n\n".as_bytes()), "hola\n100%\nfin");
        assert_eq!(limpiar(b"\x1b]0;titulo\x07ya"), "ya");
        let l = limpiar("ñ".repeat(20_000).as_bytes());
        assert!(l.contains("8000 caracteres omitidos") && l.chars().count() < 12_100);
    }
    #[test]
    fn como_se_ve() {
        assert_eq!(mostrar("a", Some(0)), "```\na\n```");
        assert_eq!(mostrar("```", Some(2)), "~~~\n```\n~~~\n\nTerminó con error 2.");
        assert_eq!((mostrar("", Some(0)).as_str(), mostrar("", None).as_str()), ("Listo, sin salida.", ""));
    }
}
