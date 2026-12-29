//! El Baúl, la memoria y el navegador como herramientas MCP: `terminaluchi baul mcp`.
//!
//! El agente habla con esta ventana, y la ventana con el navegador (Obscura). Así la contraseña nunca pasa por
//! los procesos del agente: se escribe en una página recién abierta, en un solo paso y sin que él pueda meterse
//! en medio, y al terminar se recarga para que no quede en la memoria de la página.
use crate::agentes::AGENTES;
use crate::baul::Union;
use crate::boveda::{Secreto, servidor};
use crate::memoria::{self, agentes as notas};
use crate::charla::orquesta;
use crate::pedidos::{self, Pide, Que, Respuesta, claro};
use crate::terminal::{Aviso, Proxy};
use parking_lot::Mutex;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

const INSTRUCCIONES: &str = "La persona guarda sus cuentas de sitios web y sus API keys en el Baúl de Terminaluchi. \
Cuando una tarea necesite iniciar sesión en un sitio o usar una API key, no la pidas en el chat ni la busques en archivos: \
mira qué hay con baul_lista y usa baul_entrar (iniciar sesión en un sitio, dentro de este mismo navegador) o baul_usar (ejecutar un comando con una API key). \
La persona autoriza cada uso en su ventana, así que puede tardar. Nunca verás los valores: no intentes mostrarlos ni sacarlos. Si dice que no, no insistas: pregúntale.";
/// Lo más largo que se le devuelve al agente de un comando.
const SALIDA_MAX: usize = 60_000;

fn herramientas(navega: bool) -> Vec<Value> {
    let mut v = vec![
        json!({"name": "baul_lista", "description": "Muestra las cuentas de sitios web y las API keys que la persona guarda en su Baúl: nombre, tipo y sitio o variable de entorno. Nunca los valores. Úsala cuando haga falta iniciar sesión o una API key.", "inputSchema": {"type": "object", "properties": {}}}),
        json!({"name": "baul_usar", "description": "Ejecuta un comando de shell con una API key del Baúl en su variable de entorno, si la persona lo autoriza. Devuelve la salida, con la llave tapada. Las demás variables de tu terminal, incluido PATH, no llegan.", "inputSchema": {"type": "object", "properties": {
            "nombre": {"type": "string", "description": "Nombre de la API key, como sale en baul_lista"},
            "comando": {"type": "string", "description": "Comando para sh. Ejemplo: curl -s https://api.groq.com/openai/v1/models -H \"Authorization: Bearer $GROQ_API_KEY\""},
            "carpeta": {"type": "string", "description": "Carpeta donde se ejecuta; si falta, la tuya"}}, "required": ["nombre", "comando"]}}),
    ];
    if navega {
        v.push(json!({"name": "baul_entrar", "description": "Inicia sesión en un sitio web con una cuenta del Baúl, si la persona lo autoriza. Abre la página de inicio de sesión en la pestaña activa de este navegador, escribe el usuario y la contraseña y envía el formulario. Después sigue con las herramientas browser_*.", "inputSchema": {"type": "object", "properties": {
            "nombre": {"type": "string", "description": "Nombre de la cuenta, como sale en baul_lista"},
            "url": {"type": "string", "description": "Dirección de la página de inicio de sesión. Tiene que ser del sitio guardado en esa cuenta"}}, "required": ["nombre", "url"]}}));
    }
    v
}

/// Las mismas del chat. `alwaysLoad`: Claude las tiene a mano sin buscarlas antes.
fn de_memoria() -> impl Iterator<Item = Value> {
    notas::herramientas(false).into_iter().map(|(n, d, p, pide, lee)| json!({"name": n, "description": d, "inputSchema": {"type": "object", "properties": p, "required": pide}, "annotations": {"readOnlyHint": lee}, "_meta": {"anthropic/alwaysLoad": true}}))
}

// ── Qué navegador ───────────────────────────────────────────────────────────────
/// Cuál abrir. Este archivo lo podría cambiar cualquiera, así que no basta: antes de recibir una contraseña, el
/// navegador que está corriendo tiene que ser el que aprobaste, y eso se guarda cifrado en el Baúl.
pub fn archivo() -> PathBuf { crate::config::dir_estado().join("navegador.json") }
fn navegador() -> Option<(Command, Value)> {
    let v: Value = serde_json::from_slice(&std::fs::read(archivo()).ok()?).ok()?;
    let p = PathBuf::from(v["command"].as_str()?);
    if !p.is_absolute() || !p.is_file() { return None; }
    let mut c = Command::new(p);
    c.args(v["args"].as_array().into_iter().flatten().filter_map(Value::as_str));
    c.envs(v["env"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((k, v.as_str()?))));
    Some((c, json!([v["command"], v["args"], v["env"]])))
}

