//! Estado de la aplicación y manejo de eventos. El dibujo está en `interfaz.rs`.
use crate::agentes::{self, AGENTES, FichaClaude, Situacion, Vivo};
use crate::archivos::Arbol;
use crate::espacios::{self, Espacio};
use crate::iconos::Icono;
use crate::procesos::{BotonPuerto, Cierre, Confirma, Puertos};
use crate::paneles::{Abajo, Nodo};
use crate::proyectos::{Editor, Toque};
use crate::avisos::{self, Notas, Tipo};
use crate::sugerir::{Completa, Memoria};
use crate::visor::{Boton, Vista};
use crate::shell::Shell;
use crate::atajos::{self, Atajo, Hacia, TODOS};
use crate::config::{self, Config, home};
use crate::interfaz::Grafico;
use crate::charla::Boton as Chat;
use crate::terminal::{self, Arranque, Aviso, Fase, Medida, Proxy, Terminal, ahora_ms};
use crate::uso::{Indice, Resumen, Sesion};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Direction, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::search::RegexSearch;
use copypasta::ClipboardProvider;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
use winit::window::{CursorIcon, Fullscreen, ResizeDirection, Window, WindowId};

pub type Rect = (i32, i32, i32, i32);
pub fn dentro(r: Rect, x: f32, y: f32) -> bool {
    x >= r.0 as f32 && y >= r.1 as f32 && x < (r.0 + r.2) as f32 && y < (r.1 + r.3) as f32
}

/// Lo que hace cada zona de la ventana al hacer clic.
#[derive(Clone, Debug, PartialEq)]
pub enum Accion {
    Nada, Bienvenida(crate::bienvenida::Toca), Mover, Minimizar, Maximizar, Salir,
    Pestana(usize), CerrarPestana(usize), NuevaPestana,
    AlternarBarra, Modo(bool), AnchoBarra,
    NuevaSesion(u8), Buscador, IrPanel(u32), /** La barra de una terminal o de un chat. */ Rodar(u32), Subs(u32), MasSubs(u32), VerSub(u32, String), Seccion(u8), Retomar(String), Historial,
    Uso, Limites, MirarConsumo, RangoUso(u32), FiltroUso(Option<u8>),
    Panel(u32), Divisor(u32), CopiarSalida(u32, u32),
    /** Qué agente se ve en la lista de modelos. */ Modelos(Option<&'static str>), /** Una sesión en segundo plano. */ VerFondo(String), Ajustes(u8), VerAjustes, Tema(usize), BuscaAjustes, Opcion(&'static str, i32), AbrirOpcion(&'static str), ValorOpcion(&'static str, String), RestablecerOpcion(&'static str), /** El cuadro de la rueda de colores, o el de la luz (`true`). */ Rueda(Rect, bool), Riel(&'static str, i32, i32), Fondo(String), ElegirFoto, Paleta, Elegir(usize), Grupo(u32), Abajo, AbajoNueva, AbajoIr(u32), AbajoCerrar(u32), BordeAbajo, Ampliar, Campana, Editor(Toque), Baul(crate::baul::Toca), Detalles, Lupa(crate::lupa::Toca), GuardarCierre, MenuNueva, Puertos, OtrosPuertos, Puerto(i32, u16, BotonPuerto), ResponderCierre(bool), VerProceso(u32), VerCambios, Dividir(bool), IrNota(u32), CerrarNota(u32), LimpiarNotas, Completar(usize), Carpetas(u32), Ramas(u32), ElegirFila(usize), Vista(u32, Boton), AlFinal(u32), IrInicio(u32, u32), CambiarAtajo(usize), RestablecerAtajo(usize), AbrirConfig,
    Conectar(crate::conectar::Toca), Dictado(crate::dictado::Toca), Pulir(crate::pulir::Toca),
    Arbol(PathBuf, bool), Menu(Orden), Charla(u32, crate::charla::Boton), BuscarOtro(bool), CerrarBusqueda, VerMemoria, Memoria(crate::memoria::vista::Toque),
}
/// Opciones de los menús.
#[derive(Clone, Debug, PartialEq)]
pub enum Orden {
    IrASitio(u32, crate::definir::Sitio), Copiar, CopiarComando(u32), CopiarSalida(u32), CopiarTexto(String), Pegar, Buscar, Inicio(u32), Final(u32), Limpiar,
    Dividir(bool), /** Una terminal de abajo, con el grupo de otra, y el agente que hay ahí. */ Juntar(u32, Option<u8>), Separar, JuntarMarcadas, SepararMarcadas, CerrarPanel, RenombrarPestana(u32), CrearGrupo(usize), AGrupo(usize, u32), SacarDeGrupo(usize), PorCarpeta, CerrarPestana(usize), CerrarOtras(usize), CerrarDerecha(usize),
    RenombrarGrupo(u32), NuevaEnGrupo(u32), Desagrupar(u32), CerrarGrupo(u32), Color(u32, u8), Espacio(usize), EspacioCon(usize, Con), EditarEspacio(usize), EditarGrupo(u32), NuevoProyecto, Reabrir, NuevaTerminal, NuevoChat, AjustesChat, Charla(u32, crate::charla::Boton), NuevaCon(Shell), NuevaSesion(u8),
    AbrirFuera(PathBuf), Editar(PathBuf), CopiarArchivo(Vec<PathBuf>), Insertar(Vec<PathBuf>), Duplicar(Vec<PathBuf>), Papelera(Vec<PathBuf>), PegarEn(PathBuf), Nuevo(PathBuf, bool), RenombrarArchivo(PathBuf), VerEnCarpeta(PathBuf), DeFondo(PathBuf), DuplicarPestana(usize), Pintar(u32, Option<u32>, Option<u32>), EscribirColor(u32, Option<u32>), Lado(u32, u32), Exportar(PathBuf, Option<u32>, crate::dibujo::Formato, bool), TerminalEn(PathBuf), Repetir(u32),
    Memoria(crate::memoria::vista::Gesto),
    /** La página de los agentes. */ Conectar, Dictado(crate::dictado::Toca), Pulir(crate::pulir::Toca),
}
/// Con qué se abre un proyecto cuando no es con lo suyo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Con { Terminal, Chat, Agente(u8) }
/// Lo que sale al lado de una fila del menú: las formas de abrir un proyecto o sus carpetas.
pub struct Formas { /** La fila, en `items`. */ pub i: usize, pub zona: Rect, /** Cuándo cede el sitio si el ratón, camino a ellas, se quedó en otra fila. */ cede: Option<Instant> }
pub enum Item {
    /** El color de una nota o de una carpeta de la memoria: su ruta y el que tiene. */ Tonos(String, Option<u32>),
    /** Una fila con más opciones al lado: el color de su carpeta, el nombre, una nota, si es la que está puesta y lo que hace al tocarla. */ Lado(u32, String, String, bool, Orden, Vec<(String, String, Orden, bool)>), Sep, /** Un proyecto: su índice en `espacios`. */ Proyecto(usize), Colores(u32), /** Colores para un SVG: en qué vista y cuál se cambia. */ Paleta(u32, Option<u32>), /** Debajo de la paleta. */ Rueda, /** Los modelos del chat: ocupa el menú entero. */ Modelos, /** Con explicación debajo, y si es la que está puesta. */ Detalle(crate::iconos::Icono, String, String, Orden, bool), Op(String, String, Orden, bool) }
pub struct Menu { pub x: f32, /** Negativa: se abre hacia arriba desde ahí. */ pub y: f32, pub items: Vec<Item>, pub panel: u32 }

