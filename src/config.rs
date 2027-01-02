//! Configuración: ~/.config/terminaluchi/config.toml (formato simple `clave = valor`).
//! Todo sale de la tabla `OPCIONES`: la pantalla de Ajustes, el archivo de ejemplo y la revisión de errores.
use std::path::PathBuf;
use std::sync::OnceLock;

#[derive(Clone)]
pub struct Config {
    pub zoom: f32,
    pub fuente: String,
    pub fuente_ui: String,
    pub tamano: f32,
    pub alto_linea: f32,
    pub tema: String,
    pub tema_sistema: bool,
    pub tema_claro: String,
    pub tema_oscuro: String,
    /// `tema` (la foto que traiga el tema), `ninguno` o la ruta de una foto.
    pub fondo: String,
    pub fondo_intensidad: f32,
    pub fondo_desenfoque: f32,
    pub fondo_contraste: bool,
    pub cursor: String,
    pub respira: bool,
    pub historial: f32,
    pub rueda: f32,
    pub copiar_al_seleccionar: bool,
    pub clic_central: bool,
    /// Shell de las terminales nuevas. Solo se elige en Windows.
    pub shell: String,
    /// Tener siempre una shell cargada para la próxima terminal.
    pub reserva: bool,
    pub etiquetas: bool,
    pub sugerencias: bool,
    pub menu_flecha: bool,
    pub menu_tab: bool,
    pub nueva_pestana: String,
    pub carpeta_nueva: String,
    pub atenuar: bool,
    pub foco_raton: bool,
    pub avisos: bool,
    pub avisos_comandos: bool,
    pub comando_largo: f32,
    pub avisos_escritorio: bool,
    /// `terminal` o `chat`.
    pub empezar: String,
    /// La bienvenida en cada arranque, no solo en el primero.
    pub bienvenida: bool,
    /// El chat: tamaño y ancho en pantalla, y cómo trabaja.
    pub chat_tamano: f32,
    pub chat_ancho: f32,
    pub chat_enviar: String,
    /// `preguntar`, `cambios`, `auto` o `todo`.
    pub chat_permisos: String,
    pub chat_aparte: bool,
    pub chat_limpiar: bool,
    pub chat_limites: bool,
    pub chat_contexto: f32,
    pub chat_minutos: f32,
    pub chat_navegador: bool,
    /// Los mods de Claude Code que se cargan en las terminales.
    pub mod_lectura: bool,
    pub mod_colores: String,
    pub mod_fotos: bool,
    pub mod_uso: bool,
    pub mod_contexto: bool,
    /// Las notas que comparten todos los agentes, y dónde están: `propia` o una ruta.
    pub memoria: bool,
    pub memoria_carpeta: String,
    pub memoria_indice: f32,
    /// Dictar con el micrófono: beta, apagado de fábrica.
    pub dictado: bool,
    pub dictado_idioma: String,
    pub dictado_modelo: String,
    pub dictado_microfono: String,
    /// Pulir lo dictado con una IA: apagado de fábrica. La llave es solo el nombre de su ficha en el Baúl.
    pub dictado_pulir: bool,
    pub dictado_pulir_proveedor: String,
    pub dictado_pulir_direccion: String,
    pub dictado_pulir_llave: String,
    pub dictado_pulir_modelo: String,
    pub dictado_pulir_modo: String,
    pub restaurar: bool,
    pub confirmar: bool,
    /// Minutos sin usar el Baúl para que se cierre solo.
    pub baul_minutos: f32,
    pub atajos: crate::atajos::Atajos,
    /// No sale del archivo: se cambia arrastrando el borde y se guarda con las pestañas.
    pub ancho_barra: f32,
    /// Lo que no se entendió del archivo: número de línea y explicación.
    pub errores: Vec<(usize, String)>,
}
impl Default for Config {
    fn default() -> Self {
        Config {
            zoom: 100.0, fuente: "JetBrains Mono".into(), fuente_ui: "Inter".into(), tamano: 13.0, alto_linea: 1.0,
            tema: "Medianoche".into(), tema_sistema: false, tema_claro: "Claro".into(), tema_oscuro: "Medianoche".into(), cursor: "barra".into(), respira: true,
            fondo: "tema".into(), fondo_intensidad: 30.0, fondo_desenfoque: 0.0, fondo_contraste: true,
            historial: 5000.0, rueda: 3.0, copiar_al_seleccionar: false, clic_central: true, shell: "powershell".into(), reserva: true,
            etiquetas: true, sugerencias: true, menu_flecha: true, menu_tab: true,
            nueva_pestana: "al_lado".into(), carpeta_nueva: "actual".into(), atenuar: false, foco_raton: false,
            avisos: true, avisos_comandos: true, comando_largo: 20.0, avisos_escritorio: true, empezar: "terminal".into(), bienvenida: false, chat_tamano: 100.0, chat_ancho: 760.0, chat_enviar: "intro".into(), chat_permisos: "preguntar".into(), chat_aparte: false, chat_limpiar: true, chat_limites: true, chat_contexto: 48_000.0, chat_minutos: 5.0, chat_navegador: false, mod_lectura: true, mod_colores: "dracula".into(), mod_fotos: true, mod_uso: true, mod_contexto: true, memoria: true, memoria_carpeta: "propia".into(), memoria_indice: 4000.0, restaurar: true, confirmar: true, baul_minutos: 10.0,
            dictado: false, dictado_idioma: "es".into(), dictado_modelo: crate::dictado::POR_IDIOMA.into(), dictado_microfono: crate::dictado::DEL_SISTEMA.into(),
            dictado_pulir: false, dictado_pulir_proveedor: String::new(), dictado_pulir_direccion: String::new(), dictado_pulir_llave: String::new(), dictado_pulir_modelo: String::new(), dictado_pulir_modo: "corregir".into(),
            atajos: Default::default(), ancho_barra: 236.0, errores: vec![],
        }
    }
}
/// Los valores de fábrica.
pub fn fabrica() -> &'static Config { static D: OnceLock<Config> = OnceLock::new(); D.get_or_init(Config::default) }

