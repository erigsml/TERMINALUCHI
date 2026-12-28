//! Un agente manejado desde el chat, con la suscripción que ya tiene iniciada en el equipo.
//! Claude Code habla su propio formato por la entrada y la salida; los demás, el protocolo ACP.
use super::consumo::{Cuenta, de_evento};
use super::orquesta::{self, Llave};
use crate::agentes::{self, AGENTES};
use crate::terminal::{Aviso, Proxy};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// Los que se pueden usar en el chat, por su ejecutable, y cómo se abre su ACP. Para sumar otro que lo hable basta una
/// línea: sus modelos, permisos y comandos los dice él. Antes hay que comprobar que pregunte antes de ejecutar algo.
pub const MOTORES: [(&str, &[&str]); 4] = [("claude", &[]), ("grok", &["agent", "stdio"]), ("agy", &["acp"]), ("opencode", &["acp"])];
/// opencode lo permite todo si nadie le dice otra cosa. Aquí pregunta, y lo que se contesta lo decide el modo del chat.
/// La configuración del proyecto no se carga: sus servidores MCP y sus plugins se ejecutarían al abrirlo, sin preguntar.
/// Sus instrucciones, que son solo texto, sí se le pasan.
fn reglas_opencode(cwd: &Path) -> String {
    let raiz = cwd.ancestors().position(|d| d.join(".git").exists()).unwrap_or(0);
    let guias: Vec<PathBuf> = cwd.ancestors().take(raiz + 1).filter_map(|d| ["AGENTS.md", "CLAUDE.md"].iter().map(|n| d.join(n)).find(|p| p.is_file())).collect();
    // «grep» se pregunta: enseñaría lo que dice un .env, y opencode compara sus reglas con lo buscado, no con los archivos.
    let p = json!({"*": "ask", "read": {"*": "allow", "*.env": "ask", "*.env.*": "ask", "*.env.example": "allow"}, "glob": "allow", "list": "allow", "skill": "allow", "question": "deny", format!("{}_memoria_*", orquesta::NOMBRE): "allow"});
    json!({"default_agent": "build", "instructions": guias, "permission": p, "agent": {"build": {"permission": p}}}).to_string()
}
pub fn agente(clave: &str) -> u8 { AGENTES.iter().position(|a| a.bins[0] == clave).unwrap_or(0) as u8 }

#[derive(Debug)]
pub struct Opcion { pub texto: String, pub si: bool, respuesta: Value }
#[derive(Debug)]
pub struct Permiso { pub clave: Value, pub titulo: String, /** Entero: lo que no se ve no se puede autorizar. */ pub detalle: String, pub opciones: Vec<Opcion>, /** Si solo cambia archivos, cuáles. */ pub rutas: Vec<PathBuf>, /** La herramienta que lo pide. */ pub paso: String, /** Es de la propia app: abrir otra sesión, ver cómo va… */ pub propia: bool, /** Usa la memoria: leerla no hace daño, y lo que se guarda lo pregunta la app. */ pub memoria: bool }
#[derive(Debug)]
pub enum Evento {
    /// Ya se le puede hablar. `nueva`: no sabe nada de lo anterior.
    /// Leyó un mensaje que se le mandó a mitad del trabajo.
    Entro(String),
    Listo { nueva: bool, modelos: Vec<(String, String)>, modelo: Option<String> },
    Sesion(String),
    Texto(String),
    /// Lo próximo que diga es otro párrafo.
    Corte,
    Paso { id: String, nombre: String, dato: String },
    Salida { id: String, texto: String, mal: bool },
    Permiso(Permiso),
    /// Ya no hace falta contestar.
    Retira(Value),
    /// Cuánto queda de la suscripción.
    Consumo(Cuenta),
    Plan(String),
    /// Cuánto lleva leído y cuánto le cabe.
    Contexto(u64, u64),
    /// Sus comandos «/», con lo que hace cada uno.
    Comandos(Vec<(String, String)>),
    Fin(Option<String>),
    /// El programa se cerró.
    Cerro(String),
}

/// Escribe otro hilo: si el agente deja de leer, la ventana no se queda esperándolo.
type Entrada = Arc<Mutex<Option<std::sync::mpsc::Sender<Vec<u8>>>>>;
fn escritor(mut s: ChildStdin) -> Entrada {
    let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || for b in rx { if s.write_all(&b).and_then(|_| s.flush()).is_err() { return; } });
    Arc::new(Mutex::new(Some(tx)))
}
fn manda(e: &Entrada, v: &Value) -> bool {
    let mut b = v.to_string().into_bytes();
    b.push(b'\n');
    e.lock().unwrap().as_ref().is_some_and(|s| s.send(b).is_ok())
}

pub struct Motor { pub clave: String, /** Para distinguir sus eventos de los de uno anterior. */ pub turno: u64, proc: Option<Child>, entrada: Entrada, sesion: Arc<Mutex<String>>, claude: bool, /** Su modelo se cambia como un ajuste más. */ ajuste: Arc<AtomicBool>, paradas: Arc<AtomicU64>, /** Ya terminó su programa. */ pub fuera: Arc<AtomicBool>, _llave: Option<Llave> }
static TURNO: AtomicU64 = AtomicU64::new(1);
// Los números de lo que pregunta la app; los primeros son del arranque.
const INICIA: u64 = 1;
const ABRE: u64 = 2;
const MODELO: u64 = 3;
static PEDIDO: AtomicU64 = AtomicU64::new(100);

