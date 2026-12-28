//! Cuánto queda de cada suscripción. Lo dicen los propios agentes, con su sesión: aquí nunca se leen sus credenciales
//! ni se gasta un mensaje. Grok no lo informa, y así se muestra.
use crate::agentes::{self, AGENTES};
use crate::app::{Accion, App, Rect};
use crate::iconos::Icono;
use crate::interfaz::Grafico;
use crate::lienzo::{Lienzo, mezclar};
use crate::terminal::{Aviso, ahora_ms};
use crate::uso::hace;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::Stdio;

/// Una ventana de uso. `usado` va de 0 a 1; `vuelve`, en segundos desde 1970 (0: no se sabe); `dura`, en segundos.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Ventana { pub nombre: String, pub usado: f32, pub vuelve: u64, #[serde(default)] pub dura: u64 }
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Cuenta { #[serde(default)] pub plan: String, pub v: Vec<Ventana>, /** Cuándo se leyó. */ pub t: u64 }
#[derive(Default)]
pub struct Consumo { pub c: BTreeMap<String, Cuenta>, pub leyendo: usize, pub fallas: BTreeMap<String, String>, pedido: u64 }
const HORAS5: u64 = 5 * 3600;
const SEMANA: u64 = 7 * 86400;
/// No se vuelve a preguntar solo antes de esto.
const CADA: u64 = 5 * 60 * 1000;

impl Ventana {
    /// Lo que se usó, ya en cero si la ventana se reinició desde que se leyó.
    pub fn ahora(&self) -> f32 { if self.vuelve > 0 && self.vuelve <= ahora_ms() / 1000 { 0.0 } else { self.usado.clamp(0.0, 1.0) } }
    /// Por dónde iría si se gastara parejo.
    fn ritmo(&self) -> Option<f32> { let s = ahora_ms() / 1000; (self.dura > 0 && self.vuelve > s).then(|| 1.0 - ((self.vuelve - s) as f32 / self.dura as f32).min(1.0)) }
}
impl Consumo {
    fn ruta() -> std::path::PathBuf { crate::config::dir_estado().join("consumo.json") }
    pub fn leer() -> Self { Consumo { c: std::fs::read(Self::ruta()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(), ..Default::default() } }
    pub fn poner(&mut self, clave: &str, mut n: Cuenta) {
        if n.v.is_empty() { return; }
        n.t = ahora_ms();
        if let Some(a) = self.c.get(clave) {
            if n.plan.is_empty() { n.plan = a.plan.clone(); }
            // Lo que llega con cada respuesta no trae las semanas de cada modelo: se conservan las de antes.
            for v in &a.v { if !n.v.iter().any(|x| x.nombre == v.nombre) && v.vuelve > n.t / 1000 { n.v.push(v.clone()); } }
        }
        self.fallas.remove(clave);
        self.c.insert(clave.into(), n);
        crate::uso::guardar(&Self::ruta(), &serde_json::to_vec(&self.c).unwrap_or_default());
    }
    /// La ventana más apretada.
    pub fn peor(&self, clave: &str) -> Option<&Ventana> { self.c.get(clave)?.v.iter().max_by(|a, b| a.ahora().total_cmp(&b.ahora())) }
}
/// «2026-12-25T07:30:00+00:00» en segundos. Solo se usa la hora universal, que es la que dan.
fn fecha(s: &str) -> u64 {
    let n: Vec<i64> = s.get(..19).unwrap_or_default().split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse().ok()).collect();
    let [y, m, d, h, mi, se] = n[..] else { return 0 };
    let y = if m <= 2 { y - 1 } else { y };
    let e = y.div_euclid(400);
    let ye = y - e * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    ((e * 146_097 + ye * 365 + ye / 4 - ye / 100 + doy - 719_468) * 86400 + h * 3600 + mi * 60 + se).max(0) as u64
}
/// Lo que Claude manda con cada respuesta.
pub fn de_evento(i: &Value) -> Cuenta {
    let v = [("five_hour", "5 horas", HORAS5), ("seven_day", "Semana", SEMANA)].into_iter().filter_map(|(k, n, dura)| { let q = &i["unifiedWindows"][k]; Some(Ventana { nombre: n.into(), usado: q["utilization"].as_f64()? as f32, vuelve: q["resetsAt"].as_u64().unwrap_or(0), dura }) }).collect();
    Cuenta { v, ..Default::default() }
}
fn de_claude(r: &Value) -> Cuenta {
    let l = &r["rate_limits"];
    let uno = |q: &Value, n: String, dura: u64| Some(Ventana { nombre: n, usado: (q["utilization_precise"].as_f64().or(q["utilization"].as_f64()).or(q["percent_precise"].as_f64()).or(q["percent"].as_f64())? / 100.0) as f32, vuelve: fecha(q["resets_at"].as_str().unwrap_or_default()), dura });
    let mut v: Vec<Ventana> = [uno(&l["five_hour"], "5 horas".into(), HORAS5), uno(&l["seven_day"], "Semana".into(), SEMANA)].into_iter().flatten().collect();
    // Algunos modelos tienen además su propia semana.
    v.extend(l["limits"].as_array().into_iter().flatten().filter(|q| q["kind"] == "weekly_scoped").filter_map(|q| uno(q, format!("Semana de {}", q["scope"]["model"]["display_name"].as_str()?), SEMANA)));
    let p = r["subscription_type"].as_str().unwrap_or_default();
    Cuenta { plan: p[..p.len().min(1)].to_uppercase() + p.get(1..).unwrap_or_default(), v, t: 0 }
}
fn de_antigravity(r: &Value) -> Cuenta {
    let g = r["command"]["data"]["groups"].as_array().cloned().unwrap_or_default();
    let v = g.iter().flat_map(|g| g["buckets"].as_array().into_iter().flatten().filter_map(|b| {
        let (n, dura) = match b["window"].as_str()? { "5h" => ("5 horas".to_string(), HORAS5), "weekly" => ("Semana".into(), SEMANA), o => (o.to_string(), 0) };
        // Si hay varios grupos de modelos, se dice de cuál es.
        let de = g["name"].as_str().unwrap_or_default().trim_end_matches(" Models").trim_end_matches(" models").replace(" and ", " y ");
        Some(Ventana { nombre: if de.is_empty() { n } else { format!("{n} · {de}") }, usado: 1.0 - b["remaining_fraction"].as_f64()? as f32, vuelve: fecha(b["reset_time"].as_str().unwrap_or_default()), dura })
    }).collect::<Vec<_>>()).collect();
    Cuenta { v, ..Default::default() }
}
/// Ejecuta una orden de un agente y devuelve lo que dijo. Desde una carpeta propia y vacía, y sin esperarla para siempre.
pub fn consultar(clave: &str, args: &[&str]) -> Option<String> {
    let dir = crate::config::dir_estado().join("consulta");
    std::fs::create_dir_all(&dir).ok()?;
    let mut p = crate::sistema::orden(&agentes::ruta(clave)?.to_string_lossy()).args(args).current_dir(&dir).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut sal = p.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || { let mut s = String::new(); let _ = tx.send(sal.read_to_string(&mut s).map(|_| s)); });
    let r = rx.recv_timeout(std::time::Duration::from_secs(20));
    super::motor::tirar(&mut p);
    r.ok()?.ok()
}
fn preguntar(clave: &str) -> Result<Cuenta, String> {
    let ruta = agentes::ruta(clave).ok_or("no está instalado")?;
    let mut c = crate::sistema::orden(&ruta.to_string_lossy());
    let claude = clave == "claude";
    if claude { c.args(["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--no-session-persistence", "--setting-sources", "user"]); } else { c.args(["usage", "--json"]); }
    // En /tmp cualquiera del equipo podría dejar ajustes que el agente obedecería: se pregunta desde una carpeta propia y vacía.
    let dir = crate::config::dir_estado().join("consulta");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut p = c.current_dir(&dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let mut e = p.stdin.take().unwrap();
    if claude { for q in [json!({"type": "control_request", "request_id": "i", "request": {"subtype": "initialize"}}), json!({"type": "control_request", "request_id": "uso", "request": {"subtype": "get_usage", "skip_behaviors": true}})] { let _ = writeln!(e, "{q}"); } }
    let sal = p.stdout.take().unwrap();
    let p = std::sync::Arc::new(std::sync::Mutex::new(p));
    // Si no contesta, no se espera para siempre.
    let (vivo, q) = (std::sync::Arc::new(()), p.clone());
    let w = std::sync::Arc::downgrade(&vivo);
    std::thread::spawn(move || { for _ in 0..300 { std::thread::sleep(std::time::Duration::from_millis(100)); if w.upgrade().is_none() { return; } } super::motor::tirar(&mut q.lock().unwrap()); });
    let mut r = Err("no respondió".to_string());
    for l in BufReader::new(sal).split(b'\n').map_while(Result::ok) {
        let Ok(d) = serde_json::from_slice::<Value>(&l) else { continue };
        if claude {
            let q = &d["response"];
            if q["request_id"] != "uso" { continue; }
            r = if q["subtype"] == "success" { Ok(de_claude(&q["response"])) } else { Err(q["error"].as_str().unwrap_or("no lo informa").into()) };
        } else { r = Ok(de_antigravity(&d)); }
        break;
    }
    drop(e);
    drop(vivo);
    let mut p = p.lock().unwrap();
    super::motor::tirar(&mut p);
    r.and_then(|c| if c.v.is_empty() { Err("no informó ningún límite".into()) } else { Ok(c) })
}

impl App {
    /// Pregunta a cada agente. `fuerza`: aunque se haya preguntado hace poco.
    pub fn mirar_consumo(&mut self, fuerza: bool) {
        let ahora = ahora_ms();
        if self.consumo.leyendo > 0 || !fuerza && ahora.saturating_sub(self.consumo.pedido) < CADA { return; }
        self.consumo.pedido = ahora;
        let v: Vec<&'static str> = super::disponibles().into_iter().filter(|k| *k != "grok")
            // Antigravity comparte su sesión entre procesos: si está trabajando en un chat, no se enciende otro encima.
            .filter(|k| *k != "agy" || !self.paneles.values().filter_map(|p| p.charla.as_ref()).any(|c| c.motor.as_ref().is_some_and(|m| m.clave == "agy"))).collect();
        self.consumo.leyendo = v.len();
        let px = self.proxy.clone();
        // Uno tras otro, para no encender todo a la vez.
        std::thread::spawn(move || for k in v { let _ = px.send_event(Aviso::Consumo(k, preguntar(k))); });
        self.repintar();
    }
    pub fn llega_consumo(&mut self, clave: &'static str, r: Result<Cuenta, String>) {
        self.consumo.leyendo = self.consumo.leyendo.saturating_sub(1);
        match r { Ok(c) => self.consumo.poner(clave, c), Err(e) => { self.consumo.fallas.insert(clave.into(), e); } }
        self.repintar();
    }
    /// Las suscripciones, arriba de Estadísticas. Devuelve cuánto ocupó.
    pub fn pintar_consumo(&self, l: &mut Lienzo, g: &mut Grafico, z: Rect) -> i32 {
        let hay = super::disponibles_vistos(&self.instalados);
        if hay.is_empty() { return 0; }
        let (t, s) = (g.t, g.s);
        let m = g.p(22.0);
        let x0 = z.0 + m;
        let an = z.2 - 2 * m;
        g.txt_b(l, "Suscripciones", x0 as f32, (z.1 + g.p(25.0)) as f32, 12.5, t.texto);
        let q = g.p(24.0);
        let bx = x0 + an - q;
        g.boton(l, Icono::Restablecer, (bx, z.1 + g.p(9.0), q, q), 12.5, false, Accion::MirarConsumo);
        let ult = self.consumo.c.values().map(|c| c.t).max();
        let est = if self.consumo.leyendo > 0 { "Preguntando a tus agentes…".into() } else { ult.map_or(String::new(), |u| format!("hace {}", hace(u))) };
        g.der(l, &est, (bx - g.p(6.0)) as f32, (z.1 + g.p(25.0)) as f32, 11.0, t.apagado);
        // Una tarjeta por agente; cuántas por fila, según el ancho.
        let sep = g.p(12.0);
        let por = ((an + sep) / (g.p(250.0) + sep)).clamp(1, hay.len() as i32);
        let w = (an - sep * (por - 1)) / por;
        let filas = |k: &str| self.consumo.c.get(k).map_or(1, |c| c.v.len().clamp(1, 4)) as i32;
        let mut y = z.1 + g.p(42.0);
        for grupo in hay.chunks(por as usize) {
            let h = g.p(46.0) + grupo.iter().map(|k| filas(k)).max().unwrap_or(1) * g.p(36.0);
            for (i, k) in grupo.iter().copied().enumerate() {
                let x = x0 + i as i32 * (w + sep);
                let a = &AGENTES[super::motor::agente(k) as usize];
                l.redondo(x, y, w, h, 10.0 * s, t.barra, 255);
                l.borde(x, y, w, h, 10.0 * s, mezclar(t.barra, t.texto, 14), 255);
                let cy = (y + g.p(22.0)) as f32;
                g.icono(l, a.icono, (x + g.p(20.0)) as f32, cy, 14.0, a.color);
                let fin = g.txt_b(l, a.nombre, (x + g.p(34.0)) as f32, cy + 4.4 * s, 12.5, t.texto);
                let c = self.consumo.c.get(k);
                if let Some(p) = c.map(|c| &c.plan).filter(|p| !p.is_empty()) { g.txt(l, p, fin + 8.0 * s, cy + 4.4 * s, 11.5, t.apagado); }
                let (bx, bw) = (x + g.p(14.0), w - g.p(28.0));
                let mut by = y + g.p(42.0);
                let Some(c) = c.filter(|c| !c.v.is_empty()) else {
                    let q = if k == "grok" { "No informa cuánto le queda" } else if self.consumo.leyendo > 0 { "Preguntando…" } else { self.consumo.fallas.get(k).map_or("Aún no se ha preguntado", |e| e) };
                    g.txt_max(l, q, bx as f32, (by + g.p(13.0)) as f32, 12.0, bw as f32, t.tenue);
                    continue;
                };
                for v in c.v.iter().take(4) {
                    let u = v.ahora();
                    // Se avisa con el color solo cuando importa.
                    let col = if u >= 0.9 { t.rojo } else if u >= 0.75 { t.ambar } else { agentes::visible(a.color, &t) };
                    let der = format!("{} % libre", ((1.0 - u) * 100.0).round());
                    let r = g.der(l, &der, (bx + bw) as f32, (by + g.p(10.0)) as f32, 11.5, if u >= 0.75 { col } else { t.texto });
                    let n = if v.vuelve > ahora_ms() / 1000 { format!("{}  ·  vuelve en {}", v.nombre, falta(v.vuelve - ahora_ms() / 1000)) } else { v.nombre.clone() };
                    g.txt_max(l, &n, bx as f32, (by + g.p(10.0)) as f32, 11.5, bw as f32 - r - 8.0 * s, t.tenue);
                    let (ry, rh) = (by + g.p(17.0), g.p(6.0));
                    l.redondo(bx, ry, bw, rh, 3.0 * s, t.activo, 255);
                    if u > 0.0 { l.redondo(bx, ry, ((bw as f32 * u) as i32).max(rh), rh, 3.0 * s, col, 255); }
                    // La raya marca por dónde irías gastando parejo.
                    if let Some(p) = v.ritmo() { let px = bx + (bw as f32 * p) as i32; l.rect(px - 1, ry - g.p(2.0), g.p(1.5).max(1) + 1, rh + g.p(4.0), t.texto); }
                    by += g.p(36.0);
                }
            }
            y += h + sep;
        }
        y - z.1
    }
}
pub fn falta(s: u64) -> String {
    match s { 0..=3599 => format!("{} min", (s / 60).max(1)), 3600..=86399 => format!("{} h {} min", s / 3600, s % 3600 / 60), _ => format!("{} d {} h", s / 86400, s % 86400 / 3600) }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn entiende_a_cada_uno() {
        assert_eq!((fecha("1970-01-02T00:00:01Z"), fecha("2026-12-25T07:30:00+00:00"), fecha("2028-02-29T00:00:00Z"), fecha("nada")), (86401, 1_798_183_800, 1_835_395_200, 0));
        let c = de_claude(&json!({"subscription_type": "max", "rate_limits": {"five_hour": {"utilization": 30, "utilization_precise": 29.4, "resets_at": "2026-12-25T07:30:00+00:00"}, "seven_day": null, "limits": [{"kind": "weekly_scoped", "percent": 5, "resets_at": "2026-12-31T02:00:00+00:00", "scope": {"model": {"display_name": "Fable"}}}, {"kind": "session", "percent": 1}]}}));
        assert_eq!((c.plan.as_str(), c.v.len(), c.v[1].nombre.as_str()), ("Max", 2, "Semana de Fable"));
        assert!((c.v[0].usado - 0.294).abs() < 1e-4 && c.v[0].vuelve == 1_798_183_800);
        // Con cada respuesta viene de 0 a 1 y en segundos.
        let e = de_evento(&json!({"unifiedWindows": {"five_hour": {"utilization": 0.19, "resetsAt": 5}, "seven_day": {"utilization": 0.37, "resetsAt": 6}}}));
        assert_eq!((e.v[0].usado, e.v[1].vuelve), (0.19, 6));
        // Una ventana que ya se reinició está libre.
        assert_eq!(e.v[0].ahora(), 0.0);
        let a = de_antigravity(&json!({"command": {"data": {"groups": [{"name": "Gemini Models", "buckets": [{"window": "weekly", "remaining_fraction": 0.75, "reset_time": "2027-01-01T05:56:48Z"}]}]}}}));
        assert_eq!((a.v[0].nombre.as_str(), a.v[0].usado), ("Semana · Gemini", 0.25));
        assert!(de_claude(&Value::Null).v.is_empty() && de_antigravity(&Value::Null).v.is_empty());
        assert_eq!(falta(7500), "2 h 5 min");
    }
}
