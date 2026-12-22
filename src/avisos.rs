//! Avisos: tarjetas dentro de la ventana, campanita con los pendientes y aviso del escritorio que lleva a la sesión.
use crate::agentes::{AGENTES, CLAUDE};
use crate::app::{Accion, App, Rect};
use crate::iconos::Icono;
use crate::interfaz::Grafico;
use crate::lienzo::{Lienzo, mezclar};
use crate::terminal::{Aviso, Proxy, ahora_ms};
use crate::uso::{duracion, hace};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tipo { Termino, Espera, Error }
pub struct Nota { pub id: u32, pub panel: u32, agente: Option<u8>, titulo: String, proyecto: String, texto: String, tipo: Tipo, t: u64, pub leida: bool }
#[derive(Default)]
pub struct Notas { pub v: Vec<Nota>, tarjetas: Vec<(u32, Instant)>, pub abierta: bool, sig: u32, /// Cuántas llegaron desde que saliste de la ventana.
    lejos: usize }

/// Aviso del escritorio que sigue en pantalla: su número y el proceso que espera el clic.
static ESCRITORIO: AtomicU32 = AtomicU32::new(0);
static ESPERANDO: AtomicI32 = AtomicI32::new(0);

impl Notas {
    /// ¿Hay algo dibujado encima de la ventana?
    pub fn a_la_vista(&self) -> bool { self.abierta || !self.tarjetas.is_empty() }
    pub fn sin_leer(&self) -> usize { self.v.iter().filter(|n| !n.leida).count() }
    pub fn vence(&self) -> Option<Instant> { self.tarjetas.iter().map(|t| t.1).min() }
    pub fn quitar_tarjeta(&mut self, id: u32) { self.tarjetas.retain(|t| t.0 != id); }
    /// Al ver un panel, sus avisos quedan atendidos.
    pub fn visto(&mut self, paneles: &[u32]) {
        for n in self.v.iter_mut().filter(|n| paneles.contains(&n.panel)) { n.leida = true; }
        let v = &self.v;
        self.tarjetas.retain(|t| v.iter().any(|n| n.id == t.0 && !n.leida));
    }
    pub fn de_vuelta(&mut self) { self.lejos = 0; cerrar_escritorio(); }
}

impl App {
    pub fn avisar(&mut self, panel: u32, agente: Option<u8>, titulo: String, proyecto: String, texto: String, tipo: Tipo) {
        self.notas.sig += 1;
        let id = self.notas.sig;
        // De cada terminal solo interesa lo último.
        self.notas.v.retain(|n| n.panel != panel);
        let v = &self.notas.v;
        self.notas.tarjetas.retain(|t| v.iter().any(|n| n.id == t.0));
        self.notas.v.push(Nota { id, panel, agente, titulo, proyecto, texto, tipo, t: ahora_ms(), leida: false });
        if self.notas.v.len() > 40 { self.notas.v.remove(0); }
        if self.cfg.avisos {
            if self.enfocada {
                self.notas.tarjetas.push((id, Instant::now() + Duration::from_secs(if tipo == Tipo::Termino { 8 } else { 15 })));
                if self.notas.tarjetas.len() > 3 { self.notas.tarjetas.remove(0); }
            } else { self.notas.lejos += 1; self.al_escritorio(); }
        }
        self.repintar();
    }
    /// Varias seguidas se juntan en un solo aviso, que se va actualizando.
    fn al_escritorio(&self) {
        let v: Vec<&Nota> = self.notas.v.iter().rev().filter(|n| !n.leida).take(self.notas.lejos).collect();
        let Some(n) = v.iter().find(|n| n.tipo == Tipo::Espera).or(v.first()) else { return };
        let (titulo, cuerpo) = if v.len() == 1 { (format!("{} · {}", estado(n), n.titulo), if n.texto.is_empty() { n.proyecto.clone() } else { format!("{}\n{}", n.proyecto, corto(&n.texto, 180)) }) }
            else { (format!("{} sesiones tienen novedades", v.len()), v.iter().take(4).map(|n| format!("{}: {}", estado(n), n.titulo)).collect::<Vec<_>>().join("\n")) };
        let icono = n.agente.and_then(icono_agente);
        escritorio(self.proxy.clone(), n.panel, titulo, cuerpo, icono);
    }
    /// Quita las tarjetas vencidas; con el ratón encima, esperan.
    pub fn vencer_tarjetas(&mut self) {
        let ya = Instant::now();
        let encima = self.zona_en(self.raton.0, self.raton.1).is_some_and(|z| matches!(z.0, Accion::IrNota(_) | Accion::CerrarNota(_)));
        if encima { for t in &mut self.notas.tarjetas { t.1 = t.1.max(ya + Duration::from_secs(2)); } return; }
        self.notas.tarjetas.retain(|t| t.1 > ya);
        self.repintar();
    }

