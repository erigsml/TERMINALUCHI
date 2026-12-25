//! Avisos del escritorio de Linux, con clic que lleva a la sesión.
use crate::terminal::{Aviso, Proxy};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering::Relaxed};

/// Aviso que sigue en pantalla: su número y el proceso que espera el clic.
static ESCRITORIO: AtomicU32 = AtomicU32::new(0);
static ESPERANDO: AtomicI32 = AtomicI32::new(0);

pub fn mostrar(prox: Proxy, panel: u32, titulo: String, cuerpo: String, icono: Option<std::path::PathBuf>) {
    let _ = std::thread::Builder::new().name("aviso".into()).spawn(move || {
        let previo = ESPERANDO.swap(0, Relaxed);
        if previo > 0 { unsafe { libc::kill(previo, libc::SIGTERM); } }
        let mut c = Command::new("notify-send");
        c.args(["-a", "Terminaluchi Chat", "-i", "terminaluchi", "-p", "-h", "string:desktop-entry:terminaluchi-chat", "-A", "default=Abrir", "-A", "ir=Ir a la sesión", "--activation-token-fd=1"]);
        if let Some(i) = icono { c.arg("-h").arg(format!("string:image-path:{}", i.display())); }
        let n = ESCRITORIO.load(Relaxed);
        if n > 0 { c.args(["-r", &n.to_string()]); }
        // El texto viene de un programa: que el escritorio no lo tome como formato.
        let cuerpo = cuerpo.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let Ok(mut h) = c.args(["--", &titulo, &cuerpo]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return };
        let pid = h.id() as i32;
        ESPERANDO.store(pid, Relaxed);
        let (mut ficha, mut ir, mut primera) = (None, false, true);
        if let Some(o) = h.stdout.take() {
            for l in BufReader::new(o).lines().map_while(Result::ok) {
                if primera { primera = false; if let Ok(n) = l.trim().parse() { ESCRITORIO.store(n, Relaxed); continue; } }
                match l.trim() { "ir" | "default" => ir = true, "" => {} x => ficha = Some(x.to_string()) }
            }
        }
        let _ = h.wait();
        // Si terminó por sí solo (clic o cierre), ese aviso ya no existe.
        if ESPERANDO.compare_exchange(pid, 0, Relaxed, Relaxed).is_ok() { ESCRITORIO.store(0, Relaxed); }
        if ir { let _ = prox.send_event(Aviso::IrDesdeAviso(panel, ficha)); }
    });
}
pub fn cerrar_escritorio() {
    let p = ESPERANDO.swap(0, Relaxed);
    if p > 0 { unsafe { libc::kill(p, libc::SIGTERM); } }
    let n = ESCRITORIO.swap(0, Relaxed);
    if n > 0 {
        let mut c = Command::new("gdbus");
        c.args(["call", "--session", "--dest", "org.freedesktop.Notifications", "--object-path", "/org/freedesktop/Notifications", "--method", "org.freedesktop.Notifications.CloseNotification", &n.to_string()]);
        crate::app::lanzar(c);
    }
}

/// Trae la ventana al frente con el permiso que da el clic en el aviso. Wayland no deja hacerlo sin él.
pub fn al_frente(v: &winit::window::Window, ficha: String) -> Option<()> {
    use wayland_client::{Connection, Dispatch, Proxy as _, QueueHandle, backend::{Backend, ObjectId}, globals::{GlobalListContents, registry_queue_init}, protocol::{wl_registry::{self, WlRegistry}, wl_surface::WlSurface}};
    use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::{self, XdgActivationV1};
    use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
    struct Nada;
    impl Dispatch<WlRegistry, GlobalListContents> for Nada { fn event(_: &mut Self, _: &WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {} }
    impl Dispatch<XdgActivationV1, ()> for Nada { fn event(_: &mut Self, _: &XdgActivationV1, _: xdg_activation_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {} }
    let RawDisplayHandle::Wayland(d) = v.display_handle().ok()?.as_raw() else { return None };
    let RawWindowHandle::Wayland(s) = v.window_handle().ok()?.as_raw() else { return None };
    // La conexión y la superficie son las de la ventana, que sigue viva mientras dura esta función.
    let con = Connection::from_backend(unsafe { Backend::from_foreign_display(d.display.as_ptr().cast()) });
    let sup = WlSurface::from_id(&con, unsafe { ObjectId::from_ptr(WlSurface::interface(), s.surface.as_ptr().cast()) }.ok()?).ok()?;
    let (globales, cola) = registry_queue_init::<Nada>(&con).ok()?;
    let act: XdgActivationV1 = globales.bind(&cola.handle(), 1..=1, ()).ok()?;
    act.activate(ficha, &sup);
    act.destroy();
    con.flush().ok()
}
