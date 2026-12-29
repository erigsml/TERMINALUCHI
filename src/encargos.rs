//! Los agentes que levanta el de una terminal con un comando, como `grok -p …` u `opencode run …`: salen bajo su sesión, igual que en el chat.
//! Nadie avisa de ellos: se ven porque cuelgan de su proceso. Aquí solo se mira.
use crate::agentes;
use crate::sistema;
use crate::subagentes::{Sub, ordenar};
use serde_json::Value;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Lo que se mira de la conversación para saber con qué comando se levantó. Recién levantado, está al final.
const COLA: u64 = 512 << 10;
/// Pasado esto ya no se le busca otro nombre.
const RECIENTE: u64 = 10_000;

/// Qué se le encargó, si se lanzó para hacer una sola cosa. Una sesión normal o un servidor MCP no son un encargo.
fn encargo(agente: u8, a: &[String], cwd: &Path) -> Option<String> {
    let bins = agentes::AGENTES[agente as usize].bins;
    // Con `node /ruta/al/agente`, lo suyo empieza después.
    let salta = if a.first().is_some_and(|p| matches!(sistema::base(p), "node" | "bun" | "deno")) { 2 } else { 1 };
    let a = a.get(salta..)?;
    // El texto más largo que no es una opción: el encargo casi siempre tiene varias palabras.
    let suelto = |v: &[String]| v.iter().filter(|x| !x.starts_with('-') && x.contains(' ')).max_by_key(|x| x.len()).cloned().unwrap_or_default();
    let orden = match bins[0] { "opencode" => &["run"][..], "codex" => &["exec", "e"], _ => &[] };
    if !orden.is_empty() { let i = a.iter().position(|x| orden.contains(&x.as_str()))?; return Some(if bins[0] == "opencode" && !a[i + 1..].iter().any(|x| x.starts_with('-') || x.contains(' ')) { a[i + 1..].join(" ") } else { suelto(&a[i + 1..]) }); }
    let (i, (clave, junto)) = a.iter().enumerate().map(|(i, x)| (i, x.split_once('=').map_or((x.as_str(), None), |(c, v)| (c, Some(v))))).find(|x| matches!(x.1.0, "-p" | "--print" | "--single" | "--prompt" | "--prompt-file" | "--prompt-json"))?;
    let v = junto.map(String::from).or_else(|| a.get(i + 1).filter(|x| !x.starts_with('-')).cloned());
    Some(match v {
        Some(p) if clave == "--prompt-file" => leer_poco(&cwd.join(p)),
        Some(p) => p,
        None => suelto(a),
    })
}
fn leer_poco(p: &Path) -> String {
    let mut b = vec![];
    if p.is_file() { if let Ok(f) = std::fs::File::open(p) { let _ = f.take(4 << 10).read_to_end(&mut b); } }
    String::from_utf8_lossy(&b).into_owned()
}
/// El primer renglón, para la barra.
fn titulo(t: &str) -> String { t.lines().map(|l| l.trim().trim_start_matches('#').trim()).find(|l| !l.is_empty()).unwrap_or_default().chars().take(120).collect() }

/// Pone al día los que cuelgan de `pid`; devuelve `true` si algo cambió. `charla`: la conversación de quien los llama, si se sabe leer.
pub fn mirar(pid: i32, charla: Option<&Path>, v: &mut Vec<Sub>) -> bool {
    let ahora = crate::terminal::ahora_ms();
    let mut cambio = false;
    // Lo que sigue en el sistema puede ser ya otro programa con el mismo número.
    for s in v.iter_mut().filter(|s| s.vivo) { if let Some((a, p)) = s.de && ver(p).is_none_or(|q| q.0 != a) { (s.vivo, s.fin, cambio) = (false, ahora, true); } }
    let arbol = sistema::Arbol::leer();
    let mut cola = vec![(pid, vec![])];
    let mut vistos = vec![pid];
    while let Some((p, camino)) = cola.pop() {
        for h in arbol.hijos(p) {
            if vistos.contains(&h) || vistos.len() > 400 { continue; }
            vistos.push(h);
            let camino: Vec<i32> = [h].into_iter().chain(camino.iter().copied()).collect();
            let Some((a, que)) = ver(h) else { cola.push((h, camino)); continue };
            // Lo que levante él ya es cosa suya.
            if v.iter().any(|s| s.vivo && s.de == Some((a, h))) { continue; }
            let nombre = agentes::AGENTES[a as usize].nombre;
            let t = titulo(&que);
            v.push(Sub { id: format!("{h}-{ahora}"), tarea: if t.is_empty() { nombre.into() } else { t }, tipo: nombre.into(), vivo: true, desde: ahora, fin: ahora, ruta: camino.iter().find_map(|p| sistema::salida(*p)).unwrap_or_default(), de: Some((a, h)), encargo: que.chars().take(1200).collect(), llamada: None, charla: charla.map(PathBuf::from).unwrap_or_default() });
            cambio = true;
        }
    }
    if let Some(c) = charla && v.iter().any(|s| s.sin_nombre(ahora)) { cambio |= nombrar(&cola_de(c), v, ahora); }
    if cambio { ordenar(v); }
    cambio
}
/// ¿Es un agente lanzado para una sola cosa?
#[cfg(unix)]
pub fn es(p: i32) -> bool { ver(p).is_some() }
fn ver(p: i32) -> Option<(u8, String)> { let (c, a) = sistema::proceso(p)?; let k = agentes::de_proceso(&c, &a)?; Some((k, encargo(k, &a, &sistema::carpeta(p))?)) }
impl Sub { fn sin_nombre(&self, ahora: u64) -> bool { self.de.is_some() && self.llamada.is_none() && ahora.saturating_sub(self.desde) < RECIENTE } }

