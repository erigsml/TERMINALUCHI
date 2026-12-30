//! La memoria para los agentes de las terminales de Windows: `terminaluchi baul mcp`. En Linux lo hacen `pedidos.rs` y
//! `navegador.rs`, que además llevan el Baúl y el navegador.
//!
//! La ventana escucha solo en este equipo. Quién se conecta lo dice Windows, no él, y solo valen los procesos que
//! cuelgan de esta ventana: por eso no hace falta repartir ninguna llave.
use crate::agentes::AGENTES;
use crate::charla::orquesta;
use crate::enlazar::{propio, servidores, unido};
use crate::memoria::{self, agentes as notas};
use crate::pedidos::{Pedido, Que, Respuesta};
use crate::terminal::{Aviso, Proxy};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

/// Cuánto espera una nota a que la persona responda.
const PACIENCIA: Duration = Duration::from_secs(300);
const TOPE: u64 = 1 << 20;
const CONEXIONES: usize = 64;

// ── La ventana ──────────────────────────────────────────────────────────────────
/// Dónde deja apuntado cada ventana su puerto. Lleva su proceso en el nombre: el agente busca el de los suyos.
fn apunte(pid: u32) -> PathBuf { crate::config::dir_estado().join(format!("terminaluchi-{pid}.puerto")) }
pub fn escuchar(px: Proxy) {
    static VIVAS: AtomicUsize = AtomicUsize::new(0);
    let Ok(l) = TcpListener::bind(("127.0.0.1", 0)) else { return };
    let Ok(puerto) = l.local_addr().map(|a| a.port()) else { return };
    let hilo = std::thread::Builder::new().name("puente".into()).spawn(move || for s in l.incoming() {
        let Ok(s) = s else { std::thread::sleep(Duration::from_millis(200)); continue };
        if VIVAS.fetch_add(1, SeqCst) >= CONEXIONES { VIVAS.fetch_sub(1, SeqCst); continue; }
        let px = px.clone();
        if std::thread::Builder::new().name("nota".into()).spawn(move || { atender(s, puerto, &px); VIVAS.fetch_sub(1, SeqCst); }).is_err() { VIVAS.fetch_sub(1, SeqCst); }
    });
    if hilo.is_ok() { let _ = std::fs::write(apunte(std::process::id()), puerto.to_string()); }
}
pub fn cerrar() { let _ = std::fs::remove_file(apunte(std::process::id())); }

/// ¿`pid` salió de `raiz`? Sigue la cadena de padres.
fn desciende(pid: i32, raiz: i32, padre: impl Fn(i32) -> Option<i32>) -> bool {
    let mut p = pid;
    for _ in 0..64 { match padre(p) { Some(q) if q == raiz => return true, Some(q) if q > 4 && q != p => p = q, _ => return false } }
    false
}
fn atender(mut s: TcpStream, puerto: u16, px: &Proxy) {
    let Some(pid) = s.peer_addr().ok().and_then(|a| crate::sistema::dueno(a, puerto)) else { return };
    let arbol = crate::sistema::Arbol::leer();
    if !desciende(pid, std::process::id() as i32, |p| arbol.padre(p).map(|q| q.0)) { return; }
    // Quien se conecta y calla no ocupa un lugar para siempre.
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    let mut b = String::new();
    let Ok(l) = s.try_clone() else { return };
    if BufReader::new(l.take(TOPE)).read_line(&mut b).is_err() { return; }
    let Ok(v) = serde_json::from_str::<Value>(&b) else { return };
    let cwd = PathBuf::from(v["cwd"].as_str().unwrap_or_default());
    let r = match v["nombre"].as_str().unwrap_or_default() {
        "hay" => if memoria::encendida() { Ok(String::new()) } else { Err("La persona tiene apagada la memoria".into()) },
        n @ ("memoria_buscar" | "memoria_leer") => notas::leer_desde(&cwd, n, &v["args"]),
        "memoria_guardar" => match notas::proponer(&cwd, &v["args"]) { Ok(p) => { let Some(r) = permiso(&mut s, pid, Que::Nota(Box::new(p)), px) else { return }; r } Err(e) => Err(e) },
        _ => Err("Esa herramienta no existe".into()),
    };
    let _ = writeln!(s, "{}", match r { Ok(t) => json!({"texto": t}), Err(e) => json!({"error": e}) });
}
/// Se lo enseña a la persona y espera. `None` si quien lo pedía se fue: la tarjeta se quita.
fn permiso(s: &mut TcpStream, pid: i32, que: Que, px: &Proxy) -> Option<Result<String, String>> {
    static SIG: AtomicU64 = AtomicU64::new(1);
    let id = SIG.fetch_add(1, SeqCst);
    let (responde, r) = mpsc::channel();
    if px.send_event(Aviso::Pide(Box::new(Pedido { id, pid, que, responde }))).is_err() { return Some(Err("Terminaluchi se está cerrando".into())); }
    let r = esperar(s, &r, PACIENCIA);
    if !matches!(r, Some(Ok(_))) { let _ = px.send_event(Aviso::Retira(id)); }
    r
}
fn esperar(s: &mut TcpStream, r: &mpsc::Receiver<Respuesta>, plazo: Duration) -> Option<Result<String, String>> {
    let hasta = Instant::now() + plazo;
    let _ = s.set_read_timeout(Some(Duration::from_millis(150)));
    loop {
        match r.try_recv() {
            Ok(Respuesta::Lista(t)) => return Some(Ok(t)),
            Ok(Respuesta::No(e)) => return Some(Err(e)),
            Ok(_) | Err(mpsc::TryRecvError::Disconnected) => return Some(Err("Terminaluchi no respondió".into())),
            Err(mpsc::TryRecvError::Empty) => {}
        }
        if Instant::now() >= hasta { return Some(Err("Nadie respondió en 5 minutos".into())); }
        // Ya no manda nada más: leer solo sirve para saber si sigue ahí.
        match s.read(&mut [0u8; 1]) { Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {} _ => return None }
    }
}

