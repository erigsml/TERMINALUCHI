//! Terminaluchi: una terminal ligera para trabajar con agentes.
mod agentes;
mod app;
mod archivos;
mod atajos;
mod cajas;
mod config;
mod espacios;
mod fuentes;
mod iconos;
mod interfaz;
mod lienzo;
mod avisos;
mod procesos;
mod proyectos;
mod editar;
mod parche;
mod sugerir;
mod teclas;
mod tema;
mod terminal;
mod uso;
mod visor;

/// Archivos que la terminal necesita en disco; se escriben solo si cambiaron.
fn preparar() {
    let p = config::dir_datos().join("integracion.bash");
    let b = include_bytes!("../shell/integracion.bash");
    if std::fs::read(&p).ok().as_deref() != Some(b) { let _ = std::fs::write(p, b); }
}

fn main() {
    let inicio = std::time::Instant::now();
    // Pocas arenas de malloc: con tantos hilos pequeños se desperdicia memoria.
    unsafe { libc::mallopt(libc::M_ARENA_MAX, 2); }
    let arg = std::env::args().nth(1);
    match arg.as_deref() {
        Some("--version" | "-V") => { println!("terminaluchi {}", env!("CARGO_PKG_VERSION")); return; }
        Some("--help" | "-h") => { println!("Uso: terminaluchi [carpeta]\n\nConfiguración: ~/.config/terminaluchi/config.toml"); return; }
        _ => {}
    }
    let carpeta = arg.and_then(|a| std::fs::canonicalize(a).ok()).filter(|p| p.is_dir());
    preparar();
    let el = winit::event_loop::EventLoop::<terminal::Aviso>::with_user_event().build().expect("no hay escritorio gráfico disponible");
    let mut a = app::App::new(el.create_proxy(), inicio, carpeta);
    let _ = el.run_app(&mut a);
}