pub enum Dato<'a> { Si(&'a bool), Num(&'a f32), Txt(&'a str) }
enum DatoMut<'a> { Si(&'a mut bool), Num(&'a mut f32), Txt(&'a mut String) }
macro_rules! datos {
    ($($n:ident $t:ident),* $(,)?) => { impl Config {
        pub fn dato(&self, k: &str) -> Option<Dato<'_>> { match k { $(stringify!($n) => Some(Dato::$t(&self.$n)),)* _ => None } }
        fn dato_mut(&mut self, k: &str) -> Option<DatoMut<'_>> { match k { $(stringify!($n) => Some(DatoMut::$t(&mut self.$n)),)* _ => None } }
    } }
}
datos!(dictado Si, dictado_idioma Txt, dictado_modelo Txt, dictado_microfono Txt, dictado_pulir Si, dictado_pulir_proveedor Txt, dictado_pulir_direccion Txt, dictado_pulir_llave Txt, dictado_pulir_modelo Txt, dictado_pulir_modo Txt, zoom Num, fuente Txt, fuente_ui Txt, tamano Num, alto_linea Num, tema Txt, tema_sistema Si, tema_claro Txt, tema_oscuro Txt, cursor Txt, respira Si,
    fondo Txt, fondo_intensidad Num, fondo_desenfoque Num, fondo_contraste Si,
    historial Num, rueda Num, copiar_al_seleccionar Si, clic_central Si, shell Txt, reserva Si, etiquetas Si, sugerencias Si, menu_flecha Si, menu_tab Si, nueva_pestana Txt, carpeta_nueva Txt,
    atenuar Si, foco_raton Si, avisos Si, avisos_comandos Si, comando_largo Num, avisos_escritorio Si, empezar Txt, bienvenida Si, chat_tamano Num, chat_ancho Num, chat_enviar Txt, chat_permisos Txt, chat_aparte Si, chat_limpiar Si, chat_limites Si, chat_contexto Num, chat_minutos Num, chat_navegador Si, mod_lectura Si, mod_colores Txt, mod_fotos Si, mod_uso Si, mod_contexto Si, memoria Si, memoria_carpeta Txt, memoria_indice Num, restaurar Si, confirmar Si, baul_minutos Num);

