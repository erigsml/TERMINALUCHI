//! Lo que git dice de cada archivo del árbol: nuevo, cambiado o en conflicto, y lo que falta subir de cada repositorio.
use crate::app::App;
use crate::interfaz::Grafico;
use crate::lienzo::Lienzo;
use crate::terminal::Aviso;
use crate::visor::{adelanto, git};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// De menos a más importante: una carpeta enseña lo más importante que tiene dentro.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Estado { Nuevo, Agregado, Cambiado, Choque }
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Resumen { pub cambios: u32, pub subir: u32, pub bajar: u32 }
#[derive(Default, PartialEq, Debug)]
pub struct Estados { repos: HashMap<PathBuf, Resumen>, rutas: HashMap<PathBuf, Estado>, /** Carpetas enteras que git no conoce. */ nuevas: HashSet<PathBuf> }

impl Estados {
    fn leer(repos: &[PathBuf]) -> Estados {
        let mut e = Estados::default();
        for r in repos { e.sumar(r); }
        e
    }
    fn sumar(&mut self, raiz: &Path) {
        let Some(s) = git(raiz, &["--no-optional-locks", "status", "--porcelain=v1", "-b", "-z", "--ignore-submodules=dirty"]) else { return };
        let mut v = s.split_terminator('\0');
        let Some(cab) = v.next().and_then(|c| c.strip_prefix("## ")) else { return };
        let (mut subir, bajar) = adelanto(cab);
        // Una rama que nunca se subió no dice cuánto le falta: se cuenta lo que ningún remoto tiene.
        if !cab.contains("...") && git(raiz, &["remote"]).is_some_and(|r| !r.trim().is_empty()) {
            subir = git(raiz, &["rev-list", "--count", "HEAD", "--not", "--remotes"]).and_then(|n| n.trim().parse().ok()).unwrap_or(0);
        }
        let mut cambios = 0;
        while let Some(l) = v.next() {
            let (Some(xy), Some(ruta)) = (l.get(..2), l.get(3..)) else { continue };
            // Lo que cambió de nombre trae detrás el de antes.
            if xy.contains(['R', 'C']) { v.next(); }
            let est = match xy { "??" => Estado::Nuevo, "DD" | "AA" => Estado::Choque, _ if xy.contains('U') => Estado::Choque, "A " => Estado::Agregado, _ => Estado::Cambiado };
            cambios += 1;
            let p = raiz.join(ruta.trim_end_matches('/'));
            if est == Estado::Nuevo && ruta.ends_with('/') { self.nuevas.insert(p.clone()); }
            for d in p.ancestors().take_while(|d| *d != raiz) {
                let q = self.rutas.entry(d.into()).or_insert(est);
                *q = est.max(*q);
            }
        }
        self.repos.insert(raiz.into(), Resumen { cambios, subir, bajar });
    }
    pub fn repo(&self, p: &Path) -> Option<Resumen> { self.repos.get(p).copied() }
    pub fn de(&self, p: &Path) -> Option<Estado> {
        if let Some(e) = self.rutas.get(p) { return Some(*e); }
        // De una carpeta nueva git solo nombra la carpeta: lo de dentro también es nuevo, salvo que sea otro repositorio.
        p.ancestors().take_while(|d| !self.repos.contains_key(*d)).any(|d| self.nuevas.contains(d)).then_some(Estado::Nuevo)
    }
}

/// La lectura en curso, si hay que repetirla, y cuándo terminó y cuánto tardó la última.
#[derive(Default)]
pub struct Lectura { en_curso: bool, otra: bool, repos: Vec<PathBuf>, ultima: Option<(Instant, Duration)> }

