//! La conversación con el proveedor. Solo hay dos formatos: el de Anthropic y el de OpenAI, que hablan casi todos.
//!
//! La hace el `curl` del sistema, y todo le llega por su entrada: ni la llave ni lo dictado pasan por argumentos,
//! variables de entorno o archivos.
use crate::boveda::Secreto;
use crate::pedidos::limpio;
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use crate::iconos::Icono;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cable { Anthropic, OpenAi }
pub struct Proveedor { pub id: &'static str, pub nombre: &'static str, pub icono: Icono, pub color: u32, pub cable: Cable, /** Vacía: la escribe la persona. */ pub base: &'static str, /** El modelo con que se empieza; vacío: lo elige la persona. */ pub modelo: &'static str }
#[rustfmt::skip]
pub static PROVEEDORES: &[Proveedor] = &[
    Proveedor { id: "anthropic", nombre: "Anthropic", icono: Icono::Claude, color: 0xd97757, cable: Cable::Anthropic, base: "https://api.anthropic.com/v1", modelo: "claude-haiku-5-5" },
    Proveedor { id: "openai", nombre: "OpenAI", icono: Icono::Codex, color: 0xe8e8ea, cable: Cable::OpenAi, base: "https://api.openai.com/v1", modelo: "" },
    Proveedor { id: "gemini", nombre: "Google Gemini", icono: Icono::Gemini, color: 0x7aa7ff, cable: Cable::OpenAi, base: "https://generativelanguage.googleapis.com/v1beta/openai", modelo: "" },
    Proveedor { id: "groq", nombre: "Groq", icono: Icono::Pulso, color: 0xf55036, cable: Cable::OpenAi, base: "https://api.groq.com/openai/v1", modelo: "" },
    Proveedor { id: "xai", nombre: "xAI", icono: Icono::Grok, color: 0xe8e8ea, cable: Cable::OpenAi, base: "https://api.grok.com/v1", modelo: "" },
    Proveedor { id: "openrouter", nombre: "OpenRouter", icono: Icono::OpenRouter, color: 0x94a3b8, cable: Cable::OpenAi, base: "https://openrouter.ai/api/v1", modelo: "" },
    Proveedor { id: "ollama", nombre: "Ollama", icono: Icono::Ollama, color: 0xe8e8ea, cable: Cable::OpenAi, base: "http://localhost:11434/v1", modelo: "" },
    Proveedor { id: "otro", nombre: "Otro", icono: Icono::Enchufe, color: 0xc9c9cf, cable: Cable::OpenAi, base: "", modelo: "" },
];
const VERSION_ANTHROPIC: &str = "2026-10-21";
/// Lo más que puede escribir el modelo, contando lo que piense. El formato de Anthropic obliga a decirlo.
const FICHAS: u32 = 16_000;
/// Lo que se espera, y lo que puede pesar una respuesta y una lista de modelos (la de OpenRouter ronda 1 MB).
const ESPERA: Duration = Duration::from_secs(30);
const PESO: u64 = 1 << 20;
const PESO_LISTA: u64 = 8 << 20;
/// Un `curl` anterior al 8.2 no lee líneas más largas.
const LINEA: usize = 100_000;
/// Lo más largo que se acepta de vuelta.
const LARGO: usize = 20_000;

