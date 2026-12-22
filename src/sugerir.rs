//! Sugerencias mientras escribes: aprenden de lo que usas en cada carpeta. Todo queda en tu equipo.
use crate::config::{dir_estado, home};
use crate::iconos::Icono;
use crate::shell::Shell;
use crate::terminal::ahora_ms;
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};

struct Uso { t: u64, carpeta: String, bien: bool, previo: String, cmd: String }
#[derive(Default)]
pub struct Memoria { v: Vec<Uso>, ejecutables: Vec<String>, archivo: PathBuf, shell: Option<Shell> }

#[derive(Clone, Debug, PartialEq)]
pub struct Opcion {
    pub icono: Icono,
    /// Lo que se ve y lo que se escribe.
    pub muestra: String,
    pub texto: String,
    pub detalle: String,
    /// Cuántas letras de lo escrito reemplaza.
    pub quita: usize,
}
/// `historia`: es el historial de la flecha arriba y no el menú de Tab. `desde`: primera fila a la vista.
#[derive(Clone)]
pub struct Completa { pub ops: Vec<Opcion>, pub sel: usize, pub desde: usize, pub panel: u32, pub entrada: String, pub historia: bool }
impl Completa {
    pub fn new(ops: Vec<Opcion>, panel: u32, entrada: String, historia: bool) -> Completa {
        let mut c = Completa { sel: 0, desde: 0, panel, entrada, historia, ops };
        // En el historial lo último que usaste queda abajo, ya elegido.
        if historia { c.elegir(c.ops.len().saturating_sub(1)); }
        c
    }
    pub fn filas(&self) -> usize { self.ops.len().min(if self.historia { 10 } else { 8 }) }
    pub fn elegir(&mut self, i: usize) {
        self.sel = i.min(self.ops.len().saturating_sub(1));
        self.desde = self.desde.clamp((self.sel + 1).saturating_sub(self.filas()), self.sel);
    }
}


impl Memoria {
    pub fn cargar(shell: Shell) -> Memoria {
        let archivo = dir_estado().join(shell.memoria());
        let t = std::fs::read(&archivo).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let mut m = Memoria { archivo, shell: Some(shell), ..Default::default() };
        for l in t.lines() {
            let c: Vec<&str> = l.splitn(5, '\x1f').collect();
            if let [t, d, b, p, q] = c[..] { m.v.push(Uso { t: t.parse().unwrap_or(0), carpeta: d.into(), bien: b == "0", previo: p.into(), cmd: q.into() }); }
        }
        // El archivo no crece sin fin: se queda con lo más reciente.
        if m.v.len() > 8000 {
            m.v.drain(..m.v.len() - 5000);
            let s: String = m.v.iter().map(renglon).collect();
            crate::uso::guardar(&m.archivo, s.as_bytes());
        }
        m
    }
    pub fn anotar(&mut self, cmd: &str, carpeta: &Path, salida: i32, previo: &str) {
        // Igual que en bash: si empieza con un espacio, no se recuerda.
        if cmd.is_empty() || cmd.starts_with(' ') || cmd.contains(['\n', '\x1f']) || cmd.len() > 400 { return; }
        let u = Uso { t: ahora_ms(), carpeta: carpeta.to_string_lossy().into(), bien: salida == 0 || salida == 130, previo: previo.lines().next().unwrap_or("").into(), cmd: cmd.into() };
        if let Ok(mut f) = crate::sistema::privado(std::fs::OpenOptions::new().append(true).create(true)).open(&self.archivo) { let _ = f.write_all(renglon(&u).as_bytes()); }
        self.v.push(u);
    }
    /// Comandos que empiezan así, del más al menos probable.
    fn mejores(&self, escrito: &str, carpeta: &Path, previo: &str) -> Vec<(&str, f32)> {
        let (c, ya) = (carpeta.to_string_lossy(), ahora_ms());
        let mut p: HashMap<&str, f32> = HashMap::new();
        for u in self.v.iter().filter(|u| u.cmd.len() > escrito.len() && u.cmd.starts_with(escrito)) {
            let dias = ya.saturating_sub(u.t) as f32 / 86_400_000.0;
            let mut w = 1.0 / (1.0 + dias / 5.0);
            if u.carpeta == c { w *= 5.0; }
            if !u.bien { w *= 0.1; }
            if !previo.is_empty() && u.previo == previo { w *= 3.0; }
            *p.entry(&u.cmd).or_default() += w;
        }
        let mut v: Vec<(&str, f32)> = p.into_iter().filter(|(k, _)| sirve(k, carpeta)).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
        v
    }
    /// Lo que falta por escribir, en gris. Con la línea vacía propone lo que sueles hacer después.
    pub fn fantasma(&self, escrito: &str, carpeta: &Path, previo: &str, historia: &[String]) -> Option<String> {
        if escrito.is_empty() {
            let c = carpeta.to_string_lossy();
            let mut n: HashMap<&str, u32> = HashMap::new();
            let mut total = 0;
            for u in self.v.iter().filter(|u| !previo.is_empty() && u.previo == previo && u.carpeta == c && u.bien) { *n.entry(&u.cmd).or_default() += 1; total += 1; }
            let (k, q) = n.into_iter().max_by_key(|x| x.1)?;
            return (q >= 2 && q * 2 >= total && k != previo && sirve(k, carpeta)).then(|| k.into());
        }
        if escrito.trim().is_empty() { return None; }
        if let Some((k, _)) = self.mejores(escrito, carpeta, previo).first() { return Some(k[escrito.len()..].into()); }
        historia.iter().rev().filter(|h| sirve(h, carpeta)).find_map(|h| h.strip_prefix(escrito).filter(|r| !r.is_empty())).map(String::from)
    }

