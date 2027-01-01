//! La página Memoria: las carpetas a la izquierda y la nota abierta, con su formato. Se escribe ahí mismo, y se ordenan como en Obsidian.
use super::agentes::buscar;
use super::escribir::{Escrito, Parte, Pide};
use super::gestion::{Falla, junta, madre, mudada, nombre, protegida, suelta_en_proyectos};
use super::nota::{llano, resolver};
use super::grafo::Mapa;
use super::{Almacen, Clase, Nota, Proyecto};
use crate::app::{Accion, App, Item, Menu, Orden, Propia, Rect, Renombre, dentro};
use crate::charla::texto::{Adorno, Hoja, Tono, componer};
use crate::iconos::Icono;
use crate::interfaz::Grafico;
use crate::lienzo::{Lienzo, mezclar};
use crate::tema::Tema;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;
use winit::keyboard::{Key, NamedKey};

#[derive(Clone, Debug, PartialEq)]
pub enum Toque {
    Buscar, Plegar(String), Ver(String), /** Un enlace dentro de una nota. */ Enlace(String), /** Escribir o dejar de hacerlo. */ Editar, Nueva, Ajustes, /** Un punto del grafo, o su fondo. */ Mapa(Option<usize>), /** Sin sitio para el grafo al lado, cambia la nota por él. */ VerMapa, /** En una ventana angosta, volver a las carpetas. */ Arbol,
    NuevaCarpeta, PlegarTodo, /** Donde no hay ninguna fila. */ Fondo, Escribe(Parte), /** Lo que se puede hacer con la nota abierta. */ Mas, /** A qué otra carpeta va. */ Donde, Borrar, NoBorrar, /** Otro cambió la nota: quedarse con lo escrito, con lo suyo o con las dos. */ Mia, Suya, Aparte,
}
/// Lo que se elige en un menú de la memoria. Cada uno lleva la ruta de la nota o de la carpeta.
#[derive(Clone, Debug, PartialEq)]
pub enum Gesto { Abrir(String), /** Preguntar en qué carpeta. */ DondeNueva, Nueva(String), NuevaCarpeta(String), Renombrar(String), Duplicar(String), Copiar(String), Cortar(String), Pegar(String), Donde(String), Mover(String, String), /** A la carpeta de este proyecto, que quizá aún no existe. */ AlProyecto(String), Color(String, Option<u32>), EnEditor(String), Eliminar(String), CopiarTexto, CortarTexto, PegarTexto, TodoElTexto }
/// Qué nombre se escribe en el árbol: el de algo que ya está, o el de algo nuevo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Nombra { Cambia, Carpeta, Nota }
/// Lo que se va a eliminar, si la persona dice que sí: cuántas notas lleva dentro y cuántas de fuera la enlazan.
#[derive(Debug, PartialEq)]
struct Borra { ruta: String, carpeta: bool, notas: usize, enlazan: usize }
/// La nota abierta, ya compuesta para ese ancho.
struct Lectura { ancho: i32, s: f32, version: String, hoja: Hoja }
/// Un renglón del árbol: una carpeta con su ruta, o el número de una nota. Y qué tan adentro está.
#[derive(Debug, PartialEq)]
enum Fila { Carpeta(String, usize, bool), Nota(usize, usize), /** Lo que se está creando: solo su nombre. */ Nueva(usize, Nombra) }
#[derive(Default)]
pub struct Pagina {
    pub notas: Vec<Nota>,
    carpetas: Vec<String>,
    colores: BTreeMap<String, u32>,
    /// De qué nota a cuál va cada enlace; si aún no existe, su nombre.
    pub lazos: Vec<(usize, Result<usize, String>)>,
    /// Lo que se busca, si se está buscando.
    pub busca: Option<String>,
    abiertas: HashSet<String>,
    /// La ruta de la nota abierta.
    pub sel: Option<String>,
    leida: Option<Lectura>,
    /// La nota que se está escribiendo.
    escribe: Option<Escrito>,
    /// Lo último que se tocó en el árbol: ahí van las teclas de renombrar, copiar o eliminar.
    marcada: Option<String>,
    /// Se está en el árbol, no en el texto.
    en_filas: bool,
    /// Lo copiado, o lo cortado (`true`).
    lleva: Option<(String, bool)>,
    /// Lo que se arrastra y en qué carpeta caería.
    arrastra: Option<(String, Option<String>)>,
    /// Al quedarse encima con algo a rastras: la carpeta que se abrirá o, sin ella, se recorre el árbol. Y cuándo.
    encima: Option<(Option<String>, Instant)>,
    borra: Option<Borra>,
    /// Hay que recorrer el árbol hasta lo que se está creando.
    busca_fila: bool,
    /// El nombre que se está escribiendo en el árbol: de quién, o en qué carpeta si es nuevo.
    nombra: Option<(String, Nombra, String)>,
    /// El de la carpeta desde donde se abrió: ahí van las notas nuevas de proyecto.
    proyecto: Option<Proyecto>,
    /// Dónde se dibujó el texto de la nota.
    texto_en: (i32, i32),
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
    #[cfg(test)]
    de_prueba: Option<Almacen>,
}
pub fn color(t: &Tema, c: Clase) -> u32 { match c { Clase::Persona => t.acento, Clase::Metodologia => t.verde, Clase::Skill => t.ambar, Clase::Proyecto => t.base[5], Clase::Otra => t.tenue } }
fn clase_de(r: &str) -> Clase { let d = llano(r.split('/').next().unwrap_or("")); Clase::TODAS.into_iter().find(|c| llano(c.carpeta()) == d).unwrap_or(Clase::Otra) }
/// El texto de una nota va un poco más grande que el del chat.
pub const LEER: f32 = 1.1;

