//! La página Memoria: las carpetas a la izquierda y la nota abierta, con su formato. Se edita con el editor de siempre.
use super::agentes::buscar;
use super::nota::{corta, llano, resolver};
use super::grafo::Mapa;
use super::{Clase, Nota, Proyecto};
use crate::app::{Accion, App, Propia, Rect, dentro};
use crate::charla::texto::{Adorno, Hoja, Tono, componer};
use crate::iconos::Icono;
use crate::interfaz::Grafico;
use crate::lienzo::{Lienzo, mezclar};
use crate::tema::Tema;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;
use winit::keyboard::{Key, NamedKey};

#[derive(Clone, Debug, PartialEq)]
pub enum Toque { /** Todas las notas, sin buscar. */ Notas, Buscar, Plegar(String), Ver(String), /** Un enlace dentro de una nota. */ Enlace(String), Editar, Papelera, Nueva, Clase(Clase), Crear, NoCrear, Ajustes, /** Un punto del grafo, o su fondo. */ Mapa(Option<usize>), /** Sin sitio para el grafo al lado, cambia la nota por él. */ VerMapa, /** En una ventana angosta, volver a las carpetas. */ Arbol }
/// La nota que se está por crear.
struct Crea { titulo: String, clase: Clase }
/// La nota abierta, ya compuesta para ese ancho.
struct Lectura { ancho: i32, s: f32, version: String, hoja: Hoja }
/// Un renglón del árbol: una carpeta con su ruta, o el número de una nota. Y qué tan adentro está.
#[derive(Debug, PartialEq)]
enum Fila { Carpeta(String, usize, bool), Nota(usize, usize) }
#[derive(Default)]
pub struct Pagina {
    pub notas: Vec<Nota>,
    /// De qué nota a cuál va cada enlace; si aún no existe, su nombre.
    pub lazos: Vec<(usize, Result<usize, String>)>,
    /// Lo que se busca, si se está buscando.
    pub busca: Option<String>,
    abiertas: HashSet<String>,
    /// La ruta de la nota abierta.
    pub sel: Option<String>,
    leida: Option<Lectura>,
    crea: Option<Crea>,
    /// El de la carpeta desde donde se abrió: ahí van las notas nuevas de proyecto.
    proyecto: Option<Proyecto>,
    pub error: Option<String>,
    pub aviso: Option<String>,
    baja: (f32, f32),
    tope: (f32, f32),
    /// El árbol, la nota y el grafo.
    zonas: (Rect, Rect, Rect),
    mapa: Mapa,
    /// Las notas cambiaron desde que se dibujó el grafo.
    mapa_viejo: bool,
    en_mapa: bool,
    /// En una ventana angosta se ve una columna a la vez.
    en_arbol: bool,
    /// La nota que se señala, en el árbol o en un enlace.
    sobre: Option<usize>,
}
pub fn color(t: &Tema, c: Clase) -> u32 { match c { Clase::Persona => t.acento, Clase::Metodologia => t.verde, Clase::Skill => t.ambar, Clase::Proyecto => t.base[5], Clase::Otra => t.tenue } }
/// El texto de una nota va un poco más grande que el del chat.
const LEER: f32 = 1.1;

/// Los enlaces entre notas. Con un índice, para no comparar todas con todas.
fn enlazadas(v: &[Nota]) -> Vec<(usize, Result<usize, String>)> {
    let mut m: HashMap<String, usize> = HashMap::new();
    for (i, n) in v.iter().enumerate() { m.entry(n.titulo.to_lowercase()).and_modify(|j| if n.ruta.matches('/').count() < v[*j].ruta.matches('/').count() { *j = i; }).or_insert(i); }
    // Buscar por la ruta o el alias mira todas las notas: una vez por nombre, y con tope si son muchísimos.
    let (mut otros, mut quedan) = (HashMap::new(), 400_000 / v.len().max(1));
    let (mut r, mut hay) = (vec![], HashSet::new());
    for (i, n) in v.iter().enumerate() { for d in &n.enlaces {
        let k = d.to_lowercase();
        let a = m.get(&k).copied().or_else(|| *otros.entry(k).or_insert_with(|| { if quedan == 0 { return None; } quedan -= 1; resolver(v, d) }));
        if a != Some(i) { let q = (i, a.ok_or_else(|| d.clone())); if hay.insert(q.clone()) { r.push(q); } }
    } }
    r
}