pub enum Tipo {
    Si,
    Num { min: f32, max: f32, paso: f32, unidad: &'static str },
    /// (valor en el archivo, nombre que se ve)
    Elige(&'static [(&'static str, &'static str)]),
    /// Número con control deslizante.
    Riel { min: f32, max: f32, unidad: &'static str },
    Fuente,
    Tema,
    Foto,
    Carpeta,
    Microfono,
    Idioma,
    Modelo,
    /// No sale como fila: se cambia en la tarjeta de su grupo. Puede ir vacía.
    Oculta,
}
pub struct Opcion { pub clave: &'static str, pub sec: u8, pub grupo: &'static str, pub nombre: &'static str, pub detalle: &'static str, pub tipo: Tipo }

pub const SECCIONES: [(&str, &str); 8] = [
    ("Apariencia", "Tema, foto de fondo, letra y cursor"),
    ("General", "Avisos y qué pasa al abrir y al cerrar"),
    ("Terminal", "Historial, sugerencias y portapapeles"),
    ("Pestañas y paneles", "Dónde se abren y cómo se enfocan"),
    ("Chat", "Cómo se ve, qué puede hacer sin preguntar y las tareas aparte"),
    ("Claude Code", "Mejoras para leerlo en la terminal. Encender o apagar vale desde la próxima que abras"),
    ("Atajos", "Haz clic en uno y presiona la combinación nueva. Suprimir lo quita y Esc cancela."),
    ("Acerca de", "Versión y archivos"),
];
pub const ATAJOS: u8 = 6;
pub const ACERCA: u8 = 7;

const fn op(sec: u8, grupo: &'static str, clave: &'static str, nombre: &'static str, detalle: &'static str, tipo: Tipo) -> Opcion { Opcion { clave, sec, grupo, nombre, detalle, tipo } }
const fn num(min: f32, max: f32, paso: f32, unidad: &'static str) -> Tipo { Tipo::Num { min, max, paso, unidad } }
#[rustfmt::skip]
pub static OPCIONES: &[Opcion] = &[
    op(0, "Tema", "tema", "Tema", "También sirven los temas .yaml de Warp en la carpeta temas", Tipo::Tema),
    op(0, "Tema", "tema_sistema", "Seguir al sistema", "Cambia solo entre claro y oscuro, según tu escritorio", Tipo::Si),
    op(0, "Tema", "tema_claro", "Tema claro", "Cuando el sistema está en claro", Tipo::Tema),
    op(0, "Tema", "tema_oscuro", "Tema oscuro", "Cuando el sistema está en oscuro", Tipo::Tema),
    op(0, "Foto de fondo", "fondo", "Foto de fondo", "Una tuya o la que traiga el tema. También puedes soltarla aquí", Tipo::Foto),
    op(0, "Foto de fondo", "fondo_intensidad", "Intensidad", "Cuánto se ve la foto", Tipo::Riel { min: 0.0, max: 100.0, unidad: " %" }),
    op(0, "Foto de fondo", "fondo_desenfoque", "Desenfoque", "Suaviza los detalles para que no distraigan", Tipo::Riel { min: 0.0, max: 40.0, unidad: "" }),
    op(0, "Foto de fondo", "fondo_contraste", "Proteger la lectura", "Baja el brillo de la foto donde haría falta para leer bien el texto", Tipo::Si),
    op(0, "Tamaño y letra", "zoom", "Zoom", "Agranda toda la ventana. También con Ctrl + y Ctrl −", num(50.0, 200.0, 10.0, " %")),
    op(0, "Tamaño y letra", "tamano", "Tamaño del texto de la terminal", "Solo el texto de la terminal, sin tocar lo demás", num(7.0, 40.0, 1.0, "")),
    op(0, "Tamaño y letra", "alto_linea", "Alto de línea", "Más aire entre las líneas de la terminal", num(0.8, 2.0, 0.05, "×")),
    op(0, "Tamaño y letra", "fuente", "Letra de la terminal", "Una de ancho fijo instalada en tu equipo", Tipo::Fuente),
    op(0, "Tamaño y letra", "fuente_ui", "Letra de la interfaz", "La de pestañas, menús y ajustes", Tipo::Fuente),
    op(0, "Cursor", "cursor", "Forma del cursor", "Algunos programas usan la suya", Tipo::Elige(&[("barra", "Barra"), ("bloque", "Bloque"), ("linea", "Línea")])),
    op(0, "Cursor", "respira", "Cursor animado", "Se encoge hacia el centro y vuelve cuando dejas de escribir", Tipo::Si),
    op(1, "Avisos", "avisos", "Agentes", "Cuando uno termina o te espera y no lo estás viendo", Tipo::Si),
    op(1, "Avisos", "avisos_comandos", "Comandos largos", "Cuando acaba uno que no estás viendo, bien o mal", Tipo::Si),
    op(1, "Avisos", "comando_largo", "Se considera largo desde", "Los más cortos no avisan", num(5.0, 600.0, 5.0, " s")),
    op(1, "Avisos", "avisos_escritorio", "Avisos del escritorio", "Cuando estás en otra ventana. Apagado, quedan solo en la campanita", Tipo::Si),
    op(1, "Al abrir y cerrar", "empezar", "Empezar con", "Lo que abre una pestaña nueva. La otra sigue en el botón +", Tipo::Elige(&[("terminal", "Terminal"), ("chat", "Chat")])),
    op(1, "Al abrir y cerrar", "bienvenida", "Bienvenida al abrir", "Por dónde empezar y lo que puedes hacer. Si no, sale solo la primera vez", Tipo::Si),
    op(1, "Al abrir y cerrar", "restaurar", "Volver a abrir las pestañas", "Recupera pestañas, carpetas y sesiones de la última vez", Tipo::Si),
    op(1, "Al abrir y cerrar", "confirmar", "Preguntar antes de cerrar", "Si hay comandos o agentes en marcha, te los muestra", Tipo::Si),
    op(1, "Dictado por voz (beta)", "dictado", "Dictar con el micrófono", "Aparece abajo, para la terminal y el chat. Escribe lo que dices, sin enviarlo", Tipo::Si),
    op(1, "Dictado por voz (beta)", "dictado_idioma", "Idioma", "Uno por dictado. Las palabras en otro idioma pueden salir mal", Tipo::Idioma),
    op(1, "Dictado por voz (beta)", "dictado_microfono", "Micrófono", "El que te va a escuchar", Tipo::Microfono),
    op(1, "Dictado por voz (beta)", "dictado_pulir", "Pulir con IA", "Antes de escribirlo, un modelo de tu cuenta lo corrige o lo reescribe. Se le envía el texto, no el audio", Tipo::Si),
    op(1, "Dictado por voz (beta)", "dictado_pulir_proveedor", "Proveedor para pulir", "", Tipo::Oculta),
    op(1, "Dictado por voz (beta)", "dictado_pulir_direccion", "Dirección, si el proveedor es «otro»", "", Tipo::Oculta),
    op(1, "Dictado por voz (beta)", "dictado_pulir_llave", "Nombre de la API key en el Baúl. Se elige en Ajustes", "", Tipo::Oculta),
    op(1, "Dictado por voz (beta)", "dictado_pulir_modelo", "Modelo para pulir", "", Tipo::Oculta),
    op(1, "Dictado por voz (beta)", "dictado_pulir_modo", "Modo de pulir", "", Tipo::Oculta),
    op(1, "Dictado por voz (beta)", "dictado_modelo", "Modelos", "Se bajan una vez de Hugging Face y trabajan en esta PC: tu voz no se envía. Al dictar usan unos 100 MB de RAM", Tipo::Modelo),
    op(1, "Baúl", "baul_minutos", "Cerrar el Baúl después de", "Minutos sin usarlo. Para abrirlo otra vez pide la clave maestra. La API key de pulir el dictado sigue lista", num(1.0, 120.0, 1.0, " min")),
    op(2, "Mientras escribes", "etiquetas", "Etiquetas en el prompt", "Node, carpeta, rama y cambios; clic en la carpeta para ir a otra", Tipo::Si),
    op(2, "Mientras escribes", "sugerencias", "Sugerencia en gris", "Completa con tu historial; se acepta con → o Tab", Tipo::Si),
    op(2, "Mientras escribes", "menu_flecha", "Historial con ↑", "Abre la lista de comandos. Apagado, ↑ hace lo de siempre en tu shell", Tipo::Si),
    op(2, "Mientras escribes", "menu_tab", "Menú con Tab", "Muestra las opciones con su descripción. Apagado, completa tu shell", Tipo::Si),
    op(2, "Historial", "historial", "Líneas que recuerda", "Las que puedes ver hacia arriba en cada terminal. Más líneas, más memoria", num(100.0, 100_000.0, 1000.0, "")),
    op(2, "Historial", "rueda", "Velocidad de la rueda", "Líneas que avanza cada paso", num(1.0, 15.0, 1.0, "")),
    op(2, "Portapapeles", "copiar_al_seleccionar", "Copiar al seleccionar", "Lo que marcas con el ratón queda copiado", Tipo::Si),
    op(2, "Portapapeles", "clic_central", "Pegar con el clic central", "Pega lo último que seleccionaste", Tipo::Si),
    op(2, "Shell", "shell", "Shell de siempre", "Con la que se abren las terminales nuevas", Tipo::Elige(&[("powershell", "PowerShell"), ("gitbash", "Git Bash"), ("wsl", "WSL")])),
    op(2, "Shell", "reserva", "Tener una terminal lista", "La próxima se abre al instante. Ocupa la memoria de una shell más; con Git Bash y WSL no se usa", Tipo::Si),
    op(3, "Pestañas", "nueva_pestana", "Dónde se abre la nueva", "Al lado de la actual o después de todas", Tipo::Elige(&[("al_lado", "Al lado"), ("al_final", "Al final")])),
    op(3, "Pestañas", "carpeta_nueva", "Carpeta de la nueva", "En la que estás o en tu carpeta personal", Tipo::Elige(&[("actual", "La actual"), ("inicio", "La personal")])),
    op(3, "Paneles", "atenuar", "Atenuar paneles", "Apaga un poco los que no estás usando", Tipo::Si),
    op(3, "Paneles", "foco_raton", "Enfocar al pasar el ratón", "Escribes en el panel que tengas debajo, sin hacer clic", Tipo::Si),
    op(4, "Cómo se ve", "chat_tamano", "Tamaño del chat", "Agranda o achica solo el chat", num(80.0, 160.0, 5.0, " %")),
    op(4, "Cómo se ve", "chat_ancho", "Ancho de lectura", "Lo máximo que se estira la columna de la conversación", num(560.0, 1600.0, 40.0, "")),
    op(4, "Cómo se ve", "chat_limites", "Mostrar el consumo", "Debajo del campo: contexto usado y lo que queda de tu suscripción", Tipo::Si),
    op(4, "Al escribir", "chat_enviar", "Enviar con", "La otra combinación hace un salto de línea", Tipo::Elige(&[("intro", "Intro"), ("ctrl_intro", "Ctrl+Intro")])),
    op(4, "Permisos", "chat_permisos", "Chats nuevos", "Cuánto hace el agente sin preguntarte. En cada chat se cambia debajo del campo", Tipo::Elige(&[("preguntar", "Pregunta"), ("cambios", "Cambios"), ("auto", "Automático"), ("todo", "Total")])),
    op(4, "Tareas", "chat_aparte", "Empezar en una copia aparte", "Los chats nuevos trabajan en su propio worktree de git, sin tocar tu carpeta", Tipo::Si),
    op(4, "Tareas", "chat_limpiar", "Borrar la copia al unir", "Cuando aceptas una tarea, quita su copia y su rama, que ya no hacen falta", Tipo::Si),
    op(4, "Agentes", "chat_contexto", "Contexto al cambiar de agente", "Letras de la conversación que recibe el nuevo. Más letras, más consumo", num(8000.0, 200_000.0, 8000.0, "")),
    op(4, "Agentes", "chat_navegador", "Claude puede usar tu Chrome", "Con la extensión Claude in Chrome, y con tus sesiones abiertas. Vale desde el próximo chat", Tipo::Si),
    op(4, "Agentes", "chat_minutos", "Apagar el agente después de", "Minutos sin usarlo. Libera memoria; al escribirle sigue donde iba", num(1.0, 120.0, 1.0, " min")),
    op(4, "Memoria", "memoria", "Memoria compartida", "Lo que le enseñas a un agente lo saben todos. Se ve y se edita en la página Memoria", Tipo::Si),
    op(4, "Memoria", "memoria_carpeta", "Carpeta", "Notas .md que también se abren en Obsidian. Si ya tiene cosas, se usa una carpeta propia dentro", Tipo::Carpeta),
    op(4, "Memoria", "memoria_indice", "Lo que recibe cada agente", "Letras del índice al empezar. Las notas enteras las lee solo cuando las necesita", num(1000.0, 20_000.0, 1000.0, "")),
    op(5, "Mods", "mod_lectura", "Lectura clara", "Colores y una línea fina antes de la respuesta final. Cuánto tardó cada turno se ve con Ctrl+O", Tipo::Si),
    op(5, "Mods", "mod_colores", "Colores", "Los de Lectura clara. Cambian al momento, sin reabrir nada", Tipo::Elige(&[("dracula", "Dracula"), ("vscode", "VS Code"), ("onedark", "One Dark"), ("monokai", "Monokai"), ("tokyo", "Tokyo Night"), ("suave", "Suave")])),
    op(5, "Mods", "mod_fotos", "Ver las fotos pegadas", "Pasa el ratón por [Image #1] y se abre. Pide la pantalla completa de Claude Code. De midudev", Tipo::Si),
    op(5, "Mods", "mod_uso", "Uso de tu suscripción", "Abajo a la derecha: lo gastado en 5 horas y en la semana. De midudev", Tipo::Si),
    op(5, "Mods", "mod_contexto", "Contexto de la conversación", "Encima de donde escribes: cuánto va lleno. Amarillo desde 50 %, rojo desde 75 %. De midudev", Tipo::Si),
];
/// Las que valen en este sistema.
pub fn opciones() -> impl Iterator<Item = &'static Opcion> { OPCIONES.iter().filter(|o| cfg!(windows) || o.clave != "shell") }
pub fn opcion(k: &str) -> Option<&'static Opcion> { OPCIONES.iter().find(|o| o.clave == k) }

pub fn home() -> PathBuf {
    if cfg!(windows) { return PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_else(|| "C:\\".into())); }
    PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| "/".into()))
}
fn xdg(var: &str, def: &str) -> PathBuf {
    // En Windows todo va en %LOCALAPPDATA%\Terminaluchi, menos la configuración, que está donde en Linux.
    if let Some(d) = crate::sistema::datos_locales().filter(|_| def != ".config") {
        let p = d.join("Terminaluchi").join(if def == ".cache" { "cache" } else { "datos" });
        let _ = std::fs::create_dir_all(&p);
        return p;
    }
    let p = std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(def)).join("terminaluchi");
    let _ = std::fs::create_dir_all(&p);
    p
}
pub fn dir_config() -> PathBuf { xdg("XDG_CONFIG_HOME", ".config") }
pub fn dir_cache() -> PathBuf { xdg("XDG_CACHE_HOME", ".cache") }
pub fn dir_estado() -> PathBuf { xdg("XDG_STATE_HOME", ".local/state") }
pub fn dir_datos() -> PathBuf { xdg("XDG_DATA_HOME", ".local/share") }