/// ¿El ratón, yendo de `a` a `b`, apunta al lado más cercano de `z`?
fn hacia(a: (f32, f32), b: (f32, f32), z: Rect) -> bool {
    let borde = if a.0 < z.0 as f32 { z.0 } else { z.0 + z.2 } as f32;
    let (dx, falta) = (b.0 - a.0, borde - b.0);
    if z.2 == 0 || dx == 0.0 || dx * falta <= 0.0 { return false; }
    let y = b.1 + (b.1 - a.1) / dx * falta;
    y >= z.1 as f32 && y <= (z.1 + z.3) as f32
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Propia { /** Estadísticas. */ Uso, /** Lo que queda de cada suscripción. */ Limites, Ajustes, /** Un subagente. */ Sub, Memoria,
    /** Instalar agentes y cómo pedirles trabajo. */ Agentes }
pub struct Panel {
    pub viva: Option<Terminal>,
    pub shell: Shell,
    pub cwd: PathBuf,
    pub pendiente: Option<String>,
    /// Se le mandó abrir un agente que todavía no aparece.
    pub viene_agente: bool,
    pub programa: Option<Vec<String>>,
    pub agente: Option<Vivo>,
    /// Sesión que se retomará cuando la pestaña se vuelva a ver.
    pub sesion: Option<(u8, String)>,
    pub nombre: String,
    pub bloque: Option<u32>,
    pub sin_ver: bool,
    pub ultima_tecla: u64,
    pub revisar: u8,
    pub zona: Rect,
    pub error: Option<String>,
    /// Si está, el panel muestra un archivo en lugar de una terminal.
    pub vista: Option<Box<Vista>>,
    /// Pestañas de la propia Terminaluchi: no tienen terminal.
    pub propia: Option<Propia>,
    /// Si está, el panel es un chat.
    pub charla: Option<Box<crate::charla::Charla>>,
}
impl Panel {
    /// Una terminal o un chat: algo que trabaja en una carpeta.
    fn es_sitio(&self) -> bool { self.vista.is_none() && self.propia.is_none() }
    /// Una terminal sin agente, ni esperando a uno.
    pub fn solo_terminal(&self) -> bool { self.es_sitio() && !self.viene_agente && self.quien().is_none() }
    /// El agente que hay en él, esté en la terminal o en el chat, y cómo va.
    pub fn quien(&self) -> Option<(u8, Situacion)> {
        if let Some(c) = &self.charla { return Some((c.agente(), c.situacion())); }
        self.agente.as_ref().map(|v| (v.agente, v.sit)).or(self.sesion.as_ref().filter(|_| self.viva.is_none()).map(|s| (s.0, Situacion::Listo)))
    }
}
pub struct Pestana { pub raiz: Nodo, pub foco: u32, pub grupo: Option<u32>, pub nombre: String, pub abajo: Option<Abajo>, /** El proyecto del que salió con un «cd», por si vuelve. */ pub salio: Option<Grupo>, /** El panel que ocupa todo el sitio por un rato, mientras tenga el foco. */ pub amplia: Option<u32> }
/// Cada nodo es un grupo; `act` cuenta terminales, no grupos.
#[derive(Serialize, Deserialize)]
struct GAbajo { nodos: Vec<GNodo>, act: usize, visible: bool, alto: f32 }
/// Una pestaña cerrada, con lo necesario para volver a abrirla en su sitio.
struct Cerrada { raiz: GNodo, abajo: Option<GAbajo>, nombre: String, grupo: Option<Grupo>, lugar: usize }
const CERRADAS: usize = 20;

/// Grupo de pestañas: siempre van juntas y se pueden plegar.
#[derive(Serialize, Deserialize, Clone)]
pub struct Grupo { pub id: u32, pub nombre: String, pub color: u8, pub plegado: bool, #[serde(default)] pub carpetas: Vec<PathBuf>, #[serde(default)] pub tono: Option<u32> }
impl Grupo {
    /// Cuánto coincide una carpeta con las del proyecto; nada si está fuera.
    fn cubre(&self, d: &Path) -> Option<usize> { self.carpetas.iter().filter(|c| crate::shell::contiene(c, d)).map(|c| c.as_os_str().len()).max() }
}
pub const COLORES: [u32; 8] = [0x4cb4ff, 0x5fd07a, 0xf0c052, 0xff9d5c, 0xf0616d, 0xf08fc0, 0xb58af9, 0x8e8e98];
#[derive(Clone, PartialEq)]
pub enum Renombre {
    /** Algo de la memoria por su ruta o, si es nuevo, la carpeta donde va. */ Memoria(String, crate::memoria::vista::Nombra),
    Pestana(u32), Grupo(u32), /** Y su extensión, que no se toca salvo que se pida. */ Archivo(PathBuf, String), /** En qué carpeta y si es otra carpeta. */ Nuevo(PathBuf, bool), /** El color de un SVG: en qué vista y cuál se cambia. */ Color(u32, Option<u32>) }

#[derive(Serialize, Deserialize)]
enum GNodo { Hoja { cwd: PathBuf, #[serde(default)] shell: String, nombre: String, sesion: Option<(u8, String)>, #[serde(default)] archivo: Option<PathBuf>, #[serde(default)] charla: Option<String> }, Div { lado: bool, r: f32, a: Box<GNodo>, b: Box<GNodo> } }
#[derive(Serialize, Deserialize, Default)]
struct Guardado { pestanas: Vec<GNodo>, activa: usize, barra: bool, ancho: f32, tam: (u32, u32), maximizada: bool, #[serde(default)] normal: Option<(u32, u32)>, #[serde(default)] grupos: Vec<Grupo>, #[serde(default)] marcas: Vec<(Option<u32>, String)>, #[serde(default)] abajo: Vec<Option<GAbajo>>, #[serde(default)] plegadas: Vec<u8> }

#[derive(PartialEq, Clone, Copy)]
pub enum Campo { Ninguno, Barra, Texto, Paleta, Ajustes }
#[derive(Clone)]
pub enum Destino {
    Conectar,
    Atajo(Atajo), Panel(u32), Sesion(String), Tema(usize), Comando(String), Espacio(usize) }
/// Una fila de la paleta de comandos.
pub struct Entrada { pub icono: Icono, pub color: Option<u32>, pub texto: String, pub detalle: String, pub destino: Destino }
#[derive(PartialEq, Clone, Debug)]
enum Arrastre { Nada, /** Seleccionando en el chat; `true`: en el campo de escribir. */ Charla(u32, bool), Seleccion(u32), Raton(u32, u8), Divisor(u32), Barra, Abajo, Vista(u32), /** La barra o la miniatura de un archivo. */ Carril(u32), /** La barra de una terminal, y a qué altura del asa se tomó. */ Rodar(u32, f32), /** La de un programa que lleva su historial, y a qué altura de la ventana se tomó. */ Jalar(u32, f32), Pestana(usize), Riel(&'static str, i32, i32), Rueda(Rect, bool), /** Un archivo y si al soltarlo sin mover se abre (`true`: es una carpeta). */ Archivo(PathBuf, Option<bool>), /** El grafo de la memoria. */ Memoria,
    /** El texto de una nota. */ Nota, /** Una fila de su árbol. */ Fila(crate::memoria::vista::Toque),
}
pub struct Busqueda { pub texto: String, regex: Option<RegexSearch>, pub hay: bool, nuevo: bool }

pub struct Ventana {
    pub v: Rc<Window>,
    pub sup: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    /// Huella de cada fila de píxeles, para saber cuáles cambiaron.
    pub filas: Vec<u64>,
    /// Toca entregar la ventana completa, haya cambiado o no.
    pub entera: bool,
    /// Franja que cambió en los últimos cuadros, del más nuevo al más viejo; `None` = la ventana entera.
    pub danos: std::collections::VecDeque<Option<(i32, i32)>>,
    pub firma: u64,
    pub cromo: u64,
    /// Hora del último cuadro entero.
    pub ms: u64,
    /// Ancho, alto y si va sin borde.
    pub vista: (i32, i32, bool),
}

pub struct App {
    pub proxy: Proxy,
    pub gustos: crate::charla::Gustos,
    pub consumo: crate::charla::consumo::Consumo,
    pub cfg: Config,
    pub win: Option<Ventana>,
    pub g: Option<Grafico>,
    pub pestanas: Vec<Pestana>,
    pub activa: usize,
    pub paneles: HashMap<u32, Panel>,
    sig: u32,
    pub reserva: Option<Terminal>,
    pedir_reserva: Option<Instant>,
    pub mods: ModifiersState,
    pub raton: (f32, f32),
    pub sobre: usize,
    arrastre: Arrastre,
    clics: (Instant, (f32, f32), u8),
    movio: bool,
    pub menu: Option<Menu>,
    pub formas: Option<Formas>,
    pub barra: bool,
    pub modo_archivos: bool,
    pub historial: bool,
    pub buscador: String,
    pub campo: Campo,
    pub grupos: Vec<Grupo>,
    pub espacios: Vec<Espacio>,
    /// Nombre que se está escribiendo sobre una pestaña o un grupo.
    pub renombra: Option<(Renombre, String)>,
    toque: (Instant, u32),
    /// Paleta de comandos: lo escrito y la fila elegida.
    pub paleta: Option<(String, usize)>,
    pub desliza: f32,
    pub arbol: Arbol,
    pub lee_git: crate::estados::Lectura,
    pub indice: Indice,
    indexando: bool,
    pub externos: Vec<FichaClaude>,
    /// El subagente que se está viendo.
    pub sub: Option<crate::subagentes::Detalle>,
    /// Sesiones con sus subagentes desplegados; `true`: también los terminados hace rato.
    pub subs_ver: std::collections::HashMap<u32, bool>,
    /// Secciones de la barra que están plegadas.
    pub plegadas: Vec<u8>,
    pub instalados: Vec<u8>,
    pub conectar: crate::conectar::Conectar,
    pub uso: Option<Resumen>,
    /// Sección de Ajustes que se vio por última vez.
    pub ajustes: u8,
    pub temas: Vec<(String, crate::tema::Tema)>,
    /// Atajo que está esperando su nueva combinación.
    pub grabando: Option<usize>,
    pub hoja: crate::ajustes::Hoja,
    pub mural: crate::mural::Mural,
    /// ¿El escritorio está en modo oscuro? Solo se mira si el tema sigue al sistema.
    pub oscuro: bool,
    historia_lista: bool,
    /// El historial de WSL se pide una vez, al abrir la primera.
    #[cfg(windows)]
    wsl_leida: bool,
    pub busca: Option<Busqueda>,
    pub enfocada: bool,
    pub notas: Notas,
    pub puertos: Puertos,
    pub editor: Option<Editor>,
    pub asoma: Option<crate::parche::Asoma>,
    pub lupa: Option<crate::lupa::Lupa>,
    pub espera: Option<crate::parche::Espera>,
    pub en_enlace: Option<Enlace>,
    pub marcas: std::collections::HashMap<String, u32>,
    pub confirma: Option<Confirma>,
    pub baul: crate::baul::Baul,
    pub dictado: crate::dictado::Dictado,
    pub pulir: crate::pulir::Pulir,
    /// Próximo cuadro del cursor que respira.
    pub respiro: Option<Instant>,
    pub funde: crate::interfaz::Funde,
    /// Repositorio de la carpeta actual, para la barra de abajo.
    pub repo: (PathBuf, Option<crate::visor::Repo>),
    repo_pide: (bool, bool),
    /// El próximo cuadro se dibuja entero (si no, solo el texto nuevo y las animaciones).
    pub todo: std::cell::Cell<bool>,
    /// Tamaño de la ventana sin maximizar, el que recupera al agarrarla.
    normal: Option<(u32, u32)>,
    /// Tamaño y si estaba maximizada la última vez.
    geo: ((u32, u32), bool),
    pub portapapeles: Option<Box<dyn ClipboardProvider>>,
    primario: Option<Box<dyn ClipboardProvider>>,
    /// Copiar y arrastrar archivos a otros programas; `None` si el escritorio no lo permite.
    pub tonos: crate::dibujo::Rueda,
    pub elige: crate::charla::modelos::Elige,
    /// La tecla llega repetida, por tenerla pulsada.
    pub repite: bool,
    pub bienvenida: Option<crate::bienvenida::Bienvenida>,
    /// La página Memoria, si está abierta.
    pub mem: Option<crate::memoria::vista::Pagina>,
    pub llevar: Option<crate::sistema::Llevar>,
    /// Lo que salió del árbol arrastrado: si vuelve a caer ahí, no se hace nada.
    sacando: (Vec<PathBuf>, Instant),
    tictac: Option<Instant>,
    cuenta: u32,
    /// Comandos anteriores y lo aprendido de ellos, uno por cada shell.
    historia: [Vec<String>; 4],
    memoria: [Memoria; 4],
    /// Menú de Tab abierto sobre el prompt.
    pub completa: Option<Completa>,
    /// Las últimas que cerraste; la más reciente, al final.
    cerradas: Vec<Cerrada>,
    /// Lista de carpetas o ramas abierta desde el prompt.
    pub selector: Option<crate::etiquetas::Selector>,
    /// Versión de Node de la carpeta de `repo`.
    pub node: Option<String>,
    pub dueno: Option<std::fs::File>,
    rueda: f32,
    /// Mientras se jala la barra de un programa: cuándo toca el próximo paso y la fracción que quedó.
    jala: Option<(Instant, f32)>,
    inicio: Instant,
    pintado: bool,
    #[cfg(feature = "pruebas")]
    guion: (std::collections::VecDeque<String>, Instant),
    #[cfg(feature = "pruebas")]
    pub foto: Option<String>,
}

impl App {
    pub fn new(proxy: Proxy, inicio: Instant, carpeta: Option<PathBuf>) -> Self {
        let cfg = Config::cargar();
        crate::shell::preparar(&cfg.shell);
        crate::charla::ajustar(&cfg);
        // Solo la primera ventana guarda y restaura las pestañas.
        let dueno = std::fs::File::create(config::dir_estado().join("bloqueo")).ok()
            .filter(|f| f.try_lock().is_ok());
        // Antes de abrir terminales, que heredan la dirección.
        crate::pedidos::escuchar(proxy.clone());
        let mut a = App {
            proxy, gustos: crate::charla::Gustos::leer(), consumo: crate::charla::consumo::Consumo::leer(), win: None, g: None, pestanas: vec![], activa: 0, paneles: HashMap::new(), sig: 1, reserva: None, pedir_reserva: None,
            mods: ModifiersState::empty(), raton: (-1.0, -1.0), sobre: usize::MAX, arrastre: Arrastre::Nada, clics: (inicio, (0.0, 0.0), 0), movio: false,
            menu: None, formas: None, barra: true, modo_archivos: false, historial: false, buscador: String::new(), campo: Campo::Ninguno, paleta: None, grupos: vec![], espacios: vec![], renombra: None, toque: (inicio, 0), desliza: 0.0,
            arbol: Arbol::default(), lee_git: Default::default(), indice: Indice::default(), indexando: false, externos: vec![], conectar: Default::default(), elige: Default::default(), bienvenida: None, mem: None, repite: false, sub: None, subs_ver: Default::default(), plegadas: vec![], instalados: agentes::instalados(), uso: None, ajustes: 0, temas: vec![], grabando: None, hoja: Default::default(), mural: Default::default(), oscuro: true, historia_lista: false,
            #[cfg(windows)]
            wsl_leida: false,
            busca: None, dictado: Default::default(), pulir: Default::default(), enfocada: true, notas: Notas::default(), puertos: Puertos::default(), editor: None, asoma: None, lupa: None, espera: None, en_enlace: None, marcas: crate::proyectos::guardadas(), confirma: None, baul: Default::default(), respiro: None, funde: Default::default(), repo: Default::default(), node: None, selector: None, cerradas: vec![], repo_pide: (false, false), todo: std::cell::Cell::new(true), normal: None, geo: Default::default(), portapapeles: None, primario: None, tonos: Default::default(), llevar: None, sacando: (vec![], Instant::now()), tictac: None, cuenta: 0, historia: Default::default(), memoria: crate::shell::TODAS.map(Memoria::cargar), completa: None, dueno, rueda: 0.0, jala: None, inicio, pintado: false, cfg,
            #[cfg(feature = "pruebas")]
            guion: (std::env::var("TLU_GUION").ok().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default().lines().map(String::from).collect(), inicio),
            #[cfg(feature = "pruebas")]
            foto: None,
        };
        // Se lee antes de abrir pestañas, porque abrirlas ya guarda.
        if let Some(g) = std::fs::read(config::dir_estado().join("pestanas.json")).ok().and_then(|b| serde_json::from_slice::<Guardado>(&b).ok()) { a.geo = (g.tam, g.maximizada); a.normal = g.normal; }
        if a.dueno.is_some() && a.cfg.restaurar {
            if let Some(g) = std::fs::read(config::dir_estado().join("pestanas.json")).ok().and_then(|b| serde_json::from_slice::<Guardado>(&b).ok()) {
                a.barra = g.barra;
                a.plegadas = g.plegadas;
                if g.ancho > 0.0 { a.cfg.ancho_barra = g.ancho; }
                let mut marcas = g.marcas.into_iter();
                let mut abajos = g.abajo.into_iter();
                for n in g.pestanas { let raiz = a.revivir(n); let mut h = vec![]; raiz.hojas(&mut h); let (grupo, nombre) = marcas.next().unwrap_or_default(); let abajo = abajos.next().flatten().and_then(|b| a.revivir_abajo(b)); a.pestanas.push(Pestana { raiz, foco: h[0], grupo, nombre, abajo, salio: None, amplia: None }); }
                a.grupos = g.grupos;
                // Las sesiones de Claude de un espacio se retoman conociendo todas sus carpetas.
                for i in 0..a.pestanas.len() { a.retomar_con_carpetas(i); }
                a.activa = g.activa.min(a.pestanas.len().saturating_sub(1));
            }
        }
        // Un chat sin empezar en esa misma carpeta sirve igual: así no se acumulan.
        let libre = carpeta.as_ref().filter(|_| a.cfg.empezar == "chat").and_then(|c| a.pestanas.iter().position(|p| a.paneles.get(&p.foco).and_then(|p| p.charla.as_ref()).is_some_and(|q| q.g.cosas.is_empty() && q.g.cwd == *c)));
        if let Some(i) = libre { a.activa = i; } else if carpeta.is_some() || a.pestanas.is_empty() {
            match a.cfg.empezar.as_str() {
                "chat" => { let ch = crate::charla::Charla::nueva(carpeta.unwrap_or_else(home), &a.gustos, &a.cfg); a.pestana_charla(ch); }
                _ => a.nueva_pestana(carpeta.unwrap_or_else(home), None),
            }
        }
        a.cargar_proyectos();
        a.saludar();
        a.poner_tema();
        a.mirar_sistema();
        a.avisar_errores();
        let px = a.proxy.clone();
        crate::sistema::vigilar(config::ruta(), move || { let _ = px.send_event(Aviso::Config); });
        a
    }

    fn retomar_con_carpetas(&mut self, i: usize) {
        let p = &self.pestanas[i];
        let Some(g) = p.grupo.and_then(|g| self.grupos.iter().find(|x| x.id == g)) else { return };
        for id in p.todas() { if let Some(p) = self.paneles.get_mut(&id) { if p.sesion.as_ref().is_some_and(|s| s.0 == agentes::CLAUDE) { if let Some(o) = &mut p.pendiente { o.push_str(&espacios::add_dir(&g.carpetas, &p.cwd, p.shell)); } } } }
    }
    fn revivir_abajo(&mut self, b: GAbajo) -> Option<Abajo> {
        let grupos = b.nodos.into_iter().map(|n| self.revivir(n)).collect();
        let mut a = Abajo::nuevo(grupos, b.alto.clamp(0.1, 0.9))?;
        a.act = a.ids().get(b.act).copied().unwrap_or(a.act);
        a.visible = b.visible;
        Some(a)
    }
    fn congelar_abajo(&self, a: &Abajo) -> GAbajo { GAbajo { nodos: a.grupos.iter().filter_map(|g| self.congelar(g)).collect(), act: a.ids().iter().position(|i| *i == a.act).unwrap_or(0), visible: a.visible, alto: a.alto } }
    /// Guarda la pestaña que se va a cerrar. Ajustes y Estadísticas no: se abren cuando hagan falta.
    fn apartar(&mut self, i: usize) {
        let p = &self.pestanas[i];
        let Some(raiz) = self.congelar(&p.raiz) else { return };
        let c = Cerrada { raiz, abajo: p.abajo.as_ref().map(|a| self.congelar_abajo(a)), nombre: p.nombre.clone(), grupo: p.grupo.and_then(|g| self.grupos.iter().find(|x| x.id == g)).cloned(), lugar: i };
        self.cerradas.push(c);
        // Lo que se cierra pasa a «Recientes».
        self.indexar();
        if self.cerradas.len() > CERRADAS { self.cerradas.remove(0); }
    }
    /// Vuelve a abrir la última que cerraste: su carpeta, sus paneles, su grupo y, si tenía un agente, su sesión.
    fn reabrir(&mut self) {
        let Some(c) = self.cerradas.pop() else { return };
        let raiz = self.revivir(c.raiz);
        let abajo = c.abajo.and_then(|b| self.revivir_abajo(b));
        let mut h = vec![];
        raiz.hojas(&mut h);
        let grupo = c.grupo.map(|g| self.revivir_grupo(g));
        let i = c.lugar.min(self.pestanas.len());
        self.pestanas.insert(i, Pestana { raiz, foco: h[0], grupo, nombre: c.nombre, abajo, salio: None, amplia: None });
        self.retomar_con_carpetas(i);
        self.activa = i;
        self.ordenar();
        self.activar(self.activa);
        self.guardar();
    }
    fn revivir(&mut self, n: GNodo) -> Nodo {
        match n {
            GNodo::Hoja { cwd, shell, nombre, sesion, archivo, charla } => {
                let (gustos, cfg) = (self.gustos.clone(), self.cfg.clone());
                let id = self.nuevo_panel(cwd, sesion.as_ref().and_then(|(a, s)| orden_retomar(*a, s)), None);
                let p = self.paneles.get_mut(&id).unwrap();
                if let Some(s) = Shell::de(&shell).filter(|s| (*s == Shell::Bash) == cfg!(unix)) { p.shell = s; }
                p.sesion = sesion;
                p.nombre = nombre;
                p.charla = charla.map(|c| Box::new(crate::charla::Charla::abrir(&c).unwrap_or_else(|| crate::charla::Charla::nueva(p.cwd.clone(), &gustos, &cfg))));
                p.vista = archivo.map(|a| Box::new(Vista::nueva(a, None, false)));
                Nodo::Hoja(id)
            }
            GNodo::Div { lado, r, a, b } => { let id = self.id(); Nodo::Div { id, lado, r, a: Box::new(self.revivir(*a)), b: Box::new(self.revivir(*b)) } }
        }
    }
    fn congelar(&self, n: &Nodo) -> Option<GNodo> {
        Some(match n {
            Nodo::Hoja(i) => {
                let p = self.paneles.get(i)?;
                if p.programa.is_some() || p.propia.is_some() { return None; }
                let sesion = match &p.agente { Some(v) => v.sesion.clone().map(|s| (v.agente, s)), None if p.viva.is_none() => p.sesion.clone(), None => None };
                GNodo::Hoja { cwd: self.cwd(*i), shell: p.shell.clave().into(), nombre: self.titulo(*i), sesion, archivo: match &p.vista { Some(v) if v.commit.is_some() => return None, v => v.as_ref().map(|v| v.ruta.clone()) }, charla: p.charla.as_ref().map(|c| c.g.id.clone()) }
            }
            Nodo::Div { lado, r, a, b, .. } => match (self.congelar(a), self.congelar(b)) {
                (Some(a), Some(b)) => GNodo::Div { lado: *lado, r: *r, a: Box::new(a), b: Box::new(b) },
                (a, b) => return a.or(b),
            },
        })
    }
    /// Sin marco del sistema, Windows dice que una ventana minimizada mide lo que su viejo ícono: 160 píxeles de ancho.
    pub fn minimizada(&self) -> bool { cfg!(windows) && self.win.as_ref().is_some_and(|w| w.v.is_minimized() == Some(true)) }
    pub fn guardar(&self) {
        self.contar_proyectos();
        if self.dueno.is_none() { return; }
        let (tam, maximizada) = self.win.as_ref().filter(|_| !self.minimizada()).map(|w| { let s = w.v.inner_size(); ((s.width, s.height), w.v.is_maximized()) }).unwrap_or(self.geo);
        let (mut pestanas, mut marcas, mut abajo) = (vec![], vec![], vec![]);
        let mut activa = self.activa;
        for (i, p) in self.pestanas.iter().enumerate() {
            // Ajustes, Estadísticas y los commits abiertos no se restauran: se abren cuando hagan falta.
            let Some(n) = self.congelar(&p.raiz) else { if i < self.activa { activa -= 1; } continue };
            pestanas.push(n);
            marcas.push((p.grupo, p.nombre.clone()));
            abajo.push(p.abajo.as_ref().map(|a| self.congelar_abajo(a)));
        }
        let n = pestanas.len();
        let g = Guardado { pestanas, marcas, abajo, plegadas: self.plegadas.clone(), grupos: self.grupos.clone(), activa: activa.min(n.saturating_sub(1)), barra: self.barra, ancho: self.cfg.ancho_barra, tam, maximizada, normal: self.normal };
        crate::uso::guardar(&config::dir_estado().join("pestanas.json"), &serde_json::to_vec(&g).unwrap_or_default());
    }

    pub fn id(&mut self) -> u32 { self.sig += 1; self.sig }
    pub fn nuevo_panel(&mut self, cwd: PathBuf, pendiente: Option<String>, programa: Option<Vec<String>>) -> u32 {
        let id = self.id();
        self.paneles.insert(id, Panel { viva: None, shell: crate::shell::preferida(), cwd, viene_agente: pendiente.as_deref().is_some_and(agentes::es_orden), pendiente, programa, agente: None, sesion: None, nombre: String::new(), bloque: None, sin_ver: false, ultima_tecla: 0, revisar: 0, zona: (0, 0, 0, 0), error: None, vista: None, propia: None, charla: None });
        id
    }
    /// Al dividir, la terminal nueva usa la misma shell que la de al lado.
    pub fn misma_shell(&mut self, de: u32, a: u32) { if let Some(s) = self.paneles.get(&de).map(|p| p.shell) { if let Some(p) = self.paneles.get_mut(&a) { p.shell = s; } } }
    pub fn nueva_pestana(&mut self, cwd: PathBuf, orden: Option<String>) {
        let id = self.nuevo_panel(cwd, orden, None);
        self.insertar_pestana(id);
    }
    pub fn insertar_pestana(&mut self, id: u32) {
        let fin = self.cfg.nueva_pestana == "al_final";
        let en = if self.pestanas.is_empty() { 0 } else if fin { self.pestanas.len() } else { self.activa + 1 };
        // Como en Warp: la pestaña nueva nace en el grupo de la que estabas usando.
        let grupo = self.pestanas.get(if fin { en.saturating_sub(1) } else { self.activa }).and_then(|p| p.grupo);
        let grupo = self.grupo_heredado(grupo, id);
        self.pestanas.insert(en, Pestana { raiz: Nodo::Hoja(id), foco: id, grupo, nombre: String::new(), abajo: None, salio: None, amplia: None });
        self.activa = en;
        self.ordenar();
        self.activar(self.activa);
        self.guardar();
    }
    /// La abrió un agente: queda al lado de la suya, sin quitarte de donde estás.
    pub fn pestana_detras(&mut self, id: u32, de: u32) {
        let i = self.pestanas.iter().position(|p| p.todas().contains(&de)).unwrap_or(self.activa);
        let grupo = self.grupo_heredado(self.pestanas.get(i).and_then(|p| p.grupo), id);
        let en = (i + 1).min(self.pestanas.len());
        self.pestanas.insert(en, Pestana { raiz: Nodo::Hoja(id), foco: id, grupo, nombre: String::new(), abajo: None, salio: None, amplia: None });
        if self.activa >= en { self.activa += 1; }
        self.ordenar();
        self.guardar();
        self.repintar();
    }
    /// Abre una sesión que Claude tiene en segundo plano, o va a donde ya se ve.
    fn ver_fondo(&mut self, job: &str) {
        let Some(f) = self.externos.iter().find(|f| f.fondo() == Some(job)) else { return };
        let (cwd, orden) = (PathBuf::from(&f.cwd), format!("claude attach {job}"));
        self.nueva_pestana(if cwd.is_dir() { cwd } else { home() }, Some(orden));
    }
    pub fn activar(&mut self, i: usize) {
        if i >= self.pestanas.len() { return; }
        self.guardar_nota();
        self.activa = i;
        self.grabando = None;
        self.menu = None;
        self.completa = None;
        self.busca = None;
        self.campo = Campo::Ninguno;
        self.al_enfocar();
    }
    pub fn al_enfocar(&mut self) {
        let h = self.pestanas[self.activa].visibles();
        if self.enfocada { self.notas.visto(&h); for i in h { if let Some(p) = self.paneles.get_mut(&i) { p.sin_ver = false; } } }
        if self.modo_archivos { self.situar_arbol(false); }
        if self.panel().is_some_and(|p| p.propia == Some(Propia::Memoria)) { self.mirar_memoria(); }
        if self.panel_de(Propia::Agentes).is_some_and(|i| self.pestanas[self.activa].visibles().contains(&i)) { self.mirar_instalados(); }
        self.repintar();
    }
    fn grupo_actual(&self) -> Option<&Grupo> { let g = self.pestanas.get(self.activa)?.grupo?; self.grupos.iter().find(|x| x.id == g) }
    pub fn situar_arbol(&mut self, recargar: bool) {
        let c = self.cwd(self.foco());
        // El proyecto de la carpeta, tenga o no su grupo de pestañas. Si salió de él con un «cd», el del grupo.
        let g = self.grupo_actual();
        let suyo = || { let v = self.carpetas_de(&c); Some((self.proyecto_de(&c)?.0, v)) };
        let p = match g { Some(g) if g.cubre(&c).is_some() => Some((g.nombre.clone(), g.carpetas.clone())), _ => suyo().or_else(|| g.map(|g| (g.nombre.clone(), g.carpetas.clone()))) };
        match p.filter(|p| p.1.len() > 1) { Some((n, v)) => self.arbol.ir_varias(&n, &v, &c), None => self.arbol.ir(&c) }
        if recargar { self.arbol.recargar(); }
    }
    /// Orden para abrir un agente; en un espacio de trabajo Claude recibe todas las carpetas.
    pub fn orden_nueva(&self, a: u8, cwd: &Path) -> String {
        let mut o = AGENTES[a as usize].bins[0].to_string();
        if a == agentes::CLAUDE { if let Some(g) = self.grupo_actual() { o += &espacios::add_dir(&g.carpetas, cwd, crate::shell::preferida()); } }
        o
    }
    fn alternar_abajo(&mut self) {
        let Some(p) = self.pestanas.get_mut(self.activa) else { return };
        match &mut p.abajo {
            None => { self.nueva_abajo(); return; }
            Some(a) if a.visible => {
                // Se esconde sin cerrar nada; el foco vuelve arriba.
                a.visible = false;
                p.enfocar(p.principal());
            }
            Some(a) => { let id = a.act; p.enfocar(id); }
        }
        self.guardar();
        self.al_enfocar();
    }
    /// La próxima pestaña tendrá una shell recién abierta.
    pub fn renovar_reserva(&mut self) { self.reserva = None; self.pedir_reserva = Some(Instant::now() + Duration::from_millis(1200)); }
    fn nueva_abajo(&mut self) {
        let f = self.foco();
        let id = self.nuevo_panel(self.cwd(f), None, None);
        self.misma_shell(f, id);
        let p = &mut self.pestanas[self.activa];
        match &mut p.abajo { Some(a) => a.sumar(id), a => *a = Abajo::nuevo(vec![Nodo::Hoja(id)], 0.34) }
        p.enfocar(id);
        self.guardar();
        self.al_enfocar();
    }
    /// Grupo de un proyecto abierto y su última pestaña.
    pub fn grupo_de(&self, nombre: &str) -> Option<(u32, usize)> { self.grupos.iter().filter(|g| g.nombre == nombre && !g.carpetas.is_empty()).find_map(|g| Some((g.id, self.pestanas.iter().rposition(|p| p.grupo == Some(g.id))?))) }
    pub fn abrir_espacio(&mut self, mut e: Espacio) {
        // Si ya está abierto, se le añade otra sesión en su mismo grupo.
        if let Some((g, i)) = self.grupo_de(&e.nombre) {
            if let Some(g) = self.grupos.iter_mut().find(|x| x.id == g) { g.plegado = false; }
            let id = self.nuevo_panel(e.principal.carpeta, e.principal.orden, None);
            self.pestanas.insert(i + 1, Pestana { raiz: Nodo::Hoja(id), foco: id, grupo: Some(g), nombre: String::new(), abajo: None, salio: None, amplia: None });
            self.activar(i + 1);
            self.guardar();
            return;
        }
        let g = self.crear_grupo(e.nombre.clone());
        let tono = Some(self.color_espacio(&e));
        let q = self.grupos.last_mut().unwrap();
        if let Some(c) = e.color { q.color = c; }
        q.tono = tono;
        q.carpetas = e.carpetas();
        // Sin nada que correr en grande, su carpeta no sale dos veces en el mosaico.
        if e.principal.orden.is_none() && let Some(i) = e.abajo.iter().position(|s| s.carpeta == e.principal.carpeta) { e.principal = e.abajo.remove(i); }
        let foco = self.nuevo_panel(e.principal.carpeta, e.principal.orden, None);
        let ids: Vec<u32> = e.abajo.into_iter().map(|s| {
            let arranca = s.orden.is_some();
            let id = self.nuevo_panel(s.carpeta, s.orden, None);
            // Las que traen un comando arrancan ya; las demás, cuando las mires.
            if arranca { let c = self.g.as_ref().map(|g| (g.celda.0, g.celda.1)).unwrap_or((8, 17)); self.asegurar(id, Medida { cols: 100, filas: 14 }, c); }
            id
        }).collect();
        // Con un agente en grande, las demás van abajo. Si no, todas en mosaico.
        let (raices, mut abajo) = if self.paneles[&foco].solo_terminal() { (self.mosaico([vec![foco], ids].concat()), None) } else { (vec![Nodo::Hoja(foco)], Abajo::nuevo(ids.into_iter().map(Nodo::Hoja).collect(), 0.3)) };
        let i = self.pestanas.len();
        for raiz in raices { self.pestanas.push(Pestana { foco: raiz.lista()[0], raiz, grupo: Some(g), nombre: String::new(), abajo: abajo.take(), salio: None, amplia: None }); }
        self.activar(i);
        self.guardar();
    }
    /// Abre un proyecto con lo que se eligió a su lado en el menú.
    fn abrir_espacio_con(&mut self, mut e: Espacio, con: Con) {
        match con {
            Con::Chat => {
                // Si el proyecto está abierto, el chat va con sus pestañas.
                let g = self.grupo_de(&e.nombre).map(|g| g.0);
                self.nuevo_chat_en(e.principal.carpeta);
                self.pestanas[self.activa].grupo = g;
                if let Some(g) = self.grupos.iter_mut().find(|x| Some(x.id) == g) { g.plegado = false; }
                self.ordenar();
                self.guardar();
                return;
            }
            Con::Terminal => e.principal.orden = None,
            Con::Agente(a) => {
                let bins = AGENTES[a as usize].bins;
                // Si ya era el suyo, se respeta su comando.
                if !e.principal.orden.as_deref().and_then(|o| o.split_whitespace().next()).is_some_and(|b| bins.contains(&b)) {
                    let mas = if a == agentes::CLAUDE { espacios::add_dir(&e.carpetas(), &e.principal.carpeta, crate::shell::preferida()) } else { String::new() };
                    e.principal.orden = Some(format!("{}{mas}", bins[0]));
                }
            }
        }
        self.abrir_espacio(e);
    }
    /// Sigue al ratón por el menú: qué fila enseña lo que tiene al lado.
    fn mirar_formas(&mut self, antes: (f32, f32), z: Option<&Accion>) {
        let Some(m) = &self.menu else { self.formas = None; return };
        if let Some(f) = self.formas.as_mut().filter(|f| *z.unwrap_or(&Accion::Nada) == Accion::Nada || dentro(f.zona, self.raton.0, self.raton.1)) { f.cede = None; return; }
        let Some(Accion::Menu(o)) = z else { return };
        let va = m.items.iter().position(|q| match q { Item::Proyecto(i) => matches!(o, Orden::Espacio(j) | Orden::EditarEspacio(j) if i == j), Item::Lado(.., p, v) => p == o && !v.is_empty(), _ => false });
        if self.formas.as_ref().map(|f| f.i) == va { if let Some(f) = &mut self.formas { f.cede = None; } return; }
        // En diagonal hacia ellas se cruzan otras filas: esas no cuentan, salvo que se quede ahí.
        if let Some(f) = self.formas.as_mut().filter(|f| hacia(antes, self.raton, f.zona)) { f.cede = Some(Instant::now() + Duration::from_millis(220)); return; }
        self.formas = va.map(|i| Formas { i, zona: (0, 0, 0, 0), cede: None });
        self.repintar();
    }
    fn ceder_formas(&mut self) {
        self.formas = None;
        let z = self.zona_en(self.raton.0, self.raton.1).map(|z| z.0);
        self.mirar_formas(self.raton, z.as_ref());
        self.repintar();
    }
    fn menu_nueva(&mut self, x: f32, y: f32) {
        self.cargar_proyectos();
        self.formas = None;
        let at = |a| self.cfg.atajos.bonito(a);
        let chat = self.cfg.empezar == "chat";
        let mut items = vec![Item::Op("Nueva terminal".into(), if chat { String::new() } else { at(Atajo::NuevaPestana) }, Orden::NuevaTerminal, true), Item::Op("Nuevo chat".into(), if chat { at(Atajo::NuevaPestana) } else { String::new() }, Orden::NuevoChat, true)];
        let otras: Vec<Shell> = crate::shell::disponibles();
        if otras.len() > 1 { for s in otras { items.push(Item::Op(s.nombre().into(), if s == crate::shell::preferida() { "la de siempre".into() } else { String::new() }, Orden::NuevaCon(s), true)); } items.push(Item::Sep); }
        for a in &self.instalados { items.push(Item::Op(AGENTES[*a as usize].nombre.into(), if *a == agentes::CLAUDE { at(Atajo::NuevaSesion) } else { String::new() }, Orden::NuevaSesion(*a), true)); }
        items.push(Item::Op("Conectar agentes…".into(), String::new(), Orden::Conectar, true));
        items.push(Item::Sep);
        items.extend((0..self.espacios.len()).map(Item::Proyecto));
        items.push(Item::Op("Nuevo proyecto…".into(), String::new(), Orden::NuevoProyecto, true));
        items.extend([Item::Sep, Item::Op("Reabrir pestaña cerrada".into(), at(Atajo::Reabrir), Orden::Reabrir, !self.cerradas.is_empty())]);
        self.menu = Some(Menu { x, y, items, panel: self.foco() });
        self.repintar();
    }
    pub fn foco(&self) -> u32 { self.pestanas.get(self.activa).map(|p| p.foco).unwrap_or(0) }
    pub fn panel_de(&self, q: Propia) -> Option<u32> { self.paneles.iter().find(|p| p.1.propia == Some(q)).map(|p| *p.0) }
    /// Abre Estadísticas o Ajustes en su pestaña; si ya existe, va a ella y devuelve `false`.
    pub fn abrir_propia(&mut self, q: Propia) -> bool {
        if let Some(id) = self.panel_de(q) { self.ir_a(id); return false; }
        let id = self.nuevo_panel(self.cwd(self.foco()), None, None);
        if let Some(p) = self.paneles.get_mut(&id) { p.propia = Some(q); p.nombre = match q { Propia::Uso => "Estadísticas", Propia::Limites => "Uso", Propia::Ajustes => "Ajustes", Propia::Sub => "Subagente", Propia::Memoria => "Memoria", Propia::Agentes => "Agentes" }.into(); }
        self.insertar_pestana(id);
        true
    }
    pub fn panel(&self) -> Option<&Panel> { self.paneles.get(&self.foco()) }
    pub fn cwd(&self, id: u32) -> PathBuf {
        let Some(p) = self.paneles.get(&id) else { return home() };
        p.viva.as_ref().map(|t| t.comun.estado.lock().cwd.clone()).unwrap_or_else(|| p.cwd.clone())
    }
    pub fn carpeta_nueva(&self) -> PathBuf { if self.cfg.carpeta_nueva == "inicio" { home() } else { self.cwd(self.foco()) } }
    /// Nombre que se ve en la pestaña.
    pub fn titulo(&self, id: u32) -> String {
        let Some(p) = self.paneles.get(&id) else { return String::new() };
        if let Some(c) = &p.charla { return c.titulo(); }
        if let Some(v) = &p.agente { if !v.nombre.is_empty() { return v.nombre.clone(); } return AGENTES[v.agente as usize].nombre.into(); }
        let Some(t) = &p.viva else { return if p.nombre.is_empty() { corta(&p.cwd) } else { p.nombre.clone() } };
        if let Some(pr) = &p.programa { return pr.last().map(|x| corta(Path::new(x))).unwrap_or_default(); }
        let e = t.comun.estado.lock();
        if e.fase == Fase::Corriendo { if let Some(b) = e.bloques.back() { if !b.cmd.is_empty() { return b.cmd.lines().next().unwrap_or("").chars().take(60).collect(); } } }
        corta(&e.cwd)
    }

    /// Arranca la terminal de un panel la primera vez que se ve.
    pub fn asegurar(&mut self, id: u32, m: Medida, celda: (i32, i32)) {
        let Some(p) = self.paneles.get_mut(&id) else { return };
        if let Some(v) = &mut p.vista { v.pedir(id, &self.proxy); return; }
        if let Some(t) = &mut p.viva { t.redimensionar(m, celda); return; }
        if p.error.is_some() || p.propia.is_some() || p.charla.is_some() { return; }
        // Si ya mostró su prompt es que no supo esperar: esa no sirve.
        if self.reserva.as_ref().is_some_and(|t| t.comun.estado.lock().fase != Fase::Arrancando) { self.reserva = None; }
        let r = if p.programa.is_none() && p.shell == crate::shell::preferida() && self.reserva.is_some() {
            let mut t = self.reserva.take().unwrap();
            t.comun.id.store(id, Relaxed);
            t.redimensionar(m, celda);
            t.activar(&p.cwd, p.pendiente.take());
            Ok(t)
        } else {
            Terminal::abrir(Arranque { id, shell: p.shell, cwd: &p.cwd, medida: m, celda, historial: self.cfg.historial as usize, programa: p.programa.as_deref(), pendiente: p.pendiente.take(), reserva: false, cursor: forma_cursor(&self.cfg.cursor) }, self.proxy.clone())
        };
        #[cfg(windows)]
        if p.shell == Shell::Wsl && !std::mem::replace(&mut self.wsl_leida, true) {
            let px = self.proxy.clone();
            std::thread::spawn(move || {
                let Some(w) = crate::shell::programa(Shell::Wsl) else { return };
                if let Ok(o) = crate::sistema::orden(&w.to_string_lossy()).args(["--exec", "bash", "-c", "tail -n 3000 ~/.bash_history"]).output() { let _ = px.send_event(Aviso::Historia(Shell::Wsl, o.stdout)); }
            });
        }
        match r { Ok(t) => p.viva = Some(t), Err(e) => p.error = Some(format!("No se pudo abrir la terminal: {e}")) }
        self.pedir_reserva = Some(Instant::now() + Duration::from_millis(1200));
    }

    pub fn cerrar_panel(&mut self, id: u32, el: &ActiveEventLoop) {
        if let Some(i) = self.pestanas.iter().position(|p| p.todas() == [id]) { self.apartar(i); }
        self.quitar_panel(id, el);
    }
    fn quitar_panel(&mut self, id: u32, el: &ActiveEventLoop) {
        self.apuntar_hija(id);
        match self.paneles.remove(&id).and_then(|p| p.propia) { Some(Propia::Uso) => self.uso = None, Some(Propia::Limites) => self.consumo.des = 0.0, Some(Propia::Sub) => self.sub = None, Some(Propia::Ajustes) => { self.temas = vec![]; self.grabando = None; } Some(Propia::Memoria) => { self.cerrar_memoria(); self.mem = None; } Some(Propia::Agentes) => self.conectar.des = 0.0, None => {} }
        if let Some(i) = self.pestanas.iter().position(|p| p.todas().contains(&id)) {
            if !self.pestanas[i].quitar(id) {
                self.pestanas.remove(i);
                if i < self.activa || self.activa >= self.pestanas.len() { self.activa = self.activa.saturating_sub(1); }
            }
        }
        if self.pestanas.is_empty() { self.salir(el); return; }
        self.ordenar();
        self.guardar();
        self.al_enfocar();
    }
    pub fn titulo_pestana(&self, i: usize) -> String {
        let p = &self.pestanas[i];
        if p.nombre.is_empty() { self.titulo(p.principal()) } else { p.nombre.clone() }
    }
    /// Junta las pestañas de cada grupo donde está la primera y olvida los grupos vacíos.
    fn ordenar(&mut self) {
        let foco = self.foco();
        let mut v: Vec<Pestana> = std::mem::take(&mut self.pestanas);
        while !v.is_empty() {
            let p = v.remove(0);
            let g = p.grupo;
            self.pestanas.push(p);
            if g.is_some() {
                let (suyas, resto) = v.into_iter().partition(|q| q.grupo == g);
                self.pestanas.extend::<Vec<Pestana>>(suyas);
                v = resto;
            }
        }
        if let Some(i) = self.pestanas.iter().position(|p| p.foco == foco) { self.activa = i; }
        self.grupos.retain(|g| self.pestanas.iter().any(|p| p.grupo == Some(g.id)));
    }
    /// El grupo de una pestaña que vuelve.
    fn revivir_grupo(&mut self, g: Grupo) -> u32 {
        // Se busca por lo que es y no por su número, que pudo pasar a otro grupo.
        if let Some(x) = self.grupos.iter_mut().find(|x| x.nombre == g.nombre && x.carpetas == g.carpetas) { x.plegado = false; return x.id; }
        // Si era la última de su grupo, el grupo también vuelve.
        let id = self.crear_grupo(g.nombre.clone());
        if let Some(x) = self.grupos.last_mut() { *x = Grupo { id, plegado: false, ..g }; }
        id
    }
    /// El grupo del proyecto abierto que tiene esta carpeta; si está en varios, la ruta más específica.
    fn grupo_en(&self, d: &Path) -> Option<u32> { self.grupos.iter().filter_map(|g| Some((g.cubre(d)?, g.id))).max_by_key(|x| x.0).map(|x| x.1) }
    /// El grupo que hereda una pestaña nueva: el de un proyecto, solo si su carpeta es de ese proyecto.
    /// Los archivos abiertos, Ajustes y demás se quedan con la pestaña de la que salen.
    fn grupo_heredado(&self, g: Option<u32>, id: u32) -> Option<u32> {
        let x = self.grupos.iter().find(|x| Some(x.id) == g)?;
        if x.carpetas.is_empty() || !self.paneles.get(&id).is_some_and(|p| p.es_sitio()) { return g; }
        let d = self.sitio(id);
        if x.cubre(&d).is_some() { g } else { self.grupo_en(&d) }
    }
    /// Dónde trabaja un panel. Un chat en una copia aparte sigue siendo de su proyecto.
    fn sitio(&self, id: u32) -> PathBuf { self.paneles.get(&id).and_then(|p| p.charla.as_ref()).map(|c| c.g.casa()).unwrap_or_else(|| self.cwd(id)) }
    /// Saca una pestaña de su grupo o la pasa a otro. Queda detrás del grupo al que va o, si se queda sin ninguno, del que deja.
    fn cambiar_grupo(&mut self, i: usize, g: Option<u32>) {
        let foco = self.foco();
        let mut p = self.pestanas.remove(i);
        let junto = g.or(p.grupo);
        p.grupo = g;
        let en = self.pestanas.iter().rposition(|q| q.grupo == junto).map_or(i, |j| j + 1);
        self.pestanas.insert(en, p);
        self.activa = self.pestanas.iter().position(|p| p.foco == foco).unwrap_or(0);
        self.ordenar();
        self.guardar();
    }
    /// La pestaña sigue a su carpeta: al salir del proyecto deja su grupo, y al entrar en uno abierto se une.
    /// Solo cuenta cruzar el límite: así se respeta la que alguien metió o sacó a mano.
    pub fn seguir_carpeta(&mut self, id: u32, antes: &Path) {
        // Las terminales de abajo son de apoyo: no se llevan la pestaña.
        let arriba = |p: &Pestana| { let mut v = vec![]; p.raiz.hojas(&mut v); v };
        let Some(i) = self.pestanas.iter().position(|p| arriba(p).contains(&id)) else { return };
        let d = self.sitio(id);
        let p = &self.pestanas[i];
        let deja = p.grupo.and_then(|g| self.grupos.iter().find(|x| x.id == g)).cloned();
        if let Some(g) = &deja {
            // Un grupo hecho a mano no tiene carpetas. Y con la pantalla dividida, basta con que quede un panel en el proyecto.
            if g.carpetas.is_empty() || arriba(p).into_iter().any(|x| g.cubre(&self.sitio(x)).is_some()) { return; }
        }
        let sale = deja.as_ref().is_some_and(|g| g.cubre(antes).is_some());
        let vuelve = p.salio.clone().filter(|g| g.cubre(&d).is_some());
        let va = self.grupo_en(&d).or_else(|| Some(self.revivir_grupo(vuelve?)));
        let entra = va.is_some_and(|v| self.grupos.iter().any(|g| g.id == v && g.cubre(antes).is_none()));
        if !sale && !entra { return; }
        if deja.is_some() { self.pestanas[i].salio = deja; }
        self.cambiar_grupo(i, va);
        self.repintar();
    }
    fn crear_grupo(&mut self, nombre: String) -> u32 {
        let id = self.grupos.iter().map(|g| g.id).max().unwrap_or(0) + 1;
        // Se toma el primer color que no esté en uso.
        let color = (0..COLORES.len() as u8).find(|c| !self.grupos.iter().any(|g| g.color == *c)).unwrap_or(id as u8 % COLORES.len() as u8);
        self.grupos.push(Grupo { id, nombre, color, plegado: false, carpetas: vec![], tono: None });
        id
    }
    /// Proyecto de una pestaña: la raíz de su repositorio o, si no hay, su carpeta.
    fn proyecto(&self, i: usize) -> String {
        let c = self.cwd(self.pestanas[i].foco);
        corta(c.ancestors().find(|d| d.join(".git").exists()).unwrap_or(&c))
    }
    fn por_carpeta(&mut self) {
        for i in 0..self.pestanas.len() {
            let n = self.proyecto(i);
            let g = self.grupos.iter().find(|g| g.nombre == n).map(|g| g.id);
            let g = g.unwrap_or_else(|| self.crear_grupo(n));
            self.pestanas[i].grupo = Some(g);
        }
        self.ordenar();
        self.guardar();
    }
    /// Guarda el nombre que se estaba escribiendo.
    fn fin_renombre(&mut self, vale: bool) {
        let Some((q, t)) = self.renombra.take() else { return };
        if matches!(q, Renombre::Nuevo(..)) { self.arbol.nuevo = None; self.arbol.recargar(); }
        if !vale { return; }
        let t = t.trim().to_string();
        match q {
            Renombre::Pestana(f) => if let Some(p) = self.pestanas.iter_mut().find(|p| p.foco == f) { p.nombre = t; },
            Renombre::Grupo(g) => if let Some(g) = self.grupos.iter_mut().find(|x| x.id == g) { g.nombre = t; },
            Renombre::Archivo(p, ext) => { if !t.is_empty() { self.renombrar(p, &format!("{t}{ext}")); } return; }
            Renombre::Color(id, de) => { if let Some(c) = crate::tema::hex(&format!("#{}", t.trim_start_matches('#'))) { self.pintar_color(id, de, Some(c)); } return; }
            Renombre::Memoria(r, que) => { self.nombrar_memoria(r, que, &t); return; }
            Renombre::Nuevo(d, dir) => { if !t.is_empty() { self.crear(d, dir, &t); } return; }
        }
        self.guardar();
    }
    fn menu_pestana(&mut self, i: usize, x: f32, y: f32) {
        let Some(p) = self.pestanas.get(i) else { return };
        let at = |a| self.cfg.atajos.bonito(a);
        let op = |t: &str, a: String, o: Orden, ok: bool| Item::Op(t.into(), a, o, ok);
        let no = String::new;
        let mut items = vec![op("Renombrar pestaña", no(), Orden::RenombrarPestana(p.foco), true), op("Duplicar pestaña", no(), Orden::DuplicarPestana(i), self.duplicable(i)), op("Reabrir la última cerrada", at(Atajo::Reabrir), Orden::Reabrir, !self.cerradas.is_empty()), Item::Sep, op("Abrir su carpeta en el explorador", no(), Orden::AbrirFuera(self.cwd(p.foco)), true), op("Copiar la ruta de su carpeta", no(), Orden::CopiarTexto(self.cwd(p.foco).to_string_lossy().into()), true), Item::Sep, op("Crear grupo", at(Atajo::Agrupar), Orden::CrearGrupo(i), true)];
        for g in self.grupos.iter().filter(|g| Some(g.id) != p.grupo) { items.push(op(&format!("Mover a «{}»", if g.nombre.is_empty() { "sin nombre" } else { &g.nombre }), no(), Orden::AGrupo(i, g.id), true)); }
        if !self.grupos.is_empty() { items.push(op("Quitar del grupo", no(), Orden::SacarDeGrupo(i), p.grupo.is_some())); }
        items.extend([op("Agrupar todas por proyecto", at(Atajo::PorCarpeta), Orden::PorCarpeta, true), Item::Sep, op("Cerrar pestaña", no(), Orden::CerrarPestana(i), true), op("Cerrar las demás", no(), Orden::CerrarOtras(i), self.pestanas.len() > 1), op("Cerrar las de la derecha", no(), Orden::CerrarDerecha(i), i + 1 < self.pestanas.len())]);
        self.menu = Some(Menu { x, y, items, panel: p.foco });
        self.repintar();
    }
    fn menu_grupo(&mut self, g: u32, x: f32, y: f32) {
        let op = |t: &str, o: Orden| Item::Op(t.into(), String::new(), o, true);
        let items = vec![Item::Colores(g), Item::Sep, op("Renombrar grupo", Orden::RenombrarGrupo(g)), op("Nueva terminal en el grupo", Orden::NuevaEnGrupo(g)), op(if self.grupos.iter().any(|x| x.id == g && !x.carpetas.is_empty()) { "Editar proyecto…" } else { "Convertir en proyecto…" }, Orden::EditarGrupo(g)), Item::Sep, op("Desagrupar", Orden::Desagrupar(g)), op("Cerrar grupo", Orden::CerrarGrupo(g))];
        self.menu = Some(Menu { x, y, items, panel: self.foco() });
        self.repintar();
    }
    pub fn cerrar_varias(&mut self, focos: Vec<u32>, el: &ActiveEventLoop) {
        for f in focos { if let Some(i) = self.pestanas.iter().position(|p| p.foco == f) { self.cerrar_pestana(i, el); } }
    }
    fn cerrar_pestana(&mut self, i: usize, el: &ActiveEventLoop) {
        let mut h = vec![];
        if let Some(p) = self.pestanas.get(i) { h = p.todas(); self.apartar(i); }
        for id in h { self.quitar_panel(id, el); }
    }
    pub fn salir(&mut self, el: &ActiveEventLoop) {
        self.cerrar_memoria();
        avisos::cerrar_escritorio();
        self.olvidar_copiado();
        self.echar_llave();
        crate::pedidos::cerrar();
        self.guardar();
        self.paneles.clear();
        self.reserva = None;
        // El portapapeles usa la conexión con el escritorio: hay que soltarlo antes de cerrarla.
        self.llevar = None;
        self.portapapeles = None;
        self.primario = None;
        el.exit();
    }

    pub fn repintar(&self) { self.todo.set(true); self.repintar_texto(); }
    /// Pide un cuadro que solo retoca lo que cambió en las terminales y las animaciones.
    pub fn repintar_texto(&self) { if let Some(w) = &self.win { w.v.request_redraw(); } }
    fn latir(&mut self, ms: u64) {
        let t = Instant::now() + Duration::from_millis(ms);
        if self.tictac.is_none_or(|x| x > t) { self.tictac = Some(t); }
    }

    /// Revisión periódica: solo corre mientras haya agentes abiertos o comandos recién lanzados.
    pub fn tic(&mut self) {
        self.cuenta += 1;
        let visibles = self.pestanas.get(self.activa).map(|p| p.visibles()).unwrap_or_default();
        let (mut cambio, mut seguir, mut guardar, mut avisos) = (false, false, false, vec![]);
        for (id, p) in self.paneles.iter_mut() {
            let Some(t) = &p.viva else { continue };
            let (fase, titulo, cwd) = { let e = t.comun.estado.lock(); (e.fase, e.titulo.clone(), e.cwd.clone()) };
            if fase != Fase::Corriendo {
                if p.agente.take().is_some() { cambio = true; guardar = true; }
                continue;
            }
            if p.agente.is_none() && p.revisar == 0 { continue; }
            p.revisar = p.revisar.saturating_sub(1);
            seguir = true;
            let pid = t.al_frente();
            if p.agente.as_ref().is_none_or(|v| v.pid != pid) {
                if let Some(a) = agentes::reconocer(pid) { p.agente = Some(Vivo::nuevo(a, pid)); cambio = true; guardar = true; }
                else if p.agente.as_ref().is_some_and(|v| !crate::sistema::existe(v.pid)) { p.agente = None; cambio = true; }
            }
            if let Some(v) = &mut p.agente {
                let (antes, ses) = (v.sit, v.sesion.clone());
                let levanto = |v: &Vivo| v.subs.iter().filter(|s| s.de.is_some()).count();
                let habia = levanto(v);
                cambio |= v.refrescar(&titulo, t.comun.ultima_salida.load(Relaxed), p.ultima_tecla, t.comun.toque.load(Relaxed));
                // Si levanta a otro agente se despliega solo, como en el chat.
                if levanto(v) > habia { self.subs_ver.entry(*id).or_insert(false); }
                guardar |= ses != v.sesion;
                if antes == Situacion::Trabajando && v.sit != antes && !(self.enfocada && visibles.contains(id)) {
                    p.sin_ver = true;
                    avisos.push((*id, v.agente, if v.nombre.is_empty() { AGENTES[v.agente as usize].nombre.to_string() } else { v.nombre.clone() }, corta(&cwd), v.sesion.clone(), v.sit));
                }
            }
        }
        // Uno que se instaló con la ventana abierta.
        if self.paneles.values().filter_map(|p| p.agente.as_ref()).any(|v| !self.instalados.contains(&v.agente)) { self.instalados = agentes::instalados(); }
        for (id, a, nombre, proy, ses, sit) in avisos {
            let x = avisos::ultimo_mensaje(a, ses.as_deref());
            self.avisar(id, Some(a), nombre, proy, x, if sit == Situacion::Espera { Tipo::Espera } else { Tipo::Termino });
        }
        cambio |= self.seguir_sub();
        // El reloj de cada agente avanza aunque nada más cambie.
        if seguir && self.cuenta % 10 == 0 { cambio = true; }
        if seguir && self.cuenta % 5 == 0 { self.mirar_externos(); }
        // Mientras un agente trabaja, los cambios se van viendo.
        if self.enfocada && !self.repo.0.as_os_str().is_empty() && self.paneles.values().any(|p| p.agente.is_some() || p.charla.as_ref().is_some_and(|c| c.fase != crate::charla::Fase::Libre)) && (cambio || self.cuenta % 5 == 0) { self.mirar_repo(self.repo.0.clone()); self.mirar_arbol(true); }
        if guardar { self.guardar(); }
        if cambio { self.repintar(); }
        self.tictac = None;
        if seguir { self.latir(if self.enfocada { 1000 } else { 2000 }); }
    }
    /// Lee la rama y los cambios en otro hilo. Si ya hay una lectura en curso, repite al terminar.
    pub fn mirar_repo(&mut self, d: PathBuf) {
        if self.repo.0 != d { self.repo = (d.clone(), None); self.node = None; }
        if self.repo_pide.0 { self.repo_pide.1 = true; return; }
        self.repo_pide = (true, false);
        let p = self.proxy.clone();
        let _ = std::thread::Builder::new().name("repo".into()).spawn(move || { let (r, n) = (crate::visor::leer_repo(&d), crate::etiquetas::version_node(&d)); let _ = p.send_event(Aviso::Git(d, r, n)); });
    }
    fn mirar_externos(&mut self) {
        let mios: Vec<i32> = self.paneles.values().filter_map(|p| p.agente.as_ref()).flat_map(|v| [Some(v.pid), v.fondo.flatten()]).flatten().collect();
        let e: Vec<_> = agentes::claudes_abiertos().into_iter().filter(|f| !mios.contains(&f.pid)).collect();
        let firma = |v: &[FichaClaude]| v.iter().map(|f| (f.pid, f.status.clone(), f.name.clone())).collect::<Vec<_>>();
        if firma(&e) != firma(&self.externos) { self.externos = e; self.repintar(); }
    }
    pub fn indexar(&mut self) {
        if self.indexando { return; }
        self.indexando = true;
        let p = self.proxy.clone();
        let _ = std::thread::Builder::new().name("indice".into()).spawn(move || {
            crate::sistema::sin_prisa();
            let _ = p.send_event(Aviso::Indice(Box::new(crate::uso::indexar())));
        });
    }
    fn resumir(&mut self, dias: u32, filtro: Option<u8>) {
        let p = self.proxy.clone();
        let _ = std::thread::Builder::new().name("resumen".into()).spawn(move || { let _ = p.send_event(Aviso::Resumen(Box::new(crate::uso::resumir(dias, filtro)))); });
    }

    // ── Portapapeles ──────────────────────────────────────────────────────────
    pub fn copiar(&mut self, t: String) {
        if t.is_empty() { return; }
        if let Some(c) = &mut self.portapapeles { let _ = c.set_contents(t); }
    }
    fn pegar(&mut self, primario: bool) {
        let f = self.foco();
        if !primario && self.panel().is_some_and(|p| p.charla.is_some()) { self.pegar_charla(f); return; }
        let c = if primario { &mut self.primario } else { &mut self.portapapeles };
        let Some(t) = c.as_mut().and_then(|c| c.get_contents().ok()).filter(|t| !t.is_empty()) else { return };
        self.pegar_texto(&t);
    }
    pub fn pegar_texto(&mut self, t: &str) { self.texto_en(self.foco(), t) }
    pub fn texto_en(&mut self, f: u32, t: &str) {
        if let Some(c) = self.charla(f) { c.con_campo(|c| c.insertar(t)); self.repintar(); return; }
        if let Some(v) = self.paneles.get_mut(&f).and_then(|p| p.vista.as_mut()) { v.insertar(t); v.tintar(f, &self.proxy); self.repintar(); return; }
        if let Some(p) = self.paneles.get(&f).and_then(|p| p.viva.as_ref()) {
            let corchetes = p.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
            // Ni escapes ni controles: un Ctrl+C escondido cortaría el pegado y el resto se ejecutaría.
            let t: String = t.replace("\r\n", "\n").replace('\r', "\n").chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect();
            let t = if corchetes { format!("\x1b[200~{t}\x1b[201~") } else { t.replace('\n', "\r") };
            self.teclear_en(f, t.as_bytes());
        }
    }
    /// Manda bytes al programa del panel enfocado, como si se hubieran escrito.
    pub fn teclear(&mut self, b: &[u8]) { self.teclear_en(self.foco(), b) }
    pub fn teclear_en(&mut self, f: u32, b: &[u8]) {
        let Some(p) = self.paneles.get_mut(&f) else { return };
        p.ultima_tecla = ahora_ms();
        p.bloque = None;
        if let Some(t) = &p.viva {
            { let mut t = t.term.lock(); t.selection = None; t.scroll_display(Scroll::Bottom); }
            t.escribir(b);
        }
        self.repintar();
    }

    fn copiar_seleccion(&mut self) {
        let f = self.foco();
        if self.charla(f).is_some() { self.copiar_charla(f); return; }
        let Some(p) = self.panel() else { return };
        if let Some(v) = &p.vista { if let Some(s) = v.seleccion() { self.copiar(s); } return; }
        let (Some(t), b) = (&p.viva, p.bloque) else { return };
        let g = t.term.lock();
        let s = g.selection_to_string().filter(|s| !s.is_empty()).or_else(|| {
            let id = b?;
            let e = t.comun.estado.lock();
            let cmd = e.bloques.iter().find(|x| x.id == id)?.cmd.clone();
            drop(e);
            Some(format!("{cmd}\n{}", terminal::salida_de(&g, id)))
        });
        drop(g);
        if let Some(s) = s { self.copiar(s); }
    }

    /// Texto escrito en el prompt, si el cursor está al final de él.
    pub fn entrada(t: &terminal::T, e: &terminal::Estado) -> Option<String> {
        if e.fase != Fase::Prompt || t.grid().display_offset() != 0 { return None; }
        let ini = terminal::inicio_entrada(t, e.actual)?;
        let cur = t.grid().cursor.point;
        if cur < ini { return None; }
        let f = &t.grid()[cur.line];
        if (cur.column.0..t.columns()).any(|c| f[Column(c)].c != ' ') { return None; }
        let (mut s, mut p) = (String::new(), ini);
        while p < cur {
            let c = &t.grid()[p];
            if !c.flags.contains(alacritty_terminal::term::cell::Flags::WIDE_CHAR_SPACER) { s.push(c.c); }
            p = terminal::siguiente(t, p);
        }
        Some(s)
    }
    /// La shell del panel activo, como índice de `historia` y `memoria`.
    fn cual(&self) -> usize { self.panel().map_or(crate::shell::preferida(), |p| p.shell) as usize }
    /// Sugerencia del historial: lo que falta para completar lo escrito.
    pub fn sugerencia(&self, escrito: &str, e: &terminal::Estado) -> Option<String> {
        if !self.cfg.sugerencias && !self.completa.as_ref().is_some_and(|c| c.historia) { return None; }
        // Con el historial abierto, en gris va lo elegido.
        if let Some(c) = self.completa.as_ref().filter(|c| c.historia) { return c.ops.get(c.sel)?.texto.strip_prefix(escrito).filter(|r| !r.is_empty()).map(String::from); }
        let n = self.cual();
        self.memoria[n].fantasma(escrito, &e.cwd, e.bloques.back().map(|b| b.cmd.as_str()).unwrap_or(""), &self.historia[n])
    }
    /// Lo escrito en el prompt del panel activo, su carpeta y el comando anterior.
    pub fn prompt(&self) -> Option<(String, PathBuf, String)> {
        let t = self.panel()?.viva.as_ref()?;
        let g = t.term.lock();
        let e = t.comun.estado.lock();
        Some((Self::entrada(&g, &e)?, e.cwd.clone(), e.bloques.back().map(|b| b.cmd.clone()).unwrap_or_default()))
    }
    /// Tab: rellena la recomendación en gris trozo a trozo. Si no la hay, o con Ctrl+Espacio (`menu`),
    /// abre las opciones. Devuelve `false` si no hay nada propio que ofrecer y debe resolverlo bash.
    fn tabular(&mut self, menu: bool) -> bool {
        let Some((s, c, p)) = self.prompt() else { return false };
        let n = self.cual();
        if !menu && self.cfg.sugerencias {
            if let Some(x) = self.memoria[n].fantasma(&s, &c, &p, &self.historia[n]) {
                self.teclear(crate::sugerir::trozo(&x).as_bytes());
                return true;
            }
        }
        // Sin el menú, Tab es de la shell.
        if !menu && !self.cfg.menu_tab { return false; }
        // En una línea vacía, bash ofrecería los miles de programas instalados.
        if s.trim().is_empty() { return true; }
        let ops = self.memoria[n].completar(&s, &c, &p, &self.historia[n]);
        if ops.is_empty() { return false; }
        let una = ops.len() == 1;
        self.completa = Some(Completa::new(ops, self.foco(), s, false));
        if una { self.aplicar(0, false); }
        self.repintar();
        true
    }
    /// Flecha arriba: el historial. Devuelve `false` si no hay nada que mostrar y debe resolverlo bash.
    fn recordar(&mut self) -> bool {
        let Some((s, ..)) = self.prompt() else { return false };
        let n = self.cual();
        let ops = self.memoria[n].anteriores(&s, &self.historia[n]);
        if ops.is_empty() { return false; }
        self.completa = Some(Completa::new(ops, self.foco(), s, true));
        self.repintar();
        true
    }
    /// Escribe la opción en el prompt; con `ejecuta`, además la corre.
    fn aplicar(&mut self, i: usize, ejecuta: bool) {
        let Some(c) = self.completa.take() else { return };
        // Solo si el prompt sigue igual que cuando se calcularon las opciones.
        if c.panel != self.foco() || self.prompt().is_none_or(|p| p.0 != c.entrada) { return; }
        let Some(o) = c.ops.get(i) else { return };
        if c.historia {
            // Ctrl+U vacía la línea: nunca se mezcla lo elegido con algo recién tecleado.
            self.teclear(format!("\x15{}{}", o.texto, if ejecuta { "\r" } else { "" }).as_bytes());
            return;
        }
        let ya: String = c.entrada.chars().skip(c.entrada.chars().count() - o.quita).collect();
        let s = match o.texto.strip_prefix(&ya) { Some(r) => r.to_string(), None => "\x7f".repeat(o.quita) + &o.texto };
        self.teclear(s.as_bytes());
    }
    /// Al seguir escribiendo, el menú se va filtrando.
    fn refrescar_completa(&mut self) {
        let Some(c) = &self.completa else { return };
        if c.panel != self.foco() { self.completa = None; return; }
        let Some((s, d, p)) = self.prompt() else { self.completa = None; return };
        if s == c.entrada { return; }
        let (h, n) = (c.historia, self.cual());
        let ops = if h { self.memoria[n].anteriores(&s, &self.historia[n]) } else if s.trim().is_empty() { vec![] } else { self.memoria[n].completar(&s, &d, &p, &self.historia[n]) };
        self.completa = (!ops.is_empty()).then(|| Completa::new(ops, self.foco(), s, h));
    }

    // ── Órdenes ───────────────────────────────────────────────────────────────
    fn ejecutar(&mut self, o: Orden, panel: u32, el: &ActiveEventLoop) {
        if let Some(p) = self.pestanas.get_mut(self.activa) { if panel != 0 && self.paneles.contains_key(&panel) { p.enfocar(panel); } }
        let viva = |s: &Self| s.paneles.get(&panel).and_then(|p| p.viva.as_ref()).map(|t| (t.term.clone(), t.comun.clone()));
        let cmd_de = |s: &Self, id: u32| viva(s).and_then(|(_, c)| c.estado.lock().bloques.iter().find(|b| b.id == id).map(|b| b.cmd.clone()));
        match o {
            Orden::Copiar => self.copiar_seleccion(),
            Orden::CopiarComando(id) => if let Some(c) = cmd_de(self, id) { self.copiar(c) },
            Orden::CopiarSalida(id) => if let Some((t, _)) = viva(self) { let s = terminal::salida_de(&t.lock(), id); self.copiar(s) },
            Orden::Repetir(id) => if let Some(c) = cmd_de(self, id) { self.pegar_texto(&c); },
            Orden::CopiarTexto(t) => self.copiar(t),
            Orden::Pegar => self.pegar(false),
            Orden::RenombrarPestana(f) => if let Some(i) = self.pestanas.iter().position(|p| p.foco == f) { self.renombra = Some((Renombre::Pestana(f), self.titulo_pestana(i))); },
            Orden::RenombrarGrupo(g) => if let Some(x) = self.grupos.iter().find(|x| x.id == g) { self.renombra = Some((Renombre::Grupo(g), x.nombre.clone())); },
            Orden::CrearGrupo(i) => {
                let n = self.proyecto(i);
                let g = self.crear_grupo(n.clone());
                self.pestanas[i].grupo = Some(g);
                self.ordenar();
                self.guardar();
                self.renombra = Some((Renombre::Grupo(g), n));
            }
            Orden::AGrupo(i, g) => { self.pestanas[i].grupo = Some(g); self.ordenar(); self.guardar(); }
            Orden::SacarDeGrupo(i) => self.cambiar_grupo(i, None),
            Orden::NuevaTerminal => { let c = self.carpeta_nueva(); self.nueva_pestana(c, None) }
            Orden::NuevoChat => self.nuevo_chat(),
            Orden::Charla(id, b) => self.boton_charla(id, b),
            Orden::Dictado(q) => self.tocar_dictado(q),
            Orden::Pulir(q) => self.tocar_pulir(q),
            Orden::AjustesChat => { self.accion(Accion::VerAjustes, el); self.ir_a_seccion(4); }
            Orden::Reabrir => self.reabrir(),
            Orden::Conectar => self.tocar_conectar(crate::conectar::Toca::Pagina),
            Orden::NuevaCon(s) => { let c = self.carpeta_nueva(); self.nueva_pestana(c, None); let f = self.foco(); if let Some(p) = self.paneles.get_mut(&f) { p.shell = s; } self.guardar(); }
            Orden::NuevaSesion(a) => self.accion(Accion::NuevaSesion(a), el),
            Orden::NuevoProyecto => self.editar_proyecto(None, None),
            Orden::EditarEspacio(i) => { let e = self.espacios.get(i).cloned(); self.editar_proyecto(e, None) }
            Orden::EditarGrupo(g) => { let n = self.grupos.iter().find(|x| x.id == g).filter(|x| !x.carpetas.is_empty()).map(|x| x.nombre.clone()); self.cargar_proyectos(); let e = self.espacios.iter().find(|e| Some(&e.nombre) == n.as_ref()).cloned(); self.editar_proyecto(e, Some(g)) }
            Orden::Espacio(i) => if let Some(e) = self.espacios.get(i).cloned() { self.abrir_espacio(e) },
            Orden::EspacioCon(i, c) => if let Some(e) = self.espacios.get(i).cloned() { self.abrir_espacio_con(e, c) },
            Orden::PorCarpeta => self.por_carpeta(),
            Orden::CerrarPestana(i) => self.pedir_cierre(Cierre::Pestanas(vec![self.pestanas[i].foco]), el),
            Orden::CerrarOtras(i) => { let q = self.pestanas[i].foco; let v = self.pestanas.iter().map(|p| p.foco).filter(|f| *f != q).collect(); self.pedir_cierre(Cierre::Pestanas(v), el); }
            Orden::CerrarDerecha(i) => { let v = self.pestanas.iter().skip(i + 1).map(|p| p.foco).collect(); self.pedir_cierre(Cierre::Pestanas(v), el); }
            Orden::CopiarArchivo(v) => if self.llevar.as_ref().is_some_and(|q| !q.copiar(&v)) { self.fallo_archivos("No se pudo copiar", "Vuelve a intentarlo".into()); },
            Orden::Duplicar(v) => self.duplicar(v),
            Orden::Papelera(v) => self.a_la_papelera(v),
            Orden::PegarEn(d) => self.pegar_en(d),
            Orden::Nuevo(d, dir) => self.empezar_nuevo(d, dir),
            Orden::RenombrarArchivo(p) => self.empezar_nombre(p),
            Orden::Pintar(id, de, a) => self.pintar_color(id, de, a),
            Orden::EscribirColor(id, de) => self.renombra = Some((Renombre::Color(id, de), String::new())),
            Orden::Lado(id, l) => self.poner_lado(id, l),
            Orden::Exportar(p, id, f, copiar) => self.exportar(p, id, f, copiar),
            Orden::VerEnCarpeta(p) => crate::sistema::ver_en_carpeta(p),
            Orden::DeFondo(p) => self.de_fondo(&p),
            Orden::DuplicarPestana(i) => if let Some(f) = self.pestanas.get(i).map(|p| p.foco) {
                self.activar(i);
                let (d, sh) = (self.cwd(f), self.paneles.get(&f).map(|p| p.shell));
                let id = self.nuevo_panel(d, None, None);
                if let (Some(p), Some(s)) = (self.paneles.get_mut(&id), sh) { p.shell = s; }
                self.insertar_pestana(id);
            },
            Orden::CerrarGrupo(g) => { let v = self.pestanas.iter().filter(|p| p.grupo == Some(g)).map(|p| p.foco).collect(); self.pedir_cierre(Cierre::Pestanas(v), el); }
            Orden::Desagrupar(g) => { for p in &mut self.pestanas { if p.grupo == Some(g) { p.grupo = None; } } self.ordenar(); self.guardar(); }
            Orden::Color(g, c) => { if let Some(g) = self.grupos.iter_mut().find(|x| x.id == g) { g.color = c; g.tono = None; } self.guardar(); }
            Orden::NuevaEnGrupo(g) => if let Some(i) = self.pestanas.iter().rposition(|p| p.grupo == Some(g)) {
                let c = self.cwd(self.pestanas[i].foco);
                if let Some(g) = self.grupos.iter_mut().find(|x| x.id == g) { g.plegado = false; }
                self.activa = i;
                self.nueva_pestana(c, None);
            },
            Orden::Buscar if self.panel().is_some_and(|p| p.charla.is_some()) => {}
            Orden::Buscar => { self.busca = Some(Busqueda { texto: String::new(), regex: None, hay: true, nuevo: false }); self.campo = Campo::Texto; }
            Orden::Inicio(id) | Orden::Final(id) => if let Some((t, _)) = viva(self) {
                let mut t = t.lock();
                if let Some((a, _, f)) = terminal::limites(&t, id) {
                    // La fila pedida queda arriba (inicio) o abajo (final) de la vista.
                    let off = if matches!(o, Orden::Inicio(_)) { -a.0 + 1 } else { t.screen_lines() as i32 - 2 - f.0 };
                    let off = off.clamp(0, t.history_size() as i32);
                    let d = off - t.grid().display_offset() as i32;
                    t.scroll_display(Scroll::Delta(d));
                }
            },
            Orden::Limpiar => {
                if let Some((t, c)) = viva(self) {
                    t.lock().grid_mut().clear_history();
                    if c.estado.lock().fase == Fase::Prompt { self.teclear(b"\x0c"); }
                }
            }
            Orden::Dividir(l) => self.dividir(Some(l)),
            Orden::Juntar(con, _) => self.agrupar_abajo(panel, Some(con)),
            Orden::Separar => self.agrupar_abajo(panel, None),
            Orden::JuntarMarcadas => self.agrupar_marcadas(true),
            Orden::SepararMarcadas => self.agrupar_marcadas(false),
            Orden::CerrarPanel => self.pedir_cierre(Cierre::Panel(panel), el),
            Orden::AbrirFuera(p) => abrir_fuera(&p.to_string_lossy()),
            Orden::Editar(p) => {
                let ed = std::env::var("EDITOR").ok().filter(|e| !e.is_empty()).unwrap_or_else(|| if cfg!(windows) { "notepad.exe" } else { "nano" }.into());
                self.abrir_programa(vec![ed, p.to_string_lossy().into_owned()]);
            }
            Orden::Insertar(v) => { let s = self.panel().map_or(crate::shell::preferida(), |x| x.shell); let t: String = v.iter().map(|p| format!("{} ", s.citar(&p.to_string_lossy()))).collect(); self.pegar_texto(&t) }
            Orden::IrASitio(id, s) => self.ir_a_sitio(id, s),
            Orden::Memoria(g) => self.gesto_memoria(g),
            Orden::TerminalEn(p) => self.nueva_pestana(p, None),
        }
        self.repintar();
    }
    fn abrir_programa(&mut self, v: Vec<String>) {
        // Hereda la carpeta de la terminal, para que el árbol de la izquierda no se mueva.
        let id = self.nuevo_panel(self.cwd(self.foco()), None, Some(v));
        self.insertar_pestana(id);
    }
    /// Abre un archivo en el visor. Como en VS Code, un clic reutiliza la pestaña de vista previa.
    pub fn ver_archivo(&mut self, p: PathBuf, commit: Option<String>, fijo: bool) {
        // El segundo clic de un doble clic no lo abre otra vez.
        if commit.is_none() && crate::visor::es_externo(&p) && p.is_file() { if !fijo { abrir_fuera(&p.to_string_lossy()); } return; }
        let ya = self.paneles.iter().find(|(_, x)| x.vista.as_ref().is_some_and(|v| v.ruta == p && v.commit == commit)).map(|(i, _)| *i);
        if let Some(id) = ya {
            if fijo { if let Some(v) = self.paneles.get_mut(&id).and_then(|p| p.vista.as_mut()) { v.previa = false; } }
            self.ir_a(id);
            return;
        }
        let v = Vista::nueva(p, commit, !fijo);
        let nombre = v.nombre();
        let previa = self.paneles.iter().find(|(_, x)| x.vista.as_ref().is_some_and(|w| w.previa && w.commit.is_some() == v.commit.is_some())).map(|(i, _)| *i);
        let cwd = self.cwd(self.foco());
        let id = previa.unwrap_or_else(|| self.nuevo_panel(cwd.clone(), None, None));
        if let Some(q) = self.paneles.get_mut(&id) { q.vista = Some(Box::new(v)); q.nombre = nombre; q.cwd = cwd; }
        if previa.is_some() { self.ir_a(id); self.guardar(); } else { self.insertar_pestana(id); }
    }
    fn boton_vista(&mut self, id: u32, b: Boton, el: &ActiveEventLoop) {
        let Some(v) = self.paneles.get_mut(&id).and_then(|p| p.vista.as_mut()) else { return };
        let r = v.ruta.clone();
        match b {
            Boton::Editar => self.ejecutar(Orden::Editar(r), id, el),
            Boton::Ver(sha) => { let (x, y) = self.raton; let z = self.g.as_ref().and_then(|g| g.zonas.iter().rev().find(|z| dentro(z.0, x, y)).map(|z| z.0)).unwrap_or((x as i32, y as i32, 1, 1)); self.asoma = self.asoma.take().filter(|a| a.zona.2 > 0); self.asomar(r, sha, z, true); return; }
            Boton::Abrir(r) => self.ver_archivo(r, None, false),
            Boton::Enlace(u) => self.enlace_lector(id, &u),
            Boton::CopiarCodigo(n) => if let Some(t) = v.lector.codigo(n) { self.copiar(t); },
            Boton::Color(c) => self.menu_color(id, c),
            Boton::Lado => self.menu_lado(id),
            Boton::CopiarPng => self.exportar(r, Some(id), crate::dibujo::Formato::Png, true),
            Boton::Sacar(f) => self.exportar(r, Some(id), f, false),
            b => v.boton(&b),
        }
        self.repintar();
    }
    pub fn retomar(&mut self, id: &str) {
        // Si ya está abierta aquí, se va a esa pestaña.
        if let Some(p) = self.paneles.iter().find(|(_, p)| p.agente.as_ref().is_some_and(|v| v.sesion.as_deref() == Some(id)) || (p.viva.is_none() && p.sesion.as_ref().is_some_and(|s| s.1 == id))).map(|(i, _)| *i) { self.ir_a(p); return; }
        let Some(s) = self.indice.sesiones.iter().find(|s| s.id == id).cloned() else { return };
        if s.chat { return self.abrir_charla(self.foco(), id); }
        if let Some(o) = orden_retomar(s.agente, &s.id) { self.nueva_pestana(s.cwd, Some(o)); }
    }
    pub fn ir_a(&mut self, id: u32) {
        if let Some(i) = self.pestanas.iter().position(|p| p.todas().contains(&id)) {
            self.pestanas[i].enfocar(id);
            self.activar(i);
        }
    }

    fn accion(&mut self, a: Accion, el: &ActiveEventLoop) {
        let w = self.win.as_ref().map(|w| w.v.clone());
        self.fin_renombre(true);
        if !matches!(a, Accion::Buscador) && self.campo == Campo::Barra || !matches!(a, Accion::BuscaAjustes) && self.campo == Campo::Ajustes { self.campo = Campo::Ninguno; }
        if !matches!(a, Accion::Pulir(_)) { self.pulir.soltar_campo(); }
        match a {
            Accion::Nada | Accion::Panel(_) | Accion::Rueda(..) => {}
            Accion::Mover => if let Some(w) = w {
                if self.clics.2 == 2 { w.set_maximized(!w.is_maximized()); } else { let _ = w.drag_window(); }
            },
            Accion::Minimizar => if let Some(w) = w { w.set_minimized(true) },
            Accion::Maximizar => if let Some(w) = w { w.set_maximized(!w.is_maximized()) },
            Accion::Salir => self.pedir_cierre(Cierre::Todo, el),
            Accion::Pestana(i) => {
                let f = self.pestanas[i].foco;
                let doble = self.toque.1 == f && self.toque.0.elapsed() < Duration::from_millis(400);
                self.toque = (Instant::now(), f);
                self.activar(i);
                if doble { self.renombra = Some((Renombre::Pestana(f), self.titulo_pestana(i))); } else { self.arrastre = Arrastre::Pestana(i); }
            }
            Accion::Grupo(g) => { if let Some(g) = self.grupos.iter_mut().find(|x| x.id == g) { g.plegado = !g.plegado; } self.guardar(); }
            Accion::CerrarPestana(i) => self.pedir_cierre(Cierre::Pestanas(vec![self.pestanas[i].foco]), el),
            Accion::NuevaPestana if self.cfg.empezar == "chat" => self.nuevo_chat(),
            Accion::NuevaPestana => { let c = self.carpeta_nueva(); self.nueva_pestana(c, None) }
            Accion::Charla(id, b) => self.boton_charla(id, b),
            // En Ajustes no hay barra que mostrar.
            Accion::AlternarBarra if self.en_ajustes() => {}
            Accion::AlternarBarra => { self.barra = !self.barra; self.guardar(); }
            Accion::Modo(arch) => {
                self.modo_archivos = arch; self.desliza = 0.0; self.buscador.clear(); self.historial = false; self.barra = true;
                if arch { self.situar_arbol(true); }
            }
            Accion::AnchoBarra => self.arrastre = Arrastre::Barra,
            Accion::NuevaSesion(a) => { let c = self.cwd(self.foco()); let o = self.orden_nueva(a, &c); self.nueva_pestana(c, Some(o)) }
            Accion::Buscador => self.campo = Campo::Barra,
            Accion::IrPanel(id) => self.ir_a(id),
            Accion::Subs(id) => if self.subs_ver.remove(&id).is_none() { self.subs_ver.insert(id, false); },
            Accion::MasSubs(id) => { self.subs_ver.insert(id, true); }
            Accion::VerSub(id, s) => self.abrir_sub(id, &s),
            Accion::Seccion(k) => { if let Some(i) = self.plegadas.iter().position(|x| *x == k) { self.plegadas.remove(i); } else { self.plegadas.push(k); } self.guardar(); }
            Accion::Retomar(id) => self.retomar(&id),
            Accion::Historial => { self.historial = !self.historial; self.desliza = 0.0; if self.historial { self.mirar_externos(); self.indexar(); } }
            Accion::Limites => { self.abrir_propia(Propia::Limites); self.mirar_consumo(false); if self.consumo.gastado.is_empty() { self.indexar(); } }
            Accion::Uso => { if self.abrir_propia(Propia::Uso) { self.indexar(); self.resumir(30, None); } }
            Accion::MirarConsumo => self.mirar_consumo(true),
            Accion::RangoUso(d) => { let f = self.uso.as_ref().and_then(|u| u.filtro); self.resumir(d, f) }
            Accion::FiltroUso(f) => { let d = self.uso.as_ref().map(|u| u.dias).unwrap_or(30); self.resumir(d, f) }
            Accion::Abajo => self.alternar_abajo(),
            Accion::AbajoNueva => self.nueva_abajo(),
            Accion::AbajoIr(id) => {
                let varias = self.mods.control_key();
                if let Some(a) = self.pestanas.get_mut(self.activa).and_then(|p| p.abajo.as_mut()) { if varias { a.marcar(id); } else { a.marcadas.clear(); } }
                if varias { self.repintar(); } else { self.ir_a(id); }
            }
            Accion::AbajoCerrar(id) => self.pedir_cierre(Cierre::Panel(id), el),
            Accion::Ampliar => self.ampliar(),
            Accion::BordeAbajo => self.arrastre = Arrastre::Abajo,
            Accion::Completar(i) => self.aplicar(i, false),
            Accion::Carpetas(id) => self.abrir_selector(id, false),
            Accion::Ramas(id) => self.abrir_selector(id, true),
            Accion::ElegirFila(i) => self.elegir_fila(i),
            Accion::Dictado(q) => self.tocar_dictado(q),
            Accion::Pulir(q) => self.tocar_pulir(q),
            Accion::Dividir(l) => { let f = self.foco(); self.ejecutar(Orden::Dividir(l), f, el) }
            Accion::VerCambios => {
                let r = self.repo.0.join(crate::visor::CAMBIOS);
                self.ver_archivo(r, Some(crate::visor::CAMBIOS.into()), true);
                let f = self.foco();
                if let Some(v) = self.paneles.get_mut(&f).and_then(|p| p.vista.as_mut()) { v.recargar(); }
                self.mirar_repo(self.repo.0.clone());
            }
            Accion::MenuNueva => { let (x, y) = self.raton; self.menu_nueva(x - 10.0, y + 14.0) }
            Accion::Detalles => self.detalles(),
            Accion::Lupa(t) => self.tocar_lupa(t),
            Accion::GuardarCierre => self.guardar_y_cerrar(el),
            Accion::Editor(q) => self.tocar_editor(q),
            Accion::Baul(q) => self.tocar_baul(q),
            Accion::Puertos => { self.puertos.abierto = !self.puertos.abierto; if self.puertos.abierto { self.mirar_puertos(); } }
            Accion::OtrosPuertos => self.puertos.otros = !self.puertos.otros,
            Accion::Puerto(p, n, b) => self.boton_puerto(p, n, b),
            Accion::ResponderCierre(si) => self.responder_cierre(si, el),
            Accion::VerProceso(p) => { self.confirma = None; self.ir_a(p); }
            Accion::Campana => self.notas.abierta = !self.notas.abierta,
            Accion::IrNota(n) => {
                self.notas.abierta = false;
                if let Some(p) = self.notas.v.iter_mut().find(|x| x.id == n).map(|x| { x.leida = true; x.panel }) { if p == avisos::CONFIG { self.accion(Accion::VerAjustes, el); } else if p != avisos::ARCHIVOS { self.ir_a(p); } }
                self.notas.quitar_tarjeta(n);
            }
            Accion::CerrarNota(n) => self.notas.quitar_tarjeta(n),
            Accion::LimpiarNotas => { self.notas.v.clear(); self.notas.abierta = false; }
            Accion::Paleta => if self.paleta.is_some() { self.cerrar_paleta() } else {
                self.paleta = Some((String::new(), 0));
                self.campo = Campo::Paleta;
                if self.temas.is_empty() { self.temas = crate::tema::todos(); }
                self.cargar_proyectos();
            },
            Accion::Elegir(i) => self.elegir(i, el),
            Accion::AlFinal(id) => if let Some(t) = self.paneles.get(&id).and_then(|p| p.viva.as_ref()) { t.term.lock().scroll_display(Scroll::Bottom); },
            Accion::IrInicio(id, b) => self.ejecutar(Orden::Inicio(b), id, el),
            Accion::VerAjustes => {
                self.temas = crate::tema::todos();
                self.abrir_propia(Propia::Ajustes);
            }
            Accion::Ajustes(p) => self.ir_a_seccion(p),
            Accion::Bienvenida(t) => self.tocar_bienvenida(t),
            Accion::Modelos(k) => self.filtrar_modelos(k),
            Accion::VerFondo(j) => self.ver_fondo(&j),
            Accion::VerMemoria => self.abrir_memoria(),
            Accion::Conectar(q) => self.tocar_conectar(q),
            Accion::Memoria(crate::memoria::vista::Toque::Ajustes) => { self.accion(Accion::VerAjustes, el); self.ir_a_seccion(4); }
            Accion::Memoria(q) => self.tocar_memoria(q),
            Accion::BuscaAjustes => self.campo = Campo::Ajustes,
            Accion::Tema(i) => self.elegir_tema(i),
            Accion::Opcion(k, i) => self.mover_opcion(k, i),
            Accion::Riel(..) | Accion::Rodar(_) => {}
            Accion::Fondo(v) => { self.mural.error = None; self.poner_opcion("fondo", &v); }
            Accion::ElegirFoto => self.elegir_foto(),
            Accion::AbrirOpcion(k) => self.desplegar(k),
            Accion::ValorOpcion(k, v) => self.poner_opcion(k, &v),
            Accion::RestablecerOpcion(k) => { let v = config::fabrica().escrito(k); self.poner_opcion(k, v.trim_matches('"')); }
            Accion::CambiarAtajo(i) => self.grabando = if self.grabando == Some(i) { None } else { Some(i) },
            Accion::RestablecerAtajo(i) => { self.grabando = None; self.poner_atajo(i, TODOS[i].3.into()); }
            Accion::AbrirConfig => { config::completar(); self.ejecutar(Orden::Editar(config::ruta()), 0, el); }
            Accion::Divisor(d) => self.arrastre = Arrastre::Divisor(d),
            Accion::CopiarSalida(p, b) => self.ejecutar(Orden::CopiarSalida(b), p, el),
            Accion::Arbol(p, dir) => if dir { self.arbol.alternar(&p) } else { let fijo = self.clics.2 == 2; self.ver_archivo(p, None, fijo) },
            Accion::Vista(id, b) => self.boton_vista(id, b, el),
            Accion::Menu(o) => { let p = self.menu.take().map(|m| m.panel).unwrap_or(0); self.ejecutar(o, p, el) }
            Accion::BuscarOtro(d) => self.buscar(d),
            Accion::CerrarBusqueda => { self.busca = None; self.campo = Campo::Ninguno; }
        }
        self.repintar();
    }

    /// Salta a la siguiente coincidencia (`atras` = hacia arriba).
    fn buscar(&mut self, atras: bool) {
        let f = self.foco();
        let Some(b) = &mut self.busca else { return };
        if let Some(v) = self.paneles.get_mut(&f).and_then(|p| p.vista.as_mut()) { b.hay = v.buscar(&b.texto, atras && !b.nuevo, b.nuevo); b.nuevo = false; return; }
        let Some(t) = self.paneles.get(&f).and_then(|p| p.viva.as_ref()) else { return };
        let mut t = t.term.lock();
        let Some(re) = &mut b.regex else { t.selection = None; b.hay = true; return };
        let sel = t.selection.as_ref().and_then(|s| s.to_range(&t));
        let (dir, lado) = if atras { (Direction::Left, Side::Left) } else { (Direction::Right, Side::Right) };
        let origen = match (sel, atras) {
            (Some(s), true) if s.start > Point::new(t.topmost_line(), Column(0)) => if s.start.column.0 > 0 { Point::new(s.start.line, s.start.column - 1) } else { Point::new(s.start.line - 1i32, t.last_column()) },
            (Some(s), false) if s.end < Point::new(t.bottommost_line(), t.last_column()) => terminal::siguiente(&t, s.end),
            _ => if atras { Point::new(t.bottommost_line(), t.last_column()) } else { Point::new(t.topmost_line(), Column(0)) },
        };
        let m = t.search_next(re, origen, dir, lado, None);
        b.hay = m.is_some();
        if let Some(m) = m {
            let mut s = Selection::new(SelectionType::Simple, *m.start(), Side::Left);
            s.update(*m.end(), Side::Right);
            t.selection = Some(s);
            t.scroll_to_point(*m.start());
        } else { t.selection = None; }
    }

    // ── Teclado ───────────────────────────────────────────────────────────────
    fn tecla(&mut self, k: &Key, base: &Key, texto: Option<&str>, el: &ActiveEventLoop) {
        let m = self.mods;
        let (ct, sh, al) = (m.control_key(), m.shift_key(), m.alt_key());
        if matches!(k, Key::Named(NamedKey::Control | NamedKey::Shift | NamedKey::Alt | NamedKey::AltGraph | NamedKey::Super | NamedKey::CapsLock)) { return; }
        let esc = *k == Key::Named(NamedKey::Escape);
        if self.baul.visible && self.confirma.is_none() { self.teclear_baul(k, texto, ct); return; }
        if self.editor.is_some() { self.teclear_editor(k, texto, ct); return; }
        // Con la pregunta de cierre en pantalla, el teclado es solo para ella.
        if self.confirma.is_some() { if esc { self.responder_cierre(false, el); } else if *k == Key::Named(NamedKey::Enter) { if self.hay_sucios() { self.guardar_y_cerrar(el) } else { self.responder_cierre(true, el) } } return; }
        if self.bienvenida.is_some() { self.teclear_bienvenida(k); return; }
        if self.teclear_pulir(k, texto, (ct, sh, al)) { return; }
        if esc && self.dictado.a_la_vista() { self.tocar_dictado(crate::dictado::Toca::Cancelar); return; }
        if esc && self.puertos.abierto { self.puertos.abierto = false; self.repintar(); return; }
        if self.eligiendo() && !esc { self.teclear_modelos(k, texto, ct || al); return; }
        if self.menu.is_some() { self.menu = None; self.repintar(); if esc { return; } }
        if self.teclear_selector(k, texto, ct || al) { return; }
        if self.paleta.is_none() && self.renombra.is_none() && self.campo == Campo::Ninguno && self.teclear_lupa(k, ct, al) { return; }
        let c = match base { Key::Character(s) => s.to_lowercase(), _ => String::new() };
        let panel = self.foco();
        let combo = atajos::combo(k, base, m);
        if let Some(i) = self.grabando {
            // Ajustes está esperando la nueva combinación. Suprimir la deja sin atajo.
            if combo == "delete" { self.poner_atajo(i, String::new()); }
            else if !esc && (ct || al || m.super_key() || combo.len() > 1 && combo.starts_with('f')) { self.poner_atajo(i, combo); }
            else if !esc { return; }
            self.grabando = None;
            self.repintar();
            return;
        }
        // «Ctrl++» se escribe con Mayús en muchos teclados: se acepta igual.
        let at = self.cfg.atajos.de(&combo).or_else(|| match k { Key::Character(s) if ct && !al => self.cfg.atajos.de(&format!("ctrl+{s}")), _ => None });
        if let Some(a) = at.filter(|a| self.aplica(*a)) { self.atajo(a, panel, el); return; }
        if ct && !al && !sh {
            let n = self.pestanas.len();
            match k {
                Key::Named(NamedKey::PageUp) => { self.activar((self.activa + n - 1) % n); return; }
                Key::Named(NamedKey::PageDown) => { self.activar((self.activa + 1) % n); return; }
                _ => {}
            }
            if let Some(i) = c.parse::<usize>().ok().filter(|i| (1..=9).contains(i)) { self.activar(i - 1); return; }
        }
        if ct && al && !sh {
            let d = match k { Key::Named(NamedKey::ArrowLeft) => Some(Hacia::Izquierda), Key::Named(NamedKey::ArrowRight) => Some(Hacia::Derecha), Key::Named(NamedKey::ArrowUp) => Some(Hacia::Arriba), Key::Named(NamedKey::ArrowDown) => Some(Hacia::Abajo), _ => None };
            if let Some(d) = d.filter(|d| self.aplica(Atajo::Ir(*d))) { self.mover_foco(d); return; }
        }
        // Campos de texto propios
        if let Some((q, t)) = &mut self.renombra {
            match k {
                // Para cambiar también la extensión.
                Key::Named(NamedKey::ArrowRight | NamedKey::End) => if let Renombre::Archivo(_, e) = q { t.push_str(&std::mem::take(e)); },
                Key::Named(NamedKey::Escape) => self.fin_renombre(false),
                Key::Named(NamedKey::Enter | NamedKey::Tab) => self.fin_renombre(true),
                Key::Named(NamedKey::Backspace) => { if ct { t.clear() } else { t.pop(); } }
                _ => if let Some(x) = texto.filter(|x| !ct && !al && !x.chars().any(|c| c.is_control())) { t.push_str(x); }
            }
            self.repintar();
            return;
        }
        if let Some((q, i)) = &mut self.paleta {
            match k {
                Key::Named(NamedKey::Escape) => self.cerrar_paleta(),
                Key::Named(NamedKey::ArrowDown) => *i += 1,
                Key::Named(NamedKey::ArrowUp) => *i = i.saturating_sub(1),
                Key::Named(NamedKey::Enter) => { let i = *i; self.elegir(i, el); }
                Key::Named(NamedKey::Backspace) => { if ct { q.clear() } else { q.pop(); } *i = 0; }
                _ => if let Some(t) = texto.filter(|t| !ct && !al && !t.chars().any(|c| c.is_control())) { q.push_str(t); *i = 0; }
            }
            let n = self.entradas().len();
            if let Some((_, i)) = &mut self.paleta { *i = (*i).min(n.saturating_sub(1)); }
            self.repintar();
            return;
        }
        if self.campo == Campo::Ninguno && self.teclear_memoria(k, texto, (ct, sh, al)) { return; }
        // En Ajustes, escribir busca.
        if self.campo == Campo::Ninguno && !ct && !al && self.panel().is_some_and(|p| p.propia == Some(Propia::Ajustes)) && texto.is_some_and(|t| !t.trim().is_empty() && !t.chars().any(|c| c.is_control())) { self.campo = Campo::Ajustes; }
        if self.campo != Campo::Ninguno {
            if esc && self.campo == Campo::Ajustes { self.hoja.busca.clear(); self.hoja.desliza = 0.0; self.campo = Campo::Ninguno; self.repintar(); return; }
            if esc { if self.campo == Campo::Texto { self.busca = None; } else { self.buscador.clear(); } self.campo = Campo::Ninguno; self.repintar(); return; }
            let enter = *k == Key::Named(NamedKey::Enter);
            if self.campo == Campo::Texto && enter { self.buscar(!sh); self.repintar(); return; }
            if self.campo == Campo::Barra && enter {
                if self.historial { if let Some(s) = self.historial_visible().first().map(|s| s.id.clone()) { self.retomar(&s); } }
                return;
            }
            let v = match self.campo { Campo::Barra => &mut self.buscador, Campo::Ajustes => &mut self.hoja.busca, _ => &mut self.busca.as_mut().unwrap().texto };
            if *k == Key::Named(NamedKey::Backspace) { if ct { v.clear() } else { v.pop(); } }
            else if let Some(t) = texto.filter(|t| !ct && !al && !t.chars().any(|c| c.is_control())) { v.push_str(t); }
            if self.campo == Campo::Texto {
                let b = self.busca.as_mut().unwrap();
                b.nuevo = true;
                let e: String = b.texto.chars().flat_map(|c| if c.is_alphanumeric() || c == ' ' || !c.is_ascii() { vec![c] } else { vec!['\\', c] }).collect();
                b.regex = if e.is_empty() { None } else { RegexSearch::new(&format!("(?i){e}")).ok() };
                if let Some(t) = self.panel().and_then(|p| p.viva.as_ref()) { t.term.lock().selection = None; }
                self.buscar(true);
            } else if self.campo == Campo::Ajustes { self.hoja.desliza = 0.0; } else { self.desliza = 0.0; }
            self.repintar();
            return;
        }
        let Some(p) = self.paneles.get(&panel) else { return };
        if self.asoma.take().is_some() { self.repintar(); if esc { return; } }
        if esc && self.notas.abierta { self.notas.abierta = false; self.repintar(); return; }
        if esc && p.bloque.is_some() { self.paneles.get_mut(&panel).unwrap().bloque = None; self.repintar(); return; }
        if p.charla.is_some() { self.tecla_charla(panel, k, texto, m); return; }
        if p.vista.is_some() {
            if ct && c == "c" { if p.vista.as_ref().is_some_and(|v| v.es_imagen()) { let r = p.vista.as_ref().unwrap().ruta.clone(); self.ejecutar(Orden::CopiarArchivo(vec![r]), panel, el); } else { self.copiar_seleccion(); } return; }
            if ct && c == "f" { self.ejecutar(Orden::Buscar, panel, el); return; }
            let Some(v) = self.paneles.get_mut(&panel).and_then(|p| p.vista.as_mut()) else { return };
            if v.ed.is_some() {
                match c.as_str() {
                    "s" if ct => { v.guardar(); self.mirar_git(); self.repintar(); return; }
                    "x" if ct => { let s = v.seleccion(); v.cortar(); v.tintar(panel, &self.proxy); if let Some(s) = s { self.copiar(s); } self.repintar(); return; }
                    "v" if ct => { self.pegar(false); return; }
                    _ => {}
                }
                if v.escribir(k, texto, ct, sh, al) { v.tintar(panel, &self.proxy); self.repintar(); }
            } else if v.tecla(k, ct) { self.repintar(); }
            return;
        }
        if let Some(q) = &mut self.completa {
            let n = q.ops.len();
            match k {
                Key::Named(NamedKey::Enter) if q.historia && m.is_empty() => { let i = q.sel; self.aplicar(i, true); self.repintar(); return; }
                Key::Named(NamedKey::ArrowRight | NamedKey::End) if q.historia && m.is_empty() => { let i = q.sel; self.aplicar(i, false); self.repintar(); return; }
                Key::Named(NamedKey::ArrowUp) if q.historia => { q.elegir(q.sel.saturating_sub(1)); self.repintar(); return; }
                // Bajar de lo más reciente vuelve al prompt.
                Key::Named(NamedKey::ArrowDown) if q.historia => { if q.sel + 1 < n { q.elegir(q.sel + 1); } else { self.completa = None; } self.repintar(); return; }
                Key::Named(NamedKey::PageUp) if q.historia => { q.elegir(q.sel.saturating_sub(10)); self.repintar(); return; }
                Key::Named(NamedKey::PageDown) if q.historia => { q.elegir(q.sel + 10); self.repintar(); return; }
                Key::Named(NamedKey::ArrowDown) => { q.elegir((q.sel + 1) % n); self.repintar(); return; }
                Key::Named(NamedKey::ArrowUp) => { q.elegir((q.sel + n - 1) % n); self.repintar(); return; }
                Key::Named(NamedKey::Tab) if sh => { q.elegir((q.sel + n - 1) % n); self.repintar(); return; }
                Key::Named(NamedKey::Tab | NamedKey::Enter) => { let i = q.sel; self.aplicar(i, false); self.repintar(); return; }
                Key::Named(NamedKey::Escape) => { self.completa = None; self.repintar(); return; }
                Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowRight | NamedKey::Home | NamedKey::End) => self.completa = None,
                _ if ct || al => self.completa = None,
                _ => {}
            }
        } else if *k == Key::Named(NamedKey::Tab) && m.is_empty() && self.tabular(false) { return; }
        else if *k == Key::Named(NamedKey::ArrowUp) && m.is_empty() && self.cfg.menu_flecha && self.recordar() { return; }
        else if *k == Key::Named(NamedKey::Space) && ct && !sh && !al && self.tabular(true) { return; }
        let Some(p) = self.paneles.get(&panel) else { return };
        let Some(t) = &p.viva else { return };
        let agente = p.agente.is_some();
        let (modo, sug, fase) = {
            let g = t.term.lock();
            let e = t.comun.estado.lock();
            let acepta = m.is_empty() && matches!(k, Key::Named(NamedKey::ArrowRight | NamedKey::End));
            (*g.mode(), if acepta { Self::entrada(&g, &e).and_then(|s| self.sugerencia(&s, &e)) } else { None }, e.fase)
        };
        if let Some(s) = sug { self.teclear(s.as_bytes()); return; }
        if sh && !ct && !al && !modo.contains(TermMode::ALT_SCREEN) {
            let s = match k { Key::Named(NamedKey::PageUp) => Some(Scroll::PageUp), Key::Named(NamedKey::PageDown) => Some(Scroll::PageDown), Key::Named(NamedKey::Home) => Some(Scroll::Top), Key::Named(NamedKey::End) => Some(Scroll::Bottom), _ => None };
            if let Some(s) = s { t.term.lock().scroll_display(s); self.repintar(); return; }
            if *k == Key::Named(NamedKey::Insert) { self.pegar(true); return; }
        }
        // Ctrl+V pega en la shell y en los agentes; si solo hay una imagen, el agente la recoge él mismo.
        if ct && !sh && !al && c == "v" && (fase == Fase::Prompt || agente) {
            let txt = self.portapapeles.as_mut().and_then(|c| c.get_contents().ok()).filter(|t| !t.is_empty());
            match txt { Some(t) => self.pegar_texto(&t), None => self.teclear(&[0x16]) }
            return;
        }
        if let Some(b) = crate::teclas::codificar(k, base, texto, m, modo, agente) { self.teclear(&b); }
    }

    fn poner_atajo(&mut self, i: usize, combo: String) {
        config::guardar_clave(&format!("atajo.{}", TODOS[i].1), &format!("\"{combo}\""));
        self.cfg.atajos.0[i] = combo;
    }
    fn atajo(&mut self, a: Atajo, panel: u32, el: &ActiveEventLoop) {
        let n = self.pestanas.len();
        let bloque = self.panel().and_then(|p| p.bloque);
        match a {
            Atajo::Agrupar => self.ejecutar(Orden::CrearGrupo(self.activa), panel, el),
            Atajo::PorCarpeta => self.por_carpeta(),
            Atajo::Espacios => { if self.paleta.is_none() { self.accion(Accion::Paleta, el); } self.paleta = Some(("espacio ".into(), 0)); }
            Atajo::Abajo => self.alternar_abajo(),
            Atajo::Paleta => self.accion(Accion::Paleta, el),
            Atajo::NuevaPestana => self.accion(Accion::NuevaPestana, el),
            Atajo::Reabrir => self.reabrir(),
            Atajo::NuevaSesion => self.accion(Accion::NuevaSesion(agentes::CLAUDE), el),
            Atajo::CerrarPanel => self.ejecutar(Orden::CerrarPanel, panel, el),
            Atajo::Siguiente => self.activar((self.activa + 1) % n),
            Atajo::Anterior => self.activar((self.activa + n - 1) % n),
            Atajo::Dividir => self.dividir(None),
            Atajo::Ampliar => self.ampliar(),
            Atajo::Ir(d) => self.mover_foco(d),
            Atajo::Borde(d) => self.mover_borde(d),
            Atajo::DividirLado => self.ejecutar(Orden::Dividir(true), panel, el),
            Atajo::DividirAbajo => self.ejecutar(Orden::Dividir(false), panel, el),
            Atajo::Copiar => self.copiar_seleccion(),
            Atajo::CopiarSalida => {
                let b = bloque.or_else(|| self.panel()?.viva.as_ref()?.comun.estado.lock().bloques.back().map(|b| b.id));
                if let Some(b) = b { self.ejecutar(Orden::CopiarSalida(b), panel, el); }
            }
            Atajo::Pegar => self.pegar(false),
            Atajo::Buscar => self.ejecutar(Orden::Buscar, panel, el),
            Atajo::Limpiar => self.ejecutar(Orden::Limpiar, panel, el),
            Atajo::BloqueArriba => self.saltar_bloque(true, bloque),
            Atajo::BloqueAbajo => self.saltar_bloque(false, bloque),
            Atajo::Barra => self.accion(Accion::AlternarBarra, el),
            Atajo::Archivos => self.accion(Accion::Modo(!self.modo_archivos), el),
            Atajo::Historial => { self.barra = true; self.modo_archivos = false; self.accion(Accion::Historial, el) }
            Atajo::Uso => self.accion(Accion::Uso, el),
            Atajo::Memoria => self.abrir_memoria(),
            Atajo::Dictar => self.tocar_dictado(crate::dictado::Toca::Alternar),
            Atajo::Baul => self.ver_baul(),
            Atajo::Ajustes => self.accion(Accion::VerAjustes, el),
            Atajo::Mas => self.acercar(1),
            Atajo::Menos => self.acercar(-1),
            Atajo::TamanoNormal => self.acercar(0),
            Atajo::Completa => if let Some(w) = &self.win { w.v.set_fullscreen(if w.v.fullscreen().is_some() { None } else { Some(Fullscreen::Borderless(None)) }) },
        }
    }

    fn saltar_bloque(&mut self, arriba: bool, actual: Option<u32>) {
        let f = self.foco();
        let Some(t) = self.paneles.get(&f).and_then(|p| p.viva.as_ref()) else { return };
        let ids: Vec<u32> = t.comun.estado.lock().bloques.iter().map(|b| b.id).collect();
        let i = actual.and_then(|a| ids.iter().position(|&x| x == a));
        let n = match (i, arriba) { (None, true) => ids.len().checked_sub(1), (Some(i), true) => i.checked_sub(1).or(Some(0)), (Some(i), false) => Some(i + 1).filter(|&i| i < ids.len()), _ => None };
        let b = n.map(|n| ids[n]);
        if let Some(id) = b {
            let mut g = t.term.lock();
            if let Some((a, _, _)) = terminal::limites(&g, id) {
                let off = g.grid().display_offset() as i32;
                let v = a.0 + off;
                if v < 1 { g.scroll_display(Scroll::Delta(1 - v)); } else if v >= g.screen_lines() as i32 - 2 { let d = g.screen_lines() as i32 / 2 - v; g.scroll_display(Scroll::Delta(d)); }
            }
        }
        self.paneles.get_mut(&f).unwrap().bloque = b;
        self.repintar();
    }

    // ── Ratón ─────────────────────────────────────────────────────────────────
    /// Celda bajo el ratón: punto de la rejilla, mitad de la celda y posición en pantalla.
    fn punto(&self, id: u32, x: f32, y: f32) -> Option<(Point, Side, usize, usize)> {
        let g = self.g.as_ref()?;
        let p = self.paneles.get(&id)?;
        let t = p.viva.as_ref()?.term.lock();
        let (px, py) = (x - (p.zona.0 + g.pad.0) as f32, y - (p.zona.1 + g.pad.1) as f32);
        let col = (px / g.celda.0 as f32).max(0.0);
        let c = (col as usize).min(t.columns() - 1);
        let f = ((py / g.celda.1 as f32).max(0.0) as usize).min(t.screen_lines() - 1);
        let lado = if col - c as f32 > 0.5 { Side::Right } else { Side::Left };
        Some((Point::new(Line(f as i32 - t.grid().display_offset() as i32), Column(c)), lado, c, f))
    }
    fn informar_raton(&mut self, id: u32, boton: u8, pulsa: bool, mov: bool) -> bool {
        let Some((_, _, c, f)) = self.punto(id, self.raton.0, self.raton.1) else { return false };
        let Some(t) = self.paneles.get(&id).and_then(|p| p.viva.as_ref()) else { return false };
        let modo = *t.term.lock().mode();
        if !modo.intersects(TermMode::MOUSE_MODE) || self.mods.shift_key() { return false; }
        let b = boton + if mov { 32 } else { 0 } + if self.mods.alt_key() { 8 } else { 0 } + if self.mods.control_key() { 16 } else { 0 };
        if modo.contains(TermMode::SGR_MOUSE) { t.escribir(format!("\x1b[<{b};{};{}{}", c + 1, f + 1, if pulsa { 'M' } else { 'm' }).as_bytes()); }
        else if c < 222 && f < 222 { let b = if pulsa { b } else { 3 }; t.escribir(&[0x1b, b'[', b'M', 32 + b, 33 + c as u8, 33 + f as u8]); }
        true
    }

    fn mover(&mut self, x: f32, y: f32) {
        let antes = self.raton;
        self.raton = (x, y);
        if (antes.0 - x).abs() + (antes.1 - y).abs() > 2.0 { self.movio = true; }
        let s = self.g.as_ref().map(|g| g.s).unwrap_or(1.0);
        match self.arrastre.clone() {
            Arrastre::Seleccion(id) => {
                let z = self.paneles.get(&id).map(|p| p.zona).unwrap_or_default();
                if let (Some((p, l, _, _)), Some(t)) = (self.punto(id, x, y), self.paneles.get(&id).and_then(|p| p.viva.as_ref())) {
                    let mut t = t.term.lock();
                    if y < z.1 as f32 { t.scroll_display(Scroll::Delta(1)); } else if y > (z.1 + z.3) as f32 { t.scroll_display(Scroll::Delta(-1)); }
                    if let Some(sel) = &mut t.selection { sel.update(p, l); }
                }
                self.repintar();
                return;
            }
            Arrastre::Raton(id, b) => {
                let q = |s: &Self, p: (f32, f32)| s.punto(id, p.0, p.1).map(|x| (x.2, x.3));
                if q(self, antes) != q(self, (x, y)) && self.modo(id).intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION) { self.informar_raton(id, b, true, true); }
                return;
            }
            Arrastre::Charla(id, campo) => { self.arrastrar_charla(id, campo, x, y); self.repintar(); return; }
            Arrastre::Rueda(z, luz) => { self.girar_rueda(z, luz); return; }
            Arrastre::Riel(k, rx, rw) => { self.mover_riel(k, rx, rw); return; }
            Arrastre::Memoria => { self.mover_mapa(); return; }
            Arrastre::Nota => { self.arrastrar_nota(); return; }
            Arrastre::Fila(q) => { if (self.clics.1.0 - x).abs() + (self.clics.1.1 - y).abs() > 6.0 * s { self.arrastrar_fila(&q); } return; }
            Arrastre::Divisor(d) => {
                if let Some(v) = self.reparto().divs.into_iter().find(|v| v.id == d) {
                    let r = v.de;
                    self.pestanas[self.activa].mover(d, if v.lado { (x - r.0 as f32) / r.2 as f32 } else { (y - r.1 as f32) / r.3 as f32 });
                }
                self.repintar();
                return;
            }
            Arrastre::Abajo => {
                let z = self.g.as_ref().map(|g| g.contenido).unwrap_or_default();
                if let Some(a) = &mut self.pestanas[self.activa].abajo { a.alto = (1.0 - (y - z.1 as f32) / z.3 as f32).clamp(0.12, 0.85); }
                self.repintar();
                return;
            }
            Arrastre::Carril(id) => { if let Some(v) = self.paneles.get_mut(&id).and_then(|p| p.vista.as_mut()) { v.tirar(y); } self.repintar(); return; }
            Arrastre::Rodar(id, de) => { self.rodar(id, y - de); return; }
            Arrastre::Jalar(..) => { self.repintar(); return; }
            Arrastre::Vista(id) => {
                if id == crate::lupa::LUPA { if let Some(q) = &mut self.lupa { q.v.arrastrar(x, y, x - antes.0, y - antes.1); } }
                else if let Some(v) = self.paneles.get_mut(&id).and_then(|p| p.vista.as_mut()) { v.arrastrar(x, y, x - antes.0, y - antes.1); }
                self.repintar();
                return;
            }
            Arrastre::Archivo(p, de) => {
                if (self.clics.1.0 - x).abs() + (self.clics.1.1 - y).abs() > 7.0 * s && self.sacar(if de.is_some() { crate::gestor::sin_repetir(self.arbol.elegidos(&p)) } else { vec![p] }) { self.arrastre = Arrastre::Nada; self.repintar(); }
                return;
            }
            Arrastre::Barra => { self.cfg.ancho_barra = (x / s).clamp(170.0, 480.0); self.repintar(); return; }
            Arrastre::Pestana(i) => {
                if let Some(j) = self.zona_en(x, y).and_then(|(a, _)| match a { Accion::Pestana(j) if j != i => Some(j), _ => None }) {
                    if self.movio && j < self.pestanas.len() { let g = self.pestanas[j].grupo; let mut p = self.pestanas.remove(i); p.grupo = g; self.pestanas.insert(j, p); self.activa = j; self.arrastre = Arrastre::Pestana(j); self.repintar(); }
                }
                return;
            }
            Arrastre::Nada => {}
        }
        if let Some((Accion::Panel(id), _)) = self.zona_en(x, y) {
            if self.modo(id).contains(TermMode::MOUSE_MOTION) {
                let q = |s: &Self, p: (f32, f32)| s.punto(id, p.0, p.1).map(|x| (x.2, x.3));
                if q(self, antes) != q(self, (x, y)) { self.informar_raton(id, 3, true, true); }
            }
        }
        if self.cfg.foco_raton && self.menu.is_none() && self.paleta.is_none() && self.completa.is_none() && self.selector.is_none() && self.renombra.is_none() && self.campo == Campo::Ninguno {
            if let Some((Accion::Panel(id), _)) = self.zona_en(x, y) { if id != self.foco() && self.pestanas[self.activa].visibles().contains(&id) { self.pestanas[self.activa].enfocar(id); self.repintar(); } }
        }
        self.mirar_enlace();
        let palabra = self.mirar_palabra();
        // Solo se repinta si el ratón cambió de zona.
        let z = self.zona_en(x, y);
        let i = z.as_ref().map(|z| z.1).unwrap_or(usize::MAX);
        let r = z.as_ref().and_then(|z| Some((z.0.clone(), self.g.as_ref()?.zonas.get(z.1)?.0)));
        self.rondar(x, y, r);
        self.mirar_formas(antes, z.as_ref().map(|z| &z.0));
        if let Some(w) = &self.win {
            let cur = match (self.borde(x, y), z.as_ref().map(|z| &z.0)) {
                (Some(d), _) => d.into(),
                (_, Some(Accion::Panel(_))) if self.en_enlace.is_some() && self.mods.control_key() => CursorIcon::Pointer,
                (_, Some(Accion::Panel(_))) if palabra => CursorIcon::Pointer,
                (_, Some(Accion::Panel(id))) => if self.modo(*id).intersects(TermMode::MOUSE_MODE) && !self.mods.shift_key() { CursorIcon::Default } else { CursorIcon::Text },
                (_, Some(Accion::Buscador | Accion::BuscaAjustes)) => CursorIcon::Text,
                (_, Some(Accion::Memoria(crate::memoria::vista::Toque::Escribe(_)))) => CursorIcon::Text,
                (_, Some(Accion::Memoria(crate::memoria::vista::Toque::Fondo))) => CursorIcon::Default,
                (_, Some(Accion::AnchoBarra)) => CursorIcon::EwResize,
                (_, Some(Accion::Divisor(d))) => if self.g.as_ref().is_some_and(|g| g.divs.iter().any(|q| q.0 == *d && q.1)) { CursorIcon::EwResize } else { CursorIcon::NsResize },
                (_, Some(Accion::Lupa(crate::lupa::Toca::Foto))) => CursorIcon::Grab,
                (_, None | Some(Accion::Rodar(_) | Accion::Vista(_, Boton::Carril) | Accion::Mover | Accion::Nada | Accion::Lupa(crate::lupa::Toca::Fondo | crate::lupa::Toca::Barra) | Accion::Memoria(crate::memoria::vista::Toque::Mapa(None)))) => CursorIcon::Default,
                _ => CursorIcon::Pointer,
            };
            w.v.set_cursor(cur);
        }
        if i != self.sobre { self.sobre = i; self.repintar(); }
        else if matches!(z, Some((Accion::Panel(_), _))) && self.g.as_ref().is_some_and(|g| g.fila_bloque(y) != g.fila_bloque(antes.1)) { self.repintar(); }
    }
    pub fn rodando(&self, id: u32) -> bool { matches!(self.arrastre, Arrastre::Rodar(i, _) | Arrastre::Jalar(i, _) if i == id) }
    /// Cuánto se jaló la barra de ese programa.
    pub fn jalon(&self, id: u32) -> Option<f32> { match self.arrastre { Arrastre::Jalar(i, de) if i == id => Some(self.raton.1 - de), _ => None } }
    /// Mientras se sostiene la barra, manda pasos de rueda al ritmo que toque.
    fn jalar(&mut self) {
        const CADA: f32 = 0.03;
        let Some((_, resto)) = self.jala.take() else { return };
        let Arrastre::Jalar(id, de) = self.arrastre else { return };
        let (Some(z), Some(s)) = (self.paneles.get(&id).map(|p| p.zona), self.g.as_ref().map(|g| g.s)) else { return };
        // Si el programa se cerró mientras tanto, no hay a quién mandárselos.
        if !terminal::rueda_suya(self.modo(id)) { self.arrastre = Arrastre::Nada; self.repintar(); return; }
        let v = terminal::prisa(self.raton.1 - de, z.3, terminal::asa_suelta(z.1, z.3, 0.0, s).1, s);
        // Al cambiar de sentido no se arrastra lo que quedaba del otro.
        let resto = if resto * v < 0.0 { 0.0 } else { resto } + v * CADA;
        let n = resto.trunc();
        // Como si la rueda girara donde se tomó la barra, aunque el ratón ya esté más allá.
        let raton = self.raton;
        self.raton.1 = de;
        self.pasar_rueda(id, n as i32 * 3);
        self.raton = raton;
        self.jala = Some((Instant::now() + Duration::from_secs_f32(CADA), if v == 0.0 { 0.0 } else { resto - n }));
    }
    /// Le pasa esas líneas de rueda a un programa que las entiende. `false`: no es de esos.
    fn pasar_rueda(&mut self, id: u32, n: i32) -> bool {
        let m = self.modo(id);
        if m.intersects(TermMode::MOUSE_MODE) && !self.mods.shift_key() {
            for _ in 0..(n.abs() + 2) / 3 { self.informar_raton(id, if n > 0 { 64 } else { 65 }, true, false); }
        } else if m.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
            let a = m.contains(TermMode::APP_CURSOR);
            let k: &[u8] = match (n > 0, a) { (true, true) => b"\x1bOA", (true, _) => b"\x1b[A", (_, true) => b"\x1bOB", _ => b"\x1b[B" };
            if let Some(t) = self.paneles.get(&id).and_then(|p| p.viva.as_ref()) { t.escribir(&k.repeat(n.unsigned_abs() as usize)); }
        } else { return false; }
        true
    }
    /// El asa de la barra de una terminal o de un chat: dónde empieza y cuánto mide.
    fn asa(&self, id: u32) -> Option<(f32, f32)> {
        let p = self.paneles.get(&id)?;
        if let Some(c) = &p.charla { return c.v.asa(); }
        let t = p.viva.as_ref()?.term.lock();
        if t.history_size() == 0 { return None; }
        Some(terminal::asa(p.zona.1, p.zona.3, t.screen_lines(), t.history_size(), t.grid().display_offset(), self.g.as_ref()?.s))
    }
    fn rodar(&mut self, id: u32, en: f32) {
        if let Some(c) = self.charla(id) { c.v.rodar(en); self.repintar(); return; }
        let Some((_, al)) = self.asa(id) else { return };
        let p = &self.paneles[&id];
        if let Some(v) = &p.viva {
            let mut t = v.term.lock();
            let d = terminal::sube_hasta(en, p.zona.1, p.zona.3, al, t.history_size()) as i32 - t.grid().display_offset() as i32;
            t.scroll_display(Scroll::Delta(d));
        }
        self.repintar();
    }
    fn modo(&self, id: u32) -> TermMode { self.paneles.get(&id).and_then(|p| p.viva.as_ref()).map(|t| *t.term.lock().mode()).unwrap_or(TermMode::NONE) }
    pub fn zona_en(&self, x: f32, y: f32) -> Option<(Accion, usize)> {
        let z = &self.g.as_ref()?.zonas;
        z.iter().enumerate().rev().find(|(_, z)| dentro(z.0, x, y)).map(|(i, z)| (z.1.clone(), i))
    }
    fn borde(&self, x: f32, y: f32) -> Option<ResizeDirection> {
        let w = &self.win.as_ref()?.v;
        if w.is_maximized() || w.fullscreen().is_some() { return None; }
        let (t, e) = (w.inner_size(), w.scale_factor() as f32);
        let (an, al) = (t.width as f32, t.height as f32);
        // Junto a una esquina el margen crece a lo largo del borde, para agarrarla sin apuntar tanto.
        let cerca = |m: f32| (x < m, x > an - m, y < m, y > al - m);
        let (b, c) = (cerca(5.0 * e), cerca(16.0 * e));
        let (lado, alto) = (b.0 || b.1, b.2 || b.3);
        let (iz, de, ar, ab) = (b.0 || alto && c.0, b.1 || alto && c.1, b.2 || lado && c.2, b.3 || lado && c.3);
        use ResizeDirection::*;
        Some(match (iz, de, ar, ab) { (true, _, true, _) => NorthWest, (true, _, _, true) => SouthWest, (_, true, true, _) => NorthEast, (_, true, _, true) => SouthEast, (true, ..) => West, (_, true, ..) => East, (_, _, true, _) => North, (.., true) => South, _ => return None })
    }

    fn boton(&mut self, pulsa: bool, b: MouseButton, el: &ActiveEventLoop) {
        let (x, y) = self.raton;
        let n = match b { MouseButton::Left => 0, MouseButton::Middle => 1, MouseButton::Right => 2, _ => return };
        if !pulsa {
            match std::mem::replace(&mut self.arrastre, Arrastre::Nada) {
                Arrastre::Raton(id, b) => { self.informar_raton(id, b, false, false); }
                Arrastre::Seleccion(id) => self.soltar(id),
                Arrastre::Charla(id, campo) => { if let Some(s) = self.soltar_charla(id, campo) { if let Some(c) = &mut self.primario { let _ = c.set_contents(s.clone()); } if self.cfg.copiar_al_seleccionar { self.copiar(s); } } self.repintar(); }
                Arrastre::Memoria => self.soltar_mapa((self.clics.1.0 - x).abs() + (self.clics.1.1 - y).abs() < 6.0),
                Arrastre::Fila(q) => if !self.soltar_fila() { self.accion(Accion::Memoria(q), el); },
                Arrastre::Riel(k, ..) => config::guardar_clave(k, &self.cfg.escrito(k)),
                Arrastre::Barra | Arrastre::Abajo | Arrastre::Divisor(_) => self.guardar(),
                Arrastre::Archivo(p, Some(dir)) if matches!(self.zona_en(x, y), Some((Accion::Arbol(q, _), _)) if q == p) => { self.arbol.soltar_eleccion(&p); self.accion(Accion::Arbol(p, dir), el) }
                Arrastre::Archivo(p, None) if self.clics.2 == 1 => if let Some((a, _)) = self.zona_en(x, y) && self.archivo_de(&a) == Some(p) { self.accion(a, el); },
                Arrastre::Jalar(..) => { self.jala = None; self.repintar(); }
                Arrastre::Pestana(_) if self.movio => { self.ordenar(); self.guardar(); self.repintar(); }
                _ => {}
            }
            return;
        }
        let ahora = Instant::now();
        let cerca = (self.clics.1.0 - x).abs() + (self.clics.1.1 - y).abs() < 6.0;
        let k = if n == 0 && cerca && ahora - self.clics.0 < Duration::from_millis(400) { self.clics.2 % 3 + 1 } else { 1 };
        self.clics = (ahora, (x, y), k);
        self.movio = false;
        if n == 0 { if let (Some(d), Some(w)) = (self.borde(x, y), &self.win) { let _ = w.v.drag_resize_window(d); return; } }
        let z = self.zona_en(x, y).map(|z| z.0);
        if self.menu.is_some() && !matches!(z, Some(Accion::Menu(_) | Accion::Modelos(_) | Accion::Rueda(..) | Accion::Nada)) { self.menu = None; self.repintar(); return; }
        if self.selector.is_some() && !matches!(z, Some(Accion::ElegirFila(_) | Accion::Carpetas(_) | Accion::Ramas(_) | Accion::Nada)) { self.selector = None; self.repintar(); return; }
        if self.puertos.abierto && !matches!(z, Some(Accion::Puerto(..) | Accion::OtrosPuertos | Accion::Puertos | Accion::Nada)) { self.puertos.abierto = false; self.repintar(); return; }
        self.espera = None;
        if self.asoma.as_ref().is_some_and(|a| !dentro(a.zona, x, y)) { self.asoma = None; self.repintar(); if !matches!(z, Some(Accion::Vista(_, Boton::Ver(_)))) && n == 0 { return; } }
        if self.notas.abierta && !matches!(z, Some(Accion::IrNota(_) | Accion::LimpiarNotas | Accion::Campana | Accion::Nada)) { self.notas.abierta = false; self.repintar(); return; }
        match (z, n) {
            (Some(Accion::Panel(id)), _) => {
                self.campo = Campo::Ninguno;
                if self.foco() != id { self.pestanas[self.activa].enfocar(id); self.repintar(); }
                if self.charla(id).is_some() {
                    match n { 0 => { let sh = self.mods.shift_key(); let campo = self.pulsar_charla(id, x, y, k, sh); self.arrastre = Arrastre::Charla(id, campo); self.repintar(); } 1 => if self.cfg.clic_central { self.pegar(true) }, _ => self.menu_charla(id, x, y) }
                    return;
                }
                if let Some(v) = self.paneles.get_mut(&id).and_then(|p| p.vista.as_mut()) {
                    if let Some(q) = v.palabra_en(x, y).filter(|_| n == 0 && self.mods.control_key()) { self.definir(id, q); return; }
                    if n == 0 {
                        v.pulsar(x, y, k as u32, self.mods.shift_key());
                        self.arrastre = if v.se_lleva() && self.llevar.is_some() { Arrastre::Archivo(v.ruta.clone(), None) } else { Arrastre::Vista(id) };
                        self.repintar();
                    }
                    else if n == 2 { let r = v.ruta.clone(); self.menu_archivo(r, false, false, x, y); }
                    return;
                }
                if n == 0 && self.mods.control_key() { if let Some(u) = self.enlace(id, x, y) { self.abrir_enlace(&u.uri); return; } }
                if n != 2 || self.modo(id).contains(TermMode::ALT_SCREEN) { if self.informar_raton(id, n, true, false) { self.arrastre = Arrastre::Raton(id, n); return; } }
                match n {
                    0 => {
                        let Some((p, l, _, _)) = self.punto(id, x, y) else { return };
                        if let Some(t) = self.paneles.get(&id).and_then(|p| p.viva.as_ref()) {
                            let ty = match k { 2 => SelectionType::Semantic, 3 => SelectionType::Lines, _ if self.mods.alt_key() => SelectionType::Block, _ => SelectionType::Simple };
                            let mut t = t.term.lock();
                            if self.mods.shift_key() && t.selection.is_some() { t.selection.as_mut().unwrap().update(p, l); } else { t.selection = Some(Selection::new(ty, p, l)); }
                        }
                        self.arrastre = Arrastre::Seleccion(id);
                        self.repintar();
                    }
                    1 => if self.cfg.clic_central { self.pegar(true) },
                    _ => self.menu_panel(id, x, y),
                }
            }
            (Some(Accion::Pestana(i)), 1) => self.pedir_cierre(Cierre::Pestanas(vec![self.pestanas[i].foco]), el),
            (Some(Accion::Pestana(i) | Accion::CerrarPestana(i)), 2) => self.menu_pestana(i, x, y),
            (Some(Accion::NuevaPestana | Accion::MenuNueva), 2) => self.menu_nueva(x, y),
            (Some(Accion::Grupo(g)), 2) => self.menu_grupo(g, x, y),
            (Some(Accion::AbajoIr(id) | Accion::AbajoCerrar(id)), 2) => self.menu_abajo(id, x, y),
            (Some(Accion::Arbol(p, dir)), 2) => { self.fin_renombre(true); self.menu_archivo(p, dir, true, x, y) }
            // Se abre al soltar: si se mueve, es que se lo quieren llevar.
            (Some(Accion::Arbol(p, dir)), 0) => {
                self.fin_renombre(true);
                if self.mods.control_key() || self.mods.shift_key() { self.arbol.elegir(&p, self.mods.shift_key()); } else { self.arrastre = Arrastre::Archivo(p, Some(dir)); }
                self.repintar();
            }
            (Some(Accion::Memoria(crate::memoria::vista::Toque::Mapa(p))), 0) => { self.arrastre = Arrastre::Memoria; self.tomar_mapa(p, k == 2); }
            (Some(Accion::Memoria(crate::memoria::vista::Toque::Escribe(p))), 0) => { self.fin_renombre(true); let m = (self.mods.control_key(), self.mods.shift_key()); self.pulsar_nota(p, k, m); self.arrastre = Arrastre::Nota; }
            // Se abre al soltar: si se mueve, es que va a otra carpeta.
            (Some(Accion::Memoria(q @ (crate::memoria::vista::Toque::Ver(_) | crate::memoria::vista::Toque::Plegar(_)))), 0) => { self.fin_renombre(true); self.arrastre = Arrastre::Fila(q); }
            (Some(Accion::Memoria(q)), 2) => { self.fin_renombre(true); self.menu_memoria(q, x, y); }
            (Some(Accion::Rodar(id)), n) => {
                if self.foco() != id { self.pestanas[self.activa].enfocar(id); }
                if n == 0 && let Some((a, al)) = self.asa(id) {
                    // Fuera del asa, salta hasta ahí y se sigue desde su mitad.
                    let de = if y >= a && y < a + al { y - a } else { al / 2.0 };
                    self.arrastre = Arrastre::Rodar(id, de);
                    if y < a || y >= a + al { self.rodar(id, y - de); }
                } else if n == 0 && terminal::rueda_suya(self.modo(id)) && let (Some(z), Some(s)) = (self.paneles.get(&id).map(|p| p.zona), self.g.as_ref().map(|g| g.s)) {
                    // Fuera del asa, es como haberla jalado hasta ahí.
                    let (a, al) = terminal::asa_suelta(z.1, z.3, 0.0, s);
                    self.arrastre = Arrastre::Jalar(id, if y >= a && y < a + al { y } else { a + al / 2.0 });
                    self.jala = Some((Instant::now(), 0.0));
                }
                self.repintar();
            }
            (Some(Accion::Vista(id, Boton::Carril)), n) => {
                if self.foco() != id { self.pestanas[self.activa].enfocar(id); }
                if let Some(v) = self.paneles.get_mut(&id).and_then(|p| p.vista.as_mut()).filter(|_| n == 0) { v.agarrar(x, y); self.arrastre = Arrastre::Carril(id); }
                self.repintar();
            }
            (Some(Accion::Rueda(z, luz)), 0) => { self.arrastre = Arrastre::Rueda(z, luz); self.girar_rueda(z, luz); }
            (Some(Accion::Riel(k, rx, rw)), 0) => { self.arrastre = Arrastre::Riel(k, rx, rw); self.mover_riel(k, rx, rw); }
            (Some(Accion::Lupa(crate::lupa::Toca::Foto)), 0) => {
                self.pulsar_lupa(x, y, k == 2);
                if let Some(q) = &self.lupa { self.arrastre = if q.v.se_lleva() && self.llevar.is_some() { Arrastre::Archivo(q.v.ruta.clone(), None) } else { Arrastre::Vista(crate::lupa::LUPA) }; }
            }
            (Some(Accion::Lupa(crate::lupa::Toca::Foto)), 2) => self.menu_lupa(x, y),
            (Some(Accion::Charla(id, b @ (Chat::Lupa(_) | Chat::Ver(_) | Chat::Enlace(_)))), 2) => self.menu_enlace(id, b, x, y),
            // Se abre al soltar: si antes se mueve, el archivo se va con el ratón.
            (Some(a), 0) if let Some(p) = self.archivo_de(&a) => self.arrastre = Arrastre::Archivo(p, None),
            (Some(a), 0) => self.accion(a, el),
            _ => {}
        }
    }
    /// Al soltar: fin de una selección o un clic simple (elige bloque o mueve el cursor del prompt).
    fn soltar(&mut self, id: u32) {
        let (x, y) = self.raton;
        let sel = {
            let Some(t) = self.paneles.get(&id).and_then(|p| p.viva.as_ref()) else { return };
            t.term.lock().selection_to_string().filter(|s| !s.is_empty())
        };
        if let Some(s) = sel {
            if let Some(c) = &mut self.primario { let _ = c.set_contents(s.clone()); }
            if self.cfg.copiar_al_seleccionar { self.copiar(s); }
            self.paneles.get_mut(&id).unwrap().bloque = None;
            self.repintar();
            return;
        }
        let Some((p, _, _, _)) = self.punto(id, x, y) else { return };
        let pan = self.paneles.get_mut(&id).unwrap();
        let t = pan.viva.as_ref().unwrap();
        let mut teclas = vec![];
        {
            let mut g = t.term.lock();
            g.selection = None;
            let e = t.comun.estado.lock();
            if !g.mode().contains(TermMode::ALT_SCREEN) {
                let ini = (e.fase == Fase::Prompt).then(|| terminal::inicio_entrada(&g, e.actual)).flatten();
                if let Some(ini) = ini.filter(|i| p >= *i) {
                    // Clic sobre lo que se está escribiendo: flechas hasta ahí.
                    let cur = g.grid().cursor.point;
                    let mut fin = Point::new(cur.line, g.last_column());
                    while fin > cur && g.grid()[fin].c == ' ' { fin.column -= 1; }
                    let fin = if fin >= cur && g.grid()[fin].c != ' ' { terminal::siguiente(&g, fin) } else { cur };
                    let destino = p.min(fin).max(ini);
                    let (a, b, der) = if destino > cur { (cur, destino, true) } else { (destino, cur, false) };
                    let mut q = a;
                    while q < b { if !g.grid()[q].flags.contains(alacritty_terminal::term::cell::Flags::WIDE_CHAR_SPACER) { teclas.extend_from_slice(if der { b"\x1b[C" } else { b"\x1b[D" }); } q = terminal::siguiente(&g, q); }
                    pan.bloque = None;
                } else {
                    let b = terminal::bloque_en(&g, p.line).filter(|b| e.bloques.iter().any(|x| x.id == *b && x.dur.is_some()));
                    pan.bloque = if pan.bloque == b { None } else { b };
                }
            }
        }
        if !teclas.is_empty() { t.escribir(&teclas); }
        self.repintar();
    }

    /// Enlace bajo un punto: los que marca el programa (OSC 8) y las direcciones escritas tal cual.
    fn enlace(&self, id: u32, x: f32, y: f32) -> Option<Enlace> {
        let (p, ..) = self.punto(id, x, y)?;
        let t = self.paneles.get(&id)?.viva.as_ref()?.term.lock();
        let antes = |q: Point| if q.column.0 > 0 { Some(Point::new(q.line, q.column - 1)) } else if q.line > t.topmost_line() { Some(Point::new(q.line - 1i32, t.last_column())) } else { None };
        let despues = |q: Point| Some(terminal::siguiente(&t, q)).filter(|q| q.line <= t.bottommost_line());
        let ampliar = |vale: &dyn Fn(Point) -> bool| {
            let (mut a, mut b) = (p, p);
            for _ in 0..2000 { match antes(a) { Some(q) if vale(q) => a = q, _ => break } }
            for _ in 0..2000 { match despues(b) { Some(q) if vale(q) => b = q, _ => break } }
            (a, b)
        };
        if let Some(h) = t.grid()[p].hyperlink().filter(|h| !h.uri().starts_with(terminal::interno())) {
            // Solo lo que tiene sentido abrir desde aquí: páginas, correo y archivos.
            if !["http://", "https://", "mailto:", "file://"].iter().any(|e| h.uri().starts_with(e)) { return None; }
            let (a, b) = ampliar(&|q| t.grid()[q].hyperlink().is_some_and(|k| k == h));
            return Some(Enlace { id, a, b, uri: h.uri().into() });
        }
        let corta = |c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | '`' | '\u{2500}'..='\u{257f}');
        if corta(t.grid()[p].c) { return None; }
        let (a, _) = ampliar(&|q| !corta(t.grid()[q].c));
        let (mut v, mut q) = (vec![], a);
        for _ in 0..4000 { let c = t.grid()[q].c; if corta(c) { break; } v.push((c, q)); match despues(q) { Some(n) => q = n, None => break } }
        let s: String = v.iter().map(|c| c.0).collect();
        let (i, n, uri) = direccion(&s)?;
        let (a, b) = (v[i].1, v[i + n - 1].1);
        (p >= a && p <= b).then_some(Enlace { id, a, b, uri })
    }
    pub fn arrastrando(&self) -> bool { self.arrastre != Arrastre::Nada }
    /// Recuerda el enlace que hay bajo el ratón, para señalarlo.
    fn mirar_enlace(&mut self) {
        let (x, y) = self.raton;
        let e = if self.menu.is_some() || self.arrastre != Arrastre::Nada { None } else { match self.zona_en(x, y) { Some((Accion::Panel(id), _)) => self.enlace(id, x, y), _ => None } };
        if e != self.en_enlace { self.en_enlace = e; self.repintar(); }
    }
    fn abrir_enlace(&mut self, u: &str) {
        let Some(r) = u.strip_prefix("file://") else { abrir_fuera(u); return };
        // Los archivos se ven aquí mismo; «file://equipo/ruta» también vale.
        let r = r.find('/').map(|i| &r[i..]).unwrap_or(r);
        let (b, mut v, mut i) = (r.as_bytes(), vec![], 0);
        while i < b.len() {
            let h = (b[i] == b'%').then(|| r.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
            v.push(h.unwrap_or(b[i]));
            i += if h.is_some() { 3 } else { 1 };
        }
        let r = String::from_utf8_lossy(&v).into_owned();
        // En Windows, una ruta de red abriría una conexión a ese equipo: solo valen las de un disco.
        let p = if cfg!(windows) { match crate::shell::carpeta(&r) { Some(p) => p, None => return } } else { PathBuf::from(r) };
        if p.is_file() { self.ver_archivo(p, None, false); } else if p.is_dir() { abrir_fuera(&p.to_string_lossy()); }
    }

    fn menu_panel(&mut self, id: u32, x: f32, y: f32) {
        let Some((p, ..)) = self.punto(id, x, y) else { return };
        let pan = self.paneles.get_mut(&id).unwrap();
        let Some(t) = &pan.viva else { return };
        let g = t.term.lock();
        let e = t.comun.estado.lock();
        let sel = g.selection_to_string().is_some_and(|s| !s.is_empty());
        let b = if g.mode().contains(TermMode::ALT_SCREEN) { None } else { terminal::bloque_en(&g, p.line).filter(|b| e.bloques.iter().any(|x| x.id == *b)) };
        if !sel { pan.bloque = b; }
        let k = b.unwrap_or(0);
        let hay = b.is_some();
        let cwd = e.bloques.iter().find(|x| x.id == k).map(|b| b.cwd.clone()).unwrap_or_else(|| e.cwd.clone());
        let at = |a: Option<Atajo>| a.map(|a| self.cfg.atajos.bonito(a)).unwrap_or_default();
        let op = |t: &str, a: Option<Atajo>, o: Orden, ok: bool| Item::Op(t.into(), at(a), o, ok);
        let items = vec![
            op("Copiar", Some(Atajo::Copiar), Orden::Copiar, sel || hay),
            op("Copiar comando", None, Orden::CopiarComando(k), hay),
            op("Copiar salida", Some(Atajo::CopiarSalida), Orden::CopiarSalida(k), hay),
            op("Copiar carpeta actual", None, Orden::CopiarTexto(cwd.to_string_lossy().into()), true),
            op("Pegar", Some(Atajo::Pegar), Orden::Pegar, true),
            Item::Sep,
            op("Repetir comando", None, Orden::Repetir(k), hay && e.fase == Fase::Prompt),
            op("Buscar", Some(Atajo::Buscar), Orden::Buscar, true),
            op("Ir al inicio del bloque", None, Orden::Inicio(k), hay),
            op("Ir al final del bloque", None, Orden::Final(k), hay),
            op("Limpiar", Some(Atajo::Limpiar), Orden::Limpiar, true),
            Item::Sep,
            op("Dividir a la derecha", Some(Atajo::DividirLado), Orden::Dividir(true), true),
            op("Dividir abajo", Some(Atajo::DividirAbajo), Orden::Dividir(false), true),
            op("Cerrar panel", Some(Atajo::CerrarPanel), Orden::CerrarPanel, true),
        ];
        drop(e);
        drop(g);
        self.menu = Some(Menu { x, y, items, panel: id });
        self.repintar();
    }
    /// El archivo sale de la ventana con el ratón.
    fn sacar(&mut self, v: Vec<PathBuf>) -> bool {
        if v.iter().any(|p| !p.exists()) { return false; }
        let nombre = if v.len() > 1 { format!("{} elementos", v.len()) } else { v[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() };
        let (Some(q), Some(w), Some(g)) = (&self.llevar, &self.win, &mut self.g) else { return false };
        let bien = q.arrastrar(&w.v, &v, g.ficha(&nombre, w.v.scale_factor().ceil() as i32));
        if bien { self.sacando = (v, Instant::now()); }
        bien
    }
    /// Archivos soltados encima: su ruta se escribe en la terminal, o en Ajustes pasa a ser la foto de fondo.
    fn soltado(&mut self, v: Vec<PathBuf>, donde: Option<(f32, f32)>, propios: bool) {
        if v.is_empty() || self.baul.visible || self.editor.is_some() { return; }
        // Sobre el árbol se copian en esa carpeta. Los que salieron de ahí no: soltarlos sin querer llenaría todo de copias.
        if let Some((Accion::Arbol(p, dir), _)) = donde.and_then(|(x, y)| self.zona_en(x, y)) {
            if !propios { let d = if dir { p } else { p.parent().map(Path::to_path_buf).unwrap_or(p) }; self.dejar_en(v, d); }
            return;
        }
        let id = match donde { Some((x, y)) => match self.zona_en(x, y) { Some((Accion::Panel(id) | Accion::Charla(id, _), _)) => id, _ if self.panel().is_some_and(|p| p.propia == Some(Propia::Ajustes)) && !(self.con_barra() && x < self.cfg.ancho_barra * self.g.as_ref().map_or(1.0, |g| g.s)) => self.foco(), _ => return }, None => self.foco() };
        let Some(p) = self.paneles.get(&id) else { return };
        if p.propia == Some(Propia::Ajustes) { self.poner_foto(&v[0]); self.repintar(); return; }
        if p.charla.is_some() { self.pestanas[self.activa].enfocar(id); self.adjuntos(id, Ok(v), String::new()); return; }
        if p.viva.is_none() { return; }
        let t: String = v.iter().map(|r| format!("{} ", p.shell.citar(&r.to_string_lossy()))).collect();
        self.pestanas[self.activa].enfocar(id);
        self.pegar_texto(&t);
        self.repintar();
    }

    fn girar(&mut self, lineas: f32) {
        // Ctrl + rueda agranda o achica todo; sobre una imagen, la acerca.
        let imagen = matches!(self.zona_en(self.raton.0, self.raton.1), Some((Accion::Panel(id), _)) if self.paneles.get(&id).and_then(|p| p.vista.as_ref()).is_some_and(|v| v.es_imagen()));
        if self.mods.control_key() && !imagen && !self.en_lupa(self.raton.0, self.raton.1) {
            self.rueda += lineas / 3.0;
            let n = self.rueda.trunc();
            if n != 0.0 { self.rueda -= n; self.acercar(n as i32); }
            return;
        }
        if self.bienvenida.is_some() { return; }
        if self.eligiendo() { let s = self.g.as_ref().map_or(1.0, |g| g.s); self.girar_modelos(-lineas * 18.0 * s); return; }
        if self.baul.visible { self.girar_baul(lineas); return; }
        if self.pulir.editando() { return; }
        if self.editor.is_some() { self.girar_editor(lineas); return; }
        if self.girar_pedido(lineas) { return; }
        let (x, y) = self.raton;
        let s = self.g.as_ref().map(|g| g.s).unwrap_or(1.0);
        if self.con_barra() && x < self.cfg.ancho_barra * s {
            let max = self.g.as_ref().map(|g| g.max_desliza).unwrap_or(0.0);
            self.desliza = (self.desliza - lineas * 18.0 * s).clamp(0.0, max);
            self.repintar();
            return;
        }
        if self.en_lupa(x, y) { if let Some(q) = self.lupa.as_mut().filter(|q| q.v.es_imagen()) { q.v.girar(lineas, x, y); self.repintar(); } return; }
        if let Some(a) = &mut self.asoma { if dentro(a.zona, x, y) { a.v.girar(lineas, x, y); self.repintar(); return; } self.asoma = None; self.repintar(); }
        self.espera = None;
        let z = self.zona_en(x, y).map(|z| z.0);
        if let (Some(Accion::Panel(id)), Some(d)) = (&z, &mut self.sub) {
            if self.paneles.get(id).is_some_and(|p| p.propia == Some(Propia::Sub)) { d.girar(-lineas * 18.0 * s); self.repintar(); return; }
        }
        if let Some(Accion::Panel(id)) = z && self.paneles.get(&id).is_some_and(|p| p.propia == Some(Propia::Limites)) { self.consumo.des -= lineas * 18.0 * s; self.repintar(); return; }
        if self.panel_de(Propia::Agentes).filter(|i| self.pestanas[self.activa].visibles().contains(i)).and_then(|i| self.paneles.get(&i)).is_some_and(|p| dentro(p.zona, x, y)) { self.conectar.girar(lineas * 18.0 * s); self.repintar(); return; }
        if self.girar_ajustes(lineas) || self.girar_memoria(lineas) { return; }
        if let Some(Accion::Panel(id) | Accion::Rodar(id) | Accion::Charla(id, _)) = z { if self.charla(id).is_some() { self.girar_charla(id, -lineas * 18.0 * s); self.repintar(); return; } }
        if let Some(Accion::Panel(id) | Accion::Vista(id, _)) = z {
            if let Some(v) = self.paneles.get_mut(&id).and_then(|p| p.vista.as_mut()) { v.girar(lineas, x, y); self.repintar(); return; }
        }
        if self.selector.is_some() {
            self.rueda += lineas;
            let n = self.rueda.trunc();
            self.rueda -= n;
            if matches!(z, Some(Accion::ElegirFila(_))) { self.girar_selector(n as i32); }
            return;
        }
        // Sobre el historial de la flecha, la rueda recorre la lista.
        if matches!(z, Some(Accion::Completar(_))) {
            self.rueda += lineas;
            let n = self.rueda.trunc();
            self.rueda -= n;
            if let Some(q) = &mut self.completa { q.elegir((q.sel as i32 - n as i32).max(0) as usize); }
            self.repintar();
            return;
        }
        let Some(Accion::Panel(id) | Accion::Rodar(id)) = z else { return };
        let m = self.modo(id);
        // A los programas les llegan los pasos tal cual; la velocidad es para el historial de la terminal.
        let propio = m.intersects(TermMode::MOUSE_MODE) && !self.mods.shift_key() || m.contains(TermMode::ALT_SCREEN);
        self.rueda += if propio { lineas } else { lineas * self.cfg.rueda / 3.0 };
        let n = self.rueda.trunc() as i32;
        if n == 0 { return; }
        self.rueda -= n as f32;
        if self.pasar_rueda(id, n) { return; }
        if let Some(t) = self.paneles.get(&id).and_then(|p| p.viva.as_ref()) { t.term.lock().scroll_display(Scroll::Delta(n)); self.repintar(); }
    }

    /// Sesiones anteriores que se muestran en la barra.
    fn cerrar_paleta(&mut self) {
        self.paleta = None;
        self.campo = Campo::Ninguno;
        if self.panel_de(Propia::Ajustes).is_none() { self.temas = vec![]; }
    }
    fn elegir(&mut self, i: usize, el: &ActiveEventLoop) {
        let d = self.entradas().into_iter().nth(i).map(|e| e.destino);
        if let Some(Destino::Tema(t)) = d { self.accion(Accion::Tema(t), el); }
        self.cerrar_paleta();
        let foco = self.foco();
        match d {
            Some(Destino::Espacio(i)) => if let Some(e) = self.espacios.get(i).cloned() { self.abrir_espacio(e) },
            Some(Destino::Atajo(a)) => self.atajo(a, foco, el),
            Some(Destino::Panel(p)) => self.ir_a(p),
            Some(Destino::Conectar) => self.tocar_conectar(crate::conectar::Toca::Pagina),
            Some(Destino::Sesion(s)) => self.retomar(&s),
            Some(Destino::Comando(c)) => self.pegar_texto(&c),
            _ => {}
        }
        self.repintar();
    }
    /// Lo que ofrece la paleta: acciones, pestañas, sesiones, temas y comandos anteriores.
    pub fn entradas(&self) -> Vec<Entrada> {
        let Some((q, _)) = &self.paleta else { return vec![] };
        let q = q.to_lowercase();
        let pal: Vec<&str> = q.split_whitespace().collect();
        let va = |t: &str| { let t = t.to_lowercase(); pal.iter().all(|p| t.contains(p)) };
        let mut v = vec![];
        for (i, e) in self.espacios.iter().enumerate().filter(|(_, e)| va(&format!("espacio {}", e.nombre))) {
            let n = e.carpetas().len();
            v.push(Entrada { icono: Icono::Carpeta, color: Some(self.color_espacio(e)), texto: e.nombre.clone(), detalle: format!("Proyecto · {n} carpeta{}", if n == 1 { "" } else { "s" }), destino: Destino::Espacio(i) });
        }
        for p in &self.pestanas {
            let mut h = vec![];
            h.extend(p.todas());
            for id in h {
                let t = self.titulo(id);
                let ag = self.paneles.get(&id).and_then(|p| p.agente.as_ref()).map(|a| &AGENTES[a.agente as usize]);
                if va(&t) && id != self.foco() { v.push(Entrada { icono: ag.map(|a| a.icono).unwrap_or(Icono::Terminal), color: ag.map(|a| a.color), texto: t, detalle: p.grupo.and_then(|g| self.grupos.iter().find(|x| x.id == g)).map(|g| g.nombre.clone()).unwrap_or_else(|| "Abierta".into()), destino: Destino::Panel(id) }); }
            }
        }
        for a in TODOS.iter().filter(|a| a.0 != Atajo::Paleta && va(a.2) && self.aplica(a.0)) { v.push(Entrada { icono: Icono::Derecha, color: None, texto: a.2.into(), detalle: self.cfg.atajos.bonito(a.0), destino: Destino::Atajo(a.0) }); }
        if va("Conectar agentes Instalar") { v.push(Entrada { icono: Icono::Enchufe, color: None, texto: "Conectar agentes".into(), detalle: String::new(), destino: Destino::Conectar }); }
        if pal.is_empty() { return v; }
        for s in self.indice.sesiones.iter().filter(|s| !self.indice.fuera.contains(&s.id) && (va(&s.titulo) || va(&corta(&s.cwd)))).take(8) {
            let a = &AGENTES[s.agente as usize];
            v.push(Entrada { icono: a.icono, color: Some(a.color), texto: s.titulo.clone(), detalle: if s.chat { format!("Chat · {}", corta(&s.cwd)) } else { corta(&s.cwd) }, destino: Destino::Sesion(s.id.clone()) });
        }
        for (i, (n, t)) in self.temas.iter().enumerate().filter(|(_, t)| va(&format!("tema {}", t.0))) { v.push(Entrada { icono: Icono::Ajustes, color: Some(t.acento), texto: format!("Tema {n}"), detalle: String::new(), destino: Destino::Tema(i) }); }
        let mut vistos = std::collections::HashSet::new();
        for c in self.historia[self.cual()].iter().rev().filter(|c| va(c) && vistos.insert(c.as_str())).take(8) { v.push(Entrada { icono: Icono::Historial, color: None, texto: c.clone(), detalle: "Comando".into(), destino: Destino::Comando(c.clone()) }); }
        v
    }

    pub fn historial_visible(&self) -> Vec<&Sesion> {
        let q = self.buscador.to_lowercase();
        self.indice.sesiones.iter().filter(|s| q.is_empty() || s.titulo.to_lowercase().contains(&q) || s.cwd.to_string_lossy().to_lowercase().contains(&q) || self.proyecto_de(&s.cwd).is_some_and(|p| p.0.to_lowercase().contains(&q))).collect()
    }

    #[cfg(feature = "pruebas")]
    fn paso_guion(&mut self, el: &ActiveEventLoop) {
        while Instant::now() >= self.guion.1 {
            let Some(l) = self.guion.0.pop_front() else { return };
            let (o, r) = l.split_once(' ').unwrap_or((&l, ""));
            let xy = |r: &str| { let mut i = r.split(' ').filter_map(|v| v.parse::<f32>().ok()); (i.next().unwrap_or(0.0), i.next().unwrap_or(0.0)) };
            match o {
                "espera" => self.guion.1 = Instant::now() + Duration::from_millis(r.parse().unwrap_or(100)),
                "cpu" => { let t = std::fs::read_to_string("/proc/self/stat").unwrap(); let v: Vec<u64> = t.rsplit(')').next().unwrap().split_whitespace().skip(11).take(2).filter_map(|x| x.parse().ok()).collect(); eprintln!("src/ cpu {r}: {} ms, retoques {}, completos {}", (v[0] + v[1]) * 10, crate::interfaz::CUENTA.0.load(Relaxed), crate::interfaz::CUENTA.1.load(Relaxed)); eprintln!("src/ comparados {r}: {}, distintos {}", crate::interfaz::COMPARA.0.load(Relaxed), crate::interfaz::COMPARA.1.load(Relaxed)); eprintln!("src/ µs {r}: dibujar {}, comparar {}, presentar {}", crate::interfaz::TIEMPOS[0].load(Relaxed), crate::interfaz::TIEMPOS[1].load(Relaxed), crate::interfaz::TIEMPOS[2].load(Relaxed)); }
                "cambios" => self.accion(Accion::VerCambios, el),
                "escribe_ed" => if self.editor.is_some() { self.teclear_editor(&Key::Character("a".into()), Some(r), false) } else { for c in r.chars() { let s = c.to_string(); self.tecla(&Key::Character(s.as_str().into()), &Key::Character(s.as_str().into()), Some(&s), el); } },
                "adjunta" => { let f = self.foco(); self.adjuntos(f, Ok(vec![PathBuf::from(r)]), String::new()); }
                "boton" if self.panel().is_some_and(|p| p.charla.is_some()) => {
                    // Por su nombre: «Motor», «Permiso(0)», «Unir»…
                    let z = self.g.as_ref().and_then(|g| g.zonas.iter().rev().find(|z| matches!(&z.1, Accion::Charla(_, b) if format!("{b:?}").starts_with(r))).map(|z| z.0));
                    if let Some(z) = z { self.mover(z.0 as f32 + 5.0, z.1 as f32 + 5.0); self.boton(true, MouseButton::Left, el); self.boton(false, MouseButton::Left, el); } else { eprintln!("[boton] src/ no está: {r}"); }
                }
                "clic_detalles" => { let z = self.g.as_ref().and_then(|g| g.zonas.iter().find(|z| matches!(z.1, Accion::Detalles)).map(|z| z.0)); if let Some(z) = z { self.mover(z.0 as f32 + 5.0, z.1 as f32 + 5.0); self.boton(true, MouseButton::Left, el); self.boton(false, MouseButton::Left, el); } }
                "clic_en" => {
                    let es = |a: &Accion| match r { "carpeta" => matches!(a, Accion::Carpetas(_)), "rama" => matches!(a, Accion::Ramas(_)), "cambios" => *a == Accion::VerCambios, "subs" => matches!(a, Accion::Subs(_)), "mas_subs" => matches!(a, Accion::MasSubs(_)), "sub" => matches!(a, Accion::VerSub(..)), "recientes" => *a == Accion::Seccion(4), _ => *a == Accion::MenuNueva };
                    let z = self.g.as_ref().and_then(|g| g.zonas.iter().find(|z| es(&z.1)).map(|z| z.0));
                    if let Some(z) = z { self.mover(z.0 as f32 + 5.0, z.1 as f32 + 5.0); self.boton(true, MouseButton::Left, el); self.boton(false, MouseButton::Left, el); } else { eprintln!("[clic_en] no está: {r}"); }
                }
                "ctrl" => { self.mods = if r == "1" { ModifiersState::CONTROL } else { ModifiersState::empty() }; self.repintar(); }
                "sin_agente" => self.tocar_editor(Toque::Agente(None)),
                "proyecto" => self.editar_proyecto(None, None),
                "marca" => { let p = PathBuf::from(r); self.tocar_editor(Toque::Carpeta(p)) }
                "baul" => self.ver_baul(),
                "importa" => { let p = PathBuf::from(r); self.importar_modelo(move || Ok(Some(p))) }
                // Como si se acabara de dictar eso.
                "dicta" => self.terminar_dictado(r),
                "va_uso" => self.accion(Accion::Uso, el),
                "va_limites" => self.accion(Accion::Limites, el),
                "va_ajustes" => { self.accion(Accion::VerAjustes, el); self.accion(Accion::Ajustes(r.parse().unwrap_or(0)), el); }
                "baul_en" => { let z = self.g.as_ref().and_then(|g| g.zonas.iter().find(|z| matches!(&z.1, Accion::Baul(q) if format!("{q:?}") == r)).map(|z| z.0)); if let Some(z) = z { self.mover(z.0 as f32 + 5.0, z.1 as f32 + 5.0); self.boton(true, MouseButton::Left, el); self.boton(false, MouseButton::Left, el); } else { eprintln!("[baul_en] no está: {r}"); } }
                // Con `der`, clic derecho. Entero, o cómo empieza si lleva algo: «Nueva», «Ver("Persona/».
                "memoria" | "memoria_der" => { let z = self.g.as_ref().and_then(|g| g.zonas.iter().rev().find(|z| matches!(&z.1, Accion::Memoria(q) if { let q = format!("{q:?}"); q == r || r.contains('(') && q.starts_with(r) })).map(|z| z.0)); let b = if o == "memoria" { MouseButton::Left } else { MouseButton::Right }; if let Some(z) = z { self.mover(z.0 as f32 + 8.0, z.1 as f32 + 8.0); self.boton(true, b, el); self.boton(false, b, el); eprintln!("[memoria] {r} {z:?}"); } else { eprintln!("[memoria] no está: {r}"); } }
                "ver_memoria" => self.abrir_memoria(),
                "conectar" => { let z = self.g.as_ref().and_then(|g| g.zonas.iter().find(|z| format!("{:?}", z.1) == r).map(|z| z.0)); if let Some(z) = z { self.mover(z.0 as f32 + 5.0, z.1 as f32 + 5.0); self.boton(true, MouseButton::Left, el); self.boton(false, MouseButton::Left, el); } else { eprintln!("[conectar] no está: {r}"); } }
                "puertos" => self.accion(Accion::Puertos, el),
                "cerrar" => self.pedir_cierre(if r == "todo" { Cierre::Todo } else { Cierre::Pestanas(vec![self.pestanas[r.parse::<usize>().unwrap()].foco]) }, el),
                "campana" => { self.notas.abierta = true; self.repintar(); }
                "foco" => { self.enfocada = r == "1"; if self.enfocada { self.notas.de_vuelta(); self.al_enfocar(); } }
                "avisa" => {
                    let id = self.pestanas[0].foco;
                    let (a, t, x) = match r { "0" => (Some(0), Tipo::Termino, "Ya quedó el panel de reportes: 12 pruebas pasan y falta desplegar a producción."), "1" => (Some(0), Tipo::Espera, "¿Quieres que ejecute la migración en la base local?"), _ => (None, Tipo::Error, "Código de error 1, después de 42 s") };
                    let k = id + 1000 + r.parse::<u32>().unwrap_or(0);
                    self.avisar(if r == "0" { id } else { k }, a, ["Panel de reportes", "Migrar base de datos", "npm run build"][r.parse::<usize>().unwrap_or(0)].into(), "mi-tienda".into(), x.into(), t);
                }
                "commit" => { let (s, p) = r.split_once(' ').unwrap(); self.ver_archivo(PathBuf::from(p), Some(s.into()), false) }
                "ver" => self.ver_archivo(PathBuf::from(r), None, false),
                "boton" => { let f = self.foco(); self.boton_vista(f, match r { "autores" => Boton::Autores, "historial" => Boton::Historial, _ => Boton::Codigo }, el); }
                "titulo" => eprintln!("src/ título: {:?} {:?}", self.titulo(self.foco()), self.panel().and_then(|p| p.viva.as_ref()?.comun.estado.lock().bloques.back().map(|b| b.cmd.clone()))),
                "escribe" => self.teclear(r.replace("\\n", "\r").as_bytes()),
                "tecla" => {
                    let (m, k) = match r.strip_suffix("++") { Some(m) => (m, "+"), None => r.rsplit_once('+').unwrap_or(("", r)) };
                    let p: Vec<&str> = m.split('+').filter(|x| !x.is_empty()).collect();
                    self.mods = p.iter().fold(ModifiersState::empty(), |m, x| m | match *x { "ctrl" => ModifiersState::CONTROL, "shift" => ModifiersState::SHIFT, _ => ModifiersState::ALT });
                    let k: Key = match k { "enter" => Key::Named(NamedKey::Enter), "esc" => Key::Named(NamedKey::Escape), "der" => Key::Named(NamedKey::ArrowRight), "izq" => Key::Named(NamedKey::ArrowLeft), "arriba" => Key::Named(NamedKey::ArrowUp), "abajo" => Key::Named(NamedKey::ArrowDown), "space" => Key::Named(NamedKey::Space), "fin" => Key::Named(NamedKey::End), "f2" => Key::Named(NamedKey::F2), "supr" => Key::Named(NamedKey::Delete), "inicio" => Key::Named(NamedKey::Home), "tab" => Key::Named(NamedKey::Tab), "borrar" => Key::Named(NamedKey::Backspace), k => Key::Character(k.into()) };
                    let t = match &k { Key::Character(s) => Some(s.to_string()), _ => None };
                    self.tecla(&k, &k, t.as_deref(), el);
                    self.mods = ModifiersState::empty();
                }
                "mueve" => { let (x, y) = xy(r); self.mover(x, y) }
                "clic" | "derecho" => { let (x, y) = xy(r); self.mover(x, y); let b = if o == "clic" { MouseButton::Left } else { MouseButton::Right }; self.boton(true, b, el); self.boton(false, b, el); }
                "aprieta" => { let (x, y) = xy(r); self.mover(x, y); self.boton(true, MouseButton::Left, el); }
                "suelta" => self.boton(false, MouseButton::Left, el),
                "arrastra" => { let v: Vec<f32> = r.split(' ').filter_map(|v| v.parse().ok()).collect(); self.mover(v[0], v[1]); self.boton(true, MouseButton::Left, el); self.mover(v[2], v[3]); self.boton(false, MouseButton::Left, el); }
                "control" => { self.mods = if r == "1" { ModifiersState::CONTROL } else { ModifiersState::empty() }; self.mirar_palabra(); }
                "zoom" => { self.mods = winit::keyboard::ModifiersState::CONTROL; self.girar(r.parse().unwrap_or(0.0)); self.mods = Default::default(); }
                // `fila` y `fila_der`: clic en un archivo del árbol; `menu`: elige una opción por cómo empieza.
                "fila" | "fila_der" => {
                    let z = self.g.as_ref().and_then(|g| g.zonas.iter().find(|z| matches!(&z.1, Accion::Arbol(p, _) if p.ends_with(r))).map(|z| z.0));
                    let b = if o == "fila" { MouseButton::Left } else { MouseButton::Right };
                    if let Some(z) = z { self.mover(z.0 as f32 + 60.0, z.1 as f32 + 8.0); self.boton(true, b, el); self.boton(false, b, el); eprintln!("[fila] {r} {} {}", z.0 + 60, z.1 + 8); } else { eprintln!("[fila] no está: {r}"); }
                }
                "menu" => { let q = self.menu.as_ref().and_then(|m| m.items.iter().find_map(|i| match i { Item::Op(t, _, o, true) | Item::Detalle(_, t, _, o, _) | Item::Lado(_, t, _, _, o, _) if t.starts_with(r) => Some(o.clone()), _ => None })); if let Some(q) = q { self.accion(Accion::Menu(q), el); } else { eprintln!("[menu] no está: {r}"); } }
                "ficha" => { let (p, w, h, _) = self.g.as_mut().unwrap().ficha("mi foto ñ.jpg", 3); image::RgbaImage::from_raw(w as u32, h as u32, p.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, (p >> 24) as u8]).collect()).unwrap().save(r).unwrap(); }
                "rueda" => self.girar(r.parse().unwrap_or(0.0)),
                "foto" => { self.foto = Some(r.into()); self.repintar(); self.guion.1 = Instant::now() + Duration::from_millis(150); }
                "copiado" => { let t = self.portapapeles.as_mut().and_then(|c| c.get_contents().ok()); eprintln!("[copiado] {t:?}"); }
                "sale" => self.salir(el),
                _ => {}
            }
        }
    }
}

pub fn forma_cursor(c: &str) -> alacritty_terminal::vte::ansi::CursorShape {
    use alacritty_terminal::vte::ansi::CursorShape::*;
    match c { "bloque" => Block, "linea" => Underline, _ => Beam }
}
pub fn corta(p: &Path) -> String {
    if p == home() { return "~".into(); }
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.to_string_lossy().into_owned())
}
fn orden_retomar(a: u8, id: &str) -> Option<String> {
    // El id termina escrito en la shell: solo se aceptan caracteres inofensivos.
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') { return None; }
    // Si sigue trabajando en segundo plano, se entra a ella.
    if a == agentes::CLAUDE { if let Some(f) = agentes::claudes_abiertos().iter().find(|f| f.session_id == id) { if let Some(j) = f.fondo() { return Some(format!("claude attach {j}")); } } }
    AGENTES.get(a as usize)?.retomar.map(|r| r.replace("{}", id))
}
#[cfg(unix)]
pub fn lanzar(mut c: std::process::Command) {
    use std::process::Stdio;
    std::thread::spawn(move || { let _ = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status(); });
}
#[derive(Clone, PartialEq)]
pub struct Enlace { pub id: u32, pub a: Point, pub b: Point, pub uri: String }
/// Dirección web dentro de una palabra: (primer carácter, cuántos, adónde lleva).
fn direccion(s: &str) -> Option<(usize, usize, String)> {
    let (i, pre) = ["https://", "http://"].iter().filter_map(|e| s.find(e)).min().map(|i| (i, "")).or_else(|| ["localhost:", "127.0.0.1:", "0.0.0.0:"].iter().find_map(|e| s.find(e).filter(|i| s[i + e.len()..].starts_with(|c: char| c.is_ascii_digit()) && !s[..*i].ends_with(|c: char| c.is_alphanumeric() || "@/.-_".contains(c)))).map(|i| (i, "http://")))?;
    let mut u = &s[i..];
    // La puntuación del final es de la frase; un paréntesis solo se queda si se abrió dentro.
    while let Some(c) = u.chars().next_back() {
        let sobra = matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | '*' | '…') || c == ')' && u.matches(')').count() > u.matches('(').count() || c == ']' && u.matches(']').count() > u.matches('[').count();
        if !sobra { break; }
        u = &u[..u.len() - c.len_utf8()];
    }
    if u.ends_with("//") { return None; }
    Some((s[..i].chars().count(), u.chars().count(), format!("{pre}{u}")))
}
#[cfg(test)]
mod pruebas_guardado {
    use super::*;
    #[test]
    fn el_panel_de_abajo_de_antes_se_abre() {
        let h = |c: &str| format!(r#"{{"Hoja":{{"cwd":"{c}","nombre":"","sesion":null}}}}"#);
        let lee = |nodos: String| serde_json::from_str::<GAbajo>(&format!(r#"{{"nodos":[{nodos}],"act":1,"visible":true,"alto":0.3}}"#)).unwrap();
        // Antes, una lista de terminales sueltas; ahora cada nodo puede ser un grupo.
        let v = lee(format!("{},{}", h("/a"), h("/b")));
        assert!(v.act == 1 && v.nodos.iter().all(|n| matches!(n, GNodo::Hoja { .. })));
        let n = lee(format!(r#"{{"Div":{{"lado":true,"r":0.5,"a":{},"b":{}}}}},{}"#, h("/a"), h("/b"), h("/c")));
        assert!(n.nodos.len() == 2 && matches!(n.nodos[0], GNodo::Div { lado: true, .. }));
    }
}
#[cfg(test)]
mod pruebas_enlace {
    use super::direccion;
    #[test]
    fn solo_lo_recien_arrastrado_es_propio() {
        use std::{path::{Path, PathBuf}, time::Duration};
        let v = [PathBuf::from("/a/uno"), "/a/dos".into()];
        let ya = Duration::from_millis(5);
        assert!(super::devuelto(&v, ya, Path::new("/a/dos")) && !super::devuelto(&v, ya, Path::new("/a/tres")));
        assert!(!super::devuelto(&v, Duration::from_secs(3), Path::new("/a/dos")));
    }
    #[test]
    fn direcciones() {
        let d = |s| direccion(s).map(|x| x.2);
        assert_eq!(direccion("(https://localhost:3000/)."), Some((1, 23, "https://localhost:3000/".into())));
        assert_eq!(d("https://es.wikipedia.org/wiki/Rust_(lenguaje)").unwrap(), "https://es.wikipedia.org/wiki/Rust_(lenguaje)");
        assert_eq!(d("localhost:5173,").unwrap(), "http://localhost:5173");
        assert_eq!(d("postgres://u:x@localhost:5432/db"), None);
        assert_eq!(d("milocalhost:80"), None);
        assert_eq!(d("https://"), None);
    }
}
pub use crate::sistema::abrir_fuera;

impl ApplicationHandler<Aviso> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.win.is_some() { return; }
        let (previo, max) = self.geo;
        let mon = el.primary_monitor().or_else(|| el.available_monitors().next()).map(|m| m.size().to_logical::<f64>(m.scale_factor())).filter(|m| m.width > 0.0 && m.height > 0.0);
        // Un tamaño «normal» que llena la pantalla no sirve: al agarrar la ventana no se encogería.
        let tam = self.normal.or((!max).then_some(previo)).filter(|t| t.0 > 300 && t.1 > 200)
            .filter(|t| mon.is_none_or(|m| (t.0 as f64) < m.width * 0.95 || (t.1 as f64) < m.height * 0.85))
            .unwrap_or_else(|| mon.map_or((1000, 620), |m| ((m.width * 0.72).clamp(640.0, 1280.0) as u32, (m.height * 0.72).clamp(420.0, 820.0) as u32)));
        self.normal = Some(tam);
        let at = Window::default_attributes().with_title("Terminaluchi").with_decorations(false).with_maximized(max)
            .with_inner_size(winit::dpi::LogicalSize::new(tam.0, tam.1)).with_min_inner_size(winit::dpi::LogicalSize::new(420.0, 260.0));
        #[cfg(windows)]
        let at = {
            use winit::platform::windows::{IconExtWindows, WindowAttributesExtWindows};
            // Windows usa dos: el chico en la ventana y el grande en la barra de tareas y Alt+Tab.
            let icono = winit::window::Icon::from_resource(1, None).ok();
            at.with_undecorated_shadow(true).with_window_icon(icono.clone()).with_taskbar_icon(icono)
        };
        #[cfg(unix)]
        let at = winit::platform::wayland::WindowAttributesExtWayland::with_name(at, "terminaluchi", "terminaluchi");
        #[cfg(feature = "pruebas")]
        let at = at.with_active(std::env::var_os("TLU_GUION").is_none());
        let v = Rc::new(el.create_window(at).expect("no se pudo crear la ventana"));
        let ctx = softbuffer::Context::new(v.clone()).expect("sin superficie de dibujo");
        let sup = softbuffer::Surface::new(&ctx, v.clone()).expect("sin superficie de dibujo");
        #[cfg(windows)]
        { self.portapapeles = copypasta::ClipboardContext::new().ok().map(|c| Box::new(c) as _); }
        #[cfg(unix)]
        {
            use winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
            match v.display_handle().map(|h| h.as_raw()) {
                Ok(RawDisplayHandle::Wayland(h)) => {
                    let (p, c) = unsafe { copypasta::wayland_clipboard::create_clipboards_from_external(h.display.as_ptr()) };
                    self.portapapeles = Some(Box::new(c));
                    self.primario = Some(Box::new(p));
                }
                _ => {
                    self.portapapeles = copypasta::x11_clipboard::X11ClipboardContext::<copypasta::x11_clipboard::Clipboard>::new().ok().map(|c| Box::new(c) as _);
                    self.primario = copypasta::x11_clipboard::X11ClipboardContext::<copypasta::x11_clipboard::Primary>::new().ok().map(|c| Box::new(c) as _);
                }
            }
        }
        self.llevar = crate::sistema::Llevar::nuevo(&v, self.proxy.clone());
        self.g = Some(Grafico::new(&self.cfg, v.scale_factor() as f32));
        self.win = Some(Ventana { v, sup, filas: vec![], entera: true, danos: Default::default(), firma: 0, cromo: 0, ms: 0, vista: (0, 0, false) });
        self.repintar();
    }

    fn new_events(&mut self, el: &ActiveEventLoop, _: StartCause) {
        let ahora = Instant::now();
        #[cfg(feature = "pruebas")]
        self.paso_guion(el);
        let _ = el;
        if self.tictac.is_some_and(|t| t <= ahora) { self.tic(); }
        if self.jala.is_some_and(|j| j.0 <= ahora) { self.jalar(); }
        if self.notas.vence().is_some_and(|t| t <= ahora) { self.vencer_tarjetas(); }
        if self.puertos.proxima.is_some_and(|t| t <= ahora) { self.mirar_puertos(); }
        if self.espera.as_ref().is_some_and(|e| e.cuando <= ahora) { self.fin_espera(); }
        if self.formas.as_ref().and_then(|f| f.cede).is_some_and(|t| t <= ahora) { self.ceder_formas(); }
        if self.baul.proxima().is_some_and(|t| t <= ahora) { self.vigilar_baul(); }
        if self.pulir.proxima().is_some_and(|t| t <= ahora) { self.vencer_pulir(); }
        if self.vence_charla().is_some_and(|t| t <= ahora) { self.apagar_ociosos(); }
        if self.vence_memoria().is_some_and(|t| t <= ahora) { self.atender_memoria(); }
        if self.respiro.is_some_and(|t| t <= ahora) { self.respirar(); }
        if self.pedir_reserva.is_some_and(|t| t <= ahora) {
            self.pedir_reserva = None;
            if !self.historia_lista { self.historia_lista = true; self.leer_historia(); self.cargar_proyectos(); }
            if self.indice.sesiones.is_empty() { self.mirar_externos(); self.indexar(); }
            if self.cfg.reserva && crate::shell::preferida().con_reserva() && self.reserva.is_none() {
                self.reserva = Terminal::abrir(Arranque { id: 0, shell: crate::shell::preferida(), cwd: &home(), medida: Medida { cols: 100, filas: 30 }, celda: (8, 17), historial: self.cfg.historial as usize, programa: None, pendiente: None, reserva: true, cursor: forma_cursor(&self.cfg.cursor) }, self.proxy.clone()).ok();
            }
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        #[allow(unused_mut)]
        let mut t = [self.tictac, self.jala.map(|j| j.0), self.pedir_reserva, self.notas.vence(), self.respiro, self.puertos.proxima, self.baul.proxima(), self.pulir.proxima(), self.vence_charla(), self.vence_memoria(), self.espera.as_ref().map(|e| e.cuando), self.formas.as_ref().and_then(|f| f.cede)].into_iter().flatten().min();
        #[cfg(feature = "pruebas")]
        if !self.guion.0.is_empty() { t = Some(t.map_or(self.guion.1, |x| x.min(self.guion.1))); }
        el.set_control_flow(match t { Some(t) => ControlFlow::WaitUntil(t), None => ControlFlow::Wait });
    }

    fn user_event(&mut self, el: &ActiveEventLoop, a: Aviso) {
        match a {
            Aviso::Cambio => { if self.en_enlace.is_some() { self.mirar_enlace(); } let habia = self.completa.is_some(); self.refrescar_completa(); if habia { self.repintar(); } else { self.repintar_texto(); } }
            Aviso::Fin(id) => {
                if self.reserva.as_ref().is_some_and(|r| r.comun.id.load(Relaxed) == id) { self.reserva = None; }
                else if self.paneles.contains_key(&id) { self.cerrar_panel(id, el); }
            }
            Aviso::Dictado(n, d) => self.llega_dictado(n, d),
            Aviso::BajaDictado(b, fin) => self.llega_baja(b, fin),
            Aviso::ImportaDictado(r) => self.llega_importado(r),
            Aviso::Microfonos(v) => self.llegan_microfonos(v),
            Aviso::Pulido(n, r) => self.llega_pulido(n, r),
            Aviso::ModelosPulir(n, r) => self.llegan_modelos_pulir(n, r),
            Aviso::Pide(p) => self.llega_pedido(*p),
            Aviso::Charla(id, n, e) => self.de_charla(id, n, *e),
            Aviso::Orden(id, cual, s, fin) => self.de_orden(id, &cual, &s, fin),
            Aviso::Tarea(id, h) => self.de_tarea(id, h),
            Aviso::CarpetaChat(id, mover, r) => match r { Ok(Some(d)) => if mover { self.mover_chat(id, d) } else { self.chat_en(id, d) }, Ok(None) => {} Err(e) => { if let Some(c) = self.charla(id) { c.pega = Some(e); } self.repintar(); } },
            #[cfg(unix)]
            Aviso::OrquestaDe(pid, n, a, tx) => { let _ = tx.send(self.orquestar_desde(pid, &n, &a)); }
            Aviso::Orquesta(id, n, a, tx) => { let _ = tx.send(self.orquestar(id, &n, &a)); }
            Aviso::Listado(id, v) => { if let Some(c) = self.charla(id) { c.listado(v); } self.repintar(); }
            Aviso::Consumo(k, r) => self.llega_consumo(k, r),
            Aviso::Gastado(v) => { self.consumo.gastado = v; self.repintar(); }
            Aviso::Modelos(k, v) => self.llegan_modelos(k, v),
            Aviso::Adjuntos(id, r, t) => self.adjuntos(id, r, t),
            Aviso::FotoCharla(id, p, im) => { if let Some(c) = self.charla(id) { c.v.poner_foto(p.clone(), im); } self.repasar_lupa(&p); self.repintar(); }
            Aviso::FotoLupa(p, im) => self.poner_lupa(&p, im),
            Aviso::Retira(id) => self.retirar_pedido(id),
            Aviso::Conecta(a, r) => self.llega_conexion(a, r),
            Aviso::Baul(n, r) => self.llega_baul(n, *r),
            Aviso::Config => self.releer_cfg(),
            Aviso::Mural(r, w, h) => {
                self.mural.ocupado = false;
                match r { Ok(v) => { self.mural.listo = Some((std::sync::Arc::new(v), w, h)); self.mural.error = None; } Err(e) => { self.mural.listo = None; self.mural.error = Some(e); } }
                self.repintar();
            }
            Aviso::Mini(p, v) => { self.mural.minis.insert(p, Some(std::sync::Arc::new(v))); self.repintar(); }
            Aviso::CarpetaMemoria(r) => self.carpeta_memoria(r),
            Aviso::Foto(r) => { match r { Ok(p) => self.poner_foto(&p), Err(e) => self.mural.error = Some(e) } self.repintar(); }
            Aviso::Oscuro(o) => if self.oscuro != o { self.oscuro = o; self.poner_tema(); self.repintar(); },
            Aviso::Portapapeles(t) => self.copiar(t),
            Aviso::Exportado(c, r) => self.exportado(c, r),
            Aviso::Archivos(q, r) => self.archivos_listos(q, r),
            Aviso::Suelta(v, x, y, propio) => { let k = self.win.as_ref().map_or(1.0, |w| w.v.scale_factor()) as f32; self.soltado(v, Some((x * k, y * k)), propio); }
            Aviso::Mensaje(id, t) => {
                let ve = self.enfocada && self.pestanas[self.activa].visibles().contains(&id);
                if !ve && self.paneles.get(&id).is_some_and(|p| p.agente.is_none()) { let (n, c) = (self.titulo(id), corta(&self.cwd(id))); self.avisar(id, None, n, c, t, Tipo::Termino); }
            }
            Aviso::ComandoIniciado(id) => {
                if let Some(p) = self.paneles.get_mut(&id) {
                    p.revisar = 4;
                    let h = &mut self.historia[p.shell as usize];
                    if let Some(b) = p.viva.as_ref().and_then(|t| t.comun.estado.lock().bloques.back().map(|b| b.cmd.clone())) {
                        if !b.is_empty() && !b.contains('\n') { h.retain(|x| *x != b); h.push(b); }
                    }
                }
                self.puertos_en(2500);
                self.latir(250);
            }
            Aviso::Carpeta(id) => {
                let d = self.cwd(id);
                if let Some(p) = self.paneles.get_mut(&id) { let antes = std::mem::replace(&mut p.cwd, d); self.seguir_carpeta(id, &antes); }
            }
            Aviso::ComandoTerminado(id) => {
                if let Some(p) = self.paneles.get_mut(&id) && std::mem::take(&mut p.viene_agente) { self.repintar(); }
                self.termino_en(id);
                let u = self.paneles.get(&id).and_then(|p| p.viva.as_ref()).and_then(|t| { let e = t.comun.estado.lock(); let n = e.bloques.len(); let b = e.bloques.back()?; Some((b.cmd.clone(), b.cwd.clone(), b.salida, if n > 1 { e.bloques[n - 2].cmd.clone() } else { String::new() })) });
                if let (Some((c, d, s, p)), Some(n)) = (u, self.paneles.get(&id).map(|p| p.shell as usize)) { self.memoria[n].anotar(&c, &d, s, &p); }
                // Un comando largo que terminó mientras mirabas otra cosa.
                let ve = self.enfocada && self.pestanas.get(self.activa).is_some_and(|p| p.visibles().contains(&id));
                if !ve && self.paneles.get(&id).is_some_and(|p| p.agente.is_none()) {
                    let u = self.paneles.get(&id).and_then(|p| p.viva.as_ref()).and_then(|t| { let e = t.comun.estado.lock(); let b = e.bloques.back()?; Some((b.cmd.lines().next().unwrap_or("").to_string(), corta(&b.cwd), b.dur?.as_millis() as u64, b.salida)) });
                    if let Some((c, d, ms, s)) = u.filter(|u| u.2 >= self.cfg.comando_largo as u64 * 1000 && u.3 != 130) { self.avisar(id, None, c, d, avisos::texto_comando(ms, s), if s == 0 { Tipo::Termino } else { Tipo::Error }); }
                }
                self.mirar_git();
                self.puertos_en(400);
                self.latir(20);
                if self.modo_archivos && self.barra { self.situar_arbol(true); }
                self.guardar();
            }
            Aviso::Indice(i) => { self.indice = *i; self.indexando = false; if self.panel_de(Propia::Limites).is_some() { self.contar_gastado(); } if self.panel_de(Propia::Uso).is_some() { let (d, f) = self.uso.as_ref().map(|u| (u.dias, u.filtro)).unwrap_or((30, None)); self.resumir(d, f); } self.repintar(); }
            Aviso::Marcas(v) => self.llegan_marcas(v),
            Aviso::Puertos(v) => self.llegan_puertos(v),
            Aviso::Historia(s, b) => self.sumar_historia(s, &b),
            Aviso::Definido(id, r, l, n, v, xy) => self.llega_definicion(id, r, l, n, v, xy),
            Aviso::Estados(e, t) => self.llegan_estados(*e, t),
            Aviso::Git(d, r, n) => {
                let otra = std::mem::take(&mut self.repo_pide).1;
                // Tras un commit, o si un agente toca algo, lo abierto vuelve a preguntar qué líneas cambiaron.
                if self.repo.0 == d && self.repo.1.is_some() && self.repo.1 != r { for v in self.paneles.values_mut().filter_map(|p| p.vista.as_mut()).filter(|v| v.commit.is_none() && matches!(v.cont, crate::visor::Contenido::Texto(_))) { v.git_viejo = true; v.recargar(); } }
                if self.repo.0 == d && (self.repo.1 != r || self.node != n) { self.repo.1 = r; self.node = n; self.repintar(); }
                if otra || self.repo.0 != d { self.mirar_repo(self.repo.0.clone()); }
            }
            Aviso::IrDesdeAviso(id, ficha) => {
                if let (Some(f), Some(w)) = (ficha, &self.win) { avisos::al_frente(&w.v, f); }
                if id == avisos::CONFIG { self.accion(Accion::VerAjustes, el); } else if id != avisos::ARCHIVOS { self.ir_a(id); }
            }
            Aviso::Vista(crate::parche::ASOMA, n, p) => { if let Some(a) = &mut self.asoma { a.v.recibir(n, *p, crate::parche::ASOMA, &self.proxy); self.repintar(); } }
            Aviso::Vista(id, n, p) => { if let Some(v) = self.paneles.get_mut(&id).and_then(|p| p.vista.as_mut()) { v.recibir(n, *p, id, &self.proxy); self.repintar(); } }
            Aviso::Resumen(r) => { if self.panel_de(Propia::Uso).is_some() { self.uso = Some(*r); self.repintar(); } }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        match e {
            WindowEvent::RedrawRequested => {
                self.pintar();
                if !self.pintado { self.pintado = true; if std::env::var_os("TLU_TIEMPO").is_some() { eprintln!("primer cuadro: {:?}", self.inicio.elapsed()); } }
            }
            WindowEvent::CloseRequested => self.pedir_cierre(Cierre::Todo, el),
            WindowEvent::Resized(_) if self.minimizada() => {}
            WindowEvent::Resized(t) => {
                if let Some(w) = &self.win { self.geo = ((t.width, t.height), w.v.is_maximized()); }
                if let Some(w) = &mut self.win { w.entera = true; }
                if let Some(w) = self.win.as_ref().filter(|w| !w.v.is_maximized() && w.v.fullscreen().is_none()) { let t = t.to_logical::<u32>(w.v.scale_factor()); self.normal = Some((t.width, t.height)); }
                self.repintar();
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => { self.g = Some(Grafico::new(&self.cfg, scale_factor as f32)); self.repintar(); }
            WindowEvent::ThemeChanged(_) => self.mirar_sistema(),
            WindowEvent::ModifiersChanged(m) => { self.mods = m.state();
                let habia = self.paneles.values().any(|p| p.vista.as_ref().is_some_and(|v| v.apunta.is_some()));
                let hay = self.mirar_palabra();
                if let Some(w) = self.win.as_ref().filter(|_| hay != habia) { w.v.set_cursor(if hay { CursorIcon::Pointer } else { CursorIcon::Text }); }
                if self.en_enlace.is_some() { if let Some(w) = &self.win { w.v.set_cursor(if self.mods.control_key() { CursorIcon::Pointer } else { CursorIcon::Text }); } self.repintar(); } }
            WindowEvent::Focused(f) => {
                self.enfocada = f;
                if !f { self.guardar_nota(); }
                // Al volver de una suspensión, el reloj del programa no se enteró del rato que pasó.
                self.vigilar_baul();
                if f { self.mirar_instalados(); self.mirar_sistema(); self.puertos_en(300); self.mirar_git(); self.notas.de_vuelta(); self.mirar_externos(); self.al_enfocar(); }
                if let Some(t) = self.panel().and_then(|p| p.viva.as_ref()) { if t.term.lock().mode().contains(TermMode::FOCUS_IN_OUT) { t.escribir(if f { b"\x1b[I" } else { b"\x1b[O" }); } }
                self.repintar();
            }
            // Una prueba con guion no debe recibir lo que estés escribiendo.
            #[cfg(feature = "pruebas")]
            WindowEvent::KeyboardInput { .. } if std::env::var_os("TLU_GUION").is_some() => {}
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } if event.state == ElementState::Pressed => {
                let (k, b, t) = (event.logical_key.clone(), event.key_without_modifiers(), event.text.clone());
                self.repite = event.repeat;
                self.tecla(&k, &b, t.as_deref(), el);
                self.repite = false;
            }
            WindowEvent::CursorMoved { position: p, .. } => self.mover(p.x as f32, p.y as f32),
            WindowEvent::CursorLeft { .. } => { if self.arrastre == Arrastre::Nada { self.raton = (-1.0, -1.0); self.sobre = usize::MAX; self.repintar(); } }
            WindowEvent::MouseInput { state, button, .. } => self.boton(state == ElementState::Pressed, button, el),
            WindowEvent::MouseWheel { delta, .. } => {
                let ch = self.g.as_ref().map(|g| g.celda.1).unwrap_or(17) as f32;
                self.girar(match delta { MouseScrollDelta::LineDelta(_, y) => y * 3.0, MouseScrollDelta::PixelDelta(p) => p.y as f32 / ch });
            }
            // En Windows llegan de uno en uno, justo al terminar el arrastre.
            WindowEvent::DroppedFile(p) => { let propio = devuelto(&self.sacando.0, self.sacando.1.elapsed(), &p); let d = self.win.as_ref().and_then(|w| crate::sistema::raton(&w.v)); self.soltado(vec![p], d, propio); }
            _ => {}
        }
    }
}
/// ¿Es uno de los que se acaban de arrastrar desde aquí? Pasado un momento, lo mismo ya viene de otro programa.
fn devuelto(sacados: &[PathBuf], hace: Duration, p: &Path) -> bool { hace < Duration::from_secs(1) && sacados.iter().any(|x| x == p) }
impl App {
    fn leer_historia(&mut self) {
        for s in crate::shell::TODAS {
            let p = match s {
                Shell::Bash if cfg!(unix) => home().join(".bash_history"),
                Shell::GitBash if cfg!(windows) => home().join(".bash_history"),
                Shell::PowerShell if cfg!(windows) => PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Windows\PowerShell\PSReadLine\ConsoleHost_history.txt"),
                _ => continue,
            };
            self.sumar_historia(s, &std::fs::read(p).unwrap_or_default());
        }
    }
    /// Agrega un historial leído del disco delante de lo que se usó en esta sesión.
    fn sumar_historia(&mut self, s: Shell, b: &[u8]) {
        let h = &mut self.historia[s as usize];
        let t = String::from_utf8_lossy(b);
        let mut vistos = std::collections::HashSet::new();
        let nuevos = std::mem::take(h);
        *h = t.lines().rev().filter(|l| l.len() < 400 && !l.starts_with('#') && vistos.insert(*l)).take(3000).map(String::from).collect();
        h.reverse();
        // Lo de esta sesión es lo más reciente: no se repite más arriba.
        h.retain(|x| !nuevos.contains(x));
        h.extend(nuevos);
    }
}
