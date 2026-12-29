//! Los agentes piden API keys del Baúl con `terminaluchi baul usar NOMBRE -- comando`.
//!
//! El comando lo ejecuta Terminaluchi, no quien lo pide: lo que se autoriza es lo que corre, y el agente solo
//! recibe la salida, con la llave tapada. Un programa autorizado sí tiene la llave y podría mandarla a otro lado.
#![cfg_attr(windows, allow(dead_code))]
use crate::boveda::Secreto;
use std::path::PathBuf;
use std::sync::mpsc::Sender;

/// Dónde escucha esta ventana; la heredan sus terminales.
pub const VARIABLE: &str = "TERMINALUCHI_BAUL";
/// Una orden más larga no se podría leer antes de autorizarla.
const ORDEN_MAX: usize = 600;

const AYUDA: &str = "El Baúl de Terminaluchi: usa API keys guardadas sin verlas.

  terminaluchi baul lista
      Muestra los nombres guardados. Si el Baúl está cerrado, espera a que la persona lo abra.

  terminaluchi baul usar NOMBRE -- COMANDO [ARGUMENTOS]
      Ejecuta el comando con la llave en su variable de entorno, si la persona lo autoriza en la ventana.
      En la salida, la llave aparece tapada.

  terminaluchi baul esperar ID
      Espera a que termine una sesión que abrió este agente con «delegar» y muestra su respuesta.

  terminaluchi baul mcp
      Servidor MCP para agentes. Se configura solo desde «Conectar agentes», en el Baúl.

Ejemplo:
  terminaluchi baul usar groq -- sh -c 'curl -s https://api.groq.com/openai/v1/models -H \"Authorization: Bearer $GROQ_API_KEY\"'

Las comillas simples importan: la variable solo existe dentro del comando.
Las demás variables de tu terminal, incluido PATH, no llegan. Si hace falta una, va en la orden: env PUERTO=3000 comando
Si no encuentra un programa, escribe su ruta completa.
";
/// Para los agentes que no se conectan solos: se pega en su AGENTS.md o GEMINI.md.
pub const INSTRUCCIONES: &str = "## Claves y API keys

Están en el Baúl de Terminaluchi. No las pidas en el chat, no las busques en archivos y no intentes mostrarlas.

- `terminaluchi baul lista`: nombres guardados y la variable de cada API key.
- `terminaluchi baul usar NOMBRE -- COMANDO`: ejecuta el comando con la llave en su variable de entorno. La persona lo autoriza en la ventana, así que puede tardar: usa un tiempo de espera largo.
- La variable solo existe dentro del comando: `terminaluchi baul usar groq -- sh -c 'curl -H \"Authorization: Bearer $GROQ_API_KEY\" …'`.
- Las demás variables de tu terminal, incluido `PATH`, no llegan al comando: si no encuentra un programa, usa su ruta completa. Si hace falta una, ponla en la orden: `env PUERTO=3000 comando`.
- Si la persona dice que no, no insistas: pregúntale.
";

pub enum Respuesta { /** Lo que se le contesta, tal cual. */ Lista(String), Si { variable: String, llave: Secreto }, Cuenta { usuario: Secreto, clave: Secreto }, No(String) }
/// Lo que pide un proceso de tus terminales. No lleva secretos.
#[derive(Debug)]
pub struct Pedido { pub id: u64, pub pid: i32, pub que: Que, pub responde: Sender<Respuesta> }
#[derive(Debug)]
pub enum Que { Lista, /** Guardar una nota en la memoria. */ Nota(Box<crate::memoria::agentes::Propuesta>), /** Iniciar sesión en un sitio. */ Entrar { nombre: String, sitio: String, url: String, /** Configuración y huella del que escribirá la contraseña. */ navegador: String, /** Cómo se ejecuta. */ con: String }, Usar { nombre: String, /** Como se escribiría en la terminal. */ orden: String, /** El archivo que se ejecuta. */ programa: PathBuf, cwd: PathBuf } }

impl Que {
    /// Nombre de lo que pide y lo que hará con ello.
    pub fn partes(&self) -> (&str, &str) { match self { Que::Lista => ("", ""), Que::Nota(n) => (&n.titulo, &n.texto), Que::Entrar { nombre, url, .. } => (nombre, url), Que::Usar { nombre, orden, .. } => (nombre, orden) } }
}