fn cola_de(p: &Path) -> Vec<u8> {
    let mut b = vec![];
    if let Ok(mut f) = std::fs::File::open(p) { let n = f.metadata().map_or(0, |m| m.len()); let _ = f.seek(SeekFrom::Start(n.saturating_sub(COLA))); let _ = f.take(COLA).read_to_end(&mut b); }
    b
}
/// Las piezas de una conversación de Claude que son de este tipo.
fn piezas<'a>(b: &'a [u8], marca: &'a str, tipo: &'a str) -> impl Iterator<Item = Value> + 'a {
    b.split(|c| *c == b'\n').filter(move |l| memchr::memmem::find(l, marca.as_bytes()).is_some()).filter_map(|l| serde_json::from_slice::<Value>(l).ok()).filter(|j| matches!(j["type"].as_str(), Some("assistant" | "user")))
        .flat_map(move |j| j["message"]["content"].as_array().into_iter().flatten().filter(|x| x["type"] == tipo).cloned().collect::<Vec<_>>())
}
/// Claude explica cada comando que ejecuta: es mejor nombre que el encargo entero.
fn nombrar(b: &[u8], v: &mut [Sub], ahora: u64) -> bool {
    let ordenes: Vec<(String, String, String)> = piezas(b, "\"tool_use\"", "tool_use").filter_map(|x| Some((x["id"].as_str()?.to_string(), x["input"]["command"].as_str()?.to_string(), x["input"]["description"].as_str().unwrap_or_default().to_string()))).collect();
    let mut cambio = false;
    for i in 0..v.len() {
        if !v[i].sin_nombre(ahora) { continue; }
        let bins = agentes::AGENTES[v[i].de.unwrap().0 as usize].bins;
        let libres: Vec<_> = ordenes.iter().rev().filter(|o| bins.iter().any(|b| o.1.contains(b)) && !v.iter().any(|s| s.llamada.as_ref() == Some(&o.0))).collect();
        // Si levantó varios a la vez, el suyo es el que lleva su encargo.
        let empieza: String = titulo(&v[i].encargo).chars().take_while(|c| !matches!(c, '"' | '\'' | '`' | '$' | '\\')).take(40).collect();
        let Some(o) = libres.iter().find(|o| empieza.chars().count() > 5 && o.1.contains(empieza.trim())).or(libres.first()) else { continue };
        if !o.2.trim().is_empty() { v[i].tarea = titulo(&o.2); }
        v[i].llamada = Some(o.0.clone());
        cambio = true;
    }
    cambio
}

