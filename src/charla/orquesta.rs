//! Un agente del chat puede abrir otras sesiones, con el motor y el modelo que se le pida.
//! No las lanza él: se lo pide a la app por MCP, y es ella quien las abre. Por eso salen en la barra, bajo la que
//! las pidió, y se pueden leer, seguir o detener como cualquier otro chat.
use super::*;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Mutex, OnceLock, mpsc};

const VARIABLE: &str = "TERMINALUCHI_CHAT";
pub const NOMBRE: &str = "terminaluchi";
/// Las que pueden trabajar a la vez para un mismo chat.
const A_LA_VEZ: usize = 4;
/// Lo que se le cuenta a quien delegó. El resto lo puede leer la persona en su pestaña.
const RESUMEN: usize = 12_000;

static PUERTO: OnceLock<Option<u16>> = OnceLock::new();
/// Cada agente encendido tiene su llave, que dice de qué chat es. Vale mientras siga encendido.
static LLAVES: Mutex<BTreeMap<String, u32>> = Mutex::new(BTreeMap::new());

/// Lo que necesita un agente para pedir sesiones. Se empieza a escuchar con el primero.
pub struct Llave(String);
impl Llave {
    pub fn nueva(panel: u32, px: &Proxy) -> Option<Llave> {
        (*PUERTO.get_or_init(|| escuchar(px.clone())))?;
        let k = crate::sistema::azar().ok()?;
        LLAVES.lock().unwrap().insert(k.clone(), panel);
        Some(Llave(k))
    }
    fn valor(&self) -> String { format!("{}:{}", PUERTO.get().copied().flatten().unwrap_or(0), self.0) }
    pub fn variable(&self) -> (&'static str, String) { (VARIABLE, self.valor()) }
    /// Para los que hablan ACP.
    pub fn acp(&self) -> Value { json!([{"name": NOMBRE, "command": programa(), "args": ["chat-mcp"], "env": [{"name": VARIABLE, "value": self.valor()}]}]) }
}
impl Drop for Llave { fn drop(&mut self) { LLAVES.lock().unwrap().remove(&self.0); } }
/// Para Claude, un archivo: la llave no va en él ni en los argumentos, que cualquiera puede leer.
pub fn para_claude() -> Option<PathBuf> {
    let p = config::dir_datos().join("mcp-chat.json");
    let b = serde_json::to_vec(&json!({"mcpServers": {NOMBRE: {"command": programa(), "args": ["chat-mcp"], "env": {VARIABLE: format!("${{{VARIABLE}}}")}}}})).ok()?;
    if std::fs::read(&p).ok().as_ref() != Some(&b) { std::fs::write(&p, b).ok()?; }
    Some(p)
}
/// Linux añade « (deleted)» si la app se actualizó mientras estaba abierta.
fn programa() -> String { let p = std::env::current_exe().unwrap_or_default().to_string_lossy().into_owned(); p.strip_suffix(" (deleted)").map(String::from).unwrap_or(p) }

fn escuchar(px: Proxy) -> Option<u16> {
    let l = TcpListener::bind(("127.0.0.1", 0)).ok()?;
    let puerto = l.local_addr().ok()?.port();
    std::thread::Builder::new().name("orquesta".into()).spawn(move || for s in l.incoming() {
        let Ok(s) = s else { std::thread::sleep(Duration::from_millis(200)); continue };
        let px = px.clone();
        let _ = std::thread::Builder::new().name("encargo".into()).spawn(move || atender(s, px));
    }).ok()?;
    Some(puerto)
}
fn atender(mut s: TcpStream, px: Proxy) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    let mut b = String::new();
    let Ok(l) = s.try_clone() else { return };
    if BufReader::new(l.take(1 << 20)).read_line(&mut b).is_err() { return; }
    let Ok(v) = serde_json::from_str::<Value>(&b) else { return };
    // Sin una llave de las repartidas no se contesta nada.
    let Some(panel) = v["llave"].as_str().and_then(|k| LLAVES.lock().unwrap().get(k).copied()) else { return };
    let (tx, rx) = mpsc::channel();
    let r = match px.send_event(Aviso::Orquesta(panel, v["nombre"].as_str().unwrap_or_default().into(), v["args"].clone(), tx)) { Ok(()) => rx.recv_timeout(Duration::from_secs(30)).unwrap_or(Err("Terminaluchi no respondió".into())), Err(_) => Err("Terminaluchi se está cerrando".into()) };
    let r = match r { Ok(t) => json!({"texto": t}), Err(e) => json!({"error": e}) };
    let _ = writeln!(s, "{r}");
}