    /// Historial para la flecha arriba, del más viejo al más nuevo. Con algo escrito, lo que empieza igual;
    /// si no hay nada así, lo que lo contiene.
    pub fn anteriores(&self, escrito: &str, historia: &[String]) -> Vec<Opcion> {
        let ultimo: HashMap<&str, &Uso> = self.v.iter().map(|u| (u.cmd.as_str(), u)).collect();
        let quita = escrito.chars().count();
        let min = escrito.to_lowercase();
        // Un carácter de control escrito en la shell haría algo distinto de lo que se ve.
        let vale = |h: &&String| !h.trim().is_empty() && !h.starts_with(' ') && !h.contains(char::is_control);
        let mut v: Vec<&String> = historia.iter().filter(vale).filter(|h| h.starts_with(escrito)).collect();
        if v.is_empty() { v = historia.iter().filter(vale).filter(|h| h.to_lowercase().contains(&min)).collect(); }
        v.into_iter().map(|h| {
            let detalle = ultimo.get(h.as_str()).map(|u| {
                let c = Path::new(&u.carpeta);
                format!("{}{} · {}", if u.bien { "" } else { "falló · " }, crate::app::corta(c), crate::uso::hace(u.t))
            }).unwrap_or_default();
            Opcion { icono: Icono::Historial, muestra: h.clone(), texto: h.clone(), detalle, quita }
        }).collect()
    }

