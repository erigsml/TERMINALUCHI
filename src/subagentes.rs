//! Los subagentes que abre Claude, y los agentes que levanta con un comando (`encargos.rs`): salen bajo su sesión, unidos por curvas, y cada uno se puede ver en una pestaña.
//! Claude deja un par de archivos por cada uno, `agent-ID.meta.json` y `agent-ID.jsonl`; aquí solo se leen.
use crate::app::{Accion, App, Propia, Rect};
use crate::fuentes::{MONO, UI_B};
use crate::agentes::Situacion;
use crate::interfaz::{Grafico, punto_estado};
use crate::lienzo::{Lienzo, mezclar};
use crate::uso::duracion;
use serde_json::Value;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use unicode_width::UnicodeWidthChar;

/// Si lleva tanto sin escribir y nadie dijo que terminó, es de una sesión que se cortó.
const ABANDONADO: u64 = 30 * 60 * 1000;
/// Terminados que se ven sin pedir más.
const POCOS: usize = 3;

#[derive(Clone, Debug, PartialEq)]
pub struct Sub { pub id: String, pub tarea: String, pub tipo: String, pub vivo: bool, pub desde: u64, pub fin: u64, /** Donde queda lo que hace. */ pub ruta: PathBuf,
    /// De los que se levantaron con un comando: qué agente es y su proceso.
    pub de: Option<(u8, i32)>, pub encargo: String, /** El comando, en la conversación de quien lo llamó. */ pub llamada: Option<String>, pub charla: PathBuf }
/// Los que trabajan, primero; después, lo último que terminó.
pub fn ordenar(v: &mut [Sub]) { v.sort_by_key(|s| (!s.vivo, std::cmp::Reverse(if s.vivo { s.desde } else { s.fin }))); }

fn ms(t: std::io::Result<SystemTime>) -> u64 { t.ok().and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64) }

