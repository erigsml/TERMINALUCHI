//! Sacar archivos de la ventana, copiándolos o arrastrándolos, y recibir los que sueltan encima. Solo en Wayland:
//! la librería de ventanas no lo trae. Usa la misma conexión, con su propia cola y un hilo que duerme hasta que pasa algo.
use crate::terminal::{Aviso, Proxy};
use std::io::{Read, Write};
use std::os::fd::{AsFd, FromRawFd};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::{Arc, Mutex, OnceLock};
use wayland_client::backend::{Backend, ObjectId};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_buffer::WlBuffer, wl_callback::WlCallback, wl_compositor::WlCompositor, wl_data_device::{self, WlDataDevice}, wl_data_device_manager::{DndAction, WlDataDeviceManager}, wl_data_offer::{self, WlDataOffer}, wl_data_source::{self, WlDataSource}, wl_keyboard::{self, WlKeyboard}, wl_pointer::{self, WlPointer}, wl_registry::WlRegistry, wl_seat::{self, WlSeat}, wl_shm::{self, WlShm}, wl_shm_pool::WlShmPool, wl_surface::WlSurface};
use wayland_client::{Connection, Dispatch, Proxy as _, QueueHandle, WEnum};
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};

const LISTA: &str = "text/uri-list";
const GNOME: &str = "x-special/gnome-copied-files";

/// Lo que hace falta para empezar una copia o un arrastre desde el hilo de la ventana.
struct Mesa { con: Connection, qh: QueueHandle<Estado>, gestor: WlDataDeviceManager, disp: WlDataDevice, comp: WlCompositor, shm: WlShm }
#[derive(Default)]
struct Comun {
    mesa: OnceLock<Mesa>,
    /// El escritorio solo atiende a quien demuestra, con el número de una tecla o un clic, que la persona lo pidió.
    serie: AtomicU32,
    /// Número del botón que sigue pulsado; 0 si ninguno.
    boton: AtomicU32,
    fin: AtomicBool,
    /// El arrastre que salió de esta ventana, mientras dura.
    saca: Mutex<Option<WlDataSource>>,
    /// Lo último que copió cualquier programa.
    elegida: Mutex<Option<WlDataOffer>>,
}
struct Estado { raton: Option<WlPointer>, teclado: Option<WlKeyboard>, proxy: Proxy, com: Arc<Comun>, encima: Option<(WlDataOffer, bool, f64, f64)> }

pub struct Llevar { com: Arc<Comun>, hilo: Option<std::thread::JoinHandle<()>> }

