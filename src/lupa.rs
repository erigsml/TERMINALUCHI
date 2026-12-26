//! El visor encima del chat: la foto o la página en grande, con zoom, y las flechas para pasar a las demás.
use crate::app::{Accion, App, Item, Menu, Orden, Rect, abrir_fuera, dentro};
use crate::charla::{Boton as Chat, pagina};
use crate::iconos::Icono;
use crate::interfaz::Grafico;
use crate::lienzo::Lienzo;
use crate::terminal::Aviso;
use crate::visor::{Boton, Contenido, Imagen, Vista, dibujar_imagen};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub enum Toca { /** Nada: la barra de arriba. */ Barra, /** Fuera de la foto: cierra. */ Fondo, Foto, Cerrar, Ir(i32), Zoom(i8), Abrir }
pub struct Lupa { pub v: Box<Vista>, /** El chat del que sale. */ panel: u32, pub zona: Rect }
/// Con este número, un arrastre es de aquí y no de un panel.
pub const LUPA: u32 = u32::MAX - 1;

impl App {
    pub fn abrir_lupa(&mut self, panel: u32, p: PathBuf) {
        if !p.is_file() { return; }
        let zona = self.lupa.take().map(|q| q.zona).unwrap_or_default();
        let mut v = Box::new(Vista::nueva(p.clone(), None, true));
        if pagina::es(&p) { if let Some(im) = self.charla(panel).and_then(|c| c.v.entera(&p)) { v.poner_imagen(im); } }
        else { self.leer_lupa(p); }
        self.lupa = Some(Lupa { v, panel, zona });
        self.repintar();
    }
    fn leer_lupa(&self, p: PathBuf) {
        let px = self.proxy.clone();
        std::thread::spawn(move || {
            let im = crate::sistema::derecha(&p).map(|i| if i.width().max(i.height()) > 6000 { i.thumbnail(6000, 6000) } else { i }.into_rgba8());
            let _ = px.send_event(Aviso::FotoLupa(p, im));
        });
    }
    pub fn poner_lupa(&mut self, p: &Path, im: Option<image::RgbaImage>) {
        let Some(q) = self.lupa.as_mut().filter(|q| q.v.ruta == p) else { return };
        match im { Some(im) => q.v.poner_imagen(im), None => q.v.cont = Contenido::Nada("No se pudo abrir la imagen".into()) }
        self.repintar();
    }
    /// El archivo cambió mientras se estaba viendo.
    pub fn repasar_lupa(&mut self, p: &Path) {
        let Some(panel) = self.lupa.as_ref().filter(|q| q.v.ruta == p).map(|q| q.panel) else { return };
        if pagina::es(p) { let im = self.charla(panel).and_then(|c| c.v.entera(p)); if im.is_some() { self.poner_lupa(p, im); } } else { self.leer_lupa(p.into()); }
    }
    /// Las que se pueden ver desde aquí y cuál es esta.
    fn hermanas(&self) -> (Vec<PathBuf>, usize) {
        let Some(q) = &self.lupa else { return (vec![], 0) };
        let v = self.paneles.get(&q.panel).and_then(|p| p.charla.as_ref()).map(|c| c.v.hermanas(&q.v.ruta)).unwrap_or_default();
        let i = v.iter().position(|p| *p == q.v.ruta).unwrap_or(0);
        (v, i)
    }
    pub fn tocar_lupa(&mut self, t: Toca) {
        let Some(q) = &mut self.lupa else { return };
        let (panel, ruta) = (q.panel, q.v.ruta.clone());
        match t {
            Toca::Barra | Toca::Foto => return,
            Toca::Cerrar | Toca::Fondo => self.lupa = None,
            Toca::Zoom(d) => q.v.boton(&Boton::Zoom(d)),
            Toca::Ir(d) => {
                let (v, i) = self.hermanas();
                if let Some(p) = i.checked_add_signed(d as isize).and_then(|i| v.get(i)) { self.abrir_lupa(panel, p.clone()); }
                return;
            }
            Toca::Abrir => { self.lupa = None; if pagina::es(&ruta) { abrir_fuera(&ruta.to_string_lossy()); } else { self.ver_archivo(ruta, None, false); } }
        }
        self.repintar();
    }
    /// Doble clic: acerca donde se tocó, o vuelve a verse entera.
    pub fn pulsar_lupa(&mut self, x: f32, y: f32, doble: bool) {
        let Some(q) = &mut self.lupa else { return };
        if doble { if q.v.entera() { q.v.girar(9.0, x, y); } else { q.v.boton(&Boton::Zoom(0)); } self.repintar(); }
    }
    /// Devuelve si la tecla era para el visor.
    pub fn teclear_lupa(&mut self, k: &winit::keyboard::Key, ct: bool, al: bool) -> bool {
        use winit::keyboard::{Key, NamedKey::*};
        let Some(q) = &mut self.lupa else { return false };
        if ct || al { return false; }
        match k {
            Key::Named(Escape) => self.tocar_lupa(Toca::Cerrar),
            Key::Named(ArrowLeft) => self.tocar_lupa(Toca::Ir(-1)),
            Key::Named(ArrowRight) => self.tocar_lupa(Toca::Ir(1)),
            // Lo demás no se escribe a ciegas en el chat que está debajo.
            _ => { if q.v.es_imagen() { q.v.tecla(k, false); } self.repintar(); }
        }
        true
    }
    /// Clic derecho en una foto o una página del chat.
    pub fn menu_foto(&mut self, id: u32, p: PathBuf, x: f32, y: f32) {
        let op = |t: &str, o: Orden, ok: bool| Item::Op(t.into(), String::new(), o, ok);
        let (web, hay) = (pagina::es(&p), p.is_file());
        let mut items = vec![];
        if self.lupa.is_none() { items.push(op("Ver aquí", Orden::Charla(id, Chat::Lupa(p.clone())), hay)); }
        if web { items.push(op("Abrir en el navegador", Orden::Charla(id, Chat::Navegar(p.clone())), hay)); }
        items.push(op(if web { "Ver su código en otra pestaña" } else { "Abrir en otra pestaña" }, Orden::Charla(id, Chat::Ver(p.clone())), hay));
        items.extend([Item::Sep, op(if web { "Copiar archivo" } else { "Copiar imagen" }, Orden::CopiarArchivo(vec![p.clone()]), hay && self.llevar.is_some()), op("Copiar su ruta", Orden::CopiarTexto(p.to_string_lossy().into()), true), op("Ver en el explorador", Orden::VerEnCarpeta(p), hay)]);
        self.menu = Some(Menu { x, y, items, panel: id });
        self.repintar();
    }
    pub fn menu_lupa(&mut self, x: f32, y: f32) { if let Some((id, p)) = self.lupa.as_ref().map(|q| (q.panel, q.v.ruta.clone())) { self.menu_foto(id, p, x, y); } }
    pub fn en_lupa(&self, x: f32, y: f32) -> bool { self.lupa.as_ref().is_some_and(|q| dentro(q.zona, x, y)) }