    /// Los programas que más usas.
    fn frecuentes(&self) -> Vec<(Icono, String, String)> {
        let mut n: HashMap<&str, u32> = HashMap::new();
        for u in &self.v { if let Some(p) = u.cmd.trim_start_matches("sudo ").split(' ').next().filter(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c))) { *n.entry(p).or_default() += 1; } }
        let mut v: Vec<_> = n.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        v.into_iter().take(12).map(|(p, _)| (Icono::Terminal, p.to_string(), "lo usas seguido".into())).collect()
    }
    /// Lo que ofrece Tab. Vacío: que lo resuelva bash con sus propias reglas.
    pub fn completar(&mut self, escrito: &str, carpeta: &Path, previo: &str, historia: &[String]) -> Vec<Opcion> {
        if escrito.contains(['"', '\'', '`', '$', '\n']) { return vec![]; }
        // Las rutas de PowerShell y las de adentro de WSL las completa mejor la propia shell.
        let suyas = matches!(self.shell, Some(Shell::PowerShell | Shell::Wsl));
        // Solo importa el último comando de la línea: «cd x && git ch».
        let corte = escrito.rfind(['|', ';', '&', '(']).map(|i| i + 1).unwrap_or(0);
        let seg = escrito[corte..].trim_start();
        let pal = partir(seg);
        let tok = if seg.is_empty() || (seg.ends_with(' ') && !seg.ends_with("\\ ")) { String::new() } else { pal.last().cloned().unwrap_or_default() };
        let antes: Vec<&str> = pal[..pal.len() - usize::from(!tok.is_empty())].iter().map(|s| s.as_str()).collect();
        let quita = tok.chars().count();
        let mut v: Vec<Opcion> = vec![];
        let mut candidatos: Vec<(Icono, String, String)> = vec![];
        let mut rutas: Option<bool> = None; // Some(solo_carpetas)
        if antes.is_empty() {
            if tok.is_empty() { candidatos = self.frecuentes(); } else if tok.contains('/') || tok.starts_with('~') { rutas = Some(false); } else {
                if self.ejecutables.is_empty() { self.ejecutables = ejecutables(); }
                let veces = |c: &str| self.v.iter().filter(|u| u.cmd.split(' ').next() == Some(c)).count();
                let mut e: Vec<(usize, &String)> = self.ejecutables.iter().filter(|e| e.starts_with(&tok)).map(|e| (veces(e), e)).collect();
                e.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.len().cmp(&b.1.len())).then(a.1.cmp(b.1)));
                candidatos = e.into_iter().take(12).map(|(_, e)| (Icono::Terminal, e.clone(), "programa".into())).collect();
            }
        } else if tok.starts_with('-') { return vec![]; } else {
            let sub = antes.get(1).copied().unwrap_or("");
            match (antes[0], antes.len()) {
                ("git", 1) => candidatos = lista(GIT),
                ("git", _) if matches!(sub, "checkout" | "switch" | "merge" | "rebase" | "branch" | "cherry-pick" | "log" | "diff" | "push" | "pull") => {
                    if matches!(sub, "push" | "pull") && antes.len() == 2 { candidatos = salida(carpeta, &["remote"]).into_iter().map(|r| (Icono::Derecha, r, "remoto".into())).collect(); }
                    else {
                        candidatos = salida(carpeta, &["for-each-ref", "--sort=-committerdate", "--count=60", "--format=%(refname:short)\x1f%(committerdate:relative)", "refs/heads", "refs/remotes"]).into_iter()
                            .filter_map(|l| { let (n, f) = l.split_once('\x1f')?; (!n.ends_with("/HEAD") && n.contains(|c: char| c != '/') && n != "origin").then(|| (Icono::Rama, n.to_string(), f.to_string())) }).collect();
                        if matches!(sub, "diff" | "checkout") { rutas = Some(false); }
                    }
                }
                ("git", _) if matches!(sub, "add" | "restore" | "stage" | "rm") => {
                    // Primero lo que de verdad cambió.
                    candidatos = salida(carpeta, &["-c", "status.relativePaths=true", "status", "--ignore-submodules=dirty", "--short", "--untracked-files=normal"]).into_iter().filter_map(|l| { let e = l.get(..2)?.trim().to_string(); let r = l.get(3..)?.rsplit(" -> ").next()?.trim_matches('"').to_string(); Some((Icono::Archivo, r, match e.as_str() { "??" => "nuevo", "M" | "MM" => "modificado", "D" => "borrado", _ => "cambiado" }.into())) }).collect();
                    rutas = Some(false);
                }
                ("npm" | "pnpm" | "yarn" | "bun", 1) => { candidatos = lista(NPM); if antes[0] != "npm" { candidatos.extend(guiones(carpeta)); } }
                ("npm" | "pnpm" | "yarn" | "bun", 2) if matches!(sub, "run" | "run-script") => candidatos = guiones(carpeta),
                ("cargo", 1) => candidatos = lista(CARGO),
                ("docker", 1) => candidatos = lista(DOCKER),
                ("dotnet", 1) => candidatos = lista(DOTNET),
                ("docker", 2) if sub == "compose" => candidatos = lista(COMPOSE),
                ("ssh" | "scp" | "sftp", _) => { candidatos = equipos(); if antes[0] != "ssh" { rutas = Some(false); } }
                ("make", _) => candidatos = metas(carpeta),
                ("cd" | "pushd" | "rmdir", _) => rutas = Some(true),
                ("sudo" | "time" | "env" | "which" | "man", 1) => { if self.ejecutables.is_empty() { self.ejecutables = ejecutables(); } candidatos = if tok.is_empty() { self.frecuentes() } else { self.ejecutables.iter().filter(|e| e.starts_with(&tok)).take(12).map(|e| (Icono::Terminal, e.clone(), "programa".into())).collect() }; }
                _ => rutas = Some(false),
            }
        }
        if suyas { rutas = None; }
        let min = tok.to_lowercase();
        // Lo que empieza igual; solo si no hay nada así, lo que lo contiene.
        for pasada in 0..2 {
            if !v.is_empty() { break; }
            for (i, n, d) in &candidatos {
                let k = n.to_lowercase();
                if if pasada == 0 { k.starts_with(&min) } else { !k.starts_with(&min) && k.contains(&min) } {
                    v.push(Opcion { icono: *i, muestra: n.clone(), texto: format!("{} ", escapar(n)), detalle: d.clone(), quita });
                }
            }
        }
        if let Some(solo) = rutas {
            // Las carpetas que más visitas van primero.
            let mut r = archivos(&tok, carpeta, solo, quita);
            if solo { let n = |o: &Opcion| { let q = o.texto.trim_end_matches('/'); self.v.iter().filter(|u| u.cmd.strip_prefix("cd ").is_some_and(|c| c.trim_end_matches('/') == q)).count() }; let ult = desescapar(tok.rsplit('/').next().unwrap_or("")).to_lowercase(); r.sort_by_cached_key(|o| (!o.muestra.to_lowercase().starts_with(&ult), std::cmp::Reverse(n(o)))); }
            v.extend(r);
        }
        // Y arriba del todo, los comandos completos que ya usaste y empiezan así.
        if escrito.trim().len() >= 2 {
            let mut vistos = HashSet::new();
            let mut h: Vec<String> = self.mejores(escrito, carpeta, previo).into_iter().map(|x| x.0.to_string()).collect();
            h.extend(historia.iter().rev().filter(|h| h.len() > escrito.len() && h.starts_with(escrito) && sirve(h, carpeta)).take(6).cloned());
            let total = escrito.chars().count();
            let ops: Vec<Opcion> = h.into_iter().filter(|c| vistos.insert(c.clone()) && !v.iter().any(|o| escrito[..escrito.len() - tok.len()].to_string() + o.texto.trim_end() == *c)).take(3)
                .map(|c| Opcion { icono: Icono::Historial, muestra: c.clone(), texto: c, detalle: "ya lo usaste".into(), quita: total }).collect();
            v.splice(0..0, ops);
        }
        v.truncate(60);
        // Si solo queda lo que ya está escrito, no hay nada que ofrecer.
        if v.len() == 1 && v[0].texto.trim_end() == tok { v[0].texto = format!("{tok} "); }
        v
    }
}
/// Siguiente trozo de una recomendación: hasta el fin de la palabra o de la carpeta.
pub fn trozo(s: &str) -> &str {
    let mut vio = false;
    let mut esc = false;
    for (i, c) in s.char_indices() {
        // El espacio que cierra la palabra entra; así el siguiente Tab sigue con la próxima.
        if vio && !esc && (c == ' ' || c == '/') { return &s[..i + 1]; }
        if c != ' ' && c != '/' { vio = true; }
        esc = c == '\\' && !esc;
    }
    s
}
fn renglon(u: &Uso) -> String { format!("{}\x1f{}\x1f{}\x1f{}\x1f{}\n", u.t, u.carpeta, u8::from(!u.bien), u.previo, u.cmd) }
/// Un «cd» a una carpeta que aquí no existe no se sugiere.
fn sirve(cmd: &str, carpeta: &Path) -> bool {
    match cmd.strip_prefix("cd ") {
        Some(r) if !r.contains(['&', ';', '|', '$', '"', '\'', '*']) && r.trim() != "-" => resolver(&desescapar(r.trim()), carpeta).is_dir()
            // En Windows la barra invertida separa carpetas, y Git Bash escribe C:\ como /c/.
            || cfg!(windows) && (resolver(r.trim(), carpeta).is_dir() || r.starts_with('/') && crate::shell::carpeta(r.trim()).is_some_and(|p| p.is_dir())),
        _ => true,
    }
}
fn resolver(r: &str, carpeta: &Path) -> PathBuf {
    if r == "~" { home() } else if let Some(x) = r.strip_prefix("~/").or_else(|| r.strip_prefix("~\\").filter(|_| cfg!(windows))) { home().join(x) } else { carpeta.join(r) }
}
fn partir(s: &str) -> Vec<String> {
    let (mut v, mut a, mut esc) = (vec![], String::new(), false);
    for c in s.chars() {
        if c == ' ' && !esc { if !a.is_empty() { v.push(std::mem::take(&mut a)); } } else { a.push(c); }
        esc = c == '\\' && !esc;
    }
    if !a.is_empty() { v.push(a); }
    v
}
fn desescapar(s: &str) -> String {
    let (mut r, mut esc) = (String::new(), false);
    for c in s.chars() { if c == '\\' && !esc { esc = true; } else { r.push(c); esc = false; } }
    r
}
fn escapar(s: &str) -> String {
    let mut r = String::new();
    // Un salto de línea escrito en la shell ejecutaría lo que venga antes: esos nombres no se completan.
    for c in s.chars().filter(|c| !c.is_control()) { if " \\'\"`$&|;<>()*?[]{}!#".contains(c) { r.push('\\'); } r.push(c); }
    r
}
fn lista(t: &str) -> Vec<(Icono, String, String)> {
    t.lines().filter_map(|l| { let (a, b) = l.trim().split_once(' ')?; Some((Icono::Derecha, a.into(), b.trim().into())) }).collect()
}
fn salida(dir: &Path, args: &[&str]) -> Vec<String> {
    crate::visor::git_crudo(dir, args).map(|o| String::from_utf8_lossy(&o.stdout).lines().map(String::from).collect()).unwrap_or_default()
}
fn guiones(carpeta: &Path) -> Vec<(Icono, String, String)> {
    let Some(t) = carpeta.ancestors().find_map(|d| std::fs::read(d.join("package.json")).ok()) else { return vec![] };
    let j: serde_json::Value = serde_json::from_slice(&t).unwrap_or_default();
    j["scripts"].as_object().map(|o| o.iter().map(|(k, v)| (Icono::Codigo, k.clone(), v.as_str().unwrap_or("").into())).collect()).unwrap_or_default()
}
fn equipos() -> Vec<(Icono, String, String)> {
    let t = std::fs::read_to_string(home().join(".ssh/config")).unwrap_or_default();
    t.lines().filter_map(|l| l.trim().strip_prefix("Host ")).flat_map(|l| l.split_whitespace()).filter(|h| !h.contains(['*', '?'])).map(|h| (Icono::Terminal, h.to_string(), "servidor".into())).collect()
}
fn metas(carpeta: &Path) -> Vec<(Icono, String, String)> {
    let t = std::fs::read_to_string(carpeta.join("Makefile")).unwrap_or_default();
    t.lines().filter_map(|l| l.split_once(':')).filter(|(k, v)| !k.is_empty() && !v.starts_with('=') && k.chars().all(|c| c.is_alphanumeric() || "-_".contains(c))).map(|(k, _)| (Icono::Derecha, k.into(), "meta".into())).collect()
}
fn ejecutables() -> Vec<String> {
    let mut v: HashSet<String> = ["cd", "alias", "export", "source", "history", "jobs", "exit", "unset", "type"].iter().map(|s| s.to_string()).collect();
    for d in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
        if let Ok(r) = std::fs::read_dir(d) { v.extend(r.flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| !n.starts_with('.') && (!cfg!(windows) || crate::sistema::base(n) != n)).map(|n| crate::sistema::base(&n).to_string())); }
    }
    let mut v: Vec<String> = v.into_iter().collect();
    v.sort();
    v
}
fn archivos(tok: &str, carpeta: &Path, solo_dirs: bool, quita: usize) -> Vec<Opcion> {
    let (base, pre) = match tok.rfind('/') { Some(i) => tok.split_at(i + 1), None => ("", tok) };
    if tok == "~" { return vec![Opcion { icono: Icono::Carpeta, muestra: "~/".into(), texto: "~/".into(), detalle: "tu carpeta".into(), quita }]; }
    let pre = desescapar(pre).to_lowercase();
    let Ok(r) = std::fs::read_dir(resolver(&desescapar(base), carpeta)) else { return vec![] };
    let mut v: Vec<(bool, bool, bool, String)> = r.flatten().take(4000).filter_map(|e| {
        let n = e.file_name().into_string().ok().filter(|n| !n.chars().any(char::is_control))?;
        let dir = e.path().is_dir();
        let k = n.to_lowercase();
        if (solo_dirs && !dir) || (n.starts_with('.') && !pre.starts_with('.')) || !k.contains(&pre) { return None; }
        Some((!k.starts_with(&pre), !dir, n.starts_with('.'), n))
    }).collect();
    if v.iter().any(|x| !x.0) { v.retain(|x| !x.0); }
    v.sort_by_cached_key(|(a, b, c, n)| (*a, *b, *c, n.to_lowercase()));
    v.into_iter().take(60).map(|(_, no_dir, _, n)| Opcion {
        icono: if no_dir { Icono::Archivo } else { Icono::Carpeta },
        texto: format!("{base}{}{}", escapar(&n), if no_dir { " " } else { "/" }),
        muestra: if no_dir { n } else { format!("{n}/") },
        detalle: String::new(), quita,
    }).collect()
}