/// Deja la dirección en su forma de siempre, o dice por qué no sirve: https, o http si es este mismo equipo.
pub fn direccion(s: &str) -> Result<String, &'static str> {
    let s = s.trim().trim_end_matches('/');
    let (http, resto) = match (s.strip_prefix("https://"), s.strip_prefix("http://")) { (Some(r), _) => (false, r), (_, Some(r)) => (true, r), _ => return Err("Tiene que empezar con https://") };
    // Sin «@», que esconde el sitio de verdad, ni nada que cambie de sentido al escribirlo para curl.
    if !resto.chars().all(|c| c.is_ascii_alphanumeric() || "-._~:/[]".contains(c)) || resto.split('/').any(|p| matches!(p, "." | "..")) { return Err("La dirección tiene caracteres que no valen"); }
    let sitio = resto.split('/').next().unwrap_or("").to_ascii_lowercase();
    let (h, puerto) = if let Some(r) = sitio.strip_prefix('[') { r.split_once(']').ok_or("La dirección no es válida")? } else { sitio.find(':').map_or((sitio.as_str(), ""), |i| sitio.split_at(i)) };
    let bien = !h.is_empty() && !h.contains(['[', ']']) && (puerto.is_empty() || puerto.strip_prefix(':').is_some_and(|p| p.parse::<u16>().is_ok_and(|p| p > 0)));
    if !bien { return Err("La dirección no es válida"); }
    if http && !matches!(h, "localhost" | "127.0.0.1" | "::1") { return Err("Sin https solo vale en este equipo (localhost)"); }
    Ok(format!("{}://{sitio}{}", if http { "http" } else { "https" }, &resto[sitio.len()..]))
}
/// ¿Es este mismo equipo? `base` ya pasó por `direccion`.
pub fn local(base: &str) -> bool { matches!(sitio(base).rsplit_once(':').filter(|p| !p.1.ends_with(']')).map_or(sitio(base), |p| p.0), "localhost" | "127.0.0.1" | "[::1]") }
/// El servidor, para enseñarlo.
pub fn sitio(base: &str) -> &str { base.split_once("://").map_or(base, |x| x.1).split('/').next().unwrap_or("") }

