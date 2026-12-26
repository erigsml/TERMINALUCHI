//! Lo que se puede hacer con los archivos del árbol: crear, renombrar, copiar, pegar y tirar a la papelera.
//! Nunca se pisa nada: si el nombre ya existe, se usa otro o se avisa.
use crate::app::{App, Item, Menu, Orden, Renombre};
use crate::avisos::{ARCHIVOS, Tipo};
use crate::dibujo::Formato;
use crate::terminal::Aviso;
use std::io;
use std::path::{Path, PathBuf};

/// Lo que había en el portapapeles.
pub enum Traido { Rutas(Vec<PathBuf>), #[cfg_attr(windows, allow(dead_code))] Imagen(Vec<u8>, &'static str) }

fn hay(p: &Path) -> bool { std::fs::symlink_metadata(p).is_ok() }
/// «foto.jpg», o «foto (2).jpg» si ya existe.
pub fn libre(dir: &Path, nombre: &str, carpeta: bool) -> PathBuf {
    let (base, ext) = if carpeta { (nombre, "") } else { partir(nombre) };
    std::iter::once(dir.join(nombre)).chain((2..).map(|i| dir.join(format!("{base} ({i}){ext}")))).find(|p| !hay(p)).unwrap()
}
/// Nombre y extensión con su punto. En «.env» todo es nombre.
fn partir(n: &str) -> (&str, &str) { match n.rfind('.') { Some(i) if i > 0 => n.split_at(i), _ => (n, "") } }
fn nombre_de(p: &Path) -> String { p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }

/// Copia un archivo o una carpeta entera dentro de `dir`, sin pisar nada.
fn copiar_en(p: &Path, dir: &Path) -> io::Result<PathBuf> {
    let carpeta = p.is_dir();
    if carpeta && dir.canonicalize()?.starts_with(p.canonicalize()?) { return Err(io::Error::other("una carpeta no cabe dentro de sí misma")); }
    let d = libre(dir, &nombre_de(p), carpeta);
    copiar(p, &d)?;
    Ok(d)
}
fn copiar(p: &Path, d: &Path) -> io::Result<()> {
    let m = std::fs::symlink_metadata(p)?;
    // Un enlace se copia como enlace: seguirlo podría dar vueltas sin fin.
    #[cfg(unix)]
    if m.is_symlink() { return std::os::unix::fs::symlink(std::fs::read_link(p)?, d); }
    if m.is_dir() {
        std::fs::create_dir(d)?;
        for e in std::fs::read_dir(p)? { let e = e?; copiar(&e.path(), &d.join(e.file_name()))?; }
        return Ok(());
    }
    // Leer una tubería o un dispositivo no terminaría nunca.
    if !std::fs::metadata(p)?.is_file() { return Ok(()); }
    std::fs::copy(p, d).map(drop)
}
fn pegar(t: Traido, dir: &Path) -> io::Result<Vec<PathBuf>> {
    match t {
        Traido::Rutas(v) => v.iter().map(|p| copiar_en(p, dir)).collect(),
        Traido::Imagen(b, ext) => { let d = libre(dir, &format!("imagen.{ext}"), false); io::Write::write_all(&mut std::fs::File::create_new(&d)?, &b)?; Ok(vec![d]) }
    }
}
fn nombre_valido(n: &str) -> Result<(), &'static str> {
    let malos: &[char] = if cfg!(windows) { &['/', '\\', ':', '*', '?', '"', '<', '>', '|'] } else { &['/'] };
    if n == "." || n == ".." || n.contains(malos) || n.contains(char::is_control) || cfg!(windows) && n.ends_with(['.', ' ']) { Err("Ese nombre no se puede usar") } else { Ok(()) }
}
/// Si se eligió una carpeta y algo de dentro, basta con la carpeta.
pub fn sin_repetir(v: Vec<PathBuf>) -> Vec<PathBuf> { v.iter().filter(|p| !v.iter().any(|q| q != *p && p.starts_with(q))).cloned().collect() }