/// `~/algo` en su ruta completa.
pub fn expandir(p: &str) -> PathBuf { match p.strip_prefix("~/") { Some(r) => home().join(r), None => PathBuf::from(p) } }
pub fn ruta() -> PathBuf { dir_config().join("config.toml") }

const CABEZA: &str = "# Terminaluchi. Todo esto también se cambia desde Ajustes (Ctrl+,).\n# Al guardar este archivo, los cambios se aplican al momento.\n";

impl Config {
    pub fn cargar() -> Self {
        let _ = std::fs::create_dir_all(crate::tema::dir_temas());
        match std::fs::read_to_string(ruta()) {
            Ok(t) => Self::leer(&t),
            Err(e) => {
                if e.kind() == std::io::ErrorKind::NotFound { let _ = std::fs::write(ruta(), ejemplo("")); return Self::default(); }
                Config { errores: vec![(0, "no se pudo leer el archivo".into())], ..Self::default() }
            }
        }
    }
    pub fn leer(txt: &str) -> Self {
        let mut c = Self::default();
        let mut vistas = vec![];
        for (n, l) in txt.lines().enumerate() {
            let l = l.trim().trim_start_matches('\u{feff}');
            if l.is_empty() || l.starts_with('#') { continue; }
            let Some((k, v)) = l.split_once('=') else { c.errores.push((n + 1, "falta el «=»".into())); continue };
            let (k, v) = (k.trim(), v.trim());
            // Con comillas se toma lo que hay dentro; sin comillas, hasta el comentario.
            let v = match v.chars().next().filter(|q| matches!(q, '"' | '\'')) {
                Some(q) => match v[1..].split_once(q) { Some((d, _)) => d, None => { c.errores.push((n + 1, format!("a «{k}» le falta cerrar las comillas"))); continue } },
                None => v.split('#').next().unwrap_or("").trim(),
            };
            // Antes era sí o no.
            let (k, v) = match (k, v) { ("chat_editar", "true") => ("chat_permisos", "cambios"), ("chat_editar", _) | ("empezar", "preguntar") => continue, q => q };
            let r = match k.strip_prefix("atajo.") {
                Some(a) => if c.atajos.poner(a, v) { Ok(()) } else { Err(format!("no existe el atajo «{a}»")) },
                None => c.poner(k, v),
            };
            if let Err(e) = r { c.errores.push((n + 1, e)); }
            vistas.push(k);
        }
        // Antes un solo ajuste apagaba los dos tipos de aviso.
        if !c.avisos && !vistas.contains(&"avisos_comandos") { c.avisos_comandos = false; }
        c
    }
    /// Cambia una opción si el valor sirve; si no, dice por qué y la deja como estaba.
    pub fn poner(&mut self, k: &str, v: &str) -> Result<(), String> {
        let Some(o) = opcion(k) else { return Err(format!("no existe la opción «{k}»")) };
        match (&o.tipo, self.dato_mut(k)) {
            (Tipo::Si, Some(DatoMut::Si(d))) => *d = match v { "true" => true, "false" => false, _ => return Err(format!("«{k}» solo acepta true o false")) },
            (Tipo::Num { min, max, .. } | Tipo::Riel { min, max, .. }, Some(DatoMut::Num(d))) => {
                let Some(x) = v.parse::<f32>().ok().filter(|x| x.is_finite()) else { return Err(format!("«{k}» tiene que ser un número")) };
                *d = x.clamp(*min, *max);
                if *d != x { return Err(format!("«{k}» va de {min} a {max}; se usa {d}")); }
            }
            (Tipo::Elige(v2), Some(DatoMut::Txt(d))) => {
                if !v2.iter().any(|x| x.0 == v) { return Err(format!("«{k}» puede ser {}", v2.iter().map(|x| x.0).collect::<Vec<_>>().join(", "))); }
                *d = v.into();
            }
            (Tipo::Idioma, Some(_)) if !crate::dictado::es_idioma(v) => return Err(format!("«{k}» tiene que ser el código de un idioma, como es")),
            (q, Some(DatoMut::Txt(d))) => { if v.is_empty() && !matches!(q, Tipo::Oculta) || v.contains(['"', '\n']) { return Err(format!("«{k}» está vacío o no es válido")); } *d = v.into(); }
            _ => return Err(format!("no se puede cambiar «{k}»")),
        }
        Ok(())
    }
    /// El valor tal como va en el archivo.
    pub fn escrito(&self, k: &str) -> String {
        match self.dato(k) { Some(Dato::Si(b)) => b.to_string(), Some(Dato::Num(n)) => n.to_string(), Some(Dato::Txt(t)) => format!("\"{t}\""), None => String::new() }
    }
}

