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
}

impl Arbol {
    pub fn ir(&mut self, raiz: &Path) {
        if self.raiz != raiz || !self.raices.is_empty() { self.raices.clear(); self.raiz = raiz.into(); self.abiertos.insert(raiz.into()); self.recargar(); }
    }
    /// Varias carpetas a la vez, como un «workspace» de VS Code. `raiz` pasa a ser su nombre.
    pub fn ir_varias(&mut self, nombre: &str, v: &[PathBuf]) {
        if self.raiz != Path::new(nombre) || self.raices != v { self.raiz = nombre.into(); self.raices = v.to_vec(); self.recargar(); }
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
    }
    fn leer(&mut self, d: &Path, prof: u16) {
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
