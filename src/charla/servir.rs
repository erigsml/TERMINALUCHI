//! Le da una página del equipo al navegador que la va a fotografiar, solo mientras lo hace.
//! Servida así, y no abierta como archivo, el navegador no la deja leer `file://otro-equipo/…`: en Windows eso mandaría tus credenciales.
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;

/// Un nombre que no existe: solo el navegador que abrimos sabe que lleva aquí.
const NOMBRE: &str = "pagina.test";
/// Por si el navegador dejara pasar algo: la página solo usa lo suyo.
const REGLAS: &str = "default-src 'self' 'unsafe-inline' 'unsafe-eval' data: blob:; form-action 'none'; object-src 'none'";
const TOPE: u64 = 64 << 20;
const TOPE_PEDIDO: usize = 16 << 10;

pub struct Servidor { puerto: u16, clave: String, nombre: String, fin: Arc<AtomicBool>, hilo: Option<std::thread::JoinHandle<()>> }
impl Servidor {
    /// Sirve la carpeta de la página, y nada de fuera.
    pub fn abrir(p: &Path) -> Option<Self> {
        let (dir, nombre) = (p.parent()?.to_path_buf(), p.file_name()?.to_str()?.to_string());
        let l = TcpListener::bind("127.0.0.1:0").ok()?;
        l.set_nonblocking(true).ok()?;
        let puerto = l.local_addr().ok()?.port();
        let clave = crate::sistema::azar().ok()?;
        let fin = Arc::new(AtomicBool::new(false));
        let (f, k) = (fin.clone(), clave.clone());
        let hilo = std::thread::Builder::new().name("pagina".into()).spawn(move || while !f.load(SeqCst) {
            // Cada una en su hilo: el navegador abre conexiones que quizá no use.
            match l.accept() { Ok((s, _)) => { let (d, k) = (dir.clone(), k.clone()); std::thread::spawn(move || atender(s, &d, &k)); } Err(_) => std::thread::sleep(Duration::from_millis(5)) }
        }).ok()?;
        Some(Servidor { puerto, clave, nombre, fin, hilo: Some(hilo) })
    }
    pub fn direccion(&self) -> String { format!("http://{NOMBRE}/{}/{}", self.clave, codificar(&self.nombre)) }
    /// Ese nombre lleva aquí y todos los demás a ninguna parte, tampoco a otros puertos de este equipo.
    pub fn regla(&self) -> String { format!("MAP {NOMBRE} 127.0.0.1:{}, MAP * ~NOTFOUND", self.puerto) }
}
impl Drop for Servidor { fn drop(&mut self) { self.fin.store(true, SeqCst); if let Some(h) = self.hilo.take() { let _ = h.join(); } } }

fn codificar(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
fn descodificar(s: &str) -> Option<String> {
    let (b, mut v, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        if b[i] == b'%' { v.push(u8::from_str_radix(std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?, 16).ok()?); i += 3; } else { v.push(b[i]); i += 1; }
    }
    String::from_utf8(v).ok()
}
/// El archivo que se pide, si está en la carpeta y se llega a él sin enlaces, que podrían llevar a otro equipo.
fn archivo(dir: &Path, pedido: &str) -> Option<PathBuf> {
    let mut p = dir.to_path_buf();
    for q in pedido.split(['?', '#']).next()?.split('/') {
        let q = descodificar(q)?;
        if q.is_empty() || q.ends_with(['.', ' ']) || q.contains(|c: char| c.is_control() || matches!(c, '/' | '\\' | ':')) { return None; }
        p.push(q);
        if std::fs::symlink_metadata(&p).ok()?.is_symlink() { return None; }
    }
    let m = std::fs::metadata(&p).ok()?;
    (m.is_file() && m.len() <= TOPE).then_some(p)
}
fn tipo(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html", "css" => "text/css", "js" | "mjs" => "text/javascript", "json" => "application/json", "svg" => "image/svg+xml",
        "png" => "image/png", "jpg" | "jpeg" => "image/jpeg", "webp" => "image/webp", "gif" => "image/gif", "avif" => "image/avif", "ico" => "image/x-icon",
        "woff2" => "font/woff2", "woff" => "font/woff", "ttf" => "font/ttf", "otf" => "font/otf", _ => "application/octet-stream",
    }
}
fn atender(mut s: TcpStream, dir: &Path, clave: &str) -> Option<()> {
    s.set_nonblocking(false).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    s.set_write_timeout(Some(Duration::from_secs(5))).ok()?;
    let (mut b, mut k) = (vec![], [0; 2048]);
    while !b.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = s.read(&mut k).ok()?;
        if n == 0 || b.len() > TOPE_PEDIDO { return None; }
        b.extend(&k[..n]);
    }
    let t = String::from_utf8_lossy(&b);
    let hay = pedida(&t, clave).and_then(|r| archivo(dir, r)).and_then(|p| Some((tipo(&p), std::fs::read(&p).ok()?)));
    let (estado, tipo, cuerpo) = match hay { Some((t, c)) => ("200 OK", t, c), None => ("404 Not Found", "text/plain", vec![]) };
    write!(s, "HTTP/1.1 {estado}\r\nContent-Type: {tipo}\r\nContent-Length: {}\r\nContent-Security-Policy: {REGLAS}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", cuerpo.len()).ok()?;
    s.write_all(&cuerpo).ok()
}
/// Lo que se pide, si viene del navegador que abrimos: sabe el nombre y la clave.
fn pedida<'a>(t: &'a str, clave: &str) -> Option<&'a str> {
    let r = t.strip_prefix("GET /")?.split(' ').next()?.strip_prefix(clave)?.strip_prefix('/')?;
    t.lines().any(|l| l.split_once(':').is_some_and(|(k, v)| k.eq_ignore_ascii_case("host") && v.trim() == NOMBRE)).then_some(r)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn solo_da_lo_de_su_carpeta() {
        let d = std::env::temp_dir().join(format!("tlu-servir-{}", std::process::id()));
        std::fs::create_dir_all(d.join("web/css")).unwrap();
        for (f, t) in [("secreto.txt", "no"), ("web/mi página.html", "hola"), ("web/css/a.css", "b{}")] { std::fs::write(d.join(f), t).unwrap(); }
        let s = Servidor::abrir(&d.join("web/mi página.html")).unwrap();
        let pide = |ruta: &str, host: &str| {
            let mut c = TcpStream::connect(("127.0.0.1", s.puerto)).unwrap();
            write!(c, "GET {ruta} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
            let mut r = String::new();
            c.read_to_string(&mut r).unwrap();
            (r.starts_with("HTTP/1.1 200"), r.split_once("\r\n\r\n").unwrap().1.to_string())
        };
        let k = &s.clave;
        let buena = s.direccion().replace("http://pagina.test", "");
        assert_eq!(pide(&buena, NOMBRE), (true, "hola".into()));
        assert!(pide(&format!("/{k}/css/a.css?v=1"), NOMBRE).0);
        for r in ["../secreto.txt", "%2e%2e/secreto.txt", "..%5Csecreto.txt", "%5C%5Cequipo%5Cx", "C:/Windows/win.ini", "css", "", "css/a.css.", "css/a.css::$DATA", "no.css"] { assert!(!pide(&format!("/{k}/{r}"), NOMBRE).0, "{r}"); }
        // Sin la clave, o desde otra página que apunte a este puerto.
        assert!(!pide("/css/a.css", NOMBRE).0 && !pide(&buena, "127.0.0.1").0);
        drop(s);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