/// Las opciones que faltan en `txt`, por secciones. Si ya hay algo escrito van comentadas, para no cambiar nada.
fn ejemplo(txt: &str) -> String {
    let tiene = |k: &str| txt.lines().any(|l| l.trim_start_matches(['#', ' ']).split_once('=').is_some_and(|(a, _)| a.trim() == k));
    let nuevo = txt.is_empty();
    let mut r = String::from(if nuevo { CABEZA } else { txt });
    let mut sec = u8::MAX;
    for o in opciones().filter(|o| !tiene(o.clave)) {
        if sec != o.sec { sec = o.sec; if !r.ends_with('\n') { r.push('\n'); } r += &format!("\n# ── {} ──\n", SECCIONES[sec as usize].0); }
        let vale = match &o.tipo { Tipo::Elige(v) => format!(": {}", v.iter().map(|x| x.0).collect::<Vec<_>>().join(", ")), Tipo::Num { min, max, .. } | Tipo::Riel { min, max, .. } => format!(" ({min} a {max})"), Tipo::Foto => ": tema, ninguno o la ruta de una foto".into(), Tipo::Carpeta => ": propia o una ruta completa".into(), Tipo::Idioma => ": es, en, fr…".into(), Tipo::Modelo => ": por_idioma o el archivo de uno".into(), _ => String::new() };
        r += &format!("{}{} = {}  # {}{vale}\n", if nuevo { "" } else { "# " }, o.clave, fabrica().escrito(o.clave), o.nombre);
    }
    r
}
/// Antes de abrir el archivo, le agrega las opciones nuevas como comentarios para que se vea todo lo que hay.
pub fn completar() {
    let Ok(t) = std::fs::read_to_string(ruta()) else { return };
    let n = ejemplo(&t);
    if n != t { escribir(&n); }
}
/// Si config.toml es un enlace a otro sitio (dotfiles), se escribe en el de verdad.
fn escribir(t: &str) { let p = ruta(); crate::uso::guardar(&p.canonicalize().unwrap_or(p), t.as_bytes()); }