impl App {
    pub fn menu_archivo(&mut self, p: PathBuf, dir: bool, arbol: bool, x: f32, y: f32) {
        let op = |t: &str, o: Orden| Item::Op(t.into(), String::new(), o, true);
        let si = |t: &str, o: Orden, ok: bool| Item::Op(t.into(), String::new(), o, ok);
        if !self.arbol.sel.contains(&p) { self.arbol.sel.clear(); }
        let v = if arbol { sin_repetir(self.arbol.elegidos(&p)) } else { vec![p.clone()] };
        let lleva = self.llevar.is_some() && p.exists();
        // Desde la foto abierta, sale como se está viendo.
        let en_vista = (!arbol).then(|| self.foco());
        let mut items = vec![];
        if v.len() > 1 {
            let n = v.len();
            items.extend([si(&format!("Copiar los {n}"), Orden::CopiarArchivo(v.clone()), lleva), op("Duplicar", Orden::Duplicar(v.clone())), Item::Sep,
                op("Copiar sus rutas", Orden::CopiarTexto(v.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join("\n"))), op("Escribir sus rutas en la terminal", Orden::Insertar(v.clone())), Item::Sep,
                op(&format!("Mover los {n} a la papelera"), Orden::Papelera(v))]);
        } else {
            let raiz = arbol && self.arbol.es_raiz(&p);
            let imagen = !dir && crate::visor::ext_imagen(&p);
            let es = |x: &str| p.extension().is_some_and(|e| e.eq_ignore_ascii_case(x));
            let svg = es("svg");
            if dir { items.extend([op("Abrir terminal aquí", Orden::TerminalEn(p.clone())), op("Abrir en el explorador", Orden::AbrirFuera(p.clone()))]); } else {
                if !imagen || svg { items.push(op("Editar aquí", Orden::Editar(p.clone()))); }
                items.extend([op("Abrir con su aplicación", Orden::AbrirFuera(p.clone())), op("Ver en el explorador", Orden::VerEnCarpeta(p.clone()))]);
                if crate::mural::es_foto(&p) { items.push(op("Usar como foto de fondo", Orden::DeFondo(p.clone()))); }
            }
            items.extend([Item::Sep, si(if dir { "Copiar carpeta" } else if svg { "Copiar SVG" } else if imagen { "Copiar imagen" } else { "Copiar archivo" }, Orden::CopiarArchivo(v.clone()), lleva)]);
            if svg { items.push(si("Copiar como imagen", Orden::Exportar(p.clone(), en_vista, Formato::Png, true), lleva)); }
            if imagen {
                if !es("png") { items.push(op("Guardar como PNG", Orden::Exportar(p.clone(), en_vista, Formato::Png, false))); }
                if !es("jpg") && !es("jpeg") { items.push(op("Guardar como JPG", Orden::Exportar(p.clone(), en_vista, Formato::Jpg, false))); }
            }
            // En un archivo, pegar y crear es en su misma carpeta.
            let en = if dir { p.clone() } else { p.parent().unwrap_or(&p).to_path_buf() };
            if arbol {
                items.push(si("Pegar aquí", Orden::PegarEn(en.clone()), self.llevar.as_ref().is_some_and(|q| q.hay())));
                if !raiz { items.push(op("Duplicar", Orden::Duplicar(v.clone()))); }
            }
            items.extend([Item::Sep, op("Copiar ruta", Orden::CopiarTexto(p.to_string_lossy().into()))]);
            if let Some(r) = self.arbol.raiz_de(&p).and_then(|r| p.strip_prefix(r).ok()).filter(|r| !r.as_os_str().is_empty()) { items.push(op("Copiar ruta desde el proyecto", Orden::CopiarTexto(r.to_string_lossy().into()))); }
            items.push(op("Escribir ruta en la terminal", Orden::Insertar(v.clone())));
            if arbol {
                items.extend([Item::Sep, op("Nuevo archivo", Orden::Nuevo(en.clone(), false)), op("Nueva carpeta", Orden::Nuevo(en, true))]);
                if !raiz { items.extend([op("Renombrar", Orden::RenombrarArchivo(p)), op("Mover a la papelera", Orden::Papelera(v))]); }
            }
        }
        self.menu = Some(Menu { x, y, items, panel: self.foco() });
        self.repintar();
    }

