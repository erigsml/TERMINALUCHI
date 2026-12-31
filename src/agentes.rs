//! Agentes que Terminaluchi reconoce. Para sumar otro basta con agregar una entrada en `AGENTES`.
use crate::iconos::Icono;
use serde::Deserialize;
use std::path::PathBuf;

pub struct Agente {
    pub nombre: &'static str,
    /// Nombres del ejecutable con que aparece en el sistema; el primero es el que se lanza.
    pub bins: &'static [&'static str],
    pub icono: Icono,
    pub color: u32,
    /// Cómo retomar una sesión anterior, si se sabe.
    pub retomar: Option<&'static str>,
}
pub const CLAUDE: u8 = 0;
pub const ANTIGRAVITY: u8 = 1;
pub const GROK: u8 = 5;
pub const AGENTES: &[Agente] = &[
    Agente { nombre: "Claude Code", bins: &["claude"], icono: Icono::Claude, color: 0xd97757, retomar: Some("claude --resume {}") },
    Agente { nombre: "Antigravity", bins: &["agy", "antigravity"], icono: Icono::Antigravity, color: 0x5b9dff, retomar: Some("agy --conversation {}") },
    Agente { nombre: "Copilot", bins: &["copilot"], icono: Icono::Copilot, color: 0xc9c9cf, retomar: None },
    Agente { nombre: "Codex", bins: &["codex"], icono: Icono::Codex, color: 0xe8e8ea, retomar: Some("codex resume {}") },
    Agente { nombre: "Gemini", bins: &["gemini"], icono: Icono::Gemini, color: 0x7aa7ff, retomar: None },
    Agente { nombre: "Grok", bins: &["grok"], icono: Icono::Grok, color: 0xe8e8ea, retomar: Some("grok --resume {}") },
    Agente { nombre: "Cursor", bins: &["cursor-agent"], icono: Icono::Cursor, color: 0xe8e8ea, retomar: None },
    Agente { nombre: "opencode", bins: &["opencode"], icono: Icono::OpenCode, color: 0xe8e8ea, retomar: None },
];

/// Dónde está un programa: en el PATH o en las rutas habituales, que al abrir desde el menú pueden faltar.
/// El color de un agente que se vea en este tema: los casi blancos desaparecen en uno claro.
pub fn visible(c: u32, t: &crate::tema::Tema) -> u32 {
    let luz = |c: u32| (c >> 16 & 255) + (c >> 8 & 255) + (c & 255);
    if matches!(c, 0xe8e8ea | 0xc9c9cf) && luz(t.fondo) > 420 { t.texto } else { c }
}
pub fn ruta(bin: &str) -> Option<PathBuf> {
    let h = crate::config::home();
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    dirs.extend([".local/bin", ".npm-global/bin", ".bun/bin", ".cargo/bin", ".grok/bin", ".opencode/bin", "bin"].map(|d| h.join(d)));
    if cfg!(windows) { dirs.extend(["agy/bin", "Programs/OpenAI/Codex/bin", "Microsoft/WinGet/Links"].map(|d| h.join("AppData/Local").join(d))); }
    // En Windows, el archivo sin extensión que deja npm es para otras shells.
    dirs.iter().find_map(|d| if cfg!(windows) { ["exe", "cmd"].iter().map(|e| d.join(format!("{bin}.{e}"))).find(|p| p.is_file()) } else { Some(d.join(bin)).filter(|p| p.is_file()) })
}
/// Agentes instalados en este equipo. Grok deja también un `cursor-agent` que es él mismo: ese no cuenta.
pub fn instalados() -> Vec<u8> { distintos(AGENTES.iter().enumerate().filter_map(|(i, a)| Some((i as u8, std::fs::canonicalize(ruta(a.bins[0])?).ok()?)))) }
fn distintos(v: impl Iterator<Item = (u8, PathBuf)>) -> Vec<u8> { let mut vistos = vec![]; v.filter(|(_, p)| !vistos.contains(p) && { vistos.push(p.clone()); true }).map(|a| a.0).collect() }

