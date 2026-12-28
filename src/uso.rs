//! Historial de sesiones y estadísticas de uso, leídos de los archivos locales de cada agente.
//!
//! La primera vez se recorren todas las transcripciones; después solo lo que se haya agregado.
use crate::agentes::{ANTIGRAVITY, CLAUDE, GROK};
use crate::config::{dir_cache, home};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Sesion { pub agente: u8, pub id: String, pub titulo: String, pub cwd: PathBuf, pub t: u64, /** Es del chat, no de una terminal. */ pub chat: bool }
#[derive(Default, Debug)]
pub struct Indice { pub sesiones: Vec<Sesion>, pub fuera: HashSet<String> }

#[derive(Serialize, Deserialize, Default)]
struct Ficha { off: u64, titulo: String, propio: bool, primero: String, cwd: String, t: u64 }
#[derive(Serialize, Deserialize, Default)]
struct Meta { version: u32, archivos: BTreeMap<String, Ficha>, modelos: Vec<String> }

/// Registro fijo de 40 bytes en `registros.bin`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Reg { id: u64, entrada: u64, cache: u64, salida: u32, ts: u32, ses: u32, modelo: u16, tipo: u8, agente: u8 }
const USO: u8 = 0;
const TURNO: u8 = 1;

#[derive(Deserialize)]
struct LUso { timestamp: Option<String>, message: Option<LMsg> }
#[derive(Deserialize)]
struct LMsg { id: Option<String>, model: Option<String>, usage: Option<LU> }
#[derive(Deserialize)]
struct LU {
    #[serde(default)] input_tokens: Option<u64>, #[serde(default)] output_tokens: Option<u64>,
    #[serde(default)] cache_read_input_tokens: Option<u64>, #[serde(default)] cache_creation_input_tokens: Option<u64>,
}

fn hash(s: &[u8]) -> u64 { s.iter().fold(0xcbf29ce484222325, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3)) }

/// "2026-12-21T12:34:38.665Z" → segundos desde 1970.
fn epoca(s: &str) -> Option<u32> {
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let y2 = if m <= 2 { y - 1 } else { y };
    let e = y2.div_euclid(400);
    let yoe = y2 - e * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let dias = e * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
    Some((dias * 86400 + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)?) as u32)
}
fn recorrer(d: &Path, prof: u8, fin: &str, f: &mut impl FnMut(PathBuf, u64, u64)) {
    let Ok(r) = std::fs::read_dir(d) else { return };
    for e in r.flatten() {
        let Ok(t) = e.file_type() else { continue };
        if t.is_dir() { if prof < 6 { recorrer(&e.path(), prof + 1, fin, f) } }
        else if e.file_name().as_encoded_bytes().ends_with(fin.as_bytes()) {
            if let Ok(m) = e.metadata() {
                let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
                f(e.path(), m.len(), t);
            }
        }
    }
}

fn limpiar(p: &str) -> String { p.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(90).collect() }