// ── Lado del agente ─────────────────────────────────────────────────────────────
/// La ventana de la que cuelga este proceso.
fn conectar_ventana() -> Option<TcpStream> {
    let arbol = crate::sistema::Arbol::leer();
    let mut p = std::process::id() as i32;
    for _ in 0..64 {
        p = arbol.padre(p)?.0;
        if p <= 4 { return None; }
        let puerto = std::fs::read_to_string(apunte(p as u32)).ok().and_then(|t| t.trim().parse::<u16>().ok());
        if let Some(s) = puerto.and_then(|n| TcpStream::connect(("127.0.0.1", n)).ok()) { return Some(s); }
    }
    None
}
fn pedir(mut s: TcpStream, nombre: &str, args: &Value) -> Result<String, String> {
    let mal = |_| "La ventana de Terminaluchi cerró la conexión".to_string();
    let _ = s.set_read_timeout(Some(PACIENCIA + Duration::from_secs(20)));
    let cwd = std::env::current_dir().unwrap_or_else(|_| crate::config::home());
    writeln!(s, "{}", json!({"nombre": nombre, "args": args, "cwd": cwd})).map_err(mal)?;
    let mut b = String::new();
    BufReader::new(s).read_line(&mut b).map_err(mal)?;
    let r: Value = serde_json::from_str(&b).map_err(|_| mal(std::io::Error::other("")))?;
    match r["texto"].as_str() { Some(t) => Ok(t.into()), None => Err(r["error"].as_str().unwrap_or("Falló").into()) }
}
/// Habla MCP. Cada llamada va en su hilo: guardar puede tardar minutos, y mientras tanto se puede leer o cancelar.
fn hablar<S: Write + Send + 'static>(entra: impl BufRead, sale: S, que: &'static str, conecta: impl Fn() -> Option<TcpStream>) {
    let sale = Arc::new(Mutex::new(sale));
    let vivas: Arc<Mutex<HashMap<String, TcpStream>>> = Default::default();
    let decir = |o: &Mutex<S>, v: Value| { let mut o = o.lock().unwrap(); writeln!(o, "{v}").and_then(|_| o.flush()).is_ok() };
    for l in entra.lines().map_while(Result::ok) {
        let Ok(d) = serde_json::from_str::<Value>(&l) else { continue };
        if d["method"] == "notifications/cancelled" {
            // Al cortar, la ventana quita la tarjeta. A lo cancelado no se responde.
            if let Some(s) = vivas.lock().unwrap().remove(&d["params"]["requestId"].to_string()) { let _ = s.shutdown(Shutdown::Both); }
            continue;
        }
        let s = if d["method"] == "tools/call" && que == "terminal" { conecta().and_then(|s| Some((s.try_clone().ok()?, s))) } else { None };
        let Some((copia, s)) = s else {
            let r = orquesta::contestar(&d, que, |_, _| Err("La ventana de Terminaluchi ya no está".into()));
            if let Some(r) = r { if !decir(&sale, r) { return; } }
            continue;
        };
        let id = d["id"].to_string();
        vivas.lock().unwrap().insert(id.clone(), copia);
        let (sale, vivas) = (sale.clone(), vivas.clone());
        std::thread::spawn(move || {
            let s = std::cell::Cell::new(Some(s));
            let r = orquesta::contestar(&d, que, |n, a| pedir(s.take().ok_or("Falló")?, n, a));
            if vivas.lock().unwrap().remove(&id).is_some() { if let Some(r) = r { decir(&sale, r); } }
        });
    }
}
/// `terminaluchi baul …`: en Windows, por ahora, solo el servidor de la memoria.
pub fn correr(v: &[String]) -> i32 {
    if v != ["mcp"] { eprintln!("En Windows el Baúl todavía no entrega claves a los agentes. Lo que hay es la memoria: terminaluchi baul mcp"); return 1; }
    // El chat ya trae la memoria por su lado. Fuera de Terminaluchi no hay nada que ofrecer, pero el agente no ve un error.
    let hay = std::env::var_os(orquesta::VARIABLE).is_none() && conectar_ventana().is_some_and(|s| pedir(s, "hay", &Value::Null).is_ok());
    hablar(std::io::stdin().lock(), std::io::stdout(), if hay { "terminal" } else { "nada" }, conectar_ventana);
    0
}