// ── El servidor MCP que abre cada agente ─────────────────────────────────────────
const GUIA: &str = "Terminaluchi puede abrir otras sesiones de agentes (Claude Code, Grok, Antigravity) que la persona ve en su barra lateral. Cuando pida levantar, lanzar o delegar algo en otra sesión, otro agente u otro modelo, usa `delegar` en vez de ejecutar `claude`, `grok` o `agy` en la terminal. Al terminar, su resultado te llega solo en un mensaje: no lo esperes consultando `estado` en bucle.\n\nEl chat enseña imágenes y páginas HTML del equipo dentro del mensaje: escribe `![descripción](/ruta/absoluta)` sola en su renglón, con un .png, .jpg, .webp o .html. Cuando crees una imagen, o te pidan un mockup o una página, enséñala así en vez de dar solo la ruta. El HTML se dibuja a 1280×800 y sin internet: deja el CSS, el JS y las imágenes en el archivo o en su carpeta. Al tocarlo se abre en el navegador.";
fn herramientas() -> Value {
    let id = json!({"type": "string", "description": "El id que devolvió `delegar`"});
    let h = |n: &str, d: &str, p: Value, pide: Value, lee: bool| json!({"name": n, "description": d, "inputSchema": {"type": "object", "properties": p, "required": pide}, "annotations": {"readOnlyHint": lee}, "_meta": {"anthropic/alwaysLoad": true}});
    json!([
        h("delegar", "Abre otra sesión de agente que trabaja en paralelo y la persona ve en su barra. No sabe nada de esta conversación: explica la tarea entera. Vuelve enseguida con un id; el resultado llega solo al terminar.", json!({
            "tarea": {"type": "string", "description": "Lo que tiene que hacer, con todo el contexto que necesite. Sin claves ni secretos"},
            "motor": {"type": "string", "enum": motor::CLAVES, "description": "claude (Claude Code), grok o agy (Antigravity). Si falta, el mismo de esta sesión"},
            "modelo": {"type": "string", "description": "Nombre o id del modelo, como sale en `motores`. Por ejemplo «Opus 5.6»"},
            "titulo": {"type": "string", "description": "Pocas palabras, para reconocerla en la barra"},
            "carpeta": {"type": "string", "description": "Ruta absoluta donde trabaja. Si falta, la de esta sesión"},
            "copia_aparte": {"type": "boolean", "description": "Trabaja en su propio worktree y su rama; la persona revisa y une. Úsalo si va a cambiar archivos a la vez que otra"}
        }), json!(["tarea"]), false),
        h("motores", "Los agentes instalados y los modelos de cada uno.", json!({}), json!([]), true),
        h("estado", "Cómo va una sesión delegada y su última respuesta. Sin id, todas.", json!({"id": id}), json!([]), true),
        h("mensaje", "Le escribe otra cosa a una sesión delegada. Si está ocupada, queda en cola.", json!({"id": id, "texto": {"type": "string"}}), json!(["id", "texto"]), false),
        h("detener", "Detiene lo que hace una sesión delegada.", json!({"id": id}), json!(["id"]), false)
    ])
}
fn llamar(nombre: &str, args: &Value) -> Result<String, String> {
    let mal = || "No hay una ventana de Terminaluchi Chat para esta sesión".to_string();
    let v = std::env::var(VARIABLE).map_err(|_| mal())?;
    let (p, k) = v.split_once(':').ok_or_else(mal)?;
    let mut s = TcpStream::connect(("127.0.0.1", p.parse::<u16>().map_err(|_| mal())?)).map_err(|_| mal())?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(40)));
    writeln!(s, "{}", json!({"llave": k, "nombre": nombre, "args": args})).map_err(|_| mal())?;
    let mut b = String::new();
    BufReader::new(s).read_line(&mut b).map_err(|_| mal())?;
    let r: Value = serde_json::from_str(&b).map_err(|_| mal())?;
    match r["texto"].as_str() { Some(t) => Ok(t.into()), None => Err(r["error"].as_str().unwrap_or("Falló").into()) }
}
fn contestar(d: &Value, llama: impl Fn(&str, &Value) -> Result<String, String>) -> Option<Value> {
    let id = d.get("id").filter(|i| !i.is_null())?;
    let r = match d["method"].as_str()? {
        "initialize" => json!({"protocolVersion": d["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"), "capabilities": {"tools": {}}, "serverInfo": {"name": NOMBRE, "version": env!("CARGO_PKG_VERSION")}, "instructions": GUIA}),
        "ping" => json!({}),
        "tools/list" => json!({"tools": herramientas()}),
        "tools/call" => { let (t, mal) = match llama(d["params"]["name"].as_str().unwrap_or_default(), &d["params"]["arguments"]) { Ok(t) => (t, false), Err(e) => (e, true) }; json!({"content": [{"type": "text", "text": t}], "isError": mal}) }
        _ => return Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "No existe"}})),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": r}))
}
/// `terminaluchi-chat chat-mcp`: lo abre el agente, no la persona.
pub fn servir() {
    let mut sale = std::io::stdout();
    for l in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(d) = serde_json::from_str::<Value>(&l) else { continue };
        if let Some(r) = contestar(&d, llamar) { if writeln!(sale, "{r}").and_then(|_| sale.flush()).is_err() { return; } }
    }
}