/// Pone al día la caché y devuelve el historial de sesiones.
pub fn indexar() -> Indice {
    let (fm, fr) = (dir_cache().join("indice.json"), dir_cache().join("registros.bin"));
    let mut meta: Meta = std::fs::read(&fm).ok().and_then(|b| serde_json::from_slice(&b).ok()).filter(|m: &Meta| m.version == 1).unwrap_or_default();
    if meta.version != 1 { meta.version = 1; let _ = std::fs::remove_file(&fr); }
    let mut regs: Vec<Reg> = Vec::new();
    let raiz = home().join(".claude/projects");
    let mut vistos = HashSet::new();
    let mut lista = Vec::new();
    recorrer(&raiz, 0, ".jsonl", &mut |p, n, t| lista.push((p, n, t)));
    let mut cambio = false;
    use memchr::memmem::Finder;
    let (b_uso, b_tit, b_pro, b_dur, b_usr) = (Finder::new(b"\"usage\":{"), Finder::new(b"\"type\":\"ai-title\""), Finder::new(b"\"type\":\"custom-title\""), Finder::new(b"\"subtype\":\"turn_duration\""), Finder::new(b"\"type\":\"user\""));
    for (p, n, t) in lista {
        let k = p.strip_prefix(&raiz).unwrap_or(&p).to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/");
        vistos.insert(k.clone());
        let f = meta.archivos.entry(k.clone()).or_default();
        if n < f.off { f.off = 0; }
        if n == f.off { continue; }
        let Ok(arch) = std::fs::File::open(&p) else { continue };
        let Ok(m) = (unsafe { memmap2::Mmap::map(&arch) }) else { continue };
        let Some(fin) = memchr::memrchr(b'\n', &m).map(|i| i + 1).filter(|&i| i as u64 > f.off) else { continue };
        cambio = true;
        f.t = t;
        // <proyecto>/<sesión>.jsonl  o  <proyecto>/<sesión>/subagents/…
        let ses = hash(k.split('/').nth(1).unwrap_or(&k).trim_end_matches(".jsonl").as_bytes()) as u32;
        for l in m[f.off as usize..fin].split(|&c| c == b'\n') {
            if l.len() < 20 { continue; }
            // El tipo va casi siempre al principio; el uso, al final: se mira todo pero sin interpretar.
            if b_uso.find(l).is_some() {
                let Ok(v) = serde_json::from_slice::<LUso>(l) else { continue };
                let (Some(ts), Some(msg)) = (v.timestamp.as_deref().and_then(epoca), v.message) else { continue };
                let (Some(id), Some(mo), Some(u)) = (msg.id, msg.model, msg.usage) else { continue };
                if mo.starts_with('<') { continue; }
                let mi = meta.modelos.iter().position(|x| *x == mo).unwrap_or_else(|| { meta.modelos.push(mo); meta.modelos.len() - 1 });
                let cache = u.cache_read_input_tokens.unwrap_or(0);
                regs.push(Reg { id: hash(id.as_bytes()), entrada: u.input_tokens.unwrap_or(0) + cache + u.cache_creation_input_tokens.unwrap_or(0), cache,
                    salida: u.output_tokens.unwrap_or(0) as u32, ts, ses, modelo: mi as u16, tipo: USO, agente: CLAUDE });
            } else if b_dur.find(l).is_some() {
                let Ok(v) = serde_json::from_slice::<serde_json::Value>(l) else { continue };
                if let (Some(ts), Some(ms), Some(id)) = (v["timestamp"].as_str().and_then(epoca), v["durationMs"].as_u64(), v["uuid"].as_str()) {
                    regs.push(Reg { id: hash(id.as_bytes()), entrada: ms, cache: 0, salida: 0, ts, ses, modelo: 0, tipo: TURNO, agente: CLAUDE });
                }
            } else if l.len() < 4096 && (b_tit.find(l).is_some() || b_pro.find(l).is_some()) {
                let Ok(v) = serde_json::from_slice::<serde_json::Value>(l) else { continue };
                if let Some(t) = v["customTitle"].as_str() { f.titulo = limpiar(t); f.propio = true; }
                else if let (Some(t), false) = (v["aiTitle"].as_str(), f.propio) { f.titulo = limpiar(t); }
            } else if (f.primero.is_empty() || f.cwd.is_empty()) && l.len() < 2 << 20 && b_usr.find(l).is_some() {
                let Ok(v) = serde_json::from_slice::<serde_json::Value>(l) else { continue };
                if let Some(c) = v["cwd"].as_str() { if f.cwd.is_empty() { f.cwd = c.into(); } }
                let c = &v["message"]["content"];
                let t = c.as_str().or_else(|| c.as_array().and_then(|a| a.iter().filter_map(|x| x["text"].as_str()).find(|t| !t.starts_with('<')))).unwrap_or("");
                if v["isMeta"] != true && !t.starts_with('<') && f.primero.is_empty() { f.primero = limpiar(t); }
            }
        }
        f.off = fin as u64;
    }
    if cambio {
        let b = unsafe { std::slice::from_raw_parts(regs.as_ptr() as *const u8, std::mem::size_of_val(&regs[..])) };
        // Primero los registros: si se corta a medias, repetir es inocuo (se descartan por id).
        let ok = std::fs::OpenOptions::new().create(true).append(true).open(&fr).and_then(|mut a| a.write_all(b)).is_ok();
        if ok { guardar(&fm, &serde_json::to_vec(&meta).unwrap_or_default()); }
    }
    let mut s: Vec<Sesion> = meta.archivos.iter().filter(|(k, f)| vistos.contains(*k) && k.matches('/').count() == 1 && !(f.titulo.is_empty() && f.primero.is_empty())).map(|(k, f)| Sesion {
        agente: CLAUDE, id: k.rsplit('/').next().unwrap().trim_end_matches(".jsonl").into(),
        titulo: if f.titulo.is_empty() { f.primero.clone() } else { f.titulo.clone() }, cwd: f.cwd.clone().into(), t: f.t, chat: false,
    }).collect();
    s.extend(antigravity());
    s.extend(grok(None));
    let s = juntar(s, crate::charla::recientes(usize::MAX));
    let fuera = crate::agentes::claudes_abiertos().into_iter().map(|f| f.session_id).collect();
    crate::sistema::soltar_memoria();
    Indice { sesiones: s, fuera }
}