const GIT: &str = "status ver qué cambió\nadd preparar cambios\ncommit guardar los cambios\npush subir\npull bajar\ncheckout cambiar de rama o restaurar\nswitch cambiar de rama\nbranch ramas\nlog historial\ndiff ver diferencias\nmerge unir otra rama\nstash guardar para después\nfetch traer sin mezclar\nrebase reaplicar commits\nrestore descartar cambios\nreset mover la rama\nclone copiar un repositorio\nblame quién cambió cada línea\nshow ver un commit\ncherry-pick traer un commit\nremote remotos\ntag etiquetas\nworktree varias copias de trabajo\ninit crear repositorio";
const NPM: &str = "run ejecutar un script\ninstall instalar dependencias\nstart iniciar\ntest probar\nbuild compilar\nci instalación limpia\nuninstall quitar un paquete\nupdate actualizar\noutdated ver desactualizados\naudit revisar seguridad\ninit crear package.json\npublish publicar";
const CARGO: &str = "run compilar y ejecutar\nbuild compilar\ncheck revisar sin compilar\ntest probar\nadd agregar dependencia\nclippy consejos\nfmt dar formato\nupdate actualizar dependencias\ninstall instalar\nclean borrar lo compilado\nnew proyecto nuevo";
const DOCKER: &str = "compose varios contenedores\nps contenedores activos\nlogs ver registros\nexec ejecutar dentro\nimages imágenes\nbuild construir imagen\nrun crear y ejecutar\nstop detener\nstart iniciar\nrestart reiniciar\nrm borrar contenedor\npull bajar imagen\nstats consumo";
const COMPOSE: &str = "up levantar\ndown bajar\nlogs ver registros\nps estado\nbuild construir\nrestart reiniciar\nexec ejecutar dentro\npull bajar imágenes\nstop detener";
const DOTNET: &str = "run ejecutar\nbuild compilar\nwatch recargar al cambiar\ntest probar\nrestore traer paquetes\nadd agregar paquete o referencia\npublish publicar\nef base de datos (EF Core)\nnew proyecto nuevo\nclean limpiar";

