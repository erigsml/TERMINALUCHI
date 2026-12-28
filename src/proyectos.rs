//! Proyectos: varias carpetas que se trabajan juntas, con el color de su marca. Aquí están el diálogo
//! para crearlos y editarlos y la forma de reconocer a cuál pertenece una carpeta.
use crate::agentes::{AGENTES, CLAUDE};
use crate::app::{Accion, App, COLORES, Grupo, corta};
use crate::config::home;
use crate::espacios::{self, Espacio};
use crate::iconos::Icono;
use crate::interfaz::Grafico;
use crate::lienzo::{Lienzo, mezclar};
use crate::terminal::Aviso;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use winit::keyboard::{Key, NamedKey};

pub struct Editor {
    /// Archivo que se está editando; `None` si el proyecto es nuevo.
    original: Option<Espacio>,
    grupo: Option<u32>,
    nombre: String,
    filtro: String,
    en_filtro: bool,
    base: PathBuf,
    subcarpetas: Vec<PathBuf>,
    /// La primera es la principal: ahí se abre el agente.
    elegidas: Vec<PathBuf>,
    logo: Option<u32>,
    color: Option<u32>,
    agente: Option<u8>,
    desliza: i32,
    error: &'static str,
}
impl Editor {
    /// Desde cero: si no se eligió ninguna carpeta, se crea una con el nombre del proyecto. Todo lo que
    /// nazca dentro ya es suyo.
    fn madre(&self) -> Option<PathBuf> {
        let n = nombre_carpeta(&self.nombre);
        (self.original.is_none() && self.grupo.is_none() && self.elegidas.is_empty() && !n.is_empty()).then(|| self.base.join(n))
    }
}
/// «Mi tienda ñ» → `mi-tienda-ñ`: sin nada que moleste en una ruta, tampoco en Windows.
fn nombre_carpeta(s: &str) -> String {
    let v: String = s.trim().to_lowercase().chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { '-' }).collect();
    v.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-")
}
#[derive(Clone, Debug, PartialEq)]
pub enum Toque { Campo(bool), Carpeta(PathBuf), Principal(PathBuf), Entrar(PathBuf), Subir, Color(Option<u32>), Agente(Option<u8>), Guardar, Cancelar }

fn listar(d: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir() && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.') || n == "node_modules")).collect();
    v.sort_by_cached_key(|p| p.to_string_lossy().to_lowercase());
    v
}
fn llano(s: &str) -> String { s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect() }