/// ¿La pantalla cambia sin que nadie la toque? Hay agentes que se redibujan al pasarles el ratón o al volver a la
/// ventana: con eso no empiezan a trabajar, pero tampoco dejan de hacerlo si ya estaban en ello.
fn se_mueve_sola(ahora: u64, salida: u64, tecla: u64, toque: u64, trabajaba: bool) -> bool {
    ahora.saturating_sub(salida) < 1600 && salida > tecla + 400 && (trabajaba || salida > toque + 400)
}
/// ¿Qué agente es este proceso?
pub fn reconocer(pid: i32) -> Option<u8> {
    let (comm, args) = crate::sistema::proceso(pid)?;
    de_proceso(&comm, &args)
}
pub fn de_proceso(comm: &str, args: &[String]) -> Option<u8> {
    use crate::sistema::base;
    // Instalado con npm, el programa de Claude se llama `claude.exe` también en Linux.
    let comm = comm.trim_end_matches(".exe");
    let es = |n: &str| AGENTES.iter().position(|a| a.bins.contains(&n)).map(|i| i as u8);
    let prog = args.first().map(|a| base(a)).unwrap_or("");
    es(comm).or_else(|| es(prog)).or_else(|| {
        // `node /ruta/al/agente`
        if !matches!(prog, "node" | "bun" | "deno" | "python3") { return None; }
        let a = args.get(1)?;
        es(base(a).trim_end_matches(".js")).or_else(|| {
            // Los que instala npm en Windows: `node …\\@openai\\codex\\bin\\index.js`. Manda el paquete más cercano al archivo.
            if !cfg!(windows) || !a.contains("node_modules") { return None; }
            a.rsplit(['/', '\\']).find_map(|p| es(p.trim_end_matches("-code").trim_end_matches("-cli")))
        })
    })
}

