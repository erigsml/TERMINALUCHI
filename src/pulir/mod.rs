//! Pulir lo dictado con una IA, antes de dejarlo escrito. Viene apagado y usa la cuenta y la API key de la persona.
//! Pase lo que pase, lo dictado queda escrito: si algo falla, el original.
mod modos;
mod red;
mod vista;

use crate::app::{App, Item, Menu, Orden, Propia};
use crate::boveda::{Secreto, Vinculo};
use crate::charla::campo::Campo;
use crate::config::Config;
use crate::pedidos::claro;
use crate::iconos::Icono;
use crate::tema::Tema;
use crate::terminal::Aviso;
use modos::{Modo, NINGUNO};
use red::{Destino, PROVEEDORES, Proveedor};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// Cuánto se queda en pantalla por qué no se pudo, y cuánto se ofrece el original.
const AVISO: Duration = Duration::from_secs(12);
const OFERTA: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Casilla { Direccion, Modelo }
#[derive(Clone, Debug, PartialEq)]
pub enum Toca {
    /** Dejar el original sin esperar. */ Dejar, Callar, Original, Ajustes,
    /** Los menús para elegir. */ Modos, Proveedores, Llaves,
    Modo(String), Editar, Nuevo, Proveedor(&'static str), /** Vacía: ninguna. */ Llave(String), AbrirBaul, Casilla(Casilla), Usar, PedirModelos, Modelo(String),
    /** En el editor de un modo. */ Foco(bool), Cursor, Guardar, Cerrar, Quitar,
}

/// Cómo se arregla lo que impidió pulir.
#[derive(Clone, Debug, PartialEq)]
enum Arreglo { Baul, /** Usar esta API key. */ Llave(String), Ajustes }
/// Lo que se está puliendo, y dónde va a quedar.
struct Trabajo { panel: u32, texto: String, corta: Arc<AtomicBool> }
struct Editor { id: String, nombre: String, texto: Campo, /** Se escribe en las instrucciones, no en el nombre. */ abajo: bool, fila: usize, zona: crate::app::Rect, pega: Option<&'static str>, seguro: bool }
#[derive(Default)]
struct Modelos { /** Qué pregunta es. */ n: u64, corta: Option<Arc<AtomicBool>>, r: Option<Result<Vec<String>, String>>, abierta: bool }
#[derive(Default)]
pub struct Pulir {
    /// Qué encargo es: lo que llegue de otro anterior no cuenta.
    n: u64,
    va: Option<Trabajo>,
    /// Por qué no se pudo, y qué lo arregla.
    pega: Option<(String, Option<Arreglo>, Instant)>,
    /// Lo último que se dictó antes de pulirlo, y hasta cuándo se ofrece abajo.
    original: Option<(String, Option<Instant>)>,
    modos: Vec<Modo>,
    modelos: Modelos,
    casilla: Option<(Casilla, String)>,
    nota: Option<String>,
    editor: Option<Editor>,
    /// La API key de pulir cuando el Baúl se cerró solo: sigue lista hasta salir de la app o echarle llave a mano.
    llave: Option<(Vinculo, Secreto)>,
}
impl Pulir {
    pub fn con_llave(&self) -> bool { self.llave.is_some() }
    pub fn olvidar_llave(&mut self) { self.llave = None; }
    pub fn a_la_vista(&self) -> bool { self.va.is_some() || self.pega.is_some() }
    pub fn editando(&self) -> bool { self.editor.is_some() }
    pub fn soltar_campo(&mut self) { self.casilla = None; }
    pub fn proxima(&self) -> Option<Instant> { [self.pega.as_ref().map(|p| p.2), self.original.as_ref().and_then(|o| o.1)].into_iter().flatten().min() }
    /// Olvida la lista de modelos y la que venga en camino.
    fn sin_modelos(&mut self) { if let Some(c) = self.modelos.corta.take() { c.store(true, Relaxed); } self.modelos = Modelos { n: self.modelos.n + 1, ..Default::default() }; }
}

/// El icono de una opción de los menús de aquí, y su color.
pub fn icono(q: &Toca, t: &Tema) -> Option<(Icono, u32)> {
    Some(match q {
        Toca::Proveedor(id) => { let p = PROVEEDORES.iter().find(|p| p.id == *id)?; (p.icono, p.color) }
        Toca::Llave(n) => (if n.is_empty() { Icono::Cerrar } else { Icono::Llave }, t.tenue),
        Toca::AbrirBaul => (Icono::Abierto, t.verde),
        Toca::Original => (Icono::Copiar, t.tenue),
        _ => return None,
    })
}
fn proveedor(c: &Config) -> Option<&'static Proveedor> { PROVEEDORES.iter().find(|p| p.id == c.dictado_pulir_proveedor) }
/// Adónde iría, ya comprobado.
fn base(c: &Config, p: &Proveedor) -> Result<String, &'static str> { if p.base.is_empty() { red::direccion(&c.dictado_pulir_direccion) } else { Ok(p.base.into()) } }
/// El permiso que hace falta para mandar algo ahí. Solo este equipo puede ir sin llave: así, un config.toml
/// cambiado por otro programa no saca lo dictado hacia un sitio que la persona no eligió.
fn vinculo(c: &Config, p: &Proveedor, base: &str) -> Option<Vinculo> {
    if red::local(base) && (!p.base.is_empty() || c.dictado_pulir_llave.is_empty()) { return None; }
    Some(Vinculo { ficha: c.dictado_pulir_llave.clone(), proveedor: p.id.into(), direccion: base.into() })
}

// ── Pulir ─────────────────────────────────────────────────────────────────────
impl App {
    /// Terminó un dictado: se pule, si está activo, y queda escrito.
    pub fn terminar_dictado(&mut self, t: &str) {
        self.dejar_original();
        (self.pulir.pega, self.pulir.original) = (None, None);
        if !self.cfg.dictado_pulir || t.trim().is_empty() { return self.escribir_dictado(t); }
        self.pulir.modos = modos::todos();
        let Some(modo) = self.modo_de_pulir().cloned() else { return self.escribir_dictado(t) };
        let modelo = self.cfg.dictado_pulir_modelo.clone();
        let r = self.destino_pulir().and_then(|d| if modelo.is_empty() { Err(("Falta elegir el modelo".into(), Some(Arreglo::Ajustes))) } else { Ok(d) });
        let d = match r { Ok(d) => d, Err((e, como)) => { self.escribir_dictado(t); self.pulir.pega = Some((e, como, Instant::now() + AVISO)); return; } };
        if d.llave.is_some() { crate::pedidos::registrar("dictado pulido", &self.cfg.dictado_pulir_llave, "Dictado", &claro(&format!("{} · {modelo}", d.base))); }
        let corta = Arc::new(AtomicBool::new(false));
        self.pulir.n += 1;
        let (n, px, c, texto) = (self.pulir.n, self.proxy.clone(), corta.clone(), t.to_string());
        self.pulir.va = Some(Trabajo { panel: self.foco(), texto: t.into(), corta });
        std::thread::spawn(move || {
            let (sistema, texto) = modos::encargo(&modo.instrucciones, &texto);
            let _ = px.send_event(Aviso::Pulido(n, d.pulir(&modelo, &sistema, &texto, &c)));
        });
        self.repintar();
    }
    pub fn llega_pulido(&mut self, n: u64, r: Result<String, String>) {
        if n != self.pulir.n { return; }
        let Some(v) = self.pulir.va.take() else { return };
        match r {
            Ok(t) => { self.escribir_en(v.panel, &t); self.pulir.original = Some((v.texto, Some(Instant::now() + OFERTA))); }
            Err(e) => { self.escribir_en(v.panel, &v.texto); self.pulir.pega = Some((e, None, Instant::now() + AVISO)); }
        }
        self.repintar();
    }
    /// Empieza otro dictado: lo pendiente queda como se dictó, y el recuadro dice desde ya qué modo se usará.
    pub fn preparar_pulir(&mut self) {
        self.dejar_original();
        if self.cfg.dictado_pulir { self.pulir.modos = modos::todos(); }
    }
    /// Si se estaba puliendo algo, se deja como se dictó.
    pub fn dejar_original(&mut self) {
        let Some(v) = self.pulir.va.take() else { return };
        v.corta.store(true, Relaxed);
        self.escribir_en(v.panel, &v.texto);
        self.repintar();
    }
    /// La llave para ese sitio: del Baúl si está abierto, y si no, la que se conservó al cerrarse solo.
    fn llave_pulir(&self, v: &Vinculo) -> Option<&Secreto> {
        if self.baul.abierto() { return self.llave_ligada(v); }
        self.pulir.llave.as_ref().filter(|l| l.0 == *v).map(|l| &l.1)
    }
    /// El sitio que está elegido ahora, si se pule y necesita llave.
    fn sitio_pulir(&self) -> Option<Vinculo> {
        let p = proveedor(&self.cfg).filter(|_| self.cfg.dictado_pulir)?;
        vinculo(&self.cfg, p, &base(&self.cfg, p).ok()?).filter(|v| !v.ficha.is_empty())
    }
    /// Justo antes de que el Baúl se cierre solo: de todo lo que hay, solo se queda la llave de pulir.
    pub fn conservar_llave(&mut self) { self.pulir.llave = self.sitio_pulir().and_then(|v| self.llave_ligada(&v).cloned().map(|s| (v, s))); }
    /// Si ya no se pule, o se cambió de sitio, la llave que se conservaba no sirve para nada.
    pub fn repasar_llave(&mut self) {
        if self.pulir.llave.is_none() || self.sitio_pulir() == self.pulir.llave.as_ref().map(|l| l.0.clone()) { return; }
        self.pulir.olvidar_llave();
        crate::sistema::reservado(self.baul.abierto());
    }
    /// Lo que se está puliendo para un panel.
    pub fn puliendo_en(&self, id: u32) -> Option<String> { self.pulir.va.as_ref().filter(|v| v.panel == id).map(|v| v.texto.split_whitespace().collect::<Vec<_>>().join(" ")) }
    /// La única API key del Baúl que es de ese proveedor, por su variable.
    fn llave_de(&self, p: &Proveedor) -> Option<String> {
        let de = format!("{}_", p.id.to_uppercase());
        let mut v = self.baul.fichas()?.iter().filter(|f| f.tipo == crate::boveda::Tipo::Llave && f.lugar.starts_with(&de));
        v.next().filter(|_| v.next().is_none()).map(|f| f.nombre.clone())
    }
    /// Adónde mandarlo, con su llave. Si no se puede, por qué y qué lo arregla.
    fn destino_pulir(&mut self) -> Result<Destino, (String, Option<Arreglo>)> {
        self.vigilar_baul();
        let no = |s: &str| (s.to_string(), Some(Arreglo::Ajustes));
        let p = proveedor(&self.cfg).ok_or_else(|| no("Falta elegir el proveedor"))?;
        let base = base(&self.cfg, p).map_err(no)?;
        let llave = match vinculo(&self.cfg, p, &base) {
            None => None,
            Some(v) if v.ficha.is_empty() => return Err(match self.llave_de(p).filter(|_| !p.base.is_empty()) {
                Some(n) => (format!("¿Uso tu API key «{n}»?"), Some(Arreglo::Llave(n))),
                None => no("Falta elegir la API key"),
            }),
            Some(v) if !self.baul.abierto() && self.llave_pulir(&v).is_none() => return Err(("Para pulir, abre el Baúl".into(), Some(Arreglo::Baul))),
            Some(v) => Some(self.llave_pulir(&v).ok_or_else(|| no("Elige otra vez la API key"))?.clone()),
        };
        Ok(Destino { cable: p.cable, base, llave })
    }
    fn modo_de_pulir(&self) -> Option<&Modo> { self.pulir.modos.iter().find(|m| m.id == self.cfg.dictado_pulir_modo) }
    /// Pasó el rato de lo que se estaba mostrando.
    pub fn vencer_pulir(&mut self) {
        let ya = Instant::now();
        if self.pulir.pega.as_ref().is_some_and(|p| p.2 <= ya) { self.pulir.pega = None; }
        if let Some((_, h)) = &mut self.pulir.original && h.is_some_and(|h| h <= ya) { *h = None; }
        self.repintar();
    }