impl Pagina {
    /// Vuelve a leer la carpeta.
    pub fn releer(&mut self) {
        match super::casa() { Ok(m) => { self.notas = m.notas(); self.error = None; } Err(e) => { self.notas.clear(); self.error = Some(e); } }
        if let Some(a) = super::aviso() { self.aviso = Some(a); }
        self.ordenar();
    }
    pub fn ordenar(&mut self) {
        // Las cuatro carpetas de siempre, luego las que haya hecho la persona, y al final las sueltas.
        let puesto = |n: &Nota| if !n.ruta.contains('/') { 9 } else { Clase::TODAS.iter().position(|c| *c == n.clase).unwrap_or(8) };
        self.notas.sort_by_cached_key(|n| (puesto(n), llano(n.ruta.rsplit_once('/').map_or("", |r| r.0)), llano(&n.titulo)));
        self.lazos = enlazadas(&self.notas);
        self.mapa_viejo = true;
        if self.sel.as_ref().is_some_and(|r| !self.notas.iter().any(|n| n.ruta == *r)) { self.sel = None; }
        if self.sel.is_none() { let r = self.notas.first().map(|n| n.ruta.clone()); self.abrir(r); }
    }
    pub fn abrir(&mut self, r: Option<String>) {
        if self.sel != r { self.baja.1 = 0.0; }
        // La carpeta de la nota abierta se ve siempre.
        if let Some(r) = &r { for (i, _) in r.match_indices('/') { self.abiertas.insert(r[..i].into()); } }
        (self.sel, self.crea, self.en_arbol, self.en_mapa) = (r, None, false, false);
    }
    fn por_crear(&self, titulo: String) -> Crea {
        // En la carpeta de la nota abierta, que es lo que se está mirando.
        let c = self.elegida().map_or(Clase::Persona, |i| self.notas[i].clase);
        Crea { titulo, clase: match c { Clase::Proyecto if self.proyecto.is_none() => Clase::Persona, Clase::Otra => Clase::Persona, c => c } }
    }
    /// A la nota de un enlace. Si todavía no existe, se ofrece crearla, como en Obsidian.
    pub fn ir(&mut self, d: &str) { match resolver(&self.notas, d) { Some(i) => self.abrir(Some(self.notas[i].ruta.clone())), None => self.crea = Some(self.por_crear(d.rsplit('/').next().unwrap_or(d).into())) } }
    fn elegida(&self) -> Option<usize> { let r = self.sel.as_ref()?; self.notas.iter().position(|n| n.ruta == *r) }
    fn filas(&self) -> Vec<Fila> {
        let q = self.busca.as_deref().unwrap_or("").trim();
        let hay: Option<HashSet<&str>> = (!q.is_empty()).then(|| buscar(&self.notas, q).into_iter().map(|n| n.ruta.as_str()).collect());
        let (mut v, mut vistas) = (vec![], HashSet::new());
        for (i, n) in self.notas.iter().enumerate() {
            if hay.as_ref().is_some_and(|h| !h.contains(n.ruta.as_str())) { continue; }
            let (mut hondo, mut a_la_vista) = (0, true);
            for (k, _) in n.ruta.match_indices('/') {
                let d = &n.ruta[..k];
                let abierta = hay.is_some() || self.abiertas.contains(d);
                if a_la_vista && vistas.insert(d) { v.push(Fila::Carpeta(d.into(), hondo, abierta)); }
                a_la_vista &= abierta;
                hondo += 1;
            }
            if a_la_vista { v.push(Fila::Nota(i, hondo)); }
        }
        v
    }
    /// Con las flechas se pasa de una nota a otra, entre las que se ven.
    fn saltar(&mut self, d: i32) {
        let v: Vec<usize> = self.filas().into_iter().filter_map(|f| if let Fila::Nota(i, _) = f { Some(i) } else { None }).collect();
        if v.is_empty() { return; }
        let i = self.elegida().and_then(|r| v.iter().position(|x| *x == r)).map_or(if d > 0 { 0 } else { v.len() - 1 }, |i| (i as i32 + d).clamp(0, v.len() as i32 - 1) as usize);
        self.abrir(Some(self.notas[v[i]].ruta.clone()));
    }