impl App {
    /// La rama de abajo y las marcas del árbol, después de algo que pudo cambiarlas.
    pub fn mirar_git(&mut self) {
        if !self.repo.0.as_os_str().is_empty() { self.mirar_repo(self.repo.0.clone()); }
        self.mirar_arbol(false);
    }
    /// Lee en otro hilo el estado de los repositorios que se ven en el árbol.
    /// Con `calma`, solo si la última lectura quedó lejos para lo que costó: con muchos repositorios se mira menos.
    pub fn mirar_arbol(&mut self, calma: bool) {
        if !self.modo_archivos || !self.barra { return; }
        let q = &mut self.lee_git;
        if q.en_curso { q.otra |= !calma; return; }
        if calma && q.ultima.is_some_and(|(t, d)| t.elapsed() < (d * 20).max(Duration::from_secs(3))) { return; }
        q.en_curso = true;
        q.repos = self.arbol.repos.clone();
        let (v, px) = (q.repos.clone(), self.proxy.clone());
        let _ = std::thread::Builder::new().name("arbol".into()).spawn(move || {
            crate::sistema::sin_prisa();
            let t = Instant::now();
            let e = Estados::leer(&v);
            let _ = px.send_event(Aviso::Estados(Box::new(e), t.elapsed()));
        });
    }
    /// Al dibujar el árbol: si se ven otros repositorios, hay que leerlos.
    pub fn arbol_al_dia(&mut self) { if self.lee_git.repos != self.arbol.repos && !self.lee_git.en_curso { self.mirar_arbol(false); } }
    pub fn llegan_estados(&mut self, e: Estados, tardo: Duration) {
        let q = &mut self.lee_git;
        q.en_curso = false;
        q.ultima = Some((Instant::now(), tardo));
        let otra = std::mem::take(&mut q.otra);
        // Si algo cambió, puede haber archivos que el árbol aún no enseña.
        if self.arbol.git != e { self.arbol.git = e; self.arbol.recargar(); self.repintar(); }
        if otra { self.mirar_arbol(false); } else { self.arbol_al_dia(); }
    }
}