/// Cambia una sola clave de config.toml respetando el resto del archivo y sus comentarios.
pub fn guardar_clave(clave: &str, valor: &str) {
    // Si existe pero no se puede leer, mejor no tocarlo: escribir lo borraría.
    let txt = match std::fs::read_to_string(ruta()) { Ok(t) => t, Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(), Err(_) => return };
    escribir(&con_clave(&txt, clave, valor));
}
fn con_clave(txt: &str, clave: &str, valor: &str) -> String {
    let mut hecho = false;
    let mut v: Vec<String> = txt.lines().map(|l| {
        if l.split_once('=').is_some_and(|(k, _)| k.trim() == clave) {
            hecho = true;
            let com = l.split_once(" #").filter(|(a, _)| a.matches('"').count() % 2 == 0).map(|(_, c)| format!("  #{c}")).unwrap_or_default();
            format!("{clave} = {valor}{com}")
        } else { l.into() }
    }).collect();
    if !hecho {
        // Si estaba comentada como ejemplo, se activa ahí mismo.
        let n = format!("{clave} = {valor}");
        match v.iter().position(|l| l.strip_prefix("# ").and_then(|l| l.split_once('=')).is_some_and(|(k, _)| k.trim_end() == clave)) {
            Some(i) => { let com = v[i].split_once("  # ").map(|(_, c)| format!("  # {c}")).unwrap_or_default(); v[i] = n + &com; }
            None => v.push(n),
        }
    }
    v.join("\n") + "\n"
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn opciones_completas() {
        let mut c = Config::default();
        for o in OPCIONES {
            assert!(c.dato(o.clave).is_some(), "{}", o.clave);
            let v = c.escrito(o.clave);
            assert_eq!(c.poner(o.clave, v.trim_matches('"')), Ok(()), "{}", o.clave);
            assert_eq!(c.escrito(o.clave), v);
            assert!((o.sec as usize) < SECCIONES.len());
        }
        // El archivo de ejemplo se entiende entero y deja todo como viene de fábrica.
        let c = Config::leer(&ejemplo(""));
        assert_eq!(c.errores, vec![]);
        for o in OPCIONES { assert_eq!(c.escrito(o.clave), fabrica().escrito(o.clave)); }
    }
    #[test]
    fn errores_con_su_linea() {
        let c = Config::leer("# hola\ntamano = 12  # letra\nzoom = 900\ncursor = \"x\"\nnada\nraro = 1\navisos = si\ntema = \"Nord\natajo.nope = \"a\"\natajo.barra = \"ctrl+b\"\n");
        assert_eq!(c.errores.iter().map(|e| e.0).collect::<Vec<_>>(), [3, 4, 5, 6, 7, 8, 9]);
        assert_eq!((c.tamano, c.zoom, c.cursor.as_str(), c.avisos), (12.0, 200.0, "barra", true));
        assert_eq!(c.tema, "Medianoche");
        // El ajuste viejo apagaba también los comandos largos.
        assert!(!Config::leer("avisos = false").avisos_comandos);
        assert!(Config::leer("avisos = false\navisos_comandos = true").avisos_comandos);
    }
    #[test]
    fn se_respeta_lo_escrito() {
        let t = "# mío\ntamano = 12  # letra\ntema = \"Nord\"\n";
        let e = ejemplo(t);
        assert!(e.starts_with(t));
        let (a, b) = (Config::leer(t), Config::leer(&e));
        for o in OPCIONES { assert_eq!(a.escrito(o.clave), b.escrito(o.clave), "{}", o.clave); }
        assert_eq!(ejemplo(&e), e);
        assert_eq!(con_clave(t, "tamano", "15"), "# mío\ntamano = 15  # letra\ntema = \"Nord\"\n");
        // La comentada se activa en su sitio, sin repetirse.
        let z = con_clave(&e, "zoom", "120");
        assert_eq!(z.lines().filter(|l| l.contains("zoom =")).count(), 1);
        assert_eq!(Config::leer(&z).zoom, 120.0);
    }
}