    // ── Dibujo ───────────────────────────────────────────────────────────────────
    /// No sabe nada de la ventana: se le dice dónde pintar, y así también se puede probar.
    pub fn pintar(&mut self, l: &mut Lienzo, g: &mut Grafico, r: Rect) {
        let (x, y, w, h) = r;
        if l.mural.is_some() { l.rect_a(x, y, w, h, g.t.fondo, 150); }
        self.zonas = Default::default();
        self.sobre = None;
        let angosta = w < g.p(560.0);
        if angosta && (self.en_arbol || self.elegida().is_none() || self.crea.is_some()) { return self.pintar_arbol(l, g, r); }
        let ancho = if angosta { 0 } else { g.p(220.0) };
        if !angosta { self.pintar_arbol(l, g, (x, y, ancho, h)); }
        let (x, w) = (x + ancho, w - ancho);
        // El grafo va al lado. Si no cabe, queda detrás de un botón.
        let al_lado = w >= g.p(660.0);
        let nota = if al_lado { w * 52 / 100 } else { w };
        if al_lado || !self.en_mapa { self.pintar_nota(l, g, (x, y, nota, h), angosta, !al_lado); }
        if self.elegida().is_none() { return; }
        if al_lado { l.rect(x + nota, y, 1, h, g.t.linea); self.pintar_mapa(l, g, (x + nota + 1, y, w - nota - 1, h)); }
        else if self.en_mapa {
            self.pintar_mapa(l, g, (x, y, w, h));
            let lado = g.p(30.0);
            g.boton(l, Icono::Grafo, (x + w - 3 * lado - g.p(16.0), y + g.p(10.0), lado, lado), 15.0, true, Accion::Memoria(Toque::VerMapa));
        }
    }
    fn pintar_mapa(&mut self, l: &mut Lienzo, g: &mut Grafico, r: Rect) {
        if std::mem::take(&mut self.mapa_viejo) { self.mapa.poner(&self.notas, &self.lazos); }
        self.zonas.2 = r;
        let q = self.busca.as_deref().unwrap_or("").trim();
        let hay: Option<HashSet<usize>> = (!q.is_empty()).then(|| { let v: HashSet<&str> = buscar(&self.notas, q).into_iter().map(|n| n.ruta.as_str()).collect(); (0..self.notas.len()).filter(|i| v.contains(self.notas[*i].ruta.as_str())).collect() });
        self.mapa.pintar(l, g, r, self.elegida(), self.sobre, hay.as_ref());
    }
    fn pintar_arbol(&mut self, l: &mut Lienzo, g: &mut Grafico, r: Rect) {
        let t = g.t;
        let (x, y, w, h) = r;
        l.barra(x, y, w, h, t.barra);
        let (lado, m) = (g.p(30.0), g.p(10.0));
        let mut cy = y + m;
        let toque = Accion::Memoria;
        g.boton(l, Icono::Carpeta, (x + m, cy, lado, lado), 15.0, self.busca.is_none() && self.crea.is_none(), toque(Toque::Notas));
        g.boton(l, Icono::Buscar, (x + m + lado + g.p(2.0), cy, lado, lado), 15.0, self.busca.is_some(), toque(Toque::Buscar));
        g.boton(l, Icono::Nuevo, (x + w - m - lado, cy, lado, lado), 15.0, self.crea.is_some(), toque(Toque::Nueva));
        cy += lado + g.p(6.0);
        if self.crea.is_some() { cy = self.pintar_crea(l, g, (x + m, cy + g.p(2.0), w - 2 * m)) + g.p(12.0); }
        else if let Some(q) = &self.busca { campo(l, g, (x + m, cy + g.p(2.0), w - 2 * m, g.p(31.0)), q, "Buscar"); cy += g.p(41.0); }
        for (s, c) in [(self.error.clone(), t.rojo), (self.aviso.clone(), t.ambar)] { if let Some(s) = s { cy = parrafo(l, g, &s, (x + g.p(14.0), cy, w - g.p(28.0)), 12.0, c) + g.p(8.0); } }
        let pie = g.p(42.0);
        let zl = (x, cy, w, (y + h - pie - cy).max(0));
        self.zonas.0 = zl;
        let v = l.recortar(zl.0, zl.1, zl.2, zl.3);
        let desde = g.zonas.len();
        let filas = self.filas();
        let paso = g.p(29.0);
        self.tope.0 = (filas.len() as i32 * paso + g.p(12.0) - zl.3).max(0) as f32;
        self.baja.0 = self.baja.0.clamp(0.0, self.tope.0);
        if filas.is_empty() && self.error.is_none() { g.txt_max(l, if self.notas.is_empty() { "Todavía no hay notas" } else { "Nada coincide" }, (x + g.p(14.0)) as f32, (cy + g.p(18.0)) as f32, 12.5, (w - g.p(28.0)) as f32, t.apagado); }
        for (k, f) in filas.into_iter().enumerate() {
            let fy = cy + g.p(4.0) + k as i32 * paso - self.baja.0 as i32;
            if fy + paso < zl.1 || fy > zl.1 + zl.3 { continue; }
            let z = (x + g.p(8.0), fy, w - g.p(16.0), paso);
            let sangra = |n: usize| g.p(14.0 * n as f32);
            let base = fy as f32 + 19.0 * g.s;
            match f {
                Fila::Carpeta(d, n, abierta) => {
                    let dx = sangra(n);
                    let nombre = d.rsplit('/').next().unwrap_or(&d).to_string();
                    if g.zona(z, toque(Toque::Plegar(d))) { l.redondo(z.0, z.1, z.2, z.3, 6.0 * g.s, t.sobre, 255); }
                    g.icono(l, if abierta { Icono::Abajo } else { Icono::Derecha }, (z.0 + dx + g.p(10.0)) as f32, (fy + paso / 2) as f32, 11.0, t.apagado);
                    g.txt_max(l, &nombre, (z.0 + dx + g.p(23.0)) as f32, base, 13.5, (z.2 - dx - g.p(30.0)) as f32, mezclar(t.tenue, t.texto, 140));
                }
                Fila::Nota(i, n) => {
                    let nota = &self.notas[i];
                    let act = self.sel.as_ref() == Some(&nota.ruta);
                    let en = g.zona(z, toque(Toque::Ver(nota.ruta.clone())));
                    if en { self.sobre = Some(i); }
                    if act || en { l.redondo(z.0, z.1, z.2, z.3, 6.0 * g.s, if act { t.activo } else { t.sobre }, 255); }
                    let dx = if n == 0 { g.p(23.0) } else { g.p(33.0) + g.p(14.0 * (n - 1) as f32) };
                    let mal = nota.secreta;
                    g.txt_max(l, &nota.titulo, (z.0 + dx) as f32, base, 13.5, (z.2 - dx - g.p(if mal { 22.0 } else { 10.0 })) as f32, if act { t.texto } else { t.tenue });
                    // Parece tener una clave: al abrirla se explica.
                    if mal { l.circulo((z.0 + z.2 - g.p(12.0)) as f32, (fy + paso / 2) as f32, 3.0 * g.s, t.rojo); }
                }
            }
        }
        recortar_zonas(g, desde, zl);
        barra(l, g, zl, self.baja.0, self.tope.0);
        l.clip = v;
        let py = y + h - pie;
        l.rect(x, py, w, 1, t.linea);
        g.txt_b(l, "Memoria", (x + g.p(14.0)) as f32, py as f32 + 26.0 * g.s, 13.0, t.texto);
        g.boton(l, Icono::Ajustes, (x + w - m - lado, py + g.p(6.0), lado, lado), 15.0, false, toque(Toque::Ajustes));
    }
    fn pintar_crea(&self, l: &mut Lienzo, g: &mut Grafico, (x, mut y, w): (i32, i32, i32)) -> i32 {
        let Some(c) = &self.crea else { return y };
        let t = g.t;
        campo(l, g, (x, y, w, g.p(31.0)), &c.titulo, "Título de la nota");
        y += g.p(37.0);
        for k in Clase::TODAS {
            let s = match (k, &self.proyecto) { (Clase::Proyecto, Some(p)) => format!("Solo {}", corta(&p.nombre, 24)), (Clase::Proyecto, None) => continue, _ => k.carpeta().into() };
            let z = (x, y, w, g.p(27.0));
            let en = g.zona(z, Accion::Memoria(Toque::Clase(k)));
            if en || c.clase == k { l.redondo(z.0, z.1, z.2, z.3, 6.0 * g.s, if c.clase == k { t.activo } else { t.sobre }, 255); }
            l.circulo((x + g.p(12.0)) as f32, (y + g.p(13.5)) as f32, 3.4 * g.s, color(&t, k));
            g.txt_max(l, &s, (x + g.p(24.0)) as f32, y as f32 + 18.0 * g.s, 12.5, (w - g.p(30.0)) as f32, if c.clase == k { t.texto } else { t.tenue });
            y += g.p(28.0);
        }
        y += g.p(8.0);
        let a = g.ancho("Crear", 12.5) as i32 + g.p(24.0);
        for (s, q, bx) in [("Crear", Toque::Crear, x), ("Cancelar", Toque::NoCrear, x + a + g.p(6.0))] {
            let z = (bx, y, g.ancho(s, 12.5) as i32 + g.p(24.0), g.p(28.0));
            let fuerte = q == Toque::Crear;
            let en = g.zona(z, Accion::Memoria(q));
            l.redondo(z.0, z.1, z.2, z.3, 7.0 * g.s, if fuerte { if en { t.texto } else { t.acento } } else if en { t.activo } else { t.sobre }, 255);
            g.txt(l, s, z.0 as f32 + 12.0 * g.s, y as f32 + 18.4 * g.s, 12.5, if fuerte { t.fondo } else { t.texto });
        }
        y + g.p(28.0)
    }
    fn pintar_nota(&mut self, l: &mut Lienzo, g: &mut Grafico, r: Rect, angosta: bool, con_mapa: bool) {
        let t = g.t;
        let (x, y, w, h) = r;
        let Some(i) = self.elegida() else {
            let s = "Lo que le enseñes a un agente aparecerá aquí";
            let a = g.ancho(s, 13.0);
            if a < w as f32 { g.txt(l, s, x as f32 + (w as f32 - a) / 2.0, (y + h / 2) as f32, 13.0, t.apagado); }
            return;
        };
        let n = self.notas[i].clone();
        let m = if w < g.p(460.0) { g.p(22.0) } else { g.p(44.0) };
        let an = (w - 2 * m).clamp(1, g.p(560.0));
        let e = g.s * LEER;
        if self.leida.as_ref().is_none_or(|q| q.ancho != an || q.s != e || q.version != n.version) {
            let f = &mut g.fuentes;
            let mut hoja = componer(&enlazar(&visible(&n.cuerpo)), an as f32, e, &mut |_| None, &mut |cara, px, c| f.ancho(cara, px, c.encode_utf8(&mut [0; 4])));
            hoja.rutas(&mut |_| None);
            self.leida = Some(Lectura { ancho: an, s: e, version: n.version.clone(), hoja });
        }
        self.zonas.1 = r;
        let v = l.recortar(x, y, w, h);
        let desde = g.zonas.len();
        let lado = g.p(30.0);
        let (x0, arriba) = (x + m, y + g.p(if angosta { 50.0 } else { 42.0 }) - self.baja.1 as i32);
        let mut cy = parrafo_b(l, g, &n.titulo, (x0, arriba, an.min(w - m - if con_mapa { 3 } else { 2 } * lado - g.p(18.0))), 25.0, t.texto) + g.p(8.0);
        l.circulo((x0 + g.p(4.0)) as f32, (cy + g.p(7.0)) as f32, 4.0 * g.s, color(&t, n.clase));
        g.txt_max(l, &match &n.proyecto { Some(p) => format!("Proyecto {p}"), None if n.clase == Clase::Otra => "Suelta".into(), None => n.clase.carpeta().into() }, (x0 + g.p(15.0)) as f32, (cy + g.p(11.5)) as f32, 12.5, an as f32, t.apagado);
        cy += g.p(36.0);
        if n.secreta { cy = parrafo(l, g, "Parece tener una contraseña o una clave, así que los agentes no la reciben. Pásala al Baúl y quítala de aquí.", (x0, cy, an), 13.0, t.rojo) + g.p(16.0); }
        // El resumen es lo que reciben los agentes al empezar: se ve si no es la primera línea del texto.
        if !n.resumen.is_empty() && !llano(&n.cuerpo).starts_with(llano(&n.resumen).trim_end_matches('…')) { cy = parrafo(l, g, &n.resumen, (x0, cy, an), 14.5, t.tenue) + g.p(14.0); }
        let q = self.leida.as_ref().unwrap();
        for ((ax, ay, aw, ah), a) in &q.hoja.adornos {
            let z = (x0 + ax, cy + ay, *aw, *ah);
            match a {
                Adorno::Codigo(_) => l.redondo(z.0, z.1, z.2, z.3, 8.0 * g.s, t.sobre, 255),
                Adorno::Cita => l.redondo(z.0, z.1, z.2, z.3, 1.5 * g.s, t.acento, 255),
                Adorno::Raya => l.rect(z.0, z.1, z.2, 1, t.linea),
                Adorno::Celda => l.borde(z.0, z.1, z.2, z.3, 0.0, t.linea, 255),
                Adorno::Foto(_) => {}
            }
        }
        for f in &q.hoja.lineas {
            let fy = cy + f.y;
            if fy + f.h < y || fy > y + h { continue; }
            for r in &f.trozos {
                let px = x0 as f32 + r.x;
                if r.e.codigo { l.redondo((px - 2.0 * g.s) as i32, fy + g.p(2.5), (r.w + 4.0 * g.s) as i32, f.h - g.p(5.0), 4.0 * g.s, t.sobre, 255); }
                let c = match r.e.tono { Tono::Texto if r.e.cara == crate::fuentes::UI_B => t.texto, Tono::Texto => mezclar(t.tenue, t.texto, 150), Tono::Tenue => t.tenue, Tono::Apagado => t.apagado, Tono::Acento => t.acento, Tono::Azul => t.base[4], Tono::Verde => t.verde, Tono::Rojo => t.rojo };
                g.fuentes.texto(l, r.e.cara, r.e.tam * e, &r.t, px, (fy + f.base) as f32, c);
                if let Some(u) = r.e.enlace.and_then(|n| q.hoja.enlaces.get(n as usize)) { if g.zona((px as i32, fy, r.w.ceil() as i32, f.h), Accion::Memoria(Toque::Enlace(u.clone()))) {
                    l.rect(px as i32, fy + f.base + g.p(3.0), r.w as i32, 1, c);
                    if dentro(self.zonas.1, g.raton.0, g.raton.1) { self.sobre = nota_de(u).and_then(|d| resolver(&self.notas, &d)); }
                } }
            }
        }
        cy += q.hoja.h + g.p(24.0);
        // Quién la enlaza, para ir de una a otra sin buscar.
        let otras: Vec<usize> = self.lazos.iter().filter(|z| z.1 == Ok(i)).map(|z| z.0).collect();
        if !otras.is_empty() {
            l.rect(x0, cy, an, 1, t.linea);
            g.txt(l, &if otras.len() == 1 { "Una nota enlaza aquí".into() } else { format!("{} notas enlazan aquí", otras.len()) }, x0 as f32, (cy + g.p(29.0)) as f32, 13.0, t.apagado);
            cy += g.p(39.0);
            for o in otras {
                let tit = self.notas[o].titulo.clone();
                let aw = (g.ancho(&tit, 13.0) as i32).min(an);
                if g.zona((x0, cy, aw, g.p(26.0)), Accion::Memoria(Toque::Ver(self.notas[o].ruta.clone()))) { self.sobre = Some(o); l.rect(x0, cy + g.p(20.0), aw, 1, t.acento); }
                g.txt_max(l, &tit, x0 as f32, cy as f32 + 17.0 * g.s, 13.0, an as f32, t.acento);
                cy += g.p(26.0);
            }
        }
        self.tope.1 = (cy + self.baja.1 as i32 + g.p(40.0) - y - h).max(0) as f32;
        self.baja.1 = self.baja.1.min(self.tope.1);
        recortar_zonas(g, desde, r);
        let ty = y + g.p(10.0);
        if angosta { g.boton(l, Icono::Volver, (x + g.p(12.0), ty, lado, lado), 15.0, false, Accion::Memoria(Toque::Arbol)); }
        g.boton(l, Icono::Papelera, (x + w - lado - g.p(12.0), ty, lado, lado), 15.0, false, Accion::Memoria(Toque::Papelera));
        g.boton(l, Icono::Lapiz, (x + w - 2 * lado - g.p(14.0), ty, lado, lado), 15.0, false, Accion::Memoria(Toque::Editar));
        if con_mapa { g.boton(l, Icono::Grafo, (x + w - 3 * lado - g.p(16.0), ty, lado, lado), 15.0, false, Accion::Memoria(Toque::VerMapa)); }
        barra(l, g, r, self.baja.1, self.tope.1);
        l.clip = v;
    }
    /// La rueda, sobre lo que tenga debajo.
    fn girar(&mut self, dy: f32, s: f32, x: f32, y: f32) {
        if dentro(self.zonas.2, x, y) { self.mapa.acercar((-dy / s * 0.005).exp(), x, y); }
        else if dentro(self.zonas.1, x, y) { self.baja.1 = (self.baja.1 + dy).clamp(0.0, self.tope.1); }
        else if dentro(self.zonas.0, x, y) { self.baja.0 = (self.baja.0 + dy).clamp(0.0, self.tope.0); }
    }
}
/// Si un enlace lleva a otra nota, su nombre.
fn nota_de(u: &str) -> Option<String> {
    let d = match u.strip_prefix("nota:") { Some(d) => d.replace("%28", "(").replace("%29", ")"), None if !u.contains(':') => u.replace("%20", " "), None => return None };
    let d = d.split(['#', '^']).next().unwrap_or("").trim().trim_end_matches(".md").to_string();
    (!d.is_empty()).then_some(d)
}