/// Adónde va una petición, con qué formato y con qué llave.
pub struct Destino { pub cable: Cable, pub base: String, pub llave: Option<Secreto> }
impl Destino {
    /// Lo que lee `curl --config -`.
    fn config(&self, ruta: &str, cuerpo: Option<&str>) -> Result<Secreto, String> {
        let k = self.llave.as_ref().map_or("", |k| k.as_str());
        if k.len() > 1000 || !k.chars().all(|c| c.is_ascii_graphic() && !matches!(c, '"' | '\'' | '\\')) { return Err("Esa API key tiene comillas, espacios o saltos de línea: revísala en el Baúl".into()); }
        // Solo ASCII: así da igual con qué codificación lea su entrada cada sistema.
        let cuerpo = cuerpo.map(|c| c.encode_utf16().fold(String::with_capacity(c.len() * 2), |mut s, u| { match u8::try_from(u) { Ok(b) if b.is_ascii() => s.push(b as char), _ => s += &format!("\\u{u:04x}") } s }));
        // Con sitio de sobra desde el principio, para que no se mude dejando copias de la llave.
        let mut s = Zeroizing::new(String::with_capacity(1024 + self.base.len() + k.len() + 2 * cuerpo.as_ref().map_or(0, String::len)));
        let mut pon = |nombre: &str, partes: &[&str]| {
            let antes = s.len();
            s.push_str(nombre);
            s.push_str(" = \"");
            for c in partes.iter().flat_map(|p| p.chars()) { if matches!(c, '"' | '\\') { s.push('\\'); } s.push(c); }
            s.push_str("\"\n");
            s.len() - antes
        };
        pon("url", &[&self.base, ruta]);
        pon("proto", &[if self.base.starts_with("https:") { "=https" } else { "=http" }]);
        // Un proxy del entorno vería en claro lo que se manda a este mismo equipo.
        if local(&self.base) { pon("noproxy", &["*"]); }
        pon("header", &["accept: application/json"]);
        if self.cable == Cable::Anthropic { pon("header", &["anthropic-version: ", VERSION_ANTHROPIC]); }
        if !k.is_empty() { match self.cable { Cable::Anthropic => pon("header", &["x-api-key: ", k]), Cable::OpenAi => pon("header", &["authorization: Bearer ", k]) }; }
        if let Some(c) = &cuerpo {
            pon("header", &["content-type: application/json"]);
            if pon("data-binary", &[c]) > LINEA { return Err("Es demasiado largo para pulirlo".into()); }
        }
        Ok(s)
    }
    /// Una petición. Devuelve el cuerpo si salió bien; si no, qué pasó, en corto y sin la llave.
    fn pedir(&self, ruta: &str, cuerpo: Option<&str>, corta: &AtomicBool, espera: Duration, peso: u64) -> Result<Vec<u8>, String> {
        let config = self.config(ruta, cuerpo)?;
        let mut c = crate::sistema::orden("curl");
        // Sin `-L` no sigue redirecciones: la llave no sale del sitio que se eligió.
        c.args(["-q", "-sS", "--globoff", "--connect-timeout", "10", "--max-time", &espera.as_secs().to_string(), "--write-out", "\\n%{http_code}", "--config", "-"]);
        let mut h = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_| "Hace falta «curl» para hablar con el proveedor".to_string())?;
        if let Some(mut e) = h.stdin.take() { let _ = e.write_all(config.as_bytes()); }
        drop(config);
        let (tx, rx) = mpsc::channel();
        if let Some(s) = h.stdout.take() { std::thread::spawn(move || { let mut v = vec![]; let _ = s.take(peso + 1).read_to_end(&mut v); let _ = tx.send(v); }); }
        let hasta = Instant::now() + espera + Duration::from_secs(1);
        let r = loop {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(v) if v.len() as u64 > peso => break Err("La respuesta es demasiado grande"),
                Ok(v) => break Ok(v),
                Err(mpsc::RecvTimeoutError::Disconnected) => break Err("No se pudo leer la respuesta"),
                Err(_) if corta.load(Relaxed) => break Err("Cancelado"),
                Err(_) if Instant::now() > hasta => break Err("El proveedor tardó demasiado"),
                Err(_) => {}
            }
        };
        if r.is_err() { let _ = h.kill(); }
        let fin = h.wait().map_err(|e| e.to_string())?;
        let mut v = r?;
        match fin.code() {
            Some(0) => {}
            Some(6) => return Err(format!("No se encontró {}. Revisa tu conexión", sitio(&self.base))),
            Some(7) if local(&self.base) => return Err(format!("No hay nada abierto en {}", sitio(&self.base))),
            Some(28) => return Err("El proveedor tardó demasiado".into()),
            Some(35 | 60) => return Err("La conexión no es segura: el certificado no vale".into()),
            n => return Err(format!("No se pudo conectar con {}{}", sitio(&self.base), n.map_or(String::new(), |n| format!(" (curl {n})")))),
        }
        let i = v.iter().rposition(|b| *b == b'\n').unwrap_or(0);
        let codigo = std::str::from_utf8(&v[i..]).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        v.truncate(i);
        if codigo == 200 { Ok(v) } else { Err(fallo(codigo, &v, self.llave.as_ref().map_or("", |k| k.as_str()))) }
    }
    /// El texto pulido, ya limpio.
    pub fn pulir(&self, modelo: &str, sistema: &str, texto: &str, corta: &AtomicBool) -> Result<String, String> {
        let (ruta, cuerpo) = peticion(self.cable, modelo, sistema, texto);
        lectura(self.cable, &self.pedir(ruta, Some(&cuerpo), corta, ESPERA, PESO)?)
    }
    /// Los modelos que ofrece.
    pub fn modelos(&self, corta: &AtomicBool) -> Result<Vec<String>, String> {
        let ruta = match self.cable { Cable::Anthropic => "/models?limit=1000", Cable::OpenAi => "/models" };
        nombres(&self.pedir(ruta, None, corta, ESPERA, PESO_LISTA)?)
    }
}