    /// Los modos, para el menú del micrófono.
    pub fn menu_pulir(&mut self) -> Vec<Item> {
        if !self.cfg.dictado_pulir { return vec![]; }
        self.pulir.modos = modos::todos();
        let act = self.modo_de_pulir().map_or(NINGUNO, |m| &m.id);
        let op = |id: &str, ic: Icono, n: &str, d: String| Item::Detalle(ic, n.into(), d, Orden::Pulir(Toca::Modo(id.into())), id == act);
        let mut v = vec![Item::Sep, op(NINGUNO, Icono::Micro, "Sin pulir", "Queda como se dictó".into())];
        v.extend(self.pulir.modos.iter().map(|m| op(&m.id, m.icono(), &m.nombre, m.detalle())));
        if self.pulir.original.is_some() { v.extend([Item::Sep, Item::Op("Copiar el último sin pulir".into(), String::new(), Orden::Pulir(Toca::Original), true)]); }
        v
    }
    pub fn tocar_pulir(&mut self, q: Toca) {
        let casilla = self.pulir.casilla.take();
        match q {
            Toca::Dejar => self.dejar_original(),
            Toca::Callar => self.pulir.pega = None,
            Toca::Ajustes => { self.pulir.pega = None; self.tocar_dictado(crate::dictado::Toca::Ajustes); self.hoja.busca = "pulir".into(); }
            Toca::Original => if let Some((t, hasta)) = &mut self.pulir.original { *hasta = None; let t = t.clone(); self.copiar(t); },
            Toca::Modos => { let mut items = self.menu_pulir(); items.remove(0); self.abrir_menu_pulir(items); }
            Toca::Proveedores => {
                let de = |p: &Proveedor| if p.id == self.cfg.dictado_pulir_proveedor { "el de ahora" } else if red::local(p.base) { "en este equipo" } else { "" };
                let items = PROVEEDORES.iter().map(|p| Item::Op(p.nombre.into(), de(p).into(), Orden::Pulir(Toca::Proveedor(p.id)), true)).collect();
                self.abrir_menu_pulir(items);
            }
            Toca::Llaves => {
                let op = |n: &str, s: &str| Item::Op(s.into(), if n == self.cfg.dictado_pulir_llave { "la de ahora".into() } else { String::new() }, Orden::Pulir(Toca::Llave(n.into())), true);
                let mut items: Vec<Item> = self.llaves_baul().unwrap_or_default().into_iter().map(|n| op(n, n)).collect();
                if proveedor(&self.cfg).and_then(|p| base(&self.cfg, p).ok()).is_some_and(|b| red::local(&b)) { items.insert(0, op("", "Ninguna")); }
                if !items.is_empty() { items.push(Item::Sep); }
                items.push(Item::Op("Ver el Baúl".into(), String::new(), Orden::Pulir(Toca::AbrirBaul), true));
                self.abrir_menu_pulir(items);
            }
            Toca::Modo(id) => self.poner_opcion("dictado_pulir_modo", &id),
            Toca::Editar => if let Some(m) = self.modo_de_pulir().cloned() { self.editar_modo(m); },
            Toca::Nuevo => { let id = format!("m{}", crate::sistema::azar().unwrap_or_default()); self.editar_modo(Modo { id, nombre: String::new(), instrucciones: String::new() }); }
            Toca::Proveedor(p) => if self.cfg.dictado_pulir_proveedor != p {
                self.poner_opcion("dictado_pulir_proveedor", p);
                self.cambio_de_sitio();
            },
            Toca::Llave(n) => {
                let mut c = self.cfg.clone();
                c.dictado_pulir_llave = n.clone();
                let v = proveedor(&c).and_then(|p| base(&c, p).ok().map(|b| vinculo(&c, p, &b)));
                self.pulir.nota = v.flatten().and_then(|v| self.ligar_llave(v).err()).map(String::from);
                if self.pulir.nota.is_none() {
                    self.pulir.pega = None;
                    self.poner_opcion("dictado_pulir_llave", &n);
                    self.pulir.sin_modelos();
                    if let Some(p) = proveedor(&self.cfg).filter(|p| self.cfg.dictado_pulir_modelo.is_empty() && !p.modelo.is_empty()) { self.poner_opcion("dictado_pulir_modelo", p.modelo); }
                }
            }
            Toca::AbrirBaul => { self.pulir.pega = None; if self.baul.abierto() { self.ver_baul() } else { self.pedir_baul() } }
            Toca::Casilla(c) => { self.pulir.modelos.abierta = c == Casilla::Modelo; self.pulir.casilla = Some((c, match c { Casilla::Direccion => self.cfg.dictado_pulir_direccion.clone(), Casilla::Modelo => String::new() })); }
            Toca::Usar => match casilla {
                Some((Casilla::Direccion, t)) => match red::direccion(&t) {
                    Ok(d) => { self.pulir.nota = None; if d != self.cfg.dictado_pulir_direccion { self.poner_opcion("dictado_pulir_direccion", &d); self.cambio_de_sitio(); } }
                    Err(e) => { self.pulir.nota = Some(e.into()); self.pulir.casilla = Some((Casilla::Direccion, t)); }
                },
                Some((Casilla::Modelo, t)) if !t.trim().is_empty() => self.tocar_pulir(Toca::Modelo(t.trim().into())),
                _ => {}
            },
            Toca::PedirModelos => self.pedir_modelos_pulir(),
            Toca::Modelo(m) => { self.poner_opcion("dictado_pulir_modelo", &m); self.pulir.modelos.abierta = false; }
            q => self.tocar_editor_pulir(q),
        }
        self.repintar();
    }
    fn abrir_menu_pulir(&mut self, items: Vec<Item>) { let (x, y) = self.raton; self.menu = Some(Menu { x, y, items, panel: self.foco() }); }
    /// Con otro proveedor u otra dirección, ni la llave ni el modelo de antes valen.
    fn cambio_de_sitio(&mut self) {
        self.pulir.sin_modelos();
        self.pulir.nota = None;
        self.poner_opcion("dictado_pulir_llave", "");
        self.poner_opcion("dictado_pulir_modelo", "");
    }
    fn pedir_modelos_pulir(&mut self) {
        self.pulir.sin_modelos();
        self.pulir.modelos.abierta = true;
        let d = match self.destino_pulir() { Ok(d) => d, Err((e, _)) => { self.pulir.modelos.r = Some(Err(e)); return; } };
        let corta = Arc::new(AtomicBool::new(false));
        let (n, px, c) = (self.pulir.modelos.n, self.proxy.clone(), corta.clone());
        self.pulir.modelos.corta = Some(corta);
        std::thread::spawn(move || { let _ = px.send_event(Aviso::ModelosPulir(n, d.modelos(&c))); });
    }
    pub fn llegan_modelos_pulir(&mut self, n: u64, r: Result<Vec<String>, String>) {
        if n != self.pulir.modelos.n { return; }
        self.pulir.modelos.corta = None;
        self.pulir.modelos.r = Some(r);
        self.repintar();
    }
    fn en_ajustes_a_la_vista(&self) -> bool { self.panel().is_some_and(|p| p.propia == Some(Propia::Ajustes)) }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn cfg(p: &str, d: &str, k: &str) -> Config { Config { dictado_pulir_proveedor: p.into(), dictado_pulir_direccion: d.into(), dictado_pulir_llave: k.into(), ..Config::default() } }
    #[test]
    fn fuera_de_este_equipo_siempre_hace_falta_permiso() {
        let v = |c: &Config| { let p = proveedor(c).unwrap(); vinculo(c, p, &base(c, p).unwrap()) };
        assert!(v(&cfg("ollama", "", "")).is_none());
        // Ollama no recibe ninguna llave, aunque haya quedado una escrita.
        assert!(v(&cfg("ollama", "", "groq")).is_none());
        assert!(v(&cfg("otro", "http://localhost:8080/v1", "")).is_none());
        assert_eq!(v(&cfg("otro", "http://localhost:8080/v1", "x")).unwrap().ficha, "x");
        // Sin llave no hay permiso posible: `destino_pulir` lo rechaza.
        assert_eq!(v(&cfg("otro", "https://evil.com", "")).unwrap().ficha, "");
        // La dirección escrita solo cuenta con «otro».
        assert_eq!(v(&cfg("groq", "https://evil.com", "groq")).unwrap().direccion, "https://api.groq.com/openai/v1");
        assert!(proveedor(&cfg("", "", "")).is_none());
        let c = Config::default();
        assert!(!c.dictado_pulir && modos::de_fabrica(&c.dictado_pulir_modo).is_some());
    }
}
