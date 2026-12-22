//! Procesos en marcha: puertos ocupados (idea de Orca) y aviso antes de cerrar (idea de Warp).
use crate::agentes::{AGENTES, Situacion};
use crate::app::{Accion, App, corta};
use crate::config::home;
use crate::fuentes::{MONO, UI_B};
use crate::iconos::Icono;
use crate::interfaz::Grafico;
use crate::lienzo::{Lienzo, mezclar};
use crate::terminal::{Aviso, Fase};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use winit::event_loop::ActiveEventLoop;

#[derive(Clone, Debug, PartialEq)]
pub struct Puerto {
    pub puerto: u16,
    /// Se puede entrar desde otros equipos de la red, no solo desde este.
    pub red: bool,
    pub pid: i32,
    pub nombre: String,
    pub proyecto: Option<String>,
    pub panel: Option<u32>,
}
#[derive(Default)]
pub struct Puertos { pub v: Vec<Puerto>, pub abierto: bool, pub otros: bool, leyendo: bool, pub proxima: Option<Instant> }

/// PID, padre y sesión de un proceso.
fn padre(pid: i32) -> Option<(i32, i32)> {
    let s = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let mut c = s.rsplit_once(')')?.1.split_whitespace().skip(1);
    let p = c.next()?.parse().ok()?;
    Some((p, c.nth(1)?.parse().ok()?))
}
/// Filas en escucha de `/proc/net/tcp`: inodo → (puerto, abierto a la red).
fn escuchas(t: &str, v6: bool) -> Vec<(u64, u16, bool)> {
    t.lines().skip(1).filter_map(|l| {
        let c: Vec<&str> = l.split_whitespace().collect();
        if c.get(3) != Some(&"0A") { return None; }
        let (d, p) = c[1].rsplit_once(':')?;
        let local = if v6 { d == "00000000000000000000000001000000" || d.starts_with("0000000000000000FFFF0000") && d.ends_with("7F") } else { d.ends_with("7F") };
        Some((c.get(9)?.parse().ok()?, u16::from_str_radix(p, 16).ok()?, !local))
    }).collect()
}
fn nombre(pid: i32) -> String {
    let b = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    let a: Vec<String> = b.split(|c| *c == 0).filter(|a| !a.is_empty()).map(|a| String::from_utf8_lossy(a).into_owned()).collect();
    let base = |s: &str| s.rsplit('/').next().unwrap_or(s).to_string();
    let comm = std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default().trim().to_string();
    let Some(p) = a.first().map(|x| base(x)) else { return comm };
    // «node …/ng serve» dice más que «node». Los argumentos no se muestran: podrían llevar claves.
    if matches!(p.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.'), "node" | "bun" | "deno" | "python" | "ruby" | "php" | "java" | "dotnet") {
        if let Some(s) = a.iter().skip(1).find(|x| !x.starts_with('-')) { let s = base(s); return format!("{p} · {}", s.chars().take(40).collect::<String>()); }
    }
    if comm.is_empty() { p } else { comm }
}
/// Todo lo que está escuchando. `terminales`: PID de cada shell y su panel.
pub fn leer(terminales: &[(i32, u32)]) -> Vec<Puerto> {
    let mut filas = escuchas(&std::fs::read_to_string("/proc/net/tcp").unwrap_or_default(), false);
    filas.extend(escuchas(&std::fs::read_to_string("/proc/net/tcp6").unwrap_or_default(), true));
    // De qué proceso es cada conexión; de los de otros usuarios no se puede saber.
    let mut dueno: HashMap<u64, i32> = HashMap::new();
    for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|n| n.parse::<i32>().ok()) else { continue };
        for f in std::fs::read_dir(e.path().join("fd")).into_iter().flatten().flatten() {
            if let Some(i) = std::fs::read_link(f.path()).ok().and_then(|l| l.to_str()?.strip_prefix("socket:[")?.strip_suffix(']')?.parse().ok()) { if filas.iter().any(|x| x.0 == i) { dueno.insert(i, pid); } }
        }
    }
    let mut v: Vec<Puerto> = vec![];
    for (i, puerto, red) in filas {
        let pid = dueno.get(&i).copied().unwrap_or(0);
        if let Some(p) = v.iter_mut().find(|p| p.puerto == puerto && p.pid == pid) { p.red |= red; continue; }
        let mut panel = None;
        let mut q = pid;
        for _ in 0..40 {
            if q <= 1 { break; }
            let Some((pp, ses)) = padre(q) else { break };
            if let Some(t) = terminales.iter().find(|t| t.0 == q || t.0 == ses) { panel = Some(t.1); break; }
            q = pp;
        }
        let dir = std::fs::read_link(format!("/proc/{pid}/cwd")).unwrap_or_default();
        // El proyecto es el repositorio (o la carpeta con package.json) donde se lanzó.
        let casa = home();
        let repo = dir.ancestors().take_while(|d| d.starts_with(&casa) && *d != casa).find(|d| d.join(".git").exists() || d.join("package.json").exists()).map(PathBuf::from);
        let proyecto = repo.as_deref().or(panel.map(|_| dir.as_path())).map(corta);
        v.push(Puerto { puerto, red, pid, nombre: if pid > 0 { nombre(pid) } else { conocido(puerto).into() }, proyecto, panel });
    }
    v.sort_by(|a, b| (a.proyecto.is_none(), &a.proyecto, a.puerto).cmp(&(b.proyecto.is_none(), &b.proyecto, b.puerto)));
    v
}
fn conocido(p: u16) -> &'static str {
    match p { 22 => "SSH", 53 => "DNS", 80 | 443 => "servidor web", 631 => "impresoras (CUPS)", 1433 => "SQL Server", 3306 => "MySQL", 5355 => "nombres de red local", 5432 => "PostgreSQL", 6379 => "Redis", 27017 => "MongoDB", _ => "del sistema" }
}
/// Detiene solo si ese proceso sigue siendo el dueño del puerto.
fn detener(pid: i32, puerto: u16) { if pid > 1 && leer(&[]).iter().any(|p| p.pid == pid && p.puerto == puerto) { unsafe { libc::kill(pid, libc::SIGTERM); } } }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BotonPuerto { Abrir, Copiar, Ir, Detener }