/// Pone al día la lista; devuelve `true` si algo cambió. De los que ya terminaron no se vuelve a leer nada.
pub fn mirar(carpeta: &Path, v: &mut Vec<Sub>) -> bool {
    let Ok(d) = std::fs::read_dir(carpeta) else { let n = v.len(); v.retain(|s| s.de.is_some()); return n != v.len() };
    let mut cambio = false;
    let ahora = crate::terminal::ahora_ms();
    for f in d.flatten() {
        let n = f.file_name();
        let Some(id) = n.to_str().and_then(|n| n.strip_prefix("agent-")?.strip_suffix(".meta.json")) else { continue };
        let i = v.iter().position(|s| s.id == id);
        if i.is_some_and(|i| !v[i].vivo) { continue; }
        // A medio escribir: se intenta en la siguiente vuelta.
        let Some(m) = std::fs::read(f.path()).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { continue };
        let ruta = carpeta.join(format!("agent-{id}.jsonl"));
        let Ok(a) = std::fs::metadata(&ruta) else { continue };
        let fin = ms(a.modified());
        let vivo = m["finished"] != true && m["stoppedByUser"] != true && ahora.saturating_sub(fin) < ABANDONADO;
        match i {
            Some(i) => if !vivo { (v[i].vivo, v[i].fin, cambio) = (false, fin, true); },
            None => {
                let t = |k: &str| m[k].as_str().unwrap_or_default().to_string();
                let (tarea, tipo) = (t("description"), t("agentType"));
                v.push(Sub { id: id.into(), tarea: if tarea.is_empty() { tipo.clone() } else { tarea }, tipo, vivo, desde: ms(a.created()).min(fin), fin, ruta, de: None, encargo: String::new(), llamada: None, charla: PathBuf::new() });
                cambio = true;
            }
        }
    }
    if cambio { ordenar(v); }
    cambio
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tinta { Texto, Negrita, Codigo, Tenue, Apagado, Verde, Rojo, Claude }
type Tramo = (String, Tinta);
/// Un renglón ya cortado al ancho de la ventana; `true`: lleva fondo, como lo que escribe una persona.
type Renglon = (Vec<Tramo>, bool);
#[derive(Debug, PartialEq)]
enum Cosa { Texto(String), Paso { id: String, nombre: String, dato: String, res: Option<(Vec<String>, bool)> } }

/// La conversación de un subagente, para verla como en Claude Code.
pub struct Detalle { sub: Sub, encargo: String, cosas: Vec<Cosa>, leido: u64, desliza: f32, tope: f32, /** Sigue el final mientras llega más. */ pegado: bool, /** Recién abierto. */ nuevo: bool, filas: Vec<Renglon>, cols: usize, /** Renglón donde empieza la última respuesta. */ final_en: usize, /** Lo que medía la conversación la última vez que se buscó ahí el resultado. */ buscado: u64 }
impl Detalle {
    pub fn nuevo(sub: Sub) -> Self {
        let mut d = Detalle { encargo: sub.encargo.trim().into(), sub, buscado: 0, cosas: vec![], leido: 0, desliza: 0.0, tope: 0.0, pegado: false, nuevo: true, filas: vec![], cols: 0, final_en: 0 };
        d.leer();
        d
    }
    pub fn id(&self) -> &str { &self.sub.id }
    pub fn girar(&mut self, dy: f32) { self.desliza = (self.desliza + dy).clamp(0.0, self.tope); self.pegado = self.desliza >= self.tope; }
    /// Lee solo lo nuevo; devuelve `true` si había algo.
    pub fn leer(&mut self) -> bool {
        if self.sub.de.is_some() { return self.leer_salida(); }
        let Ok(mut f) = std::fs::File::open(&self.sub.ruta) else { return false };
        if f.metadata().map_or(0, |m| m.len()) <= self.leido || f.seek(SeekFrom::Start(self.leido)).is_err() { return false; }
        let mut b = vec![];
        if f.read_to_end(&mut b).is_err() { return false; }
        // La última línea puede estar a medio escribir.
        let Some(n) = memchr::memrchr(b'\n', &b) else { return false };
        self.leido += n as u64 + 1;
        for l in b[..n].split(|c| *c == b'\n') { if let Ok(j) = serde_json::from_slice(l) { self.sumar(&j); } }
        self.cols = 0;
        true
    }
    /// Lo que va escribiendo uno que se levantó con un comando. Puede reescribirse: se lee el final entero.
    fn leer_salida(&mut self) -> bool {
        let n = std::fs::metadata(&self.sub.ruta).map_or(0, |m| m.len());
        if n > 0 && n != self.leido && let Ok(mut f) = std::fs::File::open(&self.sub.ruta) {
            let mut b = vec![];
            if f.seek(SeekFrom::Start(n.saturating_sub(256 << 10))).is_err() || f.take(256 << 10).read_to_end(&mut b).is_err() { return false; }
            self.leido = n;
            return self.mostrar(&String::from_utf8_lossy(&b));
        }
        // Sin archivo, lo que devolvió está en la conversación de quien lo llamó.
        let Some(k) = self.sub.llamada.clone().filter(|_| self.leido == 0) else { return false };
        let m = std::fs::metadata(&self.sub.charla).map_or(0, |m| m.len());
        if m == self.buscado { return false; }
        self.buscado = m;
        match crate::encargos::resultado(&self.sub.charla, &k) {
            Some(Ok(t)) => { self.leido = 1; self.mostrar(&t) }
            Some(Err(p)) if p.is_file() && p != self.sub.ruta => { self.sub.ruta = p; self.leer_salida() }
            _ => false,
        }
    }
    fn mostrar(&mut self, t: &str) -> bool {
        self.cosas.clear();
        self.cols = 0;
        // Con `--output-format stream-json`, cada renglón es un mensaje.
        for j in t.lines().filter(|l| l.starts_with('{')).filter_map(|l| serde_json::from_str::<Value>(l).ok()) { self.sumar(&j); }
        if self.cosas.is_empty() {
            let t = crate::encargos::sin_adornos(t);
            let sobra = t.chars().count().saturating_sub(20_000);
            self.decir(t.chars().skip(sobra).collect());
        }
        true
    }
    fn sumar(&mut self, j: &Value) {
        let c = &j["message"]["content"];
        match j["type"].as_str() {
            Some("user") => {
                if self.encargo.is_empty() { self.encargo = texto(c).trim().chars().take(1200).collect(); return; }
                for x in c.as_array().into_iter().flatten().filter(|x| x["type"] == "tool_result") {
                    let de = x["tool_use_id"].as_str().unwrap_or_default();
                    let Some(Cosa::Paso { nombre, res, .. }) = self.cosas.iter_mut().rev().find(|c| matches!(c, Cosa::Paso { id, .. } if id == de)) else { continue };
                    let (t, mal) = (texto(&x["content"]), x["is_error"] == true);
                    *res = Some((resumen(nombre, t.trim_end(), mal), mal));
                }
            }
            Some("assistant") => for x in c.as_array().into_iter().flatten() {
                let i = &x["input"];
                match x["type"].as_str() {
                    Some("text") => self.decir(texto(&x["text"])),
                    // Así le entrega el resultado a quien lo llamó.
                    Some("tool_use") if x["name"] == "SubagentHandback" => self.decir(texto(&i["message"])),
                    Some("tool_use") => {
                        let nombre = x["name"].as_str().unwrap_or("").rsplit("__").next().unwrap_or("").to_string();
                        let dato = ["file_path", "command", "pattern", "url", "query", "description", "prompt"].iter().find_map(|k| i[*k].as_str()).unwrap_or_default();
                        self.cosas.push(Cosa::Paso { id: x["id"].as_str().unwrap_or_default().into(), nombre, dato: dato.lines().next().unwrap_or_default().chars().take(400).collect(), res: None });
                    }
                    _ => {}
                }
            },
            _ => {}
        }
    }
    fn decir(&mut self, t: String) {
        let t = t.trim();
        if t.is_empty() || matches!(self.cosas.last(), Some(Cosa::Texto(u)) if u == t) { return; }
        self.cosas.push(Cosa::Texto(t.chars().take(20_000).collect()));
    }
    /// Arma los renglones para un ancho; solo hace falta si cambió el ancho o llegó algo.
    fn armar(&mut self, cols: usize) {
        if self.cols == cols { return; }
        self.cols = cols;
        let v = &mut self.filas;
        v.clear();
        let mut k = vec![];
        for (i, l) in self.encargo.lines().enumerate() { cortar(&mut k, &[(l.into(), Tinta::Texto)], cols, if i == 0 { ("❯ ", Tinta::Tenue) } else { ("  ", Tinta::Tenue) }, 2); }
        let sobra = k.len() > 8;
        k.truncate(8);
        if sobra { k.push(vec![("  …".into(), Tinta::Apagado)]); }
        v.extend(k.into_iter().map(|r| (r, true)));
        for c in &self.cosas {
            v.push((vec![], false));
            let mut k = vec![];
            match c {
                Cosa::Texto(t) => { self.final_en = v.len(); formato(&mut k, t, cols); }
                Cosa::Paso { nombre, dato, res, .. } => {
                    let c = match res { None => Tinta::Apagado, Some((_, true)) => Tinta::Rojo, _ => Tinta::Verde };
                    let caben = cols.saturating_sub(5 + nombre.chars().count());
                    let d = if dato.chars().count() > caben { dato.chars().take(caben.saturating_sub(1)).chain(['…']).collect() } else { dato.clone() };
                    k.push(vec![("● ".into(), c), (nombre.clone(), Tinta::Negrita), (if d.is_empty() { d } else { format!("({d})") }, Tinta::Texto)]);
                    for (i, l) in res.iter().flat_map(|r| &r.0).enumerate() {
                        let l: String = l.replace('\t', "    ").chars().filter(|c| !c.is_control()).take(cols.saturating_sub(5)).collect();
                        k.push(vec![(if i == 0 { "  ⎿  " } else { "     " }.into(), Tinta::Apagado), (l, if matches!(res, Some((_, true))) { Tinta::Rojo } else { Tinta::Tenue })]);
                    }
                }
            }
            v.extend(k.into_iter().map(|r| (r, false)));
        }
        if !self.sub.vivo && self.cosas.is_empty() { v.extend([(vec![], false), (vec![("No dejó nada escrito".into(), Tinta::Apagado)], false)]); }
        if self.sub.vivo { v.extend([(vec![], false), (vec![("✻ Trabajando…".into(), Tinta::Claude)], false)]); }
    }
}
/// Un contenido puede venir como texto o en partes.
pub fn texto(c: &Value) -> String {
    match c {
        Value::String(s) => s.clone(),
        Value::Array(v) => v.iter().filter_map(|x| x["text"].as_str()).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}
/// Lo que devolvió una herramienta, en pocas líneas.
fn resumen(nombre: &str, t: &str, mal: bool) -> Vec<String> {
    let n = t.lines().count();
    if t.trim().is_empty() { return vec!["(sin salida)".into()]; }
    if !mal { match nombre { "Read" => return vec![format!("Leyó {n} {}", if n == 1 { "línea" } else { "líneas" })], "Edit" | "Write" | "NotebookEdit" => return vec!["Guardado".into()], _ => {} } }
    let mut v: Vec<String> = t.lines().take(3).map(|l| l.chars().take(400).collect()).collect();
    if n > 3 { v.push(format!("… +{} {}", n - 3, if n == 4 { "línea" } else { "líneas" })); }
    v
}
/// Markdown sencillo: títulos, negritas, código y listas.
fn formato(v: &mut Vec<Vec<Tramo>>, t: &str, cols: usize) {
    let mut bloque = false;
    let mut primero = true;
    for l in t.lines() {
        let s = l.trim_start();
        if s.starts_with("```") { bloque = !bloque; continue; }
        let ini = if std::mem::take(&mut primero) { ("● ", Tinta::Texto) } else { ("  ", Tinta::Texto) };
        if bloque { cortar(v, &[(l.replace('\t', "    "), Tinta::Codigo)], cols, ini, 2); continue; }
        let titulo = s.trim_start_matches('#');
        if titulo.len() < s.len() && titulo.starts_with(' ') { cortar(v, &[(titulo.trim().replace("**", ""), Tinta::Negrita)], cols, ini, 2); continue; }
        // Lo que sigue de una viñeta queda alineado con su texto.
        let num = s.chars().take_while(char::is_ascii_digit).count();
        let cuelga = if s.starts_with("- ") || s.starts_with("* ") { 2 } else if num > 0 && s[num..].starts_with(". ") { num + 2 } else { 0 };
        let mut p: Vec<Tramo> = vec![];
        let (mut cod, mut neg) = (false, false);
        let mut r = l;
        while !r.is_empty() {
            let i = r.find(|c| c == '`' || !cod && c == '*').unwrap_or(r.len());
            if i > 0 { p.push((r[..i].into(), if cod { Tinta::Codigo } else if neg { Tinta::Negrita } else { Tinta::Texto })); }
            r = &r[i..];
            // Una marca sin su pareja se deja escrita.
            if let Some(q) = r.strip_prefix('`') { if cod || q.contains('`') { cod = !cod } else { p.push(("`".into(), Tinta::Texto)) } r = q; }
            else if let Some(q) = r.strip_prefix("**") { if neg || q.contains("**") { neg = !neg } else { p.push(("**".into(), Tinta::Texto)) } r = q; }
            else if let Some(q) = r.strip_prefix('*') { p.push(("*".into(), Tinta::Texto)); r = q; }
        }
        cortar(v, &p, cols, ini, 2 + l.len() - s.len() + cuelga);
    }
}
/// Corta en renglones de `cols` columnas, por los espacios si se puede. `sangria`: la de los renglones que siguen.
fn cortar(v: &mut Vec<Vec<Tramo>>, p: &[Tramo], cols: usize, ini: (&str, Tinta), sangria: usize) {
    let cols = cols.max(20);
    let sangria = sangria.min(cols / 2);
    let c: Vec<(char, Tinta)> = p.iter().flat_map(|(s, t)| s.chars().filter(|c| !c.is_control()).map(|c| (c, *t))).collect();
    let (mut i, mut r, mut w): (usize, Vec<Tramo>, usize) = (0, vec![(ini.0.into(), ini.1)], ini.0.chars().count());
    loop {
        let (mut j, mut esp, mut a) = (i, None, w);
        while j < c.len() {
            let k = c[j].0.width().unwrap_or(0);
            if a + k > cols { break; }
            if c[j].0 == ' ' { esp = Some(j); }
            a += k;
            j += 1;
        }
        let fin = if j == c.len() || c[j].0 == ' ' { j } else { esp.filter(|e| *e > i && c[i..*e].iter().any(|x| x.0 != ' ')).unwrap_or(j) };
        for (ch, t) in &c[i..fin] { match r.last_mut() { Some(u) if u.1 == *t => u.0.push(*ch), _ => r.push((ch.to_string(), *t)) } }
        v.push(std::mem::take(&mut r));
        i = fin;
        while i < c.len() && c[i].0 == ' ' { i += 1; }
        if i >= c.len() { return; }
        (r, w) = (vec![(" ".repeat(sangria), Tinta::Texto)], sangria);
    }
}

impl App {
    pub fn abrir_sub(&mut self, panel: u32, id: &str) {
        let Some(s) = self.paneles.get(&panel).and_then(|p| p.agente.as_ref()).and_then(|a| a.subs.iter().find(|s| s.id == id)).cloned() else { return };
        let nombre = s.tarea.clone();
        self.sub = Some(Detalle::nuevo(s));
        // Una sola pestaña para todos: al elegir otro, se reemplaza.
        self.abrir_propia(Propia::Sub);
        if let Some(p) = self.panel_de(Propia::Sub).and_then(|i| self.paneles.get_mut(&i)) { p.nombre = nombre; }
    }
    /// Mientras haya uno abierto, sus pasos se van viendo.
    pub fn seguir_sub(&mut self) -> bool {
        let Some(d) = &mut self.sub else { return false };
        let nuevo = d.leer();
        let s = self.paneles.values().filter_map(|p| p.agente.as_ref()).flat_map(|a| &a.subs).find(|s| s.id == d.sub.id);
        if let Some(s) = s.filter(|s| (s.vivo, s.fin, &s.tarea, &s.llamada) != (d.sub.vivo, d.sub.fin, &d.sub.tarea, &d.sub.llamada)) {
            let ruta = if s.ruta.as_os_str().is_empty() { std::mem::take(&mut d.sub.ruta) } else { s.ruta.clone() };
            (d.sub, d.cols) = (Sub { ruta, ..s.clone() }, 0);
            return true;
        }
        nuevo
    }

    /// Cuántos hay, en la fila de su sesión: al tocarlo se despliegan. Devuelve hasta dónde llega el texto.
    pub fn pintar_cuenta(&self, l: &mut Lienzo, g: &mut Grafico, id: u32, der: f32, cy: i32, corte: (i32, i32)) -> f32 {
        let t = g.t;
        let Some(a) = self.paneles.get(&id).and_then(|p| p.agente.as_ref()).filter(|a| !a.subs.is_empty()) else { return der };
        let n = a.subs.iter().filter(|s| s.vivo).count();
        let s = if n > 0 { n } else { a.subs.len() }.to_string();
        let h = g.p(17.0);
        let w = g.ancho(&s, 10.5) as i32 + g.p(35.0);
        let r = (der as i32 - w + g.p(4.0), cy - h / 2, w, h);
        let (y0, y1) = (r.1.max(corte.0), (r.1 + h).min(corte.1));
        let en = y1 > y0 && g.zona((r.0, y0, w, y1 - y0), Accion::Subs(id));
        if en { l.redondo(r.0, r.1, w, h, 5.0 * g.s, mezclar(t.activo, t.texto, 24), 255); }
        let c = if en { t.texto } else if n > 0 { t.tenue } else { t.apagado };
        g.icono(l, crate::iconos::Icono::Ramas, (r.0 + g.p(10.0)) as f32, cy as f32, 12.0, c);
        let x = g.txt(l, &s, (r.0 + g.p(19.0)) as f32, cy as f32 + 3.8 * g.s, 10.5, c);
        g.icono(l, if self.subs_ver.contains_key(&id) { crate::iconos::Icono::Abajo } else { crate::iconos::Icono::Derecha }, x + 7.0 * g.s, cy as f32, 8.0, c);
        r.0 as f32 - 4.0 * g.s
    }
    /// Los subagentes de una sesión, si está desplegada: un mapa mental chiquito. Devuelve dónde sigue la lista.
    pub fn pintar_subs(&self, l: &mut Lienzo, g: &mut Grafico, id: u32, y: i32, bw: i32, corte: (i32, i32)) -> i32 {
        let t = g.t;
        let (Some(todos), Some(a)) = (self.subs_ver.get(&id), self.paneles.get(&id).and_then(|p| p.agente.as_ref())) else { return y };
        let vivos = a.subs.iter().filter(|s| s.vivo).count();
        let n = if *todos { a.subs.len() } else { a.subs.len().min(vivos + POCOS) };
        if n == 0 { return y; }
        let (hf, m) = (g.p(25.0), g.p(10.0));
        // Del icono de la sesión sale una curva hacia cada uno.
        let (x0, x1) = (m + g.p(12.0), m + g.p(33.0));
        let arriba = g.p(8.0);
        let medio = |i: usize| y + i as i32 * hf + hf / 2;
        let ve = |y: i32| y + hf > corte.0 && y < corte.1;
        let mut camino = String::new();
        for i in 0..n {
            let h = (medio(i) - y + arriba) as f32;
            // Las que quedan lejos de lo que se ve no hacen falta.
            if y + i as i32 * hf > corte.1 + hf { break; }
            camino += &format!("M1.5 0C1.5 {:.1} 1.5 {h:.1} {} {h:.1}", h - (h * 0.45).min(15.0 * g.s), x1 - x0);
        }
        g.curva(l, &camino, x0 - 1, y - arriba, x1 - x0 + 2, n as i32 * hf + arriba, 1.1 * g.s, mezclar(t.barra, t.texto, 62));
        let der = (bw - m - g.p(3.0)) as f32;
        let abierto = self.panel().filter(|p| p.propia == Some(Propia::Sub)).and(self.sub.as_ref()).map(|d| d.id());
        for (i, s) in a.subs.iter().take(n).enumerate() {
            let fy = y + i as i32 * hf;
            if !ve(fy) { continue; }
            let r = (x1 - g.p(6.0), fy, bw - g.p(6.0) - x1 + g.p(6.0), hf);
            let en = g.zona((r.0, fy.max(corte.0), r.2, (fy + hf).min(corte.1) - fy.max(corte.0)), Accion::VerSub(id, s.id.clone()));
            let act = abierto == Some(&s.id);
            if act || en { l.redondo(r.0, r.1 + 1, r.2, r.3 - 2, 6.0 * g.s, if act { t.activo } else { t.sobre }, 255); }
            let cy = medio(i) as f32;
            let tx = match s.de {
                // El de otra casa lleva su icono y cómo va, como en el chat.
                Some((k, _)) => {
                    let d = &crate::agentes::AGENTES[k as usize];
                    let (cx, c) = ((x1 + g.p(5.0)) as f32, crate::agentes::visible(d.color, &t));
                    let papel = if act { t.activo } else if en { t.sobre } else { t.barra };
                    l.circulo(cx, cy, 9.0 * g.s, papel);
                    g.icono(l, d.icono, cx, cy, 13.0, if s.vivo { c } else { mezclar(papel, c, 150) });
                    if s.vivo { punto_estado(l, g, cx + 7.0 * g.s, cy - 6.0 * g.s, Situacion::Trabajando, papel); }
                    cx + 13.0 * g.s
                }
                None => { l.circulo(x1 as f32, cy, 2.6 * g.s, if s.vivo { t.acento } else { mezclar(t.barra, t.texto, 90) }); (x1 + g.p(10.0)) as f32 }
            };
            let by = cy + 4.0 * g.s;
            let w = if s.vivo { g.reloj(l, s.desde, der, by, 10.5, t.apagado) } else { g.der(l, &duracion(s.fin.saturating_sub(s.desde)), der, by, 10.5, t.apagado) };
            g.txt_max(l, &s.tarea, tx, by, 12.0, der - tx - w - 8.0 * g.s, if act || en || s.vivo { t.texto } else { t.tenue });
        }
        let mut y = y + n as i32 * hf;
        if n < a.subs.len() {
            if ve(y) {
                let en = g.zona((x1, y.max(corte.0), bw - x1 - m, (y + hf).min(corte.1) - y.max(corte.0)), Accion::MasSubs(id));
                g.txt(l, &format!("{} más", a.subs.len() - n), (x1 + g.p(10.0)) as f32, (y + hf / 2) as f32 + 4.0 * g.s, 11.0, if en { t.texto } else { t.apagado });
            }
            y += hf;
        }
        y + g.p(5.0)
    }

    pub fn pintar_sub(&mut self, l: &mut Lienzo, g: &mut Grafico, r: Rect) {
        let t = g.t;
        let Some(d) = &mut self.sub else { return };
        // Arriba, fijo: quién es y cómo va.
        let hc = g.p(34.0);
        let (x, by) = ((r.0 + g.pad.0) as f32, (r.1 + hc / 2) as f32 + 4.2 * g.s);
        let (s, c) = if d.sub.vivo { ("Trabajando".to_string(), t.acento) } else { (format!("Terminó en {}", duracion(d.sub.fin.saturating_sub(d.sub.desde))), t.verde) };
        let der = (r.0 + r.2 - g.pad.0) as f32;
        let w = g.der(l, &s, der, by, 11.5, c);
        let w = w + 8.0 * g.s + g.der(l, &format!("{}  ·", d.sub.tipo), der - w - 6.0 * g.s, by, 11.5, t.apagado);
        g.fuentes.texto_max(l, UI_B, 12.5 * g.s, &d.sub.tarea, x, by, der - x - w - 12.0 * g.s, t.texto);
        l.rect(r.0, r.1 + hc, r.2, 1, t.linea);
        // Lo demás, con la letra y las celdas de la terminal.
        let (cw, ch, cb) = g.celda;
        let z = (r.0, r.1 + hc + 1, r.2, r.3 - hc - 1);
        d.armar(((z.2 - 2 * g.pad.0) / cw).max(20) as usize);
        let aire = g.p(12.0);
        d.tope = (d.filas.len() as i32 * ch + 2 * aire - z.3).max(0) as f32;
        // Si trabaja, se sigue el final; si ya terminó, se empieza por su respuesta.
        if std::mem::take(&mut d.nuevo) { if d.sub.vivo { d.pegado = true } else { d.desliza = (d.final_en as i32 * ch) as f32 } }
        d.desliza = if d.pegado { d.tope } else { d.desliza.min(d.tope) };
        let clip = l.recortar(z.0, z.1, z.2, z.3);
        let y0 = z.1 + aire - d.desliza as i32;
        let desde = ((z.1 - y0) / ch).max(0) as usize;
        for (i, (f, fondo)) in d.filas.iter().enumerate().skip(desde).take((z.3 / ch + 2) as usize) {
            let y = y0 + i as i32 * ch;
            if *fondo { l.rect(z.0, y, z.2, ch, t.sobre); }
            let mut x = z.0 + g.pad.0;
            for (s, q) in f {
                let (cara, c) = match q {
                    Tinta::Texto => (MONO, t.texto), Tinta::Negrita => (MONO + 1, t.texto), Tinta::Codigo => (MONO, t.acento), Tinta::Tenue => (MONO, t.tenue),
                    Tinta::Apagado => (MONO, t.apagado), Tinta::Verde => (MONO, t.verde), Tinta::Rojo => (MONO, t.rojo), Tinta::Claude => (MONO, crate::agentes::AGENTES[crate::agentes::CLAUDE as usize].color),
                };
                for k in s.chars() {
                    let an = cw * k.width().unwrap_or(0) as i32;
                    if an > 0 && k != ' ' { g.fuentes.celda_glifo(l, cara, g.px, k, x, y + cb, an, c); }
                    x += an;
                }
            }
        }
        l.clip = clip;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn sigue_a_los_subagentes() {
        let d = std::env::temp_dir().join(format!("tlu-subs-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let meta = |id: &str, x: &str| std::fs::write(d.join(format!("agent-{id}.meta.json")), format!(r#"{{"agentType":"Explore","description":"Tarea {id}"{x}}}"#)).unwrap();
        let mut v = vec![];
        meta("a", "");
        std::fs::write(d.join("agent-a.jsonl"), "{\"type\":\"user\",\"message\":{\"content\":\"Busca los iconos\"}}\n{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"name\":\"Read\",\"input\":{\"file_path\":\"/x/iconos.rs\"}}]}}\n{\"type\":\"assi").unwrap();
        meta("b", r#","finished":true"#);
        std::fs::write(d.join("agent-b.jsonl"), "").unwrap();
        assert!(mirar(&d, &mut v));
        assert_eq!(v.iter().map(|s| (s.tarea.as_str(), s.vivo)).collect::<Vec<_>>(), [("Tarea a", true), ("Tarea b", false)]);
        assert!(!mirar(&d, &mut v));
        let mut x = Detalle::nuevo(v[0].clone());
        assert_eq!(x.encargo, "Busca los iconos");
        assert!(matches!(&x.cosas[..], [Cosa::Paso { nombre, dato, res: None, .. }] if nombre == "Read" && dato == "/x/iconos.rs"));
        // Lo que estaba a medias se lee cuando se completa, una sola vez.
        use std::io::Write;
        std::fs::OpenOptions::new().append(true).open(d.join("agent-a.jsonl")).unwrap().write_all(b"stant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"Listo\"}]}}\n").unwrap();
        assert!(x.leer() && !x.leer());
        assert_eq!(x.cosas[1..], [Cosa::Texto("Listo".into())]);
        meta("a", r#","finished":true"#);
        assert!(mirar(&d, &mut v) && v.iter().all(|s| !s.vivo));
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn da_formato() {
        let ver = |t: &str, n: usize| { let mut v = vec![]; formato(&mut v, t, n); v.iter().map(|r| r.iter().map(|x| x.0.as_str()).collect::<String>()).collect::<Vec<_>>() };
        assert_eq!(ver("## Título\n**Uno** y `dos`\n```\n  x\n```", 40), ["● Título", "  Uno y dos", "    x"]);
        assert_eq!(ver("a ` suelta y 2 * 3 ** 4", 40), ["● a ` suelta y 2 * 3 ** 4"]);
        // Las viñetas se cortan por las palabras y siguen alineadas.
        assert_eq!(ver("x\n- uno dos tres cuatro cinco", 20), ["● x", "  - uno dos tres", "    cuatro cinco"]);
        assert_eq!(ver("abcdefghijklmnopqrstuvwxyz", 20), ["● abcdefghijklmnopqr", "  stuvwxyz"]);
        let mut v = vec![];
        formato(&mut v, "**Uno** `dos`", 40);
        assert_eq!(v[0][1..], [("Uno".into(), Tinta::Negrita), (" ".into(), Tinta::Texto), ("dos".into(), Tinta::Codigo)]);
    }
}