// ── La app ───────────────────────────────────────────────────────────────────────
/// El modelo que se pidió, entre los que ofrece ese motor: por su id, por su nombre o por parte de él.
fn cual_modelo(v: &[(String, String)], q: &str) -> Option<String> {
    let plano = |s: &str| s.to_lowercase().replace(['-', '_'], " ");
    let todo = plano(q.trim());
    let q = todo.strip_prefix("claude ").unwrap_or(&todo);
    if q.is_empty() { return None; }
    v.iter().find(|m| plano(&m.0) == todo || plano(&m.0) == q || plano(&m.1) == q).or_else(|| v.iter().find(|m| plano(&m.1).contains(q))).map(|m| m.0.clone())
}
impl Charla {
    pub fn corto(&self) -> &str { self.g.id.get(..8).unwrap_or(&self.g.id) }
    fn ultima(&self) -> String { self.g.cosas.iter().rev().find_map(|c| if let Cosa::Dice { texto, .. } = c && !matches!(c, Cosa::Dice { de, .. } if de == super::ejecutar::DE) { Some(texto.trim().chars().take(RESUMEN).collect()) } else { None }).unwrap_or_default() }
    fn como_va(&self) -> String {
        let q = match self.situacion() { agentes::Situacion::Espera => "espera un permiso de la persona", agentes::Situacion::Trabajando => "trabajando", agentes::Situacion::Listo => if self.ocupada.is_some() { "preparando su copia" } else { match self.g.cosas.last() { Some(Cosa::Fin { falla: Some(f), .. }) if f == "Detenido" => "detenida", Some(Cosa::Fin { falla: Some(_), .. }) => "falló", _ => "terminó" } } };
        format!("{} · {} · {} · {q}", self.corto(), self.titulo(), nombre_motor(&self.g.motor))
    }
}
impl App {
    fn hijas(&self, madre: &str) -> Vec<u32> { self.paneles.iter().filter(|p| p.1.charla.as_ref().is_some_and(|c| c.g.madre.as_deref() == Some(madre))).map(|p| *p.0).collect() }
    pub fn orquestar(&mut self, panel: u32, nombre: &str, a: &Value) -> Result<String, String> {
        let px = self.proxy.clone();
        let c = self.charla(panel).ok_or("Ese chat ya se cerró")?;
        let (madre, casa, modo, suyo) = (c.g.id.clone(), c.g.casa(), c.g.modo, c.turno.as_ref().map_or(c.g.motor.clone(), |t| t.motor.clone()));
        let hijas = self.hijas(&madre);
        let texto = |k: &str| a[k].as_str().map(str::trim).filter(|s| !s.is_empty());
        let una = |app: &Self| { let q = texto("id").ok_or("Falta el id")?; hijas.iter().copied().find(|i| app.paneles[i].charla.as_ref().is_some_and(|c| c.corto() == q || c.g.id == q)).ok_or("Esa sesión no es tuya o ya se cerró".to_string()) };
        match nombre {
            "motores" => Ok(disponibles().into_iter().map(|k| format!("{k} ({}): {}", nombre_motor(k), self.gustos.modelos.get(k).map_or("aún no se conocen sus modelos; usa el que tenga por defecto".into(), |v| v.iter().map(|m| m.1.as_str()).collect::<Vec<_>>().join(", ")))).collect::<Vec<_>>().join("\n")),
            "estado" if texto("id").is_none() => Ok(if hijas.is_empty() { "No has delegado ninguna sesión".into() } else { hijas.iter().filter_map(|i| self.paneles[i].charla.as_ref()).map(|c| c.como_va()).collect::<Vec<_>>().join("\n") }),
            "estado" => { let i = una(self)?; let c = self.charla(i).unwrap(); Ok(format!("{}\n\n{}", c.como_va(), c.ultima())) }
            "mensaje" => {
                let i = una(self)?;
                let t = texto("texto").ok_or("Falta el texto")?.to_string();
                let c = self.charla(i).unwrap();
                c.encargo = true;
                let m = Mensaje { texto: t, adj: vec![], motor: c.g.motor.clone(), sola: None };
                if c.fase != Fase::Libre || c.ocupada.is_some() { c.cola.push(m); } else { c.decir(m, i, &px); }
                self.repintar();
                Ok("Enviado. Su respuesta te llegará al terminar.".into())
            }
            "detener" => { let i = una(self)?; let c = self.charla(i).unwrap(); c.encargo = false; c.cola.clear(); c.parar(i, &px); self.repintar(); Ok("Detenida".into()) }
            "delegar" => {
                let tarea = texto("tarea").ok_or("Falta la tarea")?.to_string();
                if hijas.iter().filter(|i| self.paneles[i].charla.as_ref().is_some_and(|c| c.fase != Fase::Libre || c.ocupada.is_some())).count() >= A_LA_VEZ { return Err(format!("Ya hay {A_LA_VEZ} sesiones trabajando para este chat. Espera a que termine alguna")); }
                let k = texto("motor").unwrap_or(&suyo).to_string();
                if !disponibles().contains(&k.as_str()) { return Err(format!("«{k}» no está instalado. Hay: {}", disponibles().join(", "))); }
                let modelo = match (texto("modelo"), self.gustos.modelos.get(&k)) {
                    (Some(m), Some(v)) => Some(cual_modelo(v, m).ok_or_else(|| format!("{} no ofrece «{m}». Tiene: {}", nombre_motor(&k), v.iter().map(|m| m.1.as_str()).collect::<Vec<_>>().join(", ")))?),
                    (Some(m), None) if !m.starts_with('-') => Some(m.to_string()),
                    _ => None,
                };
                let cwd = match texto("carpeta") { Some(d) => PathBuf::from(config::expandir(d)), None => casa.clone() };
                if !cwd.is_absolute() || !cwd.is_dir() { return Err(format!("La carpeta {} no existe", cwd.display())); }
                let mut h = Charla::nueva(cwd.clone(), &self.gustos, &self.cfg);
                h.hermanas = self.carpetas_de(&cwd).into_iter().filter(|d| *d != cwd).collect();
                h.g.motor = k.clone();
                if let Some(m) = modelo { h.g.memos.entry(k.clone()).or_default().modelo = Some(m); }
                // Trabaja con el mismo permiso; pero lo que se aceptó para una carpeta no vale en otra.
                let dentro = cwd.canonicalize().ok().zip(casa.canonicalize().ok()).is_some_and(|(a, b)| a.starts_with(b));
                h.g.modo = if modo == Modo::Cambios && !dentro { Modo::Pregunta } else { modo };
                h.g.titulo = texto("titulo").unwrap_or_default().lines().next().unwrap_or_default().chars().take(60).collect();
                h.g.madre = Some(madre);
                let quiere = a["copia_aparte"] == true;
                if quiere && h.rama.is_none() { return Err("Ahí no se puede sacar una copia aparte: hace falta un repositorio de git con algún commit".into()); }
                h.aparte = quiere;
                h.encargo = true;
                h.campo.poner(tarea);
                let corto = h.corto().to_string();
                let id = self.nuevo_panel(cwd, None, None);
                h.enviar(id, &px);
                let t = h.titulo();
                if let Some(p) = self.paneles.get_mut(&id) { p.charla = Some(Box::new(h)); }
                self.pestana_detras(id, panel);
                self.apuntar_hija(id);
                Ok(format!("Sesión {corto} abierta con {}: «{t}». La persona ya la ve en su barra. Cuando termine te llegará su resultado; mientras tanto puedes seguir o acabar tu respuesta.", nombre_motor(&k)))
            }
            _ => Err("Esa herramienta no existe".into()),
        }
    }
    /// Si terminó algo que pidió otro chat, se le cuenta.
    pub fn avisar_madre(&mut self, panel: u32) {
        let px = self.proxy.clone();
        let Some(c) = self.charla(panel) else { return };
        if !c.encargo || c.fase != Fase::Libre || c.turno.is_some() || c.ocupada.is_some() || !c.cola.is_empty() { return; }
        c.encargo = false;
        self.apuntar_hija(panel);
        let Some(c) = self.charla(panel) else { return };
        let falla = c.pega.clone().or_else(|| match c.g.cosas.last() { Some(Cosa::Fin { falla, .. }) => falla.clone(), _ => None });
        // La paró la persona: ella sabrá.
        if falla.as_deref() == Some("Detenido") { return; }
        let (Some(madre), t, corto, ag, dijo) = (c.g.madre.clone(), c.titulo(), c.corto().to_string(), nombre_motor(&c.g.motor), c.ultima()) else { return };
        let nota = format!("«{t}» {} · {ag}", if falla.is_some() { "falló" } else { "terminó" });
        let texto = match &falla { Some(f) => format!("[Terminaluchi] La sesión «{t}» ({corto}, {ag}) falló: {f}"), None => format!("[Terminaluchi] La sesión «{t}» ({corto}, {ag}) terminó. Su respuesta:\n\n{dijo}") };
        let Some(i) = self.paneles.iter().find(|p| p.1.charla.as_ref().is_some_and(|c| c.g.id == madre)).map(|p| *p.0) else { return };
        let c = self.charla(i).unwrap();
        let m = Mensaje { texto, adj: vec![], motor: c.g.motor.clone(), sola: Some(nota) };
        if c.fase != Fase::Libre || c.ocupada.is_some() || c.preparando.is_some() { c.cola.push(m); } else { c.decir(m, i, &px); }
        self.repintar();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn encuentra_el_modelo() {
        let v: Vec<(String, String)> = [("opus", "Opus 5.6"), ("claude-opus-5-5", "Opus 5.5"), ("haiku", "Haiku 5.5")].map(|(a, b)| (a.into(), b.into())).into();
        let c = |q: &str| cual_modelo(&v, q);
        assert_eq!((c("Opus 5.5").as_deref(), c("opus").as_deref(), c("claude-opus-5-5").as_deref(), c("Claude Haiku").as_deref()), (Some("claude-opus-5-5"), Some("opus"), Some("claude-opus-5-5"), Some("haiku")));
        assert!(c("gpt").is_none() && c(" ").is_none());
    }
    #[test]
    fn habla_mcp() {
        let si = |n: &str, _: &Value| if n == "motores" { Ok("claude".into()) } else { Err("no".into()) };
        assert!(contestar(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}), si).is_none());
        assert_eq!(contestar(&json!({"id": 1, "method": "initialize", "params": {"protocolVersion": "2024-11-05"}}), si).unwrap()["result"]["protocolVersion"], "2024-11-05");
        assert_eq!(contestar(&json!({"id": 2, "method": "tools/list"}), si).unwrap()["result"]["tools"].as_array().unwrap().len(), 5);
        assert_eq!(contestar(&json!({"id": 3, "method": "tools/call", "params": {"name": "motores"}}), si).unwrap()["result"]["isError"], false);
        assert_eq!(contestar(&json!({"id": 4, "method": "tools/call", "params": {"name": "x"}}), si).unwrap()["result"]["isError"], true);
        assert!(contestar(&json!({"id": 5, "method": "raro"}), si).unwrap()["error"].is_object());
    }
}