impl Llevar {
    pub fn nuevo(v: &winit::window::Window, proxy: Proxy) -> Option<Self> {
        let RawDisplayHandle::Wayland(d) = v.display_handle().ok()?.as_raw() else { return None };
        // `Llevar` se suelta antes de que se cierre la conexión de la ventana.
        let con = Connection::from_backend(unsafe { Backend::from_foreign_display(d.display.as_ptr().cast()) });
        let com = Arc::new(Comun::default());
        let c = com.clone();
        let hilo = std::thread::Builder::new().name("llevar".into()).stack_size(256 << 10).spawn(move || { let _ = atender(con, c, proxy); }).ok()?;
        Some(Llevar { com, hilo: Some(hilo) })
    }
    /// ¿Hay archivos o una imagen que pegar?
    pub fn hay(&self) -> bool { self.com.elegida.lock().unwrap().as_ref().is_some_and(|o| tiene(o, LISTA) || IMAGENES.iter().any(|t| tiene(o, t.0))) }
    /// Cómo leer lo copiado. Se hace en otro hilo: el otro programa puede tardar.
    pub fn traer(&self) -> Option<impl FnOnce() -> Option<crate::gestor::Traido> + Send + 'static> {
        use crate::gestor::Traido;
        let o = self.com.elegida.lock().unwrap().clone()?;
        let con = self.com.mesa.get()?.con.clone();
        Some(move || {
            let lee = |t: &str, tope: u64| {
                let (r, w) = std::io::pipe().ok()?;
                o.receive(t.into(), w.as_fd());
                con.flush().ok()?;
                drop(w);
                let mut b = vec![];
                r.take(tope).read_to_end(&mut b).ok()?;
                (!b.is_empty() && (b.len() as u64) < tope).then_some(b)
            };
            if tiene(&o, LISTA) { let v = rutas(&String::from_utf8_lossy(&lee(LISTA, 1 << 20)?)); if !v.is_empty() { return Some(Traido::Rutas(v)); } }
            let (t, ext) = IMAGENES.iter().find(|t| tiene(&o, t.0))?;
            Some(Traido::Imagen(lee(t, 256 << 20)?, ext))
        })
    }
    pub fn copiar(&self, p: &[PathBuf]) -> bool {
        let Some(m) = self.com.mesa.get() else { return false };
        m.disp.set_selection(Some(&m.fuente(p, true)), self.com.serie.load(SeqCst));
        m.con.flush().is_ok()
    }
    /// Con el botón pulsado, el archivo se va con el ratón. `dibujo`: lo que se ve junto a él, con su ancho, alto y escala.
    pub fn arrastrar(&self, v: &winit::window::Window, p: &[PathBuf], dibujo: (Vec<u32>, i32, i32, i32)) -> bool {
        let (Some(m), serie) = (self.com.mesa.get(), self.com.boton.load(SeqCst)) else { return false };
        let Ok(RawWindowHandle::Wayland(s)) = v.window_handle().map(|h| h.as_raw()) else { return false };
        if serie == 0 { return false; }
        // La superficie es la de la ventana, que sigue viva mientras dura esta función.
        let Some(origen) = unsafe { ObjectId::from_ptr(WlSurface::interface(), s.surface.as_ptr().cast()) }.ok().and_then(|i| WlSurface::from_id(&m.con, i).ok()) else { return false };
        let f = m.fuente(p, false);
        f.set_actions(DndAction::Copy);
        let icono = m.comp.create_surface(&m.qh, ());
        *self.com.saca.lock().unwrap() = Some(f.clone());
        m.disp.start_drag(Some(&f), &origen, Some(&icono), serie);
        self.com.boton.store(0, SeqCst);
        m.pintar(&icono, dibujo);
        m.con.flush().is_ok()
    }
}
impl Drop for Llevar {
    fn drop(&mut self) {
        self.com.fin.store(true, SeqCst);
        // Pide una respuesta cualquiera, para que el hilo despierte y vea que ya terminó.
        if let Some(m) = self.com.mesa.get() { m.con.display().sync(&m.qh, ()); let _ = m.con.flush(); }
        if let Some(h) = self.hilo.take() { let _ = h.join(); }
    }
}
impl Mesa {
    fn fuente(&self, p: &[PathBuf], copia: bool) -> WlDataSource {
        let f = self.gestor.create_data_source(&self.qh, p.to_vec());
        for t in tipos(p, copia) { f.offer(t.into()); }
        f
    }
    fn pintar(&self, s: &WlSurface, (px, w, h, escala): (Vec<u32>, i32, i32, i32)) -> Option<()> {
        let fd = unsafe { libc::memfd_create(c"terminaluchi".as_ptr(), libc::MFD_CLOEXEC) };
        if fd < 0 { return None; }
        let mut a = unsafe { std::fs::File::from_raw_fd(fd) };
        let b: Vec<u8> = px.iter().flat_map(|p| p.to_ne_bytes()).collect();
        a.write_all(&b).ok()?;
        let pool = self.shm.create_pool(a.as_fd(), b.len() as i32, &self.qh, ());
        let buf = pool.create_buffer(0, w, h, w * 4, wl_shm::Format::Argb8888, &self.qh, ());
        pool.destroy();
        if s.version() >= 3 { s.set_buffer_scale(escala); }
        s.attach(Some(&buf), 0, 0);
        s.damage(0, 0, w, h);
        s.commit();
        Some(())
    }
}