/// Una nota larguísima se corta: entera se ve en el editor.
fn visible(t: &str) -> std::borrow::Cow<'_, str> { match t.char_indices().nth(40_000) { Some((i, _)) => format!("{}…\n\n*La nota sigue: ábrela con el lápiz para verla entera.*", &t[..i]).into(), None => t.into() } }
/// Los `[[enlaces]]` de Obsidian, como enlaces normales. Los que van dentro de código se dejan como están.
fn enlazar(t: &str) -> String {
    let (mut s, mut cerca) = (String::new(), false);
    for l in t.lines() {
        let q = l.trim_start();
        if q.starts_with("```") || q.starts_with("~~~") { cerca = !cerca; }
        if cerca { s += l; s.push('\n'); continue; }
        let n = l.matches('`').count();
        for (i, p) in l.split('`').enumerate() {
            if i > 0 { s.push('`'); }
            if i % 2 == 1 && i < n { s += p; continue; }
            let mut r = p;
            while let Some((a, b)) = r.split_once("[[").and_then(|(a, b)| Some((a, b.split_once("]]")?))) {
                s += a.strip_suffix('!').unwrap_or(a);
                let (d, v) = b.0.split_once('|').map_or((b.0, b.0), |(d, v)| (d.trim_end_matches('\\'), v));
                s += &format!("[{}](<nota:{}>)", v.replace(['[', ']'], ""), d.replace(['<', '>', '"'], "").replace('(', "%28").replace(')', "%29"));
                r = b.1;
            }
            s += r;
        }
        s.push('\n');
    }
    s
}