/// Lo que se quiere cerrar. Las pestañas se nombran por su panel activo, que no cambia al reordenarlas.
#[derive(Clone, Debug, PartialEq)]
pub enum Cierre { Panel(u32), Pestanas(Vec<u32>), Todo }
struct Proceso { /** archivo con cambios sin guardar */ sucio: bool, panel: u32, agente: Option<u8>, nombre: String, detalle: String }
pub struct Confirma { que: Cierre, v: Vec<Proceso> }

impl App {
    pub fn mirar_puertos(&mut self) {
        self.puertos.proxima = None;
        if self.puertos.leyendo { return; }
        self.puertos.leyendo = true;
        let t: Vec<(i32, u32)> = self.paneles.iter().filter_map(|(i, p)| Some((p.viva.as_ref()?.pid, *i))).collect();
        let p = self.proxy.clone();
        let _ = std::thread::Builder::new().name("puertos".into()).spawn(move || { let _ = p.send_event(Aviso::Puertos(leer(&t))); });
    }
    pub fn puertos_en(&mut self, ms: u64) {
        let t = Instant::now() + Duration::from_millis(ms);
        if self.puertos.proxima.is_none_or(|x| x > t) { self.puertos.proxima = Some(t); }
    }
    pub fn llegan_puertos(&mut self, v: Vec<Puerto>) {
        self.puertos.leyendo = false;
        if v != self.puertos.v { self.puertos.v = v; self.repintar(); }
        // Con la lista abierta se refresca seguido; si no, solo mientras algo corra en tus terminales.
        if self.puertos.abierto { self.puertos_en(2000); }
        else if self.enfocada && self.paneles.values().any(|p| p.agente.is_none() && p.viva.as_ref().is_some_and(|t| t.comun.estado.lock().fase == Fase::Corriendo)) { self.puertos_en(8000); }
    }
    pub fn boton_puerto(&mut self, pid: i32, puerto: u16, b: BotonPuerto) {
        let u = format!("http://localhost:{puerto}");
        match b {
            BotonPuerto::Abrir => { crate::app::abrir_fuera(&u); self.puertos.abierto = false; }
            BotonPuerto::Copiar => self.copiar(u),
            BotonPuerto::Ir => if let Some(p) = self.puertos.v.iter().find(|p| p.pid == pid && p.puerto == puerto).and_then(|p| p.panel) { self.puertos.abierto = false; self.ir_a(p); },
            BotonPuerto::Detener => { let _ = std::thread::Builder::new().name("detener".into()).spawn(move || detener(pid, puerto)); self.puertos_en(500); }
        }
    }