pub fn color(g: &Grafico, e: Estado) -> u32 { match e { Estado::Nuevo | Estado::Agregado => g.t.verde, Estado::Cambiado => g.t.ambar, Estado::Choque => g.t.rojo } }
/// Lo que significan las marcas de una fila, en palabras.
pub fn decir(est: Option<Estado>, repo: Option<Resumen>, dir: bool, sin_guardar: bool) -> String {
    let n = |n: u32, uno: &str, varios: &str| (n > 0).then(|| format!("{n} {}", if n == 1 { uno } else { varios }));
    let mut v: Vec<String> = sin_guardar.then(|| "Sin guardar".into()).into_iter().collect();
    if let Some(r) = repo { v.extend([n(r.subir, "commit por subir", "commits por subir"), n(r.bajar, "commit por bajar", "commits por bajar"), n(r.cambios, "cambio sin commit", "cambios sin commit")].into_iter().flatten()); }
    else if let Some(e) = est {
        v.push(match (e, dir) {
            (Estado::Nuevo, false) => "Nuevo: git aún no lo sigue (untracked)", (Estado::Agregado, false) => "Agregado: listo para el commit (added)", (Estado::Cambiado, false) => "Modificado (modified)", (Estado::Choque, false) => "En conflicto (conflict)",
            (Estado::Nuevo, true) => "Tiene archivos nuevos (untracked)", (Estado::Agregado, true) => "Tiene archivos agregados (added)", (Estado::Cambiado, true) => "Tiene cambios (modified)", (Estado::Choque, true) => "Tiene conflictos (conflict)",
        }.into());
    }
    v.join(" · ")
}
/// Las marcas al final de la fila, como en VS Code. Devuelve hasta dónde puede llegar el nombre.
pub fn pintar(l: &mut Lienzo, g: &mut Grafico, (fin, cy): (f32, f32), est: Option<Estado>, repo: Option<Resumen>, dir: bool, sin_guardar: bool) -> f32 {
    let (s, base) = (g.s, cy + 4.0 * g.s);
    let mut x = fin;
    let texto = |l: &mut Lienzo, g: &mut Grafico, x: &mut f32, t: &str, c: u32| { *x -= g.ancho(t, 11.0); g.txt(l, t, *x, base, 11.0, c); *x -= 6.0 * s; };
    if let Some(r) = repo {
        if r.cambios > 0 {
            texto(l, g, &mut x, &r.cambios.to_string(), g.t.ambar);
            l.circulo(x - 0.5 * s, cy, 2.6 * s, g.t.ambar);
            x -= 9.0 * s;
        }
        if r.bajar > 0 { texto(l, g, &mut x, &format!("↓{}", r.bajar), g.t.tenue); }
        if r.subir > 0 { texto(l, g, &mut x, &format!("↑{}", r.subir), g.t.acento); }
    } else if let Some(e) = est {
        let c = color(g, e);
        if dir { l.circulo(x - 3.5 * s, cy, 2.6 * s, c); x -= 12.0 * s; }
        else { texto(l, g, &mut x, match e { Estado::Nuevo => "U", Estado::Agregado => "A", Estado::Cambiado => "M", Estado::Choque => "!" }, c); }
    }
    if sin_guardar { l.circulo(x - 3.5 * s, cy, 3.0 * s, g.t.texto); x -= 12.0 * s; }
    x
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn marcas_del_arbol() {
        let base = std::env::temp_dir().join(format!("tlu-estados-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let d = base.join("casa");
        std::fs::create_dir_all(d.join("src/ñu")).unwrap();
        let g = |a: &[&str]| assert!(std::process::Command::new("git").arg("-C").arg(&d).args(["-c", "user.name=x", "-c", "user.email=x@x", "-c", "commit.gpgsign=false"]).args(a).output().unwrap().status.success(), "{a:?}");
        let pon = |p: &str, t: &str| std::fs::write(d.join(p), t).unwrap();
        g(&["init", "-q", "-b", "main"]);
        for f in ["igual", "src/viejo", "src/ñu/con espacio"] { pon(f, "uno\n"); }
        g(&["add", "."]);
        g(&["commit", "-qm", "a"]);
        let leer = || Estados::leer(std::slice::from_ref(&d));
        // Limpio y sin remoto: nada que marcar ni que subir.
        assert_eq!(leer().repo(&d), Some(Resumen::default()));
        pon("src/ñu/con espacio", "dos\n");
        std::fs::create_dir_all(d.join("nueva/dentro")).unwrap();
        pon("nueva/dentro/x", "x");
        pon("src/suelto", "x");
        pon("listo", "x");
        g(&["add", "listo"]);
        g(&["mv", "src/viejo", "src/otro"]);
        let e = leer();
        let de = |p: &str| e.de(&d.join(p));
        assert_eq!(e.repo(&d).unwrap().cambios, 5);
        assert_eq!((de("src/ñu/con espacio"), de("src/ñu"), de("src")), (Some(Estado::Cambiado), Some(Estado::Cambiado), Some(Estado::Cambiado)));
        assert_eq!((de("nueva"), de("nueva/dentro/x"), de("src/suelto"), de("listo")), (Some(Estado::Nuevo), Some(Estado::Nuevo), Some(Estado::Nuevo), Some(Estado::Agregado)));
        assert_eq!((de("igual"), de("src/viejo"), e.de(&base)), (None, None, None));
        // Con un remoto, lo que falta subir: primero sin haber subido nunca la rama, y después con ella.
        g(&["init", "-q", "--bare", "../remoto"]);
        g(&["remote", "add", "origin", "../remoto"]);
        assert_eq!(leer().repo(&d).unwrap().subir, 1);
        g(&["push", "-q", "-u", "origin", "main"]);
        assert_eq!(leer().repo(&d).unwrap().subir, 0);
        g(&["commit", "-qam", "b"]);
        assert_eq!(leer().repo(&d).unwrap().subir, 1);
        std::fs::remove_dir_all(&base).unwrap();
    }
}