/// Color dominante y vivo de una imagen; ignora blancos, negros y grises.
fn dominante(px: impl Iterator<Item = [u8; 4]>) -> Option<u32> {
    let mut b = [[0f32; 4]; 24];
    let mut total = 0f32;
    for [r, g, a, al] in px.map(|p| [p[0] as f32, p[1] as f32, p[2] as f32, p[3] as f32]) {
        if al < 128.0 { continue; }
        total += 1.0;
        let (mx, mn) = (r.max(g).max(a), r.min(g).min(a));
        let (d, sat) = (mx - mn, if mx > 0.0 { (mx - mn) / mx } else { 0.0 });
        if sat < 0.3 || mx < 50.0 { continue; }
        let h = if mx == r { ((g - a) / d).rem_euclid(6.0) } else if mx == g { (a - r) / d + 2.0 } else { (r - g) / d + 4.0 };
        let q = &mut b[(h * 4.0) as usize % 24];
        let w = sat * mx / 255.0;
        q[0] += r * w; q[1] += g * w; q[2] += a * w; q[3] += w;
    }
    let m = b.iter().max_by(|x, y| x[3].total_cmp(&y[3]))?;
    if m[3] < total * 0.02 || m[3] <= 0.0 { return None; }
    let c = |i: usize| (m[i] / m[3]).round() as u32;
    Some(c(0) << 16 | c(1) << 8 | c(2))
}
/// Aclara los colores muy oscuros para que se distingan sobre el fondo.
fn visible(mut c: u32) -> u32 {
    for _ in 0..12 {
        let l = (c >> 16 & 255) * 30 + (c >> 8 & 255) * 59 + (c & 255) * 11;
        if l >= 9500 { break; }
        c = mezclar(c, 0xffffff, 28);
    }
    c
}
/// Busca el logo de una carpeta y saca su color.
fn color_de(d: &Path) -> Option<u32> {
    let mut v: Vec<(u32, PathBuf)> = vec![];
    for s in ["", "public", "assets", "src/assets", "static", "app", "src/app", "src", "assets/images", "src/assets/logos", "src/assets/images", "public/images", "img", "resources"] {
        for e in std::fs::read_dir(d.join(s)).into_iter().flatten().flatten().take(400) {
            let p = e.path();
            let n = e.file_name().to_string_lossy().to_lowercase();
            if !matches!(p.extension().and_then(|e| e.to_str()), Some("png" | "svg" | "webp" | "jpg" | "jpeg" | "ico")) { continue; }
            let base = if n.contains("logo") { 0 } else if n.contains("favicon") { 1 } else if n.starts_with("icon.") || n.contains("app-icon") || n.contains("apple-touch") { 2 } else { continue };
            // Las variantes en un solo tono no dicen nada de la marca.
            let resta = if ["white", "blanco", "mono", "dark", "oscuro", "black", "negro", "google", "chatgpt", "facebook", "vite", "react", "angular"].iter().any(|x| n.contains(x)) { 5 } else { 0 };
            v.push((base + resta, p));
        }
    }
    v.sort();
    v.iter().filter(|x| x.0 < 8 && std::fs::metadata(&x.1).is_ok_and(|m| m.len() < 8_000_000)).take(6).find_map(|(_, p)| {
        if p.extension().is_some_and(|e| e == "svg") {
            let b = std::fs::read(p).ok()?;
            let t = resvg::usvg::Tree::from_data(&b, &Default::default(), &Default::default()).ok()?;
            let mut m = resvg::tiny_skia::Pixmap::new(64, 64)?;
            let e = 64.0 / t.size().width().max(t.size().height());
            resvg::render(&t, resvg::tiny_skia::Transform::from_scale(e, e), &mut m.as_mut());
            dominante(m.pixels().iter().map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }))
        } else {
            let i = image::ImageReader::open(p).ok()?.with_guessed_format().ok()?.decode().ok()?.thumbnail(64, 64).into_rgba8();
            dominante(i.pixels().map(|p| p.0))
        }
    }).map(visible)
}
/// El color que más se repite entre las carpetas del proyecto; si empatan, gana la primera.
fn color_marca(v: &[PathBuf]) -> Option<u32> {
    let c: Vec<u32> = v.iter().filter_map(|d| color_de(d)).collect();
    let cerca = |a: u32, b: u32| [16, 8, 0].iter().map(|s| ((a >> s & 255) as i32 - (b >> s & 255) as i32).abs()).sum::<i32>() < 90;
    let votos = |x: u32| c.iter().filter(|y| cerca(x, **y)).count();
    c.iter().copied().reduce(|a, b| if votos(b) > votos(a) { b } else { a })
}
fn archivo() -> PathBuf { crate::config::dir_cache().join("marcas.json") }
pub fn guardadas() -> HashMap<String, u32> { std::fs::read(archivo()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }

pub fn color_grupo(g: &Grupo) -> u32 { g.tono.unwrap_or(COLORES[g.color as usize % COLORES.len()]) }

impl App {
    /// Lee los proyectos y, en otro hilo, el color de los que aún no lo tienen.
    pub fn cargar_proyectos(&mut self) {
        self.espacios = espacios::todos();
        self.contar_proyectos();
        let faltan: Vec<(String, Vec<PathBuf>)> = self.espacios.iter().filter(|e| e.tono.is_none() && !self.marcas.contains_key(&e.nombre)).map(|e| (e.nombre.clone(), e.carpetas())).collect();
        if faltan.is_empty() { return; }
        let p = self.proxy.clone();
        let _ = std::thread::Builder::new().name("marcas".into()).spawn(move || { let v = faltan.into_iter().filter_map(|(n, c)| Some((n, color_marca(&c)?))).collect(); let _ = p.send_event(Aviso::Marcas(v)); });
    }
    /// La memoria se reparte por proyectos: ganan los abiertos, como en `proyecto_de`.
    pub fn contar_proyectos(&self) { crate::memoria::conocer(self.espacios.iter().map(|e| (e.nombre.clone(), e.carpetas())).chain(self.grupos.iter().filter(|g| !g.carpetas.is_empty()).map(|g| (g.nombre.clone(), g.carpetas.clone()))).collect()); }
    pub fn llegan_marcas(&mut self, v: Vec<(String, u32)>) {
        for (n, c) in v {
            if n.is_empty() { if let Some(e) = &mut self.editor { e.logo = Some(c); } continue; }
            for g in self.grupos.iter_mut().filter(|g| g.nombre == n && !g.carpetas.is_empty() && g.tono.is_none()) { g.tono = Some(c); }
            self.marcas.insert(n, c);
        }
        let _ = std::fs::create_dir_all(crate::config::dir_cache());
        let _ = std::fs::write(archivo(), serde_json::to_vec(&self.marcas).unwrap_or_default());
        self.repintar();
    }
    pub fn color_espacio(&self, e: &Espacio) -> u32 { e.tono.or_else(|| self.marcas.get(&e.nombre).copied()).unwrap_or(COLORES[e.color.unwrap_or(0) as usize % COLORES.len()]) }
    /// A qué proyecto pertenece una carpeta. Si está en varios, gana la ruta más específica.
    pub fn proyecto_de(&self, d: &Path) -> Option<(String, u32)> {
        let g = self.grupos.iter().flat_map(|g| g.carpetas.iter().map(move |c| (c, g))).filter(|(c, _)| crate::shell::contiene(c, d)).max_by_key(|(c, _)| c.as_os_str().len()).map(|(_, g)| (g.nombre.clone(), color_grupo(g)));
        g.or_else(|| self.espacios.iter().flat_map(|e| e.carpetas().into_iter().map(move |c| (c, e))).filter(|(c, _)| crate::shell::contiene(c, d)).max_by_key(|(c, _)| c.as_os_str().len()).map(|(_, e)| (e.nombre.clone(), self.color_espacio(e))))
    }

    /// Todas las carpetas del proyecto de esta, empezando por la principal. Vacío si no es de ninguno.
    pub fn carpetas_de(&self, d: &Path) -> Vec<PathBuf> {
        let de = |v: &[PathBuf]| v.iter().filter(|c| crate::shell::contiene(c, d)).map(|c| c.as_os_str().len()).max();
        self.grupos.iter().map(|g| g.carpetas.clone()).filter_map(|v| Some((de(&v)?, v))).max_by_key(|q| q.0).or_else(|| self.espacios.iter().map(|e| e.carpetas()).filter_map(|v| Some((de(&v)?, v))).max_by_key(|q| q.0)).map(|q| q.1).unwrap_or_default()
    }
    pub fn editar_proyecto(&mut self, original: Option<Espacio>, grupo: Option<u32>) {
        self.menu = None;
        let c = self.cwd(self.foco());
        // Se empieza donde están los proyectos hermanos.
        let elegidas = match (&original, grupo.and_then(|g| self.grupos.iter().find(|x| x.id == g))) {
            (Some(e), _) => e.carpetas(),
            (_, Some(g)) if !g.carpetas.is_empty() => g.carpetas.clone(),
            (_, Some(g)) => { let mut v: Vec<PathBuf> = vec![]; for p in self.pestanas.iter().filter(|p| p.grupo == Some(g.id)) { for i in p.todas() { let c = self.cwd(i); if !v.contains(&c) { v.push(c); } } } v }
            _ => vec![],
        };
        let base = elegidas.first().and_then(|p| p.parent()).map(PathBuf::from).unwrap_or_else(|| if c.join(".git").exists() || c.join("package.json").exists() { c.parent().unwrap_or(&c).into() } else if c == home() && home().join("Github").is_dir() { home().join("Github") } else { c });
        let g = grupo.and_then(|g| self.grupos.iter().find(|x| x.id == g));
        let nombre = original.as_ref().map(|e| e.nombre.clone()).or(g.map(|g| g.nombre.clone())).unwrap_or_default();
        let color = original.as_ref().and_then(|e| e.tono).or(g.map(color_grupo).filter(|_| original.is_none()));
        let agente = match &original { Some(e) => e.principal.orden.as_deref().and_then(|o| AGENTES.iter().position(|a| a.bins.iter().any(|b| o.split(' ').next() == Some(b)))).map(|i| i as u8), None => Some(CLAUDE) };
        self.editor = Some(Editor { original, grupo, nombre, filtro: String::new(), en_filtro: false, subcarpetas: listar(&base), base, elegidas, logo: None, color, agente, desliza: 0, error: "" });
        self.buscar_logo();
        self.repintar();
    }
    fn buscar_logo(&mut self) {
        let Some(e) = &mut self.editor else { return };
        let v = e.elegidas.clone();
        e.logo = None;
        if v.is_empty() { return; }
        let p = self.proxy.clone();
        let _ = std::thread::Builder::new().name("logo".into()).spawn(move || if let Some(c) = color_marca(&v) { let _ = p.send_event(Aviso::Marcas(vec![(String::new(), c)])); });
    }
    pub fn tocar_editor(&mut self, q: Toque) {
        let Some(e) = &mut self.editor else { return };
        e.error = "";
        match q {
            Toque::Campo(f) => e.en_filtro = f,
            Toque::Carpeta(p) => { if e.elegidas.contains(&p) { e.elegidas.retain(|x| *x != p); } else { e.elegidas.push(p); } self.buscar_logo(); }
            Toque::Principal(p) => { e.elegidas.retain(|x| *x != p); e.elegidas.insert(0, p); }
            Toque::Entrar(p) => { e.subcarpetas = listar(&p); e.base = p; e.filtro.clear(); e.desliza = 0; }
            Toque::Subir => if let Some(p) = e.base.parent().map(PathBuf::from) { e.subcarpetas = listar(&p); e.base = p; e.filtro.clear(); e.desliza = 0; },
            Toque::Color(c) => e.color = c,
            Toque::Agente(a) => e.agente = a,
            Toque::Cancelar => self.editor = None,
            Toque::Guardar => self.guardar_proyecto(),
        }
        self.repintar();
    }
    fn guardar_proyecto(&mut self) {
        let Some(e) = &mut self.editor else { return };
        let nombre = e.nombre.trim().to_string();
        if nombre.is_empty() { e.error = "Ponle un nombre"; e.en_filtro = false; return; }
        let madre = e.madre();
        if e.elegidas.is_empty() && madre.is_none() { e.error = "Elige al menos una carpeta"; return; }
        let antes = e.original.as_ref().map(|o| o.nombre.clone());
        if antes.as_deref() != Some(&nombre) && espacios::todos().iter().any(|x| x.nombre.to_lowercase() == nombre.to_lowercase()) { e.error = "Ya hay un proyecto con ese nombre"; return; }
        if let Some(d) = madre {
            if std::fs::create_dir_all(&d).is_err() { e.error = "No se pudo crear la carpeta ahí"; return; }
            e.elegidas = vec![d];
        }
        let tono = e.color.or(e.logo);
        let orden = e.agente.map(|a| AGENTES[a as usize].bins[0]);
        let r = espacios::escribir(e.original.as_ref(), &nombre, tono, orden, &e.elegidas);
        if r.is_err() { e.error = "No se pudo guardar"; return; }
        let (nuevo, grupo, carpetas) = (e.original.is_none(), e.grupo, e.elegidas.clone());
        self.editor = None;
        self.cargar_proyectos();
        // Si ya está abierto, se actualiza ahí mismo.
        let abierto = self.grupos.iter_mut().find(|g| Some(g.id) == grupo || !g.carpetas.is_empty() && antes.as_deref() == Some(&g.nombre));
        if let Some(g) = abierto {
            g.nombre = nombre.clone();
            g.carpetas = carpetas;
            if tono.is_some() { g.tono = tono; }
            self.guardar();
        } else if nuevo { if let Some(x) = self.espacios.iter().find(|x| x.nombre == nombre).cloned() {
            // Desde un chat se sigue en el chat, ya dentro del proyecto.
            let id = self.foco();
            if self.panel().is_some_and(|p| p.charla.is_some()) { self.chat_en(id, x.principal.carpeta); } else { self.abrir_espacio(x); }
        } }
    }
    pub fn teclear_editor(&mut self, k: &Key, texto: Option<&str>, control: bool) {
        match k {
            Key::Named(NamedKey::Escape) => { self.tocar_editor(Toque::Cancelar); return; }
            Key::Named(NamedKey::Enter) => { self.tocar_editor(Toque::Guardar); return; }
            _ => {}
        }
        let pega = (control && matches!(k, Key::Character(c) if c.to_lowercase() == "v")).then(|| self.portapapeles.as_mut().and_then(|c| c.get_contents().ok())).flatten();
        let Some(e) = &mut self.editor else { return };
        e.error = "";
        if *k == Key::Named(NamedKey::Tab) { e.en_filtro = !e.en_filtro; }
        else {
            let v = if e.en_filtro { &mut e.filtro } else { &mut e.nombre };
            if *k == Key::Named(NamedKey::Backspace) { if control { v.clear(); } else { v.pop(); } }
            else if let Some(t) = pega.as_deref().or(texto.filter(|_| !control)) { v.extend(t.chars().filter(|c| !c.is_control()).take(80)); }
            e.desliza = 0;
        }
        self.repintar();
    }
    pub fn girar_editor(&mut self, lineas: f32) { if let Some(e) = &mut self.editor { e.desliza = (e.desliza - lineas.round() as i32).max(0); } self.repintar(); }

    pub fn pintar_editor(&mut self, l: &mut Lienzo, g: &mut Grafico) {
        let casa = home();
        let Some(e) = &mut self.editor else { return };
        let t = g.t;
        let toca = |q: Toque| Accion::Editor(q);
        l.rect_a(0, 0, l.w, l.h, 0, 130);
        g.zona((0, 0, l.w, l.h), Accion::Nada);
        let w = g.p(540.0).min(l.w - g.p(24.0));
        let h = g.p(560.0).min(l.h - g.p(24.0));
        let (x, y) = ((l.w - w) / 2, (l.h - h) / 2);
        crate::avisos::caja(l, g, (x, y, w, h));
        let m = g.p(20.0);
        let (ix, iw) = (x + m, w - 2 * m);
        let fondo = mezclar(t.fondo, t.texto, 18);
        let tono = e.color.or(e.logo).unwrap_or(t.acento);
        l.redondo(ix, y + g.p(20.0), g.p(14.0), g.p(14.0), 4.0 * g.s, tono, 255);
        g.txt_b(l, if e.original.is_some() { "Editar proyecto" } else { "Nuevo proyecto" }, (ix + g.p(23.0)) as f32, (y + g.p(32.0)) as f32, 15.0, t.texto);
        let hb = g.p(32.0);
        let campo = |l: &mut Lienzo, g: &mut Grafico, r: (i32, i32, i32, i32), v: &str, vacio: &str, foco: bool, f: bool| {
            g.zona(r, toca(Toque::Campo(f)));
            l.redondo(r.0, r.1, r.2, r.3, 7.0 * g.s, t.fondo, 255);
            l.borde(r.0, r.1, r.2, r.3, 7.0 * g.s, if foco { t.acento } else { t.linea }, 255);
            let (tx, by, max) = ((r.0 + g.p(11.0)) as f32, (r.1 + r.3 / 2) as f32 + 4.4 * g.s, (r.2 - g.p(24.0)) as f32);
            if v.is_empty() { g.txt_max(l, vacio, tx, by, 12.5, max, t.apagado); } else { g.txt_max(l, v, tx, by, 12.5, max, t.texto); }
            if foco { let a = g.ancho(v, 12.5).min(max); l.rect((tx + a + 1.0) as i32, r.1 + g.p(9.0), g.p(1.0).max(1), r.3 - g.p(18.0), t.acento); }
        };
        let mut cy = y + g.p(48.0);
        campo(l, g, (ix, cy, iw, hb), &e.nombre, "Nombre, por ejemplo Mi tienda", !e.en_filtro, false);
        cy += hb + g.p(16.0);
        // Color: primero el que sale del logo.
        g.txt(l, "Color", ix as f32, (cy + g.p(15.0)) as f32, 12.0, t.tenue);
        let mut bx = ix + g.p(52.0);
        let s = if e.logo.is_some() { "De su logo" } else { "Automático" };
        let an = g.ancho(s, 11.5) as i32 + g.p(34.0);
        let r = (bx, cy, an, g.p(23.0));
        let en = g.zona(r, toca(Toque::Color(None)));
        if en || e.color.is_none() { l.redondo(r.0, r.1, r.2, r.3, 6.0 * g.s, t.activo, 255); }
        l.circulo((bx + g.p(13.0)) as f32, (cy + r.3 / 2) as f32, 5.5 * g.s, e.logo.unwrap_or(t.apagado));
        g.txt(l, s, (bx + g.p(24.0)) as f32, (cy + g.p(15.5)) as f32, 11.5, if e.color.is_none() { t.texto } else { t.tenue });
        bx += an + g.p(8.0);
        for c in COLORES {
            let q = g.p(24.0);
            let en = g.zona((bx, cy, q, q), toca(Toque::Color(Some(c))));
            let (ox, oy) = ((bx + q / 2) as f32, (cy + g.p(11.5)) as f32);
            if en || e.color == Some(c) { l.circulo(ox, oy, 9.0 * g.s, t.texto); l.circulo(ox, oy, 7.5 * g.s, fondo); }
            l.circulo(ox, oy, 6.0 * g.s, c);
            bx += q + g.p(2.0);
        }
        cy += g.p(23.0) + g.p(16.0);
        // Con qué se abre.
        g.txt(l, "Abrir", ix as f32, (cy + g.p(16.0)) as f32, 12.0, t.tenue);
        let mut bx = ix + g.p(52.0);
        for a in self.instalados.iter().map(|a| Some(*a)).chain([None]) {
            let (n, i, c) = match a { Some(a) => { let a = &AGENTES[a as usize]; (a.nombre, a.icono, a.color) } None => ("Solo terminales", Icono::Terminal, t.tenue) };
            let an = g.ancho(n, 11.5) as i32 + g.p(35.0);
            if bx + an > ix + iw { break; }
            let en = g.zona((bx, cy, an, g.p(25.0)), toca(Toque::Agente(a)));
            if en || e.agente == a { l.redondo(bx, cy, an, g.p(25.0), 6.0 * g.s, if e.agente == a { t.activo } else { t.sobre }, 255); }
            g.icono(l, i, (bx + g.p(14.0)) as f32, (cy + g.p(12.5)) as f32, 13.0, c);
            g.txt(l, n, (bx + g.p(25.0)) as f32, (cy + g.p(16.5)) as f32, 11.5, if e.agente == a { t.texto } else { t.tenue });
            bx += an + g.p(4.0);
        }
        cy += g.p(25.0) + g.p(14.0);
        // Carpetas.
        l.rect(x + 1, cy, w - 2, 1, t.linea);
        cy += g.p(12.0);
        let q = g.p(30.0);
        g.boton(l, Icono::Volver, (ix, cy, q, q), 14.0, false, toca(Toque::Subir));
        let ruta = |p: &Path| p.strip_prefix(&casa).map(|r| if r.as_os_str().is_empty() { "~".into() } else { format!("~/{}", r.display()) }).unwrap_or_else(|_| p.display().to_string());
        campo(l, g, (ix + q + g.p(6.0), cy, iw - q - g.p(6.0), q), &e.filtro, &format!("Buscar carpetas en {}", ruta(&e.base)), e.en_filtro, true);
        cy += q + g.p(6.0);
        let pie = y + h - g.p(54.0);
        let hf = g.p(29.0);
        // Arriba las elegidas, luego las que se parecen al nombre y al final el resto.
        let (f, n) = (llano(&e.filtro), llano(&e.nombre));
        let mut v: Vec<(u8, &PathBuf)> = e.elegidas.iter().map(|p| (0, p)).collect();
        for p in e.subcarpetas.iter().filter(|p| !e.elegidas.contains(p)) {
            let k = llano(&corta(p));
            if !f.is_empty() && !k.contains(&f) { continue; }
            v.push((if n.len() >= 2 && k.contains(&n) { 1 } else { 2 }, p));
        }
        v.sort_by_key(|x| x.0);
        // La que se va a crear va primero y ya marcada.
        if let Some(d) = e.madre() {
            let oy = cy + hf / 2;
            l.redondo(x + g.p(12.0), cy, w - g.p(24.0), hf, 6.0 * g.s, mezclar(fondo, tono, 50), 255);
            g.icono(l, if d.is_dir() { Icono::Carpeta } else { Icono::Mas }, (x + g.p(28.0)) as f32, oy as f32, 13.0, tono);
            let q = if d.is_dir() { format!("Usar {}, que ya existe", ruta(&d)) } else { format!("Crear la carpeta {}", ruta(&d)) };
            let der = (x + w - g.p(24.0)) as f32;
            let nota = if g.ancho(&q, 12.5) < (w - g.p(230.0)) as f32 { g.der(l, "o elige las que ya tienes", der, oy as f32 + 4.0 * g.s, 11.0, t.tenue) } else { 0.0 };
            let tx = (x + g.p(42.0)) as f32;
            g.txt_max(l, &q, tx, oy as f32 + 4.3 * g.s, 12.5, der - nota - tx - 8.0 * g.s, t.texto);
            cy += hf + g.p(4.0);
        }
        let caben = ((pie - cy) / hf).max(1);
        e.desliza = e.desliza.min((v.len() as i32 - caben).max(0));
        for (i, (_, p)) in v.iter().skip(e.desliza as usize).take(caben as usize).enumerate() {
            let r = (x + g.p(12.0), cy + i as i32 * hf, w - g.p(24.0), hf);
            let si = e.elegidas.contains(p);
            let en = g.zona(r, toca(Toque::Carpeta((*p).clone())));
            if en { l.redondo(r.0, r.1, r.2, r.3, 6.0 * g.s, t.activo, 255); }
            let (oy, q) = (r.1 + hf / 2, g.p(15.0));
            let kx = r.0 + g.p(9.0);
            if si { l.redondo(kx, oy - q / 2, q, q, 4.0 * g.s, tono, 255); g.icono(l, Icono::Visto, (kx + q / 2) as f32, oy as f32, 11.0, t.fondo); }
            else { l.borde(kx, oy - q / 2, q, q, 4.0 * g.s, t.apagado, 255); }
            g.icono(l, Icono::Carpeta, (r.0 + g.p(39.0)) as f32, oy as f32, 13.0, if si { tono } else { t.tenue });
            let mut der = r.0 + r.2 - g.p(6.0);
            if !si { let q = g.p(22.0); der -= q; if en { g.boton(l, Icono::Derecha, (der, oy - q / 2, q, q), 11.0, false, toca(Toque::Entrar((*p).clone()))); } }
            else if e.elegidas.first() == Some(p) { der -= g.der(l, "principal", der as f32 - 4.0 * g.s, oy as f32 + 4.0 * g.s, 11.0, tono) as i32 + g.p(8.0); }
            else if en { let s = "Hacer principal"; let an = g.ancho(s, 11.0) as i32 + g.p(12.0); der -= an; let q = g.zona((der, r.1, an, hf), toca(Toque::Principal((*p).clone()))); g.txt(l, s, (der + g.p(6.0)) as f32, oy as f32 + 4.0 * g.s, 11.0, if q { t.texto } else { t.tenue }); }
            let tx = (r.0 + g.p(52.0)) as f32;
            let s = if p.parent() == Some(&e.base) { corta(p) } else { ruta(p) };
            g.txt_max(l, &s, tx, oy as f32 + 4.3 * g.s, 12.5, der as f32 - tx - 6.0 * g.s, if si { t.texto } else { mezclar(t.fondo, t.texto, 190) });
        }
        if v.is_empty() { g.txt(l, "No hay carpetas con ese nombre aquí", ix as f32, (cy + g.p(20.0)) as f32, 12.0, t.apagado); }
        // Botones.
        l.rect(x + 1, pie + g.p(4.0), w - 2, 1, t.linea);
        let by = pie + g.p(13.0);
        let mut bx = x + w - g.p(14.0);
        let listo = !e.nombre.trim().is_empty() && (!e.elegidas.is_empty() || e.madre().is_some());
        for (s, a, si) in [(if e.original.is_some() || e.grupo.is_some() { "Guardar" } else { "Crear y abrir" }, Toque::Guardar, true), ("Cancelar", Toque::Cancelar, false)] {
            let an = g.ancho(s, 12.5) as i32 + g.p(26.0);
            bx -= an;
            let en = g.zona((bx, by, an, g.p(30.0)), toca(a));
            let c = if !si { if en { t.activo } else { mezclar(t.fondo, t.texto, 34) } } else if listo { mezclar(tono, 0xffffff, if en { 40 } else { 0 }) } else { mezclar(fondo, tono, 80) };
            l.redondo(bx, by, an, g.p(30.0), 7.0 * g.s, c, 255);
            g.txt(l, s, (bx + g.p(13.0)) as f32, (by + g.p(15.0)) as f32 + 4.4 * g.s, 12.5, if si && listo { crate::interfaz::contraste(tono) } else { t.texto });
            bx -= g.p(8.0);
        }
        let (s, c) = if !e.error.is_empty() { (e.error.to_string(), t.rojo) } else { (match e.elegidas.len() { 0 => "Marca las carpetas del proyecto".into(), 1 => "1 carpeta".into(), n => format!("{n} carpetas") }, t.tenue) };
        g.txt(l, &s, ix as f32, (by + g.p(15.0)) as f32 + 4.2 * g.s, 12.0, c);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn carpeta_del_nombre() {
        assert_eq!(super::nombre_carpeta("  Mi Tienda ñ "), "mi-tienda-ñ");
        assert_eq!(super::nombre_carpeta("../a: b/c?"), "a-b-c");
        assert_eq!(super::nombre_carpeta("..."), "");
    }
    #[test]
    fn saca_el_color_vivo() {
        // Mucho blanco, algo de gris y un poco de naranja: la marca es el naranja.
        let v = std::iter::repeat_n([255, 255, 255, 255], 700).chain(std::iter::repeat_n([120, 120, 120, 255], 200)).chain(std::iter::repeat_n([255, 120, 20, 255], 100)).chain(std::iter::repeat_n([0, 0, 255, 0], 900));
        assert_eq!(dominante(v), Some(0xff7814));
        assert_eq!(dominante(std::iter::repeat_n([240, 240, 240, 255], 50)), None);
    }
}