// ── Piezas ───────────────────────────────────────────────────────────────────────
/// Lo que quedó fuera de la vista no se puede tocar.
fn recortar_zonas(g: &mut Grafico, desde: usize, c: Rect) {
    for z in &mut g.zonas[desde..] {
        let (a, b) = ((z.0.0.max(c.0), z.0.1.max(c.1)), ((z.0.0 + z.0.2).min(c.0 + c.2), (z.0.1 + z.0.3).min(c.1 + c.3)));
        z.0 = (a.0, a.1, (b.0 - a.0).max(0), (b.1 - a.1).max(0));
    }
}
fn barra(l: &mut Lienzo, g: &Grafico, z: Rect, baja: f32, tope: f32) {
    if tope <= 0.0 { return; }
    let h = z.3 as f32;
    let ht = (h * h / (h + tope)).max(24.0 * g.s);
    l.redondo(z.0 + z.2 - g.p(6.0), (z.1 as f32 + (h - ht) * baja / tope) as i32, g.p(3.0), ht as i32, 1.5 * g.s, g.t.activo, 255);
}
fn campo(l: &mut Lienzo, g: &mut Grafico, z: Rect, s: &str, vacio: &str) {
    let t = g.t;
    l.redondo(z.0, z.1, z.2, z.3, 8.0 * g.s, t.fondo, 255);
    l.borde(z.0, z.1, z.2, z.3, 8.0 * g.s, t.activo, 255);
    let (x, b, max) = (z.0 as f32 + 11.0 * g.s, z.1 as f32 + z.3 as f32 / 2.0 + 4.4 * g.s, z.2 as f32 - 24.0 * g.s);
    if s.is_empty() { l.rect(x as i32 - 1, z.1 + g.p(8.0), g.p(1.5).max(1), z.3 - g.p(16.0), t.acento); g.txt_max(l, vacio, x + 3.0 * g.s, b, 12.5, max, t.apagado); return; }
    // Si no cabe, se ve el final, que es lo que se está escribiendo.
    let mut q = s;
    while g.ancho(q, 12.5) > max { let Some(c) = q.chars().next() else { break }; q = &q[c.len_utf8()..]; }
    let fin = g.txt(l, q, x, b, 12.5, t.texto);
    l.rect(fin as i32 + 1, z.1 + g.p(8.0), g.p(1.5).max(1), z.3 - g.p(16.0), t.acento);
}
/// Texto en los renglones que haga falta. Devuelve dónde acaba.
fn renglones(l: &mut Lienzo, g: &mut Grafico, s: &str, (x, mut y, w): (i32, i32, i32), tam: f32, c: u32, cara: u8) -> i32 {
    let mut r = String::new();
    let mut v = vec![];
    for p in s.split(' ') {
        let q = if r.is_empty() { p.to_string() } else { format!("{r} {p}") };
        if !r.is_empty() && g.fuentes.ancho(cara, tam * g.s, &q) > w as f32 { v.push(std::mem::replace(&mut r, p.into())); } else { r = q; }
    }
    v.push(r);
    for f in v { let alto = g.p(tam * 1.4); g.fuentes.texto_max(l, cara, tam * g.s, &f, x as f32, y as f32 + tam * 1.05 * g.s, w as f32, c); y += alto; }
    y
}
fn parrafo(l: &mut Lienzo, g: &mut Grafico, s: &str, r: (i32, i32, i32), tam: f32, c: u32) -> i32 { renglones(l, g, s, r, tam, c, crate::fuentes::UI) }
fn parrafo_b(l: &mut Lienzo, g: &mut Grafico, s: &str, r: (i32, i32, i32), tam: f32, c: u32) -> i32 { renglones(l, g, s, r, tam, c, crate::fuentes::UI_B) }