/// ¿Esa orden abre un agente? «cd web && claude --resume …» también.
pub fn es_orden(o: &str) -> bool {
    o.split(['&', ';', '\n']).filter_map(|p| p.split_whitespace().next()).any(|p| { let b = crate::sistema::base(p).trim_end_matches(".exe"); AGENTES.iter().any(|a| a.bins.contains(&b)) })
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Situacion { Trabajando, Espera, Listo }

#[derive(Clone, Debug)]
pub struct Vivo {
    pub agente: u8,
    pub pid: i32,
    pub sit: Situacion,
    pub nombre: String,
    pub detalle: String,
    pub sesion: Option<String>,
    pub desde: u64,
    /// Los subagentes de Claude, y los agentes que cualquiera levantó con un comando.
    pub subs: Vec<crate::subagentes::Sub>,
    visto: u64,
    /// Donde se abrió la sesión de Claude: con ella se encuentra su conversación.
    carpeta: String,
    /// Con `claude attach`, el proceso que trabaja de verdad. `Some(None)`: ya se miró y no es el caso.
    pub fondo: Option<Option<i32>>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FichaClaude { pub pid: i32, pub session_id: String, pub cwd: String, pub name: Option<String>, pub status: Option<String>, pub status_updated_at: Option<u64>, /** `bg`: la abrió alguien con `claude --bg` y no tiene ventana. */ pub kind: Option<String>, pub job_id: Option<String> }
impl FichaClaude {
    /// Con qué se abre una que trabaja en segundo plano. Termina escrito en la shell: solo caracteres inofensivos.
    pub fn fondo(&self) -> Option<&str> { self.job_id.as_deref().filter(|j| self.kind.as_deref() == Some("bg") && !j.is_empty() && j.chars().all(|c| c.is_ascii_alphanumeric())) }
}

pub fn ficha_claude(pid: i32) -> Option<FichaClaude> {
    serde_json::from_slice(&std::fs::read(crate::config::home().join(format!(".claude/sessions/{pid}.json"))).ok()?).ok()
}
/// Sesiones de Claude abiertas ahora mismo en cualquier terminal del equipo.
pub fn claudes_abiertos() -> Vec<FichaClaude> {
    let Ok(d) = std::fs::read_dir(crate::config::home().join(".claude/sessions")) else { return vec![] };
    d.flatten().filter_map(|f| f.path().file_name()?.to_str()?.strip_suffix(".json")?.parse::<i32>().ok())
        .filter(|&p| reconocer(p) == Some(CLAUDE)).filter_map(ficha_claude).collect()
}

/// La sesión en segundo plano que se está viendo en esta terminal con `claude attach`.
fn adjunta(pid: i32) -> Option<i32> {
    let (_, a) = crate::sistema::proceso(pid)?;
    let q = a.get(a.iter().position(|x| x == "attach")? + 1)?;
    claudes_abiertos().into_iter().find(|f| f.fondo().is_some_and(|j| j == q) || f.name.as_ref() == Some(q)).map(|f| f.pid)
}

/// `grok --resume <sesión>`, `agy --conversation <sesión>`.
fn retomada(a: &[String]) -> Option<String> { a.get(a.iter().position(|x| x == "--resume" || x == "--conversation")? + 1).filter(|s| !s.starts_with('-')).cloned() }

/// Quita del título los símbolos de «cargando» que ponen los agentes.
pub fn limpiar_titulo(t: &str) -> &str {
    t.trim_start_matches(|c: char| !c.is_alphanumeric() && !matches!(c, '~' | '/' | '¿' | '¡' | '(' | '[' | '"' | '.')).trim()
}

impl Vivo {
    pub fn nuevo(agente: u8, pid: i32) -> Self {
        Vivo { agente, pid, sit: Situacion::Listo, nombre: String::new(), detalle: String::new(), sesion: None, desde: crate::terminal::ahora_ms(), subs: vec![], visto: 0, carpeta: String::new(), fondo: None }
    }
    /// Mientras trabaje alguno que levantó, no ha terminado, aunque él ya esté esperando.
    pub fn a_la_vista(&self) -> Situacion { if self.sit == Situacion::Listo && self.subs.iter().any(|s| s.vivo && s.de.is_some()) { Situacion::Trabajando } else { self.sit } }
    /// Actualiza el estado; devuelve `true` si algo cambió.
    pub fn refrescar(&mut self, titulo: &str, ultima_salida: u64, ultima_tecla: u64, toque: u64) -> bool {
        let antes = (self.sit, self.nombre.clone(), self.detalle.clone(), self.sesion.clone());
        let ahora = crate::terminal::ahora_ms();
        let t = limpiar_titulo(titulo);
        if !t.is_empty() && !t.eq_ignore_ascii_case(AGENTES[self.agente as usize].nombre) { self.nombre = t.into(); }
        let (mut sit, mut otros) = (None, false);
        if self.agente == CLAUDE {
            let propia = ficha_claude(self.pid);
            if propia.is_none() && self.fondo.is_none() { self.fondo = Some(adjunta(self.pid)); }
            if let Some(f) = propia.or_else(|| ficha_claude(self.fondo.flatten()?)) {
                if let Some(n) = f.name.filter(|n| !n.is_empty()) { self.nombre = n; }
                sit = f.status.as_deref().map(|s| match s { "busy" | "shell" => Situacion::Trabajando, "idle" => Situacion::Listo, _ => Situacion::Espera });
                if let Some(d) = f.status_updated_at { self.desde = d; }
                if !f.session_id.is_empty() {
                    if sit == Some(Situacion::Trabajando) { self.leer_detalle(&f.cwd, &f.session_id); }
                    // Otra sesión en la misma terminal: los de antes ya no son suyos.
                    if self.sesion.as_ref().is_some_and(|s| *s != f.session_id) { self.subs.clear(); }
                    otros = crate::subagentes::mirar(&transcripciones(&f.cwd).join(&f.session_id).join("subagents"), &mut self.subs);
                    (self.sesion, self.carpeta) = (Some(f.session_id), f.cwd);
                }
            }
        } else if matches!(self.agente, ANTIGRAVITY | GROK) && self.sesion.is_none() {
            // La conversación más reciente de esta carpeta, si empezó después de abrir el agente.
            let cwd = crate::sistema::carpeta(self.pid);
            let v = if self.agente == GROK { crate::uso::grok(Some(&cwd)) } else { crate::uso::antigravity() };
            // Si se abrió retomando una, es esa.
            self.sesion = crate::sistema::proceso(self.pid).and_then(|(_, a)| retomada(&a)).or_else(|| v.into_iter().filter(|s| s.cwd == cwd && s.t >= self.desde).max_by_key(|s| s.t).map(|s| s.id)
                // Un chat en esta misma carpeta también usa a este agente, y esa no es la de la terminal.
                .filter(|id| !crate::charla::recientes(usize::MAX).iter().any(|c| c.sesiones().any(|s| s == id))));
        }
        let charla = self.sesion.as_ref().filter(|_| self.agente == CLAUDE).map(|s| transcripciones(&self.carpeta).join(format!("{s}.jsonl")));
        otros |= crate::encargos::mirar(self.fondo.flatten().unwrap_or(self.pid), charla.as_deref(), &mut self.subs);
        // Los demás: si la pantalla se mueve sola (sin que tú escribas), está trabajando.
        let sit = sit.unwrap_or(if se_mueve_sola(ahora, ultima_salida, ultima_tecla, toque, self.sit == Situacion::Trabajando) { Situacion::Trabajando } else { Situacion::Listo });
        if sit != self.sit { if self.agente != CLAUDE { self.desde = ahora; } self.sit = sit; }
        if self.sit != Situacion::Trabajando { self.detalle.clear(); }
        otros || antes != (self.sit, self.nombre.clone(), self.detalle.clone(), self.sesion.clone())
    }

    /// Último paso que dio Claude, sacado del final de su transcripción.
    fn leer_detalle(&mut self, cwd: &str, sid: &str) {
        use std::io::{Read, Seek, SeekFrom};
        let Ok(mut f) = std::fs::File::open(transcripciones(cwd).join(format!("{sid}.jsonl"))) else { return };
        let n = f.metadata().map(|m| m.len()).unwrap_or(0);
        if n == self.visto { return; }
        self.visto = n;
        let _ = f.seek(SeekFrom::Start(n.saturating_sub(48 << 10)));
        let mut b = Vec::new();
        if f.take(48 << 10).read_to_end(&mut b).is_err() { return; }
        for l in b.split(|&c| c == b'\n').rev() {
            if memchr::memmem::find(l, b"\"tool_use\"").is_none() { continue; }
            let Ok(v) = serde_json::from_slice::<serde_json::Value>(l) else { continue };
            let Some(u) = v["message"]["content"].as_array().and_then(|a| a.iter().rev().find(|x| x["type"] == "tool_use")) else { continue };
            self.detalle = paso(u);
            return;
        }
    }
}
/// Carpeta donde Claude guarda las conversaciones de `cwd`.
fn transcripciones(cwd: &str) -> PathBuf {
    let dir: String = cwd.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    crate::config::home().join(".claude/projects").join(dir)
}
/// Un uso de herramienta, contado en pocas palabras.
fn paso(u: &serde_json::Value) -> String {
    let i = &u["input"];
    let arch = i["file_path"].as_str().map(|p| p.rsplit(['/', std::path::MAIN_SEPARATOR]).next().unwrap_or(p).to_string());
    match u["name"].as_str().unwrap_or("") {
        "Edit" | "Write" | "NotebookEdit" => format!("Escribiendo {}", arch.unwrap_or_default()),
        "Read" => format!("Leyendo {}", arch.unwrap_or_default()),
        _ if i["description"].is_string() => i["description"].as_str().unwrap().into(),
        "WebSearch" | "WebFetch" => "Buscando en la web".into(),
        o => o.rsplit("__").next().unwrap_or(o).into(),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn un_programa_con_dos_nombres_es_uno() {
        let v = [(CLAUDE, "/a/claude"), (GROK, "/a/agent-host"), (6, "/a/agent-host"), (7, "/a/opencode")];
        assert_eq!(distintos(v.into_iter().map(|(a, p)| (a, p.into()))), [CLAUDE, GROK, 7]);
    }
    #[test]
    fn reconoce_agentes() {
        let r = |c: &str, a: &[&str]| de_proceso(c, &a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(r("claude", &["claude"]), Some(CLAUDE));
        assert_eq!(r("claude.exe", &["claude bg-spare", "--bg-spare"]), Some(CLAUDE));
        assert_eq!(r("node", &["node", "/usr/lib/bin/codex.js"]), Some(3));
        assert_eq!(r("node", &["node", "/x/servidor.js"]), None);
        assert_eq!(r("bash", &["bash", "claude"]), None);
        #[cfg(windows)]
        {
            assert_eq!(r("node", &[r"C:\Program Files\nodejs\node.exe", r"C:\Users\a\npm\node_modules\@anthropic-ai\claude-code\cli.js"]), Some(CLAUDE));
            assert_eq!(r("node", &["node.exe", r"C:\a\node_modules\@google\gemini-cli\dist\index.js"]), Some(4));
            assert_eq!(r("claude", &[r"C:\Users\a\.local\bin\claude.exe"]), Some(CLAUDE));
            assert_eq!(r("node", &["node.exe", r"C:\claude\servidor.js"]), None);
        }
    }
}

#[cfg(test)]
mod pruebas_trabajo {
    use super::se_mueve_sola;
    #[test]
    fn el_raton_no_es_trabajo() {
        // Quieto, y se redibuja 20 ms después de pasarle el ratón.
        assert!(!se_mueve_sola(10_100, 10_020, 0, 10_000, false));
        // Escribe solo, también si el último toque fue hace rato.
        assert!(se_mueve_sola(10_100, 10_020, 5_000, 9_000, false));
        // Ya trabajaba: mover el ratón encima no lo da por terminado; callarse, sí.
        assert!(se_mueve_sola(10_100, 10_020, 5_000, 10_000, true));
        assert!(!se_mueve_sola(12_000, 10_020, 5_000, 10_000, true));
    }
    #[test]
    fn ordenes_que_abren_un_agente() {
        for o in ["claude", "claude --resume abc", "cd web && claude", "/usr/bin/opencode run"] { assert!(super::es_orden(o), "{o}"); }
        for o in ["npm run dev", "cat claude", "echo hola; ls", ""] { assert!(!super::es_orden(o), "{o}"); }
    }
}