/// Qué tan cerca del borde del árbol se recorre al arrastrar.
const BORDE: i32 = 24;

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
    fn casa(&self) -> Result<Almacen, String> {
        #[cfg(test)]
        if let Some(a) = &self.de_prueba { return Ok(a.clone()); }
        super::casa()
    }
    /// Vuelve a leer la carpeta.
    pub fn releer(&mut self) {
        match self.casa() {
            Ok(m) => {
                (self.notas, self.carpetas, self.colores, self.error) = (m.notas(), m.carpetas(), m.colores(), None);
                if let Some(q) = &mut self.escribe && !q.repasar(&m) { self.escribe = None; }
            }
            Err(e) => { self.notas.clear(); self.carpetas.clear(); self.error = Some(e); }
        }
        if let Some(a) = super::aviso() { self.aviso = Some(a); }
        self.ordenar();
    }
    pub fn ordenar(&mut self) {
        // Las cuatro carpetas de siempre, luego las que haya hecho la persona, y al final las sueltas.
        let puesto = |r: &str| { let c = llano(r.split('/').next().unwrap_or("")); Clase::TODAS.iter().position(|k| llano(k.carpeta()) == c).unwrap_or(8) };
        self.notas.sort_by_cached_key(|n| (if n.ruta.contains('/') { puesto(&n.ruta) } else { 9 }, llano(madre(&n.ruta)), llano(&n.titulo)));
        for n in &self.notas { for (i, _) in n.ruta.match_indices('/') { self.carpetas.push(n.ruta[..i].into()); } }
        self.carpetas.sort_by_cached_key(|c| (puesto(c), llano(c), c.clone()));
        self.carpetas.dedup();
        self.lazos = enlazadas(&self.notas);
        self.mapa_viejo = true;
        if self.sel.as_ref().is_some_and(|r| !self.notas.iter().any(|n| n.ruta == *r)) { self.sel = None; }
        if self.sel.is_none() && self.escribe.is_none() { let r = self.notas.first().map(|n| n.ruta.clone()); self.abrir(r); }
    }
    pub fn abrir(&mut self, r: Option<String>) {
        // Al cerrar la que se escribía pudo cambiar de nombre.
        let era = self.escribe.as_ref().and_then(|q| q.ruta.clone());
        if !self.dejar() { return; }
        let r = if era.is_some() && r == era { self.sel.clone() } else { r };
        if self.sel != r { self.baja.1 = 0.0; }
        if let Some(r) = &r { self.desplegar(r); }
        self.marcada = r.clone();
        (self.sel, self.en_arbol, self.en_mapa) = (r, false, false);
    }
    /// La carpeta de lo que se mira se ve siempre.
    fn desplegar(&mut self, r: &str) { for (i, _) in r.match_indices('/') { self.abiertas.insert(r[..i].into()); } }
    /// A la nota de un enlace. Si todavía no existe, se empieza a escribir, como en Obsidian.
    pub fn ir(&mut self, d: &str) { match resolver(&self.notas, d) { Some(i) => self.abrir(Some(self.notas[i].ruta.clone())), None => { let en = self.donde_estoy(); self.empezar(en, nombre(d).into()) } } }

    // ── Escribir ─────────────────────────────────────────────────────────────────
    /// La carpeta de lo que se tocó en el árbol, o la de la nota abierta.
    fn donde_estoy(&self) -> String {
        match &self.marcada { Some(r) if self.carpetas.contains(r) => r.clone(), Some(r) => madre(r).into(), None => self.sel.as_deref().map_or(Clase::Persona.carpeta(), madre).into() }
    }
    /// Suelta en Proyectos no la vería nadie: va a la carpeta del proyecto donde se está.
    fn donde_cabe(&mut self, en: String) -> Option<String> {
        if !suelta_en_proyectos(&en) { return Some(en); }
        match self.proyecto.as_ref().map_or(Err("Elige la carpeta de un proyecto, o crea una".into()), |p| self.casa().and_then(|a| a.apartar(p))) { Ok(d) => Some(d), Err(e) => { self.aviso = Some(e); None } }
    }
    /// Una nota nueva, con su cursor. Sin título no se crea hasta que tenga algo.
    fn empezar(&mut self, en: String, titulo: String) {
        if !self.dejar() { return; }
        let Some(en) = self.donde_cabe(en) else { return };
        let ya = !titulo.is_empty();
        let mut q = Escrito::nuevo(en, titulo);
        q.antes = self.sel.take();
        (self.escribe, self.busca, self.en_filas, self.en_arbol, self.en_mapa, self.baja.1) = (Some(q), None, false, false, false, 0.0);
        if ya { self.guardar(true); }
    }
    fn escribir(&mut self) {
        if self.escribe.is_some() { return; }
        let Some(r) = self.sel.clone() else { return };
        match self.casa().and_then(|a| Escrito::abrir(&a, &r)) { Ok(q) => { self.escribe = Some(q); (self.en_filas, self.en_mapa) = (false, false); } Err(e) => self.aviso = Some(e) }
    }
    /// Guarda lo escrito. `false`: no se pudo, y sigue en pantalla para no perderlo.
    pub fn guardar(&mut self, todo: bool) -> bool {
        let Some(mut q) = self.escribe.take() else { return true };
        let habia = q.sucio();
        let r = self.casa().map_err(Falla::Otra).and_then(|a| q.guardar(&a, todo));
        let (ruta, bien) = (q.ruta.clone(), r.is_ok());
        if let Err(Falla::Otra(e)) = &r { q.falla = Some(format!("No se guardó: {e}")); q.guarda = Some(Instant::now() + std::time::Duration::from_secs(5)); }
        self.escribe = Some(q);
        match (r, &ruta) {
            (Ok(Some((de, mal))), Some(a)) => { if de.is_empty() { self.sel = Some(a.clone()); self.marcada = self.sel.clone(); self.desplegar(a); } self.mudar(&de, a, mal); }
            // Solo cambió el texto: basta con volver a leer esa.
            (Ok(None), Some(a)) if habia => if let Ok(n) = self.casa().and_then(|c| c.leer(a)) { if let Some(v) = self.notas.iter_mut().find(|n| n.ruta == *a) { *v = n; } else { self.notas.push(n); } self.ordenar(); },
            _ => {}
        }
        bien
    }
    /// Termina de escribir, guardando. Si otro cambió la nota, lo de aquí queda en una aparte.
    pub fn dejar(&mut self) -> bool {
        let Some(q) = &self.escribe else { return true };
        if !q.choque && !self.guardar(true) && !self.escribe.as_ref().is_some_and(|q| q.choque) { return false; }
        let Some(q) = &self.escribe else { return true };
        if q.choque {
            match self.casa().and_then(|a| q.aparte(&a)) { Ok(r) => self.aviso = Some(format!("Otro cambió la nota: lo que escribiste está en «{}»", nombre(&r).trim_end_matches(".md"))), Err(e) => { self.aviso = Some(e); return false; } }
        } else if let Some(e) = &q.falla { self.aviso = Some(e.clone()); }
        let q = self.escribe.take().unwrap();
        if q.ruta.is_none() { self.sel = q.antes; }
        self.leida = None;
        self.releer();
        true
    }
    /// Se cierra todo: lo que no se pudo guardar en su sitio queda en un archivo. Devuelve cuál.
    pub fn cerrar(&mut self) -> Option<PathBuf> {
        if self.dejar() { return None; }
        let t = self.escribe.take()?.crudo()?;
        let p = crate::config::dir_estado().join(format!("nota-sin-guardar-{}.md", crate::terminal::ahora_ms()));
        std::fs::write(&p, t).ok().map(|_| p)
    }

    // ── Mover, copiar y eliminar ─────────────────────────────────────────────────
    /// Algo cambió de ruta: lo que se está mirando lo sigue.
    fn mudar(&mut self, de: &str, a: &str, mal: usize) {
        if !de.is_empty() {
            let va = |r: &mut Option<String>| if let Some(n) = r.as_deref().and_then(|r| mudada(r, de, a)) { *r = Some(n); };
            va(&mut self.sel);
            va(&mut self.marcada);
            self.abiertas = std::mem::take(&mut self.abiertas).into_iter().map(|r| mudada(&r, de, a).unwrap_or(r)).collect();
            if let Some((r, _)) = &mut self.lleva && let Some(n) = mudada(r, de, a) { *r = n; }
            self.desplegar(a);
        }
        self.releer();
        if mal > 0 { self.aviso = Some(format!("En {mal} {} no se pudo corregir el enlace", if mal == 1 { "nota" } else { "notas" })); }
    }
    fn hecho(&mut self, de: &str, r: Result<(String, usize), String>) { match r { Ok((a, mal)) => { self.mudar(de, &a, mal); self.marcada = Some(a); } Err(e) => self.aviso = Some(e) } }
    fn renombrar(&mut self, r: &str, t: &str) { if self.dejar() { let q = self.casa().and_then(|a| a.renombrar(r, t)); self.hecho(r, q); } }
    fn mover(&mut self, r: &str, d: &str) { if madre(r) != d && self.dejar() { let q = self.casa().and_then(|a| a.mover_a(r, d)); self.hecho(r, q); } }
    fn carpeta_nueva(&mut self, en: &str, t: &str) { match self.casa().and_then(|a| a.nueva_carpeta(en, t)) { Ok(r) => { self.desplegar(&r); self.abiertas.insert(r.clone()); self.releer(); self.marcada = Some(r); } Err(e) => self.aviso = Some(e) } }
    fn copia(&mut self, r: &str, d: &str) { if self.dejar() { match self.casa().and_then(|a| a.copiar(r, d)) { Ok(n) => { self.releer(); self.abrir(Some(n)); } Err(e) => self.aviso = Some(e) } } }
    fn pegar(&mut self, d: &str) { match self.lleva.clone() { Some((r, true)) => { self.lleva = None; self.mover(&r, d); } Some((r, false)) => self.copia(&r, d), None => {} } }
    fn es_carpeta(&self, r: &str) -> bool { self.carpetas.iter().any(|c| c == r) }
    /// Pregunta antes de eliminar, siempre.
    fn pedir_borrar(&mut self, r: &str) {
        if !self.dejar() { return; }
        let carpeta = self.es_carpeta(r);
        if carpeta && protegida(r) { self.aviso = Some(format!("«{r}» es una de las carpetas de la memoria: se queda")); return; }
        let va: HashSet<usize> = self.notas.iter().enumerate().filter(|(_, n)| mudada(&n.ruta, r, "").is_some()).map(|x| x.0).collect();
        if !carpeta && va.is_empty() { return; }
        let enlazan = self.lazos.iter().filter(|(a, b)| !va.contains(a) && matches!(b, Ok(b) if va.contains(b))).map(|z| z.0).collect::<HashSet<_>>().len();
        self.borra = Some(Borra { ruta: r.into(), carpeta, notas: va.len(), enlazan });
    }
    fn color_de(&self, r: &str) -> Option<u32> { std::iter::successors(Some(r), |r| r.rsplit_once('/').map(|x| x.0)).find_map(|r| self.colores.get(r).copied()) }
    /// Cómo se la nombra en un enlace: por su título, o con la ruta si hay otra que se llama igual.
    fn enlace_a(&self, r: &str) -> String { let t = nombre(r).trim_end_matches(".md"); if resolver(&self.notas, t).is_some_and(|i| self.notas[i].ruta == r) { t.into() } else { r.trim_end_matches(".md").into() } }
    fn elegida(&self) -> Option<usize> { let r = self.sel.as_ref()?; self.notas.iter().position(|n| n.ruta == *r) }
    fn filas(&self) -> Vec<Fila> {
        let q = self.busca.as_deref().unwrap_or("").trim();
        let hay: Option<HashSet<&str>> = (!q.is_empty()).then(|| buscar(&self.notas, q).into_iter().map(|n| n.ruta.as_str()).collect());
        // Lo que tiene dentro cada carpeta. Buscando, solo las que llevan a algo.
        let mut de: HashMap<&str, (Vec<&str>, Vec<usize>)> = HashMap::new();
        for (i, n) in self.notas.iter().enumerate() { if hay.as_ref().is_none_or(|h| h.contains(n.ruta.as_str())) { de.entry(madre(&n.ruta)).or_default().1.push(i); } }
        let lleva: HashSet<&str> = de.keys().flat_map(|d| std::iter::successors(Some(*d), |d| d.rsplit_once('/').map(|x| x.0))).collect();
        for c in &self.carpetas { if hay.is_none() || lleva.contains(c.as_str()) { de.entry(madre(c)).or_default().0.push(c); } }
        let nueva = self.nombra.as_ref().filter(|n| n.1 != Nombra::Cambia).map(|n| (n.0.as_str(), n.1));
        let mut v = vec![];
        self.bajar("", 0, &de, hay.is_some(), nueva, &mut v);
        v
    }
    /// Primero sus carpetas y luego sus notas, de arriba abajo.
    fn bajar(&self, d: &str, hondo: usize, de: &HashMap<&str, (Vec<&str>, Vec<usize>)>, todo: bool, nueva: Option<(&str, Nombra)>, v: &mut Vec<Fila>) {
        // La carpeta nueva se escribe arriba; la nota, donde empiezan las notas.
        if nueva == Some((d, Nombra::Carpeta)) { v.push(Fila::Nueva(hondo, Nombra::Carpeta)); }
        let (dirs, notas) = de.get(d).map_or((&[][..], &[][..]), |x| (&x.0, &x.1));
        for c in dirs {
            let abierta = todo || self.abiertas.contains(*c) || nueva.is_some_and(|n| n.0 == *c);
            v.push(Fila::Carpeta(c.to_string(), hondo, abierta));
            if abierta { self.bajar(c, hondo + 1, de, todo, nueva, v); }
        }
        if nueva == Some((d, Nombra::Nota)) { v.push(Fila::Nueva(hondo, Nombra::Nota)); }
        v.extend(notas.iter().map(|i| Fila::Nota(*i, hondo)));
    }
    /// Los directorios donde puede ir una nota nueva: los de siempre y, si es otro, donde se está.
    fn donde_nueva(&self) -> Vec<Item> {
        let va = |d: &str| Item::Op(d.replace('/', " / "), String::new(), Orden::Memoria(Gesto::Nueva(d.into())), true);
        let aqui = self.donde_estoy();
        let mut v: Vec<Item> = Clase::TODAS.into_iter().filter(|c| *c != Clase::Proyecto || self.proyecto.is_some()).map(|c| va(c.carpeta())).collect();
        if !aqui.is_empty() && !protegida(&aqui) { v.extend([Item::Sep, va(&aqui)]); }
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
        let hay = self.elegida().is_some() || self.escribe.is_some();
        if angosta && (self.en_arbol || !hay) { self.pintar_arbol(l, g, r); return self.pintar_borra(l, g, r); }
        let ancho = if angosta { 0 } else { g.p(220.0) };
        if !angosta { self.pintar_arbol(l, g, (x, y, ancho, h)); }
        let todo = r;
        let (x, w) = (x + ancho, w - ancho);
        // El grafo va al lado. Si no cabe, queda detrás de un botón.
        let al_lado = w >= g.p(660.0);
        let nota = if al_lado { w * 52 / 100 } else { w };
        if al_lado || !self.en_mapa { self.pintar_nota(l, g, (x, y, nota, h), angosta, !al_lado); }
        if !hay {}
        else if al_lado { l.rect(x + nota, y, 1, h, g.t.linea); self.pintar_mapa(l, g, (x + nota + 1, y, w - nota - 1, h)); }
        else if self.en_mapa {
            self.pintar_mapa(l, g, (x, y, w, h));
            let lado = g.p(30.0);
            g.boton(l, Icono::Grafo, (x + w - 3 * lado - g.p(16.0), y + g.p(10.0), lado, lado), 15.0, true, Accion::Memoria(Toque::VerMapa));
        }
        self.pintar_arrastre(l, g);
        self.pintar_borra(l, g, todo);
    }
    /// Lo que se arrastra, junto al ratón.
    fn pintar_arrastre(&self, l: &mut Lienzo, g: &mut Grafico) {
        let Some((r, d)) = &self.arrastra else { return };
        let (t, n) = (g.t, nombre(r).trim_end_matches(".md"));
        let s = match d { Some(d) => format!("{n}  →  {}", if d.is_empty() { "Memoria" } else { nombre(d) }), None => n.into() };
        let (w, h) = (g.ancho(&s, 12.0) as i32 + g.p(20.0), g.p(26.0));
        let (x, y) = ((g.raton.0 as i32 + g.p(12.0)).min(l.w - w).max(0), g.raton.1 as i32 + g.p(10.0));
        l.redondo(x, y, w, h, 6.0 * g.s, t.sobre, 255);
        l.borde(x, y, w, h, 6.0 * g.s, if d.is_some() { t.acento } else { t.linea }, 255);
        g.txt(l, &s, (x + g.p(10.0)) as f32, y as f32 + 17.2 * g.s, 12.0, t.texto);
    }
    fn pintar_borra(&self, l: &mut Lienzo, g: &mut Grafico, r: Rect) {
        let Some(b) = &self.borra else { return };
        let t = g.t;
        l.rect_a(r.0, r.1, r.2, r.3, 0, 140);
        g.zona(r, Accion::Memoria(Toque::NoBorrar));
        let w = g.p(400.0).min(r.2 - g.p(20.0));
        let m = g.p(20.0);
        let n = nombre(&b.ruta);
        let tit = if b.carpeta { format!("¿Eliminar la carpeta «{n}»?") } else { format!("¿Eliminar «{}»?", n.trim_end_matches(".md")) };
        let notas = |n: usize| if n == 1 { "1 nota".to_string() } else { format!("{n} notas") };
        let mut dice = vec![];
        if b.carpeta { dice.push(if b.notas == 0 { "Está vacía.".into() } else { format!("Lleva dentro {}.", notas(b.notas)) }); }
        match b.enlazan { 0 => {} 1 => dice.push("Otra nota enlaza aquí: ese enlace quedará sin destino.".into()), n => dice.push(format!("Otras {n} notas enlazan aquí: esos enlaces quedarán sin destino.")) }
        dice.push("Va a la papelera, de donde se puede recuperar.".into());
        // Se mide antes: un nombre largo ocupa más de un renglón.
        let filas = |g: &mut Grafico, s: &str, tam: f32, cara: u8| partir_en(g, s, w - 2 * m, tam, cara).len() as i32 * g.p(tam * 1.4);
        let h = g.p(26.0) + filas(g, &tit, 15.0, crate::fuentes::UI_B) + g.p(8.0) + dice.iter().map(|s| filas(g, s, 12.5, crate::fuentes::UI) + g.p(4.0)).sum::<i32>() + g.p(62.0);
        let (x, y) = (r.0 + (r.2 - w) / 2, (r.1 + (r.3 - h) / 2 - g.p(20.0)).max(r.1));
        crate::avisos::caja(l, g, (x, y, w, h));
        g.zona((x, y, w, h), Accion::Nada);
        let mut cy = parrafo_b(l, g, &tit, (x + m, y + g.p(20.0), w - 2 * m), 15.0, t.texto) + g.p(8.0);
        for s in &dice { cy = parrafo(l, g, s, (x + m, cy, w - 2 * m), 12.5, t.tenue) + g.p(4.0); }
        let mut bx = x + w - g.p(14.0);
        for (s, q) in [("Eliminar", Toque::Borrar), ("Cancelar", Toque::NoBorrar)] {
            let si = q == Toque::Borrar;
            let an = g.ancho(s, 12.5) as i32 + g.p(26.0);
            bx -= an;
            let z = (bx, y + h - g.p(44.0), an, g.p(30.0));
            let en = g.zona(z, Accion::Memoria(q));
            l.redondo(z.0, z.1, z.2, z.3, 7.0 * g.s, if si { mezclar(t.fondo, t.rojo, if en { 235 } else { 200 }) } else if en { t.activo } else { mezclar(t.fondo, t.texto, 34) }, 255);
            g.txt(l, s, (bx + g.p(13.0)) as f32, (z.1 + z.3 / 2) as f32 + 4.4 * g.s, 12.5, if si { 0xffffff } else { t.texto });
            bx -= g.p(8.0);
        }
    }
    fn pintar_mapa(&mut self, l: &mut Lienzo, g: &mut Grafico, r: Rect) {
        if std::mem::take(&mut self.mapa_viejo) { self.mapa.poner(&self.notas, &self.lazos); }
        self.zonas.2 = r;
        let q = self.busca.as_deref().unwrap_or("").trim();
        let hay: Option<HashSet<usize>> = (!q.is_empty()).then(|| { let v: HashSet<&str> = buscar(&self.notas, q).into_iter().map(|n| n.ruta.as_str()).collect(); (0..self.notas.len()).filter(|i| v.contains(self.notas[*i].ruta.as_str())).collect() });
        let mut m = std::mem::take(&mut self.mapa);
        m.pintar(l, g, r, self.elegida(), self.sobre, hay.as_ref(), &|r| self.color_de(r));
        self.mapa = m;
    }
    fn pintar_arbol(&mut self, l: &mut Lienzo, g: &mut Grafico, r: Rect) {
        let t = g.t;
        let (x, y, w, h) = r;
        l.barra(x, y, w, h, t.barra);
        let (lado, m) = (g.p(30.0), g.p(10.0));
        let mut cy = y + m;
        let toque = Accion::Memoria;
        let botones = [(Icono::Nuevo, false, Toque::Nueva, "Nueva nota"), (Icono::CarpetaNueva, false, Toque::NuevaCarpeta, "Nueva carpeta"), (Icono::Buscar, self.busca.is_some(), Toque::Buscar, "Buscar"), (Icono::PlegarTodo, false, Toque::PlegarTodo, "Plegar todo")];
        for (i, (ic, si, q, s)) in botones.into_iter().enumerate() {
            let z = (x + m + i as i32 * (lado + g.p(4.0)), cy, lado, lado);
            g.boton(l, ic, z, 15.0, si, toque(q));
            g.explica(z, || s.into());
        }
        cy += lado + g.p(6.0);
        if let Some(q) = &self.busca { campo(l, g, (x + m, cy + g.p(2.0), w - 2 * m, g.p(31.0)), q, "Buscar"); cy += g.p(41.0); }
        for (s, c) in [(self.error.clone(), t.rojo), (self.aviso.clone(), t.ambar)] { if let Some(s) = s { cy = parrafo(l, g, &s, (x + g.p(14.0), cy, w - g.p(28.0)), 12.0, c) + g.p(8.0); } }
        let pie = g.p(42.0);
        let zl = (x, cy, w, (y + h - pie - cy).max(0));
        self.zonas.0 = zl;
        let v = l.recortar(zl.0, zl.1, zl.2, zl.3);
        let desde = g.zonas.len();
        g.zona(zl, toque(Toque::Fondo));
        let cae = self.arrastra.as_ref().and_then(|a| a.1.as_deref());
        if cae == Some("") { l.borde(zl.0 + g.p(4.0), zl.1, zl.2 - g.p(8.0), zl.3 - g.p(4.0), 6.0 * g.s, t.acento, 255); }
        let nombra = |de: &str| self.nombra.as_ref().filter(|n| n.0 == de && n.1 == Nombra::Cambia).map(|n| n.2.clone());
        let filas = self.filas();
        let paso = g.p(29.0);
        self.tope.0 = (filas.len() as i32 * paso + g.p(12.0) - zl.3).max(0) as f32;
        if std::mem::take(&mut self.busca_fila) && let Some(k) = filas.iter().position(|f| matches!(f, Fila::Nueva(..))) { let y = (k as i32 * paso) as f32; self.baja.0 = self.baja.0.clamp((y + 2.0 * paso as f32 - zl.3 as f32).max(0.0), y); }
        self.baja.0 = self.baja.0.clamp(0.0, self.tope.0);
        if filas.is_empty() && self.error.is_none() { g.txt_max(l, if self.notas.is_empty() { "Todavía no hay notas" } else { "Nada coincide" }, (x + g.p(14.0)) as f32, (cy + g.p(18.0)) as f32, 12.5, (w - g.p(28.0)) as f32, t.apagado); }
        for (k, f) in filas.into_iter().enumerate() {
            let fy = cy + g.p(4.0) + k as i32 * paso - self.baja.0 as i32;
            if fy + paso < zl.1 || fy > zl.1 + zl.3 { continue; }
            let z = (x + g.p(8.0), fy, w - g.p(16.0), paso);
            let sangra = |n: usize| g.p(14.0 * n as f32);
            let de_nota = |n: usize| if n == 0 { g.p(23.0) } else { g.p(33.0 + 14.0 * (n - 1) as f32) };
            let (base, medio) = (fy as f32 + 19.0 * g.s, (fy + paso / 2) as f32);
            // Al arrastrar se marca toda la carpeta donde caería.
            let ruta = match &f { Fila::Carpeta(d, ..) => d.as_str(), Fila::Nota(i, _) => &self.notas[*i].ruta, Fila::Nueva(..) => "" };
            if cae.is_some_and(|c| !c.is_empty() && mudada(ruta, c, "").is_some()) { l.rect_a(z.0, z.1, z.2, z.3, t.acento, 38); }
            match f {
                Fila::Nueva(n, q) => if let Some((_, _, s)) = &self.nombra {
                    let dx = if q == Nombra::Carpeta { sangra(n) + g.p(23.0) } else { de_nota(n) };
                    nombrar(l, g, z, z.0 + dx, s);
                },
                Fila::Carpeta(d, n, abierta) => {
                    let dx = sangra(n);
                    if let Some(s) = nombra(&d) { nombrar(l, g, z, z.0 + dx + g.p(23.0), &s); continue; }
                    let titulo = nombre(&d).to_string();
                    let act = self.en_filas && self.marcada.as_ref() == Some(&d);
                    let (cae, suyo) = (cae == Some(d.as_str()), self.colores.get(&d).copied());
                    if g.zona(z, toque(Toque::Plegar(d))) || act { l.redondo(z.0, z.1, z.2, z.3, 6.0 * g.s, if act { t.activo } else { t.sobre }, 255); }
                    if cae { l.borde(z.0, z.1, z.2, z.3, 6.0 * g.s, t.acento, 255); }
                    g.icono(l, if abierta { Icono::Abajo } else { Icono::Derecha }, (z.0 + dx + g.p(10.0)) as f32, medio, 11.0, suyo.unwrap_or(t.apagado));
                    g.txt_max(l, &titulo, (z.0 + dx + g.p(23.0)) as f32, base, 13.5, (z.2 - dx - g.p(30.0)) as f32, suyo.unwrap_or(mezclar(t.tenue, t.texto, 140)));
                }
                Fila::Nota(i, n) => {
                    let nota = &self.notas[i];
                    let dx = de_nota(n);
                    if let Some(s) = nombra(&nota.ruta) { nombrar(l, g, z, z.0 + dx, &s); continue; }
                    let act = self.sel.as_ref() == Some(&nota.ruta) || self.en_filas && self.marcada.as_ref() == Some(&nota.ruta);
                    // Lo cortado espera a que se pegue.
                    let ido = matches!(&self.lleva, Some((r, true)) if *r == nota.ruta);
                    let en = g.zona(z, toque(Toque::Ver(nota.ruta.clone())));
                    if en { self.sobre = Some(i); }
                    if act || en { l.redondo(z.0, z.1, z.2, z.3, 6.0 * g.s, if act { t.activo } else { t.sobre }, 255); }
                    let mal = nota.secreta;
                    g.txt_max(l, &nota.titulo, (z.0 + dx) as f32, base, 13.5, (z.2 - dx - g.p(if mal { 22.0 } else { 10.0 })) as f32, match self.colores.get(&nota.ruta) { _ if ido => t.apagado, Some(c) => *c, None if act => t.texto, None => t.tenue });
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
    fn pintar_nota(&mut self, l: &mut Lienzo, g: &mut Grafico, r: Rect, angosta: bool, con_mapa: bool) {
        let t = g.t;
        let (x, y, w, h) = r;
        if self.escribe.is_some() { return self.pintar_escrito(l, g, r, angosta, con_mapa); }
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
        g.zona(r, Accion::Memoria(Toque::Escribe(Parte::Cuerpo)));
        let lado = g.p(30.0);
        let (x0, arriba) = (x + m, y + g.p(if angosta { 50.0 } else { 42.0 }) - self.baja.1 as i32);
        let mut cy = parrafo_b(l, g, &n.titulo, (x0, arriba, an.min(w - m - if con_mapa { 3 } else { 2 } * lado - g.p(18.0))), 25.0, t.texto) + g.p(8.0);
        g.zona((x0, arriba, an, cy - arriba), Accion::Memoria(Toque::Escribe(Parte::Titulo)));
        self.pintar_donde(l, g, (x0, cy, an), &n.ruta);
        cy += g.p(36.0);
        if n.secreta { cy = parrafo(l, g, "Parece tener una contraseña o una clave, así que los agentes no la reciben. Pásala al Baúl y quítala de aquí.", (x0, cy, an), 13.0, t.rojo) + g.p(16.0); }
        // El resumen es lo que reciben los agentes al empezar: se ve si no es la primera línea del texto.
        if !n.resumen.is_empty() && !llano(&n.cuerpo).starts_with(llano(&n.resumen).trim_end_matches('…')) { let y0 = cy; cy = parrafo(l, g, &n.resumen, (x0, cy, an), 14.5, t.tenue); g.zona((x0, y0, an, cy - y0), Accion::Memoria(Toque::Escribe(Parte::Resumen))); cy += g.p(14.0); }
        self.texto_en = (x0, cy);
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
                let c = match r.e.tono { Tono::Texto if r.e.cara == crate::fuentes::UI_B => t.texto, Tono::Texto => mezclar(t.tenue, t.texto, 150), Tono::Tenue => t.tenue, Tono::Apagado => t.apagado, Tono::Acento => t.acento, Tono::Azul => t.base[4], Tono::Verde => t.verde, Tono::Rojo => t.rojo, Tono::Codigo(n) => t.tono(n) };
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
        self.pintar_botones(l, g, r, angosta, con_mapa, false);
        barra(l, g, r, self.baja.1, self.tope.1);
        l.clip = v;
    }
    /// En qué carpeta está. Al tocarla se elige otra.
    fn pintar_donde(&self, l: &mut Lienzo, g: &mut Grafico, (x, y, w): (i32, i32, i32), r: &str) {
        let (t, d) = (g.t, madre(r));
        let s = if d.is_empty() { "Sin carpeta".to_string() } else { d.replace('/', "  /  ") };
        let puede = self.sel.is_some();
        let an = (g.ancho(&s, 12.5) as i32).min(w - g.p(30.0));
        let en = puede && g.zona((x, y - g.p(5.0), an + g.p(32.0), g.p(24.0)), Accion::Memoria(Toque::Donde));
        let medio = (y + g.p(7.0)) as f32;
        l.circulo((x + g.p(4.0)) as f32, medio, 4.0 * g.s, self.color_de(r).unwrap_or(color(&t, clase_de(d))));
        g.txt_max(l, &s, (x + g.p(15.0)) as f32, medio + 4.5 * g.s, 12.5, an as f32 + 1.0, if en { t.texto } else { t.tenue });
        if puede { g.icono(l, Icono::Abajo, (x + an + g.p(24.0)) as f32, medio, 10.0, if en { t.texto } else { t.apagado }); }
    }
    fn pintar_botones(&self, l: &mut Lienzo, g: &mut Grafico, (x, y, w, _): Rect, angosta: bool, con_mapa: bool, escribe: bool) {
        let (lado, ty) = (g.p(30.0), y + g.p(10.0));
        if angosta { g.boton(l, Icono::Volver, (x + g.p(12.0), ty, lado, lado), 15.0, false, Accion::Memoria(Toque::Arbol)); }
        let lapiz = (if escribe { Icono::Ojo } else { Icono::Lapiz }, Toque::Editar, if escribe { "Leer  ·  Ctrl+E" } else { "Escribir  ·  Ctrl+E" });
        for (i, (ic, q, s)) in [(Icono::Puntos, Toque::Mas, "Más"), lapiz, (Icono::Grafo, Toque::VerMapa, "Grafo")].into_iter().take(if con_mapa { 3 } else { 2 }).enumerate() {
            // Una que aún no se crea no tiene nada más que hacerle.
            if q == Toque::Mas && self.sel.is_none() { continue; }
            let z = (x + w - (i as i32 + 1) * lado - g.p(12.0 + 2.0 * i as f32), ty, lado, lado);
            g.boton(l, ic, z, 15.0, false, Accion::Memoria(q));
            g.explica(z, || s.into());
        }
    }
    /// La nota, mientras se escribe: los mismos sitios que al leerla.
    fn pintar_escrito(&mut self, l: &mut Lienzo, g: &mut Grafico, r: Rect, angosta: bool, con_mapa: bool) {
        let Some(mut q) = self.escribe.take() else { return };
        let (t, (x, y, w, h)) = (g.t, r);
        let m = if w < g.p(460.0) { g.p(22.0) } else { g.p(44.0) };
        let an = (w - 2 * m).clamp(1, g.p(560.0));
        let titulo = an.min(w - m - if con_mapa { 3 } else { 2 } * g.p(30.0) - g.p(18.0)).max(1);
        self.zonas.1 = r;
        let (corte, desde) = (l.recortar(x, y, w, h), g.zonas.len());
        let ruta = q.ruta.clone().unwrap_or_else(|| junta(&q.carpeta, "nueva"));
        let mut baja = self.baja.1;
        self.tope.1 = q.pintar(l, g, r, (x + m, y + g.p(if angosta { 50.0 } else { 42.0 })), (titulo, an), &mut baja, !self.en_filas && self.borra.is_none(), &mut |l, g, y| self.pintar_donde(l, g, (x + m, y, an), &ruta));
        self.baja.1 = baja;
        recortar_zonas(g, desde, r);
        self.pintar_botones(l, g, r, angosta, con_mapa, true);
        // Abajo, lo que hay que saber antes de seguir.
        let dice = if q.choque { Some(("Otro cambió esta nota mientras escribías.".to_string(), t.ambar)) } else { q.falla.clone().map(|f| (f, t.rojo)) };
        if let Some((s, c)) = dice {
            let bw = w - g.p(24.0);
            let filas = partir_en(g, &s, bw - g.p(28.0), 12.5, crate::fuentes::UI).len() as i32;
            let bh = filas * g.p(17.5) + g.p(18.0) + if q.choque { g.p(36.0) } else { 0 };
            let (bx, by) = (x + g.p(12.0), y + h - bh - g.p(12.0));
            l.redondo(bx, by, bw, bh, 9.0 * g.s, mezclar(t.fondo, t.texto, 26), 255);
            l.borde(bx, by, bw, bh, 9.0 * g.s, c, 255);
            g.zona((bx, by, bw, bh), Accion::Nada);
            let fy = parrafo(l, g, &s, (bx + g.p(14.0), by + g.p(8.0), bw - g.p(28.0)), 12.5, t.texto) + g.p(6.0);
            let mut px = bx + g.p(14.0);
            if q.choque { for (s, a) in [("Usar lo mío", Toque::Mia), ("Usar lo suyo", Toque::Suya), ("Guardar las dos", Toque::Aparte)] {
                let z = (px, fy, g.ancho(s, 12.0) as i32 + g.p(20.0), g.p(27.0));
                let en = g.zona(z, Accion::Memoria(a));
                l.redondo(z.0, z.1, z.2, z.3, 6.0 * g.s, if en { t.activo } else { mezclar(t.fondo, t.texto, 50) }, 255);
                g.txt(l, s, (z.0 + g.p(10.0)) as f32, z.1 as f32 + 17.8 * g.s, 12.0, t.texto);
                px += z.2 + g.p(6.0);
            } }
        }
        barra(l, g, r, self.baja.1, self.tope.1);
        l.clip = corte;
        self.escribe = Some(q);
    }
    /// En qué letra del texto cae lo que se tocó al leer. Se busca cada trozo en orden: las marcas no se ven, así que no se puede contar.
    fn letra_leida(&self, g: &mut Grafico, x: f32, y: f32) -> usize {
        let (Some(q), Some(i)) = (&self.leida, self.elegida()) else { return 0 };
        let c = &self.notas[i].cuerpo;
        let y = y as i32 - self.texto_en.1;
        let Some(k) = q.hoja.lineas.iter().position(|f| y < f.y + f.h) else { return c.len() };
        let mut letra = q.hoja.lineas[k].letra_en(x - self.texto_en.0 as f32, q.s, &mut |cara, px, c| g.fuentes.ancho(cara, px, c.encode_utf8(&mut [0; 4])));
        let mut en = 0;
        for (j, f) in q.hoja.lineas[..=k].iter().enumerate() { for t in &f.trozos {
            let a = c[en..].find(t.t.as_str()).map(|a| en + a);
            let n = t.t.chars().count();
            if j == k && letra <= n { return a.map_or(en, |a| a + t.t.chars().take(letra).map(char::len_utf8).sum::<usize>()); }
            if j == k { letra -= n; }
            if let Some(a) = a { en = a + t.t.len(); }
        } }
        en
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
fn visible(t: &str) -> std::borrow::Cow<'_, str> { match t.char_indices().nth(40_000) { Some((i, _)) => format!("{}…\n\n*La nota sigue: al escribir se ve entera.*", &t[..i]).into(), None => t.into() } }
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
fn partir_en(g: &mut Grafico, s: &str, w: i32, tam: f32, cara: u8) -> Vec<String> {
    let mut r = String::new();
    let mut v = vec![];
    for p in s.split(' ') {
        let q = if r.is_empty() { p.to_string() } else { format!("{r} {p}") };
        if !r.is_empty() && g.fuentes.ancho(cara, tam * g.s, &q) > w as f32 { v.push(std::mem::replace(&mut r, p.into())); } else { r = q; }
    }
    v.push(r);
    v
}
/// Texto en los renglones que haga falta. Devuelve dónde acaba.
fn renglones(l: &mut Lienzo, g: &mut Grafico, s: &str, (x, mut y, w): (i32, i32, i32), tam: f32, c: u32, cara: u8) -> i32 {
    for f in partir_en(g, s, w, tam, cara) { let alto = g.p(tam * 1.4); g.fuentes.texto_max(l, cara, tam * g.s, &f, x as f32, y as f32 + tam * 1.05 * g.s, w as f32, c); y += alto; }
    y
}
/// La fila cuyo nombre se está escribiendo.
fn nombrar(l: &mut Lienzo, g: &mut Grafico, z: Rect, tx: i32, s: &str) {
    let t = g.t;
    let x = tx - g.p(6.0);
    g.zona(z, Accion::Nada);
    l.redondo(x, z.1 + 1, z.0 + z.2 - x, z.3 - 2, 5.0 * g.s, t.fondo, 255);
    l.borde(x, z.1 + 1, z.0 + z.2 - x, z.3 - 2, 5.0 * g.s, t.acento, 255);
    // Si no cabe, se ve el final, que es donde se escribe.
    let mut v = format!("{s}▏");
    while v.chars().count() > 1 && g.ancho(&v, 13.5) > (z.0 + z.2 - tx - g.p(6.0)) as f32 { v.remove(0); }
    g.txt(l, &v, tx as f32, z.1 as f32 + 19.0 * g.s, 13.5, t.texto);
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
        let nombra = match &self.renombra { Some((Renombre::Memoria(r, que), t)) => Some((r.clone(), *que, t.clone())), _ => None };
        if let Some(m) = &mut self.mem { m.nombra = nombra; m.pintar(l, g, r); }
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
        m.en_filas = matches!(q, Toque::Plegar(_) | Toque::Ver(_) | Toque::Fondo | Toque::PlegarTodo);
        match q {
            Toque::Buscar => { m.busca = if m.busca.is_some() { None } else { Some(String::new()) }; m.en_filas = true; m.baja.0 = 0.0; }
            Toque::Plegar(d) => { if !m.abiertas.remove(&d) { m.abiertas.insert(d.clone()); } m.marcada = Some(d); }
            Toque::PlegarTodo => m.abiertas.clear(),
            Toque::Ver(r) => m.abrir(Some(r)),
            Toque::Arbol => if m.dejar() { m.en_arbol = true; },
            Toque::VerMapa => m.en_mapa = !m.en_mapa,
            // Estos se atienden al pulsar, y el grafo al soltar.
            Toque::Mapa(_) | Toque::Escribe(_) | Toque::Fondo => {}
            Toque::Enlace(u) => match nota_de(&u) {
                Some(d) => m.ir(&d),
                None if u.starts_with("https://") || u.starts_with("http://") => crate::app::abrir_fuera(&u),
                None => {}
            },
            Toque::Editar => if m.escribe.is_some() { m.dejar(); } else { m.escribir(); },
            Toque::Nueva => {
                let z = m.zonas.0;
                let (x, y) = if z.2 > 0 { (z.0 as f32 + 10.0, z.1 as f32) } else { self.raton };
                let items = m.donde_nueva();
                self.menu = Some(Menu { x, y, items, panel: self.foco() });
            }
            Toque::NuevaCarpeta => { let en = m.donde_estoy(); self.gesto_memoria(Gesto::NuevaCarpeta(en)); }
            Toque::Mas | Toque::Donde => if let Some(r) = m.sel.clone() { let (x, y) = self.raton; if q == Toque::Mas { self.menu_memoria(Toque::Ver(r), x, y); } else { self.gesto_memoria(Gesto::Donde(r)); } },
            Toque::NoBorrar => m.borra = None,
            Toque::Borrar => if let Some(b) = m.borra.take() {
                match m.casa().and_then(|a| { let p = a.sitio(&b.ruta)?.0; a.olvidar(&b.ruta); Ok(p) }) { Ok(p) => self.a_la_papelera(vec![p]), Err(e) => m.aviso = Some(e) }
            },
            Toque::Mia | Toque::Suya => if let Some(mut e) = m.escribe.take() { if let Err(f) = m.casa().and_then(|a| e.elegir(&a, q == Toque::Mia)) { m.aviso = Some(f); } m.escribe = Some(e); },
            // Salir ya guarda lo de aquí en una aparte.
            Toque::Aparte => { m.dejar(); }
            // Lo abre la ventana, que es quien sabe cambiar de página.
            Toque::Ajustes => {}
        }
        self.repintar();
    }
    /// Clic derecho en la página.
    pub fn menu_memoria(&mut self, q: Toque, x: f32, y: f32) {
        let Some(m) = &mut self.mem else { return };
        let op = |s: &str, a: &str, g: Gesto| Item::Op(s.into(), a.into(), Orden::Memoria(g), true);
        let si = |s: &str, a: &str, g: Gesto, ok: bool| Item::Op(s.into(), a.into(), Orden::Memoria(g), ok);
        let hay = m.lleva.is_some();
        let q = match q { Toque::Mapa(Some(i)) if i < m.notas.len() => Toque::Ver(m.notas[i].ruta.clone()), Toque::Escribe(_) if m.escribe.is_none() => match m.sel.clone() { Some(r) => Toque::Ver(r), None => return }, q => q };
        let items = match q {
            Toque::Ver(r) => {
                (m.marcada, m.en_filas) = (Some(r.clone()), m.escribe.is_none());
                let Ok(p) = m.casa().and_then(|a| a.dentro(&r)) else { return };
                let mut v = if m.sel.as_ref() == Some(&r) { vec![] } else { vec![op("Abrir", "", Gesto::Abrir(r.clone())), Item::Sep] };
                v.extend([op("Renombrar", "F2", Gesto::Renombrar(r.clone())), op("Duplicar", "", Gesto::Duplicar(r.clone())), op("Mover a…", "", Gesto::Donde(r.clone())), Item::Sep,
                    op("Copiar", "Ctrl+C", Gesto::Copiar(r.clone())), op("Cortar", "Ctrl+X", Gesto::Cortar(r.clone())), Item::Sep,
                    Item::Op("Copiar enlace".into(), String::new(), Orden::CopiarTexto(format!("[[{}]]", m.enlace_a(&r))), true), Item::Op("Copiar ruta".into(), String::new(), Orden::CopiarTexto(p.to_string_lossy().into()), true),
                    Item::Op("Ver en el explorador".into(), String::new(), Orden::VerEnCarpeta(p), true), op("Abrir en el editor de archivos", "", Gesto::EnEditor(r.clone())), Item::Sep,
                    Item::Tonos(r.clone(), m.colores.get(&r).copied()), Item::Sep, op("Eliminar…", "Supr", Gesto::Eliminar(r))]);
                v
            }
            Toque::Plegar(d) => {
                (m.marcada, m.en_filas) = (Some(d.clone()), true);
                let Ok((p, _)) = m.casa().and_then(|a| a.sitio(&d)) else { return };
                let suya = !protegida(&d);
                vec![op("Nueva nota aquí", "", Gesto::Nueva(d.clone())), op("Nueva carpeta aquí", "", Gesto::NuevaCarpeta(d.clone())), si("Pegar", "Ctrl+V", Gesto::Pegar(d.clone()), hay), Item::Sep,
                    si("Renombrar", "F2", Gesto::Renombrar(d.clone()), suya), Item::Op("Ver en el explorador".into(), String::new(), Orden::VerEnCarpeta(p), true), Item::Sep,
                    Item::Tonos(d.clone(), m.colores.get(&d).copied()), Item::Sep, si("Eliminar…", "Supr", Gesto::Eliminar(d), suya)]
            }
            Toque::Fondo => vec![op("Nueva nota…", "Ctrl+N", Gesto::DondeNueva), op("Nueva carpeta", "", Gesto::NuevaCarpeta(String::new())), si("Pegar", "Ctrl+V", Gesto::Pegar(String::new()), hay)],
            Toque::Escribe(_) => { let s = m.escribe.as_mut().and_then(|q| q.seleccion()).is_some(); vec![si("Cortar", "Ctrl+X", Gesto::CortarTexto, s), si("Copiar", "Ctrl+C", Gesto::CopiarTexto, s), op("Pegar", "Ctrl+V", Gesto::PegarTexto), Item::Sep, op("Seleccionar todo", "Ctrl+A", Gesto::TodoElTexto)] }
            _ => return,
        };
        self.menu = Some(Menu { x, y, items, panel: self.foco() });
        self.repintar();
    }
    pub fn gesto_memoria(&mut self, q: Gesto) {
        let pega = if q == Gesto::PegarTexto { self.portapapeles.as_mut().and_then(|c| c.get_contents().ok()) } else { None };
        let Some(m) = &mut self.mem else { return };
        m.aviso = None;
        match q {
            Gesto::Abrir(r) => m.abrir(Some(r)),
            Gesto::DondeNueva => return self.tocar_memoria(Toque::Nueva),
            // Primero su nombre, en su sitio del árbol: ya se ve dónde queda.
            Gesto::Nueva(d) => if m.dejar() && let Some(d) = m.donde_cabe(d) {
                let t = m.busca.take().unwrap_or_default();
                m.releer();
                if !d.is_empty() { m.desplegar(&junta(&d, "")); }
                (m.en_filas, m.en_arbol, m.busca_fila) = (true, true, true);
                self.renombra = Some((Renombre::Memoria(d, Nombra::Nota), t));
            },
            Gesto::NuevaCarpeta(d) => if m.dejar() { m.busca = None; if !d.is_empty() { m.desplegar(&junta(&d, "")); } m.busca_fila = true; self.renombra = Some((Renombre::Memoria(d, Nombra::Carpeta), String::new())); },
            Gesto::Renombrar(r) => {
                // Lo que se escribía pudo cambiarle el nombre justo ahora.
                if m.marcada.as_ref() != Some(&r) || !m.dejar() { return; }
                let Some(r) = m.marcada.clone() else { return };
                if m.es_carpeta(&r) && protegida(&r) { return; }
                m.desplegar(&r);
                m.en_filas = true;
                let n = nombre(&r).trim_end_matches(".md").to_string();
                self.renombra = Some((Renombre::Memoria(r, Nombra::Cambia), n));
            }
            Gesto::Duplicar(r) => m.copia(&r, madre(&r)),
            Gesto::Copiar(r) => m.lleva = Some((r, false)),
            Gesto::Cortar(r) => m.lleva = Some((r, true)),
            Gesto::Pegar(d) => m.pegar(&d),
            Gesto::Mover(r, d) => m.mover(&r, &d),
            Gesto::AlProyecto(r) => if let Some(p) = m.proyecto.clone() { match m.casa().and_then(|a| a.apartar(&p)) { Ok(d) => m.mover(&r, &d), Err(e) => m.aviso = Some(e) } },
            Gesto::Donde(r) => {
                let aqui = madre(&r).to_string();
                let mut items: Vec<Item> = m.carpetas.iter().filter(|d| !suelta_en_proyectos(d)).take(24).map(|d| Item::Op(d.replace('/', " / "), if *d == aqui { "está aquí".into() } else { String::new() }, Orden::Memoria(Gesto::Mover(r.clone(), d.clone())), *d != aqui)).collect();
                if let Some(p) = &m.proyecto && let Ok(a) = m.casa() && a.carpeta_de(p).is_none_or(|c| !m.es_carpeta(&junta(Clase::Proyecto.carpeta(), &c))) { items.extend([Item::Sep, Item::Op(format!("Solo {}", super::nota::corta(&p.nombre, 24)), "proyecto".into(), Orden::Memoria(Gesto::AlProyecto(r)), true)]); }
                let (x, y) = self.raton;
                self.menu = Some(Menu { x, y, items, panel: self.foco() });
            }
            Gesto::Color(r, c) => match m.casa().and_then(|a| { a.colorear(&r, c)?; Ok(a.colores()) }) { Ok(v) => m.colores = v, Err(e) => m.aviso = Some(e) },
            Gesto::EnEditor(r) => if m.dejar() && let Ok(p) = m.casa().and_then(|a| a.dentro(&r)) { self.ver_archivo(p, None, false); },
            Gesto::Eliminar(r) => m.pedir_borrar(&r),
            Gesto::CopiarTexto | Gesto::CortarTexto => if let Some(e) = &mut m.escribe && let Some(s) = e.seleccion() { if q == Gesto::CortarTexto { e.insertar(""); } self.copiar(s); },
            Gesto::PegarTexto => if let (Some(e), Some(t)) = (&mut m.escribe, pega) { e.insertar(&t); },
            Gesto::TodoElTexto => if let Some(e) = &mut m.escribe { e.todo(); },
        }
        self.repintar();
    }
    /// Se acabó de escribir un nombre en el árbol.
    pub fn nombrar_memoria(&mut self, r: String, que: Nombra, t: &str) {
        let Some(m) = &mut self.mem else { return };
        if t.is_empty() || que == Nombra::Cambia && t == nombre(&r).trim_end_matches(".md") { return; }
        match que { Nombra::Carpeta => m.carpeta_nueva(&r, t), Nombra::Nota => m.empezar(r, t.into()), Nombra::Cambia => m.renombrar(&r, t) }
        self.repintar();
    }
    // ── Con el ratón ─────────────────────────────────────────────────────────────
    /// Se pulsó en el texto: si se estaba leyendo, se empieza a escribir ahí.
    pub fn pulsar_nota(&mut self, p: Parte, veces: u8, (ct, sh): (bool, bool)) {
        if let Some(i) = self.panel_de(Propia::Memoria) && let Some(q) = self.pestanas.get_mut(self.activa) && q.visibles().contains(&i) { q.foco = i; }
        let (x, y) = self.raton;
        let (Some(m), Some(g)) = (&mut self.mem, &mut self.g) else { return };
        (m.en_filas, m.aviso) = (false, None);
        if let Some(e) = &mut m.escribe {
            e.pulsar(p, x, y, veces, sh);
            // Con Ctrl se sigue el enlace, como en Obsidian.
            if ct && let Some(d) = e.enlace() { m.ir(&d); }
        }
        else {
            let i = if p == Parte::Cuerpo { m.letra_leida(g, x, y) } else { usize::MAX };
            m.escribir();
            if let Some(e) = &mut m.escribe { e.poner_cursor(p, i); e.guarda = None; }
        }
        self.repintar();
    }
    pub fn arrastrar_nota(&mut self) {
        let (x, y) = self.raton;
        let Some(m) = &mut self.mem else { return };
        let z = m.zonas.1;
        if y < z.1 as f32 { m.baja.1 -= 18.0; } else if y > (z.1 + z.3) as f32 { m.baja.1 += 18.0; }
        if let Some(e) = &mut m.escribe { e.arrastrar(x, y); }
        self.repintar();
    }
    /// Una fila del árbol va con el ratón: se ve en qué carpeta caería.
    pub fn arrastrar_fila(&mut self, q: &Toque) {
        let (Toque::Ver(r) | Toque::Plegar(r)) = q else { return };
        let bajo = self.zona_en(self.raton.0, self.raton.1).map(|z| z.0);
        let Some(m) = &mut self.mem else { return };
        if m.es_carpeta(r) && protegida(r) { return; }
        let d = match bajo { Some(Accion::Memoria(Toque::Plegar(d))) => Some(d), Some(Accion::Memoria(Toque::Ver(n))) if dentro(m.zonas.0, self.raton.0, self.raton.1) => Some(madre(&n).into()), Some(Accion::Memoria(Toque::Fondo)) => Some(String::new()), _ => None };
        // Cerca del borde se recorre el árbol; quieto sobre una carpeta cerrada, se abre.
        let (z, y, ya) = (m.zonas.0, self.raton.1 as i32, Instant::now());
        let orilla = !(z.1 + BORDE..z.1 + z.3 - BORDE).contains(&y);
        let nueva = if orilla { Some(None) } else { match self.zona_en(self.raton.0, self.raton.1).map(|z| z.0) { Some(Accion::Memoria(Toque::Plegar(d))) => Some(Some(d)), _ => None } };
        let Some(m) = &mut self.mem else { return };
        let nueva = nueva.filter(|q| q.as_ref().is_none_or(|d| !m.abiertas.contains(d) && mudada(d, r, "").is_none()));
        m.encima = match nueva { Some(q) => match m.encima.take() { Some(e) if e.0 == q => Some(e), _ => { let en = ya + std::time::Duration::from_millis(if q.is_some() { 600 } else { 40 }); Some((q, en)) } }, None => None };
        m.arrastra = Some((r.clone(), d.filter(|d| d != madre(r) && mudada(d, r, "").is_none())));
        self.repintar();
    }
    /// Se soltó. `false`: no se había movido, era un clic.
    pub fn soltar_fila(&mut self) -> bool {
        let Some(m) = &mut self.mem else { return false };
        m.encima = None;
        let Some((r, d)) = m.arrastra.take() else { return false };
        m.aviso = None;
        if let Some(d) = d { m.mover(&r, &d); }
        self.repintar();
        true
    }
    /// Lo escrito se guarda; si no se pudo, queda en un archivo y se dice dónde.
    pub fn cerrar_memoria(&mut self) {
        if let Some(p) = self.mem.as_mut().and_then(|m| m.cerrar()) { self.avisar(crate::avisos::CONFIG, None, "Nota sin guardar".into(), "Memoria".into(), format!("Lo que escribiste quedó en {}", p.display()), crate::avisos::Tipo::Error); }
    }
    /// Al irse a otra pestaña o a otra ventana.
    pub fn guardar_nota(&mut self) { if let Some(m) = &mut self.mem { m.guardar(true); } }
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
    /// Cuándo sigue moviéndose el grafo, o toca guardar lo escrito. Quieto, nunca.
    pub fn vence_memoria(&self) -> Option<Instant> { let m = self.mem.as_ref()?; m.mapa.vence().into_iter().chain(m.escribe.as_ref().and_then(|q| q.guarda)).chain(m.encima.as_ref().map(|e| e.1)).min() }
    pub fn atender_memoria(&mut self) {
        let Some(m) = &mut self.mem else { return };
        let ya = Instant::now();
        if m.mapa.vence().is_some_and(|t| t <= ya) { m.mapa.animar(); }
        if m.escribe.as_ref().and_then(|q| q.guarda).is_some_and(|t| t <= ya) { m.guardar(false); }
        if m.encima.as_ref().is_some_and(|e| e.1 <= ya) && let Some((q, _)) = m.encima.take() && let Some((r, _)) = m.arrastra.clone() {
            match q {
                Some(d) => { m.abiertas.insert(d); }
                None => { let arriba = self.raton.1 < (m.zonas.0.1 + BORDE) as f32; m.baja.0 = (m.baja.0 + if arriba { -9.0 } else { 9.0 }).clamp(0.0, m.tope.0); self.arrastrar_fila(&Toque::Ver(r)); }
            }
        }
        self.repintar();
    }
    /// En la página, escribir busca; en la nota, escribe. Devuelve si la tecla era para ella.
    pub fn teclear_memoria(&mut self, k: &Key, texto: Option<&str>, (ct, sh, al): (bool, bool, bool)) -> bool {
        if self.panel().is_none_or(|p| p.propia != Some(Propia::Memoria)) { return false; }
        let letra = match k { Key::Character(c) if ct && !al => c.to_lowercase(), _ => String::new() };
        let pega = (letra == "v").then(|| self.portapapeles.as_mut().and_then(|c| c.get_contents().ok())).flatten();
        let Some(m) = &mut self.mem else { return false };
        if m.borra.is_some() {
            match k { Key::Named(NamedKey::Escape) => self.tocar_memoria(Toque::NoBorrar), Key::Named(NamedKey::Enter) => self.tocar_memoria(Toque::Borrar), _ => {} }
            return true;
        }
        if letra == "e" { self.tocar_memoria(Toque::Editar); return true; }
        if letra == "n" && !sh { self.tocar_memoria(Toque::Nueva); return true; }
        if !m.en_filas && let Some(e) = &mut m.escribe {
            if letra == "v" && pega.is_none() { return true; }
            let r = e.teclear(k, texto, (ct, sh, al), pega);
            match r { Pide::Otro => return false, Pide::Leer => { m.dejar(); } Pide::Copiar(s) => self.copiar(s), Pide::Nada => {} }
            self.repintar();
            return true;
        }
        // En el árbol, sobre lo último que se tocó.
        if let Some(r) = m.marcada.clone() {
            let g = match (k, letra.as_str()) {
                (Key::Named(NamedKey::F2), _) => Some(Gesto::Renombrar(r)),
                (Key::Named(NamedKey::Delete), _) => Some(Gesto::Eliminar(r)),
                (_, "c") if !m.es_carpeta(&r) => Some(Gesto::Copiar(r)),
                (_, "x") if !(m.es_carpeta(&r) && protegida(&r)) => Some(Gesto::Cortar(r)),
                (_, "v") if m.lleva.is_some() && m.busca.is_none() => Some(Gesto::Pegar(m.donde_estoy())),
                _ => None,
            };
            if let Some(g) = g { self.gesto_memoria(g); return true; }
        }
        match k {
            Key::Named(NamedKey::Escape) => if m.lleva.take().is_none() { m.busca = None; },
            Key::Named(NamedKey::Enter) => { let q = match &m.marcada { Some(d) if m.en_filas && m.es_carpeta(d) => Toque::Plegar(d.clone()), _ => Toque::Editar }; self.tocar_memoria(q); return true; }
            Key::Named(NamedKey::ArrowDown) => m.saltar(1),
            Key::Named(NamedKey::ArrowUp) => m.saltar(-1),
            _ => {
                let borra = matches!(k, Key::Named(NamedKey::Backspace));
                let t = pega.as_deref().or(texto.filter(|_| !ct && !al)).filter(|t| !t.chars().all(char::is_control));
                if !borra && t.is_none() { return false; }
                let campo = m.busca.get_or_insert_default();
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
        // Lo escrito es de la carpeta de antes.
        self.cerrar_memoria();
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
        assert!(p.escribe.as_ref().is_some_and(|q| q.ruta.is_none() && q.carpeta == "Skills"));
        foto(&mut p, 1130, 700, LEJOS, "crear");
        p.escribe = None;
        p.ordenar();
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
        let ver = |p: &Pagina| p.filas().into_iter().map(|f| match f { Fila::Carpeta(d, n, a) => format!("{}{}{d}", " ".repeat(n), if a { "v " } else { "> " }), Fila::Nota(i, n) => format!("{}{}", " ".repeat(n), p.notas[i].titulo), Fila::Nueva(n, _) => format!("{}+", " ".repeat(n)) }).collect::<Vec<_>>();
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
    /// Una página con su carpeta de verdad, en un sitio de prueba.
    fn viva(n: &str) -> (PathBuf, Pagina) {
        let d = super::super::pruebas::carpeta(n);
        let a = super::super::pruebas::abre(&d);
        for x in &ejemplo().notas { let p = a.raiz.join(&x.ruta); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, format!("---\nresumen: \"{}\"\n---\n\n{}\n", x.resumen, x.cuerpo)).unwrap(); }
        let mut p = Pagina { de_prueba: Some(a), ..Default::default() };
        p.releer();
        (d, p)
    }
    fn hay(z: &[(Rect, Accion)], q: Toque) -> Option<Rect> { z.iter().find(|z| z.1 == Accion::Memoria(q.clone())).map(|z| z.0) }
    fn pon(p: &mut Pagina, t: &str) { p.escribe.as_mut().unwrap().insertar(t); }
    const NOTA: &str = "# Cómo se cobra\n\nEl total lo calcula **siempre** el servidor, con `calcular_total`. Ver [[Los precios van sin IVA]] y [la guía](https://ejemplo.com).\n\n## Pasos\n\n- Revisar el carrito\n- [x] Aplicar el descuento\n1. Guardar el pedido\n\n> Nunca confiar en lo que manda el navegador.\n\n```rs\nlet total = calcular_total(&carrito);\n```\n\nY aquí sigue el texto, con año, ñandú y pingüino.";
    #[test]
    fn crear_escribir_y_ordenar() {
        let (d, mut p) = viva("pagina-viva");
        p.empezar("Skills".into(), String::new());
        let z = foto(&mut p, 1366, 768, LEJOS, "v1-nueva");
        assert!(hay(&z, Toque::Escribe(Parte::Titulo)).is_some());
        pon(&mut p, "Cómo se cobra");
        p.escribe.as_mut().unwrap().poner_cursor(Parte::Resumen, 0);
        pon(&mut p, "El total lo pone el servidor");
        p.escribe.as_mut().unwrap().poner_cursor(Parte::Cuerpo, 0);
        pon(&mut p, NOTA);
        assert!(p.guardar(false));
        assert_eq!(p.sel.as_deref(), Some("Skills/Cómo se cobra.md"));
        foto(&mut p, 1366, 768, LEJOS, "v2-escribiendo");
        // Leyendo se ve igual, y tocar una palabra pone el cursor en ella.
        assert!(p.dejar() && p.escribe.is_none());
        foto(&mut p, 1366, 768, LEJOS, "v3-leyendo");
        let mut g = Grafico::new(&crate::config::Config::default(), 1.0);
        for (k, lin) in p.leida.as_ref().unwrap().hoja.lineas.iter().enumerate().filter(|l| !l.1.trozos.is_empty()) {
            let (x, y) = (p.texto_en.0 as f32 + lin.trozos[0].x + 1.0, (p.texto_en.1 + lin.y + lin.h / 2) as f32);
            let i = p.letra_leida(&mut g, x, y);
            let t = lin.trozos.iter().map(|t| t.t.trim()).find(|t| !t.is_empty() && NOTA.contains(*t));
            if let Some(t) = t { assert!(NOTA[i..].trim_start().starts_with(&t[..t.chars().next().unwrap().len_utf8()]) || NOTA[i..].contains(t), "{k}: {t:?} en {i}"); }
        }
        // Renombrar en su fila, darle color y moverla: el color la sigue y se guarda en qué nota se está.
        p.casa().unwrap().colorear("Skills/Cómo se cobra.md", Some(crate::app::COLORES[4])).unwrap();
        p.casa().unwrap().colorear("Proyectos", Some(crate::app::COLORES[1])).unwrap();
        p.releer();
        p.nombra = Some(("Skills/Cómo se cobra.md".into(), Nombra::Cambia, "Cobrar a un niño".into()));
        foto(&mut p, 1366, 768, LEJOS, "v4-renombrar");
        p.nombra = None;
        p.renombrar("Skills/Cómo se cobra.md", "Cobrar a un niño");
        assert_eq!(p.sel.as_deref(), Some("Skills/Cobrar a un niño.md"));
        p.carpeta_nueva("Metodologías", "Ventas");
        p.mover("Skills/Cobrar a un niño.md", "Metodologías/Ventas");
        assert_eq!((p.sel.as_deref(), p.color_de("Metodologías/Ventas/Cobrar a un niño.md"), p.color_de("Proyectos/mi-tienda/x.md")), (Some("Metodologías/Ventas/Cobrar a un niño.md"), Some(crate::app::COLORES[4]), Some(crate::app::COLORES[1])));
        // Una carpeta vacía se ve; la copiada no pisa; la cortada se va.
        p.carpeta_nueva("Persona", "Vacía");
        assert!(p.filas().iter().any(|f| matches!(f, Fila::Carpeta(d, 1, _) if d == "Persona/Vacía")));
        p.lleva = Some(("Metodologías/Ventas/Cobrar a un niño.md".into(), false));
        p.pegar("Metodologías/Ventas");
        assert_eq!(p.sel.as_deref(), Some("Metodologías/Ventas/Cobrar a un niño 2.md"));
        p.lleva = Some(("Metodologías/Ventas/Cobrar a un niño 2.md".into(), true));
        p.pegar("Persona/Vacía");
        assert!(p.lleva.is_none() && p.notas.iter().any(|n| n.ruta == "Persona/Vacía/Cobrar a un niño 2.md"));
        foto(&mut p, 1366, 768, LEJOS, "v5-ordenada");
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn nueva_con_su_carpeta_y_su_nombre() {
        let (d, mut p) = viva("tipo");
        let van = |p: &Pagina| p.donde_nueva().into_iter().filter_map(|i| if let Item::Op(n, ..) = i { Some(n) } else { None }).collect::<Vec<_>>();
        p.marcada = Some("Skills".into());
        assert_eq!(van(&p), ["Persona", "Metodologías", "Skills"]);
        p.carpeta_nueva("Skills", "Ventas");
        assert_eq!(van(&p)[3], "Skills / Ventas");
        // El nombre se escribe dentro de su carpeta, también si está vacía.
        p.nombra = Some(("Skills/Ventas".into(), Nombra::Nota, "Cob".into()));
        let f = p.filas();
        let k = f.iter().position(|f| *f == Fila::Nueva(2, Nombra::Nota)).unwrap();
        assert_eq!(f[k - 1], Fila::Carpeta("Skills/Ventas".into(), 1, true));
        p.nombra = None;
        p.empezar("Skills/Ventas".into(), "Cobrar".into());
        assert!(p.casa().unwrap().sitio("Skills/Ventas/Cobrar.md").is_ok() && p.sel.as_deref() == Some("Skills/Ventas/Cobrar.md"));
        assert!(p.escribe.is_some());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn eliminar_siempre_pregunta() {
        let (d, mut p) = viva("pagina-borra");
        let n = p.notas.len();
        p.pedir_borrar("Metodologías/Cómo son los commits.md");
        assert_eq!(p.borra, Some(Borra { ruta: "Metodologías/Cómo son los commits.md".into(), carpeta: false, notas: 1, enlazan: 3 }));
        let z = foto(&mut p, 1366, 768, LEJOS, "v6-eliminar");
        assert!(hay(&z, Toque::Borrar).is_some() && z.iter().rposition(|z| z.1 == Accion::Memoria(Toque::NoBorrar)) > z.iter().rposition(|z| matches!(z.1, Accion::Memoria(Toque::Ver(_)))));
        foto(&mut p, 320, 420, LEJOS, "v6-eliminar-angosta");
        p.releer();
        assert_eq!(p.notas.len(), n);
        p.borra = None;
        p.pedir_borrar("Proyectos/mi-tienda");
        assert!(p.borra.as_ref().is_some_and(|b| b.carpeta && b.notas == 2));
        foto(&mut p, 1366, 768, LEJOS, "v7-eliminar-carpeta");
        p.borra = None;
        for c in Clase::TODAS { p.pedir_borrar(c.carpeta()); assert!(p.borra.is_none() && p.aviso.take().is_some()); }
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn lo_escrito_no_se_pierde() {
        let (d, mut p) = viva("pagina-choque");
        let r = "Skills/Publicar una versión.md";
        p.abrir(Some(r.into()));
        p.escribir();
        pon(&mut p, "\n\nLo mío, sin guardar.");
        let f = p.casa().unwrap().raiz.join(r);
        std::fs::write(&f, "Lo cambió Grok.").unwrap();
        p.releer();
        let z = foto(&mut p, 1366, 768, LEJOS, "v8-choque");
        assert!([Toque::Mia, Toque::Suya, Toque::Aparte].into_iter().all(|q| hay(&z, q).is_some()));
        foto(&mut p, 420, 600, LEJOS, "v8-choque-angosta");
        // Irse a otra nota sin elegir: quedan las dos.
        p.abrir(Some("Persona/Textos para cualquiera.md".into()));
        assert_eq!((p.sel.as_deref(), std::fs::read_to_string(&f).unwrap().as_str()), (Some("Persona/Textos para cualquiera.md"), "Lo cambió Grok."));
        assert!(p.notas.iter().any(|n| n.ruta == "Skills/Publicar una versión (lo mío).md" && n.cuerpo.ends_with("Lo mío, sin guardar.")) && p.aviso.is_some());
        // Cambiar de nota guarda, y una nueva que quedó vacía no deja rastro.
        p.escribir();
        pon(&mut p, " Y más.");
        let n = p.notas.len();
        p.empezar("Persona".into(), String::new());
        assert!(p.notas.iter().any(|n| n.cuerpo.ends_with(" Y más.")));
        assert!(p.dejar() && p.notas.len() == n && p.sel.as_deref() == Some("Persona/Textos para cualquiera.md"));
        // Si no se puede guardar, no se cierra.
        p.escribir();
        pon(&mut p, "Pendiente");
        p.de_prueba.as_mut().unwrap().raiz = d.join("no-existe");
        p.abrir(Some(r.into()));
        assert!(p.escribe.as_ref().is_some_and(|q| q.crudo().unwrap().contains("Pendiente")));
        std::fs::remove_dir_all(d).unwrap();
    }
}