// ── Conectar los agentes ────────────────────────────────────────────────────────
/// Lo agrega con la propia orden del agente. Sin shell de por medio: nada que citar.
pub fn conectar(a: u8) -> Result<(), String> {
    let (n, nombre) = (AGENTES[a as usize].bins[0], AGENTES[a as usize].nombre);
    let p = propio().ok_or("No sé dónde está Terminaluchi")?;
    let exe = crate::agentes::ruta(n).ok_or_else(|| format!("No encuentro {nombre}"))?;
    let corre = |v: &[&str]| crate::sistema::orden(&exe.to_string_lossy()).args(v).current_dir(crate::config::home()).stdin(std::process::Stdio::null()).output().is_ok_and(|o| o.status.success());
    let v: Vec<&str> = match n {
        "claude" => {
            // Uno nuestro de antes, con otra ruta, dejaría el nombre ocupado.
            for (k, _) in servidores(n).ok_or("No se pudo leer la configuración de Claude Code")?.iter().filter(|(_, v)| v["args"] == json!(["baul", "mcp"])) { corre(&["mcp", "remove", "-s", "user", k]); }
            vec!["mcp", "add", "-s", "user", "baul", "--", &p, "baul", "mcp"]
        }
        "agy" => vec!["mcp", "add", "baul", &p, "baul", "mcp"],
        "codex" => vec!["mcp", "add", "baul", "--", &p, "baul", "mcp"],
        "grok" => vec!["mcp", "add", "-s", "user", "baul", "--", &p, "baul", "mcp"],
        "gemini" => vec!["mcp", "add", "-s", "user", "baul", &p, "baul", "mcp"],
        _ => return Err(format!("{nombre} no se puede conectar solo")),
    };
    if corre(&v) && unido(n) { Ok(()) } else { Err(format!("{nombre} no aceptó la conexión")) }
}
/// Para los agentes que no se conectan solos: se les pega y lo hacen ellos.
pub fn guia() -> String {
    format!("Agrega a tu configuración global un servidor MCP local (stdio) llamado «baul», y no cambies nada más de ella:\n\n- comando: {}\n- argumentos: baul, mcp\n\nTe da la memoria que la persona comparte con todos sus agentes: memoria_buscar, memoria_leer y memoria_guardar. Funciona en las terminales de Terminaluchi. Al terminar, dile que te abra de nuevo.", propio().unwrap_or_default())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn par() -> (TcpStream, TcpStream, u16) {
        let l = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let p = l.local_addr().unwrap().port();
        let a = TcpStream::connect(("127.0.0.1", p)).unwrap();
        (a, l.accept().unwrap().0, p)
    }
    #[test]
    fn windows_dice_quien_se_conecta() {
        let (a, b, p) = par();
        assert_eq!(crate::sistema::dueno(b.peer_addr().unwrap(), p), Some(std::process::id() as i32));
        // El mismo puerto desde otra dirección es otra conexión: no vale por esta.
        let otra = std::net::SocketAddr::from(([127, 0, 0, 2], b.peer_addr().unwrap().port()));
        assert_eq!(crate::sistema::dueno(otra, p), None);
        assert_eq!(crate::sistema::dueno(([127, 0, 0, 1], 1).into(), p), None);
        drop(a);
    }
    #[test]
    fn solo_los_que_cuelgan_de_la_ventana() {
        let padre = |p: i32| Some(match p { 30 => 20, 20 => 10, 50 => 40, 60 => 60, _ => return None });
        assert!(desciende(30, 10, padre) && desciende(20, 10, padre));
        assert!(!desciende(50, 10, padre) && !desciende(10, 10, padre) && !desciende(60, 10, padre));
    }
    #[test]
    fn espera_la_respuesta_o_a_que_se_vaya() {
        let (a, mut b, _) = par();
        let (tx, rx) = mpsc::channel();
        tx.send(Respuesta::Lista("ya".into())).unwrap();
        assert_eq!(esperar(&mut b, &rx, PACIENCIA), Some(Ok("ya".into())));
        tx.send(Respuesta::No("no".into())).unwrap();
        assert_eq!(esperar(&mut b, &rx, PACIENCIA), Some(Err("no".into())));
        assert!(esperar(&mut b, &rx, Duration::ZERO).unwrap().unwrap_err().contains("5 minutos"));
        drop(a);
        assert_eq!(esperar(&mut b, &rx, PACIENCIA), None);
    }
    #[derive(Clone, Default)]
    struct Sale(Arc<Mutex<Vec<u8>>>);
    impl Write for Sale { fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.0.lock().unwrap().extend(b); Ok(b.len()) } fn flush(&mut self) -> std::io::Result<()> { Ok(()) } }
    impl Sale {
        fn dicho(&self) -> Vec<Value> { String::from_utf8(self.0.lock().unwrap().clone()).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect() }
        fn hasta(&self, n: usize) -> Vec<Value> { for _ in 0..200 { if self.dicho().len() >= n { break; } std::thread::sleep(Duration::from_millis(20)); } self.dicho() }
    }
    #[test]
    fn el_agente_lee_y_cancela() {
        let l = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let p = l.local_addr().unwrap().port();
        let (avisa, cortada) = mpsc::channel();
        // Hace de ventana: contesta a leer y deja colgado el guardar.
        std::thread::spawn(move || for s in l.incoming() {
            let (mut s, avisa) = (s.unwrap(), avisa.clone());
            std::thread::spawn(move || {
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut b = String::new();
                r.read_line(&mut b).unwrap();
                let v: Value = serde_json::from_str(&b).unwrap();
                if v["nombre"] == "memoria_leer" { writeln!(s, "{}", json!({"texto": format!("nota {}", v["args"]["titulo"].as_str().unwrap())})).unwrap(); return; }
                let _ = avisa.send(!matches!(r.read(&mut [0; 1]), Ok(n) if n > 0));
            });
        });
        let o = Sale::default();
        let (mut escribe, lee, _) = par();
        let (o2, hilo) = (o.clone(), move || TcpStream::connect(("127.0.0.1", p)).ok());
        let h = std::thread::spawn(move || hablar(BufReader::new(lee), o2, "terminal", hilo));
        let mut di = |v: Value| writeln!(escribe, "{v}").unwrap();
        di(json!({"id": 1, "method": "tools/list"}));
        let v = o.hasta(1);
        assert_eq!(v[0]["result"]["tools"].as_array().unwrap().iter().map(|h| h["name"].as_str().unwrap()).collect::<Vec<_>>(), ["memoria_buscar", "memoria_leer", "memoria_guardar"]);
        // Mientras una nota espera a la persona, se puede seguir leyendo.
        di(json!({"id": 2, "method": "tools/call", "params": {"name": "memoria_guardar", "arguments": {}}}));
        di(json!({"id": 3, "method": "tools/call", "params": {"name": "memoria_leer", "arguments": {"titulo": "x"}}}));
        let v = o.hasta(2);
        assert_eq!((&v[1]["id"], &v[1]["result"]["content"][0]["text"]), (&json!(3), &json!("nota x")));
        di(json!({"method": "notifications/cancelled", "params": {"requestId": 2}}));
        assert!(cortada.recv_timeout(Duration::from_secs(5)).unwrap());
        di(json!({"id": 4, "method": "ping"}));
        assert_eq!(o.hasta(3).iter().map(|v| v["id"].clone()).collect::<Vec<_>>(), [json!(1), json!(3), json!(4)]);
        let _ = escribe.shutdown(Shutdown::Both);
        h.join().unwrap();
    }
    #[test]
    fn fuera_de_terminaluchi_no_ofrece_nada() {
        let o = Sale::default();
        hablar(&b"{\"id\":1,\"method\":\"initialize\",\"params\":{}}\n{\"id\":2,\"method\":\"tools/list\"}\n{\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"memoria_leer\"}}\n"[..], o.clone(), "nada", || None);
        let v = o.dicho();
        assert!(v[0]["result"]["instructions"] == "" && v[1]["result"]["tools"] == json!([]) && v[2]["result"]["isError"] == true);
    }
}