fn peticion(cable: Cable, modelo: &str, sistema: &str, texto: &str) -> (&'static str, String) {
    match cable {
        Cable::Anthropic => ("/messages", json!({"model": modelo, "max_tokens": FICHAS, "system": sistema, "messages": [{"role": "user", "content": texto}]}).to_string()),
        // Sin tope de fichas: unos piden `max_tokens` y otros lo rechazan. Manda el tiempo y el peso.
        Cable::OpenAi => ("/chat/completions", json!({"model": modelo, "messages": [{"role": "system", "content": sistema}, {"role": "user", "content": texto}]}).to_string()),
    }
}
fn lectura(cable: Cable, b: &[u8]) -> Result<String, String> {
    const RARA: &str = "El proveedor contestó algo que no se entiende";
    let v: Value = serde_json::from_slice(b).map_err(|_| RARA)?;
    // En una lista de bloques solo cuentan los de texto: los demás son lo que pensó.
    let junta = |c: &Value| match c { Value::String(s) => s.clone(), Value::Array(p) => p.iter().filter(|x| x["type"] == "text").filter_map(|x| x["text"].as_str()).collect(), _ => String::new() };
    let (t, fin, negado) = match cable {
        Cable::Anthropic => (junta(v.get("content").ok_or(RARA)?), v["stop_reason"].as_str(), false),
        Cable::OpenAi => { let c = v["choices"].get(0).ok_or(RARA)?; (junta(&c["message"]["content"]), c["finish_reason"].as_str(), c["message"]["refusal"].is_string()) }
    };
    match fin {
        _ if negado => return Err("El modelo no quiso hacerlo".into()),
        Some("refusal" | "content_filter") => return Err("El modelo no quiso hacerlo".into()),
        Some("max_tokens" | "length" | "model_context_window_exceeded") => return Err("La respuesta llegó cortada".into()),
        Some("error") => return Err("El proveedor falló a mitad de la respuesta".into()),
        _ => {}
    }
    let t = limpiar(&t);
    if t.is_empty() { return Err("La respuesta llegó vacía".into()); }
    if t.chars().count() > LARGO { return Err("La respuesta es demasiado larga".into()); }
    Ok(t)
}
fn nombres(b: &[u8]) -> Result<Vec<String>, String> {
    #[derive(Deserialize)]
    struct Uno { id: String }
    #[derive(Deserialize)]
    struct Lista { data: Vec<Uno> }
    let l: Lista = serde_json::from_slice(b).map_err(|_| "El proveedor no dio una lista de modelos: escribe el nombre")?;
    let mut v: Vec<String> = l.data.into_iter().map(|m| m.id.strip_prefix("models/").map_or(m.id.clone(), String::from)).filter(|m| !m.is_empty() && m.len() <= 200 && !m.contains(['"', '\n', '\t']) && limpio(m) == *m).collect();
    v.sort();
    v.dedup();
    Ok(v)
}
fn fallo(codigo: u16, cuerpo: &[u8], llave: &str) -> String {
    match codigo {
        300..=399 => return "Esa dirección manda a otra, y no se siguió".into(),
        401 | 403 => return format!("El proveedor no aceptó la API key ({codigo})"),
        404 => return "No existe ese modelo o esa dirección (404)".into(),
        429 => return "Llegaste al límite de tu cuenta con el proveedor (429)".into(),
        500..=599 => return format!("El proveedor está fallando ({codigo})"),
        _ => {}
    }
    let v: Value = serde_json::from_slice(cuerpo).unwrap_or_default();
    let v = v.get(0).unwrap_or(&v);
    let m = [&v["error"]["message"], &v["error"], &v["message"]].into_iter().find_map(Value::as_str).unwrap_or("");
    let m = sin_llave(&limpiar(m), llave);
    let corto: String = m.chars().take(140).collect();
    if corto.is_empty() { format!("El proveedor respondió con un error ({codigo})") } else { format!("El proveedor dijo: {corto}{} ({codigo})", if corto.len() < m.len() { "…" } else { "" }) }
}
/// En una sola línea, y sin las palabras que traigan aunque sea un trozo de la llave.
fn sin_llave(s: &str, llave: &str) -> String {
    let trozo = |p: &str| llave.is_ascii() && !llave.is_empty() && llave.as_bytes().windows(llave.len().min(6)).any(|w| memchr::memmem::find(p.as_bytes(), w).is_some());
    s.split_whitespace().map(|p| if trozo(p) { "•••" } else { p }).collect::<Vec<_>>().join(" ")
}