/// Las de terminal y los chats en una lista. Lo que un agente guardó de un chat no se repite como si fuera de terminal,
/// y no sale lo que ya no se puede retomar porque su carpeta no existe.
fn juntar(mut s: Vec<Sesion>, chats: Vec<crate::charla::Reciente>) -> Vec<Sesion> {
    let de_chat: HashSet<&str> = chats.iter().flat_map(|c| c.sesiones()).collect();
    // Preguntar por una ruta de red podría tardar, o entregar tus credenciales en Windows.
    s.retain(|s| !de_chat.contains(s.id.as_str()) && (s.cwd.as_os_str().is_empty() || crate::visor::de_red(&s.cwd.to_string_lossy()) || s.cwd.is_dir()));
    s.extend(chats.iter().map(|c| Sesion { agente: crate::charla::motor::agente(&c.motor), id: c.id.clone(), titulo: if c.titulo.trim().is_empty() { "Chat".into() } else { limpiar(&c.titulo) }, cwd: c.casa(), t: c.t, chat: true }));
    s.sort_by_key(|s| std::cmp::Reverse(s.t));
    s
}

pub fn guardar(p: &Path, b: &[u8]) {
    let t = p.with_extension(format!("tmp{}", std::process::id()));
    // Guarda comandos y carpetas: solo los lee su dueño.
    use std::io::Write;
    if crate::sistema::privado(std::fs::OpenOptions::new().write(true).create(true).truncate(true)).open(&t).and_then(|mut f| f.write_all(b)).is_ok() { let _ = std::fs::rename(&t, p); }
}