    /// Qué se perdería al cerrar esos paneles.
    fn en_marcha(&self, ids: &[u32]) -> Vec<Proceso> {
        let mut v = vec![];
        for id in ids {
            let Some(p) = self.paneles.get(id) else { continue };
            if p.vista.is_some() || !self.cfg.confirmar { continue; }
            let Some(t) = &p.viva else { continue };
            let proy = self.puertos.v.iter().find(|x| x.panel == Some(*id)).and_then(|x| x.proyecto.clone()).unwrap_or_else(|| corta(&self.cwd(*id)));
            let ps: Vec<String> = self.puertos.v.iter().filter(|x| x.panel == Some(*id)).map(|x| format!(":{}", x.puerto)).collect();
            let det = if ps.is_empty() { proy } else { format!("{proy}  {}", ps.join(" ")) };
            if let Some(a) = &p.agente {
                // Una sesión en reposo se retoma con un clic: por ella no se pregunta.
                if a.sit == Situacion::Listo { continue; }
                let n = if a.nombre.is_empty() { AGENTES[a.agente as usize].nombre.into() } else { a.nombre.clone() };
                v.push(Proceso { sucio: false, panel: *id, agente: Some(a.agente), nombre: n, detalle: if a.sit == Situacion::Trabajando { format!("trabajando · {det}") } else { format!("te espera · {det}") } });
                continue;
            }
            let e = t.comun.estado.lock();
            let cmd = if p.programa.is_some() { Some(p.nombre.clone()) } else if e.fase == Fase::Corriendo { e.bloques.back().map(|b| b.cmd.lines().next().unwrap_or("").to_string()) } else if !ps.is_empty() { Some("en segundo plano".into()) } else { None };
            if let Some(c) = cmd { v.push(Proceso { sucio: false, panel: *id, agente: None, nombre: if c.is_empty() { "Un comando".into() } else { c }, detalle: det }); }
        }
        v
    }
    fn paneles_de(&self, q: &Cierre) -> Vec<u32> {
        match q {
            Cierre::Panel(i) => vec![*i],
            Cierre::Pestanas(f) => self.pestanas.iter().filter(|p| f.contains(&p.foco)).flat_map(|p| p.todas()).collect(),
            Cierre::Todo => self.pestanas.iter().flat_map(|p| p.todas()).collect(),
        }
    }
    /// Cierra, pero si hay algo en marcha pregunta antes.
    pub fn pedir_cierre(&mut self, q: Cierre, el: &ActiveEventLoop) {
        // Insistir en cerrar la ventana es un sí.
        let insiste = q == Cierre::Todo && self.confirma.as_ref().is_some_and(|c| c.que == Cierre::Todo);
        let ids = self.paneles_de(&q);
        // Lo que está sin guardar se pregunta siempre, incluso insistiendo.
        let mut v: Vec<Proceso> = ids.iter().filter_map(|i| { let w = self.paneles.get(i)?.vista.as_ref().filter(|w| w.sucio())?; Some(Proceso { sucio: true, panel: *i, agente: None, nombre: w.nombre(), detalle: "cambios sin guardar".into() }) }).collect();
        if !insiste || !v.is_empty() { v.extend(self.en_marcha(&ids)); }
        if v.is_empty() { self.cerrar_ya(q, el); return; }
        self.menu = None;
        self.confirma = Some(Confirma { que: q, v });
        self.repintar();
    }
    fn cerrar_ya(&mut self, q: Cierre, el: &ActiveEventLoop) {
        self.confirma = None;
        match q { Cierre::Panel(i) => self.cerrar_panel(i, el), Cierre::Pestanas(f) => self.cerrar_varias(f, el), Cierre::Todo => self.salir(el) }
    }
    /// Guarda los archivos pendientes y cierra; si alguno no se pudo, se queda en él.
    pub fn guardar_y_cerrar(&mut self, el: &ActiveEventLoop) {
        let Some(c) = self.confirma.take() else { return };
        for p in c.v.iter().filter(|p| p.sucio) {
            if !self.paneles.get_mut(&p.panel).and_then(|q| q.vista.as_mut()).is_none_or(|v| v.guardar()) { self.ir_a(p.panel); self.repintar(); return; }
        }
        self.cerrar_ya(c.que, el);
        self.repintar();
    }
    pub fn hay_sucios(&self) -> bool { self.confirma.as_ref().is_some_and(|c| c.v.iter().any(|p| p.sucio)) }
    pub fn responder_cierre(&mut self, si: bool, el: &ActiveEventLoop) {
        if let Some(c) = self.confirma.take() { if si { self.cerrar_ya(c.que, el); } }
        self.repintar();
    }