    pub fn pintar_lupa(&mut self, l: &mut Lienzo, g: &mut Grafico) {
        // Se va con su chat: al cambiar de pestaña o cerrarlo.
        if self.lupa.as_ref().is_some_and(|q| !self.pestanas.get(self.activa).is_some_and(|p| p.visibles().contains(&q.panel))) { self.lupa = None; }
        let (v, i) = self.hermanas();
        let Some(mut q) = self.lupa.take() else { return };
        let (t, s, r) = (g.t, g.s, g.contenido);
        q.zona = r;
        l.rect_a(r.0, r.1, r.2, r.3, t.fondo, 250);
        g.zona(r, Accion::Lupa(Toca::Fondo));
        let hc = g.p(38.0);
        let z = (r.0, r.1 + hc, r.2, r.3 - hc);
        q.v.zona = z;
        match &q.v.cont {
            Contenido::Imagen(Imagen::Mapa(_)) => { let f = dibujar_imagen(l, g, z, &mut q.v); if f.2 > 0 { g.zona(f, Accion::Lupa(Toca::Foto)); } }
            Contenido::Nada(e) => { let a = g.ancho(e, 13.0); g.txt(l, e, z.0 as f32 + (z.2 as f32 - a) / 2.0, (z.1 + z.3 / 2) as f32, 13.0, t.tenue); }
            _ => {}
        }
        // Arriba: qué es, cuál de cuántas y los botones.
        g.zona((r.0, r.1, r.2, hc), Accion::Lupa(Toca::Barra));
        let (b, cy) = (g.p(26.0), (r.1 + hc / 2) as f32);
        let by = r.1 + (hc - b) / 2;
        let mut x = r.0 + r.2 - g.p(10.0) - b;
        g.boton(l, Icono::Cerrar, (x, by, b, b), 14.0, false, Accion::Lupa(Toca::Cerrar));
        let web = pagina::es(&q.v.ruta);
        let cabe = r.2 > g.p(560.0);
        let mut texto = |l: &mut Lienzo, g: &mut Grafico, n: &str, a: Toca| {
            let w = g.ancho(n, 11.5) as i32 + g.p(14.0);
            x -= w + g.p(2.0);
            let en = g.zona((x, by, w, b), Accion::Lupa(a));
            if en { l.redondo(x, by, w, b, 6.0 * s, t.sobre, 255); }
            g.txt(l, n, (x + g.p(7.0)) as f32, cy + 4.0 * s, 11.5, if en { t.texto } else { t.tenue });
        };
        if cabe { texto(l, g, if web { "Abrir en el navegador" } else { "Abrir en otra pestaña" }, Toca::Abrir); }
        if q.v.es_imagen() {
            texto(l, g, "+", Toca::Zoom(1));
            texto(l, g, &format!("{} %", (q.v.escala() * 100.0).round()), Toca::Zoom(2));
            texto(l, g, "−", Toca::Zoom(-1));
            if cabe { texto(l, g, "Ajustar", Toca::Zoom(0)); }
        }
        let nx = (r.0 + g.p(16.0)) as f32;
        let cuenta = if v.len() > 1 { format!("{} de {}", i + 1, v.len()) } else { String::new() };
        let sitio = (x as f32 - nx - g.ancho(&cuenta, 11.5) - 24.0 * s).max(0.0);
        let nom = q.v.nombre();
        let a = g.ancho(&nom, 12.5).min(sitio);
        g.txt_max(l, &nom, nx, cy + 4.3 * s, 12.5, sitio, t.texto);
        g.txt(l, &cuenta, nx + a + 10.0 * s, cy + 4.0 * s, 11.5, t.tenue);
        // A los lados, solo hacia donde haya más.
        let k = g.p(38.0);
        for (hay, d, ic, x) in [(i > 0, -1, Icono::Izquierda, r.0 + g.p(14.0)), (i + 1 < v.len(), 1, Icono::Derecha, r.0 + r.2 - g.p(14.0) - k)] {
            if !hay { continue; }
            let c = (x, z.1 + (z.3 - k) / 2, k, k);
            let en = g.zona(c, Accion::Lupa(Toca::Ir(d)));
            l.redondo(c.0, c.1, k, k, k as f32 / 2.0, if en { t.activo } else { t.sobre }, 235);
            l.borde(c.0, c.1, k, k, k as f32 / 2.0, t.linea, 255);
            g.icono(l, ic, (c.0 + k / 2) as f32, (c.1 + k / 2) as f32, 17.0, t.texto);
        }
        self.lupa = Some(q);
    }
}