/// Lo que contesta un modelo no es de fiar: fuera secuencias de terminal, controles y letras invisibles.
pub fn limpiar(s: &str) -> String {
    let mut r = String::with_capacity(s.len());
    let mut i = s.chars().peekable();
    while let Some(c) = i.next() {
        let tras = match c { '\u{1b}' => i.next(), '\u{9b}' => Some('['), '\u{9d}' | '\u{90}' => Some(']'), c => { r.push(c); continue; } };
        match tras {
            Some('[') => while i.next().is_some_and(|c| !('@'..='~').contains(&c)) {},
            // Hasta su cierre. Si no lo trae, se pierde solo esa línea.
            Some(']' | 'P' | 'X' | '^' | '_') => while let Some(c) = i.next_if(|c| *c != '\n') { if matches!(c, '\u{7}' | '\u{9c}') { break; } if c == '\u{1b}' { i.next_if_eq(&'\\'); break; } },
            _ => {}
        }
    }
    let r = limpio(&r.replace("\r\n", "\n").replace('\r', "\n"));
    // Algunos modelos abiertos devuelven lo que pensaron, o las marcas con que se les dio el texto.
    let r = r.trim_start();
    let r = r.strip_prefix("<think>").and_then(|r| r.split_once("</think>")).map_or(r, |r| r.1).trim();
    let r = r.strip_prefix("<dictado>").and_then(|r| r.strip_suffix("</dictado>")).unwrap_or(r);
    r.trim().into()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::net::TcpListener;

    fn destino(cable: Cable, base: &str, k: &str) -> Destino { Destino { cable, base: base.into(), llave: (!k.is_empty()).then(|| Zeroizing::new(k.into())) } }

    #[test]
    fn solo_direcciones_seguras() {
        for (s, r) in [("https://api.openai.com/v1/", "https://api.openai.com/v1"), (" https://API.Ejemplo.com/V1 ", "https://api.ejemplo.com/V1"), ("http://localhost:11434/v1", "http://localhost:11434/v1"), ("http://127.0.0.1", "http://127.0.0.1"), ("http://[::1]:80/v1", "http://[::1]:80/v1")] { assert_eq!(direccion(s).as_deref(), Ok(r), "{s}"); }
        for s in ["", "api.openai.com", "ftp://x.com", "http://ejemplo.com", "http://localhost.evil.com", "http://127.0.0.1.evil.com", "http://localhost@evil.com", "https://api.openai.com@evil.com", "https://", "https:///v1", "https://x.com:0", "https://x.com:abc", "https://x.com/\"\nurl=evil", "https://x.com?a=b", "https://x.com#a", "https://x.com\\@evil.com", "https://x.com/../y", "http://[::1", "HTTPS://x.com"] { assert!(direccion(s).is_err(), "{s}"); }
        for (s, r) in [("http://localhost:11434/v1", true), ("http://[::1]:80/v1", true), ("http://[::1]", true), ("https://127.0.0.1/v1", true), ("https://localhost.evil.com", false), ("https://x.com/localhost", false)] { assert_eq!(local(s), r, "{s}"); }
        for p in PROVEEDORES.iter().filter(|p| !p.base.is_empty()) { assert_eq!(direccion(p.base).as_deref(), Ok(p.base)); }
    }
    #[test]
    fn la_config_de_curl_no_se_rompe() {
        let d = destino(Cable::OpenAi, "https://x.com/v1", "sk-abc_123");
        let c = d.config("/chat/completions", Some("{\"a\":\"di \\\"ñ🔑\\\"\\nurl = \\\"evil\\\"\"}")).unwrap();
        // Una opción por línea: lo dictado no puede agregar otra.
        assert_eq!(c.lines().map(|l| l.split(" = ").next().unwrap()).collect::<Vec<_>>(), ["url", "proto", "header", "header", "header", "data-binary"]);
        assert!(c.is_ascii() && c.contains("\"authorization: Bearer sk-abc_123\"") && c.contains("proto = \"=https\""));
        assert!(c.contains(r#"data-binary = "{\"a\":\"di \\\"\\u00f1\\ud83d\\udd11\\\"\\nurl = \\\"evil\\\"\"}""#), "{}", *c);
        let c = destino(Cable::Anthropic, "https://x.com/v1", "k").config("/messages", None).unwrap();
        assert!(c.contains("x-api-key: k") && c.contains("anthropic-version: 2026-10-21") && !c.contains("Bearer") && !c.contains("noproxy"));
        assert!(destino(Cable::OpenAi, "http://localhost:1/v1", "").config("/models", None).unwrap().contains("noproxy = \"*\""));
        for k in ["a\"b", "a\nb", "a b", "a\\b", "a'b", "ñ"] { assert!(destino(Cable::OpenAi, "https://x.com", k).config("/", None).is_err(), "{k:?}"); }
        assert!(d.config("/", Some(&"a".repeat(LINEA))).is_err());
    }
    #[test]
    fn arma_y_lee_los_dos_formatos() {
        let (r, c) = peticion(Cable::Anthropic, "m", "sis", "tex");
        let v: Value = serde_json::from_str(&c).unwrap();
        assert_eq!((r, &v["system"], &v["messages"][0]["content"], &v["max_tokens"]), ("/messages", &json!("sis"), &json!("tex"), &json!(FICHAS)));
        let (r, c) = peticion(Cable::OpenAi, "m", "sis", "tex");
        let v: Value = serde_json::from_str(&c).unwrap();
        assert_eq!((r, &v["messages"][0], &v["messages"][1]["content"]), ("/chat/completions", &json!({"role": "system", "content": "sis"}), &json!("tex")));

        let lee = |c, v: Value| lectura(c, v.to_string().as_bytes());
        let a = |t: &str, f: &str| lee(Cable::Anthropic, json!({"content": [{"type": "thinking", "thinking": "mmm"}, {"type": "text", "text": t}], "stop_reason": f}));
        assert_eq!(a(" Hola.\nYa. ", "end_turn"), Ok("Hola.\nYa.".into()));
        for (t, f) in [("Hola", "max_tokens"), ("Hola", "refusal"), ("  ", "end_turn")] { assert!(a(t, f).is_err(), "{f}"); }
        let o = |t: Value, f: Value| lee(Cable::OpenAi, json!({"choices": [{"message": {"content": t}, "finish_reason": f}]}));
        assert_eq!(o(json!("Hola"), json!("stop")), Ok("Hola".into()));
        assert_eq!(o(json!([{"type": "text", "text": "Ho"}, {"type": "text", "text": "la"}]), Value::Null), Ok("Hola".into()));
        for (t, f) in [(json!("Hola"), "length"), (json!("Hola"), "content_filter"), (Value::Null, "stop"), (json!("a".repeat(LARGO + 1)), "stop")] { assert!(o(t, json!(f)).is_err(), "{f}"); }
        for b in ["", "hola", "{}", "[]", "{\"choices\":[]}", "null"] { assert!(lectura(Cable::OpenAi, b.as_bytes()).is_err() && lectura(Cable::Anthropic, b.as_bytes()).is_err(), "{b}"); }
        assert_eq!(nombres(br#"{"data":[{"id":"models/gemini-x"},{"id":"b","otro":1},{"id":"b"},{"id":"a\"\n"}]}"#), Ok(vec!["b".into(), "gemini-x".into()]));
        assert!(nombres(b"{}").is_err());
    }
    #[test]
    fn la_respuesta_sale_limpia() {
        assert_eq!(limpiar("a\u{1b}[31mb\u{1b}[0m\u{1b}]0;título\u{7}c\u{1b}]8;;http://x\u{1b}\\d\u{9b}2Je\u{0}\u{8}\u{202e}f\r\ng\rh"), "abcdef\ng\nh");
        assert_eq!(limpiar("\u{1b}]sin cierre\nqueda"), "queda");
        assert_eq!(limpiar("ñandú «sí» 🚀\u{1b}"), "ñandú «sí» 🚀");
        assert_eq!(limpiar("<think>a ver\n…</think>\n\n<dictado>Hola</dictado>"), "Hola");
    }
    #[test]
    fn los_errores_no_ensenan_la_llave() {
        let k = "sk-proj-ABCDEFGH1234567890";
        let e = |c, m: Value| fallo(c, m.to_string().as_bytes(), k);
        let r = e(400, json!({"error": {"message": format!("Bad key {k}\n o sk-proj-***7890 \u{1b}[31maquí")}}));
        assert_eq!(r, "El proveedor dijo: Bad key ••• o ••• aquí (400)");
        assert_eq!(e(400, json!([{"error": {"message": "uno"}}])), "El proveedor dijo: uno (400)");
        assert_eq!(e(400, json!({"code": "400", "error": "dos"})), "El proveedor dijo: dos (400)");
        assert!(e(422, json!({"error": "x".repeat(999)})).chars().count() < 180);
        for c in [401, 403, 404, 429, 503, 302, 418] { assert!(!e(c, json!({"error": k})).contains("sk-"), "{c}"); }
    }

    /// Un servidor que contesta una vez, y lo que le llegó.
    fn servidor(respuesta: Vec<u8>, tarda: Duration) -> (String, mpsc::Receiver<String>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let (base, (tx, rx)) = (format!("http://{}/v1", l.local_addr().unwrap()), mpsc::channel());
        std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let (mut v, mut b) = (vec![], [0u8; 4096]);
            loop {
                let n = s.read(&mut b).unwrap_or(0);
                v.extend_from_slice(&b[..n]);
                let t = String::from_utf8_lossy(&v);
                let falta = t.split_once("\r\n\r\n").is_none_or(|(c, r)| c.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ")?.parse::<usize>().ok()).unwrap_or(0) > r.len());
                if n == 0 || !falta { break; }
            }
            let _ = tx.send(String::from_utf8_lossy(&v).into_owned());
            std::thread::sleep(tarda);
            let _ = s.write_all(&respuesta);
        });
        (base, rx)
    }
    fn http(codigo: &str, cuerpo: &str) -> Vec<u8> { format!("HTTP/1.1 {codigo}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{cuerpo}", cuerpo.len()).into_bytes() }
    const NADA: Duration = Duration::ZERO;

    #[test]
    fn va_y_vuelve() {
        let (b, rx) = servidor(http("200 OK", &json!({"choices": [{"message": {"content": "Haz un commit."}, "finish_reason": "stop"}]}).to_string()), NADA);
        let r = destino(Cable::OpenAi, &b, "sk-prueba-1").pulir("m", "sis", "di «ñ» \"\\\nurl = x 🔑", &AtomicBool::new(false));
        assert_eq!(r, Ok("Haz un commit.".into()));
        let p = rx.recv().unwrap();
        let (cab, cuerpo) = p.split_once("\r\n\r\n").unwrap();
        assert!(cab.starts_with("POST /v1/chat/completions ") && cab.contains("authorization: Bearer sk-prueba-1"), "{cab}");
        assert_eq!(serde_json::from_str::<Value>(cuerpo).unwrap()["messages"][1]["content"], "di «ñ» \"\\\nurl = x 🔑");
    }
    #[test]
    fn lo_que_sale_mal_se_dice() {
        let pide = |b: &str, corta: bool, seg| destino(Cable::OpenAi, b, "sk-prueba-1").pedir("/x", Some("{}"), &AtomicBool::new(corta), Duration::from_secs(seg), 5000);
        assert!(pide(&servidor(http("401 No", "{\"error\":\"sk-prueba-1\"}"), NADA).0, false, 5).unwrap_err().contains("(401)"));
        assert!(pide(&servidor(http("200 OK", &"a".repeat(9000)), NADA).0, false, 5).unwrap_err().contains("grande"));
        assert!(pide(&servidor(http("200 OK", ""), Duration::from_secs(4)).0, false, 1).unwrap_err().contains("tardó"));
        let t = Instant::now();
        assert_eq!(pide(&servidor(http("200 OK", ""), Duration::from_secs(4)).0, true, 5), Err("Cancelado".into()));
        assert!(t.elapsed() < Duration::from_secs(2));
        // La redirección no se sigue: al otro sitio no llega nada.
        let (otro, llega) = servidor(http("200 OK", "{}"), NADA);
        assert!(pide(&servidor(format!("HTTP/1.1 307 Ve\r\nlocation: {otro}/x\r\ncontent-length: 0\r\nconnection: close\r\n\r\n").into_bytes(), NADA).0, false, 5).unwrap_err().contains("no se siguió"));
        assert!(llega.recv_timeout(Duration::from_millis(300)).is_err());
        assert!(pide("http://127.0.0.1:1/v1", false, 5).unwrap_err().contains("No hay nada abierto"));
    }
}