/// Lo que devolvió aquel comando, según la conversación. `Err`: sigue en segundo plano y su salida va a ese archivo.
pub fn resultado(charla: &Path, llamada: &str) -> Option<Result<String, PathBuf>> {
    let b = std::fs::read(charla).ok()?;
    let x = piezas(&b, llamada, "tool_result").find(|x| x["tool_use_id"] == llamada)?;
    let t = crate::subagentes::texto(&x["content"]);
    Some(match t.split_once("Output is being written to: ").and_then(|(_, r)| r.split_once(".output")) { Some((r, _)) => Err(format!("{r}.output").into()), None => Ok(t) })
}
/// Sin colores ni lo que se reescribió encima.
pub fn sin_adornos(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    let mut c = t.chars().peekable();
    while let Some(x) = c.next() {
        match x {
            '\x1b' => match c.next() {
                Some('[') => while c.next().is_some_and(|y| !('@'..='~').contains(&y)) {},
                Some(']') => while let Some(y) = c.next() { if y == '\x07' { break; } if y == '\x1b' { c.next(); break; } },
                _ => {}
            },
            '\r' if c.peek().is_some_and(|y| *y != '\n') => s.truncate(s.rfind('\n').map_or(0, |i| i + 1)),
            x if x.is_control() && !matches!(x, '\n' | '\t') => {}
            x => s.push(x),
        }
    }
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn v(a: &[&str]) -> Vec<String> { a.iter().map(|s| s.to_string()).collect() }
    fn que(a: &[&str]) -> Option<String> { let a = v(a); let k = agentes::de_proceso("", &a)?; encargo(k, &a, Path::new("/")) }
    #[test]
    fn que_es_un_encargo() {
        assert_eq!(que(&["grok", "-p", "Revisa los tests", "--max-turns", "3"]).as_deref(), Some("Revisa los tests"));
        assert_eq!(que(&["agy", "--print=Haz el menú"]).as_deref(), Some("Haz el menú"));
        assert_eq!(que(&["claude", "-p", "--model", "opus", "Busca el error"]).as_deref(), Some("Busca el error"));
        assert_eq!(que(&["opencode", "run", "-m", "a/b", "Mira el código"]).as_deref(), Some("Mira el código"));
        assert_eq!(que(&["opencode", "run", "mira", "esto"]).as_deref(), Some("mira esto"));
        assert_eq!(que(&["node", "/usr/bin/codex", "exec", "--json", "Arregla ñandú y café"]).as_deref(), Some("Arregla ñandú y café"));
        // Una opción sin su texto sigue siendo un encargo: puede llegarle por la entrada.
        assert_eq!(que(&["claude", "-p"]).as_deref(), Some(""));
        // Una sesión normal, un servidor o el Baúl no lo son.
        for a in [&["grok"][..], &["grok", "agent", "stdio"], &["claude", "--resume", "x y"], &["opencode"], &["opencode", "serve"], &["codex"], &["agy", "--prompt-interactive", "hola tú"], &["terminaluchi", "baul", "mcp"], &["bash", "-c", "grok -p hola"]] { assert_eq!(que(a), None, "{a:?}"); }
    }
    fn sub(id: &str, a: u8, encargo: &str) -> Sub { Sub { id: id.into(), tarea: titulo(encargo), tipo: String::new(), vivo: true, desde: 1000, fin: 1000, ruta: PathBuf::new(), de: Some((a, 1)), encargo: encargo.into(), llamada: None, charla: PathBuf::new() } }
    #[test]
    fn toma_el_nombre_del_comando() {
        let linea = |id: &str, c: &str, d: &str| serde_json::json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": id, "name": "Bash", "input": {"command": c, "description": d}}]}}).to_string();
        let b = [linea("t0", "ls", "Lista"), linea("t1", "grok -p \"Revisa la API\"", "Grok revisa la API"), linea("t2", "grok -p \"Revisa el menú\"", "Grok revisa el menú"), linea("t3", "agy -p hola", "")].join("\n");
        let mut s = [sub("a", agentes::GROK, "Revisa la API"), sub("b", agentes::GROK, "Revisa el menú"), sub("c", agentes::ANTIGRAVITY, "hola"), sub("d", agentes::CLAUDE, "Otra cosa")];
        assert!(nombrar(b.as_bytes(), &mut s, 2000));
        assert_eq!(s.iter().map(|s| (s.tarea.as_str(), s.llamada.as_deref())).collect::<Vec<_>>(), [("Grok revisa la API", Some("t1")), ("Grok revisa el menú", Some("t2")), ("hola", Some("t3")), ("Otra cosa", None)]);
        assert!(!nombrar(b.as_bytes(), &mut s, 2000 + RECIENTE));
    }
    #[test]
    fn lee_lo_que_devolvio() {
        let p = std::env::temp_dir().join(format!("tlu-encargo-{}.jsonl", std::process::id()));
        let l = |id: &str, t: &str| serde_json::json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": t}]}}).to_string();
        std::fs::write(&p, [l("t1", "Todo bien"), l("t2", "Command running in background with ID: x. Output is being written to: C:\\a b\\x.output. You will")].join("\n")).unwrap();
        assert_eq!(resultado(&p, "t1"), Some(Ok("Todo bien".into())));
        assert_eq!(resultado(&p, "t2"), Some(Err("C:\\a b\\x.output".into())));
        assert_eq!(resultado(&p, "t3"), None);
        std::fs::remove_file(p).unwrap();
        assert_eq!(sin_adornos("\x1b[32mSí\x1b[0m\r\n10%\r90%\n\x1b]0;título\x07fin"), "Sí\n90%\nfin");
    }
    /// Uno de verdad, con una shell que se hace pasar por Grok.
    #[cfg(target_os = "linux")]
    #[test]
    fn lo_ve_nacer_y_terminar() {
        use std::os::unix::process::CommandExt;
        let p = std::env::temp_dir().join(format!("tlu-encargos-{}.txt", std::process::id()));
        let mut h = std::process::Command::new("bash").arg0("grok").args(["-c", "echo hola; read x", "-p", "Revisa los tests"]).stdin(std::process::Stdio::piped()).stdout(std::fs::File::create(&p).unwrap()).spawn().unwrap();
        let mut v = vec![];
        let mut hasta = |f: &dyn Fn(&Sub) -> bool| (0..250).any(|_| { mirar(std::process::id() as i32, None, &mut v); std::thread::sleep(std::time::Duration::from_millis(20)); v.iter().any(|s| s.tarea == "Revisa los tests" && f(s)) });
        assert!(hasta(&|s| s.vivo && s.ruta == p));
        drop(h.stdin.take());
        assert!(hasta(&|s| !s.vivo));
        h.wait().unwrap();
        assert_eq!(v.iter().filter(|s| s.tarea == "Revisa los tests").count(), 1);
        std::fs::remove_file(p).unwrap();
    }
}