impl Motor {
    pub fn abrir(panel: u32, clave: &str, cwd: &Path, sesion: Option<&str>, modelo: Option<&str>, auto: bool, mas: &[PathBuf], llave: Option<Llave>, px: Proxy) -> Result<Motor, String> {
        let nombre = AGENTES[agente(clave) as usize].nombre;
        let ruta = agentes::ruta(clave).ok_or_else(|| format!("{nombre} no está instalado"))?;
        if !cwd.is_dir() { return Err(format!("La carpeta {} ya no existe", cwd.display())); }
        let claude = clave == "claude";
        let mut c = crate::sistema::orden(&ruta.to_string_lossy());
        if claude {
            c.args(["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--include-partial-messages", "--replay-user-messages", "--permission-prompt-tool", "stdio", "--permission-mode", if auto { "auto" } else { "manual" }, "--disallowedTools", "AskUserQuestion"]);
            if let (Some(k), Some(p)) = (&llave, llave.as_ref().and_then(orquesta::para_claude)) { let (n, v) = k.variable(); c.env(n, v).arg("--mcp-config").arg(p); }
            // Con `-p` la extensión de Chrome no se conecta sola, aunque esté activada: hay que pedirla.
            // Solo en los chats de la persona: la llave de una sesión que abrió otro agente solo sirve para la memoria, no para su navegador.
            if llave.as_ref().is_some_and(Llave::de_la_persona) && super::NAVEGADOR.load(Relaxed) { c.arg("--chrome"); }
            if let Some(m) = modelo { c.args(["--model", m]); }
            if let Some(s) = sesion { c.args(["--resume", s]); }
            for d in mas { c.arg("--add-dir").arg(d); }
            // Si Terminaluchi se abrió desde un Claude Code, este no es parte de aquel.
            for v in ["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT", "CLAUDE_CODE_SESSION_ID"] { c.env_remove(v); }
        } else {
            c.args(MOTORES.iter().find(|m| m.0 == clave).map_or(&[][..], |m| m.1));
            // No está probado que Antigravity acepte servidores por ACP: usa la orden `memoria`, que necesita la llave.
            if let Some(k) = llave.as_ref().filter(|_| clave == "agy") { let (n, v) = k.variable(); c.env(n, v); }
            if clave == "opencode" { c.env("OPENCODE_DISABLE_PROJECT_CONFIG", "1").env("OPENCODE_CONFIG_CONTENT", reglas_opencode(cwd)); }
        }
        // Con su propio grupo, al cerrarlo se cierra también lo que haya abierto.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut c, 0);
        let mut p = c.current_dir(cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("No se pudo abrir {nombre}: {e}"))?;
        let turno = TURNO.fetch_add(1, Relaxed);
        let entrada: Entrada = escritor(p.stdin.take().unwrap());
        let ses = Arc::new(Mutex::new(sesion.unwrap_or_default().to_string()));
        let (sal, err) = (p.stdout.take().unwrap(), p.stderr.take().unwrap());
        let queja = Arc::new(Mutex::new(String::new()));
        let ajuste = Arc::new(AtomicBool::new(false));
        let q = queja.clone();
        let oye = std::thread::Builder::new().name("queja".into()).spawn(move || {
            for l in BufReader::new(err).split(b'\n').map_while(Result::ok) { let l = String::from_utf8_lossy(&l).trim().to_string(); if !l.is_empty() { *q.lock().unwrap() = l.chars().take(400).collect(); } }
        });
        let mut o = Oyente { claude, cwd: cwd.to_string_lossy().into(), retoma: sesion.map(String::from), modelo: modelo.map(String::from), entrada: entrada.clone(), mcp: llave.as_ref().filter(|_| clave != "agy").map_or(json!([]), Llave::acp), sesion: ses.clone(), dichos: HashSet::new(), mensaje: String::new(), caben: vec![], ajuste: ajuste.clone() };
        if claude { manda(&entrada, &json!({"type": "control_request", "request_id": "inicio", "request": {"subtype": "initialize"}})); }
        else { manda(&entrada, &json!({"jsonrpc": "2.0", "id": INICIA, "method": "initialize", "params": {"protocolVersion": 1, "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false}, "clientInfo": {"name": "terminaluchi", "version": env!("CARGO_PKG_VERSION")}}})); }
        std::thread::Builder::new().name("motor".into()).spawn(move || {
            for l in BufReader::new(sal).split(b'\n').map_while(Result::ok) {
                let Ok(d) = serde_json::from_slice::<Value>(&l) else { continue };
                let mut v = vec![];
                if o.claude { o.de_claude(&d, &mut v) } else { o.de_acp(&d, &mut v) }
                for e in v { if px.send_event(Aviso::Charla(panel, turno, Box::new(e))).is_err() { return; } }
            }
            if let Ok(h) = oye { let _ = h.join(); }
            let _ = px.send_event(Aviso::Charla(panel, turno, Box::new(Evento::Cerro(queja.lock().unwrap().clone()))));
        }).map_err(|e| e.to_string())?;
        Ok(Motor { clave: clave.into(), turno, proc: Some(p), entrada, sesion: ses, claude, ajuste, paradas: Default::default(), fuera: Default::default(), _llave: llave })
    }
    pub fn pid(&self) -> Option<i32> { self.proc.as_ref().map(|p| p.id() as i32) }
    /// Las fotos se preparan en otro hilo; si mientras tanto se detiene, ya no se manda.
    pub fn decir(&self, panel: u32, t: String, fotos: Vec<PathBuf>, seña: Option<String>, px: Proxy) {
        let (e, ses, claude, vez, turno) = (self.entrada.clone(), self.sesion.clone(), self.claude, self.paradas.clone(), self.turno);
        let antes = vez.load(Relaxed);
        std::thread::spawn(move || {
            let mut v = vec![];
            for f in fotos {
                // Una que no se pueda leer igual va nombrada en el texto.
                let Some((tipo, b)) = preparar_foto(&f) else { continue };
                v.push(if claude { json!({"type": "image", "source": {"type": "base64", "media_type": tipo, "data": b}}) } else { json!({"type": "image", "mimeType": tipo, "data": b}) });
            }
            v.push(json!({"type": "text", "text": t}));
            if vez.load(Relaxed) != antes { let _ = px.send_event(Aviso::Charla(panel, turno, Box::new(Evento::Fin(None)))); return; }
            if claude { let mut d = json!({"type": "user", "message": {"role": "user", "content": v}}); if let Some(s) = seña { d["uuid"] = s.into(); } manda(&e, &d); }
            else { let s = ses.lock().unwrap().clone(); manda(&e, &json!({"jsonrpc": "2.0", "id": PEDIDO.fetch_add(1, Relaxed), "method": "session/prompt", "params": {"sessionId": s, "prompt": v}})); }
        });
    }
    pub fn poner_modelo(&self, m: &str) {
        if self.claude { manda(&self.entrada, &json!({"type": "control_request", "request_id": format!("modelo-{}", PEDIDO.fetch_add(1, Relaxed)), "request": {"subtype": "set_model", "model": m}})); }
        else { manda(&self.entrada, &poner_modelo(&self.sesion.lock().unwrap(), m, self.ajuste.load(Relaxed))); }
    }
    /// Que Claude decida solo lo rutinario. Los otros no tienen algo así: lo que pregunten lo contesta la app.
    pub fn poner_auto(&self, si: bool) { if self.claude { manda(&self.entrada, &json!({"type": "control_request", "request_id": format!("modo-{}", PEDIDO.fetch_add(1, Relaxed)), "request": {"subtype": "set_permission_mode", "mode": if si { "auto" } else { "default" }}})); } }
    pub fn parar(&self, p: Option<&Permiso>) {
        self.paradas.fetch_add(1, Relaxed);
        if let Some(p) = p {
            let r = if self.claude { json!({"behavior": "deny", "message": "La persona detuvo la tarea.", "interrupt": true}) } else { json!({"outcome": {"outcome": "cancelled"}}) };
            self.contestar(&p.clave, r);
        }
        if self.claude { manda(&self.entrada, &json!({"type": "control_request", "request_id": format!("para-{}", PEDIDO.fetch_add(1, Relaxed)), "request": {"subtype": "interrupt"}})); }
        else { manda(&self.entrada, &json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": *self.sesion.lock().unwrap()}})); }
    }
    pub fn negar(&self, p: &Permiso) { let n = p.opciones.iter().position(|o| !o.si); if let Some(i) = n { self.responder(p, i); } else { self.contestar(&p.clave, json!({"outcome": {"outcome": "cancelled"}})); } }
    pub fn responder(&self, p: &Permiso, i: usize) { if let Some(o) = p.opciones.get(i) { self.contestar(&p.clave, o.respuesta.clone()); } }
    fn contestar(&self, clave: &Value, r: Value) {
        if self.claude { manda(&self.entrada, &json!({"type": "control_response", "response": {"subtype": "success", "request_id": clave, "response": r}})); }
        else { manda(&self.entrada, &json!({"jsonrpc": "2.0", "id": clave, "result": r})); }
    }
}
/// ACP tiene dos formas: la de antes, con su propia orden, y la de ahora, donde el modelo es uno de los ajustes de la sesión.
fn poner_modelo(sesion: &str, m: &str, ajuste: bool) -> Value {
    if ajuste { return json!({"jsonrpc": "2.0", "id": MODELO, "method": "session/set_config_option", "params": {"sessionId": sesion, "configId": "model", "value": m}}); }
    json!({"jsonrpc": "2.0", "id": MODELO, "method": "session/set_model", "params": {"sessionId": sesion, "modelId": m}})
}
/// Cierra un programa que no quiso irse. En Windows, `kill` dejaría vivo lo que él abrió.
pub fn tirar(p: &mut Child) {
    #[cfg(windows)]
    let _ = crate::sistema::orden("taskkill").args(["/T", "/F", "/PID", &p.id().to_string()]).output();
    let _ = p.kill();
    let _ = p.wait();
}
impl Drop for Motor {
    fn drop(&mut self) {
        // Sin entrada, todos se cierran solos; si no, se insiste.
        self.entrada.lock().unwrap().take();
        let Some(mut p) = self.proc.take() else { return };
        #[cfg(unix)]
        unsafe { libc::killpg(p.id() as i32, libc::SIGTERM); }
        let fuera = self.fuera.clone();
        std::thread::spawn(move || {
            for _ in 0..30 { if matches!(p.try_wait(), Ok(Some(_)) | Err(_)) { fuera.store(true, Relaxed); return; } std::thread::sleep(std::time::Duration::from_millis(100)); }
            #[cfg(unix)]
            unsafe { libc::killpg(p.id() as i32, libc::SIGKILL); }
            tirar(&mut p);
            fuera.store(true, Relaxed);
        });
    }
}

/// Lo más grande que aprovechan los modelos; más que eso solo gasta.
const LADO: u32 = 1568;
fn preparar_foto(p: &Path) -> Option<(&'static str, String)> {
    let i = crate::sistema::derecha(p)?;
    let i = if i.width().max(i.height()) > LADO { i.resize(LADO, LADO, image::imageops::FilterType::Triangle) } else { i };
    let mut b = std::io::Cursor::new(vec![]);
    // Una captura se lee mejor en PNG; una foto, o algo que pese demasiado, va en JPG.
    let png = i.color().has_alpha() || !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg"));
    if png { i.write_to(&mut b, image::ImageFormat::Png).ok()?; }
    let png = png && b.get_ref().len() < 3 << 20;
    if !png { b = Default::default(); i.to_rgb8().write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, 88)).ok()?; }
    Some((if png { "image/png" } else { "image/jpeg" }, base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b.into_inner())))
}

/// Traduce lo que dice cada uno a lo mismo para todos.
struct Oyente { claude: bool, cwd: String, retoma: Option<String>, modelo: Option<String>, entrada: Entrada, /** Lo que la app le ofrece por MCP. */ mcp: Value, sesion: Arc<Mutex<String>>, /** Mensajes de Claude que ya llegaron por partes. */ dichos: HashSet<String>, mensaje: String, /** Lo que le cabe a cada modelo de Grok, y el que se usa. */ caben: Vec<(String, u64)>, ajuste: Arc<AtomicBool> }
impl Oyente {
    fn de_claude(&mut self, d: &Value, v: &mut Vec<Evento>) {
        if let Some(s) = d["session_id"].as_str().filter(|s| !s.is_empty()) {
            let mut g = self.sesion.lock().unwrap();
            if *g != s { *g = s.into(); v.push(Evento::Sesion(s.into())); }
        }
        // Lo que hacen sus subagentes no es parte de la conversación.
        if d["parent_tool_use_id"].is_string() { return; }
        match d["type"].as_str().unwrap_or_default() {
            "control_response" if d["response"]["request_id"] == "inicio" => {
                let modelos = d["response"]["response"]["models"].as_array().into_iter().flatten().filter_map(|m| Some((m["value"].as_str()?.into(), m["displayName"].as_str()?.into()))).collect();
                v.push(Evento::Listo { nueva: self.retoma.is_none(), modelos, modelo: self.modelo.clone().or(Some("default".into())) });
                v.push(Evento::Comandos(comandos(&d["response"]["response"]["commands"])));
            }
            "stream_event" => {
                let e = &d["event"];
                match e["type"].as_str().unwrap_or_default() {
                    "message_start" => self.mensaje = e["message"]["id"].as_str().unwrap_or_default().into(),
                    "content_block_start" if e["content_block"]["type"] == "text" => v.push(Evento::Corte),
                    "content_block_delta" => if let Some(t) = e["delta"]["text"].as_str() { self.dichos.insert(self.mensaje.clone()); v.push(Evento::Texto(t.into())); },
                    _ => {}
                }
            }
            "assistant" => for x in d["message"]["content"].as_array().into_iter().flatten() {
                match x["type"].as_str() {
                    // Las respuestas de los comandos con «/» llegan de una vez.
                    Some("text") if !self.dichos.contains(d["message"]["id"].as_str().unwrap_or_default()) => { v.push(Evento::Corte); v.push(Evento::Texto(texto(&x["text"]))); }
                    Some("tool_use") => v.push(Evento::Paso { id: cadena(&x["id"]), nombre: corto(x["name"].as_str().unwrap_or_default()), dato: dato(&x["input"]) }),
                    _ => {}
                }
            },
            "user" if d["isReplay"] == true => if let Some(s) = d["uuid"].as_str() { v.push(Evento::Entro(s.into())); },
            "user" => for x in d["message"]["content"].as_array().into_iter().flatten().filter(|x| x["type"] == "tool_result") {
                v.push(Evento::Salida { id: cadena(&x["tool_use_id"]), texto: texto(&x["content"]), mal: x["is_error"] == true });
            },
            "control_request" if d["request"]["subtype"] == "can_use_tool" => v.push(Evento::Permiso(permiso_claude(&d["request_id"], &d["request"]))),
            "control_request" => { manda(&self.entrada, &json!({"type": "control_response", "response": {"subtype": "error", "request_id": d["request_id"], "error": "No disponible"}})); }
            "rate_limit_event" => v.push(Evento::Consumo(de_evento(&d["rate_limit_info"]))),
            "control_cancel_request" => v.push(Evento::Retira(d["request_id"].clone())),
            "result" => {
                self.dichos.clear();
                // La última vuelta dice cuánto ocupa la conversación; el modelo principal es el que más leyó.
                let n = |q: &Value, k: &str| q[k].as_u64().unwrap_or(0);
                let u = d["usage"]["iterations"].as_array().and_then(|i| i.last());
                let cabe = d["modelUsage"].as_object().and_then(|m| m.values().max_by_key(|q| n(q, "cacheReadInputTokens") + n(q, "inputTokens") + n(q, "cacheCreationInputTokens"))).map_or(0, |q| n(q, "contextWindow"));
                if let Some(u) = u { v.push(Evento::Contexto(["input_tokens", "output_tokens", "cache_read_input_tokens", "cache_creation_input_tokens"].iter().map(|k| n(u, k)).sum(), cabe)); }
                v.push(Evento::Fin((d["is_error"] == true).then(|| { let t = texto(&d["result"]); if t.is_empty() { d["errors"][0].as_str().unwrap_or("No pudo terminar").into() } else { t } }))); }
            _ => {}
        }
    }
    fn de_acp(&mut self, d: &Value, v: &mut Vec<Evento>) {
        let pide = |id: u64, m: &str, p: Value| manda(&self.entrada, &json!({"jsonrpc": "2.0", "id": id, "method": m, "params": p}));
        if let Some(m) = d["method"].as_str() {
            match m {
                "_x.ai/settings/update" => { fn busca(v: &Value) -> Option<&str> { v["subscription_tier_display"].as_str().or_else(|| v.as_object()?.values().find_map(busca)) } if let Some(p) = busca(&d["params"]) { v.push(Evento::Plan(p.into())); } }
                "session/update" => self.novedad(&d["params"]["update"], v),
                "session/request_permission" => v.push(Evento::Permiso(permiso_acp(&d["id"], &d["params"]))),
                _ if !d["id"].is_null() => { manda(&self.entrada, &json!({"jsonrpc": "2.0", "id": d["id"], "error": {"code": -32601, "message": "No disponible"}})); }
                _ => {}
            }
            return;
        }
        let falla = d["error"].is_object().then(|| { let e = &d["error"]; e["data"]["message"].as_str().or(e["data"].as_str()).or(e["message"].as_str()).unwrap_or("Error desconocido").to_string() });
        match d["id"].as_u64() {
            Some(INICIA) if falla.is_none() => {
                // Retomar no repite lo ya dicho.
                if let Some(s) = self.retoma.as_ref().filter(|_| d["result"]["agentCapabilities"]["sessionCapabilities"]["resume"].is_object()) { pide(ABRE, "session/resume", json!({"sessionId": s, "cwd": self.cwd, "mcpServers": self.mcp})); }
                else { self.retoma = None; pide(ABRE, "session/new", json!({"cwd": self.cwd, "mcpServers": self.mcp})); }
            }
            Some(ABRE) if falla.is_some() && self.retoma.is_some() => { self.retoma = None; pide(ABRE, "session/new", json!({"cwd": self.cwd, "mcpServers": self.mcp})); }
            Some(ABRE) if falla.is_none() => {
                let r = &d["result"];
                if let Some(s) = r["sessionId"].as_str() { *self.sesion.lock().unwrap() = s.into(); v.push(Evento::Sesion(s.into())); }
                let mut modelos: Vec<(String, String)> = r["models"]["availableModels"].as_array().into_iter().flatten().filter_map(|m| Some((m["modelId"].as_str()?.into(), m["name"].as_str()?.into()))).collect();
                let q = r["configOptions"].as_array().into_iter().flatten().find(|q| q["id"] == "model").filter(|_| modelos.is_empty());
                if let Some(q) = q { self.ajuste.store(true, Relaxed); modelos = q["options"].as_array().into_iter().flatten().filter_map(|m| Some((m["value"].as_str()?.into(), m["name"].as_str()?.into()))).collect(); }
                self.caben = r["models"]["availableModels"].as_array().into_iter().flatten().filter_map(|m| Some((m["modelId"].as_str()?.into(), m["_meta"]["totalContextTokens"].as_u64()?))).collect();
                if let Some(p) = r["_meta"]["antigravity"]["tier"]["name"].as_str() { v.push(Evento::Plan(p.into())); }
                let mut modelo = r["models"]["currentModelId"].as_str().or_else(|| q?["currentValue"].as_str()).map(String::from);
                if let Some(m) = self.modelo.take().filter(|m| modelo.as_ref() != Some(m) && modelos.iter().any(|x| x.0 == *m)) { manda(&self.entrada, &poner_modelo(&self.sesion.lock().unwrap(), &m, self.ajuste.load(Relaxed))); modelo = Some(m); }
                v.push(Evento::Listo { nueva: self.retoma.is_none(), modelos, modelo });
            }
            Some(INICIA | ABRE) => v.push(Evento::Fin(falla)),
            Some(MODELO) => if let Some(f) = falla { v.push(Evento::Corte); v.push(Evento::Texto(format!("No se pudo cambiar el modelo: {f}"))); },
            Some(_) => {
                let m = &d["result"]["_meta"];
                if let (Some(n), Some(c)) = (m["totalTokens"].as_u64(), self.caben.iter().find(|c| m["modelId"] == c.0.as_str())) { v.push(Evento::Contexto(n, c.1)); }
                v.push(Evento::Fin(falla.or_else(|| match d["result"]["stopReason"].as_str() { Some("refusal") => Some("No quiso seguir con esto".into()), Some("max_tokens" | "max_turn_requests") => Some("Llegó a su límite para una sola respuesta".into()), _ => None })));
            }
            None => {}
        }
    }
    fn novedad(&mut self, u: &Value, v: &mut Vec<Evento>) {
        match u["sessionUpdate"].as_str().unwrap_or_default() {
            "agent_message_chunk" => if let Some(t) = u["content"]["text"].as_str() { v.push(Evento::Texto(t.into())); },
            "tool_call" => { v.push(Evento::Paso { id: cadena(&u["toolCallId"]), nombre: nombre_acp(u), dato: dato_acp(u) }); self.termino(u, v); }
            "tool_call_update" => {
                // Algunos anuncian el paso antes de saber qué van a hacer.
                if matches!(u["status"].as_str(), Some("pending" | "in_progress")) && u["kind"].is_string() && !dato(&u["rawInput"]).is_empty() { v.push(Evento::Paso { id: cadena(&u["toolCallId"]), nombre: nombre_acp(u), dato: dato_acp(u) }); }
                self.termino(u, v);
            }
            "usage_update" => if let (Some(a), Some(b)) = (u["used"].as_u64().filter(|n| *n > 0), u["size"].as_u64()) { v.push(Evento::Contexto(a, b)); },
            "available_commands_update" => v.push(Evento::Comandos(comandos(&u["availableCommands"]))),
            _ => {}
        }
    }
    fn termino(&self, u: &Value, v: &mut Vec<Evento>) {
        let mal = match u["status"].as_str() { Some("completed") => false, Some("failed") => true, _ => return };
        let t = partes(&u["content"]);
        let t = if t.trim().is_empty() { let o = &u["rawOutput"]; o.as_str().or(o["output_for_prompt"].as_str()).or(o["output"].as_str()).unwrap_or_default().into() } else { t };
        v.push(Evento::Salida { id: cadena(&u["toolCallId"]), texto: t, mal });
    }
}
fn comandos(v: &Value) -> Vec<(String, String)> { v.as_array().into_iter().flatten().filter_map(|c| Some((c["name"].as_str()?.trim_start_matches('/').into(), c["description"].as_str().unwrap_or_default().lines().next().unwrap_or_default().chars().take(160).collect()))).collect() }
fn cadena(v: &Value) -> String { v.as_str().unwrap_or_default().into() }
fn corto(n: &str) -> String { n.rsplit("__").next().unwrap_or(n).into() }
fn texto(c: &Value) -> String { match c { Value::String(s) => s.clone(), Value::Array(v) => v.iter().filter_map(|x| x["text"].as_str()).collect::<Vec<_>>().join("\n"), _ => String::new() } }
fn partes(c: &Value) -> String { c.as_array().into_iter().flatten().filter_map(|x| x["content"]["text"].as_str()).collect::<Vec<_>>().join("\n") }
const DATOS: [&str; 18] = ["command", "CommandLine", "file_path", "filePath", "path", "target_file", "AbsolutePath", "TargetFile", "pattern", "Query", "query", "url", "Url", "description", "prompt", "titulo", "consulta", "code"];
fn dato(i: &Value) -> String { DATOS.iter().find_map(|k| i[*k].as_str()).unwrap_or_default().lines().next().unwrap_or_default().chars().take(400).collect() }
fn nombre_acp(u: &Value) -> String {
    match u["kind"].as_str().or(u["_meta"]["x.ai/tool"]["kind"].as_str()) {
        Some("execute") => "Comando", Some("read") => "Leer", Some("edit") => "Editar", Some("delete") => "Borrar", Some("move") => "Mover", Some("search") => "Buscar", Some("fetch") => "Web", Some("think") => "Pensar",
        _ => return u["name"].as_str().or(u["title"].as_str()).map(corto).unwrap_or_else(|| "Herramienta".into()),
    }.into()
}
fn dato_acp(u: &Value) -> String { let d = dato(&u["rawInput"]); if d.is_empty() { cadena(&u["title"]).chars().take(400).collect() } else { d } }

/// Un cambio de texto, con lo que se quita y lo que se pone.
fn cambio(s: &mut String, ruta: &str, antes: &str, luego: &str) {
    s.push_str(ruta);
    for l in antes.lines() { s.push_str("\n- "); s.push_str(l); }
    for l in luego.lines() { s.push_str("\n+ "); s.push_str(l); }
}
/// Todo lo que se va a hacer, sin resumir.
fn detalle(i: &Value) -> String {
    let mut s = String::new();
    let k = |k: &str| i[k].as_str();
    // Si trae algo más que lo que se sabe mostrar, se enseña tal cual.
    let solo = |v: &[&str]| i.as_object().is_some_and(|o| o.keys().all(|k| v.contains(&k.as_str())));
    if let Some(c) = k("command").filter(|_| solo(&["command", "description", "timeout", "variant", "is_background"])) { return c.into(); }
    // opencode dice además en qué carpeta.
    if let (Some(c), Some(d)) = (k("command").filter(|_| solo(&["command", "description", "cwd"])), k("cwd")) { return format!("{c}\n\nen {d}"); }
    if let Some(c) = k("code").filter(|_| solo(&["code"])) { return c.into(); }
    if let Some(c) = k("CommandLine").filter(|_| solo(&["CommandLine", "WaitMsBeforeAsync", "toolSummary", "toolAction"])) { return c.into(); }
    if let (Some(p), Some(a), Some(b)) = (k("file_path"), k("old_string"), k("new_string")) { if solo(&["file_path", "old_string", "new_string", "replace_all"]) { cambio(&mut s, p, a, b); if i["replace_all"] == true { s.push_str("\n(en todos los sitios donde aparece)"); } return s; } }
    if let (Some(p), Some(b)) = (k("file_path"), k("content")) { if solo(&["file_path", "content"]) { cambio(&mut s, p, "", b); return s; } }
    serde_json::to_string_pretty(i).unwrap_or_default()
}
pub const EDITA: &str = "Sí, y los demás cambios de archivos en esta carpeta";
fn permiso_claude(clave: &Value, r: &Value) -> Permiso {
    let (i, n) = (&r["input"], r["tool_name"].as_str().unwrap_or_default());
    let titulo = match n { "Bash" => "ejecutar un comando".into(), "Edit" | "NotebookEdit" => "cambiar un archivo".into(), "Write" => "escribir un archivo".into(), "WebFetch" => "abrir una página".into(), "ExitPlanMode" => "empezar con este plan".into(), _ => format!("usar {}", corto(n)) };
    let mut opciones = vec![Opcion { texto: "Sí".into(), si: true, respuesta: json!({"behavior": "allow", "updatedInput": i}) }];
    // Lo que se recuerda vale solo para este chat y nunca se escribe en la configuración de Claude.
    let todo: Vec<Value> = r["permission_suggestions"].as_array().into_iter().flatten().filter(|s| s["type"] == "addRules" && s["behavior"] == "allow" || s["type"] == "setMode" && s["mode"] == "acceptEdits").map(|s| { let mut s = s.clone(); s["destination"] = "session".into(); s }).collect();
    // «Todos los cambios» lo lleva la app, que solo acepta los de su carpeta: el modo de Claude también dejaría borrar y mover.
    let edita = todo.iter().any(|s| s["type"] == "setMode");
    let v: Vec<Value> = todo.into_iter().filter(|s| s["type"] == "addRules").collect();
    let mut largo = String::new();
    if edita { opciones.push(Opcion { texto: EDITA.into(), si: true, respuesta: json!({"behavior": "allow", "updatedInput": i}) }); }
    else if !v.is_empty() {
        let reglas: Vec<String> = v.iter().flat_map(|s| s["rules"].as_array().into_iter().flatten()).map(|r| { let h = corto(r["toolName"].as_str().unwrap_or_default()); match r["ruleContent"].as_str() { Some(c) if h == "Bash" => c.into(), Some(c) => format!("{h}({c})"), None => format!("{h}, lo que sea") } }).collect();
        // Si no cabe en el botón, se lee entero junto a lo que pide.
        let t = if reglas.len() == 1 && reglas[0].chars().count() <= 48 { format!("Sí, y siempre en este chat: {}", reglas[0]) } else { largo = format!("\n\nCon «Sí, y siempre» se permite en este chat:\n{}", reglas.join("\n")); "Sí, y siempre en este chat".into() };
        opciones.push(Opcion { texto: t, si: true, respuesta: json!({"behavior": "allow", "updatedInput": i, "updatedPermissions": v}) });
    }
    opciones.push(Opcion { texto: "No".into(), si: false, respuesta: json!({"behavior": "deny", "message": "La persona no lo autorizó. Pregúntale cómo seguir."}) });
    Permiso { clave: clave.clone(), titulo, detalle: if n == "ExitPlanMode" { cadena(&i["plan"]) } else { detalle(i) } + &largo, paso: cadena(&r["tool_use_id"]), propia: n.strip_prefix("mcp__").and_then(|n| n.strip_prefix(orquesta::NOMBRE)).is_some_and(|n| n.starts_with("__")), memoria: n.strip_prefix("mcp__").and_then(|n| n.strip_prefix(orquesta::NOMBRE)).is_some_and(|n| matches!(n, "__memoria_buscar" | "__memoria_leer" | "__memoria_guardar")), opciones, rutas: if matches!(n, "Edit" | "Write" | "MultiEdit" | "NotebookEdit") { ["file_path", "notebook_path"].iter().filter_map(|k| i[*k].as_str()).map(PathBuf::from).collect() } else if n.ends_with("__delegar") { orquesta::carpeta(&i["carpeta"]).into_iter().collect() } else { vec![] } }
}
fn traducir(s: &str) -> String {
    for (a, b) in [("Yes, and don't ask again for ", "Sí, y no preguntar más por "), ("No, and don't ask again for ", "No, y no preguntar más por ")] {
        if let Some(q) = s.replace('’', "'").strip_prefix(a) { return format!("{b}{}", match q { "bash commands" => "comandos", "this command" => "este comando", "edits" | "file edits" => "cambios de archivos", q => q }); }
    }
    match s { "Always allow" | "Allow always" => "Sí, siempre".into(), "Always reject" | "Reject always" | "Always deny" => "No, nunca".into(), _ => s.into() }
}
fn permiso_acp(clave: &Value, p: &Value) -> Permiso {
    let u = &p["toolCall"];
    let titulo = match u["kind"].as_str() { Some("execute") => "ejecutar un comando".into(), Some("edit") => "cambiar un archivo".into(), Some("delete") => "borrar un archivo".into(), Some("move") => "mover un archivo".into(), Some("read") => "leer un archivo".into(), Some("fetch") => "abrir una página".into(), _ => format!("usar {}", nombre_acp(u)) };
    let mut det = String::new();
    for c in u["content"].as_array().into_iter().flatten().filter(|c| c["type"] == "diff") { if !det.is_empty() { det.push('\n'); } cambio(&mut det, c["path"].as_str().unwrap_or_default(), c["oldText"].as_str().unwrap_or_default(), c["newText"].as_str().unwrap_or_default()); }
    // Con un cambio a la vista, lo demás que traiga la petición también se enseña.
    const SABIDAS: [&str; 26] = ["file_path", "filePath", "oldString", "newString", "replaceAll", "path", "target_file", "TargetFile", "AbsolutePath", "old_string", "new_string", "content", "contents", "CodeContent", "TargetContent", "ReplacementContent", "ReplacementChunks", "replace_all", "Overwrite", "variant", "description", "Description", "instructions", "Instruction", "toolSummary", "toolAction"];
    let extra: serde_json::Map<String, Value> = u["rawInput"].as_object().into_iter().flatten().filter(|(k, _)| !SABIDAS.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
    let raro = extra.contains_key("command") || extra.contains_key("CommandLine");
    if !det.is_empty() && !extra.is_empty() { det = format!("{}\n\n{det}", serde_json::to_string_pretty(&extra).unwrap_or_default()); }
    if det.is_empty() { det = if u["rawInput"].is_null() { cadena(&u["title"]) } else { detalle(&u["rawInput"]) }; }
    let opciones = p["options"].as_array().into_iter().flatten().map(|o| {
        let k = o["kind"].as_str().unwrap_or_default();
        // «Siempre» significa algo distinto en cada uno: se dice lo mismo que él, en español si se sabe.
        let texto = match k { "allow_once" => "Sí".into(), "reject_once" => "No".into(), _ => traducir(&cadena(&o["name"])) };
        Opcion { texto, si: k.starts_with("allow"), respuesta: json!({"outcome": {"outcome": "selected", "optionId": o["optionId"]}}) }
    }).collect::<Vec<_>>();
    let (si, no): (Vec<_>, Vec<_>) = opciones.into_iter().partition(|o| o.si);
    let mut opciones: Vec<Opcion> = si.into_iter().chain(no).collect();
    opciones.sort_by_key(|o| match o.texto.as_str() { "Sí" => 0, "No" => 2, _ => 1 });
    let rutas = if u["kind"] == "edit" && !raro { u["content"].as_array().into_iter().flatten().chain(u["locations"].as_array().into_iter().flatten()).filter_map(|c| c["path"].as_str()).map(PathBuf::from).collect() } else { vec![] };
    Permiso { clave: clave.clone(), titulo, detalle: det, opciones, rutas, paso: cadena(&u["toolCallId"]), propia: false, memoria: u["kind"] == "execute" && u["rawInput"].as_object().is_some_and(|o| match (o.get("command"), o.get("CommandLine")) { (Some(Value::String(c)), None) | (None, Some(Value::String(c))) => crate::memoria::agentes::solo_lee(c, &orquesta::programa()), _ => false }) }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn oyente(claude: bool) -> Oyente { Oyente { claude, cwd: "/x".into(), retoma: None, modelo: None, entrada: Default::default(), mcp: json!([]), sesion: Default::default(), dichos: HashSet::new(), mensaje: String::new(), caben: vec![], ajuste: Default::default() } }
    fn oir(o: &mut Oyente, v: &[Value]) -> Vec<Evento> { let mut r = vec![]; for d in v { if o.claude { o.de_claude(d, &mut r) } else { o.de_acp(d, &mut r) } } r }
    fn dice(v: &[Evento]) -> String { v.iter().filter_map(|e| if let Evento::Texto(t) = e { Some(t.as_str()) } else { None }).collect() }
    #[test]
    fn avisa_de_lo_que_entra_a_mitad() {
        let mut o = oyente(true);
        let v = oir(&mut o, &[
            json!({"type": "user", "uuid": "a", "message": {"content": [{"type": "tool_result", "tool_use_id": "t", "content": "x"}]}}),
            json!({"type": "user", "uuid": "b", "isReplay": true, "message": {"content": [{"type": "text", "text": "cambio"}]}}),
            json!({"type": "user", "uuid": "c", "isReplay": true, "parent_tool_use_id": "t", "message": {"content": "de un subagente"}}),
        ]);
        assert!(matches!(&v[..], [Evento::Salida { .. }, Evento::Entro(s)] if s == "b"));
    }
    #[test]
    fn claude_no_se_repite() {
        let mut o = oyente(true);
        let v = oir(&mut o, &[
            json!({"type": "stream_event", "session_id": "s1", "parent_tool_use_id": null, "event": {"type": "message_start", "message": {"id": "m1"}}}),
            json!({"type": "stream_event", "event": {"type": "content_block_start", "content_block": {"type": "text"}}}),
            json!({"type": "stream_event", "event": {"type": "content_block_delta", "delta": {"type": "text_delta", "text": "hola"}}}),
            json!({"type": "assistant", "message": {"id": "m1", "content": [{"type": "text", "text": "hola"}, {"type": "tool_use", "id": "t", "name": "Bash", "input": {"command": "ls\nrm x"}}]}}),
            json!({"type": "assistant", "parent_tool_use_id": "t", "message": {"id": "m9", "content": [{"type": "text", "text": "de un subagente"}]}}),
            json!({"type": "assistant", "message": {"id": "m2", "content": [{"type": "text", "text": "!"}]}}),
            json!({"type": "result", "is_error": false}),
        ]);
        assert_eq!(dice(&v), "hola!");
        assert!(matches!(&v[0], Evento::Sesion(s) if s == "s1") && matches!(v.last(), Some(Evento::Fin(None))));
        assert!(v.iter().any(|e| matches!(e, Evento::Paso { nombre, dato, .. } if nombre == "Bash" && dato == "ls")));
    }
    #[test]
    fn permisos_enteros() {
        let p = permiso_claude(&json!("r"), &json!({"tool_name": "Bash", "input": {"command": "a\nb"}, "permission_suggestions": [{"type": "addRules", "behavior": "allow", "destination": "localSettings", "rules": [{"toolName": "Bash", "ruleContent": "a:*"}]}, {"type": "addDirectories", "directories": ["/"]}]}));
        assert_eq!((p.detalle.as_str(), p.opciones.len()), ("a\nb", 3));
        // Recordar no toca los archivos de Claude ni abre más carpetas.
        assert_eq!(p.opciones[1].respuesta["updatedPermissions"], json!([{"type": "addRules", "behavior": "allow", "destination": "session", "rules": [{"toolName": "Bash", "ruleContent": "a:*"}]}]));
        assert!(p.opciones[1].texto.ends_with("a:*") && !p.opciones[2].si);
        // Un dato que no se conoce no se esconde.
        assert!(detalle(&json!({"command": "ls", "dangerouslyDisableSandbox": true})).contains("dangerouslyDisableSandbox"));
        assert_eq!(detalle(&json!({"command": "ls", "cwd": "/x", "description": "d"})), "ls\n\nen /x");
        let p = permiso_acp(&json!(0), &json!({"toolCall": {"kind": "edit", "content": [{"type": "diff", "path": "/x", "oldText": "a", "newText": "b"}]}, "options": [{"optionId": "n", "name": "Deny", "kind": "reject_once"}, {"optionId": "s", "name": "All bash", "kind": "allow_always"}, {"optionId": "u", "name": "Allow", "kind": "allow_once"}]}));
        assert_eq!((p.detalle.as_str(), p.opciones.iter().map(|o| o.texto.as_str()).collect::<Vec<_>>()), ("/x\n- a\n+ b", vec!["Sí", "All bash", "No"]));
    }
    #[test]
    fn opencode_pregunta_y_lee_las_guias() {
        let d = std::env::temp_dir().join(format!("tlu-guias-{}", std::process::id()));
        std::fs::create_dir_all(d.join("repo/.git")).unwrap();
        std::fs::create_dir_all(d.join("repo/web")).unwrap();
        // La de fuera del repositorio no es suya.
        for f in ["AGENTS.md", "repo/AGENTS.md", "repo/CLAUDE.md", "repo/web/CLAUDE.md"] { std::fs::write(d.join(f), "x").unwrap(); }
        let v: Value = serde_json::from_str(&reglas_opencode(&d.join("repo/web"))).unwrap();
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(v["instructions"], json!([d.join("repo/web").join("CLAUDE.md"), d.join("repo").join("AGENTS.md")]));
        assert!(v["permission"]["*"] == "ask" && v["agent"]["build"]["permission"]["*"] == "ask" && v["permission"]["grep"].is_null());
    }
    #[test]
    fn modelos_como_ajuste() {
        let mut o = oyente(false);
        o.modelo = Some("local/b".into());
        let v = oir(&mut o, &[json!({"id": ABRE, "result": {"sessionId": "s", "configOptions": [{"id": "effort", "currentValue": "low"}, {"id": "model", "currentValue": "local/a", "options": [{"value": "local/a", "name": "Mío / A"}, {"value": "local/b", "name": "Mío / B"}]}]}})]);
        assert!(matches!(&v[1], Evento::Listo { modelos, modelo: Some(m), .. } if modelos.len() == 2 && modelos[1].1 == "Mío / B" && m == "local/b"));
        assert!(o.ajuste.load(Relaxed) && poner_modelo("s", "x", true)["method"] == "session/set_config_option" && poner_modelo("s", "x", false)["method"] == "session/set_model");
        // El paso se anuncia vacío y después dice qué hace.
        let u = |x: Value| json!({"method": "session/update", "params": {"update": x}});
        let v = oir(&mut o, &[u(json!({"sessionUpdate": "tool_call", "toolCallId": "c", "kind": "execute", "title": "shell", "rawInput": {"cwd": "/x"}, "status": "pending"})), u(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c", "kind": "execute", "rawInput": {"command": "ls"}, "status": "in_progress"}))]);
        assert!(matches!(&v[..], [Evento::Paso { .. }, Evento::Paso { dato, .. }] if dato == "ls"));
    }
    #[test]
    fn acp_termina() {
        let mut o = oyente(false);
        let u = |x: Value| json!({"method": "session/update", "params": {"update": x}});
        let v = oir(&mut o, &[
            u(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "voy"}})),
            u(json!({"sessionUpdate": "tool_call", "toolCallId": "c", "kind": "execute", "title": "t", "rawInput": {"CommandLine": "ls"}, "status": "pending"})),
            u(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c", "status": "failed", "rawOutput": {"output": "no"}})),
            json!({"id": 100, "result": {"stopReason": "end_turn"}}),
        ]);
        assert!(matches!(&v[..], [Evento::Texto(_), Evento::Paso { nombre, dato, .. }, Evento::Salida { texto, mal: true, .. }, Evento::Fin(None)] if nombre == "Comando" && dato == "ls" && texto == "no"));
    }
}