    pub fn avisar_archivos(&mut self, que: &str, texto: String) { self.avisar(ARCHIVOS, None, que.into(), "Archivos".into(), texto, Tipo::Termino); }
    pub fn fallo_archivos(&mut self, que: &str, por: String) { self.avisar(ARCHIVOS, None, que.into(), "Archivos".into(), por, Tipo::Error); }
    /// Lo que puede tardar va en otro hilo; al terminar, el árbol se pone al día.
    fn con_archivos(&self, que: &'static str, f: impl FnOnce() -> io::Result<Vec<PathBuf>> + Send + 'static) {
        let px = self.proxy.clone();
        std::thread::spawn(move || { let r = f(); let _ = px.send_event(Aviso::Archivos(que, r.map_err(|e| e.to_string()))); });
    }
    pub fn archivos_listos(&mut self, que: &'static str, r: Result<Vec<PathBuf>, String>) {
        self.arbol.recargar();
        self.mirar_git();
        self.mirar_memoria();
        match r { Ok(v) => self.arbol.sel = v, Err(e) => self.fallo_archivos(que, e) }
        self.repintar();
    }
    pub fn duplicar(&self, v: Vec<PathBuf>) { self.con_archivos("No se pudo duplicar", move || v.iter().map(|p| copiar_en(p, p.parent().unwrap_or(p))).collect()); }
    pub fn pegar_en(&mut self, dir: PathBuf) {
        let Some(traer) = self.llevar.as_ref().and_then(|q| q.traer()) else { return };
        self.arbol.abrir(&dir);
        self.con_archivos("No se pudo pegar", move || traer().map_or_else(|| Err(io::Error::other("Lo copiado no es un archivo ni una imagen, o ya no está")), |t| pegar(t, &dir)));
    }
    /// Archivos de otro programa soltados sobre una carpeta del árbol.
    pub fn dejar_en(&mut self, v: Vec<PathBuf>, dir: PathBuf) { self.arbol.abrir(&dir); self.con_archivos("No se pudo copiar", move || pegar(Traido::Rutas(v), &dir)); }
    pub fn a_la_papelera(&mut self, v: Vec<PathBuf>) {
        self.arbol.sel.clear();
        self.con_archivos("No se pudo mover a la papelera", move || crate::sistema::papelera(&v).map(|_| vec![]).map_err(io::Error::other));
    }
    pub fn empezar_nuevo(&mut self, dir: PathBuf, carpeta: bool) {
        self.arbol.nuevo = Some((dir.clone(), carpeta));
        self.arbol.abrir(&dir);
        self.arbol.recargar();
        self.renombra = Some((Renombre::Nuevo(dir, carpeta), String::new()));
    }
    pub fn empezar_nombre(&mut self, p: PathBuf) {
        let n = nombre_de(&p);
        let (base, ext) = if p.is_dir() { (n.as_str(), "") } else { partir(&n) };
        self.renombra = Some((Renombre::Archivo(p, ext.into()), base.into()));
    }
    pub fn crear(&mut self, dir: PathBuf, carpeta: bool, n: &str) {
        let p = dir.join(n);
        let r = nombre_valido(n).map_err(String::from).and_then(|_| {
            if hay(&p) { return Err(format!("Ya existe «{n}»")); }
            if carpeta { std::fs::create_dir(&p) } else { std::fs::File::create_new(&p).map(drop) }.map_err(|e| e.to_string())
        });
        let bien = r.is_ok();
        self.archivos_listos("No se pudo crear", r.map(|_| vec![p.clone()]));
        if bien && !carpeta { self.ver_archivo(p, None, true); }
    }
    pub fn renombrar(&mut self, p: PathBuf, n: &str) {
        if n == nombre_de(&p) { return; }
        let d = p.with_file_name(n);
        let r = nombre_valido(n).map_err(String::from).and_then(|_| {
            // En Windows, cambiar solo las mayúsculas da con el mismo archivo.
            if hay(&d) && !(cfg!(windows) && n.to_lowercase() == nombre_de(&p).to_lowercase()) { return Err(format!("Ya existe «{n}»")); }
            std::fs::rename(&p, &d).map_err(|e| e.to_string())
        });
        if r.is_ok() {
            // Lo que estaba abierto sigue abierto, con su nombre nuevo.
            for q in self.paneles.values_mut() {
                let Some(v) = q.vista.as_mut() else { continue };
                let Ok(resto) = v.ruta.strip_prefix(&p) else { continue };
                v.ruta = if resto.as_os_str().is_empty() { d.clone() } else { d.join(resto) };
                q.nombre = v.nombre();
            }
            self.arbol.mudar(&p, &d);
            self.guardar();
        }
        self.archivos_listos("No se pudo renombrar", r.map(|_| vec![d]));
    }
    pub fn de_fondo(&mut self, p: &Path) { self.poner_foto(p); self.repintar(); }
    /// Otra terminal en la misma carpeta y con la misma shell.
    pub fn duplicable(&self, i: usize) -> bool { self.pestanas.get(i).and_then(|p| self.paneles.get(&p.foco)).is_some_and(|p| p.vista.is_none() && p.charla.is_none() && p.propia.is_none()) }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn nada_se_pisa() {
        let d = std::env::temp_dir().join(format!("tlu-gestor-{}", std::process::id()));
        std::fs::create_dir_all(d.join("a/b")).unwrap();
        std::fs::write(d.join("foto.jpg"), "1").unwrap();
        std::fs::write(d.join("a/b/x"), "2").unwrap();
        let n = |p: io::Result<PathBuf>| nombre_de(&p.unwrap());
        assert_eq!(n(copiar_en(&d.join("foto.jpg"), &d)), "foto (2).jpg");
        assert_eq!(n(copiar_en(&d.join("foto.jpg"), &d)), "foto (3).jpg");
        assert_eq!(n(copiar_en(&d.join("a"), &d)), "a (2)");
        assert_eq!(std::fs::read_to_string(d.join("a (2)/b/x")).unwrap(), "2");
        // Dentro de sí misma no acabaría nunca.
        assert!(copiar_en(&d.join("a"), &d.join("a/b")).is_err());
        assert_eq!(pegar(Traido::Imagen(vec![1], "png"), &d).unwrap(), [d.join("imagen.png")]);
        assert_eq!(pegar(Traido::Imagen(vec![2], "png"), &d).unwrap(), [d.join("imagen (2).png")]);
        assert_eq!(std::fs::read(d.join("imagen.png")).unwrap(), [1]);
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn nombres() {
        assert_eq!((partir("a.tar.gz"), partir(".env"), partir("LEEME")), (("a.tar", ".gz"), (".env", ""), ("LEEME", "")));
        assert!(nombre_valido("hola ñ.txt").is_ok() && ["..", "a/b", "a\nb"].iter().all(|n| nombre_valido(n).is_err()));
        let v = |x: &[&str]| x.iter().map(PathBuf::from).collect::<Vec<_>>();
        assert_eq!(sin_repetir(v(&["/a", "/a/b", "/ab", "/c/d"])), v(&["/a", "/ab", "/c/d"]));
    }
}