    pub fn pintar_confirma(&mut self, l: &mut Lienzo, g: &mut Grafico) {
        let Some(c) = &self.confirma else { return };
        let t = g.t;
        l.rect_a(0, 0, l.w, l.h, 0, 130);
        g.zona((0, 0, l.w, l.h), Accion::ResponderCierre(false));
        let w = g.p(430.0).min(l.w - g.p(30.0));
        let hf = g.p(44.0);
        let n = c.v.len().min(5) as i32;
        let extra = c.v.len() as i32 - n;
        let h = g.p(82.0) + n * hf + if extra > 0 { g.p(22.0) } else { 0 } + g.p(58.0);
        let (x, y) = ((l.w - w) / 2, ((l.h - h) / 2 - g.p(20.0)).max(g.p(10.0)));
        crate::avisos::caja(l, g, (x, y, w, h));
        g.zona((x, y, w, h), Accion::Nada);
        let m = g.p(20.0);
        let tit = match &c.que { Cierre::Panel(_) => "¿Cerrar esta terminal?", Cierre::Pestanas(v) if v.len() == 1 => "¿Cerrar la pestaña?", Cierre::Pestanas(_) => "¿Cerrar estas pestañas?", Cierre::Todo => "¿Salir de Terminaluchi?" };
        g.txt_b(l, tit, (x + m) as f32, (y + g.p(33.0)) as f32, 15.0, t.texto);
        let sucios = c.v.iter().filter(|p| p.sucio).count();
        let s = if sucios == c.v.len() { "Hay cambios sin guardar:".into() } else if sucios > 0 { "Hay archivos sin guardar y procesos en marcha:".into() } else if c.v.len() == 1 { "Hay un proceso en marcha y se detendrá:".into() } else { format!("Hay {} procesos en marcha y se detendrán:", c.v.len()) };
        g.txt(l, &s, (x + m) as f32, (y + g.p(55.0)) as f32, 12.5, t.tenue);
        let mut fy = y + g.p(70.0);
        for p in c.v.iter().take(n as usize) {
            let r = (x + g.p(12.0), fy, w - g.p(24.0), hf - g.p(3.0));
            let en = g.zona(r, Accion::VerProceso(p.panel));
            l.redondo(r.0, r.1, r.2, r.3, 8.0 * g.s, if en { t.activo } else { mezclar(t.fondo, t.texto, 28) }, 255);
            let cy = (r.1 + r.3 / 2) as f32;
            match p.agente { Some(a) => { let a = &AGENTES[a as usize]; g.icono(l, a.icono, (r.0 + g.p(17.0)) as f32, cy, 16.0, a.color); } None => g.icono(l, if p.sucio { Icono::Lapiz } else { Icono::Terminal }, (r.0 + g.p(17.0)) as f32, cy, 14.0, t.verde) }
            let ver = if en { g.der(l, "Ver", (r.0 + r.2 - g.p(12.0)) as f32, cy + 4.0 * g.s, 11.5, t.acento) } else { 0.0 };
            let max = (r.2 - g.p(48.0)) as f32 - ver;
            let tx = (r.0 + g.p(34.0)) as f32;
            g.txt_max(l, &p.nombre, tx, cy - 3.0 * g.s, 12.5, max, t.texto);
            g.txt_max(l, &p.detalle, tx, cy + 12.0 * g.s, 11.0, max, t.apagado);
            fy += hf;
        }
        if extra > 0 { g.txt(l, &format!("y {extra} más"), (x + m) as f32, (fy + g.p(14.0)) as f32, 11.5, t.apagado); }
        let hb = g.p(30.0);
        let by = y + h - hb - g.p(14.0);
        let mut bx = x + w - g.p(14.0);
        for (s, ac, si) in [(if c.que == Cierre::Todo { "Salir igual" } else { "Cerrar igual" }, true), ("Cancelar", false)].into_iter().map(|(s, si)| (if sucios > 0 && si { "No guardar" } else { s }, Accion::ResponderCierre(si), si)).chain((sucios > 0).then_some(("Guardar", Accion::GuardarCierre, false))) {
            let an = g.ancho(s, 12.5) as i32 + g.p(26.0);
            bx -= an;
            let r = (bx, by, an, hb);
            let en = g.zona(r, ac);
            let base = if si { mezclar(t.fondo, t.rojo, if en { 235 } else { 200 }) } else if en { t.activo } else { mezclar(t.fondo, t.texto, 34) };
            l.redondo(r.0, r.1, r.2, r.3, 7.0 * g.s, base, 255);
            g.txt(l, s, (bx + g.p(13.0)) as f32, (by + hb / 2) as f32 + 4.4 * g.s, 12.5, if si { 0xffffff } else { t.texto });
            bx -= g.p(8.0);
        }
        g.txt(l, if sucios > 0 { "Enter guarda" } else { "Enter cierra  ·  Esc cancela" }, (x + m) as f32, (by + hb / 2) as f32 + 4.0 * g.s, 11.0, t.apagado);
    }

