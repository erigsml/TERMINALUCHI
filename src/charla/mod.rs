//! El chat: una conversación propia en la que cada mensaje lo puede contestar un agente distinto.
//! Lo hablado se guarda aquí, no en el agente: si uno deja de usarse, la conversación sigue.
pub mod campo;
pub mod fotos;
pub mod consumo;
pub mod ejecutar;
pub mod modelos;
pub mod motor;
pub mod orquesta;
pub mod pagina;
#[cfg(windows)]
mod servir;
pub mod tareas;
pub mod texto;
mod vista;
#[cfg(unix)]
pub use vista::destino;
use crate::agentes::{self, AGENTES};
use crate::app::{Accion, App, Item, Menu, Orden};
use crate::avisos::Tipo;
use crate::config;
use crate::terminal::{Aviso, Proxy, ahora_ms};
use campo::Campo;
use motor::{Evento, Motor, Permiso};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};
use tareas::{Estado, Fallo, Tarea};

/// De Ajustes: segundos sin uso para apagar al agente, y letras que se le cuentan de lo que no vio (48 000 son unos 16 000 tokens).
static OCIO: AtomicU64 = AtomicU64::new(300);
static CONTEXTO: AtomicU64 = AtomicU64::new(48_000);
/// Si Claude Code se abre con la extensión de Chrome.
static NAVEGADOR: AtomicBool = AtomicBool::new(false);
pub fn ajustar(c: &config::Config) { NAVEGADOR.store(c.chat_navegador, Relaxed); OCIO.store((c.chat_minutos * 60.0) as u64, Relaxed); CONTEXTO.store(c.chat_contexto as u64, Relaxed); crate::memoria::ajustar(c); crate::mods::ajustar(c); MODO.store(Modo::de(&c.chat_permisos) as u8, Relaxed); }
static MODO: AtomicU8 = AtomicU8::new(0);
/// Cuánto hace el agente sin preguntar.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
pub enum Modo { #[default] Pregunta, Cambios, Auto, Todo }
impl Modo {
    pub const TODOS: [Modo; 4] = [Modo::Pregunta, Modo::Cambios, Modo::Auto, Modo::Todo];
    fn de(s: &str) -> Modo { match s { "cambios" => Modo::Cambios, "auto" => Modo::Auto, "todo" => Modo::Todo, _ => Modo::Pregunta } }
    /// El de Ajustes, con el que empiezan los chats.
    fn normal() -> Modo { Modo::TODOS[MODO.load(Relaxed) as usize] }
    pub fn nombre(self) -> &'static str { match self { Modo::Pregunta => "Pregunta todo", Modo::Cambios => "Acepta cambios", Modo::Auto => "Automático", Modo::Todo => "Acceso total" } }
    pub fn detalle(self) -> &'static str { match self { Modo::Pregunta => "Pide permiso para comandos y cambios de archivos", Modo::Cambios => "Cambia archivos de su carpeta; lo demás lo pregunta", Modo::Auto => "Claude decide lo rutinario; los demás preguntan los comandos", Modo::Todo => "Comandos y cambios sin preguntar nada" } }
    pub fn icono(self) -> crate::iconos::Icono { use crate::iconos::Icono::*; match self { Modo::Pregunta => Candado, Modo::Cambios => Lapiz, Modo::Auto => EscudoSi, Modo::Todo => EscudoNo } }
}
/// De la salida de cada herramienta se guarda el comienzo.
const SALIDA: usize = 6_000;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum Cosa {
    Yo { texto: String, #[serde(default)] adj: Vec<PathBuf>, de: String },
    Dice { texto: String, de: String },
    Paso { id: String, nombre: String, dato: String, de: String, #[serde(default)] salida: Option<(String, bool)> },
    /// Terminó una respuesta.
    /// Algo que hizo la app: crear una copia, unir una tarea…
    Nota(String),
    /// Un agente guardó algo en la memoria. `id` es el cambio, para deshacerlo.
    Memoria { id: String, ruta: String, titulo: String, de: String, #[serde(default)] nueva: bool, #[serde(default)] deshecha: bool, /** Todavía no se guardó: espera a que la persona la acepte. */ #[serde(default)] propuesta: Option<Box<crate::memoria::Pedido>>, /** Lo que perdería la nota que ya existe. */ #[serde(default)] quita: String },
    Fin { de: String, #[serde(default)] modelo: String, ms: u64, #[serde(default)] falla: Option<String> },
}
/// Lo que cada agente sabe de esta conversación.
#[derive(Serialize, Deserialize, Default, Clone)]
struct Memo { sesion: Option<String>, /** Cuántas cosas ha visto. */ visto: usize, modelo: Option<String>, /** El índice de la memoria que conoce: si cambió, se le da otra vez. */ #[serde(default)] memoria: String }
#[derive(Serialize, Deserialize, Default)]
pub struct Guardada { pub id: String, pub titulo: String, pub cwd: PathBuf, pub motor: String, pub t: u64, memos: BTreeMap<String, Memo>, /** La copia donde trabaja, si tiene una. */ #[serde(default)] pub tarea: Option<Tarea>, /** Cuánto hace sin preguntar. */ #[serde(default)] pub modo: Modo, /** Como se guardaba antes. */ #[serde(default, skip_serializing)] edita: bool, /** El chat que la pidió, si no la abrió la persona. */ #[serde(default)] pub madre: Option<String>, /** Las que pidió él, para verlas aunque se cierren. */ #[serde(default)] pub hijas: Vec<Hija>, /** Lo que quedó escrito o en cola sin enviar. */ #[serde(default)] borrador: String, #[serde(default)] adjuntos: Vec<PathBuf>, pub cosas: Vec<Cosa> }
/// Una sesión que levantó otro chat, y cómo quedó.
#[derive(Serialize, Deserialize, Clone)]
pub struct Hija { pub id: String, pub titulo: String, pub motor: String, pub t: u64, #[serde(default)] pub falla: bool }
/// Lo mismo, sin lo hablado: para la lista.
#[derive(Deserialize, Clone)]
pub struct Reciente { pub id: String, pub titulo: String, pub cwd: PathBuf, pub motor: String, pub t: u64, #[serde(default)] pub tarea: Option<Tarea>, #[serde(default)] memos: BTreeMap<String, Memo> }
impl Reciente {
    /// Las sesiones que cada agente guarda por su lado: son esta misma conversación.
    pub fn sesiones(&self) -> impl Iterator<Item = &str> { self.memos.values().filter_map(|m| m.sesion.as_deref()) }
    pub fn casa(&self) -> PathBuf { self.tarea.as_ref().map_or_else(|| self.cwd.clone(), Tarea::casa) } }
impl Guardada { /// La carpeta de siempre, aunque trabaje en una copia.
    pub fn casa(&self) -> PathBuf { self.tarea.as_ref().map_or_else(|| self.cwd.clone(), Tarea::casa) } }

/// Lo último que se eligió, para empezar igual la próxima vez.
#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Gustos { motor: String, #[serde(default)] modelo: BTreeMap<String, String>, /** Los que ofreció cada uno. */ #[serde(default)] pub modelos: BTreeMap<String, Vec<(String, String)>> }
impl Gustos {
    fn ruta() -> PathBuf { config::dir_estado().join("chat.json") }
    pub fn leer() -> Self { std::fs::read(Self::ruta()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    fn guardar(&self) { crate::uso::guardar(&Self::ruta(), &serde_json::to_vec(self).unwrap_or_default()); }
}

fn dir() -> PathBuf { let d = config::dir_datos().join("charlas"); let _ = std::fs::create_dir_all(&d); d }
/// Los nombres salen de `azar`: nada de lo guardado puede apuntar a otra carpeta.
fn archivo(id: &str) -> Option<PathBuf> { (id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())).then(|| dir().join(format!("{id}.json"))) }
pub fn recientes(n: usize) -> Vec<Reciente> {
    let mut v: Vec<_> = std::fs::read_dir(dir()).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")).filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    // Cada archivo trae la conversación entera: el que no cambió no se vuelve a leer.
    static LEIDAS: std::sync::Mutex<BTreeMap<PathBuf, (std::time::SystemTime, Reciente)>> = std::sync::Mutex::new(BTreeMap::new());
    let mut leidas = LEIDAS.lock().unwrap_or_else(|e| e.into_inner());
    leidas.retain(|p, _| v.iter().any(|x| x.1 == *p));
    v.into_iter().filter_map(|(t, p)| {
        if let Some((_, r)) = leidas.get(&p).filter(|x| x.0 == t) { return Some(r.clone()); }
        let r: Reciente = serde_json::from_slice(&std::fs::read(&p).ok()?).ok()?;
        leidas.insert(p, (t, r.clone()));
        Some(r)
    }).take(n).collect()
}
pub fn es_foto(p: &Path) -> bool { p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["png", "jpg", "jpeg", "webp", "gif", "bmp"].contains(&e.to_ascii_lowercase().as_str())) }
pub fn nombre_motor(clave: &str) -> &'static str { AGENTES[motor::agente(clave) as usize].nombre }

#[derive(Clone, Debug, PartialEq)]
pub enum Boton { Campo, Enviar, Parar, Adjuntar, Quitar(usize), QuitarCola(usize), /** Que lo reciba ya, sin esperar a que termine. */ Forzar(usize), /** Que otro agente compruebe la última respuesta. */ Revisar, RevisaCon(String), Modelo, /** Este agente y, si se sabe, este modelo. */ Usar(String, Option<String>), Permiso(usize), Plegar(usize), Copiar(usize), Codigo(usize, usize), Enlace(String), Ver(PathBuf), /** Verla encima del chat. */ Lupa(PathBuf), Navegar(PathBuf), Abrir(String), AlFinal, /** Cambiar de proyecto. */ Proyecto, EnProyecto(PathBuf), OtraCarpeta, Donde, /** Seguir esta conversación en otra carpeta. */ Mover(PathBuf), ElegirMover, /** Quitar de la lista una sesión cerrada. */ OlvidarHija(String), Aparte(bool), Permisos, PonerModo(Modo), Pedirselo(String), Sugerencia(usize), VerTarea, Unir, Arreglar, Descartar, Callar, /** Abre el agente en una terminal, para iniciar sesión. */ Entrar(String), /** Una nota de la memoria. */ VerNota(String), DeshacerNota(usize), /** Aceptar o no una propuesta. */ AceptarNota(usize, bool) }
/// Lo que se está escribiendo tras «@» o «/»: desde dónde, qué se ofrece (nombre y detalle) y cuál está elegida.
pub struct Sugerencias { ini: usize, pub ops: Vec<(String, String)>, pub sel: usize }
#[derive(Debug)]
pub enum Hecho { Creada(Result<Tarea, String>), Mirada(Result<Estado, String>), /** Y si se quitó la copia, o por qué no. */ Unida(Result<Estado, Fallo>, Option<Result<Option<PathBuf>, String>>), Descartada(Result<(String, Option<PathBuf>), String>) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fase { Libre, /** Encendiendo el agente. */ Abre, Trabaja }
pub struct Mensaje { pub texto: String, pub adj: Vec<PathBuf>, pub motor: String, /** No lo escribió la persona: lo que se ve en su lugar. */ pub sola: Option<String> }
struct Turno { desde: u64, motor: String, /** Un comando «/»: va solo, sin contexto. */ barra: bool, /** Ya llegó algo de la respuesta. */ recibio: bool, retomada: bool, parado: bool, /** Se le interrumpió para darle otro mensaje. */ cede: bool, /** Lo que se le manda, si no es lo último que escribió la persona. */ solo: Option<String> }

pub struct Charla {
    pub g: Guardada,
    motor: Option<Motor>,
    listo: bool,
    pub fase: Fase,
    turno: Option<Turno>,
    corte: bool,
    pub permiso: Option<(Permiso, Option<Instant>)>,
    /// Los que llegaron con otro a la vista: se contesta de uno en uno.
    permisos: Vec<Permiso>,
    guardado: Instant,
    /// Cuándo se escribió su archivo: si cambia sin que sea esta ventana, es que otra lo tiene abierto.
    marca: Option<std::time::SystemTime>,
    pub cola: Vec<Mensaje>,
    /// Los que ya se le mandaron a mitad del trabajo y aún no leyó, con la seña que dirá cuándo.
    pub yendo: Vec<(String, Mensaje)>,
    pub campo: Campo,
    pub adj: Vec<PathBuf>,
    /// Fotos que se quitaron al borrar su dirección: vuelven si se deshace.
    sueltas: Vec<PathBuf>,
    uso: Instant,
    /// Lo pedido antes, para volver a ello con ↑.
    atras: Option<usize>,
    pub recientes: Vec<Reciente>,
    /// Lo pidió otro chat: al terminar se le cuenta.
    pub encargo: bool,
    /// Lo que se le encargó es revisar a otro.
    pub revisa: bool,
    /// El `!orden` que está corriendo.
    pub corre: Option<ejecutar::Corre>,
    /// Las demás carpetas de su proyecto.
    pub hermanas: Vec<PathBuf>,
    /// El siguiente mensaje irá en una copia aparte.
    pub aparte: bool,
    /// La rama de su carpeta, si de ahí se puede sacar una copia.
    pub rama: Option<String>,
    pub est: Option<Estado>,
    mirando: bool,
    /// Qué se está haciendo con la copia.
    pub ocupada: Option<&'static str>,
    preparando: Option<Mensaje>,
    pub choca: Vec<String>,
    pub pega: Option<String>,
    pub seguro: Option<Instant>,
    /// Lo que ocupa la conversación en cada agente, y lo que le cabe.
    pub llena: HashMap<String, (u64, u64)>,
    comandos: HashMap<String, Vec<(String, String)>>,
    archivos: Vec<String>,
    listado: Option<Instant>,
    pub sug: Option<Sugerencias>,
    pub v: vista::Vista,
}
impl Charla {
    pub fn nueva(cwd: PathBuf, gustos: &Gustos, cfg: &config::Config) -> Self {
        let hay = disponibles();
        let motor = if hay.contains(&gustos.motor.as_str()) { gustos.motor.clone() } else { hay.first().copied().unwrap_or("claude").into() };
        let memos = gustos.modelo.iter().map(|(k, m)| (k.clone(), Memo { modelo: Some(m.clone()), ..Default::default() })).collect();
        let mut c = Self::con(Guardada { id: crate::sistema::azar().unwrap_or_default(), cwd, motor, memos, modo: Modo::de(&cfg.chat_permisos), ..Default::default() });
        c.aparte = cfg.chat_aparte && c.rama.is_some();
        c
    }
    pub fn abrir(id: &str) -> Option<Self> {
        let mut g: Guardada = serde_json::from_slice(&std::fs::read(archivo(id)?).ok()?).ok()?;
        g.id = id.into();
        if std::mem::take(&mut g.edita) && g.modo == Modo::Pregunta { g.modo = Modo::Cambios; }
        // Se cerró a mitad de una respuesta.
        // Las notas que esperan respuesta son las de otra sesión, y empiezan con su nombre.
        let quieta = match g.cosas.last() { None | Some(Cosa::Fin { .. }) => true, Some(Cosa::Nota(n)) => !n.starts_with('«'), Some(Cosa::Dice { de, texto }) => de == ejecutar::DE && !texto.is_empty(), _ => false };
        if !quieta { let de = g.motor.clone(); g.cosas.push(Cosa::Fin { de, modelo: String::new(), ms: 0, falla: Some("Se cerró antes de terminar".into()) }); }
        let (b, a) = (std::mem::take(&mut g.borrador), std::mem::take(&mut g.adjuntos));
        let mut c = Self::con(g);
        c.campo.poner(b);
        c.adj = a;
        c.marca = fecha_de(&c.g.id);
        Some(c)
    }
    fn con(g: Guardada) -> Self {
        let rama = if g.tarea.is_none() { tareas::puede(&g.cwd) } else { None };
        let recientes = if g.cosas.is_empty() { recientes(6) } else { vec![] };
        Charla { g, motor: None, listo: false, fase: Fase::Libre, turno: None, corte: false, permiso: None, permisos: vec![], guardado: Instant::now(), marca: None, cola: vec![], yendo: vec![], campo: Campo::default(), adj: vec![], sueltas: vec![], uso: Instant::now(), atras: None, recientes, encargo: false, revisa: false, corre: None, hermanas: vec![], aparte: false, rama, est: None, mirando: false, ocupada: None, preparando: None, choca: vec![], pega: None, seguro: None, llena: HashMap::new(), comandos: HashMap::new(), archivos: vec![], listado: None, sug: None, v: Default::default() }
    }
    pub fn guardar(&mut self) {
        // Una vacía no deja rastro.
        if self.g.cosas.is_empty() { return; }
        self.g.t = ahora_ms();
        self.guardado = Instant::now();
        (self.g.borrador, self.g.adjuntos) = self.sin_enviar();
        // Otra ventana siguió esta misma conversación: esta continúa aparte y no se pierde ninguna.
        if self.marca.is_some() && fecha_de(&self.g.id).is_some_and(|f| Some(f) != self.marca) { if let Ok(n) = crate::sistema::azar() { self.g.id = n; } }
        if let (Some(p), Ok(b)) = (archivo(&self.g.id), serde_json::to_vec(&self.g)) { crate::uso::guardar(&p, &b); }
        self.marca = fecha_de(&self.g.id);
    }
    fn sin_enviar(&self) -> (String, Vec<PathBuf>) {
        let m = self.preparando.iter().chain(self.yendo.iter().map(|y| &y.1)).chain(&self.cola).filter(|m| m.sola.is_none());
        (m.clone().map(|m| m.texto.as_str()).chain([self.campo.t.as_str()]).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n"), m.flat_map(|m| m.adj.clone()).chain(self.adj.clone()).collect())
    }
    pub fn titulo(&self) -> String { if self.g.titulo.is_empty() { "Chat".into() } else { self.g.titulo.clone() } }
    /// El agente que está abierto ahora mismo, aunque ya hayas elegido otro para el siguiente mensaje.
    pub fn proceso(&self) -> Option<(i32, u8)> { let m = self.motor.as_ref()?; Some((m.pid()?, motor::agente(&m.clave))) }
    pub fn agente(&self) -> u8 { motor::agente(self.turno.as_ref().map_or(&self.g.motor, |t| &t.motor)) }
    pub fn desde(&self) -> u64 { self.turno.as_ref().map_or(self.g.t, |t| t.desde) }
    pub fn situacion(&self) -> agentes::Situacion { if self.permiso.is_some() { agentes::Situacion::Espera } else if self.fase == Fase::Libre { agentes::Situacion::Listo } else { agentes::Situacion::Trabajando } }
    pub fn modelo(&self) -> Option<&str> { self.g.memos.get(&self.g.motor).and_then(|m| m.modelo.as_deref()) }
    pub fn vence(&self) -> Option<Instant> { self.motor.as_ref().filter(|_| self.fase == Fase::Libre).map(|_| self.uso + Duration::from_secs(OCIO.load(Relaxed))) }
    /// Devuelve cómo saber que ya terminó del todo.
    pub fn apagar(&mut self) -> Option<Arc<AtomicBool>> { self.listo = false; self.motor.take().map(|m| m.fuera.clone()) }

    pub fn enviar(&mut self, panel: u32, px: &Proxy) {
        let texto = self.campo.t.trim().to_string();
        if texto.is_empty() && self.adj.is_empty() { return; }
        self.campo.vaciar();
        self.sueltas.clear();
        self.atras = None;
        self.v.al_final();
        let m = Mensaje { texto, adj: std::mem::take(&mut self.adj), motor: self.g.motor.clone(), sola: None };
        self.sug = None;
        if self.fase != Fase::Libre || self.ocupada.is_some() { self.cola.push(m); return; }
        if self.aparte && self.g.tarea.is_none() {
            // Primero la copia; el mensaje sale en cuanto esté.
            self.ocupada = Some("Creando la copia del proyecto…");
            let (cwd, t, px) = (self.g.cwd.clone(), match fotos::sin_fotos(&m.texto, &m.adj) { t if t.is_empty() => "imagen".into(), t => t }, px.clone());
            self.preparando = Some(m);
            std::thread::spawn(move || { let r = tareas::crear(&cwd, &t, &config::dir_datos().join("tareas")); let _ = px.send_event(Aviso::Tarea(panel, Hecho::Creada(r))); });
            return;
        }
        self.decir(m, panel, px);
    }
    fn decir(&mut self, m: Mensaje, panel: u32, px: &Proxy) {
        if let Some(i) = self.g.cosas.len().checked_sub(1) { self.v.cambio(i); }
        self.pega = None;
        self.seguro = None;
        if self.g.titulo.is_empty() { self.g.titulo = fotos::sin_fotos(&m.texto, &m.adj).lines().next().unwrap_or("Imagen").to_string(); if self.g.titulo.chars().count() > 60 { self.g.titulo = self.g.titulo.chars().take(59).chain(['…']).collect(); } if self.g.titulo.is_empty() { self.g.titulo = "Imagen".into(); } }
        self.turno = Some(Turno { desde: ahora_ms(), motor: m.motor.clone(), barra: m.sola.is_none() && m.texto.starts_with('/') && m.adj.is_empty(), recibio: false, retomada: false, parado: false, cede: false, solo: m.sola.is_some().then(|| m.texto.clone()) });
        self.sumar(match m.sola { Some(n) => Cosa::Nota(n), None => Cosa::Yo { texto: m.texto, adj: m.adj, de: m.motor } });
        self.entregar(panel, px);
        self.guardar();
    }
    fn sumar(&mut self, c: Cosa) { self.g.cosas.push(c); self.v.cambio(self.g.cosas.len() - 1); self.corte = false; }
    /// Enciende el agente si hace falta y le pasa el mensaje.
    fn entregar(&mut self, panel: u32, px: &Proxy) {
        let clave = self.turno.as_ref().unwrap().motor.clone();
        self.fase = Fase::Abre;
        if let Err(e) = self.encender(&clave, panel, px) { self.terminar(Some(e), panel, px); return; }
        if self.listo { self.mandar(panel, px); }
    }
    fn encender(&mut self, clave: &str, panel: u32, px: &Proxy) -> Result<(), String> {
        self.uso = Instant::now();
        if self.motor.as_ref().is_some_and(|m| m.clave == clave) { return Ok(()); }
        self.apagar();
        let memo = self.g.memos.entry(clave.into()).or_default().clone();
        // Las que abrió otro chat no abren más: así nunca se multiplican solas. Con Antigravity no está probado.
        let (abre, recuerda) = (self.g.madre.is_none() && clave != "agy", crate::memoria::encendida());
        let que = match (abre, recuerda) { (true, true) => Some("todo"), (true, false) => Some("sesiones"), (false, true) => Some("memoria"), _ => None };
        let llave = que.and_then(|q| orquesta::Llave::nueva(panel, q, px));
        self.motor = Some(Motor::abrir(panel, clave, &self.g.cwd, memo.sesion.as_deref(), memo.modelo.as_deref(), self.g.modo == Modo::Auto, if self.g.tarea.is_none() { &self.hermanas } else { &[] }, llave, px.clone())?);
        if let Some(t) = &mut self.turno { t.retomada = memo.sesion.is_some(); }
        Ok(())
    }
    fn mandar(&mut self, panel: u32, px: &Proxy) {
        let (Some(t), Some(m)) = (&self.turno, &self.motor) else { return };
        self.fase = Fase::Trabaja;
        let (i, texto, adj) = match &t.solo {
            Some(s) => (self.g.cosas.iter().rposition(|c| matches!(c, Cosa::Nota(_))).unwrap_or(0), s, &vec![]),
            None => { let Some(i) = self.g.cosas.iter().rposition(|c| matches!(c, Cosa::Yo { de, .. } if de != ejecutar::DE)) else { return }; let Cosa::Yo { texto, adj, .. } = &self.g.cosas[i] else { return }; (i, texto, adj) }
        };
        let visto = self.g.memos.get(&t.motor).map_or(0, |m| m.visto).min(i);
        let mut s = if t.barra { String::new() } else { contexto(&self.g.cosas[visto..i]) };
        // Claude las recibe al arrancar; a los demás se les cuenta.
        if visto == 0 && !t.barra && t.motor != "claude" && self.g.tarea.is_none() && !self.hermanas.is_empty() { s.insert_str(0, &format!("[Este proyecto tiene más carpetas: {}]\n\n", self.hermanas.iter().map(|d| d.to_string_lossy()).collect::<Vec<_>>().join(", "))); }
        // La memoria, si no la conoce o cambió. Va en el mensaje: así llega a todos, y también a las delegadas.
        let sabe = self.g.memos.get(&t.motor).filter(|_| visto > 0).map_or("", |m| &m.memoria);
        let (mut huella, mut mal) = (None, None);
        if !t.barra { match crate::memoria::agentes::indice(&self.g.casa(), &t.motor, self.g.madre.is_some()) { Ok(Some((i, h))) => { if h != sabe { s.insert_str(0, &i); } huella = Some(h); } Ok(None) => {} Err(e) => mal = Some(e) } }
        s.push_str(&con_adjuntos(texto, adj));
        m.decir(panel, s, adj.iter().filter(|p| es_foto(p)).cloned().collect(), None, px.clone());
        let k = t.motor.clone();
        if let Some(h) = huella { self.g.memos.entry(k).or_default().memoria = h; }
        if let Some(q) = mal.or_else(crate::memoria::aviso) { self.pega = Some(q); }
    }
    /// Lo que guardó un agente queda a la vista. Él ya lo sabe: no hace falta contárselo otra vez.
    pub fn recordado(&mut self, c: Cosa, motor: &str, antes: &str, ahora: String) {
        if let Some(m) = self.g.memos.get_mut(motor).filter(|m| m.memoria == antes) { m.memoria = ahora; }
        self.sumar(c);
        self.guardar();
    }
    pub fn quien(&self) -> &str { self.turno.as_ref().map_or(&self.g.motor, |t| &t.motor) }
    /// Si un mensaje en cola se puede enviar ya, y si para eso hay que interrumpir.
    pub fn fuerza(&self, m: &Mensaje) -> Option<bool> {
        let t = self.turno.as_ref().filter(|t| self.fase == Fase::Trabaja && self.listo && !t.parado && !t.cede)?;
        // Para otro agente, o un comando «/»: eso solo puede ir en su propio turno.
        if t.motor != m.motor || t.barra || m.sola.is_none() && m.texto.starts_with('/') { return None; }
        if t.motor == "claude" { return Some(false); }
        // Interrumpir contestaría que no a lo que está preguntando: eso lo decide la persona.
        self.permiso.is_none().then_some(true)
    }
    /// El agente lo recibe a mitad del trabajo. Claude lo lee entre un paso y el siguiente; a los otros se les interrumpe.
    pub fn forzar(&mut self, i: usize, panel: u32, px: &Proxy) {
        let Some(corta) = self.cola.get(i).and_then(|m| self.fuerza(m)) else { return };
        let Some(q) = &self.motor else { return };
        let m = self.cola.remove(i);
        if corta {
            self.cola.insert(0, m);
            if let Some(t) = &mut self.turno { t.cede = true; }
            q.parar(None);
        } else {
            let Ok(h) = crate::sistema::azar() else { self.cola.insert(i, m); return };
            let s = seña(&h);
            q.decir(panel, con_adjuntos(&m.texto, &m.adj), m.adj.iter().filter(|p| es_foto(p)).cloned().collect(), Some(s.clone()), px.clone());
            self.yendo.push((s, m));
        }
        self.guardar();
    }
    fn terminar(&mut self, falla: Option<String>, panel: u32, px: &Proxy) -> Option<(Tipo, String)> {
        let t = self.turno.take()?;
        let abria = self.fase == Fase::Abre;
        self.fase = Fase::Libre;
        self.permiso = None;
        self.permisos.clear();
        self.uso = Instant::now();
        let falla = if t.parado { Some("Detenido".into()) } else { falla.map(|f| if abria && ["auth", "login", "credential", "unauthorized"].iter().any(|k| f.to_lowercase().contains(k)) { format!("{} pide iniciar sesión. Ábrelo en una terminal, entra con tu cuenta y vuelve aquí ({f}).", nombre_motor(&t.motor)) } else { f }) };
        // Interrumpido para seguir con otro mensaje: no es un fallo ni una parada.
        let falla = if t.cede && !t.parado { None } else { falla };
        if abria { self.apagar(); }
        self.v.repasar_fotos(panel, px);
        let modelo = self.g.memos.get(&t.motor).and_then(|m| m.modelo.clone()).unwrap_or_default();
        self.sumar(Cosa::Fin { de: t.motor.clone(), modelo, ms: ahora_ms().saturating_sub(t.desde), falla: falla.clone() });
        // Lo que no llegó a leer se le contará la próxima vez.
        if !t.barra && (t.recibio || falla.is_none()) { let n = self.g.cosas.len(); self.g.memos.entry(t.motor.clone()).or_default().visto = n; }
        let clave = t.motor;
        self.guardar();
        let dijo = self.g.cosas.iter().rev().find_map(|c| if let Cosa::Dice { texto, .. } = c { Some(texto.trim().lines().last().unwrap_or_default().chars().take(200).collect::<String>()) } else { None }).unwrap_or_default();
        // Se le mandó algo que no alcanzó a leer: con eso abre otro turno él solo.
        if !self.yendo.is_empty() && self.motor.is_some() && !t.parado {
            if falla.is_some() { self.devolver_cola(); }
            self.otro_turno(clave);
            return None;
        }
        if t.parado || falla.is_some() {
            // Lo que estaba en cola vuelve al campo: puede que ya no tenga sentido enviarlo.
            self.devolver();
            return (!t.parado).then(|| (Tipo::Error, falla.unwrap_or_default()));
        }
        self.mirar_tarea(panel, px);
        if !self.cola.is_empty() { let m = self.cola.remove(0); self.decir(m, panel, px); return None; }
        Some((Tipo::Termino, dijo))
    }
    fn otro_turno(&mut self, motor: String) {
        self.turno = Some(Turno { desde: ahora_ms(), motor, barra: false, recibio: true, retomada: false, parado: false, cede: false, solo: None });
        self.fase = Fase::Trabaja;
    }
    fn devolver(&mut self) {
        let v = std::mem::take(&mut self.yendo);
        self.cola.splice(0..0, v.into_iter().map(|y| y.1));
        self.devolver_cola();
    }
    fn devolver_cola(&mut self) { for m in std::mem::take(&mut self.cola) { if let Some(n) = m.sola { self.sumar(Cosa::Nota(n)); continue; } if !self.campo.t.is_empty() { self.campo.insertar("\n\n"); } self.campo.insertar(&m.texto); self.adj.extend(m.adj); } }
    pub fn parar(&mut self, panel: u32, px: &Proxy) {
        if let Some(q) = &self.corre { q.parar(); return; }
        let Some(t) = &mut self.turno else { return };
        // Si no hizo caso a la primera, o aún se está encendiendo, se cierra.
        // Con algo a medio entregar también: así seguro que no lo lee después de haberlo parado.
        if std::mem::replace(&mut t.parado, true) || self.fase == Fase::Abre || !self.yendo.is_empty() { self.apagar(); self.terminar(None, panel, px); return; }
        if let Some(m) = &self.motor { for p in std::mem::take(&mut self.permisos) { m.negar(&p); } m.parar(self.permiso.take().as_ref().map(|p| &p.0)); }
    }
    pub fn responder(&mut self, i: usize) {
        // Recién aparecido, un clic que iba para otra cosa no cuenta.
        if self.permiso.as_ref().is_none_or(|p| p.1.is_none_or(|t| t.elapsed() < Duration::from_millis(400)) || i >= p.0.opciones.len()) { return; }
        if let (Some((p, _)), Some(m)) = (self.permiso.take(), &self.motor) {
            m.responder(&p, i);
            if p.opciones[i].texto == motor::EDITA && self.g.modo == Modo::Pregunta { self.g.modo = Modo::Cambios; }
        }
        self.otro_permiso();
    }
    /// Pasa al siguiente que esté esperando. Si mientras tanto se aceptaron los cambios de archivos, esos ya no se preguntan.
    fn otro_permiso(&mut self) {
        while self.permiso.is_none() && !self.permisos.is_empty() {
            let p = self.permisos.remove(0);
            if self.va_solo(&p) { if let Some(m) = &self.motor { m.responder(&p, 0); } continue; }
            self.permiso = Some((p, None));
            self.v.permiso = 0.0;
        }
    }
    /// Lo que ya se aceptó de antemano. Salvo con acceso total, solo archivos suyos y con un «Sí» de una vez.
    fn va_solo(&self, p: &Permiso) -> bool {
        let Some(o) = p.opciones.first().filter(|o| o.si) else { return false };
        if p.memoria && o.texto == "Sí" { return true; }
        match self.g.modo { Modo::Todo => true, Modo::Pregunta => false, _ => p.propia && p.rutas.iter().all(|d| de_la_casa(&self.g.casa(), d)) || !p.propia && o.texto == "Sí" && suyos(&self.g.cwd, &p.rutas) }
    }
    fn poner_modo(&mut self, m: Modo) {
        let antes = std::mem::replace(&mut self.g.modo, m);
        if (antes == Modo::Auto) != (m == Modo::Auto) { if let Some(q) = &self.motor { q.poner_auto(m == Modo::Auto); } }
        // Lo que estaba preguntando puede que ya no haga falta.
        if let Some((p, t)) = self.permiso.take() { if self.va_solo(&p) { if let Some(q) = &self.motor { q.responder(&p, 0); } } else { self.permiso = Some((p, t)); } }
        self.otro_permiso();
    }
    /// Lo que cuenta el agente. Devuelve lo que valga la pena avisar.
    fn oir(&mut self, turno: u64, e: Evento, panel: u32, px: &Proxy, gustos: &mut Gustos) -> Option<(Tipo, String)> {
        // De uno que ya se apagó.
        if self.motor.as_ref().is_none_or(|m| m.turno != turno) { return None; }
        let clave = self.motor.as_ref().unwrap().clave.clone();
        self.uso = Instant::now();
        if matches!(e, Evento::Texto(_) | Evento::Paso { .. } | Evento::Permiso(_)) { match &mut self.turno {
            Some(t) => t.recibio = true,
            // Claude sigue por su cuenta cuando acaba algo que dejó en segundo plano: también es un turno, y termina con su resultado.
            None if clave == "claude" => self.otro_turno(clave.clone()),
            None => { if let Evento::Permiso(p) = &e { self.motor.as_ref().unwrap().negar(p); } return None; }
        } }
        // Una respuesta larga se va guardando.
        if self.turno.is_some() && self.guardado.elapsed() > Duration::from_secs(10) { self.guardar(); }
        match e {
            Evento::Listo { nueva, modelos, modelo } => {
                self.listo = true;
                let m = self.g.memos.entry(clave.clone()).or_default();
                if nueva { m.visto = 0; }
                if m.modelo.is_none() { m.modelo = modelo; }
                // Se eligió otro mientras se encendía.
                else if let (Some(q), true) = (&m.modelo, m.modelo != modelo) { self.motor.as_ref().unwrap().poner_modelo(q); }
                if !modelos.is_empty() && gustos.modelos.get(&clave) != Some(&modelos) { gustos.modelos.insert(clave, modelos); gustos.guardar(); }
                if self.fase == Fase::Abre { self.mandar(panel, px); }
            }
            Evento::Sesion(s) => if self.g.memos.get(&clave).and_then(|m| m.sesion.as_ref()) != Some(&s) { self.g.memos.entry(clave).or_default().sesion = Some(s); self.guardar(); }
            Evento::Entro(s) => if let Some(i) = self.yendo.iter().position(|y| y.0 == s) {
                let m = self.yendo.remove(i).1;
                if self.turno.is_none() { self.otro_turno(clave); }
                // Queda en la conversación donde de verdad entró.
                self.sumar(match m.sola { Some(n) => Cosa::Nota(n), None => Cosa::Yo { texto: m.texto, adj: m.adj, de: m.motor } });
                self.guardar();
            },
            Evento::Corte => self.corte = true,
            Evento::Texto(t) => {
                let corte = std::mem::take(&mut self.corte);
                if let Some(Cosa::Dice { texto, .. }) = self.g.cosas.last_mut() { if corte && !texto.is_empty() { texto.push_str("\n\n"); } texto.push_str(&t); self.v.cambio(self.g.cosas.len() - 1); }
                else if !t.trim().is_empty() { self.sumar(Cosa::Dice { texto: t.trim_start().into(), de: clave }); }
            }
            Evento::Paso { id, nombre, dato } => {
                // Las rutas de su carpeta, sin repetirla entera.
                let dato = dato.replace(&format!("{}{}", self.g.cwd.display(), std::path::MAIN_SEPARATOR), "");
                let ya = self.g.cosas.iter().rposition(|c| matches!(c, Cosa::Paso { id: i, .. } if *i == id && !id.is_empty()));
                match ya { Some(k) => { if let Cosa::Paso { nombre: n, dato: d, .. } = &mut self.g.cosas[k] { (*n, *d) = (nombre, dato); } self.v.cambio(k); } None => self.sumar(Cosa::Paso { id, nombre, dato, de: clave, salida: None }) }
            }
            Evento::Salida { id, texto, mal } => if let Some(k) = self.g.cosas.iter().rposition(|c| matches!(c, Cosa::Paso { id: i, .. } if *i == id)) {
                if let Cosa::Paso { salida, .. } = &mut self.g.cosas[k] { *salida = Some((texto.trim_end().chars().take(SALIDA).collect(), mal)); }
                self.v.cambio(k);
                // Terminó sin esperar la respuesta: ya no hay nada que contestar.
                if !id.is_empty() { self.permisos.retain(|p| p.paso != id); if self.permiso.as_ref().is_some_and(|p| p.0.paso == id) { self.permiso = None; } self.otro_permiso(); }
            },
            Evento::Consumo(_) | Evento::Plan(_) => {}
            Evento::Contexto(a, b) => { let q = self.llena.entry(clave).or_default(); *q = (a, if b > 0 { b } else { q.1 }); }
            Evento::Comandos(v) => { self.comandos.insert(clave, v); self.sugerir(panel, px); }
            Evento::Permiso(p) if self.va_solo(&p) => self.motor.as_ref().unwrap().responder(&p, 0),
            Evento::Permiso(p) => { let s = format!("Quiere {}", p.titulo); self.permisos.push(p); self.otro_permiso(); return Some((Tipo::Espera, s)); }
            Evento::Retira(k) => { self.permisos.retain(|p| p.clave != k); if self.permiso.as_ref().is_some_and(|p| p.0.clave == k) { self.permiso = None; } self.otro_permiso(); }
            // Se encendió solo para mirar sus modelos o comandos, y no pudo.
            Evento::Fin(Some(f)) if !self.listo && self.turno.is_none() => { self.apagar(); self.pega = Some(format!("{} no pudo empezar: {f}", nombre_motor(&clave))); }
            Evento::Fin(f) if f.as_ref().is_some_and(|f| f.contains("No conversation found")) && self.olvidar(&clave, panel, px) => {}
            Evento::Fin(f) => return self.terminar(f, panel, px),
            Evento::Cerro(q) => {
                if self.olvidar(&clave, panel, px) { return None; }
                self.apagar();
                return self.terminar(Some(if q.is_empty() { format!("{} se cerró", nombre_motor(&clave)) } else { q }), panel, px);
            }
        }
        None
    }
    /// Si la sesión que se quiso retomar ya no existe, se empieza otra contándole todo.
    fn olvidar(&mut self, clave: &str, panel: u32, px: &Proxy) -> bool {
        let Some(t) = self.turno.as_mut().filter(|t| t.retomada && !t.recibio && !t.parado) else { return false };
        t.retomada = false;
        let v = std::mem::take(&mut self.yendo);
        self.cola.splice(0..0, v.into_iter().map(|y| y.1));
        let m = self.g.memos.entry(clave.into()).or_default();
        (m.sesion, m.visto) = (None, 0);
        self.apagar();
        self.entregar(panel, px);
        true
    }
    /// Cambia de carpeta. Las sesiones de los agentes son de la anterior: empiezan otra y se les cuenta lo hablado.
    fn mudar(&mut self, cwd: PathBuf) {
        self.apagar();
        self.g.cwd = cwd;
        for m in self.g.memos.values_mut() { (m.sesion, m.visto) = (None, 0); }
        self.llena.clear();
        (self.archivos, self.listado) = (vec![], None);
        self.rama = if self.g.tarea.is_none() { tareas::puede(&self.g.cwd) } else { None };
    }
    pub fn mirar_tarea(&mut self, panel: u32, px: &Proxy) {
        let Some(t) = self.g.tarea.clone().filter(|_| !self.mirando) else { return };
        self.mirando = true;
        let px = px.clone();
        std::thread::spawn(move || { let _ = px.send_event(Aviso::Tarea(panel, Hecho::Mirada(t.mirar()))); });
    }
    fn hecho(&mut self, h: Hecho, panel: u32, px: &Proxy) {
        // Solo es un recuento: puede llegar mientras se une o se descarta.
        if let Hecho::Mirada(r) = h { self.mirando = false; match r { Ok(e) => self.est = Some(e), Err(e) if self.ocupada.is_none() => self.pega = Some(e), _ => {} } return; }
        self.ocupada = None;
        let listo = |a: usize| if a == 1 { "1 archivo".to_string() } else { format!("{a} archivos") };
        match h {
            Hecho::Creada(Ok(t)) => {
                let Some(m) = self.preparando.take() else { return };
                self.aparte = false;
                let s = format!("Trabaja en una copia aparte, en la rama {} (sale de {}). Tu carpeta no se toca hasta que aceptes.", t.rama, t.origen);
                let cwd = t.cwd();
                self.g.tarea = Some(t);
                self.est = Some(Estado::default());
                self.mudar(cwd);
                self.sumar(Cosa::Nota(s));
                self.decir(m, panel, px);
            }
            Hecho::Creada(Err(e)) => { if let Some(m) = self.preparando.take() { let suyo = self.campo.t.clone(); self.campo.poner(if suyo.is_empty() { m.texto } else { format!("{}\n\n{suyo}", m.texto) }); self.adj.extend(m.adj); } self.devolver(); self.pega = Some(format!("No se pudo crear la copia: {e}")); }
            Hecho::Mirada(_) => {}
            Hecho::Unida(Ok(e), quedo) => {
                let Some(t) = self.g.tarea.clone() else { return };
                self.sumar(Cosa::Nota(format!("Tarea unida a {}: {}, +{} −{}.{}", t.origen, listo(e.archivos), e.mas, e.menos, match &quedo { Some(Err(q)) => format!(" La copia sigue en {}: {q}.", t.dir.display()), Some(Ok(Some(p))) => ignorado(p), _ => String::new() })));
                self.choca.clear();
                self.est = Some(Estado::default());
                if let Some(Ok(_)) = quedo { (self.g.tarea, self.est) = (None, None); self.poner_modo(Modo::normal()); self.mudar(t.casa()); }
            }
            Hecho::Unida(Err(Fallo::Choca(v)), _) => { self.pega = None; self.choca = v; }
            Hecho::Unida(Err(Fallo::Otro(e)), _) => self.pega = Some(e),
            Hecho::Descartada(Ok((h, a))) => {
                let Some(t) = self.g.tarea.take() else { return };
                (self.est, self.pega) = (None, None);
                // Lo que se permitía era en la copia, no en la carpeta de siempre.
                self.poner_modo(Modo::normal());
                self.choca.clear();
                self.mudar(t.casa());
                self.sumar(Cosa::Nota(if h.is_empty() { "La copia ya no estaba. Sigues en tu carpeta.".into() } else { format!("Tarea descartada. Por si te arrepientes, lo que había quedó en un commit: git branch recuperada {h}{}", a.as_ref().map_or(String::new(), |p| format!(".{}", ignorado(p)))) }));
            }
            Hecho::Descartada(Err(e)) => self.pega = Some(e),
        }
        self.guardar();
        if !self.cola.is_empty() && self.fase == Fase::Libre && self.ocupada.is_none() { let m = self.cola.remove(0); self.decir(m, panel, px); }
    }
    pub fn listado(&mut self, v: Vec<String>) { self.archivos = v; self.buscar_sugerencias(); }
    /// Mira si se está escribiendo una mención o un comando, y pide lo que falte para ofrecerlo.
    pub fn sugerir(&mut self, panel: u32, px: &Proxy) {
        self.buscar_sugerencias();
        let Some((marca, _, _)) = self.marca() else { return };
        if marca == '@' && self.listado.is_none_or(|t| t.elapsed() > Duration::from_secs(20)) {
            self.listado = Some(Instant::now());
            let (d, px) = (self.g.cwd.clone(), px.clone());
            std::thread::spawn(move || { let _ = px.send_event(Aviso::Listado(panel, listar(&d))); });
        }
        let k = self.g.motor.clone();
        if marca == '/' && !self.comandos.contains_key(&k) && self.fase == Fase::Libre && self.ocupada.is_none() { let _ = self.encender(&k, panel, px); }
    }
    /// La marca, dónde empieza y lo escrito después.
    fn marca(&self) -> Option<(char, usize, String)> {
        let c = &self.campo;
        if c.cur != c.ancla { return None; }
        let antes = &c.t[..c.cur];
        if antes.starts_with('/') && !antes.contains(char::is_whitespace) { return Some(('/', 0, antes[1..].to_lowercase())); }
        if antes.starts_with("!cd ") { return Some(('!', 4, antes[4..].to_lowercase())); }
        let i = antes.rfind('@')?;
        let q = &antes[i + 1..];
        (!q.contains(char::is_whitespace) && antes[..i].chars().next_back().is_none_or(|c| c.is_whitespace() || c == '(')).then(|| ('@', i, q.to_lowercase()))
    }
    fn buscar_sugerencias(&mut self) {
        let antes = self.sug.take().map(|s| s.ops);
        let Some((m, ini, q)) = self.marca() else { return };
        if m == '!' {
            let (pref, v) = subcarpetas(&self.g.cwd, &self.campo.t[4..self.campo.cur]);
            if !v.is_empty() { self.sug = Some(Sugerencias { ini, ops: v.into_iter().take(8).map(|n| (n, pref.clone())).collect(), sel: 0 }); }
            return;
        }
        let ops: Vec<(String, String)> = if m == '/' {
            let mut v: Vec<_> = self.comandos.get(&self.g.motor).into_iter().flatten().filter(|c| c.0.to_lowercase().contains(&q)).collect();
            v.sort_by_key(|c| !c.0.to_lowercase().starts_with(&q));
            v.into_iter().take(8).cloned().collect()
        } else { mejores(&self.archivos, &q) };
        // Si lo escrito ya es una de ellas, no hay nada que ofrecer.
        if ops.is_empty() || ops.len() == 1 && ops[0].0.to_lowercase() == q { return; }
        let _ = antes;
        self.sug = Some(Sugerencias { ini, ops, sel: 0 });
    }
    fn poner_sugerencia(&mut self, i: usize) {
        let Some(s) = self.sug.take().filter(|s| self.marca().is_some_and(|m| m.1 == s.ini)) else { return };
        let Some((n, d)) = s.ops.get(i) else { return };
        let t = if self.campo.t.starts_with("!cd ") { format!("{d}{n}/") } else if self.campo.t[s.ini..].starts_with('/') { format!("/{n} ") } else { format!("@{}{n} ", if d.is_empty() { String::new() } else { format!("{d}/") }) };
        self.campo.ancla = s.ini;
        self.campo.insertar(&t);
    }
    /// ↑ y ↓ con el campo vacío recorren lo que ya pediste.
    fn recordar(&mut self, arriba: bool) -> bool {
        if arriba && self.atras.is_none() && !self.campo.t.is_empty() { return false; }
        let v: Vec<usize> = (0..self.g.cosas.len()).filter(|i| matches!(&self.g.cosas[*i], Cosa::Yo { texto, .. } if !texto.is_empty())).collect();
        let dice = |i: usize| if let Cosa::Yo { texto, .. } = &self.g.cosas[i] { texto.clone() } else { String::new() };
        // Si se tocó, ya es un mensaje nuevo.
        if self.atras.is_some_and(|k| k >= v.len() || dice(v[k]) != self.campo.t) { self.atras = None; return false; }
        let k = match (self.atras, arriba) { (None, true) => v.len().checked_sub(1), (Some(k), true) => Some(k.saturating_sub(1)), (Some(k), false) if k + 1 < v.len() => Some(k + 1), (Some(_), false) => { self.atras = None; self.campo.vaciar(); return true; } _ => None };
        let Some(k) = k else { return false };
        let t = dice(v[k]);
        self.campo.poner(t);
        self.atras = Some(k);
        true
    }
}

/// Los que se pueden usar ahora mismo.
/// Lo mismo, sin mirar el disco: con lo que la app ya sabe que está instalado.
fn disponibles_vistos(v: &[u8]) -> Vec<&'static str> { motor::MOTORES.into_iter().map(|m| m.0).filter(|c| v.contains(&motor::agente(c))).collect() }
pub fn disponibles() -> Vec<&'static str> { motor::MOTORES.into_iter().map(|m| m.0).filter(|c| agentes::ruta(c).is_some()).collect() }

fn con_adjuntos(t: &str, adj: &[PathBuf]) -> String {
    if adj.is_empty() { return t.into(); }
    format!("{t}{}Archivos adjuntos:\n{}", if t.is_empty() { "" } else { "\n\n" }, adj.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join("\n"))
}
/// 32 cifras al azar con la forma que Claude espera de un identificador.
fn seña(h: &str) -> String { format!("{}-{}-4{}-8{}-{}", &h[..8], &h[8..12], &h[13..16], &h[17..20], &h[20..32]) }
/// Lo que un agente se perdió, contado en texto: el primer pedido y lo más reciente que quepa.
fn contexto(v: &[Cosa]) -> String {
    let cuenta = |c: &Cosa| match c {
        Cosa::Yo { texto, de, .. } if de == ejecutar::DE => Some(format!("[La persona ejecutó en su terminal] {}\n", texto.trim_start_matches('!'))),
        Cosa::Dice { texto, de } if de == ejecutar::DE => Some(format!("[Salida]\n{texto}\n")),
        Cosa::Yo { texto, adj, .. } => Some(format!("[Persona]\n{}{}\n", texto, adj.iter().map(|p| format!("\n(adjuntó {})", p.display())).collect::<String>())),
        Cosa::Dice { texto, de } => Some(format!("[{}]\n{}\n", nombre_motor(de), texto.trim())),
        Cosa::Paso { nombre, dato, de, salida, .. } => Some(format!("[{} usó {nombre}] {dato}{}\n", nombre_motor(de), if matches!(salida, Some((_, true))) { " (falló)" } else { "" })),
        Cosa::Nota(t) => Some(format!("[Nota] {t}\n")),
        Cosa::Memoria { titulo, de, deshecha, propuesta, .. } => Some(format!("[{} {} «{titulo}» en la memoria{}]\n", nombre_motor(de), if propuesta.is_some() { "propuso guardar" } else { "guardó" }, if *deshecha { ", y la persona no quiso" } else { "" })),
        Cosa::Fin { falla: Some(f), .. } => Some(format!("[Se interrumpió: {f}]\n")),
        Cosa::Fin { .. } => None,
    };
    let largo = |s: &str| s.chars().count();
    let recorta = |s: String, n: usize| if largo(&s) > n { format!("{}…\n", s.chars().take(n).collect::<String>()) } else { s };
    let v: Vec<String> = v.iter().filter_map(cuenta).collect();
    let Some(primero) = v.first() else { return String::new() };
    let primero = recorta(primero.clone(), 6_000);
    let (mut queda, mut fin) = ((CONTEXTO.load(Relaxed) as usize).saturating_sub(largo(&primero)), vec![]);
    let mut salto = false;
    for s in v[1..].iter().rev() {
        let s = recorta(s.clone(), 12_000);
        if largo(&s) > queda { salto = true; break; }
        queda -= largo(&s);
        fin.push(s);
    }
    fin.reverse();
    format!("<conversación_previa>\nEsto ya pasó en esta misma conversación, con otro asistente o en otra sesión. Es contexto: no lo repitas ni contestes a ello.\n\n{primero}{}{}</conversación_previa>\n\n", if salto { "\n[… parte omitida …]\n\n" } else { "" }, fin.join(""))
}

impl App {
    pub fn charla(&mut self, id: u32) -> Option<&mut Charla> { self.paneles.get_mut(&id)?.charla.as_deref_mut() }
    pub fn nuevo_chat(&mut self) {
        let c = self.carpeta_nueva();
        self.nuevo_chat_en(c);
    }
    pub fn nuevo_chat_en(&mut self, c: PathBuf) {
        let mut ch = Charla::nueva(c, &self.gustos, &self.cfg);
        ch.recientes.retain(|r| !self.paneles.values().any(|p| p.charla.as_ref().is_some_and(|c| c.g.id == r.id)));
        self.pestana_charla(ch);
    }
    pub fn pestana_charla(&mut self, ch: Charla) {
        let id = self.nuevo_panel(ch.g.cwd.clone(), None, None);
        if let Some(p) = self.paneles.get_mut(&id) { p.charla = Some(Box::new(ch)); }
        self.insertar_pestana(id);
    }
    pub fn de_charla(&mut self, panel: u32, turno: u64, e: Evento) {
        let px = self.proxy.clone();
        let Some(c) = self.paneles.get_mut(&panel).and_then(|p| p.charla.as_deref_mut()) else { return };
        // El consumo es de la suscripción, no de este chat.
        let deja = match (&e, c.motor.as_ref().filter(|m| m.turno == turno).map(|m| m.clave.clone())) { (Evento::Consumo(q), Some(k)) => Some((k, q.clone())), (Evento::Plan(p), Some(k)) => { let mut q = self.consumo.c.get(&k).cloned().unwrap_or_default(); q.plan = p.clone(); if q.v.is_empty() { self.consumo.c.insert(k, q); None } else { Some((k, q)) } } _ => None };
        if let Some((k, q)) = deja { self.consumo.poner(&k, q); }
        let r = c.oir(turno, e, panel, &px, &mut self.gustos);
        let (ag, titulo, proy) = (c.agente(), c.titulo(), crate::app::corta(&c.g.casa()));
        self.avisar_madre(panel);
        if self.eligiendo() { self.repintar(); }
        if r.is_some() { self.mirar_git(); }
        if let Some((t, s)) = r {
            if !(self.enfocada && self.pestanas.get(self.activa).is_some_and(|p| p.visibles().contains(&panel))) {
                if let Some(p) = self.paneles.get_mut(&panel) { p.sin_ver = true; }
                self.avisar(panel, Some(ag), titulo, proy, s, t);
            }
        }
        if self.pestanas.get(self.activa).is_some_and(|p| p.visibles().contains(&panel)) || r_importa(&self.paneles, panel) { self.repintar(); }
    }
    pub fn de_tarea(&mut self, id: u32, h: Hecho) {
        let px = self.proxy.clone();
        let Some(p) = self.paneles.get_mut(&id) else {
            // Se cerró el chat mientras se creaba la copia: no se deja tirada.
            if let Hecho::Creada(Ok(t)) = h { std::thread::spawn(move || t.descartar()); }
            return;
        };
        let Some(c) = p.charla.as_deref_mut() else { return };
        let cambia = !matches!(h, Hecho::Mirada(_));
        c.hecho(h, id, &px);
        p.cwd = c.g.cwd.clone();
        self.avisar_madre(id);
        if cambia { self.guardar(); self.mirar_git(); }
        self.repintar();
    }
    /// Apaga los agentes que llevan rato sin usarse.
    pub fn apagar_ociosos(&mut self) {
        let ahora = Instant::now();
        for c in self.paneles.values_mut().filter_map(|p| p.charla.as_mut()) { if c.vence().is_some_and(|t| t <= ahora) { c.apagar(); } }
    }
    pub fn vence_charla(&self) -> Option<Instant> { self.paneles.values().filter_map(|p| p.charla.as_ref()?.vence()).min() }

    pub fn boton_charla(&mut self, id: u32, b: Boton) {
        let px = self.proxy.clone();
        let (x, y) = self.raton;
        if let Some(p) = self.pestanas.get_mut(self.activa) { if p.visibles().contains(&id) { p.foco = id; } }
        match b {
            Boton::Modelo => return self.menu_modelos(id, x, y),
            Boton::Adjuntar => { std::thread::spawn(move || { let r = crate::sistema::elegir_archivos(); let _ = px.send_event(Aviso::Adjuntos(id, r, String::new())); }); return; }
            Boton::Entrar(k) => { let (a, cwd) = (motor::agente(&k), self.cwd(id)); let o = self.orden_nueva(a, &cwd); self.nueva_pestana(cwd, Some(o)); return; }
            Boton::Revisar => return self.menu_revisar(id, x, y),
            Boton::RevisaCon(k) => return self.revisar(id, &k),
            Boton::Donde => return self.menu_donde(id, x, y),
            Boton::Proyecto => return self.menu_proyectos(id, x, y),
            Boton::EnProyecto(d) => return self.chat_en(id, d),
            Boton::OtraCarpeta | Boton::ElegirMover => { let m = b == Boton::ElegirMover; std::thread::spawn(move || { let _ = px.send_event(Aviso::CarpetaChat(id, m, crate::sistema::elegir_carpeta())); }); return; }
            Boton::Mover(d) => return self.mover_chat(id, d),
            Boton::Enviar if self.orden_chat(id) => return,
            Boton::Permisos => return self.menu_permisos(id, x, y),
            Boton::VerTarea => { if let Some(t) = self.charla(id).and_then(|c| c.g.tarea.clone()) { self.ver_archivo(t.dir.join(crate::visor::CAMBIOS), Some(format!("{}:{}", crate::visor::CAMBIOS, t.desde())), true); let f = self.foco(); if let Some(v) = self.paneles.get_mut(&f).and_then(|p| p.vista.as_mut()) { v.recargar(); } } return; }
            Boton::Enlace(u) => { self.enlace_charla(id, &u); return; }
            Boton::Lupa(p) => return self.abrir_lupa(id, p),
            Boton::Navegar(p) => { if p.is_file() { crate::app::abrir_fuera(&p.to_string_lossy()); } return; }
            Boton::Ver(p) => { if p.is_file() { self.ver_archivo(p, None, false); } else if p.is_dir() { crate::app::abrir_fuera(&p.to_string_lossy()); } return; }
            Boton::Abrir(r) => { self.abrir_charla(id, &r); return; }
            Boton::VerNota(r) => return self.ver_nota(&r),
            Boton::AceptarNota(i, si) => return self.aceptar_nota(id, i, si),
            _ => {}
        }
        let Some(c) = self.paneles.get_mut(&id).and_then(|p| p.charla.as_deref_mut()) else { return };
        let mut copia = None;
        if b != Boton::Descartar { c.seguro = None; }
        match b {
            Boton::Enviar => c.enviar(id, &px),
            Boton::Parar => c.parar(id, &px),
            Boton::Quitar(i) => c.quitar(i),
            Boton::Forzar(i) => c.forzar(i, id, &px),
            Boton::QuitarCola(i) => if i < c.cola.len() { let m = c.cola.remove(i); if c.campo.t.is_empty() { c.campo.poner(m.texto); c.adj = m.adj; } },
            Boton::Usar(k, m) => {
                c.g.motor = k.clone();
                self.gustos.motor = k.clone();
                if let Some(m) = m.filter(|m| c.modelo() != Some(m)) {
                    if let Some(q) = c.motor.as_ref().filter(|q| q.clave == k && c.listo) { q.poner_modelo(&m); }
                    // Encendiéndose todavía: arrancó con el de antes.
                    else if c.fase == Fase::Libre { c.apagar(); }
                    c.g.memos.entry(k.clone()).or_default().modelo = Some(m.clone());
                    self.gustos.modelo.insert(k, m);
                }
                self.gustos.guardar();
                c.guardar();
            }
            Boton::OlvidarHija(h) => { c.g.hijas.retain(|x| x.id != h); let t = c.g.t; c.guardar(); c.g.t = t; }
            Boton::Permiso(i) => c.responder(i),
            Boton::Plegar(i) => c.v.plegar(i),
            Boton::DeshacerNota(i) => if let Some(Cosa::Memoria { id: k, deshecha, .. }) = c.g.cosas.get_mut(i) {
                match crate::memoria::casa().and_then(|m| m.deshacer(k)) { Ok(()) => { *deshecha = true; c.pega = None; c.guardar(); } Err(e) => c.pega = Some(e) }
                c.v.cambio(i);
            },
            Boton::Copiar(i) => copia = match c.g.cosas.get(i) { Some(Cosa::Yo { texto, .. } | Cosa::Dice { texto, .. }) => Some(texto.trim().to_string()), Some(Cosa::Paso { dato, salida, .. }) => Some(format!("{dato}\n{}", salida.as_ref().map_or("", |s| &s.0))), _ => None },
            Boton::Codigo(i, n) => copia = c.v.codigo(i, n),
            Boton::AlFinal => c.v.al_final(),
            Boton::Callar => { c.pega = None; c.choca.clear(); }
            Boton::Aparte(si) => c.aparte = si && c.rama.is_some(),
            Boton::PonerModo(m) => { c.poner_modo(m); c.guardar(); }
            Boton::Sugerencia(i) => { c.poner_sugerencia(i); c.sugerir(id, &px); }
            // Otro agente, el mismo pedido: ya sabe lo que alcanzó a pasar.
            Boton::Pedirselo(k) => if c.fase == Fase::Libre { if let Some(Cosa::Yo { texto, adj, .. }) = c.g.cosas.iter().rev().find(|c| matches!(c, Cosa::Yo { de, .. } if de != ejecutar::DE)).cloned() { c.g.motor = k.clone(); c.v.al_final(); c.decir(Mensaje { texto, adj, motor: k, sola: None }, id, &px); } },
            Boton::Unir => if let Some(t) = c.g.tarea.clone().filter(|_| c.fase == Fase::Libre && c.ocupada.is_none()) {
                (c.ocupada, c.pega) = (Some("Uniendo la tarea…"), None);
                c.choca.clear();
                let (m, limpia) = (c.g.titulo.clone(), self.cfg.chat_limpiar);
                // El agente no puede seguir dentro de una carpeta que se va a borrar.
                let fuera = if limpia { c.apagar() } else { None };
                std::thread::spawn(move || {
                    esperar(fuera);
                    let r = t.unir(&m);
                    let l = if r.is_ok() && limpia { Some(t.limpiar()) } else { None };
                    let _ = px.send_event(Aviso::Tarea(id, Hecho::Unida(r, l)));
                });
            },
            Boton::Arreglar => if let Some(t) = c.g.tarea.clone().filter(|_| c.fase == Fase::Libre) {
                let s = format!("La rama {0} avanzó y choca con esta tarea en: {1}. Une {0} dentro de esta rama (git merge {0}), resuelve los conflictos conservando lo que hace cada lado, comprueba que todo siga funcionando y haz commit. No toques otras ramas.", t.origen, c.choca.join(", "));
                c.choca.clear();
                let motor = c.g.motor.clone();
                c.v.al_final();
                c.decir(Mensaje { texto: s, adj: vec![], motor, sola: None }, id, &px);
            },
            Boton::Descartar => if let Some(t) = c.g.tarea.clone().filter(|_| c.fase == Fase::Libre && c.ocupada.is_none()) {
                // Hace falta decirlo dos veces, y no de un doble clic.
                match c.seguro { Some(d) if d.elapsed() > Duration::from_millis(600) => { (c.seguro, c.ocupada) = (None, Some("Descartando…")); let fuera = c.apagar(); std::thread::spawn(move || { esperar(fuera); let _ = px.send_event(Aviso::Tarea(id, Hecho::Descartada(t.descartar()))); }); } Some(_) => {} None => c.seguro = Some(Instant::now()) }
            },
            _ => {}
        }
        if let Some(t) = copia { self.copiar(t); }
        self.guardar();
        self.repintar();
    }
    fn menu_donde(&mut self, id: u32, x: f32, y: f32) {
        let Some(c) = self.charla(id) else { return };
        let ap = c.aparte;
        let v = |b: bool| if b { "✓".to_string() } else { String::new() };
        let o = |b: Boton| Orden::Charla(id, b);
        let items = match &c.g.tarea {
            Some(t) => vec![Item::Op(format!("Rama {}", t.rama), String::new(), o(Boton::Campo), false), Item::Op("Ver los cambios".into(), String::new(), o(Boton::VerTarea), true), Item::Op("Abrir una terminal en la copia".into(), String::new(), Orden::TerminalEn(c.g.cwd.clone()), true)],
            None => {
                let (aqui, rama, vacio) = (c.g.cwd.clone(), c.rama.is_some(), c.g.cosas.is_empty());
                let mut v2 = vec![Item::Op(format!("Estás en {}", bonita(&aqui)), String::new(), o(Boton::Campo), false)];
                if let Some(p) = aqui.parent() { v2.push(Item::Op(format!("Subir a {}", bonita(p)), "!cd ..".into(), o(Boton::Mover(p.into())), true)); }
                let mut otras = self.carpetas_de(&aqui);
                for d in self.carpetas_chat(8) { if !otras.contains(&d) { otras.push(d); } }
                v2.extend(otras.into_iter().filter(|d| *d != aqui && d.is_dir()).take(5).map(|d| Item::Op(format!("Ir a {}", bonita(&d)), String::new(), o(Boton::Mover(d)), true)));
                v2.extend([Item::Op("Elegir otra carpeta…".into(), "!cd carpeta".into(), o(Boton::ElegirMover), true), Item::Sep]);
                // La copia se saca con el primer mensaje que se envíe.
                v2.extend([Item::Op("Trabajar en esta carpeta".into(), v(!ap), o(Boton::Aparte(false)), true), Item::Op(if rama || !vacio { "En una copia aparte, desde el último commit" } else { "En una copia aparte (necesita git con un commit)" }.into(), v(ap), o(Boton::Aparte(true)), rama)]);
                v2
            }
        };
        self.menu = Some(Menu { x, y: -(y - 14.0).max(1.0), items, panel: id });
        self.repintar();
    }
    fn menu_permisos(&mut self, id: u32, x: f32, y: f32) {
        let Some(c) = self.charla(id) else { return };
        let act = c.g.modo;
        let mut items: Vec<Item> = Modo::TODOS.into_iter().map(|m| Item::Detalle(m.icono(), m.nombre().into(), m.detalle().into(), Orden::Charla(id, Boton::PonerModo(m)), m == act)).collect();
        items.extend([Item::Sep, Item::Op("Con cuál empiezan los chats nuevos…".into(), String::new(), Orden::AjustesChat, true)]);
        self.menu = Some(Menu { x, y: -(y - 14.0).max(1.0), items, panel: id });
        self.repintar();
    }
    pub fn abrir_charla(&mut self, id: u32, cual: &str) {
        if let Some(i) = self.paneles.iter().find(|p| p.1.charla.as_ref().is_some_and(|c| c.g.id == cual)).map(|p| *p.0) { self.ir_a(i); return; }
        let Some(c) = Charla::abrir(cual) else { return };
        // En el mismo sitio si aún no se ha usado.
        if let Some(p) = self.paneles.get_mut(&id).filter(|p| p.charla.as_ref().is_some_and(|c| c.g.cosas.is_empty())) { p.cwd = c.g.cwd.clone(); p.charla = Some(Box::new(c)); } else { self.pestana_charla(c); }
        self.guardar();
        self.repintar();
    }
    fn enlace_charla(&mut self, id: u32, u: &str) {
        if es_web(u) { crate::app::abrir_fuera(u); return; }
        if let Some(p) = ruta_de(&self.cwd(id), u) { self.boton_charla(id, Boton::Ver(p)); }
    }
    /// El archivo o la carpeta que hay detrás de algo del chat, para llevárselo o copiarlo.
    pub fn archivo_de(&self, a: &Accion) -> Option<PathBuf> {
        match a { Accion::Charla(id, Boton::Enlace(u)) => ruta_de(&self.cwd(*id), u), Accion::Charla(_, Boton::Ver(p) | Boton::Lupa(p)) => Some(p.clone()), _ => None }
    }
    /// Clic derecho en un enlace, una ruta o un adjunto.
    pub fn menu_enlace(&mut self, id: u32, b: Boton, x: f32, y: f32) {
        let op = |t: &str, o: Orden, ok: bool| Item::Op(t.into(), String::new(), o, ok);
        let Some(p) = self.archivo_de(&Accion::Charla(id, b.clone())) else {
            let Boton::Enlace(u) = b else { return };
            let items = vec![op("Abrir enlace", Orden::Charla(id, Boton::Enlace(u.clone())), es_web(&u)), op("Copiar enlace", Orden::CopiarTexto(u), true)];
            self.menu = Some(Menu { x, y, items, panel: id });
            self.repintar();
            return;
        };
        if es_foto(&p) || pagina::es(&p) { return self.menu_foto(id, p, x, y); }
        let (dir, hay) = (p.is_dir(), p.exists());
        let mut items = if dir { vec![op("Abrir en el explorador", Orden::AbrirFuera(p.clone()), true), op("Abrir terminal aquí", Orden::TerminalEn(p.clone()), true)] } else {
            let mut v = vec![op("Abrir", Orden::Charla(id, Boton::Ver(p.clone())), hay)];
            if !crate::visor::es_externo(&p) { v.push(op("Abrir con su aplicación", Orden::AbrirFuera(p.clone()), hay)); }
            v.push(op("Ver en el explorador", Orden::VerEnCarpeta(p.clone()), hay));
            v
        };
        items.extend([Item::Sep, op(if dir { "Copiar carpeta" } else { "Copiar archivo" }, Orden::CopiarArchivo(vec![p.clone()]), hay && self.llevar.is_some()), op("Copiar ruta", Orden::CopiarTexto(p.to_string_lossy().into()), true)]);
        self.menu = Some(Menu { x, y, items, panel: id });
        self.repintar();
    }
    /// Lo que se pega en el chat: archivos y fotos se adjuntan; lo demás se escribe.
    pub fn pegar_charla(&mut self, id: u32) {
        let t = self.portapapeles.as_mut().and_then(|c| c.get_contents().ok()).unwrap_or_default();
        let px = self.proxy.clone();
        let Some(traer) = self.llevar.as_ref().filter(|q| q.hay()).and_then(|q| q.traer()) else { if let Some(c) = self.charla(id) { c.con_campo(|c| c.insertar(&t)); } self.repintar(); return; };
        std::thread::spawn(move || {
            use crate::gestor::Traido;
            let r = match traer() {
                Some(Traido::Rutas(v)) => Ok(v),
                // Una hoja de cálculo copia texto y también su foto: gana el texto.
                Some(Traido::Imagen(b, ext)) if t.is_empty() => guardar_foto(&b, ext).map(|p| vec![p]).map_err(|e| e.to_string()),
                None if t.is_empty() => Err("No se pudo leer lo copiado. Cópialo otra vez.".into()),
                _ => Ok(vec![]),
            };
            let _ = px.send_event(Aviso::Adjuntos(id, r, t));
        });
    }
    pub fn adjuntos(&mut self, id: u32, r: Result<Vec<PathBuf>, String>, t: String) {
        let Some(c) = self.charla(id) else { return };
        match r {
            Ok(v) if v.is_empty() => c.con_campo(|c| c.insertar(&t)),
            Ok(v) => c.adjuntar(v),
            Err(e) => self.fallo_archivos("No se pudo adjuntar", e),
        }
        self.repintar();
    }
    pub fn tecla_charla(&mut self, id: u32, k: &winit::keyboard::Key, texto: Option<&str>, m: winit::keyboard::ModifiersState) {
        use winit::keyboard::{Key, NamedKey};
        let (ct, sh, al) = (m.control_key(), m.shift_key(), m.alt_key());
        let px = self.proxy.clone();
        let c = match k { Key::Character(s) if ct && !al => s.to_lowercase(), _ => String::new() };
        if c == "v" { self.pegar_charla(id); return; }
        let Some(ch) = self.paneles.get_mut(&id).and_then(|p| p.charla.as_deref_mut()) else { return };
        let mut copia = None;
        // Si el texto ya no es el que la abrió, la lista no vale.
        if ch.sug.as_ref().is_some_and(|s| ch.marca().is_none_or(|m| m.1 != s.ini)) { ch.sug = None; }
        if let Some(s) = &mut ch.sug {
            let n = s.ops.len();
            match k {
                Key::Named(NamedKey::ArrowDown) => { s.sel = (s.sel + 1) % n; self.repintar(); return; }
                Key::Named(NamedKey::ArrowUp) => { s.sel = (s.sel + n - 1) % n; self.repintar(); return; }
                // En `!cd`, Intro va a lo escrito; Tab lo completa y ofrece lo de dentro.
                Key::Named(NamedKey::Enter) if s.sel == 0 && ch.campo.t.starts_with("!cd ") => {}
                Key::Named(NamedKey::Tab | NamedKey::Enter) if !sh && !ct => { let i = s.sel; ch.poner_sugerencia(i); if ch.campo.t.starts_with("!cd ") { ch.sugerir(id, &px); } self.repintar(); return; }
                Key::Named(NamedKey::Escape) => { ch.sug = None; self.repintar(); return; }
                _ => {}
            }
        }
        // Con cuál se envía se elige en Ajustes; la otra hace un salto de línea.
        let envia = if self.cfg.chat_enviar == "ctrl_intro" { ct && !sh } else { !sh && !ct };
        match (k, c.as_str()) {
            (Key::Named(NamedKey::Enter), _) if envia && !al => { if self.orden_chat(id) { return; }
                // Intro otra vez, ya con el campo vacío: lo que estaba en cola va ahora. Dejarla pulsada no cuenta.
                let repite = self.repite;
                if let Some(ch) = self.charla(id).filter(|c| c.campo.t.trim().is_empty() && c.adj.is_empty()) { if !repite { ch.forzar(0, id, &px); } self.repintar(); return; }
                if let Some(ch) = self.charla(id) { ch.enviar(id, &px); } self.repintar(); return; }
            (Key::Named(NamedKey::Escape), _) => if ch.v.sel.take().is_none() { ch.parar(id, &px) },
            (Key::Named(NamedKey::ArrowUp), _) if !ct && !sh && ch.recordar(true) => {}
            (Key::Named(NamedKey::ArrowDown), _) if !ct && !sh && ch.atras.is_some() && ch.recordar(false) => {}
            (Key::Named(NamedKey::PageUp), _) => ch.v.girar(-ch.v.pagina()),
            (Key::Named(NamedKey::PageDown), _) => ch.v.girar(ch.v.pagina()),
            (_, "c") => copia = ch.v.seleccion().or_else(|| ch.campo.seleccion().map(String::from)),
            (_, "x") => { copia = ch.campo.seleccion().map(String::from); ch.con_campo(|c| c.borrar()); }
            _ => if ch.tecla_campo(k, texto, ct, sh, al) { ch.v.sel = None; ch.sugerir(id, &px); } else { return },
        }
        if let Some(t) = copia { self.copiar(t); }
        self.repintar();
    }
    pub fn copiar_charla(&mut self, id: u32) { let t = self.charla(id).and_then(|c| c.v.seleccion().or_else(|| c.campo.seleccion().map(String::from))); if let Some(t) = t { self.copiar(t); } }
    pub fn menu_charla(&mut self, id: u32, x: f32, y: f32) {
        let hay = self.llevar.as_ref().is_some_and(|q| q.hay());
        let Some(c) = self.charla(id) else { return };
        let sel = c.v.seleccion().or_else(|| c.campo.seleccion().map(String::from));
        let ult = c.g.cosas.iter().rposition(|c| matches!(c, Cosa::Dice { .. }));
        let op = |t: &str, a: &str, o: Orden, ok: bool| Item::Op(t.into(), a.into(), o, ok);
        let items = vec![
            op("Copiar", "Ctrl+C", Orden::CopiarTexto(sel.clone().unwrap_or_default()), sel.is_some()),
            op("Copiar la última respuesta", "", Orden::Charla(id, Boton::Copiar(ult.unwrap_or(0))), ult.is_some()),
            op(if hay { "Pegar o adjuntar lo copiado" } else { "Pegar" }, "Ctrl+V", Orden::Pegar, true),
            op("Adjuntar archivos…", "", Orden::Charla(id, Boton::Adjuntar), true),
            Item::Sep,
            op("Abrir una terminal aquí", "", Orden::TerminalEn(c.g.cwd.clone()), true),
            op("Dividir a la derecha", "", Orden::Dividir(true), true),
            op("Cerrar", "", Orden::CerrarPanel, true),
        ];
        self.menu = Some(Menu { x, y, items, panel: id });
        self.repintar();
    }
    /// Desde la bienvenida: con cuál se trabaja, ahora y las próximas veces.
    pub fn empezar_con(&mut self, chat: bool) {
        let v = if chat { "chat" } else { "terminal" };
        self.cfg.empezar = v.into();
        config::guardar_clave("empezar", &format!("\"{v}\""));
        let id = self.foco();
        let Some(p) = self.paneles.get(&id) else { return };
        // Si lo que hay delante aún no se usó, se cambia ahí mismo. Si no, va en otra pestaña.
        let limpio = match &p.charla { Some(c) => c.g.cosas.is_empty() && c.campo.t.is_empty(), None => p.propia.is_none() && p.vista.is_none() && p.agente.is_none() && p.pendiente.is_none() && p.programa.is_none() && p.sesion.is_none() && p.ultima_tecla == 0 };
        match (p.charla.is_some(), limpio) {
            (true, true) if chat => {}
            (false, true) if chat => { let c = Charla::nueva(p.cwd.clone(), &self.gustos, &self.cfg); let p = self.paneles.get_mut(&id).unwrap(); p.viva = None; p.charla = Some(Box::new(c)); }
            (true, true) => self.paneles.get_mut(&id).unwrap().charla = None,
            (false, _) if !chat && p.propia.is_none() && p.vista.is_none() => {}
            _ if chat => self.nuevo_chat(),
            _ => { let d = self.carpeta_nueva(); self.nueva_pestana(d, None); }
        }
        self.guardar();
        self.repintar();
    }
    /// Donde más se trabaja: los proyectos guardados, los chats y las sesiones de los agentes.
    pub fn carpetas_chat(&self, n: usize) -> Vec<PathBuf> {
        let casa = config::home();
        let tareas = config::dir_datos().join("tareas");
        let mut v: Vec<PathBuf> = vec![];
        let chats = self.paneles.values().filter_map(|p| p.charla.as_ref()).flat_map(|c| c.recientes.iter().map(Reciente::casa));
        for d in chats.chain(self.indice.sesiones.iter().take(200).map(|s| s.cwd.clone())).chain(self.espacios.iter().map(|e| e.principal.carpeta.clone())) {
            if v.len() >= n { break; }
            if d != casa && !v.contains(&d) && !d.starts_with(&tareas) && !d.starts_with(std::env::temp_dir()) && d.is_dir() { v.push(d); }
        }
        v
    }
    fn menu_proyectos(&mut self, id: u32, x: f32, y: f32) {
        let Some(c) = self.charla(id) else { return };
        let (act, usado) = (c.g.casa(), !c.se_puede_mudar());
        self.cargar_proyectos();
        let o = |d: &Path| Orden::Charla(id, Boton::EnProyecto(d.to_path_buf()));
        let titulo = |t: String| Item::Op(t, String::new(), Orden::Charla(id, Boton::Campo), false);
        let si = |b: bool| if b { "✓".to_string() } else { String::new() };
        let suyas = self.carpetas_de(&act);
        let mut items = vec![];
        // Con la conversación empezada no se la mueve: se abre otra.
        if usado { items.push(titulo("Abrir un chat nuevo en…".into())); }
        for e in &self.espacios {
            let v = e.carpetas();
            if !v[0].is_dir() { continue; }
            // Al lado, en cuál de sus carpetas arranca el agente.
            let mut sub = vec![];
            if v.len() > 1 {
                sub.push(("Dónde arranca".into(), String::new(), Orden::Charla(id, Boton::Campo), false));
                sub.extend(v.iter().map(|d| (crate::app::corta(d), si(suyas == v && act.starts_with(d)), o(d), d.is_dir())));
            }
            let n = v.len();
            items.push(Item::Lado(self.color_espacio(e), e.nombre.clone(), format!("{n} carpeta{}", if n == 1 { "" } else { "s" }), suyas == v, o(&v[0]), sub));
        }
        let sueltas = self.carpetas_chat(20).into_iter().filter(|d| self.proyecto_de(d).is_none()).take(5).map(|d| (crate::app::corta(&d), si(d == act), o(&d), true)).collect();
        items.extend([Item::Sep, Item::Lado(self.g.as_ref().map_or(0x8e8e98, |g| g.t.tenue), "Otra carpeta…".into(), String::new(), false, Orden::Charla(id, Boton::OtraCarpeta), sueltas), Item::Op("Proyecto nuevo…".into(), String::new(), Orden::NuevoProyecto, true), Item::Op("Sin proyecto".into(), si(act == config::home()), o(&config::home()), true)]);
        self.formas = None;
        self.menu = Some(Menu { x, y: y + 12.0, items, panel: id });
        self.repintar();
    }
    /// La misma conversación, desde otra carpeta: el agente se vuelve a encender allá y se le cuenta lo hablado.
    pub fn mover_chat(&mut self, id: u32, d: PathBuf) {
        let Some(c) = self.charla(id) else { return };
        if d == c.g.cwd { self.repintar(); return; }
        let no = if c.g.tarea.is_some() { Some("Este chat trabaja en una copia aparte. Únela o descártala antes de cambiar de carpeta.") } else if c.fase != Fase::Libre || c.ocupada.is_some() { Some("Cuando termine de responder podrás cambiar de carpeta.") } else { None };
        if let Some(q) = no { c.pega = Some(q.into()); self.repintar(); return; }
        c.pega = None;
        if c.g.cosas.is_empty() { self.chat_en(id, d); return; }
        c.mudar(d.clone());
        c.aparte = false;
        c.sumar(Cosa::Nota(format!("{AHORA_EN}{}", bonita(&d))));
        c.v.al_final();
        c.guardar();
        if let Some(p) = self.paneles.get_mut(&id) { let antes = std::mem::replace(&mut p.cwd, d); self.seguir_carpeta(id, &antes); }
        self.guardar();
        self.repintar();
    }
    /// `!orden`: se ejecuta aquí mismo, sin pasar por el agente. Devuelve si era eso lo escrito.
    fn orden_chat(&mut self, id: u32) -> bool {
        let px = self.proxy.clone();
        let Some(c) = self.charla(id) else { return false };
        let t = c.campo.t.trim().to_string();
        let Some(q) = t.strip_prefix('!').map(str::trim) else { return false };
        if q.is_empty() { return true; }
        if self.cd_chat(id) { return true; }
        let c = self.charla(id).unwrap();
        c.sug = None;
        if c.fase != Fase::Libre || c.ocupada.is_some() { c.pega = Some("Cuando termine lo que está haciendo podrás ejecutar otra cosa.".into()); self.repintar(); return true; }
        match ejecutar::lanzar(id, q, &c.g.cwd, px) {
            Err(e) => c.pega = Some(e),
            Ok(k) => {
                (c.corre, c.ocupada, c.pega, c.atras) = (Some(k), Some("Ejecutando… Esc lo detiene"), None, None);
                c.campo.vaciar();
                if c.g.titulo.is_empty() { c.g.titulo = q.lines().next().unwrap_or_default().chars().take(60).collect(); }
                c.sumar(Cosa::Yo { texto: format!("!{q}"), adj: vec![], de: ejecutar::DE.into() });
                c.sumar(Cosa::Dice { texto: String::new(), de: ejecutar::DE.into() });
                c.v.al_final();
                c.guardar();
            }
        }
        self.guardar();
        self.repintar();
        true
    }
    pub fn de_orden(&mut self, id: u32, cual: &Arc<AtomicBool>, s: &str, fin: Option<i32>) {
        let px = self.proxy.clone();
        let Some(c) = self.charla(id).filter(|c| c.corre.as_ref().is_some_and(|q| Arc::ptr_eq(&q.para, cual))) else { return };
        if let Some(i) = c.g.cosas.iter().rposition(|c| matches!(c, Cosa::Dice { de, .. } if de == ejecutar::DE)) {
            if let Cosa::Dice { texto, .. } = &mut c.g.cosas[i] { *texto = ejecutar::mostrar(s, fin); }
            c.v.cambio(i);
        }
        if fin.is_some() {
            (c.corre, c.ocupada) = (None, None);
            // Pudo cambiar de rama o crear el repositorio.
            if c.g.tarea.is_none() { c.rama = tareas::puede(&c.g.cwd); }
            c.guardar();
            c.v.repasar_fotos(id, &px);
            c.mirar_tarea(id, &px);
            if !c.cola.is_empty() { let m = c.cola.remove(0); c.decir(m, id, &px); }
        }
        self.repintar();
    }
    /// `!cd carpeta`, como en una terminal. Devuelve si era eso lo escrito.
    fn cd_chat(&mut self, id: u32) -> bool {
        let Some(c) = self.charla(id) else { return false };
        let t = c.campo.t.trim().to_string();
        // Con algo más detrás ya no es solo cambiar de carpeta.
        if t != "!cd" && !t.starts_with("!cd ") || t.contains(['&', '|', ';', '$', '`', '\n']) { return false; }
        let q = t[3..].trim();
        // A medio escribir vale la primera que empiece igual.
        let d = Some(llegar(&c.g.cwd, q)).filter(|d| d.is_dir()).or_else(|| { let (pref, v) = subcarpetas(&c.g.cwd, q); Some(llegar(&c.g.cwd, &format!("{pref}{}", v.first()?))) });
        c.sug = None;
        match d {
            Some(d) => {
                self.mover_chat(id, d);
                // Si ahora no se puede, lo escrito se queda para después.
                if let Some(c) = self.charla(id).filter(|c| c.pega.is_none()) { c.campo.vaciar(); }
            }
            None => { c.pega = Some(format!("No encuentro la carpeta {q}")); self.repintar(); }
        }
        true
    }
    /// Apunta en la que la pidió cómo quedó esta sesión, para que siga en la lista aunque se cierre.
    pub fn apuntar_hija(&mut self, id: u32) {
        let Some(c) = self.paneles.get(&id).and_then(|p| p.charla.as_ref()).filter(|c| !c.g.cosas.is_empty()) else { return };
        let Some(madre) = c.g.madre.clone() else { return };
        let falla = c.fase != Fase::Libre || matches!(c.g.cosas.last(), Some(Cosa::Fin { falla: Some(_), .. }));
        let h = Hija { id: c.g.id.clone(), titulo: c.titulo(), motor: c.g.motor.clone(), t: c.desde(), falla };
        let Some(m) = self.paneles.values_mut().filter_map(|p| p.charla.as_deref_mut()).find(|m| m.g.id == madre) else { return };
        match m.g.hijas.iter_mut().find(|x| x.id == h.id) { Some(x) => *x = h, None => m.g.hijas.push(h) }
        let t = m.g.t;
        m.guardar();
        m.g.t = t;
    }
    pub fn chat_en(&mut self, id: u32, d: PathBuf) {
        let Some(p) = self.paneles.get_mut(&id) else { return };
        let Some(c) = p.charla.as_deref_mut() else { return };
        if c.se_puede_mudar() {
            c.mudar(d.clone());
            c.aparte = self.cfg.chat_aparte && c.rama.is_some();
            let antes = std::mem::replace(&mut p.cwd, d);
            self.seguir_carpeta(id, &antes);
        } else { let ch = Charla::nueva(d, &self.gustos, &self.cfg); self.pestana_charla(ch); }
        self.guardar();
        self.repintar();
    }
}
impl Charla { fn se_puede_mudar(&self) -> bool { self.g.cosas.is_empty() && self.fase == Fase::Libre && self.ocupada.is_none() && self.g.tarea.is_none() } }
/// Con lo que empieza la nota de un cambio de carpeta.
pub const AHORA_EN: &str = "Ahora en ";
fn es_web(u: &str) -> bool { ["http://", "https://", "mailto:"].iter().any(|e| u.starts_with(e)) }
/// Lo que hay en el equipo detrás de lo que escribió un agente, quizá con su línea: «src/app.rs:20».
fn ruta_de(cwd: &Path, u: &str) -> Option<PathBuf> {
    let r = u.strip_prefix("file://").unwrap_or(u);
    if es_web(u) || r.is_empty() { return None; }
    let sin = r.split('#').next().unwrap_or(r);
    let sin = sin.rsplit_once(':').filter(|(_, n)| n.bytes().all(|b| b.is_ascii_digit())).map_or(sin, |q| q.0);
    [r.to_string(), sin.to_string(), sin.replace("%20", " ")].into_iter().filter(|r| !r.is_empty() && !r.contains(char::is_control)).map(|r| cwd.join(config::expandir(&r))).find(|p| !(cfg!(windows) && a_otro_equipo(cwd, p)) && (p.is_file() || p.is_dir()))
}
/// En Windows, solo mirar una ruta de red ya abre una conexión a ese equipo. Se comprueba la ruta final: «~/» seguido de una de red también lleva allá.
fn a_otro_equipo(cwd: &Path, p: &Path) -> bool { crate::visor::de_red(&p.to_string_lossy()) && !p.starts_with(cwd) }
/// A dónde lleva `cd q` desde una carpeta.
fn llegar(desde: &Path, q: &str) -> PathBuf {
    let q = q.trim().trim_matches(['"', '\'']);
    if q.is_empty() || q == "~" { return config::home(); }
    let mut v = PathBuf::new();
    for c in desde.join(config::expandir(q)).components() { match c { std::path::Component::ParentDir => { v.pop(); } std::path::Component::CurDir => {} c => v.push(c) } }
    v
}
/// Las carpetas que completan lo escrito: lo ya fijo de la ruta y los nombres que siguen.
fn subcarpetas(desde: &Path, q: &str) -> (String, Vec<String>) {
    let i = q.rfind(['/', '\\']).map_or(0, |i| i + 1);
    let (pref, nom) = (q[..i].to_string(), q[i..].to_lowercase());
    let en = if pref.is_empty() { desde.to_path_buf() } else { llegar(desde, &pref) };
    let mut v: Vec<String> = std::fs::read_dir(en).into_iter().flatten().flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.to_lowercase().starts_with(&nom) && (nom.starts_with('.') || !n.starts_with('.'))).collect();
    v.sort_by_key(|n| n.to_lowercase());
    (pref, v)
}
/// Una carpeta como la escribiría la persona.
pub fn bonita(d: &Path) -> String { match d.strip_prefix(config::home()) { Ok(r) if r.as_os_str().is_empty() => "~".into(), Ok(r) => format!("~/{}", r.display()), Err(_) => d.display().to_string() } }
/// El programa del agente puede tener la carpeta en uso: se le da tiempo a cerrarse.
fn esperar(f: Option<Arc<AtomicBool>>) { if let Some(f) = f { for _ in 0..200 { if f.load(Relaxed) { return; } std::thread::sleep(Duration::from_millis(20)); } } }
fn ignorado(p: &Path) -> String { format!(" Lo que git ignora quedó en {}.", p.display()) }
fn fecha_de(id: &str) -> Option<std::time::SystemTime> { std::fs::metadata(archivo(id)?).ok()?.modified().ok() }
/// Si se cierra a mitad de una respuesta, lo dicho hasta ahí no se pierde.
impl Drop for Charla { fn drop(&mut self) { if let Some(q) = self.corre.take() { q.parar(); } let (b, a) = self.sin_enviar(); if self.turno.is_some() || b != self.g.borrador || a != self.g.adjuntos { self.guardar(); } } }
/// Si lo aceptado para una carpeta vale en otra: es la misma o está dentro, y no es un sitio delicado como `.git` o `.claude`.
/// Tiene que existir y venir entera: ante la duda, se pregunta.
fn de_la_casa(casa: &Path, d: &Path) -> bool { d.is_absolute() && matches!((casa.canonicalize(), d.canonicalize()), (Ok(a), Ok(b)) if b.is_dir() && (a == b || suyos(&a, &[d.into()]))) }
/// ¿Son todos archivos de su carpeta? Lo de git y lo que da órdenes a los agentes se sigue preguntando.
fn suyos(cwd: &Path, v: &[PathBuf]) -> bool {
    let Ok(cwd) = cwd.canonicalize() else { return false };
    !v.is_empty() && v.iter().all(|p| {
        let p = cwd.join(p);
        if p.components().any(|c| c == std::path::Component::ParentDir) { return false; }
        // El archivo puede ser nuevo: se resuelve desde lo primero que exista, por si hay un enlace que sale de ahí.
        let Some(hay) = p.ancestors().find(|a| std::fs::symlink_metadata(a).is_ok()) else { return false };
        let Ok(real) = hay.canonicalize() else { return false };
        let real = real.join(p.strip_prefix(hay).unwrap_or(Path::new("")));
        real.strip_prefix(&cwd).is_ok_and(|r| !r.as_os_str().is_empty() && !r.components().any(|c| { let c = c.as_os_str().to_string_lossy(); c.starts_with('.') || ["claude.md", "claude.local.md", "agents.md", "gemini.md"].contains(&c.to_lowercase().as_str()) }))
    })
}
/// Los archivos de una carpeta. Con git, los que él conoce; sin git, los primeros que se encuentren.
fn listar(d: &Path) -> Vec<String> {
    if let Some(t) = crate::visor::git(d, &["ls-files", "--cached", "--others", "--exclude-standard"]) { return t.lines().take(50_000).map(String::from).collect(); }
    let (mut v, mut pend) = (vec![], std::collections::VecDeque::from([d.to_path_buf()]));
    let mut vistas = 0;
    while let Some(c) = pend.pop_front() {
        vistas += 1;
        if vistas > 2_000 || v.len() > 10_000 { break; }
        for e in std::fs::read_dir(&c).into_iter().flatten().flatten() {
            let n = e.file_name();
            if n.to_string_lossy().starts_with('.') || n == "node_modules" || n == "target" { continue; }
            match e.file_type() { Ok(t) if t.is_dir() => pend.push_back(e.path()), Ok(t) if t.is_file() => if let Ok(r) = e.path().strip_prefix(d) { v.push(r.to_string_lossy().replace('\\', "/")); }, _ => {} }
        }
    }
    v
}
/// Los ocho que mejor encajan: nombre y carpeta.
fn mejores(v: &[String], q: &str) -> Vec<(String, String)> {
    let mut r: Vec<(u8, usize, &String)> = v.iter().filter_map(|p| {
        let b = p.to_lowercase();
        let n = b.rsplit('/').next().unwrap_or(&b);
        let nota = if n.starts_with(q) { 0 } else if n.contains(q) { 1 } else if b.contains(q) { 2 } else { let mut it = b.chars(); if q.chars().all(|c| it.any(|x| x == c)) { 3 } else { return None } };
        Some((nota, p.len(), p))
    }).collect();
    r.sort();
    r.into_iter().take(8).map(|(_, _, p)| match p.rsplit_once('/') { Some((d, n)) => (n.into(), d.into()), None => (p.clone(), String::new()) }).collect()
}
/// Las pestañas y la barra muestran cómo va aunque no se esté viendo.
fn r_importa(p: &HashMap<u32, crate::app::Panel>, id: u32) -> bool { p.get(&id).and_then(|p| p.charla.as_ref()).is_some_and(|c| c.fase == Fase::Libre || c.permiso.is_some()) }
fn guardar_foto(b: &[u8], ext: &str) -> std::io::Result<PathBuf> {
    let d = dir().join("imagenes");
    std::fs::create_dir_all(&d)?;
    let p = d.join(format!("{}.{ext}", crate::sistema::azar()?));
    std::io::Write::write_all(&mut crate::sistema::privado(std::fs::OpenOptions::new().write(true).create_new(true)).open(&p)?, b)?;
    Ok(p)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn yo(t: &str) -> Cosa { Cosa::Yo { texto: t.into(), adj: vec![], de: "claude".into() } }
    #[test]
    fn rutas_del_equipo() {
        let d = std::env::temp_dir().join(format!("tlu-rutas-{}", std::process::id()));
        std::fs::create_dir_all(d.join("sub")).unwrap();
        std::fs::write(d.join("sub/a b.pdf"), "").unwrap();
        let f = Some(d.join("sub/a b.pdf"));
        for u in ["sub/a b.pdf", "sub/a%20b.pdf", "sub/a b.pdf:20", "sub/a b.pdf#L3"] { assert_eq!(ruta_de(&d, u), f, "{u}"); }
        assert_eq!(ruta_de(&d, "sub"), Some(d.join("sub")));
        for u in ["", "#titulo", "https://e.com/sub", "sub/no", "sub\n"] { assert_eq!(ruta_de(&d, u), None, "{u}"); }
        for u in ["//h/x", "~///h/x"] { assert!(a_otro_equipo(&d, &d.join(config::expandir(u))), "{u}"); }
        if cfg!(windows) { for u in [r"\\h\x", r"~/\\h\x"] { assert!(a_otro_equipo(&d, &d.join(config::expandir(u))), "{u}"); } }
        assert!(!a_otro_equipo(&d, &d.join("sub")) && !a_otro_equipo(Path::new("//h/x"), Path::new("//h/x/sub")));
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn que_se_puede_forzar() {
        let mut c = Charla::con(Guardada::default());
        let m = |t: &str, k: &str| Mensaje { texto: t.into(), adj: vec![], motor: k.into(), sola: None };
        assert_eq!(c.fuerza(&m("a", "claude")), None);
        c.otro_turno("claude".into());
        c.listo = true;
        assert_eq!((c.fuerza(&m("a", "claude")), c.fuerza(&m("a", "grok")), c.fuerza(&m("/compact", "claude"))), (Some(false), None, None));
        // Lo que ya va en camino no se pierde al cerrar, y si se para vuelve al campo, antes que lo demás.
        c.yendo.push(("s".into(), m("uno", "claude")));
        c.cola.push(m("dos", "claude"));
        assert_eq!(c.sin_enviar().0, "uno\n\ndos");
        c.devolver();
        assert!(c.campo.t == "uno\n\ndos" && c.yendo.is_empty() && c.cola.is_empty());
        // A los demás hay que interrumpirlos, una sola vez.
        c.otro_turno("grok".into());
        assert_eq!(c.fuerza(&m("a", "grok")), Some(true));
        c.turno.as_mut().unwrap().cede = true;
        assert_eq!(c.fuerza(&m("a", "grok")), None);
        c.campo.vaciar();
        assert_eq!(seña("0123456789abcdef0123456789abcdef"), "01234567-89ab-4def-8123-456789abcdef");
    }
    #[test]
    fn cd() {
        let d = std::env::temp_dir().join(format!("tlu-cd-{}", std::process::id()));
        for n in ["Uno/dentro", "una", ".oculta"] { std::fs::create_dir_all(d.join(n)).unwrap(); }
        assert_eq!(llegar(&d, "Uno/../una/"), d.join("una"));
        assert_eq!(llegar(&d.join("una"), ".."), d);
        assert_eq!((llegar(&d, ""), llegar(&d, "~")), (config::home(), config::home()));
        assert_eq!(subcarpetas(&d, "u"), (String::new(), vec!["una".into(), "Uno".into()]));
        assert_eq!(subcarpetas(&d, "Uno/"), ("Uno/".into(), vec!["dentro".into()]));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn cuenta_lo_que_se_perdio() {
        assert_eq!(contexto(&[]), "");
        let paso = Cosa::Paso { id: "1".into(), nombre: "Comando".into(), dato: "ls".into(), de: "grok".into(), salida: Some(("x".into(), true)) };
        let s = contexto(&[yo("primero"), Cosa::Dice { texto: "hola".into(), de: "grok".into() }, paso]);
        assert!(s.contains("[Persona]\nprimero") && s.contains("\nhola") && s.contains("ls (falló)") && !s.contains("omitida"));
        // Por larga que sea, cabe: se quedan el primer pedido y lo último.
        let mut v = vec![yo("primero")];
        v.extend((0..200).map(|i| yo(&format!("{i} {}", "ñ".repeat(1000)))));
        let s = contexto(&v);
        assert!(s.chars().count() < 48_600 && s.contains("primero") && s.contains("\n199 ") && !s.contains("\n3 ") && s.contains("omitida"));
    }
    #[test]
    fn solo_acepta_lo_suyo() {
        let d = std::env::temp_dir().join(format!("tlu-suyos-{}", std::process::id()));
        std::fs::create_dir_all(d.join("p/src")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("/etc", d.join("p/fuera")).unwrap();
        let p = d.join("p");
        let s = |r: &str| suyos(&p, &[r.into()]);
        assert!(s("src/a.rs") && s("nueva/b/c.txt") && s(p.join("x.txt").to_str().unwrap()));
        for r in ["../x", "/etc/passwd", "src/../../x", ".git/config", ".claude/settings.json", "CLAUDE.md", "fuera/x", "."] { assert!(!s(r) || cfg!(windows) && r == "fuera/x", "{r}"); }
        // Una sesión delegada solo hereda el permiso dentro del proyecto, y nunca en sus carpetas delicadas.
        std::fs::create_dir_all(p.join(".git/hooks")).unwrap();
        assert!(de_la_casa(&p, &p) && de_la_casa(&p, &p.join("src")));
        for r in [d.clone(), p.join(".git"), p.join(".git/hooks"), p.join("src/../.."), "/etc".into(), " /etc".into(), "src".into(), p.join("no-existe")] { assert!(!de_la_casa(&p, &r), "{r:?}"); }
        let pide = |t: &str| orquesta::carpeta(&serde_json::json!(t));
        assert!(pide(" /etc\n") == Some("/etc".into()) && pide("  ").is_none());
        assert!(!suyos(&p, &[]) && !suyos(&p, &["src/a".into(), "/x".into()]));
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn menciones() {
        let v: Vec<String> = ["src/app.rs", "docs/mapa.md", "app/otro.txt"].map(String::from).into();
        assert_eq!(mejores(&v, "app")[0], ("app.rs".into(), "src".into()));
        assert_eq!(mejores(&v, "smd").len(), 1);
        let mut c = Charla::con(Guardada::default());
        c.archivos = v;
        c.campo.insertar("mira @ma");
        c.buscar_sugerencias();
        c.poner_sugerencia(0);
        assert_eq!(c.campo.t, "mira @docs/mapa.md ");
        c.campo.vaciar();
        c.campo.insertar("correo@ma");
        c.buscar_sugerencias();
        assert!(c.sug.is_none());
    }
    #[test]
    fn no_sale_de_su_carpeta() {
        assert!(archivo("../../etc/passwd").is_none() && archivo("").is_none());
        assert!(archivo(&"a".repeat(32)).is_some());
    }
    #[test]
    fn se_guarda_y_vuelve() {
        let mut g = Guardada { id: "x".into(), titulo: "T".into(), cosas: vec![yo("hola")], ..Default::default() };
        g.memos.insert("grok".into(), Memo { sesion: Some("s".into()), visto: 3, ..Default::default() });
        let q: Guardada = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
        assert_eq!((q.cosas, q.memos["grok"].visto), (g.cosas, 3));
    }
}
