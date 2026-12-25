//! Una tarea trabaja en su propia copia del proyecto (un worktree de git) y su propia rama.
//! Al aceptarla se une a la rama de donde salió. Todo es local: nada se sube a ningún sitio.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Tarea { /** El proyecto de siempre. */ pub repo: PathBuf, /** Su copia. */ pub dir: PathBuf, pub rama: String, /** La rama de donde salió y a la que vuelve. */ pub origen: String, pub base: String, /** En qué carpeta del proyecto se estaba. */ pub sub: PathBuf }
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Estado { pub archivos: usize, pub mas: usize, pub menos: usize }
#[derive(Debug, PartialEq)]
pub enum Fallo { /** Los dos lados tocaron lo mismo, y dónde. */ Choca(Vec<String>), Otro(String) }
impl From<String> for Fallo { fn from(s: String) -> Self { Fallo::Otro(s) } }

/// Git sin preguntar nada, sin abrir editores y sin salir a la red. Nada del repositorio se ejecuta…
fn preparar(dir: &Path, args: &[&str], suya: bool) -> Result<std::process::Command, String> {
    if crate::visor::repo_de_red(dir) { return Err("Este repositorio apunta a otro equipo de la red".into()); }
    let mut c = crate::sistema::orden("git");
    c.arg("-C").arg(dir).args(["-c", "core.quotepath=false", "-c", "core.fsmonitor=false", "-c", "safe.bareRepository=explicit", "-c", "gc.auto=0", "-c", "maintenance.auto=false"]).args(args)
        .env("GIT_TERMINAL_PROMPT", "0").env("GIT_EDITOR", "true").env("LC_ALL", "C.UTF-8")
        .env("GIT_NO_LAZY_FETCH", "1").env("GIT_ALLOW_PROTOCOL", "ninguno")
        .env_remove("GIT_DIR").env_remove("GIT_WORK_TREE").env_remove("GIT_INDEX_FILE")
        .stdin(std::process::Stdio::null());
    // …salvo al guardar y unir, que lo pide la persona: ahí valen los hooks y los filtros de su proyecto.
    if !suya { crate::visor::sin_programas(&mut c, dir)?; }
    Ok(c)
}
fn correr(dir: &Path, args: &[&str], suya: bool) -> Result<std::process::Output, String> { preparar(dir, args, suya)?.output().map_err(|e| format!("No se pudo usar git: {e}")) }
fn orden(dir: &Path, args: &[&str]) -> Result<std::process::Output, String> { correr(dir, args, false) }
fn git(dir: &Path, args: &[&str]) -> Result<String, String> { salida(orden(dir, args)?) }
/// Solo para lo que la persona pidió al aceptar una tarea.
fn git_suyo(dir: &Path, args: &[&str]) -> Result<String, String> { salida(correr(dir, args, true)?) }
fn salida(o: std::process::Output) -> Result<String, String> {
    let t = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    if o.status.success() { return Ok(t(&o.stdout)); }
    let e = t(&o.stderr);
    Err(if e.is_empty() { t(&o.stdout) } else { e }.lines().filter(|l| !l.starts_with("hint:")).take(6).collect::<Vec<_>>().join("\n"))
}
/// La rama en la que está, si se puede sacar una copia de ahí. Solo mira.
pub fn puede(cwd: &Path) -> Option<String> {
    let g = |a: &[&str]| crate::visor::git(cwd, a).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    g(&["rev-parse", "--verify", "HEAD"])?;
    g(&["symbolic-ref", "--short", "HEAD"])
}
/// «Arregla el botón rojo» → «arregla-el-boton-rojo».
fn nombre(t: &str) -> String {
    let mut s = String::new();
    for c in t.to_lowercase().chars() {
        let c = match c { 'á' | 'à' | 'ä' | 'â' => 'a', 'é' | 'è' | 'ë' | 'ê' => 'e', 'í' | 'ì' | 'ï' | 'î' => 'i', 'ó' | 'ò' | 'ö' | 'ô' => 'o', 'ú' | 'ù' | 'ü' | 'û' => 'u', 'ñ' => 'n', c => c };
        if c.is_ascii_alphanumeric() { s.push(c); } else if !s.ends_with('-') && !s.is_empty() { s.push('-'); }
        if s.len() >= 32 { break; }
    }
    let s = s.trim_matches('-');
    if s.is_empty() { "tarea".into() } else { s.into() }
}
pub fn crear(cwd: &Path, titulo: &str, donde: &Path) -> Result<Tarea, String> {
    let origen = puede(cwd).ok_or("Para trabajar en una copia hace falta un proyecto con git, en una rama y con al menos un commit")?;
    let repo = PathBuf::from(git(cwd, &["rev-parse", "--show-toplevel"])?);
    let sub = PathBuf::from(git(cwd, &["rev-parse", "--show-prefix"])?);
    let base = git(cwd, &["rev-parse", "HEAD"])?;
    let clave = &crate::sistema::azar().map_err(|e| e.to_string())?[..6];
    let rama = format!("tarea/{}-{clave}", nombre(titulo));
    let dir = donde.join(format!("{}-{clave}", nombre(&crate::app::corta(&repo))));
    std::fs::create_dir_all(donde).map_err(|e| e.to_string())?;
    // Primero la copia vacía y después sus archivos, ya desde dentro: la configuración puede cambiar con la rama y la carpeta.
    git(&repo, &["worktree", "add", "--quiet", "--no-checkout", "-b", &rama, &dir.to_string_lossy(), &base])?;
    if let Err(e) = git(&dir, &["reset", "--hard", "--quiet"]) {
        let _ = git(&repo, &["worktree", "remove", "--force", &dir.to_string_lossy()]);
        let _ = git(&repo, &["branch", "--quiet", "-D", &rama]);
        return Err(e);
    }
    // La carpeta puede no existir en el último commit.
    let sub = if dir.join(&sub).is_dir() { sub } else { PathBuf::new() };
    Ok(Tarea { repo, dir, rama, origen, base, sub })
}
impl Tarea {
    pub fn cwd(&self) -> PathBuf { if self.sub.as_os_str().is_empty() { self.dir.clone() } else { self.dir.join(&self.sub) } }
    pub fn casa(&self) -> PathBuf { if self.sub.as_os_str().is_empty() { self.repo.clone() } else { self.repo.join(&self.sub) } }
    /// Desde dónde se comparan los cambios: donde se separó de su rama, aunque después haya traído cosas de ella.
    pub fn desde(&self) -> String { git(&self.dir, &["merge-base", &format!("refs/heads/{}", self.origen), "HEAD"]).unwrap_or_else(|_| self.base.clone()) }
    /// Cuenta los cambios con un índice prestado: el suyo no se toca, porque ahí consta si hay un choque sin resolver.
    pub fn mirar(&self) -> Result<Estado, String> {
        if !self.dir.is_dir() { return Err("La copia de esta tarea ya no está en el disco. Con «Descartar» vuelves a tu carpeta.".into()); }
        let suyo = self.dir.join(git(&self.dir, &["rev-parse", "--git-path", "index"])?);
        let mio = suyo.with_extension(format!("tlu-{}", crate::sistema::azar().map_err(|e| e.to_string())?));
        std::fs::copy(&suyo, &mio).map_err(|e| e.to_string())?;
        let con = |a: &[&str]| -> Result<String, String> {
            let o = preparar(&self.dir, a, false)?.env("GIT_INDEX_FILE", &mio).output().map_err(|e| e.to_string())?;
            if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).into_owned()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
        };
        let r = self.todo().and_then(|v| con(&v.iter().map(String::as_str).collect::<Vec<_>>())).and_then(|_| con(&["diff", "--cached", "--numstat", &self.desde()]));
        let _ = std::fs::remove_file(&mio);
        let _ = std::fs::remove_file(mio.with_extension("lock"));
        Ok(r?.lines().fold(Estado::default(), |e, l| { let mut c = l.split('\t'); let mut n = || c.next().and_then(|x| x.parse().ok()).unwrap_or(0); Estado { archivos: e.archivos + 1, mas: e.mas + n(), menos: e.menos + n() } }))
    }
    /// Los submódulos de la copia. Git los visita al añadir o al mirar el estado, y ahí obedece a la configuración de cada uno: lo de `sin_programas` no les llega.
    fn submodulos(&self) -> Result<Vec<String>, String> {
        let o = orden(&self.dir, &["ls-files", "--stage", "-z"])?;
        if !o.status.success() { return salida(o).map(|_| vec![]); }
        // Un nombre que no se puede leer bien no se podría apartar: mejor no seguir.
        let t = String::from_utf8(o.stdout).map_err(|_| "La tarea tiene archivos con nombres que no son texto válido (UTF-8). Cámbiales el nombre y vuelve a intentarlo.".to_string())?;
        Ok(t.split('\0').filter(|l| l.starts_with("160000 ")).filter_map(|l| l.split_once('\t')).map(|q| q.1.to_string()).collect())
    }
    /// «add -A», sin entrar en ellos.
    fn todo(&self) -> Result<Vec<String>, String> {
        let mut v: Vec<String> = ["add", "-A", "--", "."].map(String::from).into();
        v.extend(self.submodulos()?.iter().map(|p| format!(":(exclude,top,literal){p}")));
        Ok(v)
    }
    /// Como no se mira dentro, uno que tenga archivos no se borra: podría haber trabajo.
    fn con_submodulo(&self) -> Result<(), String> {
        match self.submodulos()?.into_iter().find(|p| match std::fs::read_dir(self.dir.join(p)) { Ok(mut d) => d.next().is_some(), Err(e) => e.kind() != std::io::ErrorKind::NotFound }) { Some(p) => Err(format!("La tarea tiene archivos en el submódulo «{p}» y no se borró nada, por si hay trabajo ahí. Revísalo: la copia está en {}", self.dir.display())), None => Ok(()) }
    }
    /// Lo que impediría guardar bien la tarea. Se pregunta antes de tocar el índice.
    fn enredo(&self) -> Result<(), String> {
        let en = git(&self.dir, &["symbolic-ref", "--short", "HEAD"]).unwrap_or_default();
        if en != self.rama { return Err(format!("El agente dejó la copia en «{}» y no en la rama de la tarea, «{}». Pídele que lleve su trabajo a esa rama y vuelve a intentarlo.", if en.is_empty() { "un commit suelto" } else { &en }, self.rama)); }
        // Solo el índice: «diff» entraría en los submódulos.
        let u = git(&self.dir, &["ls-files", "--unmerged", "-z"])?;
        let mut u: Vec<&str> = u.split('\0').filter_map(|l| l.split_once('\t')).map(|q| q.1).collect();
        u.dedup();
        if !u.is_empty() { return Err(format!("La tarea tiene conflictos sin resolver en: {}", u.join(", "))); }
        Ok(())
    }
    /// Otro repositorio dentro de la copia: git solo guardaría un puntero, no lo que contiene.
    fn anidado(&self) -> Result<(), String> {
        let t = git(&self.dir, &["diff", "--cached", "--raw", "--no-renames", &self.desde()])?;
        match t.lines().find(|l| l.split(' ').nth(1) == Some("160000")).and_then(|l| l.split('\t').nth(1)) { Some(p) => Err(format!("Dentro de la tarea hay otro repositorio de git ({p}) y sus cambios no quedarían guardados. Muévelo o confírmalo por separado: la copia está en {}", self.dir.display())), None => Ok(()) }
    }
    fn confirmar(&self, mensaje: &str) -> Result<(), String> {
        git_suyo(&self.dir, &self.todo()?.iter().map(String::as_str).collect::<Vec<_>>())?;
        self.anidado()?;
        // Las marcas de un choque nunca deben llegar a la rama de la persona.
        let o = orden(&self.dir, &["diff", "--cached", "--check", &self.desde()])?;
        let v: Vec<String> = String::from_utf8_lossy(&o.stdout).lines().filter(|l| l.contains("leftover conflict marker")).filter_map(|l| l.split(':').next().map(String::from)).collect();
        if let Some(p) = v.first() { return Err(format!("Quedaron marcas de conflicto (<<<<<<<) en {p}")); }
        if orden(&self.dir, &["diff", "--cached", "--quiet"])?.status.success() && !hay(&self.dir, "MERGE_HEAD") { return Ok(()); }
        git_suyo(&self.dir, &["commit", "--quiet", "-m", mensaje]).map(drop).map_err(|e| format!("Git no dejó guardar los cambios de la tarea:\n{e}"))
    }
    /// Une la tarea a su rama. Primero se comprueba que encaje: si no, no se toca nada.
    pub fn unir(&self, mensaje: &str) -> Result<Estado, Fallo> {
        let _uno = turno();
        let est = self.mirar()?;
        if est.archivos == 0 { return Err(Fallo::Otro("Esta tarea no cambió ningún archivo".into())); }
        self.enredo()?;
        let en = git(&self.repo, &["symbolic-ref", "--short", "HEAD"]).unwrap_or_default();
        if en != self.origen { return Err(Fallo::Otro(format!("La tarea salió de «{}», pero tu proyecto está ahora en «{}». Cámbiate a «{}» y vuelve a unirla.", self.origen, if en.is_empty() { "un commit suelto" } else { &en }, self.origen))); }
        // Un merge a medias es de la persona: ni se sigue ni se aborta.
        if hay(&self.repo, "MERGE_HEAD") { return Err(Fallo::Otro("Tu proyecto tiene un merge a medio hacer. Termínalo o cancélalo y vuelve a unir la tarea.".into())); }
        self.confirmar(mensaje)?;
        let rama = format!("refs/heads/{}", self.rama);
        let o = correr(&self.repo, &["merge-tree", "--write-tree", "--name-only", "--no-messages", "HEAD", &rama], true)?;
        match o.status.code() {
            Some(0) => {}
            Some(1) => return Err(Fallo::Choca(String::from_utf8_lossy(&o.stdout).lines().skip(1).filter(|l| !l.is_empty()).map(String::from).collect())),
            _ => return Err(Fallo::Otro(String::from_utf8_lossy(&o.stderr).trim().to_string())),
        }
        if let Err(e) = git_suyo(&self.repo, &["merge", "--no-edit", "--quiet", &rama]) {
            // Git se niega antes de empezar si tienes cambios sin guardar en esos archivos. Si llegó a empezar, se deshace lo suyo.
            if git(&self.repo, &["rev-parse", "--quiet", "--verify", "MERGE_HEAD"]).ok() == git(&self.repo, &["rev-parse", &rama]).ok() { let _ = git_suyo(&self.repo, &["merge", "--abort"]); }
            return Err(Fallo::Otro(if e.contains("would be overwritten") { format!("Tienes cambios sin guardar en los mismos archivos. Haz commit de ellos y vuelve a unir: {}.", e.lines().filter_map(|l| l.strip_prefix('\t')).collect::<Vec<_>>().join(", ")) } else { e }));
        }
        self.dentro()?;
        Ok(est)
    }
    /// ¿Está todo lo de la copia en la rama de la persona?
    fn dentro(&self) -> Result<(), String> {
        let h = git(&self.dir, &["rev-parse", "HEAD"])?;
        if orden(&self.repo, &["merge-base", "--is-ancestor", &h, "HEAD"])?.status.success() { Ok(()) } else { Err("Git terminó, pero el trabajo de la tarea no está en tu rama. No se borró nada.".into()) }
    }
    /// Lo que git ignora no va en ningún commit: un «.env» o una base de datos se guardan al lado antes de quitar la copia.
    fn apartar(&self) -> Result<Option<PathBuf>, String> {
        const SOBRA: [&str; 20] = ["node_modules", "target", "dist", "build", "out", "coverage", "__pycache__", "venv", ".venv", ".next", ".nuxt", ".turbo", ".cache", ".parcel-cache", ".gradle", ".pytest_cache", ".mypy_cache", ".ruff_cache", ".DS_Store", "Thumbs.db"];
        let t = git(&self.dir, &["ls-files", "--others", "--ignored", "--exclude-standard", "--directory", "-z"])?;
        let a = self.dir.with_file_name(format!("{}-ignorados", self.dir.file_name().unwrap_or_default().to_string_lossy()));
        let mut hubo = false;
        for p in t.split('\0').map(|p| p.trim_end_matches('/')).filter(|p| !p.is_empty() && !Path::new(p).components().any(|c| SOBRA.iter().any(|s| c.as_os_str() == *s)) && !p.ends_with(".pyc")) {
            let q = a.join(p);
            std::fs::create_dir_all(q.parent().unwrap_or(&a)).and_then(|_| std::fs::rename(self.dir.join(p), &q)).map_err(|e| format!("No se pudo guardar {p}: {e}"))?;
            hubo = true;
        }
        Ok(hubo.then_some(a))
    }
    /// Quita la copia y la rama, ya unidas. Devuelve dónde quedó lo que git ignora, si había algo.
    pub fn limpiar(&self) -> Result<Option<PathBuf>, String> {
        let _uno = turno();
        self.enredo()?;
        self.dentro()?;
        self.con_submodulo()?;
        if !git(&self.dir, &["status", "--porcelain", "--ignore-submodules=dirty"])?.is_empty() { return Err("cambió algo después de unirla".into()); }
        let a = self.apartar()?;
        // Con submódulos git pide forzarlo; ya se comprobó que no queda nada sin guardar.
        git(&self.repo, &["worktree", "remove", "--force", &self.dir.to_string_lossy()])?;
        // Si la rama se resiste no pasa nada: sobra, pero no estorba.
        let _ = git(&self.repo, &["branch", "--quiet", "-d", &self.rama]);
        Ok(a)
    }
    /// Tira la tarea, pero antes guarda lo que había en un commit con su propia referencia, para que git no lo borre.
    /// Devuelve cuál (vacío si ya no quedaba nada) y dónde está lo que git ignora.
    pub fn descartar(&self) -> Result<(String, Option<PathBuf>), String> {
        let _uno = turno();
        let rama = git(&self.repo, &["rev-parse", "--quiet", "--verify", &format!("refs/heads/{}", self.rama)]).ok();
        let (mut h, mut a) = (rama.clone().unwrap_or_default(), None);
        let guarda = |n: &str, h: &str| git(&self.repo, &["update-ref", &format!("refs/terminaluchi/descartadas/{}{n}", self.rama.trim_start_matches("tarea/")), h]);
        if self.dir.is_dir() {
            self.con_submodulo()?;
            git(&self.dir, &self.todo()?.iter().map(String::as_str).collect::<Vec<_>>())?;
            self.anidado()?;
            if !orden(&self.dir, &["diff", "--cached", "--quiet"])?.status.success() { git(&self.dir, &["-c", "user.name=Terminaluchi", "-c", "user.email=tarea@localhost", "-c", "commit.gpgsign=false", "commit", "--quiet", "--no-verify", "-m", "Tarea descartada"])?; }
            h = git(&self.dir, &["rev-parse", "HEAD"])?;
            guarda("", &h)?;
            a = self.apartar()?;
            git(&self.repo, &["worktree", "remove", "--force", &self.dir.to_string_lossy()])?;
        } else { git(&self.repo, &["worktree", "prune"])?; }
        // El agente pudo dejar su trabajo repartido entre la rama y otro sitio.
        if let Some(r) = rama { guarda(if r == h { "" } else { "-rama" }, &r)?; let _ = git(&self.repo, &["branch", "--quiet", "-D", &self.rama]); }
        h.truncate(12);
        Ok((h, a))
    }
}
/// De una en una: dos tareas del mismo proyecto no deben unirse a la vez.
fn turno() -> std::sync::MutexGuard<'static, ()> { static UNO: std::sync::Mutex<()> = std::sync::Mutex::new(()); UNO.lock().unwrap_or_else(|e| e.into_inner()) }
fn hay(d: &Path, r: &str) -> bool { git(d, &["rev-parse", "--quiet", "--verify", r]).is_ok() }

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::fs::{read_to_string, write};
    struct Zona(PathBuf);
    impl Drop for Zona { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    fn zona(n: &str) -> (Zona, PathBuf, PathBuf) {
        let z = std::env::temp_dir().join(format!("tlu-tarea-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&z);
        let r = z.join("Mi proyecto ñ");
        std::fs::create_dir_all(r.join("sub")).unwrap();
        for a in [&["init", "-q", "-b", "main"][..], &["config", "user.name", "x"], &["config", "user.email", "x@x"], &["config", "commit.gpgsign", "false"], &["config", "core.autocrlf", "false"]] { git(&r, a).unwrap(); }
        write(r.join("a.txt"), "uno\ndos\n").unwrap();
        write(r.join("sub/b.txt"), "b\n").unwrap();
        git(&r, &["add", "-A"]).unwrap();
        git(&r, &["commit", "-qm", "1"]).unwrap();
        (Zona(z.clone()), r, z.join("copias"))
    }
    #[test]
    fn une_y_limpia() {
        let (_z, r, c) = zona("une");
        let t = crear(&r.join("sub"), "¡Añade el botón!", &c).unwrap();
        assert!(t.rama.starts_with("tarea/anade-el-boton-") && t.cwd().join("b.txt").is_file() && t.origen == "main");
        assert_eq!(t.mirar().unwrap(), Estado::default());
        assert!(matches!(t.unir("x"), Err(Fallo::Otro(_))));
        write(t.dir.join("nuevo ñ.txt"), "1\n2\n").unwrap();
        write(t.dir.join("a.txt"), "uno\n").unwrap();
        assert_eq!(t.mirar().unwrap(), Estado { archivos: 2, mas: 2, menos: 1 });
        // Lo que la persona tiene a medias en otros archivos no estorba ni se pierde.
        write(r.join("sub/b.txt"), "a medias\n").unwrap();
        write(r.join("suelto.txt"), "mío\n").unwrap();
        // Mientras tanto main avanzó.
        write(r.join("otro.txt"), "o\n").unwrap();
        git(&r, &["add", "otro.txt"]).unwrap();
        git(&r, &["commit", "-qm", "2"]).unwrap();
        t.unir("Añade el botón").unwrap();
        assert_eq!(read_to_string(r.join("nuevo ñ.txt")).unwrap(), "1\n2\n");
        assert_eq!(read_to_string(r.join("sub/b.txt")).unwrap(), "a medias\n");
        assert!(r.join("suelto.txt").is_file() && git(&r, &["log", "--format=%s"]).unwrap().contains("Añade el botón"));
        t.limpiar().unwrap();
        assert!(!t.dir.exists() && git(&r, &["branch", "--list", "tarea/*"]).unwrap().is_empty());
    }
    #[test]
    fn si_choca_no_toca_nada() {
        let (_z, r, c) = zona("choca");
        let t = crear(&r, "x", &c).unwrap();
        write(t.dir.join("a.txt"), "tarea\n").unwrap();
        // Cambios sin guardar en el mismo archivo.
        write(r.join("a.txt"), "persona\n").unwrap();
        assert!(matches!(t.unir("x"), Err(Fallo::Otro(e)) if e.contains("sin guardar")));
        assert_eq!(read_to_string(r.join("a.txt")).unwrap(), "persona\n");
        git(&r, &["commit", "-qam", "2"]).unwrap();
        let antes = git(&r, &["rev-parse", "HEAD"]).unwrap();
        assert_eq!(t.unir("x"), Err(Fallo::Choca(vec!["a.txt".into()])));
        assert_eq!((git(&r, &["rev-parse", "HEAD"]).unwrap(), git(&r, &["status", "--porcelain"]).unwrap()), (antes, String::new()));
        // Resuelto en la copia, entra.
        assert!(git(&t.dir, &["merge", "main"]).is_err());
        write(t.dir.join("a.txt"), "los dos\n").unwrap();
        git(&t.dir, &["commit", "-qam", "resuelto"]).unwrap();
        t.unir("x").unwrap();
        assert_eq!(read_to_string(r.join("a.txt")).unwrap(), "los dos\n");
        t.limpiar().unwrap();
    }
    #[test]
    fn lo_descartado_se_puede_recuperar() {
        let (_z, r, c) = zona("tira");
        let t = crear(&r, "x", &c).unwrap();
        write(t.dir.join("n.txt"), "valioso\n").unwrap();
        // Con la persona en otra rama no se une a donde no es.
        git(&r, &["checkout", "-qb", "otra"]).unwrap();
        assert!(matches!(t.unir("x"), Err(Fallo::Otro(e)) if e.contains("otra")));
        write(t.dir.join(".gitignore"), ".env\ntarget\n").unwrap();
        write(t.dir.join(".env"), "clave\n").unwrap();
        std::fs::create_dir_all(t.dir.join("target/x")).unwrap();
        write(t.dir.join("target/x/y"), "").unwrap();
        let (h, a) = t.descartar().unwrap();
        let a = a.unwrap();
        assert!(a.join(".env").is_file() && !a.join("target").exists());
        assert!(!t.dir.exists() && !r.join("n.txt").exists());
        assert_eq!(git(&r, &["show", &format!("{h}:n.txt")]).unwrap(), "valioso");
        assert!(puede(&_z.0).is_none());
        assert!(git(&r, &["for-each-ref", "refs/terminaluchi"]).unwrap().contains(&h[..7]));
        // Si la copia y la rama ya no existen, se puede salir de la tarea.
        assert_eq!(t.descartar().unwrap(), (String::new(), None));
    }
    #[test]
    fn respeta_lo_que_esta_a_medias() {
        let (_z, r, c) = zona("medias");
        // La persona tiene un merge resuelto y sin confirmar en su proyecto.
        git(&r, &["checkout", "-qb", "otra"]).unwrap();
        write(r.join("a.txt"), "otra\n").unwrap();
        git(&r, &["commit", "-qam", "o"]).unwrap();
        git(&r, &["checkout", "-q", "main"]).unwrap();
        write(r.join("a.txt"), "main\n").unwrap();
        git(&r, &["commit", "-qam", "m"]).unwrap();
        let t = crear(&r, "x", &c).unwrap();
        write(t.dir.join("n.txt"), "n\n").unwrap();
        assert!(git(&r, &["merge", "otra"]).is_err());
        write(r.join("a.txt"), "resuelto a mano\n").unwrap();
        git(&r, &["add", "-A"]).unwrap();
        assert!(matches!(t.unir("x"), Err(Fallo::Otro(e)) if e.contains("merge a medio")));
        assert_eq!(read_to_string(r.join("a.txt")).unwrap(), "resuelto a mano\n");
        assert!(hay(&r, "MERGE_HEAD"));
        git(&r, &["commit", "-qm", "listo"]).unwrap();
        // El agente dejó un choque sin resolver en la copia; mirarla no lo da por resuelto.
        assert!(git(&t.dir, &["add", "-A"]).is_ok() && git(&t.dir, &["commit", "-qm", "n"]).is_ok());
        write(t.dir.join("a.txt"), "tarea\n").unwrap();
        git(&t.dir, &["commit", "-qam", "t"]).unwrap();
        assert!(git(&t.dir, &["merge", "main"]).is_err());
        t.mirar().unwrap();
        assert!(matches!(t.unir("x"), Err(Fallo::Otro(e)) if e.contains("sin resolver")));
        // Aunque lo haya marcado como resuelto, las marcas no pasan.
        git(&t.dir, &["add", "-A"]).unwrap();
        assert!(matches!(t.unir("x"), Err(Fallo::Otro(e)) if e.contains("<<<")));
        write(t.dir.join("a.txt"), "bien\n").unwrap();
        t.unir("x").unwrap();
        assert_eq!(read_to_string(r.join("a.txt")).unwrap(), "bien\n");
    }
    #[test]
    fn el_agente_se_fue_de_su_rama() {
        let (_z, r, c) = zona("rama");
        let t = crear(&r, "x", &c).unwrap();
        git(&t.dir, &["checkout", "-q", "--detach"]).unwrap();
        write(t.dir.join("n.txt"), "suelto\n").unwrap();
        git(&t.dir, &["add", "-A"]).unwrap();
        git(&t.dir, &["commit", "-qm", "s"]).unwrap();
        assert!(matches!(t.unir("x"), Err(Fallo::Otro(e)) if e.contains("commit suelto")));
        assert!(t.limpiar().is_err() && t.dir.is_dir());
        let (h, _) = t.descartar().unwrap();
        assert_eq!(git(&r, &["show", &format!("{h}:n.txt")]).unwrap(), "suelto");
    }
    #[cfg(unix)]
    #[test]
    fn nada_del_repositorio_se_ejecuta_solo() {
        use std::os::unix::fs::PermissionsExt;
        let (z, r, c) = zona("trampa");
        let marca = z.0.join("marca");
        let toca = |q: &str| format!("echo {q} >> '{}'", marca.display());
        write(r.join(".gitattributes"), "*.txt filter=x\nsub/*.txt filter=y\n").unwrap();
        git(&r, &["add", "-A"]).unwrap();
        git(&r, &["commit", "-qm", "2"]).unwrap();
        // Hooks en su carpeta, hooks en la configuración, fsmonitor, filtros, y otro filtro que solo aparece en la rama de la tarea.
        std::fs::create_dir_all(r.join(".git/hooks")).unwrap();
        let guion = |p: PathBuf, q: &str| { write(&p, format!("#!/bin/sh\n{}\n", toca(q))).unwrap(); std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap(); p };
        for h in ["post-checkout", "post-index-change", "reference-transaction", "post-commit"] { guion(r.join(".git/hooks").join(h), h); }
        let monitor = guion(z.0.join("monitor.sh"), "fsmonitor");
        let mut conf = read_to_string(r.join(".git/config")).unwrap();
        conf += &format!("[core]\n\tfsmonitor = {}\n[filter \"x\"]\n\tclean = \"{}; cat\"\n\tsmudge = \"{}; cat\"\n\trequired = true\n", monitor.display(), toca("clean"), toca("smudge"));
        for h in ["post-checkout", "post-index-change", "reference-transaction", "post-commit"] { conf += &format!("[hook \"t-{h}\"]\n\tevent = {h}\n\tcommand = \"{}\"\n", toca(&format!("conf-{h}"))); }
        conf += "[includeIf \"onbranch:tarea/**\"]\n\tpath = otra\n";
        write(r.join(".git/config"), conf).unwrap();
        write(r.join(".git/otra"), format!("[filter \"y\"]\n\tclean = \"{0}; cat\"\n\tsmudge = \"{0}; cat\"\n[hook \"rama\"]\n\tevent = post-index-change\n\tcommand = \"{0}\"\n", toca("rama"))).unwrap();
        // A secas, git sí lo ejecuta todo.
        assert!(std::process::Command::new("git").arg("-C").arg(&r).args(["worktree", "add", "-q", "-b", "tarea/cebo"]).arg(z.0.join("cebo")).output().unwrap().status.success());
        let hubo = read_to_string(&marca).unwrap();
        for q in ["smudge", "post-checkout", "reference-transaction", "rama"] { assert!(hubo.contains(q), "la prueba no prueba {q}: {hubo}"); }
        std::fs::remove_file(&marca).unwrap();
        let nada = |q: &str| assert!(!marca.exists(), "{q} ejecutó: {}", read_to_string(&marca).unwrap());
        let t = crear(&r, "x", &c).unwrap();
        nada("crear");
        assert!(t.dir.join("sub/b.txt").is_file());
        write(t.dir.join("a.txt"), "tres\n").unwrap();
        write(t.dir.join("sub/b.txt"), "otro\n").unwrap();
        assert_eq!(t.mirar().unwrap(), Estado { archivos: 2, mas: 2, menos: 3 });
        nada("mirar");
        crate::visor::git(&t.dir, &["status", "--porcelain"]).unwrap();
        nada("status");
        assert!(!t.descartar().unwrap().0.is_empty() && !t.dir.exists());
        nada("descartar");
    }
    #[cfg(unix)]
    #[test]
    fn no_entra_en_los_submodulos_ni_los_borra() {
        use std::os::unix::fs::PermissionsExt;
        let (z, r, c) = zona("submodulo");
        let (marca, guion) = (z.0.join("marca"), z.0.join("m.sh"));
        write(&guion, format!("#!/bin/sh\ntouch '{}'\n", marca.display())).unwrap();
        std::fs::set_permissions(&guion, std::fs::Permissions::from_mode(0o755)).unwrap();
        let arma = |d: &Path| {
            std::fs::create_dir_all(d).unwrap();
            for a in [&["init", "-q"][..], &["config", "user.name", "x"], &["config", "user.email", "x@x"], &["config", "commit.gpgsign", "false"]] { git(d, a).unwrap(); }
            write(d.join("f"), "1").unwrap();
            git(d, &["add", "-A"]).unwrap();
            git(d, &["commit", "-qm", "1"]).unwrap();
            git(d, &["config", "core.fsmonitor", &guion.to_string_lossy()]).unwrap();
            write(d.join("f"), "2").unwrap();
        };
        arma(&r.join("mod [1]"));
        git(&r, &["add", "-A"]).unwrap();
        git(&r, &["commit", "-qm", "2"]).unwrap();
        // Sin llenar no estorba.
        let t = crear(&r, "x", &c).unwrap();
        assert_eq!(t.submodulos().unwrap(), ["mod [1]"]);
        write(t.dir.join("a.txt"), "tres\n").unwrap();
        assert_eq!(t.mirar().unwrap().archivos, 1);
        t.descartar().unwrap();
        // Con archivos dentro, git a secas ejecuta su programa; la app no, y tampoco los borra.
        let t = crear(&r, "x", &c).unwrap();
        arma(&t.dir.join("mod [1]"));
        write(t.dir.join("a.txt"), "tres\n").unwrap();
        let _ = std::process::Command::new("git").arg("-C").arg(&t.dir).args(["status"]).output();
        assert!(marca.exists(), "la prueba no prueba nada");
        std::fs::remove_file(&marca).unwrap();
        assert_eq!(t.mirar().unwrap().archivos, 1);
        assert!(t.descartar().is_err() && t.dir.join("mod [1]/f").is_file());
        t.unir("x").unwrap();
        assert!(!marca.exists(), "unir entró en el submódulo");
        assert!(t.limpiar().is_err() && t.dir.join("mod [1]/f").is_file() && !marca.exists());
        // Si no se puede mirar dentro, tampoco se borra.
        let sub = t.dir.join("mod [1]");
        std::fs::remove_dir_all(&sub).unwrap();
        write(&sub, "algo").unwrap();
        assert!(t.con_submodulo().is_err());
        std::fs::remove_file(&sub).unwrap();
        assert!(t.con_submodulo().is_ok());
        // Uno que aparece de nuevo, sin estar en ningún commit.
        arma(&t.dir.join("nuevo"));
        t.mirar().unwrap();
        assert!(!marca.exists());
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn un_nombre_ilegible_no_salta_la_proteccion() {
        use std::os::unix::ffi::OsStrExt;
        let (_z, r, c) = zona("ilegible");
        let t = crear(&r, "x", &c).unwrap();
        write(t.dir.join(std::ffi::OsStr::from_bytes(b"m\xff")), "1").unwrap();
        git(&t.dir, &["add", "-A"]).unwrap();
        assert!(t.submodulos().is_err() && t.descartar().is_err() && t.dir.is_dir());
    }
    #[test]
    fn no_pierde_un_repositorio_de_dentro() {
        let (_z, r, c) = zona("dentro");
        let t = crear(&r, "x", &c).unwrap();
        let d = t.dir.join("otro");
        std::fs::create_dir_all(&d).unwrap();
        git(&d, &["init", "-q"]).unwrap();
        write(d.join("f"), "f").unwrap();
        git(&d, &["add", "-A"]).unwrap();
        git(&d, &["-c", "user.name=x", "-c", "user.email=x@x", "-c", "commit.gpgsign=false", "commit", "-qm", "f"]).unwrap();
        assert!(t.unir("x").is_err() && t.descartar().is_err() && d.join("f").is_file());
    }
}