    pub fn pintar_notas(&mut self, l: &mut Lienzo, g: &mut Grafico, alto: i32) {
        let t = g.t;
        let (m, an) = (g.p(12.0), g.p(340.0).min(l.w - g.p(24.0)));
        let x = l.w - an - m;
        let mut y = alto + g.p(10.0);
        if self.notas.abierta {
            let hf = g.p(66.0);
            let n = self.notas.v.len() as i32;
            let caben = n.min((l.h - y - g.p(70.0)) / hf).max(0);
            let h = g.p(42.0) + if n == 0 { g.p(64.0) } else { caben * hf + g.p(6.0) };
            caja(l, g, (x, y, an, h));
            g.zona((x, y, an, h), Accion::Nada);
            g.txt_b(l, "Avisos", (x + g.p(14.0)) as f32, (y + g.p(26.0)) as f32, 13.0, t.texto);
            if n > 0 {
                let w = g.ancho("Limpiar", 11.5) as i32 + g.p(16.0);
                let r = (x + an - w - g.p(8.0), y + g.p(10.0), w, g.p(22.0));
                let en = g.zona(r, Accion::LimpiarNotas);
                if en { l.redondo(r.0, r.1, r.2, r.3, 6.0 * g.s, t.activo, 255); }
                g.txt(l, "Limpiar", (r.0 + g.p(8.0)) as f32, (y + g.p(25.0)) as f32, 11.5, if en { t.texto } else { t.tenue });
            } else { g.txt(l, "Nada nuevo. Aquí verás qué sesión terminó o te espera.", (x + g.p(14.0)) as f32, (y + g.p(62.0)) as f32, 11.5, t.apagado); }
            l.rect(x + 1, y + g.p(41.0), an - 2, 1, t.linea);
            for (i, n) in self.notas.v.iter().rev().take(caben as usize).enumerate() {
                let r = (x + g.p(5.0), y + g.p(45.0) + i as i32 * hf, an - g.p(10.0), hf - g.p(2.0));
                if g.zona(r, Accion::IrNota(n.id)) { l.redondo(r.0, r.1, r.2, r.3, 8.0 * g.s, t.activo, 255); }
                contenido(l, g, n, r, false);
            }
            return;
        }
        // Tarjetas: la más nueva arriba.
        for (id, _) in self.notas.tarjetas.iter().rev() {
            let Some(n) = self.notas.v.iter().find(|n| n.id == *id) else { continue };
            let h = g.p(if n.texto.is_empty() { 54.0 } else { 72.0 });
            let r = (x, y, an, h);
            caja(l, g, r);
            let en = g.zona(r, Accion::IrNota(n.id));
            if en { l.redondo(x + 1, y + 1, an - 2, h - 2, 10.0 * g.s, t.activo, 255); }
            contenido(l, g, n, r, en);
            if en { let q = g.p(20.0); g.boton(l, Icono::Cerrar, (x + an - q - g.p(8.0), y + g.p(8.0), q, q), 11.0, false, Accion::CerrarNota(n.id)); }
            y += h + g.p(8.0);
        }
    }
}
pub fn caja(l: &mut Lienzo, g: &Grafico, r: Rect) {
    for i in 1..=8 { l.redondo(r.0 - i, r.1 - i + g.p(4.0), r.2 + 2 * i, r.3 + 2 * i, 11.0 * g.s + i as f32, 0, 12); }
    l.redondo(r.0, r.1, r.2, r.3, 11.0 * g.s, mezclar(g.t.fondo, g.t.texto, 18), 255);
    l.borde(r.0, r.1, r.2, r.3, 11.0 * g.s, g.t.activo, 255);
}
fn contenido(l: &mut Lienzo, g: &mut Grafico, n: &Nota, r: Rect, sin_hora: bool) {
    let t = g.t;
    let col = match n.tipo { Tipo::Termino => t.verde, Tipo::Espera => t.ambar, Tipo::Error => t.rojo };
    let (cx, cy) = ((r.0 + g.p(22.0)) as f32, (r.1 + g.p(27.0)) as f32);
    match n.agente { Some(a) => { let a = &AGENTES[a as usize]; g.icono(l, a.icono, cx, cy, 20.0, a.color); } None => g.icono(l, Icono::Terminal, cx, cy, 18.0, t.tenue) }
    if !n.leida { l.circulo(cx + 9.5 * g.s, cy - 9.0 * g.s, 3.5 * g.s, col); }
    let tx = (r.0 + g.p(43.0)) as f32;
    let der = (r.0 + r.2 - g.p(12.0)) as f32;
    let w = if sin_hora { 22.0 * g.s } else { g.der(l, &hace(n.t), der, (r.1 + g.p(22.0)) as f32, 10.5, t.apagado) };
    g.txt_max(l, &n.titulo, tx, (r.1 + g.p(22.0)) as f32, 13.0, der - tx - w - 8.0 * g.s, t.texto);
    let by = (r.1 + g.p(39.0)) as f32;
    let fin = g.txt(l, estado(n), tx, by, 11.5, col);
    g.txt_max(l, &format!("·  {}", n.proyecto), fin + 6.0 * g.s, by, 11.5, der - fin - 6.0 * g.s, t.tenue);
    if !n.texto.is_empty() { g.txt_max(l, &n.texto, tx, (r.1 + g.p(56.0)) as f32, 11.5, der - tx, mezclar(t.fondo, t.texto, 165)); }
}
fn estado(n: &Nota) -> &'static str { match n.tipo { Tipo::Termino => "Terminó", Tipo::Espera => "Te espera", Tipo::Error => "Falló" } }
fn corto(s: &str, n: usize) -> String { if s.chars().count() <= n { s.into() } else { s.chars().take(n - 1).collect::<String>() + "…" } }

