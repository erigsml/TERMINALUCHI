//! Visor de archivos: texto con colores, imágenes, SVG y quién cambió cada línea (al estilo GitLens).
use crate::editar::{Base, Edicion};
use crate::parche::{self, Parche};
use crate::carril::{Carril, Marca, leer_marcas};
use crate::app::{Accion, App, Rect, dentro};
use crate::fuentes::{MONO, UI};
use crate::iconos::Icono;
use crate::interfaz::Grafico;
use crate::lienzo::{Lienzo, mezclar};
use crate::terminal::{Aviso, Proxy};
use crate::uso::hace;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use unicode_width::UnicodeWidthChar;

#[derive(Clone, Debug, PartialEq)]
pub enum Boton { Editar, /** Un Markdown, dibujado o como texto. */ Leer(bool), Enlace(String), CopiarCodigo(usize), Autores, Historial, Ver(String), Codigo, Fondo, /** `None`: todos. */ Color(Option<u32>), Lado, CopiarPng, Sacar(crate::dibujo::Formato), Nada, Zoom(i8), Guardar, Descartar, Plegar(u32), IrArchivo(u32), Abrir(PathBuf), /** La barra o la miniatura. */ Carril }

#[derive(Clone, Default, Debug)]
pub struct Commit { pub sha: String, pub autor: String, pub t: u64, pub msg: String }
#[derive(Default)]
pub struct Linea { pub txt: String, /** desde qué byte, color (255 = normal) y estilo */ pub tonos: Vec<(u32, u8, u8)> }
pub fn ext_imagen(p: &Path) -> bool { p.extension().is_some_and(|e| ["png", "jpg", "jpeg", "webp", "gif", "bmp", "svg", "ico"].iter().any(|x| e.eq_ignore_ascii_case(x))) }
pub enum Imagen { Mapa(image::RgbaImage), Svg(Box<crate::dibujo::Dibujo>) }
pub enum Contenido { Cargando, Texto(Vec<Linea>), Parche(Box<Parche>, Vec<Linea>), Imagen(Imagen), Nada(String) }
#[derive(Default)]
pub struct Git { historial: Vec<Commit>, autores: Vec<Commit>, /** por línea, índice en `autores` */ pub lineas: Vec<u32> }
impl std::fmt::Debug for Parte { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("Parte") } }
pub enum Parte { Contenido(Contenido, u64, Option<Base>), Git(Git), Marcas(Vec<Marca>), Foto(PathBuf, i32, i32, Vec<u8>), /** toca volver a colorear lo que se escribe */ Tinta, Tonos(u64, Vec<Linea>), Colores(Vec<(usize, Linea)>) }

pub struct Vista {
    pub ruta: PathBuf,
    /// Si no es `None`, lo que se ve es ese commit y no el archivo.
    pub commit: Option<String>,
    /// Se reemplaza al abrir otro archivo, como la vista previa de VS Code.
    pub previa: bool,
    pub cont: Contenido,
    pub git: Git,
    pub peso: u64,
    turno: u32,
    ver_autores: bool,
    ver_hist: bool,
    pub codigo: bool,
    pub lector: crate::lector::Lector,
    pub desliza: f32,
    hist_desliza: usize,
    pub linea: Option<usize>,
    pub sel: Option<((usize, usize), (usize, usize))>,
    /// Filas en pantalla: (línea, byte donde empieza), calculadas para un ancho.
    pub filas: Vec<(u32, u32)>,
    pub cols: usize,
    /// Último ancho usado, para rehacer las filas entre dibujo y dibujo.
    pub ult: usize,
    pub pad: i32,
    pub ed: Option<Edicion>,
    pub seguir: bool,
    pub git_viejo: bool,
    /// Qué líneas cambiaron desde el último commit, y cómo estaban en el disco antes de escribir.
    pub marcas: Vec<Marca>,
    pub en_disco: Vec<Marca>,
    pub carril: Carril,
    /// La palabra señalada con Ctrl y, al llegar de otro sitio, a qué línea y byte hay que ir.
    pub apunta: Option<(usize, usize, usize)>,
    pub destino: Option<(usize, usize)>,
    /// Es la ventanita de un commit y no una pestaña.
    pub asoma: bool,
    pub zona: Rect,
    pub margen: i32,
    pub celda: (i32, i32),
    zoom: f32,
    centro: (f32, f32),
    fondo: u8,
    escala: f32,
    cache: Option<((i32, i32, i32, i32), i32, i32, Vec<u8>)>,
}

static TURNO: AtomicU32 = AtomicU32::new(1);
fn ext(p: &Path) -> String { p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }
pub fn ancho(c: char, col: usize) -> usize { if c == '\t' { 4 - col % 4 } else { c.width().unwrap_or(0) } }