/// Las de Grok: una carpeta por proyecto, y en cada una sus sesiones. Con `solo`, las de ese proyecto.
pub fn grok(solo: Option<&Path>) -> Vec<Sesion> { grok_en(&home().join(".grok/sessions"), solo) }
fn grok_en(raiz: &Path, solo: Option<&Path>) -> Vec<Sesion> {
    #[derive(Deserialize)]
    struct Info { id: String, cwd: PathBuf }
    #[derive(Deserialize)]
    struct R { info: Info, #[serde(default)] generated_title: Option<String>, #[serde(default)] session_summary: Option<String>, updated_at: String, #[serde(default)] num_chat_messages: u32, #[serde(default)] session_kind: Option<String> }
    let en = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>();
    let de = match solo { Some(c) => vec![raiz.join(c.to_string_lossy().bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>())], None => en(raiz) };
    de.iter().flat_map(|d| en(d)).filter_map(|d| {
        let r: R = serde_json::from_slice(&std::fs::read(d.join("summary.json")).ok()?).ok()?;
        // Sin mensajes no hay nada que retomar, y las «headless» las lanzó un programa, no la persona.
        if r.num_chat_messages == 0 || r.session_kind.as_deref() == Some("headless") { return None; }
        let titulo = [r.generated_title, r.session_summary].into_iter().flatten().map(|t| limpiar(&t)).find(|t| !t.is_empty()).unwrap_or_else(|| "Conversación".into());
        Some(Sesion { agente: GROK, id: r.info.id, titulo, cwd: r.info.cwd, t: epoca(&r.updated_at)? as u64 * 1000, chat: false })
    }).collect()
}
pub fn antigravity() -> Vec<Sesion> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct H { display: Option<String>, timestamp: Option<u64>, workspace: Option<String>, conversation_id: Option<String>, r#type: Option<String> }
    let b = std::fs::read(home().join(".gemini/antigravity-cli/history.jsonl")).unwrap_or_default();
    let mut m: HashMap<String, Sesion> = HashMap::new();
    for l in b.split(|&c| c == b'\n') {
        let Ok(h) = serde_json::from_slice::<H>(l) else { continue };
        let Some(id) = h.conversation_id else { continue };
        let s = m.entry(id.clone()).or_insert_with(|| Sesion { agente: ANTIGRAVITY, id, titulo: String::new(), cwd: h.workspace.unwrap_or_default().into(), t: 0, chat: false });
        s.t = s.t.max(h.timestamp.unwrap_or(0));
        if s.titulo.is_empty() && h.r#type.is_none() { s.titulo = limpiar(&h.display.unwrap_or_default()); }
    }
    m.into_values().map(|mut s| { if s.titulo.is_empty() { s.titulo = "Conversación".into(); } s }).collect()
}

#[derive(Default, Debug, Clone)]
pub struct Resumen {
    pub dias: u32,
    pub filtro: Option<u8>,
    pub rango: String,
    pub entrada: u64, pub salida: u64, pub cache: u64, pub tareas: u32, pub turnos: u32, pub ms: u64,
    /// Cambio en % frente al periodo anterior: entrada, salida, tareas, tiempo.
    pub delta: [Option<i64>; 4],
    /// Por tramo: entrada, salida, tareas, ms.
    pub serie: Vec<[u64; 4]>,
    pub activos: u32,
    pub primer_dia: String,
    pub medio_dia: String,
    pub calor: [[u64; 24]; 7],
    pub modelos: Vec<(String, u64, u64, u32)>,
    pub agentes: Vec<(u8, u64, u64, u64, u32)>,
}
const MES: [&str; 12] = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"];

fn nombre_modelo(m: &str) -> String {
    let Some(r) = m.strip_prefix("claude-") else { return m.into() };
    let p: Vec<&str> = r.split('-').filter(|x| !(x.len() >= 8 && x.bytes().all(|b| b.is_ascii_digit()))).collect();
    let (num, nom): (Vec<&str>, Vec<&str>) = p.into_iter().partition(|x| x.bytes().all(|b| b.is_ascii_digit()));
    let n = nom.join(" ");
    let mut c = n.chars();
    format!("{}{} {}", c.next().map(|x| x.to_uppercase().to_string()).unwrap_or_default(), c.as_str(), num.join("."))
}

fn registros() -> HashMap<u64, Reg> {
    let b = std::fs::read(dir_cache().join("registros.bin")).unwrap_or_default();
    const N: usize = std::mem::size_of::<Reg>();
    // El mismo mensaje puede aparecer varias veces (respuesta por partes, sesión bifurcada): vale el mayor.
    let mut u: HashMap<u64, Reg> = HashMap::with_capacity(b.len() / N / 2);
    for c in b.chunks_exact(N) {
        let r = unsafe { std::ptr::read_unaligned(c.as_ptr() as *const Reg) };
        u.entry(r.id).and_modify(|x| if r.salida > x.salida { *x = Reg { ts: x.ts, ..r } }).or_insert(r);
    }
    u
}
/// Los tokens de Claude y de Grok, de entrada y de salida: hoy, en 7 días y en 30.
pub fn gastado() -> [[u64; 3]; 2] {
    let hoy = crate::sistema::local((crate::terminal::ahora_ms() / 1000) as u32).0;
    let mut s = [[0; 3]; 2];
    let mut suma = |k: usize, ts: u32, n: u64| { let d = hoy - crate::sistema::local(ts).0; for (i, m) in [1, 7, 30].into_iter().enumerate() { if (0..m).contains(&d) { s[k][i] += n; } } };
    for r in registros().values().filter(|r| r.tipo == USO && r.agente == CLAUDE) { suma(0, r.ts, r.entrada + r.salida as u64); }
    recorrer(&home().join(".grok/sessions"), 0, "usage.json", &mut |p, _, _| {
        let v: serde_json::Value = std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        for t in v["turns"].as_array().into_iter().flatten() { if let (Some(ts), Some(n)) = (t["endedAt"].as_str().and_then(epoca), t["totalTokens"].as_u64()) { suma(1, ts, n); } }
    });
    crate::sistema::soltar_memoria();
    s
}

/// `dias` = 0 significa todo.
pub fn resumir(dias: u32, filtro: Option<u8>) -> Resumen {
    let u = registros();
    let meta: Meta = std::fs::read(dir_cache().join("indice.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let hoy_ts = (crate::terminal::ahora_ms() / 1000) as u32;
    let hoy = crate::sistema::local(hoy_ts).0;
    let primero = u.values().filter(|r| filtro.is_none_or(|f| f == r.agente)).map(|r| r.ts).min().unwrap_or(hoy_ts);
    let largo = if dias == 0 { (hoy - crate::sistema::local(primero).0 + 1).max(1) } else { dias as i32 };
    let ini = hoy - largo + 1;
    let ag = antigravity();
    let mut s = Resumen { dias, filtro, ..Default::default() };
    let tramos = largo.min(90);
    s.serie = vec![[0; 4]; tramos as usize];
    let tramo = |d: i32| ((d - ini) as i64 * tramos as i64 / largo as i64) as usize;
    let (mut ant, mut tareas, mut tareas_ant, mut activos) = ([0u64; 4], HashSet::new(), HashSet::new(), HashSet::new());
    let mut tarea_tramo = HashSet::new();
    let mut mod_: HashMap<u16, (u64, u64, HashSet<u32>)> = HashMap::new();
    let mut por_ag: BTreeMap<u8, (u64, u64, u64, HashSet<u32>)> = BTreeMap::new();
    for r in u.values() {
        let (d, sem, hora, _, _) = crate::sistema::local(r.ts);
        if d > hoy || d < ini - largo { continue; }
        if d >= ini {
            let a = por_ag.entry(r.agente).or_default();
            if r.tipo == USO { a.0 += r.entrada; a.1 += r.salida as u64; a.3.insert(r.ses); } else { a.2 += r.entrada; }
        }
        if filtro.is_some_and(|f| f != r.agente) { continue; }
        if d < ini {
            if r.tipo == USO { ant[0] += r.entrada; ant[1] += r.salida as u64; tareas_ant.insert(r.ses); } else { ant[3] += r.entrada; }
            continue;
        }
        let t = tramo(d);
        if r.tipo == USO {
            s.entrada += r.entrada; s.salida += r.salida as u64; s.cache += r.cache;
            tareas.insert(r.ses); activos.insert(d);
            if tarea_tramo.insert((t, r.ses)) { s.serie[t][2] += 1; }
            s.serie[t][0] += r.entrada; s.serie[t][1] += r.salida as u64;
            s.calor[sem][hora] += r.salida as u64;
            let m = mod_.entry(r.modelo).or_default();
            m.0 += r.entrada; m.1 += r.salida as u64; m.2.insert(r.ses);
        } else { s.ms += r.entrada; s.turnos += 1; s.serie[t][3] += r.entrada; }
    }
    // Antigravity no guarda sus tokens en un formato legible: solo se cuentan sus conversaciones.
    for x in &ag {
        let ts = (x.t / 1000) as u32;
        let d = crate::sistema::local(ts).0;
        if d >= ini && d <= hoy {
            por_ag.entry(ANTIGRAVITY).or_default().3.insert(hash(x.id.as_bytes()) as u32);
            if filtro.is_none_or(|f| f == ANTIGRAVITY) { tareas.insert(hash(x.id.as_bytes()) as u32); activos.insert(d); s.serie[tramo(d)][2] += 1; }
        }
    }
    s.tareas = tareas.len() as u32;
    s.activos = activos.len() as u32;
    ant[2] = tareas_ant.len() as u64;
    if dias > 0 {
        for (i, v) in [s.entrada, s.salida, s.tareas as u64, s.ms].into_iter().enumerate() {
            if ant[i] > 0 { s.delta[i] = Some((v as f64 / ant[i] as f64 * 100.0 - 100.0).round() as i64); }
        }
    }
    s.modelos = mod_.into_iter().map(|(m, v)| (nombre_modelo(meta.modelos.get(m as usize).map(|x| x.as_str()).unwrap_or("?")), v.0, v.1, v.2.len() as u32)).collect();
    s.modelos.sort_by_key(|m| std::cmp::Reverse(m.1));
    s.agentes = por_ag.into_iter().map(|(a, v)| (a, v.0, v.1, v.2, v.3.len() as u32)).collect();
    s.agentes.sort_by_key(|a| std::cmp::Reverse((a.1, a.4)));
    let f = |d: i32| { let (_, _, _, m, dd) = crate::sistema::local(hoy_ts - (hoy - d) as u32 * 86400); format!("{dd} {}", MES[m as usize]) };
    s.primer_dia = f(ini);
    s.medio_dia = f(ini + largo / 2);
    s.rango = format!("{} – hoy", s.primer_dia);
    crate::sistema::soltar_memoria();
    s
}

/// 1550 → «1.550»
pub fn miles(n: u64) -> String { if n < 1000 { n.to_string() } else { format!("{}.{:03}", miles(n / 1000), n % 1000) } }
pub fn corto(n: u64) -> String {
    let f = n as f64;
    let (v, u) = match n { 0..=999 => return n.to_string(), 1000..=999_999 => (f / 1e3, "K"), 1_000_000..=999_999_999 => (f / 1e6, "M"), _ => return format!("{}M", miles(n / 1_000_000)) };
    if v >= 100.0 { format!("{v:.0}{u}") } else { format!("{v:.1}{u}").replace(".0", "").replace('.', ",") }
}
pub fn duracion(ms: u64) -> String {
    match ms / 1000 { s @ 0..=59 => format!("{s} s"), s @ 60..=3599 => format!("{} min", s / 60), s @ 3600..=35999 => format!("{:.1} h", s as f64 / 3600.0).replace('.', ","), s => format!("{} h", s / 3600) }
}
pub fn hace(t: u64) -> String {
    match crate::terminal::ahora_ms().saturating_sub(t) / 1000 { s @ 0..=59 => format!("{s}s"), s @ 60..=3599 => format!("{}m", s / 60), s @ 3600..=86399 => format!("{}h", s / 3600), s => format!("{}d", s / 86400) }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn las_de_grok() {
        let d = std::env::temp_dir().join(format!("tlu-grok-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for (c, id, titulo, n, tipo) in [("%2Fhome%2Fa%2Fmi%20app_1", "uno", "Citas", 4, None), ("%2Fhome%2Fa%2Fmi%20app_1", "robot", "x", 4, Some("headless")), ("%2Fhome%2Fb", "vacia", "", 0, None), ("%2Fhome%2Fb", "dos", "", 2, None)] {
            std::fs::create_dir_all(d.join(c).join(id)).unwrap();
            let cwd = if c.ends_with('b') { "/home/b" } else { "/home/a/mi app_1" };
            std::fs::write(d.join(c).join(id).join("summary.json"), serde_json::json!({ "info": { "id": id, "cwd": cwd }, "generated_title": titulo, "updated_at": "2026-12-25T16:57:47.536828142Z", "num_chat_messages": n, "session_kind": tipo }).to_string()).unwrap();
        }
        std::fs::write(d.join("session_search.sqlite"), "x").unwrap();
        let mut v: Vec<_> = grok_en(&d, None).into_iter().map(|s| (s.id, s.titulo)).collect();
        v.sort();
        assert_eq!(v, [("dos".into(), "Conversación".to_string()), ("uno".into(), "Citas".into())]);
        let v = grok_en(&d, Some(Path::new("/home/a/mi app_1")));
        assert_eq!((v.len(), v[0].id.as_str(), v[0].t / 1000), (1, "uno", epoca("2026-12-25T16:57:47Z").unwrap() as u64));
        assert_eq!(crate::agentes::AGENTES[GROK as usize].nombre, "Grok");
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn chats_y_terminales_en_una_lista() {
        let d = std::env::temp_dir().to_string_lossy().into_owned();
        let s = |id: &str, cwd: &str, t| Sesion { agente: CLAUDE, id: id.into(), titulo: id.into(), cwd: cwd.into(), t, chat: false };
        let chat = |id: &str, cwd: &str, t: u64, ses: &str| serde_json::from_value(serde_json::json!({ "id": id, "titulo": "", "cwd": cwd, "motor": "agy", "t": t, "memos": { "claude": { "sesion": ses, "visto": 1, "modelo": null } } })).unwrap();
        let v = juntar(vec![s("suelta", &d, 1), s("del-chat", &d, 5), s("huerfana", "/no/existe/tlu", 9), s("sin-carpeta", "", 2)], vec![chat("c1", &d, 3, "del-chat"), chat("c2", "/no/existe/tlu", 4, "otra")]);
        // El chat sale aunque su carpeta ya no esté: se puede leer igual.
        assert_eq!(v.iter().map(|s| (s.id.as_str(), s.chat)).collect::<Vec<_>>(), [("c2", true), ("c1", true), ("sin-carpeta", false), ("suelta", false)]);
        assert_eq!((v[0].agente, v[0].titulo.as_str()), (ANTIGRAVITY, "Chat"));
    }
}