// ── Conectar los agentes ────────────────────────────────────────────────────────
/// Servidores MCP que ya tiene cada agente. `None` si no se pudo leer o no se conecta así.
fn servidores(a: &str) -> Option<serde_json::Map<String, Value>> {
    let r = match a { "claude" => ".claude.json", "agy" => ".gemini/config/mcp_config.json", "gemini" => ".gemini/settings.json", _ => return None };
    let b = std::fs::read(crate::config::home().join(r)).unwrap_or_default();
    // Recién instalado, el archivo no existe o está vacío.
    if b.iter().all(u8::is_ascii_whitespace) { return Some(Default::default()); }
    Some(serde_json::from_slice::<Value>(&b).ok()?["mcpServers"].as_object().cloned().unwrap_or_default())
}
fn propio() -> Option<String> {
    // Si se actualizó mientras corría, Linux le agrega esto a la ruta.
    Some(std::env::current_exe().ok()?.to_str()?.trim_end_matches(" (deleted)").to_string())
}
fn unido(a: &str) -> bool {
    let Some(p) = propio() else { return false };
    let toml = |r: &str| std::fs::read_to_string(crate::config::home().join(r)).is_ok_and(|t| t.contains("[mcp_servers.baul]") && t.contains(&json!(p).to_string()));
    if a == "codex" { return toml(".codex/config.toml"); }
    // Grok usa además los servidores que ya tiene Claude Code.
    if a == "grok" { return toml(".grok/config.toml") || unido("claude"); }
    servidores(a).is_some_and(|s| s.values().any(|v| v["command"] == json!(p) && v["args"] == json!(["baul", "mcp"])))
}
/// Cómo está cada agente: primero los que tienes instalados.
pub fn uniones() -> Vec<(u8, Union)> {
    let hay = crate::agentes::instalados();
    let mut v: Vec<(u8, Union)> = AGENTES.iter().enumerate().map(|(i, a)| {
        let n = a.bins[0];
        (i as u8, if !hay.contains(&(i as u8)) { Union::Falta } else if unido(n) { Union::Hecha } else if matches!(n, "claude" | "agy" | "codex" | "gemini" | "grok") { Union::Lista } else { Union::Guia })
    }).collect();
    v.sort_by_key(|x| x.1 == Union::Falta);
    v
}
/// Le agrega el Baúl a un agente, con la propia orden del agente. Si Claude ya usaba Obscura, el Baúl ocupa su lugar
/// y lo maneja desde aquí.
pub fn conectar(a: u8) -> Result<(), String> {
    let (n, nombre) = (AGENTES[a as usize].bins[0], AGENTES[a as usize].nombre);
    let p = propio().ok_or("No sé dónde está Terminaluchi")?;
    let q = |s: &str| crate::shell::Shell::Bash.citar(s);
    let es = |v: &Value| v["command"].as_str().and_then(|c| c.rsplit('/').next()) == Some("obscura");
    let mio = |v: &Value| v["args"] == json!(["baul", "mcp"]);
    let claude = servidores("claude");
    // El navegador se toma del que ya usas con Claude, aunque conectes otro agente.
    if let Some(v) = claude.iter().flat_map(|s| s.values()).find(|v| es(v)) {
        crate::sistema::privado(std::fs::OpenOptions::new().write(true).create(true).truncate(true)).open(archivo()).and_then(|mut f| f.write_all(v.to_string().as_bytes())).map_err(|_| "No se pudo guardar la configuración del navegador")?;
    }
    let o = match n {
        "claude" => {
            let s = claude.ok_or("No se pudo leer la configuración de Claude Code")?;
            let viejo = s.iter().find(|(_, v)| mio(v)).or_else(|| s.iter().find(|(_, v)| es(v)));
            let como = viejo.map_or("baul", |v| v.0.as_str());
            let poner = |v: &Value| format!("claude mcp add-json -s user {} {}", q(como), q(&v.to_string()));
            let o = poner(&json!({"type": "stdio", "command": p, "args": ["baul", "mcp"]}));
            // Si algo falla, queda como estaba.
            match viejo { Some((_, v)) => format!("claude mcp remove -s user {} && {{ {o} || {{ {}; false; }}; }}", q(como), poner(v)), None => o }
        }
        "agy" => format!("agy mcp add baul {} baul mcp", q(&p)),
        "codex" => format!("codex mcp add baul -- {} baul mcp", q(&p)),
        "grok" => format!("grok mcp add -s user baul -- {} baul mcp", q(&p)),
        "gemini" => format!("gemini mcp add -s user baul {} baul mcp", q(&p)),
        _ => return Err(format!("{nombre} no se puede conectar solo")),
    };
    // Con `-i` se lee .bashrc, que es donde suelen estar las carpetas de los agentes.
    let mut c = Command::new("/bin/bash");
    c.args(["-ic", &o]).current_dir(crate::config::home()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    unsafe { c.pre_exec(|| { libc::setsid(); Ok(()) }); }
    if c.status().is_ok_and(|s| s.success()) && unido(n) { Ok(()) } else { Err(format!("{nombre} no aceptó la conexión")) }
}

// ── Lado del agente: solo lleva y trae ──────────────────────────────────────────
pub fn puente() -> i32 {
    let s = pedidos::conectar().and_then(|mut s| {
        let p = serde_json::to_vec(&Pide::Mcp { cwd: std::env::current_dir().unwrap_or_else(|_| crate::config::home()), chat: std::env::var_os(crate::charla::orquesta::VARIABLE).is_some() }).ok()?;
        pedidos::enviar(&mut s, pedidos::PIDE, &p).ok()?;
        matches!(pedidos::recibir(&mut s), Ok((pedidos::LISTO, _))).then_some(s)
    });
    let Some(mut s) = s else {
        // Fuera de Terminaluchi no hay Baúl, pero el navegador sigue sirviendo.
        let Some((mut c, _)) = navegador() else { eprintln!("terminaluchi baul: solo funciona dentro de una terminal de Terminaluchi"); return 1 };
        eprintln!("terminaluchi baul: {}", c.exec());
        return 1;
    };
    let Ok(mut va) = s.try_clone() else { return 1 };
    std::thread::spawn(move || { let _ = std::io::copy(&mut std::io::stdin().lock(), &mut va); let _ = va.shutdown(std::net::Shutdown::Write); });
    let mut o = std::io::stdout().lock();
    let mut b = vec![0u8; 65536];
    while let Ok(n) = s.read(&mut b) { if n == 0 || o.write_all(&b[..n]).and_then(|_| o.flush()).is_err() { break; } }
    0
}

// ── Lado de la ventana ──────────────────────────────────────────────────────────
#[derive(Default)]
struct Vida { cerrado: AtomicBool, cancelados: Mutex<HashSet<String>> }
impl Vida { fn sigue(&self, id: &Value) -> bool { !self.cerrado.load(SeqCst) && !self.cancelados.lock().contains(&id.to_string()) } }

struct Nav { hijo: Child, entra: ChildStdin, sale: mpsc::Receiver<Value>, sig: u64, cual: Value }
impl Nav {
    fn abrir() -> Option<Nav> {
        let (mut c, cual) = navegador()?;
        pedidos::entorno(&mut c, &pedidos::path_propio(), &crate::config::home());
        let mut hijo = c.current_dir(crate::config::home()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).process_group(0).spawn().ok()?;
        let (entra, lee) = (hijo.stdin.take()?, hijo.stdout.take()?);
        let (a, sale) = mpsc::channel();
        std::thread::spawn(move || for l in BufReader::new(lee).lines() { let Ok(l) = l else { return }; if let Ok(v) = serde_json::from_str(&l) && a.send(v).is_err() { return; } });
        Some(Nav { hijo, entra, sale, sig: 0, cual })
    }
    /// Quién es el que está corriendo: su configuración y la huella del programa, y cómo se escribiría.
    /// Se lee del proceso y no del disco: mientras corre, Linux no deja modificar ese archivo.
    fn identidad(&self) -> Option<(String, String)> {
        use blake2::{Blake2b512, Digest};
        let exe = format!("/proc/{}/exe", self.hijo.id());
        // Un guion correría dentro de otro programa, y su huella no diría nada.
        if std::fs::read_link(&exe).ok()? != std::fs::canonicalize(self.cual[0].as_str()?).ok()? { return None; }
        let (mut f, mut h, mut b) = (std::fs::File::open(&exe).ok()?, Blake2b512::new(), vec![0u8; 1 << 20]);
        loop { let n = f.read(&mut b).ok()?; if n == 0 { break; } h.update(&b[..n]); }
        let huella: String = h.finalize().iter().take(32).map(|b| format!("{b:02x}")).collect();
        let mut v: Vec<String> = self.cual[2].as_object().into_iter().flatten().map(|(k, v)| format!("{k}={}", v.as_str().unwrap_or_default())).collect();
        v.push(self.cual[0].as_str()?.into());
        v.extend(self.cual[1].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from));
        Some((format!("{huella} {}", self.cual), pedidos::escrita(&v)))
    }
    fn manda(&mut self, v: &Value) -> bool {
        let s = Zeroizing::new(v.to_string() + "\n");
        self.entra.write_all(s.as_bytes()).and_then(|_| self.entra.flush()).is_ok()
    }
    /// `None` si el navegador murió o quien pedía ya no espera.
    fn pedir(&mut self, metodo: &str, params: Value, sigue: &dyn Fn() -> bool) -> Option<Value> {
        self.sig += 1;
        let id = self.sig;
        if !self.manda(&json!({"jsonrpc": "2.0", "id": id, "method": metodo, "params": params})) { return None; }
        loop {
            match self.sale.recv_timeout(Duration::from_millis(150)) {
                Ok(v) if v["id"] == json!(id) => return Some(v),
                Ok(_) => {}
                Err(mpsc::RecvTimeoutError::Timeout) => if !sigue() { return None; },
                Err(_) => return None,
            }
        }
    }
    fn llamar(&mut self, nombre: &str, args: Value, sigue: &dyn Fn() -> bool) -> Option<Result<String, String>> {
        let r = self.pedir("tools/call", json!({"name": nombre, "arguments": args}), sigue)?;
        let t = r["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string();
        Some(if r["error"].is_object() || r["result"]["isError"] == json!(true) { Err(t) } else { Ok(t) })
    }
}
impl Drop for Nav {
    fn drop(&mut self) {
        unsafe { libc::kill(-(self.hijo.id() as i32), libc::SIGKILL) };
        let _ = self.hijo.wait();
    }
}

struct Sesion { cli: UnixStream, vida: Arc<Vida>, proxy: Proxy, pid: i32, cwd: PathBuf, chat: bool, nav: Option<Nav>, saluda: Value, usadas: Vec<Secreto> }

/// Atiende a un agente hasta que se va.
pub fn servir(mut s: UnixStream, pid: i32, cwd: PathBuf, chat: bool, proxy: Proxy) {
    let _ = s.set_read_timeout(None);
    if pedidos::enviar(&mut s, pedidos::LISTO, &[]).is_err() { return; }
    let Ok(lee) = s.try_clone() else { return };
    let vida = Arc::new(Vida::default());
    let (a, llega) = mpsc::channel();
    let v = vida.clone();
    std::thread::spawn(move || {
        for l in BufReader::new(lee).lines() {
            let Ok(l) = l else { break };
            let Ok(m) = serde_json::from_str::<Value>(&l) else { continue };
            // Se mira aquí porque el otro hilo puede estar esperando tu respuesta.
            if m["method"] == json!("notifications/cancelled") { v.cancelados.lock().insert(m["params"]["requestId"].to_string()); continue; }
            if a.send(m).is_err() { break; }
        }
        v.cerrado.store(true, SeqCst);
    });
    let mut x = Sesion { cli: s, vida, proxy, pid, cwd, chat, nav: None, saluda: Value::Null, usadas: vec![] };
    for m in llega { if !x.atender(m) { break; } }
}

/// Se lo pide a la ventana, que sabe de qué terminal es este proceso.
fn orquestar(px: &Proxy, pid: i32, que: &str, a: Value) -> Result<String, String> {
    let (tx, rx) = mpsc::channel();
    px.send_event(Aviso::OrquestaDe(pid, que.into(), a, tx)).map_err(|_| "Terminaluchi se está cerrando")?;
    rx.recv_timeout(Duration::from_secs(30)).unwrap_or(Err("Terminaluchi no respondió".into()))
}
/// Hasta que la sesión termine, se acabe el plazo o quien pregunta se vaya.
pub fn esperar(px: &Proxy, pid: i32, a: Value, plazo: Option<Duration>, sigue: &dyn Fn() -> bool) -> Result<String, String> {
    let desde = Instant::now();
    loop {
        let t = orquestar(px, pid, "esperar", a.clone())?;
        if !t.is_empty() { return Ok(t); }
        if plazo.is_some_and(|p| desde.elapsed() > p) { return Ok(format!("Todavía no termina. {}", orquestar(px, pid, "estado", a)?)); }
        for _ in 0..7 { if !sigue() { return Err("Cancelado".into()); } std::thread::sleep(Duration::from_millis(150)); }
    }
}

impl Sesion {
    fn atender(&mut self, m: Value) -> bool {
        let id = m["id"].clone();
        let metodo = m["method"].as_str().unwrap_or_default().to_string();
        if id.is_null() { return true; }
        let p = m["params"].clone();
        let r = match metodo.as_str() {
            "initialize" => {
                let version = p["protocolVersion"].clone();
                self.saluda = p;
                self.abrir_nav(&id);
                Ok(json!({"protocolVersion": version, "capabilities": {"tools": {}}, "serverInfo": {"name": "terminaluchi-baul", "version": env!("CARGO_PKG_VERSION")}, "instructions": if self.chat { INSTRUCCIONES.to_string() } else { format!("{INSTRUCCIONES}\n\n{}", orquesta::GUIA_TERMINAL) } + &if self.recuerda() { format!("\n\n{}", notas::GUIA_TERMINAL) } else { String::new() }}))
            }
            "ping" => Ok(json!({})),
            "tools/list" => {
                let mut v = self.reenviar("tools/list", json!({}), &id).and_then(|r| r["result"]["tools"].as_array().cloned()).unwrap_or_default();
                let mut t = herramientas(!v.is_empty());
                if self.recuerda() { t.extend(de_memoria()); }
                if !self.chat { t.extend(orquesta::de_terminal()); }
                t.append(&mut v);
                Ok(json!({"tools": t}))
            }
            "tools/call" => {
                let (n, a) = (p["name"].as_str().unwrap_or_default().to_string(), &p["arguments"]);
                let txt = |k: &str| a[k].as_str().unwrap_or_default().to_string();
                match n.as_str() {
                    "memoria_buscar" | "memoria_leer" | "memoria_guardar" if !self.recuerda() => Ok(dicho(Err("Aquí no están las herramientas de la memoria".into()))),
                    "delegar" | "motores" | "estado" | "mensaje" | "detener" if !self.chat => Ok(dicho(orquestar(&self.proxy, self.pid, &n, a.clone()))),
                    "esperar" if !self.chat => { let v = self.vida.clone(); Ok(dicho(esperar(&self.proxy, self.pid, a.clone(), Some(Duration::from_secs(240)), &|| v.sigue(&id)))) }
                    "baul_lista" => Ok(dicho(self.permiso(Que::Lista, &id).map(|r| match r { Respuesta::Lista(s) => s, _ => String::new() }))),
                    "baul_usar" => { let c = a["carpeta"].as_str().map_or_else(|| self.cwd.clone(), |c| self.cwd.join(c)); Ok(dicho(self.usar(txt("nombre"), txt("comando"), c, &id))) }
                    "baul_entrar" => Ok(dicho(self.entrar(txt("nombre"), txt("url"), &id))),
                    "memoria_buscar" | "memoria_leer" => Ok(dicho(notas::leer_desde(&self.cwd, &n, a))),
                    "memoria_guardar" => Ok(dicho(notas::proponer(&self.cwd, a).and_then(|p| self.permiso(Que::Nota(Box::new(p)), &id)).map(|r| match r { Respuesta::Lista(s) => s, _ => String::new() }))),
                    _ => match self.reenviar("tools/call", p.clone(), &id) {
                        Some(r) if r["result"].is_object() => { let mut r = r["result"].clone(); tapar(&mut r, &self.usadas); Ok(r) }
                        Some(r) => { let mut e = r["error"].clone(); tapar(&mut e, &self.usadas); Err(e) }
                        None => Ok(dicho(Err("El navegador no respondió. Se abrirá uno nuevo en la próxima llamada".into()))),
                    },
                }
            }
            _ => Err(json!({"code": -32601, "message": "Método desconocido"})),
        };
        // A lo cancelado no se responde.
        if self.vida.cancelados.lock().remove(&id.to_string()) { return true; }
        let r = match r { Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}), Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": e}) };
        self.cli.write_all((r.to_string() + "\n").as_bytes()).is_ok()
    }
    fn recuerda(&self) -> bool { !self.chat && memoria::encendida() }
    /// Abre el navegador si hace falta. Uno nuevo empieza sin sesiones ni pestañas.
    fn abrir_nav(&mut self, id: &Value) {
        if self.nav.is_some() { return; }
        let Some(mut n) = Nav::abrir() else { return };
        let v = self.vida.clone();
        if n.pedir("initialize", self.saluda.clone(), &|| v.sigue(id)).is_some() && n.manda(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"})) { self.nav = Some(n); }
    }
    fn reenviar(&mut self, metodo: &str, p: Value, id: &Value) -> Option<Value> {
        self.abrir_nav(id);
        let v = self.vida.clone();
        let r = self.nav.as_mut()?.pedir(metodo, p, &|| v.sigue(id));
        // Si solo se canceló, el navegador sigue sirviendo.
        if r.is_none() && v.sigue(id) { self.nav = None; }
        r
    }
    fn permiso(&self, que: Que, id: &Value) -> Result<Respuesta, String> {
        let (responde, r) = mpsc::channel();
        let n = pedidos::nuevo_id();
        if self.proxy.send_event(Aviso::Pide(Box::new(pedidos::Pedido { id: n, pid: self.pid, que, responde }))).is_err() { return Err("Terminaluchi se está cerrando".into()); }
        let hasta = Instant::now() + pedidos::PACIENCIA;
        let e = loop {
            match r.recv_timeout(Duration::from_millis(150)) {
                Ok(Respuesta::No(e)) => return Err(e),
                Ok(x) => return Ok(x),
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err("Terminaluchi no respondió".into()),
                Err(_) if !self.vida.sigue(id) => break "Cancelado",
                Err(_) if Instant::now() >= hasta => break "Nadie respondió en 5 minutos",
                Err(_) => {}
            }
        };
        let _ = self.proxy.send_event(Aviso::Retira(n));
        Err(e.into())
    }

    fn usar(&mut self, nombre: String, comando: String, cwd: PathBuf, id: &Value) -> Result<String, String> {
        let (que, orden) = pedidos::preparar(Pide::Usar { nombre, orden: vec!["sh".into(), "-c".into(), comando], cwd })?;
        let (Some(orden), Respuesta::Si { variable, llave }) = (orden, self.permiso(que, id)?) else { return Err("Respuesta inesperada".into()) };
        self.recordar(&llave);
        let (a, mut b) = UnixStream::pair().map_err(|e| e.to_string())?;
        let corta = b.try_clone().map_err(|e| e.to_string())?;
        std::thread::spawn(move || pedidos::ejecutar(a, orden, &variable, llave));
        let _ = pedidos::enviar(&mut b, pedidos::FIN_ENTRA, &[]);
        let (m, llega) = mpsc::channel();
        std::thread::spawn(move || while let Ok(x) = pedidos::recibir(&mut b) { if m.send(x).is_err() { return; } });
        let mut sale: Vec<u8> = vec![];
        let codigo = loop {
            match llega.recv_timeout(Duration::from_millis(150)) {
                Ok((pedidos::SALE | pedidos::ERROR, x)) => if sale.len() < 2 * SALIDA_MAX { sale.extend(x); },
                Ok((pedidos::FIN, x)) => break x.try_into().map_or(1, i32::from_le_bytes),
                Ok((pedidos::NO, x)) => return Err(String::from_utf8_lossy(&x).into_owned()),
                Ok(_) => {}
                // Al cortar, el comando también se termina.
                Err(mpsc::RecvTimeoutError::Timeout) => if !self.vida.sigue(id) { let _ = corta.shutdown(std::net::Shutdown::Both); return Err("Cancelado".into()); },
                Err(_) => return Err("El comando se cortó".into()),
            }
        };
        let s = String::from_utf8_lossy(&sale);
        let mut r: String = s.chars().take(SALIDA_MAX).collect();
        if r.len() < s.len() { r += "\n[la salida era más larga]"; }
        if codigo != 0 { r += &format!("\n[terminó con código {codigo}]"); }
        Ok(r)
    }
    /// La clave usada se conserva para taparla en las respuestas, también con el Baúl cerrado: la memoria sigue protegida.
    fn recordar(&mut self, s: &Secreto) { crate::sistema::reservado_siempre(); if !self.usadas.contains(s) { self.usadas.push(s.clone()); } }

    fn entrar(&mut self, nombre: String, url: String, id: &Value) -> Result<String, String> {
        if nombre.len() > 80 || crate::boveda::nombre_corto(&nombre) != nombre { return Err("Ese nombre no es válido. Mira los que hay con baul_lista".into()); }
        let sitio = sitio_seguro(&url)?;
        self.abrir_nav(id);
        let (navegador, con) = self.nav.as_ref().ok_or("No hay navegador conectado")?.identidad().ok_or("No se pudo comprobar qué navegador está abierto")?;
        let r = self.permiso(Que::Entrar { nombre, sitio: sitio.clone(), url: claro(&url), navegador, con }, id)?;
        let Respuesta::Cuenta { usuario, clave } = r else { return Err("Respuesta inesperada".into()) };
        self.recordar(&clave);
        let v = self.vida.clone();
        let Some(mut n) = self.nav.take() else { return Err("No hay navegador conectado".into()) };
        // Si se cancela o falla a medias, `n` se suelta aquí y el navegador se cierra con la contraseña adentro.
        let r = entrar(&mut n, &sitio, &url, &usuario, &clave, &|| v.sigue(id)).ok_or("Se interrumpió el inicio de sesión; el navegador se reinició")?;
        self.nav = Some(n);
        let mut t = json!(match &r { Ok(s) | Err(s) => s });
        tapar(&mut t, &self.usadas);
        let t = t.as_str().unwrap_or_default().to_string();
        r.map(|_| t.clone()).map_err(|_| t)
    }
}
fn dicho(r: Result<String, String>) -> Value {
    let (t, e) = match r { Ok(t) => (t, false), Err(t) => (t, true) };
    json!({"content": [{"type": "text", "text": t}], "isError": e})
}

/// Quita de una respuesta las claves usadas, tal cual o como suelen viajar en direcciones, JSON y HTML.
fn tapar(v: &mut Value, claves: &[Secreto]) {
    match v {
        Value::String(s) => for k in claves.iter().filter(|k| k.chars().count() >= 6) {
            for f in formas(k) { if s.contains(f.as_str()) { *s = s.replace(f.as_str(), "•••"); } }
        },
        Value::Array(a) => for x in a { tapar(x, claves); },
        // `data` es una imagen o un PDF en base64.
        Value::Object(o) => for (k, x) in o { if k != "data" { tapar(x, claves); } },
        _ => {}
    }
}
fn formas(k: &str) -> Vec<Secreto> {
    let url = |mas: bool| k.bytes().map(|b| match b { b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(), b' ' if mas => "+".into(), _ => format!("%{b:02X}") }).collect::<String>();
    let en_json = json!(k).to_string();
    let html = k.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    vec![k.to_string(), url(false), url(true), en_json[1..en_json.len() - 1].to_string(), html.replace('"', "&quot;"), html].into_iter().map(Zeroizing::new).collect()
}

fn local(h: &str) -> bool { matches!(h.split(':').next(), Some("localhost" | "127.0.0.1")) }
/// El servidor de una dirección donde se puede escribir una contraseña.
fn sitio_seguro(url: &str) -> Result<String, String> {
    if url.len() > 600 || url.chars().any(|c| c.is_control() || c.is_whitespace() || c == '\\') { return Err("La dirección no es válida".into()); }
    let u = url.to_lowercase();
    let s = servidor(url).filter(|_| u.starts_with("https://") || u.starts_with("http://")).ok_or("La dirección no es válida: escríbela completa, con https://")?;
    if u.starts_with("http://") && !local(&s) { return Err("Esa página no usa https: la contraseña viajaría a la vista".into()); }
    Ok(s)
}
/// «www.lata.com» y «lata.com» son el mismo sitio. Ningún otro subdominio lo es.
pub fn mismo_sitio(a: &str, b: &str) -> bool {
    let n = |s: &str| s.strip_prefix("www.").unwrap_or(s).trim_end_matches(":443").to_string();
    n(a) == n(b)
}

/// Las direcciones exactas donde se puede escribir la contraseña de un sitio.
fn origenes(sitio: &str) -> Vec<String> {
    let b = sitio.strip_prefix("www.").unwrap_or(sitio).trim_end_matches(":443");
    let mut v = vec![format!("https://{b}"), format!("https://www.{b}")];
    if local(b) { v.push(format!("http://{b}")); }
    v
}

/// Escribe y envía. Comprueba el sitio en el mismo paso en que escribe: entre los dos, la página no puede cambiar.
/// La comprobación solo compara con `===`: una página tramposa puede cambiar `replace` o `test`, pero no `location.origin`.
const LLENAR: &str = r#"async (usuario, clave, valen) => {
  const d = o => JSON.stringify(o);
  const seguro = () => { for (let i = 0; i < valen.length; i++) if (valen[i] === location.origin) return true; return false; };
  if (!seguro()) return d({que: 'otro', sitio: location.origin});
  const ve = e => { if (e.disabled) return false; const c = getComputedStyle(e), b = e.getBoundingClientRect(); return c.display !== 'none' && c.visibility !== 'hidden' && b.width > 0 && b.height > 0; };
  const v = [...document.querySelectorAll('input')].filter(ve);
  const claves = v.filter(e => e.type === 'password');
  const P = claves.find(e => e.autocomplete === 'current-password') || claves.find(e => e.autocomplete !== 'new-password' && (!e.form || [...e.form.elements].filter(x => x.type === 'password' && ve(x)).length === 1));
  if (!P && claves.length) return d({que: 'registro'});
  const texto = v.filter(e => ['text', 'email', 'tel', 'number'].includes(e.type) && (!P || !P.form || e.form === P.form));
  const pinta = e => /user|usuario|mail|correo|login|cedula|identifi/i.test([e.name, e.id, e.autocomplete, e.type, e.placeholder].join(' '));
  const antes = P ? texto.filter(e => e.compareDocumentPosition(P) & Node.DOCUMENT_POSITION_FOLLOWING) : [];
  const U = texto.find(pinta) || antes[antes.length - 1];
  if (!P && !U) return d({que: 'nada'});
  const pone = (e, s) => {
    e.focus();
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(e, s);
    for (const t of ['input', 'change']) e.dispatchEvent(new Event(t, {bubbles: true}));
  };
  if (U) pone(U, usuario);
  if (!seguro()) return d({que: 'otro', sitio: location.origin});
  if (P) pone(P, clave);
  // Muchos sitios encienden el botón un momento después de escribir.
  await new Promise(r => setTimeout(r, 250));
  if (!seguro()) return d({que: 'otro', sitio: location.origin});
  const E = P || U, dice = b => /entrar|iniciar|acceder|ingresar|continuar|siguiente|seguir|log ?in|sign ?in|next|continue/i.test(b.innerText || b.value || '');
  const de = r => { const b = [...r.querySelectorAll('button, input[type=submit]')].filter(b => ve(b) && b.type !== 'reset'); return b.find(b => b.type === 'submit' && dice(b)) || b.find(dice) || b.find(b => b.type === 'submit'); };
  let B = E.form && de(E.form);
  for (let r = E.parentElement; !B && !E.form && r; r = r.parentElement) B = de(r);
  if (B) B.click(); else if (E.form) E.form.requestSubmit(); else for (const t of ['keydown', 'keyup']) E.dispatchEvent(new KeyboardEvent(t, {key: 'Enter', bubbles: true}));
  return d({que: P ? 'todo' : 'usuario'});
}"#;
const MIRAR: &str = r#"(() => {
  const ve = e => { const c = getComputedStyle(e), b = e.getBoundingClientRect(); return c.display !== 'none' && c.visibility !== 'hidden' && b.width > 0 && b.height > 0; };
  const a = [...document.querySelectorAll('[role=alert], .alert, .error, .invalid-feedback, .loginerrors')].filter(ve).map(e => e.innerText.trim()).find(s => s);
  return JSON.stringify({lista: document.readyState === 'complete', clave: [...document.querySelectorAll('input[type=password]')].some(ve), aviso: (a || '').slice(0, 200), base: location.origin + location.pathname, url: location.href, titulo: document.title.slice(0, 120)});
})()"#;