/// Un renglón del registro.
#[derive(Clone, Debug, PartialEq)]
pub struct Evento { pub cuando: String, pub que: String, pub nombre: String, pub quien: String, pub detalle: String }
/// `hoy`: la fecha de hoy, como sale en el registro.
#[cfg_attr(windows, allow(dead_code))]
fn evento(l: &str, hoy: &str) -> Option<Evento> {
    let (antes, detalle) = l.split_once("  $ ")?;
    let mut p = antes.splitn(4, "  ");
    let (f, que, nombre, quien) = (p.next()?, p.next()?, p.next()?, p.next()?);
    let (dia, hora) = f.split_once(' ')?;
    let hora = hora.get(..5)?;
    let cuando = if dia == hoy { format!("Hoy {hora}") } else { format!("{}/{} {hora}", dia.get(8..10)?, dia.get(5..7)?) };
    Some(Evento { cuando, que: que.into(), nombre: nombre.into(), quien: quien.into(), detalle: detalle.into() })
}

/// Hace visibles los caracteres que podrían disfrazar una orden: saltos, códigos de color, texto al revés o invisible.
pub fn claro(s: &str) -> String {
    let mut r = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\n' => r.push('↵'),
            c if c.is_control() || matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}' | '\u{2800}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{ffa0}' | '\u{e000}'..='\u{f8ff}' | '\u{fff0}'..='\u{fffb}' | '\u{13430}'..='\u{1343f}' | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{10ffff}') || c as u32 & 0xfffe == 0xfffe => r.extend(c.escape_unicode()),
            c => r.push(c),
        }
    }
    r
}
/// Sin los caracteres que `claro` delataría, salvo saltos y tabuladores.
pub fn limpio(s: &str) -> String { s.chars().filter(|c| matches!(c, '\n' | '\t') || claro(c.encode_utf8(&mut [0; 4])).starts_with(*c)).collect() }
pub(crate) fn escrita(v: &[String]) -> String {
    v.iter().map(|a| if a.is_empty() { "''".into() } else { claro(&crate::shell::Shell::Bash.citar(a)) }).collect::<Vec<_>>().join(" ")
}

/// Quita la llave de lo que pasa, aunque llegue partida entre dos lecturas.
struct Tapa { llave: Secreto, cola: Vec<u8> }
impl Tapa {
    fn nueva(llave: Secreto) -> Self { Tapa { llave, cola: vec![] } }
    fn pasar(&mut self, b: &[u8]) -> Vec<u8> {
        let k = self.llave.as_bytes();
        // Tapar algo de pocas letras borraría media salida sin proteger nada.
        if k.len() < 6 { return b.to_vec(); }
        self.cola.extend_from_slice(b);
        let mut r = vec![];
        let mut i = 0;
        while let Some(p) = memchr::memmem::find(&self.cola[i..], k) { r.extend_from_slice(&self.cola[i..i + p]); r.extend_from_slice("•••".as_bytes()); i += p + k.len(); }
        // Se guarda solo el final que podría ser el comienzo de la llave: lo demás sale enseguida.
        let resto = &self.cola[i..];
        let n = (1..k.len().min(resto.len() + 1)).rev().find(|n| resto.ends_with(&k[..*n])).unwrap_or(0);
        r.extend_from_slice(&resto[..resto.len() - n]);
        let queda = self.cola.len() - n;
        self.cola.drain(..queda);
        r
    }
    fn fin(&mut self) -> Vec<u8> { std::mem::take(&mut self.cola) }
}

#[cfg(windows)]
pub fn escuchar(_: crate::terminal::Proxy) {}
#[cfg(windows)]
pub fn cerrar() {}
#[cfg(windows)]
pub fn registrar(_: &str, _: &str, _: &str, _: &str) {}
#[cfg(windows)]
pub fn actividad() -> Vec<Evento> { vec![] }
#[cfg(windows)]
pub fn registro() -> PathBuf { PathBuf::new() }
#[cfg(windows)]
pub fn correr(_: &[String]) -> i32 { eprintln!("El Baúl todavía no funciona con agentes en Windows"); 1 }
#[cfg(unix)]
pub use unix::*;