/// ¿Este repositorio manda a git a una ruta de red? En Windows, abrirla enviaría tus credenciales a ese equipo.
/// Ante la duda dice que sí: solo se pierde ver los cambios de ese repositorio.
/// No busca repositorios metidos en subcarpetas: habría que recorrer el proyecto entero cada vez. Clonar no los trae; un .zip, sí.
pub fn git_de_red(dir: &Path) -> bool {
    let leer = |p: PathBuf| std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    // Git también prueba si cada carpeta es ella misma un repositorio, y entonces sigue su «commondir».
    // Se pregunta sin seguir enlaces: seguir uno ya sería abrir la ruta a la que apunta.
    let hay = |p: &Path| std::fs::symlink_metadata(p).is_ok();
    let enlace = |p: &Path| std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink());
    let raros = |g: &Path| ["", "HEAD", "config", "config.worktree", "commondir", "index", "refs", "packed-refs", "info", "objects", "objects/info", "objects/pack"].iter().any(|n| enlace(&if n.is_empty() { g.to_path_buf() } else { g.join(n) }));
    if dir.ancestors().any(|d| hay(&d.join("commondir"))) { return true; }
    // Todos los que haya hacia arriba: si el más cercano no vale, git sigue con el siguiente.
    dir.ancestors().map(|d| (d, d.join(".git"))).filter(|(_, g)| hay(g)).any(|(d, mut g)| {
        if raros(&g) { return true; }
        if g.is_file() {
            let t = leer(g);
            // Solo la forma exacta que escribe git: si él la leyera distinto, no serviría de nada revisarla.
            let Some(r) = t.strip_prefix("gitdir: ").and_then(limpia) else { return true };
            if de_red(r) { return true; }
            g = d.join(r);
            if raros(&g) || !g.join("HEAD").is_file() { return true; }
        }
        let comun = leer(g.join("commondir"));
        let Some(comun) = limpia(&comun) else { return true };
        if de_red(comun) { return true; }
        let base = g.join(comun);
        if raros(&base) { return true; }
        // Un almacén prestado puede a su vez apuntar a otro: no se siguen.
        hay(&base.join("objects/info/alternates")) || [g.join("config"), g.join("config.worktree"), base.join("config")].into_iter().any(|p| config_de_red(&leer(p)))
    })
}
/// Una ruta relativa, sin disco ni equipo.
fn enlace_junto(h: &str) -> bool { !h.starts_with(['/', '\\']) && !h.contains(':') }
/// La ruta que trae un archivo de git, sin su salto de línea. `None` si trae algo raro.
fn limpia(s: &str) -> Option<&str> {
    let s = s.trim_end_matches(['\r', '\n']);
    (s == s.trim() && !s.contains(|c: char| c.is_control() || c == char::REPLACEMENT_CHARACTER)).then_some(s)
}
pub fn de_red(s: &str) -> bool { let mut c = s.trim_start().chars(); matches!((c.next(), c.next()), (Some('/' | '\\'), Some('/' | '\\' | '?'))) }
fn config_de_red(t: &str) -> bool {
    t.lines().any(|l| {
        // Las comillas pueden ir en cualquier parte del valor.
        let l = l.replace('"', "");
        let l = l.trim();
        // Lo incluido y las líneas partidas no se siguen.
        if l.to_lowercase().contains("[include") || l.ends_with('\\') { return true; }
        // La dirección de un remoto sí puede ser de red: mirar el repositorio no la usa.
        if l.split_once('=').is_some_and(|(k, _)| matches!(k.trim().to_lowercase().as_str(), "url" | "pushurl")) { return false; }
        // Git amplía «%(prefix)» y «:(optional)», así que la ruta de red puede no estar al principio.
        l.match_indices('=').any(|(i, _)| {
            let v = l[i + 1..].trim();
            de_red(v) || v.starts_with(['%', ':']) || v.replace("\\\\", "\\").as_bytes().windows(2).any(|w| w.iter().all(|c| matches!(c, b'/' | b'\\')))
        })
    })
}
/// Git listo para mirar un repositorio que puede ser de cualquiera: nada de su configuración debe ejecutarse.
fn orden_git(dir: &Path) -> Command {
    let mut c = crate::sistema::orden("git");
    // Sin repositorio que mirar, git termina sin tocar nada.
    if cfg!(windows) && git_de_red(dir) { c.env("GIT_DIR", "de-red"); }
    c.arg("-C").arg(dir).args(["-c", "core.fsmonitor=false", "-c", "core.quotepath=false", "-c", "safe.bareRepository=explicit", "-c", &format!("core.hooksPath={}", sin_hooks())])
        // Si al repositorio le faltan objetos, no se los pide a nadie.
        .env("GIT_NO_LAZY_FETCH", "1").env("GIT_ALLOW_PROTOCOL", "ninguno")
        .stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    c
}
/// Una carpeta que no existe: ahí no hay ningún hook.
fn sin_hooks() -> String { crate::config::dir_estado().join("sin-hooks").to_string_lossy().into_owned() }
/// Los «filter» y los «hook» que trae la configuración del repositorio son programas: así se apagan.
/// Los que configuraste tú para todo el equipo (git-lfs, por ejemplo) siguen valiendo.
/// Hay que preguntarlo en la misma carpeta donde se va a trabajar: con «includeIf» la respuesta cambia de una rama a otra.
fn programas_fuera(dir: &Path) -> Option<Vec<(String, String)>> {
    let o = orden_git(dir).args(["config", "--show-scope", "--null", "--name-only", "--get-regexp", r"^(filter|hook)\."]).output().ok()?;
    // Sin ninguno, git termina con 1.
    if !matches!(o.status.code(), Some(0 | 1)) { return None; }
    let t = String::from_utf8(o.stdout).ok()?;
    let v: Vec<&str> = t.split_terminator('\0').collect();
    let fs = v.chunks_exact(2).filter(|x| matches!(x[0], "local" | "worktree")).filter_map(|x| x[1].rsplit_once('.'));
    Some(fs.flat_map(|(f, _)| {
        let q: &[(&str, &str)] = if f.starts_with("hook.") { &[("enabled", "false")] } else { &[("clean", ""), ("smudge", ""), ("process", ""), ("required", "false")] };
        q.iter().map(move |(k, v)| (format!("{f}.{k}"), v.to_string()))
    }).collect())
}
fn con_ajustes(c: &mut Command, v: &[(String, String)]) {
    if v.is_empty() { return; }
    for (n, (k, x)) in v.iter().enumerate() { c.env(format!("GIT_CONFIG_KEY_{n}"), k).env(format!("GIT_CONFIG_VALUE_{n}"), x); }
    c.env("GIT_CONFIG_COUNT", v.len().to_string());
}
/// Para lo que la app hace sola en un repositorio, aunque escriba en él: ni filtros, ni hooks, ni programas suyos.
pub fn sin_programas(c: &mut Command, dir: &Path) -> Result<(), String> {
    let mut v = programas_fuera(dir).ok_or("No se pudo leer la configuración de git")?;
    v.push(("core.hooksPath".into(), sin_hooks()));
    con_ajustes(c, &v);
    Ok(())
}
pub fn repo_de_red(dir: &Path) -> bool { cfg!(windows) && git_de_red(dir) }
pub fn git_crudo(dir: &Path, args: &[&str]) -> Option<std::process::Output> {
    let mut c = orden_git(dir);
    // Al comparar con los archivos, git los pasaría por esos filtros, y al refrescar el índice llamaría a sus hooks.
    if args.iter().any(|a| matches!(*a, "status" | "diff" | "blame")) { con_ajustes(&mut c, &programas_fuera(dir)?); }
    c.args(args).output().ok()
}
pub fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let o = git_crudo(dir, args)?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// Texto con códigos de color ANSI → líneas con tonos.
fn colorear(t: &str) -> Vec<Linea> {
    let (mut v, mut l, mut color, mut est) = (vec![], Linea::default(), 255u8, 0u8);
    let mut it = t.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\n' => { v.push(std::mem::take(&mut l)); if (color, est) != (255, 0) { l.tonos.push((0, color, est)); } }
            '\r' => {}
            '\x1b' => {
                if it.peek() != Some(&'[') { continue; }
                it.next();
                let mut s = String::new();
                for k in it.by_ref() { if k.is_ascii_alphabetic() { if k != 'm' { s = "x".into(); } break; } s.push(k); }
                if s == "x" { continue; }
                let n: Vec<u8> = s.split(';').map(|x| x.parse().unwrap_or(0)).collect();
                let mut i = 0;
                while i < n.len() {
                    match n[i] {
                        0 => (color, est) = (255, 0),
                        1 => est |= 1, 3 => est |= 2, 22 => est &= !1, 23 => est &= !2,
                        x @ 30..=37 => color = x - 30, x @ 90..=97 => color = x - 82, 39 => color = 255,
                        38 => { if n.get(i + 1) == Some(&5) { color = n.get(i + 2).copied().filter(|c| *c < 16).unwrap_or(255); i += 2; } else { color = 255; i += 4; } }
                        _ => {}
                    }
                    i += 1;
                }
                l.tonos.push((l.txt.len() as u32, color, est));
            }
            c => l.txt.push(c),
        }
    }
    if !l.txt.is_empty() { v.push(l); }
    v
}