/// `None` si se interrumpió: entonces hay que tirar el navegador.
fn entrar(n: &mut Nav, sitio: &str, url: &str, usuario: &str, clave: &str, sigue: &dyn Fn() -> bool) -> Option<Result<String, String>> {
    let lee = |r: Result<String, String>| r.ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).unwrap_or(Value::Null);
    // Recién abierta: lo que el agente hubiera metido en la página anterior ya no existe. Se pasa por una en blanco
    // porque, si solo cambia lo que va tras el «#», un navegador puede no recargar.
    if n.llamar("browser_navigate", json!({"url": "about:blank"}), sigue)?.is_err() { return None; }
    if let Err(e) = n.llamar("browser_navigate", json!({"url": url}), sigue)? { return Some(Err(format!("No se pudo abrir la página: {e}"))); }
    let mut fin = Err("La página tardó demasiado en responder. Mira con browser_snapshot en qué quedó".to_string());
    let mut ultima = Value::Null;
    'pasos: for _ in 0..2 {
        // Si la página se dibuja sola, los campos pueden tardar un poco.
        let mut r = Value::Null;
        for _ in 0..12 {
            let e = Zeroizing::new(format!("({LLENAR})({}, {}, {})", json!(usuario), json!(clave), json!(origenes(sitio))));
            r = lee(n.llamar("browser_evaluate", json!({"expression": *e, "timeoutMs": 8000}), sigue)?);
            if r["que"] != json!("nada") { break; }
            std::thread::sleep(Duration::from_millis(300));
        }
        match r["que"].as_str() {
            Some("todo" | "usuario") => {}
            Some("otro") => { fin = Err(format!("La página llevó a otro sitio ({}), y esa cuenta es de {sitio}. No se escribió la contraseña", r["sitio"].as_str().unwrap_or("desconocido"))); break; }
            Some("registro") => { fin = Err("Esa página es para crear una cuenta o cambiar la clave, no para iniciar sesión".into()); break; }
            Some("nada") => { fin = Err("No encontré dónde escribir el usuario y la contraseña. Puede que la sesión ya esté iniciada, o que la página de inicio de sesión sea otra".into()); break; }
            _ => { fin = Err("No se pudo llenar el formulario".into()); break; }
        }
        let solo_usuario = r["que"] == json!("usuario");
        for i in 0..40 {
            std::thread::sleep(Duration::from_millis(250));
            ultima = lee(n.llamar("browser_evaluate", json!({"expression": MIRAR}), sigue)?);
            if ultima["lista"] != json!(true) { continue; }
            let hay = ultima["clave"] == json!(true);
            let aviso = ultima["aviso"].as_str().unwrap_or_default().to_string();
            if solo_usuario { if hay { continue 'pasos; } }
            else if !hay { fin = Ok(String::new()); break 'pasos; }
            // Un aviso puede ser de antes de enviar: se le da un momento a la página para cambiar.
            if !aviso.is_empty() && i >= 6 { fin = Err(format!("El sitio no dejó entrar. Dice: «{aviso}»")); break 'pasos; }
            if i >= 24 { fin = Err("El sitio volvió a pedir la contraseña: puede que los datos estén mal o que falte algo, como un captcha".into()); break 'pasos; }
        }
        break;
    }
    // Se recarga siempre: así no queda la contraseña en los campos ni en las variables de la página.
    let u = ultima["url"].as_str().unwrap_or_default();
    let limpia = if formas(clave).iter().any(|f| u.contains(f.as_str())) { &ultima["base"] } else { &ultima["url"] };
    let limpia = limpia.as_str().filter(|u| u.starts_with("http")).unwrap_or(url);
    if n.llamar("browser_navigate", json!({"url": limpia}), sigue)?.is_err() && n.llamar("browser_navigate", json!({"url": "about:blank"}), sigue)?.is_err() { return None; }
    if fin.is_ok() {
        let q = lee(n.llamar("browser_evaluate", json!({"expression": MIRAR}), sigue)?);
        fin = if q["clave"] == json!(true) { Err("El formulario se envió, pero la sesión no quedó iniciada".into()) }
            else { Ok(format!("Formulario enviado; la página ya no pide la contraseña. Estás en {} «{}». Confirma con browser_snapshot que la sesión inició. Si pide un código de verificación, pídeselo a la persona.", q["url"].as_str().unwrap_or_default(), q["titulo"].as_str().unwrap_or_default())) };
    }
    Some(fin)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn solo_sitios_seguros() {
        assert_eq!(sitio_seguro("https://Campus.ejemplo.edu/login?x=1").unwrap(), "campus.ejemplo.edu");
        assert_eq!(sitio_seguro("http://localhost:3000/").unwrap(), "localhost:3000");
        for u in ["http://lata.com", "lata.com", "https://lata.com@malo.com/", "https://malo.com\\@lata.com", "javascript:alert(1)//lata.com", "https://lata.com /", "file:///etc/passwd", "http://localhost.malo.com"] { assert!(sitio_seguro(u).is_err(), "{u}"); }
        assert!(mismo_sitio("www.lata.com", "lata.com") && mismo_sitio("lata.com:443", "lata.com"));
        for b in ["lata.com.malo.com", "malo-lata.com", "api.lata.com", "lata.com:8080", "wwwlata.com"] { assert!(!mismo_sitio("lata.com", b), "{b}"); }
    }
    #[test]
    fn origenes_exactos() {
        assert_eq!(origenes("www.lata.com:443"), ["https://lata.com", "https://www.lata.com"]);
        assert!(origenes("localhost:3000").contains(&"http://localhost:3000".to_string()));
    }
    #[test]
    fn tapa_la_clave_en_las_respuestas() {
        let k = [Zeroizing::new("clave&falsa\"99 ñ".to_string())];
        let mut v = json!({"content": [{"text": "a clave&falsa\"99 ñ b"}, {"text": "u=clave%26falsa%2299%20%C3%B1&x=clave%26falsa%2299+%C3%B1"}, {"text": "{\"p\":\"clave&falsa\\\"99 ñ\"}"}, {"text": "value=\"clave&amp;falsa&quot;99 ñ\""}], "data": "igual"});
        tapar(&mut v, &k);
        assert_eq!(v, json!({"content": [{"text": "a ••• b"}, {"text": "u=•••&x=•••"}, {"text": "{\"p\":\"•••\"}"}, {"text": "value=\"•••\""}], "data": "igual"}));
    }
}
