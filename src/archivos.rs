//! Árbol de carpetas de la barra izquierda.
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub struct Fila { pub ruta: PathBuf, pub nombre: String, pub dir: bool, pub prof: u16 }
#[derive(Default)]
pub struct Arbol {
    pub raiz: PathBuf,
    /// Carpetas de un espacio de trabajo; vacío si solo se mira `raiz`.
    raices: Vec<PathBuf>,
    abiertos: HashSet<PathBuf>, pub filas: Vec<Fila>,
    /// Los elegidos con Ctrl o Mayús.
    pub sel: Vec<PathBuf>,
    /// Desde dónde se elige un tramo.
    ancla: Option<PathBuf>,
    /// Se está escribiendo el nombre de algo nuevo: en qué carpeta y si es otra carpeta.
    pub nuevo: Option<(PathBuf, bool)>,
    /// Los repositorios de git a la vista, contando el que contiene a la carpeta de arriba.
    pub repos: Vec<PathBuf>,
    pub git: crate::estados::Estados,
}

impl Arbol {
    pub fn ir(&mut self, raiz: &Path) {
        if self.raiz != raiz || !self.raices.is_empty() { self.raices.clear(); self.raiz = raiz.into(); self.abiertos.insert(raiz.into()); self.recargar(); }
    }
    /// Varias carpetas a la vez, como un «workspace» de VS Code. `raiz` pasa a ser su nombre.
    /// La que contiene `en` sale desplegada.
    pub fn ir_varias(&mut self, nombre: &str, v: &[PathBuf], en: &Path) {
        if self.raiz == Path::new(nombre) && self.raices == v { return; }
        self.raiz = nombre.into();
        self.raices = v.to_vec();
        if let Some(r) = v.iter().filter(|r| en.starts_with(r)).max_by_key(|r| r.as_os_str().len()) { self.abiertos.insert(r.clone()); }
        self.recargar();
    }
    /// La raíz a la que pertenece un archivo.
    pub fn raiz_de(&self, p: &Path) -> Option<&Path> { self.filas.iter().filter(|f| f.prof == 0 && p.starts_with(&f.ruta)).map(|f| f.ruta.as_path()).max_by_key(|r| r.as_os_str().len()) }
    pub fn abrir(&mut self, p: &Path) { self.abiertos.insert(p.into()); }
    pub fn es_raiz(&self, p: &Path) -> bool { self.filas.iter().any(|f| f.prof == 0 && f.ruta == p) }
    /// Una carpeta cambió de nombre: sigue desplegada, y lo de dentro también.
    pub fn mudar(&mut self, de: &Path, a: &Path) {
        self.abiertos = self.abiertos.drain().map(|p| match p.strip_prefix(de) { Ok(r) if r.as_os_str().is_empty() => a.into(), Ok(r) => a.join(r), Err(_) => p }).collect();
    }
    /// Clic con Ctrl (suma o quita) o con Mayús (todo el tramo).
    pub fn elegir(&mut self, p: &Path, tramo: bool) {
        if self.es_raiz(p) { return; }
        let pos = |q: &Path| self.filas.iter().position(|f| f.ruta == q);
        if let (true, Some(b)) = (tramo, pos(p)) {
            let a = self.ancla.as_deref().and_then(pos).unwrap_or(b);
            self.sel = self.filas[a.min(b)..=a.max(b)].iter().filter(|f| f.prof > 0).map(|f| f.ruta.clone()).collect();
            return;
        }
        self.ancla = Some(p.into());
        if let Some(i) = self.sel.iter().position(|q| q == p) { self.sel.remove(i); } else { self.sel.push(p.into()); }
    }
    pub fn soltar_eleccion(&mut self, p: &Path) { self.sel.clear(); self.ancla = Some(p.into()); }
    /// Todos los elegidos si `p` es uno de ellos; si no, solo `p`.
    pub fn elegidos(&self, p: &Path) -> Vec<PathBuf> {
        if !self.sel.iter().any(|q| q == p) { return vec![p.into()]; }
        self.filas.iter().filter(|f| self.sel.contains(&f.ruta)).map(|f| f.ruta.clone()).collect()
    }
    pub fn abierto(&self, p: &Path) -> bool { self.abiertos.contains(p) }
    pub fn alternar(&mut self, p: &Path) {
        if !self.abiertos.remove(p) { self.abiertos.insert(p.into()); }
        self.recargar();
    }
    pub fn recargar(&mut self) {
        self.filas.clear();
        // Cada raíz es una fila que se puede plegar, con sus archivos dentro.
        let raices = if self.raices.is_empty() { vec![self.raiz.clone()] } else { self.raices.clone() };
        for r in raices {
            let abrir = self.abiertos.contains(&r);
            self.filas.push(Fila { nombre: if r == crate::config::home() { "~".into() } else { r.file_name().map(|n| n.to_string_lossy().into()).unwrap_or_else(|| "/".into()) }, ruta: r.clone(), dir: true, prof: 0 });
            if abrir { self.leer(&r, 1); }
        }
        self.repos = self.filas.iter().filter(|f| f.dir && f.ruta.join(".git").exists()).map(|f| f.ruta.clone()).collect();
        for r in self.filas.iter().filter(|f| f.prof == 0) { if let Some(d) = r.ruta.ancestors().find(|d| d.join(".git").exists()) { if !self.repos.iter().any(|x| x == d) { self.repos.push(d.into()); } } }
        let f = &self.filas;
        self.sel.retain(|p| f.iter().any(|f| f.ruta == *p));
    }
    fn leer(&mut self, d: &Path, prof: u16) {
        // Una fila sin nombre, donde se escribe el de lo nuevo.
        if let Some((_, dir)) = self.nuevo.as_ref().filter(|n| n.0 == d) { let dir = *dir; self.filas.push(Fila { ruta: PathBuf::new(), nombre: String::new(), dir, prof }); }
        let Ok(rd) = std::fs::read_dir(d) else { return };
        let mut v: Vec<(bool, String, PathBuf)> = rd.flatten().take(3000).filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            if n == ".git" { return None; }
            let p = e.path();
            Some((p.is_dir(), n, p))
        }).collect();
        // Carpetas primero, ocultos al final, sin distinguir mayúsculas.
        v.sort_by_cached_key(|(dir, n, _)| (!dir, n.starts_with('.'), n.to_lowercase()));
        for (dir, nombre, ruta) in v {
            let abrir = dir && prof < 12 && self.abiertos.contains(&ruta);
            self.filas.push(Fila { ruta: ruta.clone(), nombre, dir, prof });
            if abrir { self.leer(&ruta, prof + 1); }
        }
    }
}