fn atender(con: Connection, com: Arc<Comun>, proxy: Proxy) -> Option<()> {
    let (globales, mut cola) = registry_queue_init::<Estado>(&con).ok()?;
    let qh = cola.handle();
    let gestor: WlDataDeviceManager = globales.bind(&qh, 3..=3, ()).ok()?;
    let asiento: WlSeat = globales.bind(&qh, 3..=3, ()).ok()?;
    let mesa = Mesa { disp: gestor.get_data_device(&asiento, &qh, ()), gestor, comp: globales.bind(&qh, 1..=4, ()).ok()?, shm: globales.bind(&qh, 1..=1, ()).ok()?, con, qh };
    let _ = com.mesa.set(mesa);
    let mut e = Estado { raton: None, teclado: None, proxy, com: com.clone(), encima: None };
    while !com.fin.load(SeqCst) { cola.blocking_dispatch(&mut e).ok()?; }
    Some(())
}

/// Imágenes que se pueden pegar como archivo, de la mejor a la peor.
const IMAGENES: [(&str, &str); 5] = [("image/png", "png"), ("image/jpeg", "jpg"), ("image/webp", "webp"), ("image/gif", "gif"), ("image/bmp", "bmp")];
fn tiene(o: &WlDataOffer, t: &str) -> bool { o.data::<Mutex<Vec<String>>>().is_some_and(|v| v.lock().unwrap().iter().any(|x| x == t)) }
/// Tipo de una imagen y si hay que ofrecerla además en PNG, que es lo que casi todos los programas saben pegar.
fn imagen(p: &Path) -> Option<(&'static str, bool)> {
    Some(match p.extension()?.to_str()?.to_lowercase().as_str() {
        "png" => ("image/png", false), "jpg" | "jpeg" => ("image/jpeg", true), "webp" => ("image/webp", true),
        "gif" => ("image/gif", true), "bmp" => ("image/bmp", true), "svg" => ("image/svg+xml", false), _ => return None,
    })
}
/// Varias fotos juntas no son una imagen, sino una lista de archivos.
fn una(p: &[PathBuf]) -> Option<(&'static str, bool)> { if let [p] = p { imagen(p) } else { None } }
fn tipos(p: &[PathBuf], copia: bool) -> Vec<&'static str> {
    let mut v = vec![LISTA];
    if copia { v.push(GNOME); }
    match una(p) {
        // Sin texto: así un chat o un agente recibe la foto y no su ruta.
        Some((t, png)) => { v.push(t); if png { v.push("image/png"); } }
        None => v.extend(["text/plain;charset=utf-8", "text/plain", "UTF8_STRING"]),
    }
    v
}
pub fn enlace(p: &Path) -> String {
    let mut s = String::from("file://");
    for b in p.as_os_str().as_bytes() { if b.is_ascii_alphanumeric() || b"/-._~".contains(b) { s.push(*b as char) } else { s += &format!("%{b:02X}"); } }
    s
}
/// Los archivos de este equipo que vienen en una lista de enlaces.
fn rutas(t: &str) -> Vec<PathBuf> {
    t.lines().filter_map(|l| {
        let r = l.trim().strip_prefix("file://")?;
        let r = &r.as_bytes()[r.find('/')?..];
        let (mut v, mut i) = (vec![], 0);
        while i < r.len() {
            let x = (r[i] == b'%').then(|| u8::from_str_radix(std::str::from_utf8(r.get(i + 1..i + 3)?).ok()?, 16).ok()).flatten();
            v.push(x.unwrap_or(r[i]));
            i += if x.is_some() { 3 } else { 1 };
        }
        // Un salto de línea en el nombre podría ejecutar algo al caer en la terminal.
        (!v.iter().any(u8::is_ascii_control)).then(|| std::ffi::OsString::from_vec(v).into())
    }).collect()
}
fn a_png(p: &Path) -> Option<Vec<u8>> {
    let mut b = std::io::Cursor::new(vec![]);
    super::derecha(p)?.write_to(&mut b, image::ImageFormat::Png).ok()?;
    Some(b.into_inner())
}
fn entregar(p: &[PathBuf], tipo: &str, a: &mut impl Write) {
    let _ = match tipo {
        LISTA => p.iter().try_for_each(|p| write!(a, "{}\r\n", enlace(p))),
        GNOME => write!(a, "copy\n{}", p.iter().map(|p| enlace(p)).collect::<Vec<_>>().join("\n")),
        t if una(p).is_some_and(|i| i.0 == t) => std::fs::File::open(&p[0]).and_then(|mut f| std::io::copy(&mut f, a)).map(drop),
        "image/png" => a_png(&p[0]).map_or(Ok(()), |b| a.write_all(&b)),
        _ => a.write_all(&p.iter().map(|p| p.as_os_str().as_bytes()).collect::<Vec<_>>().join(&b'\n')),
    };
}

