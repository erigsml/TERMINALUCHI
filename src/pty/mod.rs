//! La conexión con la shell: un pty en Linux, ConPTY en Windows.
//!
//! `Pty` se queda en la ventana (cambiar de tamaño, despertar, cerrar) y `Lazo` corre en el hilo de lectura.
use crate::shell::Shell;
use crate::terminal::Medida;
use std::path::Path;

#[cfg(unix)]
mod linux;
#[cfg(unix)]
pub use linux::{Lazo, Pty, abrir};
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{Lazo, Pty, abrir};

#[cfg_attr(unix, allow(dead_code))]
pub struct Pedido<'a> {
    pub shell: Shell,
    /// Programa a ejecutar en lugar de la shell.
    pub programa: Option<&'a [String]>,
    pub cwd: &'a Path,
    pub medida: Medida,
    pub celda: (i32, i32),
    pub clave: &'a str,
    /// Shell que se queda cargada, esperando a que se abra una pestaña. Solo en Linux.
    #[cfg_attr(windows, allow(dead_code))]
    pub reserva: bool,
}

/// Variables que la shell no debe heredar: el rastro de la terminal o del agente que nos abrió.
pub fn sobra(k: &str) -> bool {
    k.starts_with("WARP") || k.starts_with("CLAUDE") || k.starts_with("VTE_") || k.starts_with("KONSOLE") || k.starts_with("ANTIGRAVITY_")
        || matches!(k, "COLORFGBG" | "WINDOWID" | "TMUX" | "AI_AGENT" | "NO_COLOR" | "TERM_SESSION_ID")
}
/// Cómo se presenta la terminal ante los programas.
const ENTORNO: [(&str, &str); 4] = [("TERM", "xterm-256color"), ("COLORTERM", "truecolor"), ("TERM_PROGRAM", "terminaluchi"), ("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION"))];