// ── La app ───────────────────────────────────────────────────────────────────────
impl App {
    pub fn abrir_memoria(&mut self) {
        let p = super::proyecto(&self.cwd(self.foco()));
        self.abrir_propia(Propia::Memoria);
        let mut m = self.mem.take().unwrap_or_default();
        if p.is_some() { m.proyecto = p; }
        m.releer();
        self.mem = Some(m);
        self.repintar();
    }
    /// Alguien pudo cambiar las notas: un agente, el editor u Obsidian.
    pub fn mirar_memoria(&mut self) { if self.panel_de(Propia::Memoria).is_some() && let Some(m) = &mut self.mem { m.releer(); self.repintar(); } }
    pub fn pintar_memoria(&mut self, l: &mut Lienzo, g: &mut Grafico, r: Rect) {
        if self.mem.is_none() { let mut m = Pagina::default(); m.releer(); self.mem = Some(m); }
        if let Some(m) = &mut self.mem { m.pintar(l, g, r); }
    }
    pub fn girar_memoria(&mut self, lineas: f32) -> bool {
        let (x, y) = self.raton;
        let s = self.g.as_ref().map_or(1.0, |g| g.s);
        let Some(z) = self.panel_de(Propia::Memoria).filter(|i| self.pestanas.get(self.activa).is_some_and(|p| p.visibles().contains(i))).and_then(|i| self.paneles.get(&i)).map(|p| p.zona) else { return false };
        if !dentro(z, x, y) { return false; }
        if let Some(m) = &mut self.mem { m.girar(-lineas * 18.0 * s, s, x, y); }
        self.repintar();
        true
    }
    pub fn tocar_memoria(&mut self, q: Toque) {
        if let Some(i) = self.panel_de(Propia::Memoria) { if let Some(p) = self.pestanas.get_mut(self.activa) { if p.visibles().contains(&i) { p.foco = i; } } }
        let Some(m) = &mut self.mem else { return };
        m.aviso = None;
        let ruta = m.sel.clone().and_then(|r| super::casa().and_then(|a| a.dentro(&r)).ok());
        match q {
            Toque::Notas => (m.busca, m.crea) = (None, None),
            Toque::Buscar => { m.busca = if m.busca.is_some() { None } else { Some(String::new()) }; m.crea = None; m.baja.0 = 0.0; }
            Toque::Plegar(d) => if !m.abiertas.remove(&d) { m.abiertas.insert(d); },
            Toque::Ver(r) => m.abrir(Some(r)),
            Toque::Arbol => m.en_arbol = true,
            Toque::VerMapa => m.en_mapa = !m.en_mapa,
            // Se toma al pulsar y se abre al soltar.
            Toque::Mapa(_) => {}
            Toque::Enlace(u) => match nota_de(&u) {
                Some(d) => m.ir(&d),
                None if u.starts_with("https://") || u.starts_with("http://") => crate::app::abrir_fuera(&u),
                None => {}
            },
            Toque::Editar => if let Some(p) = ruta { self.ver_archivo(p, None, false); },
            Toque::Papelera => if let Some(p) = ruta { self.a_la_papelera(vec![p]); },
            Toque::Nueva => m.crea = if m.crea.is_some() { None } else { Some(m.por_crear(m.busca.clone().unwrap_or_default())) },
            Toque::Clase(c) => if let Some(q) = &mut m.crea { q.clase = c; },
            Toque::NoCrear => (m.crea, m.error) = (None, None),
            Toque::Crear => if let Some(c) = &m.crea {
                match super::casa().and_then(|a| { let r = a.nueva(&c.titulo, c.clase, m.proyecto.as_ref())?; Ok((a.dentro(&r)?, r)) }) {
                    Ok((p, r)) => { m.busca = None; m.releer(); m.abrir(Some(r)); self.ver_archivo(p, None, false); }
                    Err(e) => m.error = Some(e),
                }
            },
            // Lo abre la ventana, que es quien sabe cambiar de página.
            Toque::Ajustes => {}
        }
        self.repintar();
    }
    pub fn tomar_mapa(&mut self, punto: Option<usize>, doble: bool) {
        if let Some(i) = self.panel_de(Propia::Memoria) && let Some(p) = self.pestanas.get_mut(self.activa) && p.visibles().contains(&i) { p.foco = i; }
        if let Some(m) = &mut self.mem { m.mapa.tomar(punto, self.raton, doble); }
        self.repintar();
    }
    pub fn mover_mapa(&mut self) { let (x, y) = self.raton; if let Some(m) = &mut self.mem { m.mapa.mover(x, y); } self.repintar(); }
    /// Si no se movió, era un clic: abre esa nota, o se ofrece crearla.
    pub fn soltar_mapa(&mut self, clic: bool) {
        if let Some(m) = &mut self.mem { match m.mapa.soltar(clic) { Some(Ok(r)) => m.abrir(Some(r)), Some(Err(d)) => m.ir(&d), None => {} } }
        self.repintar();
    }
    /// Cuándo sigue moviéndose el grafo. Quieto, nunca.
    pub fn vence_mapa(&self) -> Option<Instant> { self.mem.as_ref()?.mapa.vence() }
    pub fn animar_mapa(&mut self) { if let Some(m) = &mut self.mem { m.mapa.animar(); } self.repintar(); }
    /// En la página, escribir busca. Devuelve si la tecla era para ella.
    pub fn teclear_memoria(&mut self, k: &Key, texto: Option<&str>, ct: bool, al: bool) -> bool {
        if self.panel().is_none_or(|p| p.propia != Some(Propia::Memoria)) { return false; }
        let pega = (ct && matches!(k, Key::Character(c) if c.to_lowercase() == "v")).then(|| self.portapapeles.as_mut().and_then(|c| c.get_contents().ok())).flatten();
        let Some(m) = &mut self.mem else { return false };
        let crea = m.crea.is_some();
        match k {
            Key::Named(NamedKey::Escape) => { if crea { (m.crea, m.error) = (None, None); } else { m.busca = None; } }
            Key::Named(NamedKey::Enter) if crea => { self.tocar_memoria(Toque::Crear); return true; }
            Key::Named(NamedKey::Enter) => { self.tocar_memoria(Toque::Editar); return true; }
            Key::Named(NamedKey::ArrowDown) => m.saltar(1),
            Key::Named(NamedKey::ArrowUp) => m.saltar(-1),
            _ => {
                let borra = matches!(k, Key::Named(NamedKey::Backspace));
                let t = pega.as_deref().or(texto.filter(|_| !ct && !al)).filter(|t| !t.chars().all(char::is_control));
                if !borra && t.is_none() { return false; }
                let campo = match &mut m.crea { Some(c) => &mut c.titulo, None => m.busca.get_or_insert_default() };
                if borra { if ct { campo.clear() } else { campo.pop(); } }
                else if let Some(t) = t { campo.extend(t.lines().next().unwrap_or("").chars().filter(|c| !c.is_control()).take(200)); }
                m.baja.0 = 0.0;
            }
        }
        self.repintar();
        true
    }
    /// Llega la carpeta que se eligió en Ajustes.
    pub fn carpeta_memoria(&mut self, r: Result<Option<PathBuf>, String>) {
        let antes = self.cfg.memoria_carpeta.clone();
        let e = match r {
            Ok(None) => return,
            Ok(Some(d)) => { self.poner_opcion("memoria_carpeta", &d.to_string_lossy()); super::casa().err().inspect(|_| self.poner_opcion("memoria_carpeta", &antes)) }
            Err(e) => Some(e),
        };
        if let Some(t) = e.clone().or_else(super::aviso) { self.avisar(crate::avisos::CONFIG, None, "Memoria".into(), "Ajustes".into(), t, if e.is_some() { crate::avisos::Tipo::Error } else { crate::avisos::Tipo::Termino }); }
        self.mirar_memoria();
        self.repintar();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    /// Una memoria de mentira con unas cuantas notas.
    pub fn ejemplo() -> Pagina {
        let v = [("Persona/Sin coautor en los commits.md", "Ningún commit lleva a un agente como coautor", "Los commits van solo a nombre de la persona. Va con [[Cómo son los commits]]."), ("Persona/Textos para cualquiera.md", "Español claro, sin tecnicismos", "Vale para la app y para los [[Cómo son los commits]]."), ("Metodologías/Cómo son los commits.md", "Cortos, en español y uno por cambio", "Un commit por cambio. Ver [[Sin coautor en los commits]] y [[Primero un plan corto]]."), ("Metodologías/Primero un plan corto.md", "Antes de algo grande, un plan de pocas líneas", "Y si hay pantalla, un [[Mockup antes de programar]]."), ("Metodologías/Mockup antes de programar.md", "Las pantallas nuevas empiezan por un HTML", "Parte de [[Primero un plan corto]]."), ("Skills/Publicar una versión.md", "Cuando pida sacar una versión nueva", "1. Pasar las pruebas con `cargo test`.\n2. Poner al día los cambios.\n3. Hacer el commit como dice [[Cómo son los commits|la nota]].\n\n> Nunca un viernes."), ("Skills/Revisar una pantalla.md", "Cuando cambie algo que se ve", "Compararla con el [[Mockup antes de programar]] y leer [[Textos para cualquiera]]."), ("Proyectos/mi-tienda/Los precios van sin IVA.md", "El IVA se suma al pagar", "Afecta al [[Carrito en el servidor]]."), ("Proyectos/mi-tienda/Carrito en el servidor.md", "El carrito no se guarda en el navegador", "Ver [[Los precios van sin IVA]] y [[Pagos con un solo proveedor]].")];
        let mut p = Pagina { notas: v.iter().map(|(r, s, c)| Nota::de(r, &format!("---\nresumen: \"{s}\"\n---\n\n{c}\n"), crate::terminal::ahora_ms() - 7_200_000)).collect(), ..Default::default() };
        p.ordenar();
        p
    }
    pub fn foto(p: &mut Pagina, w: i32, h: i32, raton: (f32, f32), n: &str) -> Vec<(Rect, Accion)> {
        let mut g = Grafico::new(&crate::config::Config::default(), 1.0);
        (g.t, g.raton) = (g.t.derivar(), raton);
        let mut b = vec![g.t.fondo; (w * h) as usize];
        p.pintar(&mut Lienzo::new(&mut b, w, h), &mut g, (0, 0, w, h));
        // Con TLU_FOTOS se guardan, para mirarlas sin abrir la app.
        if let Some(d) = std::env::var_os("TLU_FOTOS") { image::RgbImage::from_fn(w as u32, h as u32, |x, y| { let c = b[(y * w as u32 + x) as usize]; image::Rgb([(c >> 16) as u8, (c >> 8) as u8, c as u8]) }).save(PathBuf::from(d).join(format!("{n}.png"))).unwrap(); }
        assert!(b.iter().any(|c| *c != g.t.fondo));
        g.zonas
    }
    const LEJOS: (f32, f32) = (-1.0, -1.0);
    #[test]
    fn se_dibuja_y_se_toca() {
        let mut p = ejemplo();
        // Solo se ve abierta la carpeta de la nota abierta.
        let ver = |z: &[(Rect, Accion)]| z.iter().filter(|z| matches!(z.1, Accion::Memoria(Toque::Ver(_))) && z.0.0 < 200).count();
        assert_eq!(ver(&foto(&mut p, 1130, 700, LEJOS, "pagina")), 2);
        p.abrir(Some("Skills/Publicar una versión.md".into()));
        let z = foto(&mut p, 1130, 700, LEJOS, "skill");
        assert_eq!(ver(&z), 4);
        let e = z.iter().find(|z| matches!(&z.1, Accion::Memoria(Toque::Enlace(u)) if u == "nota:Cómo son los commits")).unwrap().0;
        // Pasar por un enlace señala su nota.
        foto(&mut p, 1130, 700, (e.0 as f32 + 5.0, e.1 as f32 + 5.0), "enlace");
        assert_eq!(p.sobre.map(|i| p.notas[i].titulo.as_str()), Some("Cómo son los commits"));
        // Angosta, la nota ocupa todo y se puede volver.
        assert!(foto(&mut p, 420, 600, LEJOS, "angosta").iter().any(|z| z.1 == Accion::Memoria(Toque::Arbol)));
        p.ir("Pagos con un solo proveedor");
        assert_eq!(p.crea.as_ref().map(|c| c.titulo.as_str()), Some("Pagos con un solo proveedor"));
        foto(&mut p, 1130, 700, LEJOS, "crear");
        p.crea = None;
        // Sin sitio, el grafo se pide con un botón; abrir una nota vuelve a ella.
        assert!(foto(&mut p, 800, 600, LEJOS, "media").iter().any(|z| z.1 == Accion::Memoria(Toque::VerMapa)));
        p.en_mapa = true;
        let z = foto(&mut p, 800, 600, LEJOS, "mapa");
        let c = z.iter().find(|z| z.1 == Accion::Memoria(Toque::Mapa(Some(0)))).unwrap().0;
        foto(&mut p, 800, 600, ((c.0 + c.2 / 2) as f32, (c.1 + c.3 / 2) as f32), "mapa-sobre");
        p.abrir(Some("Persona/Textos para cualquiera.md".into()));
        assert!(!p.en_mapa);
        assert_eq!(p.mapa.vence(), None);
        for (r, _) in foto(&mut p, 300, 200, LEJOS, "minima") { assert!(r.2 >= 0 && r.3 >= 0); }
    }
    #[test]
    fn el_arbol() {
        let mut p = ejemplo();
        let ver = |p: &Pagina| p.filas().into_iter().map(|f| match f { Fila::Carpeta(d, n, a) => format!("{}{}{d}", " ".repeat(n), if a { "v " } else { "> " }), Fila::Nota(i, n) => format!("{}{}", " ".repeat(n), p.notas[i].titulo) }).collect::<Vec<_>>();
        assert_eq!(ver(&p), ["v Persona", " Sin coautor en los commits", " Textos para cualquiera", "> Metodologías", "> Skills", "> Proyectos"]);
        // Buscar abre lo que coincide y esconde lo demás.
        p.busca = Some("iva".into());
        assert_eq!(ver(&p), ["v Proyectos", " v Proyectos/mi-tienda", "  Carrito en el servidor", "  Los precios van sin IVA"]);
        p.saltar(1);
        assert_eq!(p.sel.as_deref(), Some("Proyectos/mi-tienda/Carrito en el servidor.md"));
        let i = p.elegida().unwrap();
        assert!(p.lazos.contains(&(i, Err("Pagos con un solo proveedor".into()))) && p.lazos.iter().any(|z| z.1 == Ok(i)));
    }
    #[test]
    fn una_nota_rara_no_traba() {
        // Miles de enlaces a notas que no existen.
        let c: String = (0..20_000).map(|i| format!("[[x{i}]] ")).collect();
        let mut p = Pagina { notas: (0..8).map(|i| Nota::de(&format!("Persona/n{i}.md"), &c.replace('x', &format!("x{i}-")), 0)).collect(), ..Default::default() };
        let t = Instant::now();
        p.ordenar();
        p.mapa.poner(&p.notas, &p.lazos);
        assert!(p.mapa.cuantos() <= 500 && t.elapsed().as_secs() < 5);
    }
    #[test]
    fn una_nota_retorcida_se_dibuja() {
        for c in [">", "> ", "[", "[[", "*", "`", "- ", "  ", "|", "![", "](", "<a>", "_a", "#"] {
            let t = std::time::Instant::now();
            let mut p = Pagina { notas: vec![Nota::de("Persona/x.md", &c.repeat(120_000 / c.len()), 0)], ..Default::default() };
            p.ordenar();
            foto(&mut p, 1130, 700, LEJOS, "rara");
            assert!(t.elapsed().as_secs() < 20, "{c}");
        }
    }
    #[test]
    fn enlaces_a_la_vista() {
        assert_eq!(enlazar("Ver [[A b|esto]] y ![[C (1)]] `[[no]]`"), "Ver [esto](<nota:A b>) y [C (1)](<nota:C %281%29>) `[[no]]`\n");
        assert_eq!(enlazar("```\n[[no]]\n```"), "```\n[[no]]\n```\n");
        assert_eq!(enlazar("[[sin cerrar"), "[[sin cerrar\n");
    }
}