/// Lo último que escribió Claude en esa sesión, en una línea.
pub fn ultimo_mensaje(agente: u8, sesion: Option<&str>) -> String {
    let Some(s) = sesion.filter(|s| agente == CLAUDE && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) else { return String::new() };
    let Ok(d) = std::fs::read_dir(crate::config::home().join(".claude/projects")) else { return String::new() };
    let Some(mut f) = d.flatten().find_map(|d| std::fs::File::open(d.path().join(format!("{s}.jsonl"))).ok()) else { return String::new() };
    let n = f.metadata().map(|m| m.len()).unwrap_or(0);
    let _ = f.seek(SeekFrom::Start(n.saturating_sub(96 * 1024)));
    let mut b = vec![];
    let _ = f.read_to_end(&mut b);
    String::from_utf8_lossy(&b).lines().rev().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()).filter(|j| j["type"] == "assistant").find_map(|j| {
        j["message"]["content"].as_array()?.iter().rev().find_map(|c| c["text"].as_str()).map(limpiar).filter(|t| !t.is_empty())
    }).unwrap_or_default()
}
/// Quita las marcas de formato y se queda con la primera línea que dice algo.
fn limpiar(t: &str) -> String {
    let l = t.lines().map(|l| l.trim().trim_start_matches(['#', '-', '>', ' ']).replace("**", "").replace('`', "")).find(|l| l.chars().any(char::is_alphanumeric)).unwrap_or_default();
    corto(&l, 240)
}
pub fn texto_comando(ms: u64, salida: i32) -> String { if salida == 0 { format!("Tardó {}", duracion(ms)) } else { format!("Código de error {salida}, después de {}", duracion(ms)) } }

/// El logo del agente como imagen transparente, para el aviso del escritorio.
fn icono_agente(a: u8) -> Option<std::path::PathBuf> {
    let d = crate::config::dir_cache();
    let p = d.join(format!("agente-{a}.png"));
    if p.exists() { return Some(p); }
    const N: u32 = 128;
    let a = &AGENTES[a as usize];
    // Pintado sobre negro y sobre blanco: de la diferencia sale la transparencia.
    let pinta = |fondo: u32| { let mut b = vec![fondo; (N * N) as usize]; let mut l = Lienzo::new(&mut b, N as i32, N as i32); crate::iconos::Iconos::default().dibujar(&mut l, a.icono, 64.0, 64.0, 104.0, a.color); b };
    let (n, b) = (pinta(0), pinta(0xffffff));
    let mut img = image::RgbaImage::new(N, N);
    for (i, px) in img.pixels_mut().enumerate() {
        let al = 255 - (b[i] & 255).saturating_sub(n[i] & 255);
        *px = image::Rgba([(a.color >> 16) as u8, (a.color >> 8) as u8, a.color as u8, al as u8]);
    }
    let _ = std::fs::create_dir_all(&d);
    img.save(&p).ok()?;
    Some(p)
}
fn escritorio(prox: Proxy, panel: u32, titulo: String, cuerpo: String, icono: Option<std::path::PathBuf>) {
    let _ = std::thread::Builder::new().name("aviso".into()).spawn(move || {
        let previo = ESPERANDO.swap(0, Relaxed);
        if previo > 0 { unsafe { libc::kill(previo, libc::SIGTERM); } }
        let mut c = Command::new("notify-send");
        c.args(["-a", "Terminaluchi", "-i", "terminaluchi", "-p", "-h", "string:desktop-entry:terminaluchi", "-A", "default=Abrir", "-A", "ir=Ir a la sesión", "--activation-token-fd=1"]);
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
