//! Terminaluchi: una terminal ligera para trabajar con agentes.
// En Windows, que no abra además una ventana de consola.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod agentes;
mod ajustes;
mod app;
mod archivos;
mod atajos;
mod cajas;
mod carril;
mod charla;
mod conectar;
mod config;
mod espacios;
mod estados;
mod etiquetas;
mod definir;
mod dictado;
mod dibujo;
mod fuentes;
mod gestor;
mod iconos;
mod interfaz;
mod lector;
mod lienzo;
mod lupa;
mod memoria;
mod mods;
mod mural;
#[cfg(unix)]
mod navegador;
mod avisos;
mod baul;
mod bienvenida;
mod boveda;
mod procesos;
mod proyectos;
#[cfg(windows)]
mod puente;
mod pulir;
mod pty;
mod shell;
mod sistema;
mod editar;
mod encargos;
mod enlazar;
mod paneles;
mod parche;
mod pedidos;
mod subagentes;
mod sugerir;
mod teclas;
mod tema;
mod terminal;
mod tinta;
mod uso;
mod visor;

/// Archivos que la terminal necesita en disco; se escriben solo si cambiaron.
fn preparar() {
    let pon = |n: &str, b: &[u8]| { let p = config::dir_datos().join(n); if std::fs::read(&p).ok().as_deref() != Some(b) { let _ = std::fs::write(p, b); } };
    pon("integracion.bash", include_bytes!("../shell/integracion.bash"));
    if cfg!(windows) { pon("integracion.ps1", include_bytes!("../shell/integracion.ps1")); }
    mods::preparar();
}

/// Windows devuelve `\\?\C:\x` al resolver una ruta: se deja como la escribiría cualquiera.
fn sin_prefijo(p: std::path::PathBuf) -> std::path::PathBuf {
    match p.to_str().and_then(|s| s.strip_prefix(r"\\?\")) { Some(r) if r.as_bytes().get(1) == Some(&b':') => r.into(), _ => p }
}

fn main() {
    let inicio = std::time::Instant::now();
    sistema::preparar();
    let arg = std::env::args().nth(1);
    match arg.as_deref() {
        Some("--version" | "-V") => { println!("terminaluchi {}", env!("CARGO_PKG_VERSION")); return; }
        Some("--help" | "-h") => { println!("Uso: terminaluchi [carpeta]\n     terminaluchi baul    API keys del Baúl para tus agentes\n     terminaluchi memoria    la memoria compartida, para los agentes del chat\n\nConfiguración: ~/.config/terminaluchi/config.toml"); return; }
        Some("chat-mcp") => return charla::orquesta::servir(),
        Some("dictar") => std::process::exit(dictado::correr(&std::env::args().skip(2).collect::<Vec<_>>())),
        Some("memoria") => std::process::exit(memoria::agentes::correr(&std::env::args().skip(2).collect::<Vec<_>>())),
        Some("baul") => std::process::exit(pedidos::correr(&std::env::args().skip(2).collect::<Vec<_>>())),
        _ => {}
    }
    let carpeta = arg.and_then(|a| std::fs::canonicalize(a).ok()).filter(|p| p.is_dir()).map(sin_prefijo);
    preparar();
    let el = winit::event_loop::EventLoop::<terminal::Aviso>::with_user_event().build().expect("no hay escritorio gráfico disponible");
    let mut a = app::App::new(el.create_proxy(), inicio, carpeta);
    let _ = el.run_app(&mut a);
}
