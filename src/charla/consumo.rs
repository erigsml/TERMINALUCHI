//! Cuánto queda de cada suscripción. Lo dicen los propios agentes, con su sesión: aquí nunca se leen sus credenciales
//! ni se gasta un mensaje. Grok no lo informa, y así se muestra. Es la página «Uso»; Estadísticas va aparte.
use crate::agentes::{self, AGENTES};
use crate::app::{Accion, App, Rect};
use crate::iconos::Icono;
use crate::interfaz::Grafico;
use crate::lienzo::Lienzo;
use crate::terminal::{Aviso, ahora_ms};
use crate::uso::{corto, hace};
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
pub struct Consumo { pub c: BTreeMap<String, Cuenta>, pub leyendo: usize, pub fallas: BTreeMap<String, String>, pub gastado: Gastos, /** Cuánto se bajó en la página. */ pub des: f32, pedido: u64 }
/// Tokens de cada agente: hoy, en 7 días y en 30.
pub type Gastos = BTreeMap<&'static str, [u64; 3]>;
const HORAS5: u64 = 5 * 3600;
const SEMANA: u64 = 7 * 86400;
const MES: u64 = 30 * 86400;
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
/// opencode suma lo de su cuenta: el plan Go y los presupuestos que le hayan puesto. Con solo modelos gratis no hay nada que medir.
fn de_opencode(r: &Value) -> Cuenta {
    let d = &r["data"];
    let ventana = |nombre: String, q: &Value, usado: f64, dura| Ventana { nombre, usado: usado as f32, vuelve: q["resetsAt"].as_f64().unwrap_or(0.0) as u64 / 1000, dura };
    let mut v: Vec<Ventana> = [("rolling", "5 horas", HORAS5), ("weekly", "Semana", SEMANA), ("monthly", "Mes", MES)].into_iter().filter_map(|(k, n, dura)| { let q = &d["go"][k]; Some(ventana(n.into(), q, if q["limited"] == true { 1.0 } else { q["percent"].as_f64()? / 100.0 }, dura)) }).collect();
    v.extend(d["budgets"].as_array().into_iter().flatten().filter_map(|q| {
        let (de, tope) = (q["models"].as_array().into_iter().flatten().filter_map(|m| m["name"].as_str()).collect::<Vec<_>>().join(", "), q["limit"].as_f64()?);
        Some(ventana(if de.is_empty() { "Presupuesto".into() } else { format!("Presupuesto · {de}") }, q, if tope > 0.0 { q["spent"].as_f64()? / tope } else { 1.0 }, 0))
    }));
    Cuenta { plan: if d["go"].is_object() { "Go".into() } else { String::new() }, v, t: 0 }
}
fn gasto_opencode(r: &Value) -> u64 { let q = &r["tokens"]; [&q["input"], &q["output"], &q["reasoning"], &q["cache"]["read"], &q["cache"]["write"]].iter().filter_map(|n| n.as_u64()).sum() }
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
    if clave == "opencode" {
        let r: Value = consultar(clave, &["api", "GET", "/api/experimental/usage/limits", "--standalone"]).and_then(|s| serde_json::from_str(&s).ok()).ok_or("no respondió")?;
        let c = de_opencode(&r);
        return if c.v.is_empty() { Err("Sin un plan de opencode conectado: no hay límite que medir".into()) } else { Ok(c) };
    }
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
        self.indexar();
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
    /// Los tokens que contó cada agente en sus propios archivos. Antigravity no los guarda de forma legible.
    pub fn contar_gastado(&self) {
        let (px, abierto) = (self.proxy.clone(), agentes::ruta("opencode").is_some());
        std::thread::spawn(move || {
            let [claude, grok] = crate::uso::gastado();
            let mut v = Gastos::from([("claude", claude), ("grok", grok)]);
            let _ = px.send_event(Aviso::Gastado(v.clone()));
            if !abierto { return; }
            let dias = ["0", "6", "29"].map(|d| consultar("opencode", &["stats", "--json", "--days", d, "--standalone"]).map_or(0, |s| gasto_opencode(&serde_json::from_str(&s).unwrap_or_default())));
            v.insert("opencode", dias);
            let _ = px.send_event(Aviso::Gastado(v));
        });
    }
    /// La página de Uso: cada agente con sus ventanas, cuándo vuelve cada una y lo que lleva gastado.
    pub fn pintar_consumo(&mut self, l: &mut Lienzo, g: &mut Grafico, z: Rect) {
        let hay = super::disponibles_vistos(&self.instalados);
        let (t, s) = (g.t, g.s);
        let w = (z.2 - 2 * g.p(32.0)).min(g.p(880.0)).max(g.p(120.0));
        let x = z.0 + (z.2 - w) / 2;
        if l.mural.is_some() { l.rect_a(z.0, z.1, z.2, z.3, t.fondo, 110); }
        // Con poco ancho, el nombre va encima de sus ventanas en vez de al lado.
        let junto = w >= g.p(640.0);
        let (hf, ha, aire, minimo) = (g.p(30.0), g.p(30.0), g.p(20.0), g.p(44.0));
        let gastos = |c: &Consumo, k: &str| c.gastado.get(k).copied().filter(|v| v[2] > 0);
        let alto = |c: &Consumo, k: &str| {
            let n = c.c.get(k).map_or(1, |c| c.v.len().max(1)) + gastos(c, k).is_some() as usize;
            2 * aire + if junto { (n as i32 * hf).max(minimo) } else { ha + n as i32 * hf }
        };
        let cabeza = g.p(92.0);
        let total = cabeza + hay.iter().map(|k| alto(&self.consumo, k)).sum::<i32>() + g.p(16.0);
        self.consumo.des = self.consumo.des.clamp(0.0, (total - z.3).max(0) as f32);
        let mut y = z.1 - self.consumo.des as i32;
        g.txt_b(l, "Uso", x as f32, (y + g.p(44.0)) as f32, 23.0, t.texto);
        g.txt_max(l, "Lo que te queda y cuándo vuelve. La raya marca por dónde irías gastando parejo.", x as f32, (y + g.p(67.0)) as f32, 13.0, w as f32, t.tenue);
        let q = g.p(26.0);
        g.boton(l, Icono::Restablecer, (x + w - q, y + g.p(24.0), q, q), 13.5, false, Accion::MirarConsumo);
        let ult = self.consumo.c.values().map(|c| c.t).max();
        let est = if self.consumo.leyendo > 0 { "Preguntando a tus agentes…".into() } else { ult.map_or(String::new(), |u| format!("hace {}", hace(u))) };
        g.der(l, &est, (x + w - q) as f32 - 7.0 * s, (y + g.p(41.0)) as f32, 11.5, t.apagado);
        y += cabeza;
        if hay.is_empty() { g.txt(l, "Aquí saldrán tus agentes cuando instales alguno", x as f32, (y + g.p(14.0)) as f32, 13.0, t.tenue); }
        let nombres = self.consumo.c.values().flat_map(|c| &c.v).fold(60.0 * s, |m, v| g.ancho(&v.nombre, 12.5).max(m)).min(if junto { 170.0 } else { 120.0 } * s) as i32 + g.p(16.0);
        for k in hay {
            let a = &AGENTES[super::motor::agente(k) as usize];
            l.rect(x, y, w, 1, t.linea);
            let c = self.consumo.c.get(k);
            let plan = c.map(|c| c.plan.as_str()).unwrap_or_default();
            let cy = y + aire + hf / 2;
            g.icono(l, a.icono, (x + g.p(9.0)) as f32, cy as f32, 17.0, a.color);
            let fin = g.txt_b(l, a.nombre, (x + g.p(28.0)) as f32, cy as f32 + 4.7 * s, 14.0, t.texto);
            if junto { g.txt_max(l, plan, (x + g.p(28.0)) as f32, cy as f32 + 23.0 * s, 12.0, 150.0 * s, t.apagado); } else { g.txt(l, plan, fin + 9.0 * s, cy as f32 + 4.7 * s, 12.0, t.apagado); }
            let bx = if junto { x + g.p(196.0) } else { x };
            let an = x + w - bx;
            // Nombre, barra, lo que queda y cuándo vuelve, en columnas que coinciden entre agentes.
            let (cn, cl, cv) = (nombres, g.p(76.0), g.p(98.0));
            let (rx, rw) = (bx + cn, (an - cn - cl - cv).max(g.p(24.0)));
            let mut cy = cy + if junto { 0 } else { ha };
            let ahora = ahora_ms() / 1000;
            match c.filter(|c| !c.v.is_empty()) {
                None => {
                    let q = if k == "grok" { "No informa cuánto le queda" } else if self.consumo.leyendo > 0 { "Preguntando…" } else { self.consumo.fallas.get(k).map_or("Aún no se le ha preguntado", |e| e) };
                    g.txt_max(l, q, bx as f32, cy as f32 + 4.4 * s, 12.5, an as f32, t.tenue);
                    cy += hf;
                }
                Some(c) => for v in &c.v {
                    let (u, b) = (v.ahora(), cy as f32 + 4.4 * s);
                    // Se avisa con el color solo cuando importa.
                    let col = if u >= 0.9 { t.rojo } else if u >= 0.75 { t.ambar } else { agentes::visible(a.color, &t) };
                    g.txt_max(l, &v.nombre, bx as f32, b, 12.5, cn as f32 - 12.0 * s, t.texto);
                    let rh = g.p(6.0);
                    let ry = cy - rh / 2;
                    l.redondo(rx, ry, rw, rh, 3.0 * s, t.activo, 255);
                    if u > 0.0 { l.redondo(rx, ry, ((rw as f32 * u) as i32).max(rh), rh, 3.0 * s, col, 255); }
                    // La raya marca por dónde irías gastando parejo.
                    if let Some(p) = v.ritmo() { l.rect(rx + (rw as f32 * p) as i32 - 1, ry - g.p(3.0), g.p(1.5).max(1) + 1, rh + g.p(6.0), t.texto); }
                    g.der(l, &format!("{} % libre", ((1.0 - u) * 100.0).round()), (rx + rw + cl) as f32, b, 12.5, if u >= 0.75 { col } else { t.texto });
                    if v.vuelve > ahora { g.der(l, &format!("en {}", falta(v.vuelve - ahora)), (x + w) as f32, b, 12.0, t.apagado); }
                    cy += hf;
                },
            }
            if let Some(v) = gastos(&self.consumo, k) {
                let b = cy as f32 + 4.4 * s;
                g.txt(l, "Tokens", bx as f32, b, 12.5, t.tenue);
                let mut tx = rx as f32;
                for (n, q) in v.into_iter().zip(["hoy", "en 7 días", "en 30 días"]) {
                    tx = g.txt(l, &corto(n), tx, b, 12.5, t.texto) + 5.0 * s;
                    tx = g.txt(l, q, tx, b, 12.0, t.apagado) + 20.0 * s;
                }
            }
            y += alto(&self.consumo, k);
        }
        if total > z.3 { let h = (z.3 * z.3 / total).max(g.p(28.0)); l.redondo(z.0 + z.2 - g.p(6.0), z.1 + ((z.3 - h) as f32 * self.consumo.des / (total - z.3) as f32) as i32, g.p(3.0), h, 1.5 * s, t.activo, 255); }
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
        let o = de_opencode(&json!({"data": {"go": {"rolling": {"percent": 40, "limited": false, "resetsAt": 1_798_183_800_000u64}, "weekly": {"percent": 90, "limited": true, "resetsAt": 5000}, "monthly": {"percent": 5, "limited": false, "resetsAt": 5000}}, "budgets": [{"limit": 20, "spent": 5, "models": [], "resetsAt": 5000}]}}));
        assert_eq!((o.plan.as_str(), o.v.iter().map(|v| (v.nombre.as_str(), v.usado)).collect::<Vec<_>>(), o.v[0].vuelve), ("Go", vec![("5 horas", 0.4), ("Semana", 1.0), ("Mes", 0.05), ("Presupuesto", 0.25)], 1_798_183_800));
        assert!(de_opencode(&json!({"data": null})).v.is_empty());
        assert_eq!(gasto_opencode(&json!({"tokens": {"input": 1, "output": 2, "reasoning": 3, "cache": {"read": 4, "write": 5}}})), 15);
        assert_eq!(falta(7500), "2 h 5 min");
    }
}