#[cfg(test)]
mod pruebas {
    use super::*;
    fn m(v: &[(&str, &str, bool, &str)]) -> Memoria {
        Memoria { v: v.iter().map(|(c, d, b, p)| Uso { t: ahora_ms(), carpeta: d.to_string(), bien: *b, previo: p.to_string(), cmd: c.to_string() }).collect(), ejecutables: vec!["git".into(), "gimp".into()], ..Default::default() }
    }
    #[test]
    fn aprende_por_carpeta() {
        let q = m(&[("npm run dev", "/a", true, ""), ("npm test", "/b", true, ""), ("npm test", "/b", true, ""), ("npm fallo", "/a", false, "")]);
        assert_eq!(q.fantasma("npm ", Path::new("/a"), "", &[]).as_deref(), Some("run dev"));
        assert_eq!(q.fantasma("npm ", Path::new("/b"), "", &[]).as_deref(), Some("test"));
    }
    #[test]
    fn propone_el_siguiente() {
        let q = m(&[("git commit", "/a", true, "git add ."), ("git commit", "/a", true, "git add .")]);
        assert_eq!(q.fantasma("", Path::new("/a"), "git add .", &[]).as_deref(), Some("git commit"));
        assert_eq!(q.fantasma("", Path::new("/b"), "git add .", &[]), None);
    }
    #[test]
    fn historial_de_la_flecha() {
        let q = m(&[("git push", "/a", false, "")]);
        let h: Vec<String> = ["ls", "git status", " secreto", "x\x1b[A", "git push", "cargo test"].map(String::from).into();
        let t = |e: &str| q.anteriores(e, &h).into_iter().map(|o| o.texto).collect::<Vec<_>>();
        assert_eq!(t(""), ["ls", "git status", "git push", "cargo test"]);
        assert_eq!(t("git "), ["git status", "git push"]);
        assert_eq!(t("TEST"), ["cargo test"]);
        assert!(t("nada").is_empty());
        assert!(q.anteriores("git p", &h)[0].detalle.starts_with("falló · a"));
        let muchos: Vec<String> = (0..30).map(|i| format!("c{i}")).collect();
        let mut c = Completa::new(q.anteriores("", &muchos), 1, String::new(), true);
        assert_eq!((c.sel, c.desde), (29, 20));
        c.elegir(25); assert_eq!(c.desde, 20);
        c.elegir(5); assert_eq!(c.desde, 5);
        c.elegir(99); assert_eq!((c.sel, c.desde), (29, 20));
    }
    #[test]
    fn rellena_por_trozos() {
        let mut s = "dnf install ladspa-swh-plugins";
        let mut v = vec![];
        while !s.is_empty() { let t = trozo(s); v.push(t); s = &s[t.len()..]; }
        assert_eq!(v, ["dnf ", "install ", "ladspa-swh-plugins"]);
        assert_eq!(trozo("ithub/Tienda"), "ithub/");
        assert_eq!(trozo("Mi\\ carpeta/x"), "Mi\\ carpeta/");
        assert_eq!(trozo(" run dev"), " run ");
        let mut q = m(&[("npm run dev", "/a", true, "")]);
        assert_eq!(q.completar("sudo ", Path::new("/a"), "", &[])[0].texto, "npm ");
    }
    #[test]
    fn completa() {
        let d = std::env::temp_dir().join(format!("tlu-{}", std::process::id()));
        std::fs::create_dir_all(d.join("Mi carpeta")).unwrap();
        std::fs::write(d.join("package.json"), r#"{"scripts":{"dev":"vite","build":"tsc"}}"#).unwrap();
        let mut q = m(&[]);
        let t = |v: Vec<Opcion>| v.into_iter().map(|o| (o.texto, o.quita)).collect::<Vec<_>>();
        assert_eq!(t(q.completar("cd mi", &d, "", &[])), [("Mi\\ carpeta/".to_string(), 2)]);
        assert_eq!(t(q.completar("npm run d", &d, "", &[])), [("dev ".to_string(), 1)]);
        assert_eq!(t(q.completar("ls && git chec", &d, "", &[])), [("checkout ".to_string(), 4)]);
        assert_eq!(t(q.completar("gi", &d, "", &["git status".into()]))[0], ("git status".to_string(), 2));
        assert!(q.completar("echo \"ho", &d, "", &[]).is_empty());
        std::fs::remove_dir_all(d).unwrap();
    }
}