macro_rules! callados { ($($t:ty),*) => { $(impl Dispatch<$t, ()> for Estado { fn event(_: &mut Self, _: &$t, _: <$t as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {} })* } }
callados!(WlDataDeviceManager, WlCompositor, WlShm, WlShmPool, WlBuffer, WlSurface, WlCallback);
impl Dispatch<WlRegistry, GlobalListContents> for Estado { fn event(_: &mut Self, _: &WlRegistry, _: <WlRegistry as wayland_client::Proxy>::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {} }
impl Dispatch<WlSeat, ()> for Estado {
    fn event(e: &mut Self, s: &WlSeat, ev: wl_seat::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        let wl_seat::Event::Capabilities { capabilities: WEnum::Value(c) } = ev else { return };
        // Avisa cada vez que se conecta o desconecta algo: se queda uno de cada uno.
        if !c.contains(wl_seat::Capability::Pointer) { if let Some(r) = e.raton.take() { r.release(); } } else if e.raton.is_none() { e.raton = Some(s.get_pointer(qh, ())); }
        if !c.contains(wl_seat::Capability::Keyboard) { if let Some(t) = e.teclado.take() { t.release(); } } else if e.teclado.is_none() { e.teclado = Some(s.get_keyboard(qh, ())); }
    }
}
impl Dispatch<WlPointer, ()> for Estado {
    fn event(e: &mut Self, _: &WlPointer, ev: wl_pointer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_pointer::Event::Button { serial, state, .. } = ev {
            e.com.serie.store(serial, SeqCst);
            // Durante un arrastre los clics no llegan: si llega uno, ya no hay ninguno.
            e.com.saca.lock().unwrap().take();
            e.com.boton.store(if state == WEnum::Value(wl_pointer::ButtonState::Pressed) { serial } else { 0 }, SeqCst);
        }
    }
}
impl Dispatch<WlKeyboard, ()> for Estado {
    fn event(e: &mut Self, _: &WlKeyboard, ev: wl_keyboard::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_keyboard::Event::Key { serial, .. } = ev { e.com.serie.store(serial, SeqCst); }
    }
}
impl Dispatch<WlDataSource, Vec<PathBuf>> for Estado {
    fn event(yo: &mut Self, s: &WlDataSource, e: wl_data_source::Event, p: &Vec<PathBuf>, _: &Connection, _: &QueueHandle<Self>) {
        match e {
            // En otro hilo: quien recibe puede tardar.
            wl_data_source::Event::Send { mime_type, fd } => {
                let p = p.clone();
                let _ = std::thread::Builder::new().name("entrega".into()).spawn(move || { entregar(&p, &mime_type, &mut std::fs::File::from(fd)); super::soltar_memoria(); });
            }
            wl_data_source::Event::Cancelled | wl_data_source::Event::DndFinished => {
                // Terminó o se canceló: lo que se suelte después viene de otro sitio.
                yo.com.saca.lock().unwrap().take_if(|x| x == s);
                s.destroy();
            }
            _ => {}
        }
    }
}
impl Dispatch<WlDataOffer, Mutex<Vec<String>>> for Estado {
    fn event(_: &mut Self, _: &WlDataOffer, e: wl_data_offer::Event, tipos: &Mutex<Vec<String>>, _: &Connection, _: &QueueHandle<Self>) {
        if let wl_data_offer::Event::Offer { mime_type } = e { tipos.lock().unwrap().push(mime_type); }
    }
}
impl Dispatch<WlDataDevice, ()> for Estado {
    fn event(e: &mut Self, _: &WlDataDevice, ev: wl_data_device::Event, _: &(), con: &Connection, _: &QueueHandle<Self>) {
        use wl_data_device::Event::*;
        match ev {
            Selection { id } => if let Some(o) = std::mem::replace(&mut *e.com.elegida.lock().unwrap(), id) { o.destroy(); },
            Enter { serial, x, y, id: Some(o), .. } => {
                let vale = tiene(&o, LISTA);
                if vale { o.accept(serial, Some(LISTA.into())); o.set_actions(DndAction::Copy, DndAction::Copy); }
                e.encima = Some((o, vale, x, y));
            }
            Motion { x, y, .. } => if let Some(o) = &mut e.encima { (o.2, o.3) = (x, y); },
            Leave => if let Some(o) = e.encima.take() { o.0.destroy(); },
            Drop => {
                let Some((o, vale, x, y)) = e.encima.take() else { return };
                // Solo hay un arrastre a la vez: si el de aquí sigue en marcha, es este.
                let propio = e.com.saca.lock().unwrap().is_some();
                let Some((mut lee, escribe)) = vale.then(|| std::io::pipe().ok()).flatten() else { o.destroy(); return };
                o.receive(LISTA.into(), escribe.as_fd());
                let _ = con.flush();
                drop(escribe);
                let (con, px) = (con.clone(), e.proxy.clone());
                let _ = std::thread::Builder::new().name("recibe".into()).stack_size(128 << 10).spawn(move || {
                    let mut t = String::new();
                    let bien = (&mut lee).take(1 << 20).read_to_string(&mut t).is_ok();
                    o.finish();
                    o.destroy();
                    let _ = con.flush();
                    if bien { let _ = px.send_event(Aviso::Suelta(rutas(&t), x as f32, y as f32, propio)); }
                });
            }
            _ => {}
        }
    }
    wayland_client::event_created_child!(Estado, WlDataDevice, [wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, Mutex::new(vec![]))]);
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn rutas_de_ida_y_vuelta() {
        let p = Path::new("/tmp/mi foto #1 ñ%.png");
        assert_eq!(enlace(p), "file:///tmp/mi%20foto%20%231%20%C3%B1%25.png");
        assert_eq!(rutas(&format!("# algo\r\n{}\r\nfile://equipo/a\r\nhttps://x/y\r\nfile:///a%0Ab\r\n", enlace(p))), [p.to_path_buf(), "/a".into()]);
    }
    #[test]
    fn una_foto_va_como_es_y_en_png() {
        let p = std::env::temp_dir().join(format!("tlu-llevar-{}.jpg", std::process::id()));
        image::RgbImage::from_pixel(8, 4, image::Rgb([200, 30, 30])).save(&p).unwrap();
        let da = |t: &str| { let mut v = vec![]; entregar(std::slice::from_ref(&p), t, &mut v); v };
        assert_eq!(da("image/jpeg"), std::fs::read(&p).unwrap());
        assert_eq!(image::load_from_memory_with_format(&da("image/png"), image::ImageFormat::Png).unwrap().width(), 8);
        assert!(!tipos(std::slice::from_ref(&p), true).iter().any(|t| t.starts_with("text/plain")));
        // Dos fotos van como lista de archivos.
        let dos = [p.clone(), "/x/b.png".into()];
        assert!(!tipos(&dos, true).iter().any(|t| t.starts_with("image/")));
        let mut v = vec![];
        entregar(&dos, LISTA, &mut v);
        assert_eq!(rutas(std::str::from_utf8(&v).unwrap()), dos);
        std::fs::remove_file(&p).unwrap();
    }
}