/// Colores de un texto según el nombre del archivo. `bat` lo hace; con «ansi» salen del tema de Terminaluchi.
pub fn colorear_codigo(t: &str, nombre: &str) -> Option<Vec<Linea>> {
    use std::io::{Read, Write};
    use std::process::Stdio;
    if t.is_empty() || t.contains('\x1b') { return None; }
    let mut h = crate::sistema::orden("bat").args(["--color=always", "--style=plain", "--paging=never", "--wrap=never", "--tabs=0", "--theme=ansi", "--no-config", "--file-name"]).arg(nombre).arg("-").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut e = h.stdin.take()?;
    let mut o = vec![];
    // Se escribe en otro hilo: con archivos largos, esperar a terminar bloquearía a los dos.
    std::thread::scope(|s| { s.spawn(move || { let _ = e.write_all(t.as_bytes()); }); let _ = h.stdout.take().map(|mut x| x.read_to_end(&mut o)); });
    if !h.wait().ok()?.success() { return None; }
    Some(colorear(&String::from_utf8_lossy(&o)))
}
/// Documentos, audio, video y comprimidos: aquí no se pueden mostrar, así que los abre su aplicación.
/// Es una lista cerrada a propósito: nada que se pueda ejecutar (.desktop, .sh, .AppImage…) se abre solo.
pub fn es_externo(p: &Path) -> bool {
    matches!(ext(p).as_str(), "pdf" | "djvu" | "epub" | "doc" | "docx" | "docm" | "dot" | "dotx" | "odt" | "ott" | "rtf" | "xls" | "xlsx" | "xlsm" | "xlsb" | "ods" | "ots" | "ppt" | "pptx" | "pptm" | "pps" | "ppsx" | "odp" | "odg"
        | "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "mp3" | "wav" | "ogg" | "opus" | "flac" | "m4a" | "aac" | "zip" | "tar" | "gz" | "tgz" | "xz" | "bz2" | "zst" | "7z" | "rar")
}
#[cfg(test)]
mod pruebas_abrir {
    use super::*;
    #[test]
    fn externos() {
        for s in ["/a/b.pdf", "/a/B.PDF", "/a/c.docx", "/a/d.xls", "/a/e.tar.gz"] { assert!(es_externo(Path::new(s)), "{s}"); }
        for s in ["/a/b.png", "/a/b.svg", "/a/b.rs", "/a/b.csv", "/a/pdf", "/a/x.desktop", "/a/x.sh", "/a/x.AppImage"] { assert!(!es_externo(Path::new(s)), "{s}"); }
    }
    #[test]
    fn imagenes_de_un_svg() {
        for h in ["foto.png", "img/a.png", "../a.png"] { assert!(enlace_junto(h), "{h}"); }
        for h in ["//h/x.png", r"\\h\x.png", "/a.png", "C:/a.png", "file://h/x.png"] { assert!(!enlace_junto(h), "{h}"); }
    }
    #[test]
    fn git_de_red_no_se_mira() {
        let d = std::env::temp_dir().join(format!("tlu-red-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("a/b")).unwrap();
        std::fs::create_dir_all(d.join("r/.git/objects/info")).unwrap();
        for m in [r"\\h\x", "//h/x", r"\/h/x", r"\\?\UNC\h\x", r"\??\UNC\h\x"] {
            std::fs::write(d.join("a/.git"), format!("gitdir: {m}\n")).unwrap();
            assert!(git_de_red(&d.join("a/b")), "{m}");
        }
        std::fs::write(d.join("r/.git/HEAD"), "ref: refs/heads/main\n").unwrap();
        for m in ["gitdir:../r/.git\n", "gitdir: ../r/.git\0//h\n", "gitdir: \u{a0}//h/x\n", "otra cosa", "gitdir: ../no-existe\n"] { std::fs::write(d.join("a/.git"), m).unwrap(); assert!(git_de_red(&d.join("a")), "{m:?}"); }
        std::fs::write(d.join("a/.git"), "gitdir: ../r/.git\n").unwrap();
        let c = |t: &str| std::fs::write(d.join("r/.git/config"), t).unwrap();
        c("[remote \"o\"]\n\turl = //nas/repo\n\turl = https://x/y\n");
        assert!(!git_de_red(&d.join("a/b")) && !git_de_red(&d.join("r")));
        c("[include]\n\tpath = \"//h/x\"\n");
        assert!(git_de_red(&d.join("a/b")) && git_de_red(&d.join("r")));
        c("");
        for t in ["[IncludeIf \"gitdir:x\"]\npath = y", "[core]\nworktree = /\"/\"h/x", "[a \"b=c\"] worktree = //h/x", "[core]\nworktree = \\\n//h/x", "[core]\nworktree = \"\\\\\\\\h\\\\x\""] { c(t); assert!(git_de_red(&d.join("r")), "{t}"); }
        for t in ["[core]\nexcludesfile = %(prefix)///h/x", "[core]\nexcludesfile = :(optional)//h/x", "[core]\nattributesfile = x//h"] { c(t); assert!(git_de_red(&d.join("r")), "{t}"); }
        c("[core]\n\tbare = false\n\tworktree = ../../otra\n\thookspath = C:\\\\Users\\\\x\n[branch \"main\"]\n\tmerge = refs/heads/main\n");
        assert!(!git_de_red(&d.join("r")));
        std::fs::create_dir_all(d.join("s/x")).unwrap();
        for f in ["HEAD", "commondir"] { assert!(!git_de_red(&d.join("s/x"))); std::fs::write(d.join("s").join(f), "//h/x\n").unwrap(); }
        assert!(git_de_red(&d.join("s/x")));
        #[cfg(unix)]
        for f in ["HEAD", "config", "objects"] {
            let g = d.join(format!("e-{f}/.git"));
            std::fs::create_dir_all(&g).unwrap();
            assert!(!git_de_red(g.parent().unwrap()));
            std::os::unix::fs::symlink("//h/x", g.join(f)).unwrap();
            assert!(git_de_red(g.parent().unwrap()), "{f}");
        }
        // Un .git que no sirve no tapa al de más arriba.
        std::fs::create_dir_all(d.join("a/b/.git")).unwrap();
        std::fs::write(d.join("a/.git"), "gitdir: //h/x\n").unwrap();
        assert!(git_de_red(&d.join("a/b")));
        std::fs::write(d.join("r/.git/objects/info/alternates"), "//h/x\n").unwrap();
        assert!(git_de_red(&d.join("r")));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn git_ajeno_no_ejecuta() {
        let d = std::env::temp_dir().join(format!("tlu-git-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let g = |a: &[&str]| assert!(crate::sistema::orden("git").arg("-C").arg(&d).args(["-c", "user.name=x", "-c", "user.email=x@x"]).args(a).output().unwrap().status.success(), "{a:?}");
        let marca = d.join("ejecutado");
        g(&["init", "-q"]);
        std::fs::write(d.join("a.txt"), "uno\n").unwrap();
        g(&["add", "a.txt"]);
        g(&["commit", "-qm", "a"]);
        std::fs::write(d.join(".gitattributes"), "*.txt filter=x=y.z\n").unwrap();
        for k in ["clean", "process"] { g(&["config", &format!("filter.x=y.z.{k}"), &format!("touch '{}'; cat", marca.display())]); }
        g(&["config", "filter.x=y.z.required", "true"]);
        std::fs::write(d.join("a.txt"), "dos\n").unwrap();
        // Así, a secas, git sí lo ejecuta…
        let _ = crate::sistema::orden("git").arg("-C").arg(&d).args(["diff", "HEAD"]).output();
        assert!(marca.exists(), "la prueba no prueba nada");
        std::fs::remove_file(&marca).unwrap();
        // …y desde aquí no, pero los cambios se ven igual.
        let r = leer_repo(&d).unwrap();
        assert_eq!((r.mas, r.menos), (1, 1));
        leer_git(&d.join("a.txt"));
        parche::leer(&d, CAMBIOS);
        assert!(!marca.exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn clic_sin_texto() {
        // Un PDF o un binario no tiene filas: hacer clic encima cerraba la ventana.
        let mut v = Vista::nueva("/a/b.bin".into(), None, false);
        v.cont = Contenido::Nada("binario".into());
        v.celda = (8, 17);
        v.zona = (0, 0, 400, 300);
        for (x, y) in [(5.0, 5.0), (200.0, 290.0), (-10.0, -10.0)] { v.pulsar(x, y, 1, false); v.arrastrar(x, y, 1.0, 1.0); }
        assert!(v.seleccion().is_none());
    }
}
/// Lee un archivo de texto. Si se puede guardar sin perder nada, viene con lo necesario para editarlo.
pub fn leer_texto(p: &Path) -> (Contenido, Option<Base>) {
    let fecha = std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let b = match std::fs::read(p) { Ok(b) => b, Err(e) => return (Contenido::Nada(format!("No se pudo abrir: {e}")), None) };
    if b[..b.len().min(8192)].contains(&0) { return (Contenido::Nada("Es un archivo binario: no tiene texto que mostrar".into()), None); }
    let chico = b.len() < 1_500_000;
    let bien = chico && std::str::from_utf8(&b).is_ok();
    let t = String::from_utf8_lossy(&b[..b.len().min(8_000_000)]);
    // Solo se tratan como finales de Windows si todos lo son; si están mezclados, se dejan tal cual.
    let crlf = t.contains("\r\n") && t.matches('\n').count() == t.matches("\r\n").count();
    let t = if crlf { t.replace("\r\n", "\n").into() } else { t };
    let mut v: Vec<Linea> = t.split('\n').map(|l| Linea { txt: l.into(), tonos: vec![] }).collect();
    if chico { if let Some(c) = colorear_codigo(&t, &p.to_string_lossy()) { for (l, x) in v.iter_mut().zip(c) { if l.txt == x.txt { l.tonos = x.tonos; } } } }
    (Contenido::Texto(v), bien.then_some(Base { crlf, fecha }))
}
pub fn leer(p: &Path, codigo: bool) -> Contenido {
    let e = ext(p);
    match e.as_str() {
        "svg" if !codigo => {
            let Ok(b) = std::fs::read(p) else { return Contenido::Nada("No se pudo abrir el SVG".into()) };
            let o = resvg::usvg::Options { resources_dir: p.parent().map(|d| d.into()), ..Default::default() };
            // Las fuentes del sistema solo se cargan si el dibujo trae texto.
            let fuentes = resvg::usvg::FontdbResolver::new(|| {
                let mut db = resvg::usvg::fontdb::Database::new();
                db.load_system_fonts();
                #[cfg(unix)]
                {
                // Linux no trae Times ni Arial: se usan las que el sistema tenga para cada estilo.
                let de = |g: &str| std::process::Command::new("fc-match").args(["-f", "%{family[0]}", g]).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).filter(|f| !f.is_empty());
                if let Some(f) = de("serif") { db.set_serif_family(f); }
                if let Some(f) = de("sans-serif") { db.set_sans_serif_family(f); }
                if let Some(f) = de("monospace") { db.set_monospace_family(f); }
                }
                db
            });
            // En Windows, una imagen enlazada con ruta de red mandaría tus credenciales: solo las que van junto al dibujo.
            let de_fabrica = resvg::usvg::ImageHrefResolver::default_string_resolver();
            let imagenes = resvg::usvg::ImageHrefResolver {
                resolve_data: resvg::usvg::ImageHrefResolver::default_data_resolver(),
                resolve_string: Box::new(move |h, o, r| if cfg!(windows) && !enlace_junto(h) { None } else { de_fabrica(h, o, r) }),
            };
            let res = resvg::usvg::Resolvers { font: &fuentes, image_href: imagenes };
            match resvg::usvg::Tree::from_data(&b, &o, &res) { Ok(t) => Contenido::Imagen(Imagen::Svg(Box::new(crate::dibujo::Dibujo::nuevo(t, b.len())))), Err(e) => Contenido::Nada(format!("El SVG tiene un error: {e}")) }
        }
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "ico" => {
            match image::ImageReader::open(p).and_then(|r| r.with_guessed_format()).map_err(|e| e.to_string()).and_then(|r| r.decode().map_err(|e| e.to_string())) {
                Ok(i) => Contenido::Imagen(Imagen::Mapa(if i.width().max(i.height()) > 6000 { i.thumbnail(6000, 6000).into_rgba8() } else { i.into_rgba8() })),
                Err(e) => Contenido::Nada(format!("No se pudo leer la imagen: {e}")),
            }
        }
        _ => leer_texto(p).0,
    }
}
/// Nombre especial de la vista con todo lo que aún no está en un commit.
pub const CAMBIOS: &str = "cambios";
/// Resumen del repositorio para la barra de abajo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Repo { pub rama: String, pub mas: u32, pub menos: u32, pub nuevos: u32, pub subir: u32, pub bajar: u32 }
/// Cuántos commits faltan por subir y por bajar, según la primera línea de `git status -b`.
pub fn adelanto(c: &str) -> (u32, u32) {
    let t = c.split_once(" [").map_or("", |x| x.1);
    let num = |k: &str| t.split(k).nth(1).and_then(|x| x.trim_start().split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()).unwrap_or(0);
    (num("ahead"), num("behind"))
}
pub fn leer_repo(dir: &Path) -> Option<Repo> {
    let s = git(dir, &["--no-optional-locks", "status", "--porcelain=v1", "-b", "--ignore-submodules=dirty"])?;
    let c = s.lines().next()?.strip_prefix("## ")?;
    let rama = c.strip_prefix("No commits yet on ").unwrap_or(c).split("...").next()?.to_string();
    let (subir, bajar) = adelanto(c);
    let mut r = Repo { subir, bajar, nuevos: s.lines().filter(|l| l.starts_with("??")).count() as u32, rama: if rama.starts_with("HEAD ") { "sin rama".into() } else { rama }, ..Default::default() };
    // « 3 files changed, 12 insertions(+), 4 deletions(-)»
    let d = git(dir, &["--no-optional-locks", "diff", "--no-ext-diff", "--no-textconv", "--ignore-submodules=dirty", "--shortstat", "HEAD", "--"]).unwrap_or_default();
    for p in d.split(',') { let n = p.trim().split(' ').next().and_then(|x| x.parse().ok()).unwrap_or(0); if p.contains("insertion") { r.mas = n } else if p.contains("deletion") { r.menos = n } }
    Some(r)
}
fn leer_git(p: &Path) -> Option<Git> {
    let (dir, f) = (p.parent()?, p.file_name()?.to_str()?);
    let h = git(dir, &["log", "-n", "80", "--no-show-signature", "--format=%H%x1f%an%x1f%at%x1f%s", "--", f])?;
    let historial: Vec<Commit> = h.lines().filter_map(|l| { let mut x = l.split('\x1f'); Some(Commit { sha: x.next()?.into(), autor: x.next()?.into(), t: x.next()?.parse::<u64>().ok()? * 1000, msg: x.next()?.into() }) }).collect();
    let mut r = Git { historial, ..Default::default() };
    if r.historial.is_empty() || !matches!(std::fs::metadata(p), Ok(m) if m.len() < 1_500_000) || matches!(ext(p).as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "ico" | "pdf") { return Some(r); }
    let b = git(dir, &["blame", "--no-textconv", "--porcelain", "--", f]).unwrap_or_default();
    let mut idx = std::collections::HashMap::new();
    let (mut act, mut cab) = (0u32, true);
    for l in b.lines() {
        if l.starts_with('\t') { r.lineas.push(act); cab = true; continue; }
        if cab {
            cab = false;
            let sha = l.split(' ').next().unwrap_or("");
            act = *idx.entry(sha.to_string()).or_insert_with(|| { r.autores.push(Commit { sha: sha.into(), ..Default::default() }); r.autores.len() as u32 - 1 });
        } else if let Some((k, v)) = l.split_once(' ') {
            let c = &mut r.autores[act as usize];
            match k { "author" => c.autor = v.into(), "author-time" => c.t = v.parse::<u64>().unwrap_or(0) * 1000, "summary" => c.msg = v.into(), _ => {} }
        }
    }
    for c in &mut r.autores { if c.sha.bytes().all(|b| b == b'0') { c.autor = "Sin confirmar".into(); c.msg = "todavía no está en ningún commit".into(); c.sha.clear(); } }
    Some(r)
}

impl Vista {
    pub fn nueva(ruta: PathBuf, commit: Option<String>, previa: bool) -> Vista {
        Vista { ruta, commit, previa, cont: Contenido::Cargando, git: Git::default(), peso: 0, turno: 0, ver_autores: false, ver_hist: false, codigo: false, lector: Default::default(), desliza: 0.0, hist_desliza: 0, linea: None, sel: None, filas: vec![], cols: 0, ult: 80, pad: 0, ed: None, seguir: false, git_viejo: false, marcas: vec![], en_disco: vec![], carril: Carril::default(), apunta: None, destino: None, asoma: false, zona: (0, 0, 0, 0), margen: 0, celda: (8, 17), zoom: 0.0, centro: (0.0, 0.0), fondo: 0, escala: 1.0, cache: None }
    }
    pub fn nombre(&self) -> String {
        let n = self.ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match &self.commit { Some(c) if c.starts_with(CAMBIOS) => format!("Cambios · {}", self.ruta.parent().and_then(|p| p.file_name()).map(|x| x.to_string_lossy()).unwrap_or_default()), Some(c) => format!("{} · {n}", &c[..c.len().min(7)]), None => n }
    }
    /// Lee en segundo plano la primera vez que se ve.
    pub fn recargar(&mut self) { self.turno = 0; }
    pub fn pedir(&mut self, id: u32, prox: &Proxy) {
        if self.turno != 0 { return; }
        let n = TURNO.fetch_add(1, Relaxed);
        self.turno = n;
        let solo = self.asoma;
        let (p, c, cod, prox, con_git) = (self.ruta.clone(), self.commit.clone(), self.codigo, prox.clone(), self.git.historial.is_empty() || std::mem::take(&mut self.git_viejo));
        let _ = std::thread::Builder::new().name("visor".into()).spawn(move || {
            let peso = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            let especial = matches!(ext(&p).as_str(), "svg" | "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "ico");
            let (x, base) = match &c { Some(c) => (parche::leer(p.parent().unwrap_or(&p), c), None), None if especial && !(cod && ext(&p) == "svg") => (leer(&p, cod), None), None => leer_texto(&p) };
            // El commit se enseña enseguida y los colores del código llegan justo después.
            let q = if let Contenido::Parche(q, l) = &x { Some((q.metas.clone(), q.archs.clone(), q.plegados.clone(), l.iter().map(|l| l.txt.clone()).collect::<Vec<_>>())) } else { None };
            let _ = prox.send_event(Aviso::Vista(id, n, Box::new(Parte::Contenido(x, peso, base))));
            if let Some((m, a, f, l)) = q { parche::colores(&m, &a, &f, &l, &p, solo, |c| prox.send_event(Aviso::Vista(id, n, Box::new(Parte::Colores(c)))).is_ok()); }
            if c.is_none() && con_git && !especial { let _ = prox.send_event(Aviso::Vista(id, n, Box::new(Parte::Marcas(leer_marcas(&p))))); }
            if c.is_none() && con_git { if let Some(g) = leer_git(&p) { let _ = prox.send_event(Aviso::Vista(id, n, Box::new(Parte::Git(g)))); } }
        });
    }
    pub fn recibir(&mut self, turno: u32, p: Parte, id: u32, prox: &Proxy) {
        match p {
            Parte::Foto(p, w, h, f) => self.lector.poner_foto(p, w, h, f),
            Parte::Tinta => self.tinta(id, prox),
            Parte::Tonos(n, v) => self.tenida(n, v, id, prox),
            _ if turno != self.turno => {}
            Parte::Contenido(Contenido::Texto(v), n, b) => { self.peso = n; self.recibir_texto(v, b); }
            Parte::Contenido(c, n, _) => { if self.sucio() { return; } self.ed = None;
                let antes = std::mem::replace(&mut self.cont, c);
                // Si el archivo cambió, siguen los colores que ya le habías puesto.
                if let (Contenido::Imagen(Imagen::Svg(a)), Contenido::Imagen(Imagen::Svg(d))) = (antes, &mut self.cont) { d.lado = a.lado; d.cambios = a.cambios; d.cambios.retain(|c| d.colores.contains(&c.0)); d.rehacer(); }
                 self.peso = n; self.cols = 0; self.cache = None; if self.asoma { self.enfocar_archivo(); } }
            Parte::Colores(v) => if let Contenido::Parche(_, l) = &mut self.cont { for (i, x) in v { if l.get(i).is_some_and(|q| q.txt == x.txt) { l[i].tonos = x.tonos; } } },
            Parte::Marcas(m) => { if !self.sucio() { self.marcas = m.clone(); } self.en_disco = m; }
            // Con cambios sin guardar, los autores ya no casarían con las líneas.
            Parte::Git(mut g) => { if self.sucio() { g.lineas = std::mem::take(&mut self.git.lineas); g.autores = std::mem::take(&mut self.git.autores); } self.git = g; }
        }
    }
    /// Una imagen entera a la vista: arrastrarla la saca de la ventana. Ampliada, se mueve.
    pub fn se_lleva(&self) -> bool { self.es_imagen() && self.zoom == 0.0 && self.commit.is_none() }
    /// ¿Se ve entera, sin acercarla?
    pub fn entera(&self) -> bool { self.zoom == 0.0 }
    pub fn escala(&self) -> f32 { self.escala }
    pub fn poner_imagen(&mut self, im: image::RgbaImage) { self.peso = std::fs::metadata(&self.ruta).map_or(0, |m| m.len()); self.cont = Contenido::Imagen(Imagen::Mapa(im)); self.cache = None; }
    pub fn olvidar_dibujado(&mut self) { self.cache = None; }
    /// ¿Se está viendo sobre fondo oscuro?
    pub fn oscuro(&self) -> bool { self.fondo == 2 }
    pub fn es_imagen(&self) -> bool { matches!(self.cont, Contenido::Imagen(_)) }
    pub fn lineas(&self) -> &[Linea] { if let Contenido::Texto(t) | Contenido::Parche(_, t) = &self.cont { t } else { &[] } }

    pub fn al_dia(&mut self) { if self.cols == 0 { self.envolver(self.ult); } }
    pub fn envolver(&mut self, cols: usize) {
        if self.cols == cols { return; }
        // Al cambiar el ancho se conserva la línea que estaba arriba.
        let arriba = self.filas.get(self.desliza as usize).map(|f| f.0);
        self.cols = cols;
        self.ult = cols;
        let mut v = vec![];
        for (i, l) in self.lineas().iter().enumerate() {
            if let Contenido::Parche(p, _) = &self.cont { if p.oculta(i) { continue; } if matches!(p.metas[i].tipo, parche::Tipo::Indice | parche::Tipo::Trozo) { v.push((i as u32, 0)); continue; } }
            v.push((i as u32, 0));
            let mut col = 0;
            for (b, c) in l.txt.char_indices() {
                let a = ancho(c, col);
                if col + a > cols { v.push((i as u32, b as u32)); col = 0; }
                col += a;
            }
        }
        self.filas = v;
        if let Some(a) = arriba { self.desliza = self.filas.partition_point(|f| f.0 < a) as f32; }
    }
    pub fn caben(&self) -> usize { (self.zona.3 / self.celda.1.max(1)).max(1) as usize }
    pub fn girar(&mut self, lineas: f32, x: f32, y: f32) {
        if self.es_imagen() { self.acercar(1.12f32.powf(lineas / 1.5), Some((x, y))); return; }
        if self.ver_hist && x > self.orilla() as f32 { self.hist_desliza = (self.hist_desliza as f32 - lineas).clamp(0.0, self.git.historial.len().saturating_sub(4) as f32) as usize; return; }
        if self.leyendo() { self.lector.bajar(-lineas * self.celda.1 as f32); return; }
        self.bajar(-lineas);
    }
    pub fn bajar(&mut self, n: f32) { self.desliza = (self.desliza + n).clamp(0.0, (self.filas.len() as f32 - self.caben() as f32 + 3.0).max(0.0)); }
    /// Acerca o aleja dejando quieto el punto bajo el ratón.
    fn acercar(&mut self, f: f32, en: Option<(f32, f32)>) {
        let z0 = self.escala;
        let z1 = (z0 * f).clamp(0.02, 64.0);
        let (cx, cy) = (self.zona.0 as f32 + self.zona.2 as f32 / 2.0, self.zona.1 as f32 + self.zona.3 as f32 / 2.0);
        let (x, y) = en.unwrap_or((cx, cy));
        let k = z1 / z0;
        self.centro = ((x - cx) - (x - cx - self.centro.0) * k, (y - cy) - (y - cy - self.centro.1) * k);
        self.zoom = z1;
        self.escala = z1;
    }
    /// Línea y byte bajo un punto de la pantalla.
    fn punto(&self, x: f32, y: f32) -> Option<(usize, usize)> {
        let (cw, ch) = self.celda;
        let f = (self.desliza as i32 + ((y - self.zona.1 as f32) / ch as f32).floor() as i32).min(self.filas.len() as i32 - 1).max(0); // sin filas (un binario), `get` da None
        let &(l, ini) = self.filas.get(f as usize)?;
        let cuerpo = matches!(&self.cont, Contenido::Parche(p, _) if p.metas[l as usize].tipo == parche::Tipo::Cuerpo);
        let q = (x - (self.zona.0 + if cuerpo { self.pad } else { self.margen }) as f32) / cw as f32;
        let t = &self.lineas().get(l as usize)?.txt;
        let fin = self.filas.get(f as usize + 1).filter(|n| n.0 == l).map(|n| n.1 as usize).unwrap_or(t.len());
        let mut col = 0;
        for (b, c) in t[ini as usize..fin].char_indices() {
            let a = ancho(c, col);
            if q < col as f32 + a as f32 / 2.0 { return Some((l as usize, ini as usize + b)); }
            col += a;
        }
        Some((l as usize, fin))
    }
    /// Como `punto`, pero solo si hay una letra justo ahí.
    pub fn letra_en(&self, x: f32, y: f32) -> Option<(usize, usize)> {
        let medio = self.celda.0 as f32 / 2.0;
        if y >= self.zona.1 as f32 + (self.filas.len() as f32 - self.desliza.floor()) * self.celda.1 as f32 { return None; }
        // Los dos bordes de la letra: si dan lo mismo, ahí no hay nada escrito.
        let (a, b) = (self.punto(x - medio, y)?, self.punto(x + medio, y)?);
        (a.0 == b.0 && a.1 < b.1).then_some(a)
    }
    pub fn pulsar(&mut self, x: f32, y: f32, k: u32, extiende: bool) {
        if self.leyendo() { return self.lector.pulsar(x, y, k, extiende); }
        self.al_dia();
        if self.es_imagen() { if k == 2 { self.zoom = 0.0; self.centro = (0.0, 0.0); } return; }
        let Some(p) = self.punto(x, y) else { return };
        self.linea = Some(p.0);
        let t = &self.lineas()[p.0].txt;
        self.sel = Some(match k {
            2 => {
                let es = |c: char| c.is_alphanumeric() || c == '_';
                let a = t[..p.1].char_indices().rev().take_while(|c| es(c.1)).last().map(|c| c.0).unwrap_or(p.1);
                let b = t[p.1..].find(|c| !es(c)).map(|i| p.1 + i).unwrap_or(t.len());
                ((p.0, a), (p.0, b))
            }
            3 => ((p.0, 0), (p.0, t.len())),
            _ if extiende => (self.sel.map(|s| s.0).unwrap_or(p), p),
            _ => (p, p),
        });
    }
    pub fn arrastrar(&mut self, x: f32, y: f32, dx: f32, dy: f32) {
        if self.es_imagen() { self.centro.0 += dx; self.centro.1 += dy; self.zoom = self.escala; return; }
        if self.leyendo() { return self.lector.arrastrar(x, y, self.zona); }
        self.al_dia();
        if y < self.zona.1 as f32 { self.bajar(-1.0); } else if y > (self.zona.1 + self.zona.3) as f32 { self.bajar(1.0); }
        if let (Some(p), Some(s)) = (self.punto(x, y), &mut self.sel) { s.1 = p; self.linea = Some(p.0); }
    }
    pub fn seleccion(&self) -> Option<String> {
        if self.leyendo() { return self.lector.seleccion(); }
        let (a, b) = self.sel?;
        let (a, b) = if a <= b { (a, b) } else { (b, a) };
        if a == b { return None; }
        let t = self.lineas();
        if a.0 == b.0 { return Some(t[a.0].txt[a.1..b.1].into()); }
        let mut s = t[a.0].txt[a.1..].to_string();
        for l in &t[a.0 + 1..b.0] { s.push('\n'); s += &l.txt; }
        s.push('\n');
        Some(s + &t[b.0].txt[..b.1])
    }
    /// Siguiente línea con ese texto. Devuelve si hay alguna.
    pub fn buscar(&mut self, q: &str, atras: bool, nuevo: bool) -> bool {
        if self.leyendo() { return self.lector.buscar(q, atras, nuevo, self.zona.3); }
        let q = q.to_lowercase();
        let n = self.lineas().len();
        if q.is_empty() || n == 0 { return q.is_empty(); }
        let ini = self.linea.unwrap_or(0);
        for i in (if nuevo { 0 } else { 1 })..=n {
            let l = if atras && !nuevo { (ini + n * 2 - i) % n } else { (ini + i) % n };
            let t = self.lineas()[l].txt.clone();
            if let Some(b) = t.to_lowercase().find(&q).filter(|b| t.is_char_boundary(*b) && t.is_char_boundary((b + q.len()).min(t.len()))) {
                self.linea = Some(l);
                self.sel = Some(((l, b), (l, (b + q.len()).min(t.len()))));
                self.al_dia();
                let f = self.filas.partition_point(|f| f.0 < l as u32) as f32;
                if f < self.desliza || f > self.desliza + self.caben() as f32 - 2.0 { self.desliza = 0.0; self.bajar(f - self.caben() as f32 / 3.0); }
                return true;
            }
        }
        false
    }
    /// Teclas de moverse por el archivo. Devuelve si la usó.
    pub fn tecla(&mut self, k: &winit::keyboard::Key, ctrl: bool) -> bool {
        use winit::keyboard::{Key, NamedKey::*};
        if self.es_imagen() {
            match k {
                Key::Character(c) if c == "+" || c == "=" => self.acercar(1.25, None),
                Key::Character(c) if c == "-" => self.acercar(0.8, None),
                Key::Character(c) if c == "0" => { self.zoom = 0.0; self.centro = (0.0, 0.0); }
                _ => return false,
            }
            return true;
        }
        if self.leyendo() {
            let (fila, pag) = (self.celda.1 as f32 * 3.0, self.zona.3 as f32 * 0.88);
            match k {
                Key::Character(c) if ctrl && c.eq_ignore_ascii_case("a") => self.lector.todo(),
                Key::Named(ArrowDown) => self.lector.bajar(fila),
                Key::Named(ArrowUp) => self.lector.bajar(-fila),
                Key::Named(PageDown | Space) => self.lector.bajar(pag),
                Key::Named(PageUp) => self.lector.bajar(-pag),
                Key::Named(Home) => self.lector.bajar(-1e9),
                Key::Named(End) => self.lector.bajar(1e9),
                _ => return false,
            }
            return true;
        }
        let pag = self.caben() as f32 - 2.0;
        match k {
            Key::Named(ArrowDown) => self.bajar(if ctrl { 10.0 } else { 1.0 }),
            Key::Named(ArrowUp) => self.bajar(if ctrl { -10.0 } else { -1.0 }),
            Key::Named(PageDown | Space) => self.bajar(pag),
            Key::Named(PageUp) => self.bajar(-pag),
            Key::Named(Home) => self.desliza = 0.0,
            Key::Named(End) => self.bajar(1e9),
            _ => return false,
        }
        true
    }
    pub fn boton(&mut self, b: &Boton) {
        match b {
            Boton::Autores => self.ver_autores = !self.ver_autores,
            Boton::Historial => { self.ver_hist = !self.ver_hist; self.hist_desliza = 0; }
            Boton::Codigo => { self.codigo = !self.codigo; self.turno = 0; self.cont = Contenido::Cargando; self.sel = None; self.linea = None; self.desliza = 0.0; }
            Boton::Leer(si) => self.poner_lectura(*si),
            Boton::Fondo => self.fondo = (self.fondo + 1) % 3,
            Boton::Zoom(0) => { self.zoom = 0.0; self.centro = (0.0, 0.0); }
            Boton::Zoom(2) => { let e = self.escala; self.acercar(1.0 / e, None); }
            Boton::Zoom(d) => self.acercar(if *d > 0 { 1.25 } else { 0.8 }, None),
            Boton::Descartar => self.descartar(),
            Boton::Guardar => { self.guardar(); }
            Boton::Plegar(i) => self.plegar(*i),
            Boton::IrArchivo(i) => self.ir_archivo(*i),
            _ => {}
        }
    }
}

fn peso(n: u64) -> String { match n { 0..=1023 => format!("{n} B"), 1024..=1_048_575 => format!("{} KB", n / 1024), _ => format!("{:.1} MB", n as f64 / 1_048_576.0).replace('.', ",") } }
pub fn cuando(t: u64) -> String {
    let d = crate::terminal::ahora_ms().saturating_sub(t) / 86_400_000;
    let pl = |n: u64, a: &str, b: &str| format!("hace {n} {}", if n == 1 { a } else { b });
    match d { 0 => format!("hace {}", hace(t)), 1 => "ayer".into(), 2..=29 => pl(d, "día", "días"), 30..=364 => pl(d / 30, "mes", "meses"), _ => pl(d / 365, "año", "años") }
}

impl App {
    pub fn pintar_vista(&mut self, l: &mut Lienzo, g: &mut Grafico, id: u32, r: Rect) {
        let Some(mut v) = self.paneles.get_mut(&id).and_then(|p| p.vista.take()) else { return };
        self.dibujar_vista(l, g, id, r, &mut v);
        if let Some(p) = self.paneles.get_mut(&id) { p.vista = Some(v); }
    }
    fn dibujar_vista(&mut self, l: &mut Lienzo, g: &mut Grafico, id: u32, r: Rect, v: &mut Vista) {
        v.mirar_disco();
        v.pedir(id, &self.proxy);
        let t = g.t;
        let hc = g.p(33.0);
        let cy = (r.1 + hc / 2) as f32;
        l.rect(r.0, r.1 + hc - 1, r.2, 1, t.linea);
        // Botones de la derecha
        let q = g.p(25.0);
        let mut x = r.0 + r.2 - g.p(8.0);
        let by = r.1 + (hc - q) / 2;
        let svg = ext(&v.ruta) == "svg";
        let mut bot = |l: &mut Lienzo, g: &mut Grafico, i: Icono, act: bool, b: Boton| {
            x -= q;
            let s = match b { Boton::Editar => "Abrir en tu editor", Boton::Historial => "Historial", Boton::Autores => "Quién cambió cada línea", Boton::Leer(true) => "Vista de lectura", Boton::Leer(_) => "Texto sin formato", _ => "Código" };
            g.boton(l, i, (x, by, q, q), 14.0, act, Accion::Vista(id, b));
            g.rotula((x, by, q, q), s, "");
            x -= g.p(2.0);
        };
        if v.commit.is_none() {
            if v.ed.is_none() && matches!(v.cont, Contenido::Texto(_)) { bot(l, g, Icono::Nuevo, false, Boton::Editar); }
            if !v.git.historial.is_empty() { bot(l, g, Icono::Historial, v.ver_hist, Boton::Historial); }
            if !v.git.lineas.is_empty() && !v.es_imagen() && !v.leyendo() { bot(l, g, Icono::Persona, v.ver_autores, Boton::Autores); }
            if v.se_lee() { let si = v.leyendo(); bot(l, g, Icono::Codigo, !si, Boton::Leer(false)); bot(l, g, Icono::Ojo, si, Boton::Leer(true)); }
            if svg { bot(l, g, Icono::Codigo, v.codigo, Boton::Codigo); }
        }
        let mut texto = |l: &mut Lienzo, g: &mut Grafico, s: &str, b: Boton| {
            let a = g.ancho(s, 11.5) as i32 + g.p(14.0);
            x -= a;
            let en = g.zona((x, by, a, q), Accion::Vista(id, b));
            if en { l.redondo(x, by, a, q, 6.0 * g.s, t.sobre, 255); }
            g.txt(l, s, (x + g.p(7.0)) as f32, cy + 4.0 * g.s, 11.5, if en { t.texto } else { t.tenue });
        };
        if let Some(e) = &v.ed {
            if e.sucio() { texto(l, g, if e.conflicto { "Guardar igual" } else { "Guardar  Ctrl+S" }, Boton::Guardar); texto(l, g, if e.conflicto { "Usar el del disco" } else { "Descartar" }, Boton::Descartar); }
        }
        if v.es_imagen() {
            texto(l, g, "+", Boton::Zoom(1));
            texto(l, g, &format!("{} %", (v.escala * 100.0).round()), Boton::Zoom(2));
            texto(l, g, "−", Boton::Zoom(-1));
            texto(l, g, "Ajustar", Boton::Zoom(0));
            texto(l, g, ["Fondo: cuadros", "Fondo: claro", "Fondo: oscuro"][v.fondo as usize], Boton::Fondo);
        }
        // Nombre, y a su derecha el último commit que tocó el archivo.
        g.icono(l, if v.commit.is_some() { Icono::Historial } else { Icono::Archivo }, (r.0 + g.p(18.0)) as f32, cy, 13.0, t.tenue);
        let nx = (r.0 + g.p(31.0)) as f32;
        let sitio = x as f32 - nx - 12.0 * g.s;
        let nom = v.nombre();
        let an = g.ancho(&nom, 12.5).min(sitio);
        g.txt_max(l, &nom, nx, cy + 4.3 * g.s, 12.5, sitio, t.texto);
        let mut lx = nx + an + 14.0 * g.s;
        let pega = v.ed.as_ref().and_then(|e| e.error.clone().or(e.conflicto.then(|| "El archivo cambió en el disco mientras lo editabas".into())));
        if let Some(s) = pega { g.txt_max(l, &s, lx, cy + 4.0 * g.s, 11.5, x as f32 - lx - 12.0 * g.s, t.rojo); }
        else if v.sucio() { l.circulo(lx - 4.0 * g.s, cy, 3.5 * g.s, t.acento); }
        else if let Some(c) = v.git.historial.first().filter(|_| v.commit.is_none()) {
            let s = format!("{}, {} · {}", c.autor, cuando(c.t), c.msg);
            let max = x as f32 - lx - 12.0 * g.s;
            if max > 90.0 * g.s {
                let a = g.ancho(&s, 11.5).min(max);
                let en = g.zona((lx as i32 - g.p(5.0), by, a as i32 + g.p(10.0), q), Accion::Vista(id, Boton::Ver(c.sha.clone())));
                if en { l.redondo(lx as i32 - g.p(5.0), by, a as i32 + g.p(10.0), q, 6.0 * g.s, t.sobre, 255); }
                g.txt_max(l, &s, lx, cy + 4.0 * g.s, 11.5, max, if en { t.texto } else { t.tenue });
                lx += a;
            }
        }
        let _ = lx;
        let mut z = (r.0, r.1 + hc, r.2, r.3 - hc);
        if v.ver_hist && !v.git.historial.is_empty() {
            let w = g.p(270.0).min(z.2 / 2);
            z.2 -= w;
            self.lista_commits(l, g, id, (z.0 + z.2, z.1, w, z.3), v);
        }
        v.zona = z;
        let ant = l.recortar(z.0, z.1, z.2, z.3);
        match &v.cont {
            Contenido::Cargando => {}
            Contenido::Nada(s) => { g.txt(l, s, (z.0 + g.p(18.0)) as f32, (z.1 + g.p(30.0)) as f32, 13.0, t.tenue); }
            Contenido::Imagen(im) => {
                let mut z = z;
                if let (Imagen::Svg(d), false) = (im, v.asoma) {
                    let h = g.p(38.0);
                    z.3 -= h;
                    v.zona = z;
                    crate::dibujo::barra(l, g, id, (z.0, z.1 + z.3, z.2, h), d, crate::dibujo::escribiendo(&self.renombra, id), self.llevar.is_some());
                }
                dibujar_imagen(l, g, z, v);
            }
            Contenido::Texto(_) if v.leyendo() => self.pintar_lector(l, g, id, z, v),
            Contenido::Texto(_) => dibujar_texto(l, g, id, z, v, self.enfocada && self.foco() == id),
            Contenido::Parche(..) => parche::dibujar(l, g, id, z, v),
        }
        l.clip = ant;
    }
    fn lista_commits(&self, l: &mut Lienzo, g: &mut Grafico, id: u32, z: Rect, v: &Vista) {
        let t = g.t;
        l.barra(z.0, z.1, z.2, z.3, t.barra);
        l.rect(z.0, z.1, 1, z.3, t.linea);
        let ant = l.recortar(z.0, z.1, z.2, z.3);
        let hf = g.p(44.0);
        for (i, c) in v.git.historial.iter().skip(v.hist_desliza).take((z.3 / hf + 1) as usize).enumerate() {
            let q = (z.0 + g.p(5.0), z.1 + g.p(5.0) + i as i32 * hf, z.2 - g.p(10.0), hf);
            if g.zona(q, Accion::Vista(id, Boton::Ver(c.sha.clone()))) { l.redondo(q.0, q.1, q.2, q.3, 7.0 * g.s, t.sobre, 255); }
            let (tx, max) = ((q.0 + g.p(9.0)) as f32, (q.2 - g.p(18.0)) as f32);
            g.txt_max(l, &c.msg, tx, (q.1 + g.p(18.0)) as f32, 12.0, max, t.texto);
            g.txt_max(l, &format!("{} · {} · {}", c.autor, cuando(c.t), &c.sha[..7.min(c.sha.len())]), tx, (q.1 + g.p(34.0)) as f32, 11.0, max, t.tenue);
        }
        l.clip = ant;
    }
}

/// Letras de una fila, con su color y, si toca, un fondo por letra. Devuelve la columna en que acaba.
pub fn pintar_letras(l: &mut Lienzo, g: &mut Grafico, li: &Linea, (b0, fin): (usize, usize), x0: i32, y: i32, fondo: impl Fn(usize) -> Option<u32>) -> usize {
    let t = g.t;
    let (cw, ch, cb) = g.celda;
    let mut col = 0;
    let mut ti = li.tonos.partition_point(|q| q.0 as usize <= b0);
    let mut tono = if ti > 0 { li.tonos[ti - 1] } else { (0, 255, 0) };
    for (b, c) in li.txt[b0..fin].char_indices() {
        let b = b + b0;
        while ti < li.tonos.len() && li.tonos[ti].0 as usize <= b { tono = li.tonos[ti]; ti += 1; }
        let a = ancho(c, col) as i32;
        let x = x0 + col as i32 * cw;
        if let Some(f) = fondo(b) { l.rect(x, y, a * cw, ch, f); }
        if c != ' ' && c != '\t' && a > 0 {
            let color = if tono.1 == 255 { t.texto } else { t.base[tono.1 as usize & 15] };
            if !(c as u32 >= 0x2500 && crate::cajas::dibujar(l, c, x, y, a * cw, ch, color)) { g.fuentes.celda_glifo(l, MONO + tono.2, g.px, c, x, y + cb, a * cw, color); }
        }
        col += a as usize;
    }
    col
}
fn dibujar_texto(l: &mut Lienzo, g: &mut Grafico, id: u32, z: Rect, v: &mut Vista, foco: bool) {
    let t = g.t;
    let (cw, ch, cb) = g.celda;
    let dig = v.lineas().len().max(100).to_string().len() as i32;
    // La orilla derecha es de la barra y la miniatura.
    let entera = z;
    let lado = v.sitio_mapa(g, z);
    let z = (z.0, z.1, z.2 - lado, z.3);
    v.zona = z;
    let ga = if v.ver_autores { g.p(196.0) } else { 0 };
    let num = g.p(14.0) + dig * cw + g.p(16.0);
    v.margen = ga + num;
    v.celda = (cw, ch);
    v.envolver(((z.2 - v.margen - g.p(14.0)) / cw).max(8) as usize);
    if std::mem::take(&mut v.seguir) { if let Some((_, c)) = v.sel {
        let f = v.filas.partition_point(|f| (f.0 as usize, f.1 as usize) <= c).saturating_sub(1) as f32;
        let n = v.caben() as f32;
        if f < v.desliza { v.desliza = f; } else if f > v.desliza + n - 1.0 { v.desliza = f - n + 1.0; }
    } }
    if let Some((ln, b)) = v.destino.take_if(|_| !v.filas.is_empty()) {
        let p = v.acotar((ln, b));
        (v.linea, v.sel) = (Some(p.0), Some((p, p)));
        // Un poco arriba del centro, para ver lo que sigue.
        v.desliza = 0.0;
        v.bajar(v.filas.partition_point(|f| (f.0 as usize) < p.0) as f32 - v.caben() as f32 / 3.0);
    }
    v.bajar(0.0);
    let caret = v.sel.map(|s| s.1).filter(|_| v.ed.is_some());
    let fila_c = caret.map(|c| v.filas.partition_point(|f| (f.0 as usize, f.1 as usize) <= c).saturating_sub(1));
    let mut cursor = None;
    let sobre = dentro(z, g.raton.0, g.raton.1).then(|| v.filas.get(v.desliza as usize + ((g.raton.1 as i32 - z.1) / ch) as usize)).flatten().map(|f| f.0 as usize);
    let viva = sobre.or(v.linea);
    let sel = v.sel.map(|(a, b)| if a <= b { (a, b) } else { (b, a) });
    let sel_c = mezclar(t.fondo, t.acento, 92);
    let ini = v.desliza as usize;
    for (k, &(ln, b0)) in v.filas.iter().enumerate().skip(ini).take((z.3 / ch + 1) as usize) {
        let y = z.1 + (k - ini) as i32 * ch;
        if sobre.is_some() { g.tramos.push((y, y + ch)); }
        let ln = ln as usize;
        let li = &v.lineas()[ln];
        let sig = v.filas.get(k + 1).filter(|n| n.0 as usize == ln).map(|n| n.1 as usize);
        let fin = sig.unwrap_or(li.txt.len());
        if Some(ln) == v.linea { l.rect_a(z.0 + ga, y, z.2 - ga, ch, t.texto, 12); }
        let quien = v.git.lineas.get(ln).and_then(|i| v.git.autores.get(*i as usize).map(|c| (*i, c)));
        if ga > 0 && b0 == 0 {
            // Columna de autores: se escribe una vez por cada grupo de líneas del mismo commit.
            if let Some((i, c)) = quien {
                let tono = [0x4cb4ffu32, 0x5fd07a, 0xf0c052, 0xff9d5c, 0xb58af9, 0xf08fc0][i as usize % 6];
                l.rect(z.0 + ga - g.p(3.0), y, g.p(2.0), ch, mezclar(t.fondo, tono, 150));
                if ln == 0 || k == ini || v.git.lineas.get(ln - 1) != Some(&i) {
                    let r = (z.0 + g.p(4.0), y, ga - g.p(10.0), ch);
                    let en = !c.sha.is_empty() && g.zona(r, Accion::Vista(id, Boton::Ver(c.sha.clone())));
                    let col = if en { t.texto } else { t.tenue };
                    let w = g.der(l, &hace(c.t), (r.0 + r.2 - g.p(4.0)) as f32, (y + cb) as f32, 10.5, t.apagado);
                    g.txt_max(l, &c.autor, (r.0 + g.p(6.0)) as f32, (y + cb) as f32, 11.0, r.2 as f32 - w - 18.0 * g.s, col);
                }
            }
        }
        if b0 == 0 {
            let s = (ln + 1).to_string();
            let mut x = z.0 + ga + g.p(14.0) + (dig - s.len() as i32) * cw;
            for c in s.chars() { g.fuentes.celda_glifo(l, MONO, g.px, c, x, y + cb, cw, if Some(ln) == viva { t.tenue } else { t.apagado }); x += cw; }
        }
        let x0 = z.0 + v.margen;
        v.pintar_marca(l, g, id, ln as u32, b0 == 0, x0 - g.p(9.0), y);
        let col = pintar_letras(l, g, li, (b0 as usize, fin), x0, y, |b| sel.is_some_and(|(p, q)| (ln, b) >= p && (ln, b) < q).then_some(sel_c));
        if let Some((_, a, b)) = v.apunta.filter(|q| q.0 == ln && q.1 < fin && q.2 > b0 as usize) {
            let col = |h: usize| li.txt[b0 as usize..h.clamp(b0 as usize, fin)].chars().fold(0, |q, x| q + ancho(x, q)) as i32;
            l.rect(x0 + col(a) * cw, y + ch - g.p(2.0), (col(b) - col(a)) * cw, g.p(1.0), t.acento);
        }
        if let Some(c) = caret.filter(|_| Some(k) == fila_c) {
            let q: usize = li.txt[b0 as usize..c.1].chars().fold(0, |q, x| q + ancho(x, q));
            if foco { cursor = Some((x0 + q as i32 * cw, y)); } else { l.rect(x0 + q as i32 * cw, y, 1, ch, t.apagado); }
        }
        // Al final de la línea: quién la cambió, cuándo y en qué commit.
        if sig.is_none() && Some(ln) == viva && ga == 0 {
            if let Some((_, c)) = quien {
                let x = (x0 + col as i32 * cw) as f32 + 30.0 * g.s;
                let max = (z.0 + z.2) as f32 - x - 14.0 * g.s;
                if max > 110.0 * g.s {
                    let s = format!("{}, {} · {}", c.autor, if c.sha.is_empty() { "ahora".into() } else { cuando(c.t) }, c.msg);
                    let a = g.fuentes.ancho(UI, 11.5 * g.s, &s).min(max);
                    let en = !c.sha.is_empty() && g.zona((x as i32, y, a as i32, ch), Accion::Vista(id, Boton::Ver(c.sha.clone())));
                    g.txt_max(l, &s, x, (y + cb) as f32, 11.5, max, if en { t.acento } else { t.apagado });
                }
            }
        }
    }
    if let Some((x, y)) = cursor.filter(|c| c.1 + ch <= z.1 + z.3) { g.fijar_caret(l, id, x, y); }
    v.pintar_carril(l, g, id, entera, lado > g.p(12.0));
}

/// Devuelve el trozo de la ventana que ocupa.
pub fn dibujar_imagen(l: &mut Lienzo, g: &mut Grafico, z: Rect, v: &mut Vista) -> Rect {
    let t = g.t;
    let Contenido::Imagen(im) = &v.cont else { return (0, 0, 0, 0) };
    let (iw, ih) = match im { Imagen::Mapa(m) => (m.width() as f32, m.height() as f32), Imagen::Svg(s) => (s.arbol.size().width(), s.arbol.size().height()) };
    let m = 28.0 * g.s;
    let cabe = ((z.2 as f32 - 2.0 * m) / iw).min((z.3 as f32 - 2.0 * m - 18.0 * g.s) / ih).max(0.01);
    // Las fotos pequeñas no se agrandan solas; un SVG sí, porque no pierde calidad.
    if v.zoom == 0.0 { v.escala = if matches!(im, Imagen::Svg(_)) { cabe.min(12.0) } else { cabe.min(1.0) }; }
    let e = v.escala;
    let (w, h) = (((iw * e).round() as i32).max(1), ((ih * e).round() as i32).max(1));
    let x = z.0 + (z.2 - w) / 2 + v.centro.0 as i32;
    let y = z.1 + (z.3 - h) / 2 + v.centro.1 as i32;
    // Trozo visible
    let (a, b) = (x.max(z.0), y.max(z.1));
    let (vw, vh) = ((x + w).min(z.0 + z.2) - a, (y + h).min(z.1 + z.3) - b);
    if vw > 0 && vh > 0 {
        match v.fondo {
            0 => {
                let (c1, c2, k) = (mezclar(t.fondo, t.texto, 22), mezclar(t.fondo, t.texto, 38), g.p(9.0));
                let ant = l.recortar(a, b, vw, vh);
                l.rect(a, b, vw, vh, c1);
                for j in 0..=vh / k { for i in 0..=vw / k { if (i + j) % 2 == 0 { l.rect(a + i * k, b + j * k, k, k, c2); } } }
                l.clip = ant;
            }
            1 => l.rect(a, b, vw, vh, 0xffffff),
            _ => l.rect(a, b, vw, vh, 0x101012),
        }
        match im {
            Imagen::Svg(s) => {
                let clave = (x - a, y - b, w, h);
                if v.cache.as_ref().is_none_or(|c| (c.0, c.1, c.2) != (clave, vw, vh)) {
                    if let Some(mut p) = resvg::tiny_skia::Pixmap::new(vw as u32, vh as u32) {
                        resvg::render(s.a_la_vista(), resvg::tiny_skia::Transform::from_row(w as f32 / iw, 0.0, 0.0, h as f32 / ih, clave.0 as f32, clave.1 as f32), &mut p.as_mut());
                        let d = p.pixels().iter().flat_map(|q| { let c = q.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect();
                        v.cache = Some((clave, vw, vh, d));
                    }
                }
                if let Some(c) = &v.cache { l.imagen(a, b, vw, vh, &c.3); }
            }
            Imagen::Mapa(m) if e < 1.0 => {
                // Reducida una sola vez con buena calidad y guardada mientras no cambie el tamaño.
                if v.cache.as_ref().is_none_or(|c| (c.1, c.2) != (w, h)) { v.cache = Some(((0, 0, 0, 0), w, h, image::imageops::resize(m, w as u32, h as u32, image::imageops::FilterType::Triangle).into_raw())); }
                let ant = l.recortar(z.0, z.1, z.2, z.3);
                l.imagen(x, y, w, h, &v.cache.as_ref().unwrap().3);
                l.clip = ant;
            }
            Imagen::Mapa(m) => {
                v.cache = None;
                for j in 0..vh {
                    let sy = (((b + j - y) as f32 / e) as u32).min(m.height() - 1);
                    for i in 0..vw {
                        let q = m.get_pixel((((a + i - x) as f32 / e) as u32).min(m.width() - 1), sy).0;
                        if q[3] > 0 { l.pixel(a + i, b + j, (q[0] as u32) << 16 | (q[1] as u32) << 8 | q[2] as u32, q[3] as u32); }
                    }
                }
            }
        }
    }
    let s = format!("{} × {} · {} · {}", iw.round(), ih.round(), ext(&v.ruta).to_uppercase(), peso(v.peso));
    let w = g.ancho(&s, 11.0);
    let (px, py) = (z.0 as f32 + (z.2 as f32 - w) / 2.0, (z.1 + z.3) as f32 - 10.0 * g.s);
    l.redondo((px - 9.0 * g.s) as i32, (py - 14.0 * g.s) as i32, (w + 18.0 * g.s) as i32, (19.0 * g.s) as i32, 6.0 * g.s, t.sobre, 235);
    g.txt(l, &s, px, py, 11.0, t.tenue);
    (a, b, vw, vh)
}