#[cfg(unix)]
mod unix {
    use super::*;
    use crate::terminal::{Aviso, Proxy};
    use parking_lot::Mutex;
    use serde::{Deserialize, Serialize};
    use std::io::{ErrorKind, Read, Write};
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    use std::path::Path;
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::SeqCst};
    use std::sync::{Arc, OnceLock, mpsc};
    use std::time::{Duration, Instant};

    /// Cuánto espera un pedido a que respondas.
    pub(crate) const PACIENCIA: Duration = Duration::from_secs(300);
    const TOPE: usize = 1 << 20;
    const CONEXIONES: usize = 64;
    // Tipos de mensaje. Cada uno va como: tipo (1 byte), largo (u32) y contenido.
    pub(crate) const PIDE: u8 = 1;
    const ENTRA: u8 = 2;
    pub(crate) const FIN_ENTRA: u8 = 3;
    pub(crate) const LISTO: u8 = 4;
    pub(crate) const SALE: u8 = 5;
    pub(crate) const ERROR: u8 = 6;
    pub(crate) const FIN: u8 = 7;
    pub(crate) const NO: u8 = 8;

    #[derive(Serialize, Deserialize)]
    pub(crate) enum Pide { Lista, Usar { nombre: String, orden: Vec<String>, cwd: PathBuf }, Mcp { cwd: PathBuf, /** Lo abrió un agente del chat, que ya tiene la memoria por su lado. */ #[serde(default)] chat: bool }, /** Que termine una sesión delegada. */ Espera { id: String } }
    pub(crate) struct Orden { args: Vec<String>, programa: PathBuf, huella: Huella, cwd: PathBuf, path: String }
    type Huella = (u64, u64, u64, i64, i64);
    /// Cambia si alguien reemplaza o modifica el archivo.
    fn huella(p: &Path) -> Option<Huella> { std::fs::metadata(p).ok().map(|m| (m.dev(), m.ino(), m.size(), m.ctime(), m.ctime_nsec())) }

    pub(crate) fn enviar(s: &mut impl Write, tipo: u8, b: &[u8]) -> std::io::Result<()> {
        let mut m = Vec::with_capacity(b.len() + 5);
        m.push(tipo);
        m.extend_from_slice(&(b.len() as u32).to_le_bytes());
        m.extend_from_slice(b);
        s.write_all(&m)
    }
    pub(crate) fn recibir(s: &mut impl Read) -> std::io::Result<(u8, Vec<u8>)> {
        let mut c = [0u8; 5];
        s.read_exact(&mut c)?;
        let n = u32::from_le_bytes([c[1], c[2], c[3], c[4]]) as usize;
        if n > TOPE { return Err(ErrorKind::InvalidData.into()); }
        let mut b = vec![0; n];
        s.read_exact(&mut b)?;
        Ok((c[0], b))
    }

    // ── La ventana ──────────────────────────────────────────────────────────────
    static RUTA: OnceLock<PathBuf> = OnceLock::new();
    static VIVAS: AtomicUsize = AtomicUsize::new(0);
    /// Dónde escucha esta ventana, si pudo.
    pub fn ruta() -> Option<&'static Path> { RUTA.get().map(|p| p.as_path()) }
    pub fn escuchar(proxy: Proxy) {
        let d = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|d| d.is_dir()).unwrap_or_else(crate::config::dir_estado);
        let r = d.join(format!("terminaluchi-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&r);
        let Ok(l) = UnixListener::bind(&r) else { return };
        if std::fs::set_permissions(&r, std::fs::Permissions::from_mode(0o600)).is_err() { let _ = std::fs::remove_file(&r); return; }
        let hilo = std::thread::Builder::new().name("pedidos".into()).spawn(move || for s in l.incoming() {
            let Ok(s) = s else { std::thread::sleep(Duration::from_millis(200)); continue };
            if VIVAS.fetch_add(1, SeqCst) >= CONEXIONES { VIVAS.fetch_sub(1, SeqCst); continue; }
            let p = proxy.clone();
            if std::thread::Builder::new().name("pedido".into()).spawn(move || { atender(s, p); VIVAS.fetch_sub(1, SeqCst); }).is_err() { VIVAS.fetch_sub(1, SeqCst); }
        });
        if hilo.is_ok() { let _ = RUTA.set(r); }
    }
    pub fn cerrar() { if let Some(r) = RUTA.get() { let _ = std::fs::remove_file(r); } }

    /// Proceso que se conectó, según el núcleo y no según lo que él diga. Solo valen los de tu usuario.
    fn quien(s: &UnixStream) -> Option<i32> {
        let mut c: libc::ucred = unsafe { std::mem::zeroed() };
        let mut n = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
        let r = unsafe { libc::getsockopt(s.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, &mut c as *mut _ as *mut _, &mut n) };
        (r == 0 && c.pid > 0 && c.uid == unsafe { libc::getuid() }).then_some(c.pid)
    }
    /// Busca el programa como lo haría la shell y devuelve su ruta completa.
    fn resolver(n: &str, cwd: &Path, path: &str) -> Option<PathBuf> {
        let sirve = |p: &Path| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0);
        if n.is_empty() { return None; }
        if n.contains('/') { return Some(cwd.join(n)).filter(|p| sirve(p)); }
        path.split(':').map(|d| cwd.join(d).join(n)).find(|p| sirve(p))
    }
    /// Dónde busca programas esta ventana. No se usa el PATH de quien pide: podría poner delante un `curl` falso
    /// y la tarjeta no lo mostraría. Tampoco valen las carpetas relativas, que dependen de dónde esté parado.
    pub(crate) fn path_propio() -> String {
        let p = std::env::var("PATH").unwrap_or_default();
        let v: Vec<&str> = p.split(':').filter(|d| d.starts_with('/')).collect();
        if v.is_empty() { "/usr/local/bin:/usr/bin:/bin".into() } else { v.join(":") }
    }
    pub(crate) fn preparar(p: Pide) -> Result<(Que, Option<Orden>), String> {
        let Pide::Usar { nombre, orden, cwd } = p else { return Ok((Que::Lista, None)) };
        if nombre.len() > 80 || crate::boveda::nombre_corto(&nombre) != nombre { return Err("Ese nombre no es válido. Mira los que hay con: terminaluchi baul lista".into()); }
        if orden.iter().any(|a| a.contains('\0')) || !cwd.is_absolute() || !cwd.is_dir() { return Err("La orden no es válida".into()); }
        let path = path_propio();
        let n = orden.first().ok_or("Falta el comando después de --")?;
        let programa = resolver(n, &cwd, &path).ok_or_else(|| format!("No encuentro el programa «{}» en el PATH de Terminaluchi. Prueba con su ruta completa", claro(n)))?;
        let huella = huella(&programa).ok_or("No se pudo leer el programa")?;
        let texto = escrita(&orden);
        if texto.chars().count() > ORDEN_MAX { return Err(format!("La orden pasa de {ORDEN_MAX} caracteres y no se podría revisar. Hazla más corta")); }
        Ok((Que::Usar { nombre, orden: texto, programa: programa.clone(), cwd: cwd.clone() }, Some(Orden { args: orden, programa, huella, cwd, path })))
    }
    pub(crate) fn nuevo_id() -> u64 {
        static SIG: AtomicU64 = AtomicU64::new(1);
        SIG.fetch_add(1, SeqCst)
    }
    fn atender(mut s: UnixStream, proxy: Proxy) {
        let Some(pid) = quien(&s) else { return };
        // Quien se conecta y calla no ocupa un lugar para siempre.
        let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
        let Ok((PIDE, b)) = recibir(&mut s) else { return };
        let Ok(p) = serde_json::from_slice::<Pide>(&b) else { return };
        if let Pide::Mcp { cwd, chat } = p { return crate::navegador::servir(s, pid, cwd, chat, proxy); }
        if let Pide::Espera { id } = p {
            let _ = s.set_nonblocking(true);
            let sigue = || !matches!((&s).read(&mut [0u8; 1]), Ok(0));
            let r = crate::navegador::esperar(&proxy, pid, serde_json::json!({"id": id}), None, &sigue);
            let _ = s.set_nonblocking(false);
            let _ = match r { Ok(t) => enviar(&mut s, SALE, (t + "\n").as_bytes()).and_then(|_| enviar(&mut s, FIN, &0i32.to_le_bytes())), Err(e) => enviar(&mut s, NO, e.as_bytes()) };
            return;
        }
        let (que, orden) = match preparar(p) { Ok(x) => x, Err(e) => { let _ = enviar(&mut s, NO, e.as_bytes()); return; } };
        let (responde, r) = mpsc::channel();
        let id = nuevo_id();
        if proxy.send_event(Aviso::Pide(Box::new(Pedido { id, pid, que, responde }))).is_err() { return; }
        match esperar(&mut s, &r) {
            None => { let _ = proxy.send_event(Aviso::Retira(id)); }
            Some(Respuesta::No(e)) => { let _ = enviar(&mut s, NO, e.as_bytes()); }
            Some(Respuesta::Lista(t)) => { let _ = enviar(&mut s, SALE, t.as_bytes()).and_then(|_| enviar(&mut s, FIN, &0i32.to_le_bytes())); }
            Some(Respuesta::Cuenta { .. }) => {}
            Some(Respuesta::Si { variable, llave }) => if let Some(o) = orden { ejecutar(s, o, &variable, llave) },
        }
    }
    /// Espera tu respuesta. `None` si quien pedía se fue o se acabó el tiempo.
    fn esperar(s: &mut UnixStream, r: &mpsc::Receiver<Respuesta>) -> Option<Respuesta> {
        let hasta = Instant::now() + PACIENCIA;
        let _ = s.set_read_timeout(Some(Duration::from_millis(150)));
        loop {
            match r.try_recv() { Ok(x) => { let _ = s.set_read_timeout(None); return Some(x); } Err(mpsc::TryRecvError::Disconnected) => return Some(Respuesta::No("Terminaluchi no respondió".into())), _ => {} }
            if Instant::now() >= hasta { let _ = enviar(s, NO, "Nadie respondió en 5 minutos".as_bytes()); return None; }
            // Hasta recibir permiso, quien pide no manda nada: leer solo sirve para saber si sigue ahí.
            match s.read(&mut [0u8; 1]) {
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {}
                _ => return None,
            }
        }
    }
    fn pasar(mut de: impl Read, tipo: u8, a: Arc<Mutex<UnixStream>>, llave: Secreto) {
        let mut t = Tapa::nueva(llave);
        let mut b = vec![0u8; 16384];
        loop {
            let n = match de.read(&mut b) { Ok(0) => break, Ok(n) => n, Err(e) if e.kind() == ErrorKind::Interrupted => continue, Err(_) => break };
            let x = t.pasar(&b[..n]);
            if !x.is_empty() && enviar(&mut *a.lock(), tipo, &x).is_err() { return; }
        }
        let x = t.fin();
        if !x.is_empty() { let _ = enviar(&mut *a.lock(), tipo, &x); }
    }
    /// El entorno es el de esta ventana, no el de quien pide: con LD_PRELOAD o un proxy cambiaría lo que hace la
    /// orden sin que se vea en la tarjeta.
    pub(crate) fn entorno(c: &mut Command, path: &str, cwd: &Path) {
        for (k, _) in std::env::vars_os() { if crate::pty::sobra(&k.to_string_lossy()) { c.env_remove(&k); } }
        c.env_remove(VARIABLE).env("PATH", path).env("PWD", cwd);
    }
    /// Habla con la ventana de esta terminal. Hay agentes que no pasan sus variables a los programas que abren:
    /// entonces se busca entre los procesos de los que desciende este.
    pub(crate) fn conectar() -> Option<UnixStream> {
        if let Some(s) = std::env::var_os(VARIABLE).and_then(|r| UnixStream::connect(r).ok()) { return Some(s); }
        let arbol = crate::sistema::Arbol::leer();
        let dirs = [std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from), Some(format!("/run/user/{}", unsafe { libc::getuid() }).into()), Some(crate::config::dir_estado())];
        let mut p = std::process::id() as i32;
        for _ in 0..64 {
            p = arbol.padre(p)?.0;
            if p <= 1 { return None; }
            if let Some(s) = dirs.iter().flatten().find_map(|d| UnixStream::connect(d.join(format!("terminaluchi-{p}.sock"))).ok()) { return Some(s); }
        }
        None
    }
    pub(crate) fn ejecutar(mut s: UnixStream, o: Orden, variable: &str, llave: Secreto) {
        let (Ok(mut lee), Ok(cierra)) = (s.try_clone(), s.try_clone()) else { return };
        if huella(&o.programa) != Some(o.huella) { let _ = enviar(&mut s, NO, "El programa cambió después de pedir permiso. Pídelo otra vez".as_bytes()); return; }
        let mut c = Command::new(&o.programa);
        c.arg0(&o.args[0]).args(&o.args[1..]).current_dir(&o.cwd);
        entorno(&mut c, &o.path, &o.cwd);
        c.env(variable, &*llave).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).process_group(0);
        let r = c.spawn();
        drop(c);
        let mut h = match r { Ok(h) => h, Err(e) => { let _ = enviar(&mut s, NO, format!("No se pudo ejecutar: {e}").as_bytes()); return; } };
        let a = Arc::new(Mutex::new(s));
        let _ = enviar(&mut *a.lock(), LISTO, &[]);
        let vivo = Arc::new(AtomicBool::new(true));
        let (mut entra, sale, error) = (h.stdin.take(), h.stdout.take(), h.stderr.take());
        let (g, v) = (h.id() as i32, vivo.clone());
        std::thread::spawn(move || loop {
            match recibir(&mut lee) {
                Ok((ENTRA, b)) => if entra.as_mut().is_some_and(|e| e.write_all(&b).is_err()) { entra = None; },
                Ok((FIN_ENTRA, _)) => entra = None,
                Ok(_) => {}
                // Si cancelan al agente, su comando no se queda corriendo con la llave.
                Err(_) => { if v.load(SeqCst) { unsafe { libc::kill(-g, libc::SIGTERM); } } break; }
            }
        });
        let (a1, a2, l2) = (a.clone(), a.clone(), llave.clone());
        let hilos = [std::thread::spawn(move || if let Some(x) = sale { pasar(x, SALE, a1, llave) }), std::thread::spawn(move || if let Some(x) = error { pasar(x, ERROR, a2, l2) })];
        let e = h.wait();
        // Si dejó algo corriendo con la salida abierta, todavía se puede cancelar.
        for h in hilos { let _ = h.join(); }
        vivo.store(false, SeqCst);
        let n: i32 = e.map_or(1, |e| e.code().unwrap_or_else(|| 128 + e.signal().unwrap_or(0)));
        let _ = enviar(&mut *a.lock(), FIN, &n.to_le_bytes());
        let _ = cierra.shutdown(std::net::Shutdown::Both);
    }

    // ── El registro ─────────────────────────────────────────────────────────────
    pub fn registro() -> PathBuf { crate::config::dir_estado().join("baul.log") }
    fn fecha() -> String {
        let t = unsafe { let mut t: libc::tm = std::mem::zeroed(); let n = libc::time(std::ptr::null_mut()); libc::localtime_r(&n, &mut t); t };
        format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.tm_year + 1900, t.tm_mon + 1, t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec)
    }
    /// Lo último del registro, primero lo más nuevo.
    pub fn actividad() -> Vec<Evento> {
        let hoy = fecha();
        std::fs::read_to_string(registro()).unwrap_or_default().lines().rev().filter_map(|l| evento(l, &hoy[..10])).take(200).collect()
    }
    /// Anota quién pidió qué y qué respondiste. Nunca la llave.
    pub fn registrar(que: &str, nombre: &str, quien: &str, orden: &str) {
        let r = registro();
        if std::fs::metadata(&r).is_ok_and(|m| m.len() > 1 << 20) { let _ = std::fs::rename(&r, r.with_extension("log.1")); }
        let l = format!("{}  {que}  {nombre}  {}  $ {orden}\n", fecha(), claro(quien));
        let _ = crate::sistema::privado(std::fs::OpenOptions::new().append(true).create(true)).open(&r).and_then(|mut f| f.write_all(l.as_bytes()));
    }

    // ── La orden `terminaluchi baul` ────────────────────────────────────────────
    pub fn correr(args: &[String]) -> i32 {
        let v: Vec<&str> = args.iter().map(String::as_str).collect();
        let p = match v[..] {
            ["mcp"] => return crate::navegador::puente(),
            ["lista"] => Pide::Lista,
            ["esperar", id] => Pide::Espera { id: id.into() },
            ["usar", nombre, "--", ref orden @ ..] if !orden.is_empty() => {
                let Ok(cwd) = std::env::current_dir() else { eprintln!("terminaluchi baul: esta carpeta ya no existe"); return 1 };
                Pide::Usar { nombre: nombre.into(), orden: orden.iter().map(|s| s.to_string()).collect(), cwd }
            }
            [] | ["--help" | "-h" | "ayuda"] => { print!("{AYUDA}"); return 0; }
            _ => { eprint!("{AYUDA}"); return 2; }
        };
        let Some(mut s) = conectar() else { eprintln!("terminaluchi baul: solo funciona dentro de una terminal de Terminaluchi"); return 1 };
        if matches!(p, Pide::Usar { .. }) { eprintln!("terminaluchi baul: esperando permiso en la ventana de Terminaluchi…"); }
        let Ok(b) = serde_json::to_vec(&p) else { return 1 };
        if b.len() > TOPE || enviar(&mut s, PIDE, &b).is_err() { eprintln!("terminaluchi baul: el pedido es demasiado grande"); return 1; }
        loop {
            match recibir(&mut s) {
                Ok((LISTO, _)) => if let Ok(s) = s.try_clone() { std::thread::spawn(move || llevar_entrada(s)); },
                Ok((SALE, b)) => { let mut o = std::io::stdout().lock(); if o.write_all(&b).and_then(|_| o.flush()).is_err() { return 1; } }
                Ok((ERROR, b)) => { let _ = std::io::stderr().lock().write_all(&b); }
                Ok((FIN, b)) => return b.try_into().map_or(1, i32::from_le_bytes),
                Ok((NO, b)) => { eprintln!("terminaluchi baul: {}", String::from_utf8_lossy(&b)); return 126; }
                Ok(_) => {}
                Err(_) => { eprintln!("terminaluchi baul: la ventana cerró la conexión"); return 1; }
            }
        }
    }
    fn llevar_entrada(mut s: UnixStream) {
        let mut b = vec![0u8; 16384];
        loop {
            match std::io::stdin().lock().read(&mut b) {
                Ok(n) if n > 0 => if enviar(&mut s, ENTRA, &b[..n]).is_err() { return; },
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                _ => { let _ = enviar(&mut s, FIN_ENTRA, &[]); return; }
            }
        }
    }

    #[cfg(test)]
    mod pruebas {
        use super::*;
        use zeroize::Zeroizing;
        const LLAVE: &str = "gsk_falsa_123456";
        fn orden(v: &[&str]) -> Orden {
            let (args, cwd): (Vec<String>, _) = (v.iter().map(|s| s.to_string()).collect(), std::env::temp_dir());
            let programa = resolver(v[0], &cwd, "/usr/bin:/bin").expect("no está el programa");
            Orden { args, huella: huella(&programa).unwrap(), programa, cwd, path: "/usr/bin:/bin".into() }
        }
        /// Todo lo que ve el agente: salida, errores y código.
        fn ver(v: &[&str], entrada: &[u8]) -> (String, String, i32) {
            let (a, mut b) = UnixStream::pair().unwrap();
            b.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
            let o = orden(v);
            let h = std::thread::spawn(move || ejecutar(a, o, "GROQ_API_KEY", Zeroizing::new(LLAVE.into())));
            let (mut s, mut e) = (vec![], vec![]);
            let n = loop {
                match recibir(&mut b).unwrap() {
                    // Un comando que no lee nada puede haber terminado ya: como el cliente de verdad, se sigue.
                    (LISTO, _) => { let _ = enviar(&mut b, ENTRA, entrada).and_then(|_| enviar(&mut b, FIN_ENTRA, &[])); }
                    (SALE, x) => s.extend(x),
                    (ERROR, x) => e.extend(x),
                    (FIN, x) => break i32::from_le_bytes(x.try_into().unwrap()),
                    x => panic!("no esperaba {x:?}"),
                }
            };
            h.join().unwrap();
            (String::from_utf8(s).unwrap(), String::from_utf8(e).unwrap(), n)
        }
        #[test]
        fn ejecuta_con_la_llave_y_la_tapa() {
            assert_eq!(ver(&["sh", "-c", "echo \"va $GROQ_API_KEY ya\"; echo \"$GROQ_API_KEY\" >&2; exit 3"], b""), ("va ••• ya\n".into(), "•••\n".into(), 3));
            // El programa sí la recibe entera.
            assert_eq!(ver(&["sh", "-c", "printf %s \"$GROQ_API_KEY\" | wc -c; echo \"[$TERMINALUCHI_BAUL]$PATH\""], b"").0, format!("{}\n[]/usr/bin:/bin\n", LLAVE.len()));
            assert_eq!(ver(&["cat"], "hola ñandú".as_bytes()), ("hola ñandú".into(), "".into(), 0));
            assert_eq!(ver(&["sh", "-c", "kill -9 $$"], b"").2, 137);
        }
        #[test]
        fn no_ejecuta_un_programa_cambiado() {
            let (a, mut b) = UnixStream::pair().unwrap();
            let mut o = orden(&["true"]);
            o.huella.1 += 1;
            ejecutar(a, o, "X", Zeroizing::new(LLAVE.into()));
            assert_eq!(recibir(&mut b).unwrap().0, NO);
        }
        #[test]
        fn si_el_agente_se_va_el_comando_termina() {
            let (a, mut b) = UnixStream::pair().unwrap();
            let h = std::thread::spawn(move || ejecutar(a, orden(&["sleep", "30"]), "X", Zeroizing::new(LLAVE.into())));
            assert_eq!(recibir(&mut b).unwrap().0, LISTO);
            let t = Instant::now();
            drop(b);
            h.join().unwrap();
            assert!(t.elapsed() < Duration::from_secs(5));
        }
        #[test]
        fn nota_cuando_quien_pide_se_va() {
            let (mut a, b) = UnixStream::pair().unwrap();
            let (_t, r) = mpsc::channel();
            drop(b);
            assert!(esperar(&mut a, &r).is_none());
        }
        #[test]
        fn revisa_los_pedidos() {
            let p = |n: &str, o: &[&str]| preparar(Pide::Usar { nombre: n.into(), orden: o.iter().map(|s| s.to_string()).collect(), cwd: "/".into() });
            assert!(p("groq", &["sh", "-c", "true"]).is_ok());
            assert!(p("Groq Dos", &["sh"]).is_err());
            assert!(p("groq", &[]).is_err());
            assert!(p("groq", &["no-existe-este-programa"]).is_err());
            assert!(p("groq", &["sh", "-c", &"x".repeat(700)]).is_err());
            let (a, _b) = UnixStream::pair().unwrap();
            assert_eq!(quien(&a), Some(std::process::id() as i32));
        }
        #[test]
        fn mensajes_de_ida_y_vuelta() {
            let mut b = vec![];
            enviar(&mut b, SALE, b"hola").unwrap();
            assert_eq!(recibir(&mut &b[..]).unwrap(), (SALE, b"hola".to_vec()));
            assert!(recibir(&mut &[SALE, 255, 255, 255, 255][..]).is_err());
            assert!(recibir(&mut &b[..6]).is_err());
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use zeroize::Zeroizing;
    #[test]
    fn tapa_la_llave_aunque_llegue_partida() {
        let todo = "a secreta1 b secresecreta1secreta1 c secret".as_bytes();
        for n in 1..=todo.len() {
            let mut t = Tapa::nueva(Zeroizing::new("secreta1".into()));
            let mut r: Vec<u8> = todo.chunks(n).flat_map(|c| t.pasar(c)).collect();
            r.extend(t.fin());
            assert_eq!(String::from_utf8(r).unwrap(), "a ••• b secre•••••• c secret", "en trozos de {n}");
        }
        // Lo que no se parece a la llave no espera.
        assert_eq!(Tapa::nueva(Zeroizing::new("secreta1".into())).pasar(b"listo> "), b"listo> ");
    }
    #[test]
    fn entiende_el_registro() {
        let l = "2026-12-24 10:14:49  permitido 15 min  groq  Claude Code en Mi pestaña  $ sh -c 'echo  $ x'";
        let e = evento(l, "2026-12-24").unwrap();
        assert_eq!((e.cuando.as_str(), e.que.as_str(), e.nombre.as_str(), e.quien.as_str(), e.detalle.as_str()), ("Hoy 10:14", "permitido 15 min", "groq", "Claude Code en Mi pestaña", "sh -c 'echo  $ x'"));
        assert_eq!(evento(l, "2026-12-25").unwrap().cuando, "24/12 10:14");
        assert!(evento("roto", "").is_none());
    }
    #[test]
    fn la_orden_se_muestra_sin_disfraces() {
        let v = |s: &[&str]| escrita(&s.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(v(&["curl", "-H", "a: b", ""]), "curl -H 'a: b' ''");
        assert_eq!(v(&["sh", "-c", "uno\ndos"]), "sh -c 'uno↵dos'");
        assert_eq!(v(&["echo", "a\u{202e}b\u{1b}[2K"]), "echo 'a\\u{202e}b\\u{1b}[2K'");
    }
}
