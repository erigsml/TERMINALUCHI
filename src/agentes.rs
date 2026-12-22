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
pub const AGENTES: &[Agente] = &[
    Agente { nombre: "Claude Code", bins: &["claude"], icono: Icono::Claude, color: 0xd97757, retomar: Some("claude --resume {}") },
    Agente { nombre: "Antigravity", bins: &["agy", "antigravity"], icono: Icono::Antigravity, color: 0x5b9dff, retomar: Some("agy --conversation {}") },
    Agente { nombre: "Copilot", bins: &["copilot"], icono: Icono::Copilot, color: 0xc9c9cf, retomar: None },
    Agente { nombre: "Codex", bins: &["codex"], icono: Icono::Codex, color: 0xe8e8ea, retomar: Some("codex resume {}") },
    Agente { nombre: "Gemini", bins: &["gemini"], icono: Icono::Gemini, color: 0x7aa7ff, retomar: None },
    Agente { nombre: "Grok", bins: &["grok"], icono: Icono::Grok, color: 0xe8e8ea, retomar: None },
    Agente { nombre: "Cursor", bins: &["cursor-agent"], icono: Icono::Cursor, color: 0xe8e8ea, retomar: None },
    Agente { nombre: "opencode", bins: &["opencode"], icono: Icono::OpenCode, color: 0xe8e8ea, retomar: None },
];

/// Agentes instalados en este equipo (se busca una vez en el PATH y en las rutas habituales).
pub fn instalados() -> Vec<u8> {
    let h = crate::config::home();
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    dirs.extend([".local/bin", ".npm-global/bin", ".bun/bin", ".cargo/bin"].map(|d| h.join(d)));
    AGENTES.iter().enumerate().filter(|(_, a)| dirs.iter().any(|d| d.join(a.bins[0]).exists())).map(|(i, _)| i as u8).collect()
}

/// ¿Qué agente es este proceso?
pub fn reconocer(pid: i32) -> Option<u8> {
    let b = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let args: Vec<String> = b.split(|&c| c == 0).take(2).map(|a| String::from_utf8_lossy(a).rsplit('/').next().unwrap_or("").to_string()).collect();
    let comm = std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
    let es = |n: &str| AGENTES.iter().position(|a| a.bins.contains(&n)).map(|i| i as u8);
    es(comm.trim()).or_else(|| es(args.first()?)).or_else(|| {
        // `node /ruta/al/agente`
        if matches!(args[0].as_str(), "node" | "bun" | "deno" | "python3") { es(args.get(1)?.trim_end_matches(".js")) } else { None }
    })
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
    visto: u64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FichaClaude { pub pid: i32, pub session_id: String, pub cwd: String, pub name: Option<String>, pub status: Option<String>, pub status_updated_at: Option<u64> }

pub fn ficha_claude(pid: i32) -> Option<FichaClaude> {
    serde_json::from_slice(&std::fs::read(crate::config::home().join(format!(".claude/sessions/{pid}.json"))).ok()?).ok()
}
/// Sesiones de Claude abiertas ahora mismo en cualquier terminal del equipo.
pub fn claudes_abiertos() -> Vec<FichaClaude> {
    let Ok(d) = std::fs::read_dir(crate::config::home().join(".claude/sessions")) else { return vec![] };
    d.flatten().filter_map(|f| f.path().file_name()?.to_str()?.strip_suffix(".json")?.parse::<i32>().ok())
        .filter(|&p| reconocer(p) == Some(CLAUDE)).filter_map(ficha_claude).collect()
}

/// Quita del título los símbolos de «cargando» que ponen los agentes.
pub fn limpiar_titulo(t: &str) -> &str {
    t.trim_start_matches(|c: char| !c.is_alphanumeric() && !matches!(c, '~' | '/' | '¿' | '¡' | '(' | '[' | '"' | '.')).trim()
}

impl Vivo {
    pub fn nuevo(agente: u8, pid: i32) -> Self {
        Vivo { agente, pid, sit: Situacion::Listo, nombre: String::new(), detalle: String::new(), sesion: None, desde: crate::terminal::ahora_ms(), visto: 0 }
    }
    /// Actualiza el estado; devuelve `true` si algo cambió.
    pub fn refrescar(&mut self, titulo: &str, ultima_salida: u64, ultima_tecla: u64) -> bool {
        let antes = (self.sit, self.nombre.clone(), self.detalle.clone(), self.sesion.clone());
        let ahora = crate::terminal::ahora_ms();
        let t = limpiar_titulo(titulo);
        if !t.is_empty() && !t.eq_ignore_ascii_case(AGENTES[self.agente as usize].nombre) { self.nombre = t.into(); }
        let mut sit = None;
        if self.agente == CLAUDE {
            if let Some(f) = ficha_claude(self.pid) {
                if let Some(n) = f.name.filter(|n| !n.is_empty()) { self.nombre = n; }
                sit = f.status.as_deref().map(|s| match s { "busy" | "shell" => Situacion::Trabajando, "idle" => Situacion::Listo, _ => Situacion::Espera });
                if let Some(d) = f.status_updated_at { self.desde = d; }
                if !f.session_id.is_empty() {
                    if sit == Some(Situacion::Trabajando) { self.leer_detalle(&f.cwd, &f.session_id); }
                    self.sesion = Some(f.session_id);
                }
            }
        } else if self.agente == ANTIGRAVITY && self.sesion.is_none() {
            // La conversación más reciente de esta carpeta, si empezó después de abrir el agente.
            let cwd = std::fs::read_link(format!("/proc/{}/cwd", self.pid)).unwrap_or_default();
            self.sesion = crate::uso::antigravity().into_iter().filter(|s| s.cwd == cwd && s.t >= self.desde).max_by_key(|s| s.t).map(|s| s.id);
        }
        // Los demás: si la pantalla se mueve sola (sin que tú escribas), está trabajando.
        let sit = sit.unwrap_or(if ahora.saturating_sub(ultima_salida) < 1600 && ultima_salida > ultima_tecla + 400 { Situacion::Trabajando } else { Situacion::Listo });
        if sit != self.sit { if self.agente != CLAUDE { self.desde = ahora; } self.sit = sit; }
        if self.sit != Situacion::Trabajando { self.detalle.clear(); }
        antes != (self.sit, self.nombre.clone(), self.detalle.clone(), self.sesion.clone())
    }

    /// Último paso que dio Claude, sacado del final de su transcripción.
    fn leer_detalle(&mut self, cwd: &str, sid: &str) {
        use std::io::{Read, Seek, SeekFrom};
        let dir: String = cwd.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        let Ok(mut f) = std::fs::File::open(crate::config::home().join(".claude/projects").join(dir).join(format!("{sid}.jsonl"))) else { return };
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
            let i = &u["input"];
            let arch = i["file_path"].as_str().map(|p| p.rsplit('/').next().unwrap_or(p).to_string());
            self.detalle = match u["name"].as_str().unwrap_or("") {
                "Edit" | "Write" | "NotebookEdit" => format!("Escribiendo {}", arch.unwrap_or_default()),
                "Read" => format!("Leyendo {}", arch.unwrap_or_default()),
                _ if i["description"].is_string() => i["description"].as_str().unwrap().into(),
                "WebSearch" | "WebFetch" => "Buscando en la web".into(),
                o => o.rsplit("__").next().unwrap_or(o).into(),
            };
            return;
        }
    }
}