    /// Lista de puertos, colgada del contador de la barra de abajo.
    pub fn pintar_puertos(&mut self, l: &mut Lienzo, g: &mut Grafico, pie: i32) {
        if !self.puertos.abierto { return; }
        let t = g.t;
        let w = g.p(390.0).min(l.w - g.p(20.0));
        let (hc, hg, hf, hv) = (g.p(38.0), g.p(27.0), g.p(30.0), g.p(42.0));
        let mios: Vec<&Puerto> = self.puertos.v.iter().filter(|p| p.proyecto.is_some()).collect();
        let otros: Vec<&Puerto> = self.puertos.v.iter().filter(|p| p.proyecto.is_none()).collect();
        enum F<'a> { Grupo(&'a str), Puerto(&'a Puerto), Otros, Vacio }
        let mut f: Vec<F> = vec![];
        let mut ant: Option<&str> = None;
        for p in &mios { let n = p.proyecto.as_deref(); if n != ant { f.push(F::Grupo(n.unwrap_or(""))); ant = n; } f.push(F::Puerto(p)); }
        if mios.is_empty() { f.push(F::Vacio); }
        if !otros.is_empty() { f.push(F::Otros); if self.puertos.otros { f.extend(otros.iter().map(|p| F::Puerto(p))); } }
        let alto = |x: &F| match x { F::Puerto(_) => hf, F::Vacio => hv, _ => hg };
        let libre = pie - g.p(60.0) - hc;
        let (mut h, mut n) = (0, 0);
        for x in &f { let a = alto(x); if h + a > libre { break; } h += a; n += 1; }
        let total = hc + h + g.p(8.0);
        let (x, y) = (l.w - w - g.p(10.0), pie - total - g.p(8.0));
        crate::avisos::caja(l, g, (x, y, w, total));
        g.zona((x, y, w, total), Accion::Nada);
        g.icono(l, Icono::Enchufe, (x + g.p(19.0)) as f32, (y + hc / 2) as f32, 14.0, t.tenue);
        g.txt_b(l, "Puertos ocupados", (x + g.p(33.0)) as f32, (y + hc / 2) as f32 + 4.3 * g.s, 12.5, t.texto);
        g.der(l, &format!("{} en proyectos  ·  {} más", mios.len(), otros.len()), (x + w - g.p(14.0)) as f32, (y + hc / 2) as f32 + 4.0 * g.s, 11.0, t.apagado);
        l.rect(x + 1, y + hc - 1, w - 2, 1, t.linea);
        let mut fy = y + hc + g.p(2.0);
        for e in f.iter().take(n) {
            let a = alto(e);
            let cy = (fy + a / 2) as f32;
            match e {
                F::Vacio => { g.txt(l, "Ninguno de tus proyectos está usando un puerto", (x + g.p(14.0)) as f32, cy + 4.0 * g.s, 12.0, t.tenue); }
                F::Grupo(s) => { g.icono(l, Icono::Carpeta, (x + g.p(19.0)) as f32, cy + 2.0 * g.s, 12.0, t.acento); g.fuentes.texto_max(l, UI_B, 11.5 * g.s, s, (x + g.p(33.0)) as f32, cy + 6.0 * g.s, (w - g.p(50.0)) as f32, t.tenue); }
                F::Otros => {
                    let en = g.zona((x + g.p(5.0), fy, w - g.p(10.0), a), Accion::OtrosPuertos);
                    let c = if en { t.texto } else { t.apagado };
                    g.icono(l, if self.puertos.otros { Icono::Abajo } else { Icono::Derecha }, (x + g.p(19.0)) as f32, cy + 1.0 * g.s, 11.0, c);
                    g.txt(l, "Otros programas y servicios", (x + g.p(33.0)) as f32, cy + 5.0 * g.s, 11.5, c);
                }
                F::Puerto(p) => {
                    let r = (x + g.p(5.0), fy, w - g.p(10.0), a);
                    let ac = |b| Accion::Puerto(p.pid, p.puerto, b);
                    let en = g.zona(r, if p.proyecto.is_some() { ac(BotonPuerto::Abrir) } else { Accion::Nada });
                    if en { l.redondo(r.0, r.1, r.2, r.3, 7.0 * g.s, t.activo, 255); }
                    g.fuentes.texto(l, MONO, 12.5 * g.s, &p.puerto.to_string(), (x + g.p(33.0)) as f32, cy + 4.4 * g.s, t.texto);
                    // Los botones salen al pasar por encima.
                    let q = g.p(22.0);
                    let mut bx = r.0 + r.2 - q - g.p(4.0);
                    if en {
                        let mut bs = vec![];
                        if p.proyecto.is_some() && p.pid > 0 { bs.push((Icono::Cerrar, BotonPuerto::Detener)); }
                        if p.panel.is_some() { bs.push((Icono::Terminal, BotonPuerto::Ir)); }
                        bs.push((Icono::Copiar, BotonPuerto::Copiar));
                        bs.push((Icono::Mundo, BotonPuerto::Abrir));
                        for (i, b) in bs { g.boton(l, i, (bx, fy + (a - q) / 2, q, q), 13.0, false, ac(b)); bx -= q + g.p(1.0); }
                    } else if p.red { bx -= g.der(l, "visible en tu red", (r.0 + r.2 - g.p(9.0)) as f32, cy + 4.0 * g.s, 10.5, t.ambar) as i32; }
                    let tx = (x + g.p(86.0)) as f32;
                    g.txt_max(l, &p.nombre, tx, cy + 4.2 * g.s, 12.0, (bx + q) as f32 - tx - 6.0 * g.s, t.tenue);
                }
            }
            fy += a;
        }
    }
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn encuentra_un_puerto_propio() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let n = l.local_addr().unwrap().port();
        let v = super::leer(&[(std::process::id() as i32, 7)]);
        let p = v.iter().find(|p| p.puerto == n).expect("no aparece");
        assert_eq!((p.pid, p.panel, p.red), (std::process::id() as i32, Some(7), false));
        let l = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
        let n = l.local_addr().unwrap().port();
        assert!(super::leer(&[]).iter().any(|p| p.puerto == n && p.red && p.proyecto.as_deref() == Some("terminaluchi")));
    }
}
