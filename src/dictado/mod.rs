//! Dictar con el micrófono, en la terminal y en el chat. Es beta y viene apagado: mientras no se usa, no hay modelo
//! en la memoria ni en el disco.
mod microfono;
mod modelos;
mod motor;
pub mod previa;
mod proceso;

use crate::app::{Accion, App, Item, Menu, Orden, Rect};
use crate::atajos::Atajo;
use crate::iconos::Icono;
use crate::interfaz::{Grafico, Voz, giro_en, pintar_voz};
use crate::lienzo::{Lienzo, mezclar};
use crate::terminal::Aviso;
pub use microfono::DEL_SISTEMA;
pub use modelos::es_idioma;
pub use proceso::{Dicho, correr};
use modelos::Propio;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{ChildStdin, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// De fábrica, el modelo sale del idioma.
pub const POR_IDIOMA: &str = "por_idioma";
/// Los de la lista y los demás que publica TinyASR, que se pueden importar.
const IDIOMAS: &[(&str, &str)] = &[
    ("es", "Español"), ("en", "Inglés"), ("pt", "Portugués"), ("it", "Italiano"), ("fr", "Francés"), ("de", "Alemán"), ("ru", "Ruso"), ("uk", "Ucraniano"), ("nl", "Neerlandés"), ("sv", "Sueco"),
    ("no-Bokmål", "Noruego (bokmål)"), ("no-Nynorsk", "Noruego (nynorsk)"), ("da", "Danés"), ("is", "Islandés"), ("af", "Afrikáans"), ("pl", "Polaco"), ("cs", "Checo"), ("sk", "Eslovaco"),
    ("zh-Hans", "Chino simplificado"), ("zh-Hant", "Chino tradicional"), ("ja", "Japonés"), ("ko", "Coreano"), ("ar", "Árabe"), ("he", "Hebreo"), ("fa", "Persa"), ("tr", "Turco"), ("az", "Azerí"), ("ro", "Rumano"),
    ("hu", "Húngaro"), ("el", "Griego"), ("bg", "Búlgaro"), ("hi", "Hindi"), ("id", "Indonesio"), ("vi", "Vietnamita"), ("th", "Tailandés"),
];
/// El nombre de un idioma o, si no se conoce, su código.
pub fn nombre(idioma: &str) -> &str { IDIOMAS.iter().find(|q| q.0 == idioma).map_or(idioma, |q| q.1) }

#[derive(Clone, Debug, PartialEq)]
pub enum Toca { Alternar, Cancelar, /** El menú de idiomas. */ Idiomas, Idioma(String), Ajustes, Usar(String), Bajar(&'static str), NoBajar, Borrar(String), Importar, /** La página de TinyASR. */ Pagina }
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Fase { #[default] Quieto, /** Abriendo el modelo; el micrófono ya oye. */ Abre, Oye, /** Falta el texto definitivo. */ Cierra }

#[derive(Default)]
pub struct Dictado {
    fase: Fase,
    va: String,
    /// Cuántas letras de `va` son ya bastante seguras.
    firme: usize,
    pub voz: Voz,
    mudo: bool,
    pega: Option<String>,
    /// Al soltarla, el proceso entiende que ya no hace falta y sale.
    habla: Option<ChildStdin>,
    /// Qué dictado es: lo que llegue de otro anterior no cuenta.
    n: u64,
    baja: Option<Baja>,
    importa: bool,
    /// Qué salió mal y con qué modelo; vacío, al importar.
    pega_modelo: Option<(String, String)>,
    /// Los importados. Se leen del disco la primera vez.
    propios: Option<Vec<Propio>>,
}
struct Baja { archivo: &'static str, van: u64, total: u64, corta: Arc<AtomicBool> }
impl Dictado {
    pub fn activo(&self) -> bool { self.fase != Fase::Quieto }
    pub fn a_la_vista(&self) -> bool { self.activo() || self.pega.is_some() }
    fn parar(&mut self) { self.n += 1; (self.fase, self.mudo, self.pega, self.habla) = (Fase::Quieto, false, None, None); (self.firme, self.voz) = (0, Voz::default()); self.va.clear(); }
    fn propios(&mut self) -> &[Propio] { self.propios.get_or_insert_with(|| modelos::propios(&modelos::carpeta())) }
}

/// Lo que dijo el modelo, en una sola línea y sin nada que no se vea: un salto de línea en una terminal ejecuta, y las
/// marcas de dirección muestran un texto distinto del que hay.
fn limpio(t: &str) -> String {
    let t: String = t.chars().filter(|c| !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).map(|c| if c.is_control() { ' ' } else { c }).collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn megas(b: u64) -> String { format!("{:.0} MB", b as f64 / 1e6) }

// ── Lo que pasa ───────────────────────────────────────────────────────────────
impl App {
    pub fn tocar_dictado(&mut self, q: Toca) {
        match q {
            Toca::Alternar => match self.dictado.fase {
                Fase::Quieto => self.empezar_dictado(),
                Fase::Abre | Fase::Oye => self.cerrar_dictado(),
                Fase::Cierra => {}
            },
            Toca::Cancelar => self.dictado.parar(),
            Toca::Idiomas => self.menu_idiomas(),
            Toca::Idioma(k) => {
                self.poner_opcion("dictado_idioma", &k);
                // Con algo ya dicho, el nuevo vale desde el próximo.
                if self.dictado.activo() && self.dictado.va.is_empty() { self.dictado.parar(); self.empezar_dictado(); }
            }
            Toca::Ajustes => { self.temas = crate::tema::todos(); self.abrir_propia(crate::app::Propia::Ajustes); self.ir_a_seccion(1); self.hoja.busca = "dictado".into(); }
            Toca::Usar(a) => {
                let v = self.idiomas_de(&a);
                if let Some(i) = v.first().filter(|_| !v.contains(&self.cfg.dictado_idioma)) { self.poner_opcion("dictado_idioma", i); }
                self.poner_opcion("dictado_modelo", &a);
            }
            Toca::Bajar(a) => self.bajar_modelo(a),
            Toca::NoBajar => if let Some(b) = &self.dictado.baja { b.corta.store(true, Relaxed); },
            Toca::Borrar(a) => {
                self.dictado.parar();
                self.dictado.pega_modelo = modelos::borrar(&a, &modelos::carpeta()).err().map(|e| (a.clone(), format!("No se pudo borrar: {e}")));
                self.dictado.propios = None;
                if self.cfg.dictado_modelo == a { self.poner_opcion("dictado_modelo", POR_IDIOMA); }
            }
            Toca::Pagina => crate::sistema::abrir_fuera(modelos::PAGINA),
            Toca::Importar => self.importar_modelo(crate::sistema::elegir_modelo),
        }
        self.repintar();
    }
    /// El modelo con que se dictaría ahora.
    fn modelo_dictado(&mut self) -> Option<String> { modelos::toca(&self.cfg.dictado_modelo, &self.cfg.dictado_idioma, self.dictado.propios()) }
    fn idiomas_de(&mut self, archivo: &str) -> Vec<String> {
        if let Some(m) = modelos::de_lista(archivo) { return m.idiomas.iter().map(|i| i.to_string()).collect(); }
        self.dictado.propios().iter().find(|p| p.archivo == archivo).map_or(vec![], |p| p.idiomas.clone())
    }
    /// Los que se pueden elegir, o solo los que ya tienen su modelo en el equipo.
    pub fn idiomas_dictado(&mut self, listos: bool) -> Vec<String> {
        let en = modelos::carpeta();
        let mios: Vec<String> = self.dictado.propios().iter().map(|p| p.archivo.clone()).collect();
        let mut v: Vec<String> = vec![];
        for a in modelos::MODELOS.iter().map(|m| m.voz.nombre.to_string()).chain(mios).filter(|a| !listos || modelos::esta(a, &en)) {
            for i in self.idiomas_de(&a) { if !v.contains(&i) { v.push(i); } }
        }
        v
    }
    fn empezar_dictado(&mut self) {
        let Some(modelo) = self.modelo_dictado().filter(|m| modelos::esta(m, &modelos::carpeta())) else { self.tocar_dictado(Toca::Ajustes); return };
        self.preparar_pulir();
        self.dictado.parar();
        let n = self.dictado.n;
        let r = crate::sistema::orden(&crate::charla::orquesta::programa()).args(["dictar", &modelo, &self.cfg.dictado_idioma, &self.cfg.dictado_microfono]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
        let mut h = match r { Ok(h) => h, Err(e) => { self.dictado.pega = Some(format!("No se pudo empezar: {e}")); return; } };
        self.dictado.habla = h.stdin.take();
        self.dictado.fase = Fase::Abre;
        let (px, sale) = (self.proxy.clone(), h.stdout.take());
        std::thread::spawn(move || {
            let mut acabo = false;
            for l in sale.into_iter().flat_map(|s| BufReader::new(s).lines()).map_while(Result::ok) {
                let Ok(d) = serde_json::from_str::<Dicho>(&l) else { continue };
                acabo |= matches!(d, Dicho::Fin(_) | Dicho::Falla(_));
                let _ = px.send_event(Aviso::Dictado(n, d));
            }
            let _ = h.wait();
            if !acabo { let _ = px.send_event(Aviso::Dictado(n, Dicho::Falla("El dictado se cerró solo".into()))); }
        });
    }
    fn cerrar_dictado(&mut self) {
        let d = &mut self.dictado;
        // Si ya no escucha, su hilo avisa de que se cerró.
        if let Some(h) = &mut d.habla { let _ = writeln!(h, "{}", proceso::FIN); }
        d.fase = Fase::Cierra;
    }
    pub fn llega_dictado(&mut self, n: u64, q: Dicho) {
        if n != self.dictado.n || !self.dictado.activo() { return; }
        let d = &mut self.dictado;
        match q {
            Dicho::Oye => { if d.fase == Fase::Abre { d.fase = Fase::Oye; } d.mudo = false; }
            Dicho::Va(t) => { d.va = limpio(&t); d.mudo = false; }
            Dicho::Mudo => d.mudo = true,
            Dicho::Nivel(v) => {
                let antes = d.voz;
                d.voz.rotate_left(1);
                d.voz[4] = v as f32 / 100.0;
                // Solo cambian las barras; en silencio, ni eso.
                if d.voz != antes { self.repintar_texto(); }
                return;
            }
            Dicho::Firme(k) => d.firme = k,
            Dicho::Falla(e) => { d.parar(); d.pega = Some(e); }
            Dicho::Fin(t) => { d.parar(); self.terminar_dictado(&t); }
        }
        self.repintar();
    }
    /// Lo deja escrito donde se esté escribiendo. Nunca lo envía ni lo ejecuta.
    pub fn escribir_dictado(&mut self, t: &str) {
        let t = limpio(t);
        if t.is_empty() { self.dictado.pega = Some("No se entendió nada".into()); return; }
        self.escribir_en(self.foco(), &t);
    }
    /// En el chat respeta los renglones; en lo demás va en uno solo, porque en una terminal un salto ejecuta.
    pub fn escribir_en(&mut self, f: u32, t: &str) {
        if let Some(c) = self.charla(f) {
            let pegado = c.campo.t[..c.campo.rango().0].chars().next_back().is_some_and(|c| !c.is_whitespace());
            return self.texto_en(f, &if pegado { format!(" {t}") } else { t.into() });
        }
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        if self.paneles.get(&f).is_some_and(|p| p.vista.as_ref().is_some_and(|v| !v.leyendo())) { return self.texto_en(f, &(t + " ")); }
        // El espacio va aparte: las shells dejan marcado lo pegado hasta la siguiente tecla.
        if self.paneles.get(&f).is_some_and(|p| p.viva.is_some()) { self.texto_en(f, &t); return self.teclear_en(f, b" "); }
        self.copiar(t);
        self.dictado.pega = Some("Aquí no se puede escribir: lo dictado quedó copiado".into());
    }
    fn bajar_modelo(&mut self, archivo: &'static str) {
        let Some(m) = modelos::de_lista(archivo) else { return };
        if self.dictado.baja.is_some() { return; }
        let (px, corta, en) = (self.proxy.clone(), Arc::new(AtomicBool::new(false)), modelos::carpeta());
        self.dictado.pega_modelo = None;
        self.dictado.baja = Some(Baja { archivo, van: 0, total: m.falta(&en), corta: corta.clone() });
        std::thread::spawn(move || {
            let r = m.bajar(&en, &corta, |b| { let _ = px.send_event(Aviso::BajaDictado(b, None)); });
            let r = if corta.load(Relaxed) { Ok(()) } else { r };
            let _ = px.send_event(Aviso::BajaDictado(0, Some(r)));
        });
    }
    pub fn llega_baja(&mut self, van: u64, fin: Option<Result<(), String>>) {
        match fin {
            None => if let Some(b) = &mut self.dictado.baja { b.van = van; },
            Some(r) => { let a = self.dictado.baja.take().map_or("", |b| b.archivo); self.dictado.pega_modelo = r.err().map(|e| (a.into(), e)); }
        }
        self.repintar();
    }
    /// `elige` dice qué archivo, o ninguno si se canceló.
    pub fn importar_modelo(&mut self, elige: impl FnOnce() -> Result<Option<PathBuf>, String> + Send + 'static) {
        if std::mem::replace(&mut self.dictado.importa, true) { return; }
        self.dictado.pega_modelo = None;
        let px = self.proxy.clone();
        std::thread::spawn(move || {
            let r = elige().and_then(|p| p.map_or(Ok(()), |p| modelos::importar(&p, &modelos::carpeta(), modelos::probar)));
            let _ = px.send_event(Aviso::ImportaDictado(r));
        });
    }
    pub fn llega_importado(&mut self, r: Result<(), String>) {
        let d = &mut self.dictado;
        (d.importa, d.pega_modelo, d.propios) = (false, r.err().map(|e| (String::new(), e)), None);
        self.repintar();
    }
    /// Preguntar cuáles hay puede tardar: mientras tanto se ofrece el del sistema.
    pub fn pedir_microfonos(&self) -> Vec<String> {
        let px = self.proxy.clone();
        std::thread::spawn(move || { let _ = px.send_event(Aviso::Microfonos(microfono::lista())); });
        vec![DEL_SISTEMA.into()]
    }
    pub fn llegan_microfonos(&mut self, v: Vec<String>) {
        if self.hoja.abierta != Some("dictado_microfono") { return; }
        self.hoja.lista = [DEL_SISTEMA.to_string()].into_iter().chain(v).collect();
        self.repintar();
    }
    fn menu_idiomas(&mut self) {
        let mut items: Vec<Item> = self.idiomas_dictado(true).into_iter().map(|i| Item::Op(nombre(&i).into(), if i == self.cfg.dictado_idioma { "el de ahora".into() } else { String::new() }, Orden::Dictado(Toca::Idioma(i)), true)).collect();
        items.extend(self.menu_pulir());
        if !items.is_empty() { items.push(Item::Sep); }
        items.push(Item::Op("Ajustes del dictado…".into(), String::new(), Orden::Dictado(Toca::Ajustes), true));
        let (x, y) = self.raton;
        self.menu = Some(Menu { x, y: -y, items, panel: self.foco() });
    }
}

// ── Dibujo ────────────────────────────────────────────────────────────────────
impl App {
    /// El micrófono de la barra de abajo. Devuelve dónde empieza.
    pub fn pintar_micro(&self, l: &mut Lienzo, g: &mut Grafico, fin: i32, y: i32, h: i32) -> i32 {
        let t = g.t;
        let (cy, by) = ((y + h / 2) as f32, (y + h / 2) as f32 + 4.1 * g.s);
        let cod = self.cfg.dictado_idioma.split('-').next().unwrap_or_default().to_uppercase();
        let (wi, wm) = (g.ancho(&cod, 10.5) as i32 + g.p(12.0), g.p(26.0));
        let x = fin - wi - wm;
        let oye = self.dictado.activo();
        let r = (x, y, wm, h);
        let en = g.zona(r, Accion::Dictado(Toca::Alternar));
        if en || oye { l.redondo(x, y, wm, h, 6.0 * g.s, if oye { mezclar(t.barra, t.rojo, 60) } else { t.sobre }, 255); }
        g.icono(l, Icono::Micro, x as f32 + wm as f32 / 2.0, cy, 13.0, if oye { t.rojo } else if en { t.texto } else { t.tenue });
        let atajo = self.cfg.atajos.bonito(Atajo::Dictar);
        g.explica(r, || format!("{} · {atajo}", if oye { "Terminar de dictar" } else { "Dictar (beta)" }));
        let r = (x + wm, y, wi, h);
        let en = g.zona(r, Accion::Dictado(Toca::Idiomas));
        if en { l.redondo(r.0, r.1, r.2, r.3, 6.0 * g.s, t.sobre, 255); }
        g.txt(l, &cod, (r.0 + g.p(6.0)) as f32, by, 10.5, if en { t.texto } else { t.apagado });
        x
    }
    /// Lo dictado se ve en el cursor: los controles van en la barra de abajo, donde no lo tapan. Si no caben, en la caja.
    pub fn dicta_en_barra(&self, g: &Grafico) -> bool {
        let d = &self.dictado;
        d.activo() && d.pega.is_none() && !d.mudo && g.contenido.2 >= g.p(640.0) && self.se_ve_en(self.foco())
    }
    /// Los controles, a la izquierda del micrófono. Devuelve dónde empiezan.
    pub fn pintar_controles(&self, l: &mut Lienzo, g: &mut Grafico, fin: i32, y: i32, h: i32) -> i32 {
        let t = g.t;
        let (d, cy) = (&self.dictado, (y + h / 2) as f32);
        let s = match d.fase { Fase::Cierra => "Terminando…", Fase::Abre => "Ya puedes hablar", _ => "Te escucho" };
        let mut x = fin - g.p(4.0) - h;
        g.boton(l, Icono::Cerrar, (x, y, h, h), 10.0, false, Accion::Dictado(Toca::Cancelar));
        g.explica((x, y, h, h), || "Descartar · Esc".into());
        if d.fase != Fase::Cierra {
            x -= h;
            let atajo = self.cfg.atajos.bonito(Atajo::Dictar);
            g.boton(l, Icono::Visto, (x, y, h, h), 13.0, false, Accion::Dictado(Toca::Alternar));
            g.explica((x, y, h, h), || format!("Escribir lo dicho · {atajo}"));
        }
        x = self.pintar_modo(l, g, x, y, h) - g.p(10.0);
        x -= g.der(l, s, x as f32, cy + 4.1 * g.s, 11.5, if d.fase == Fase::Oye { t.texto } else { t.tenue }) as i32 + g.p(18.0);
        if d.fase == Fase::Oye { pintar_voz(l, g, x as f32, cy, t.barra, &d.voz) } else { giro_en(l, g, x as f32, cy, t.barra) }
        x - g.p(14.0)
    }
    /// Cómo va, encima de la barra de abajo. Lo que se oye se ve en el cursor; aquí, solo si ahí no se puede.
    pub fn pintar_dictado(&mut self, l: &mut Lienzo, g: &mut Grafico, z: Rect) {
        if !self.dictado.a_la_vista() || self.dicta_en_barra(g) { return; }
        let t = g.t;
        let d = &self.dictado;
        let oye = d.fase == Fase::Oye;
        let borde = if d.pega.is_some() || oye && !d.mudo { mezclar(t.fondo, t.rojo, 85) } else if oye { mezclar(t.fondo, t.ambar, 130) } else { t.activo };
        let corto = d.pega.is_none() && !d.mudo && self.se_ve_en(self.foco());
        let ((x, y, w, h), fondo) = recuadro(l, g, z, false, corto, borde);
        let (cy, by, q) = ((y + h / 2) as f32, (y + h / 2) as f32 + 4.6 * g.s, g.p(28.0));
        let ix = (x + g.p(22.0)) as f32;
        match d.fase {
            Fase::Quieto => g.icono(l, Icono::Micro, ix, cy, 14.0, t.rojo),
            Fase::Abre | Fase::Cierra => giro_en(l, g, ix, cy, fondo),
            Fase::Oye if d.mudo => g.icono(l, Icono::Micro, ix, cy, 14.0, t.ambar),
            Fase::Oye => pintar_voz(l, g, ix, cy, fondo, &d.voz),
        }
        let mut fin = x + w - g.p(7.0) - q;
        let r = (fin, y + (h - q) / 2, q, q);
        g.boton(l, Icono::Cerrar, r, 11.0, false, Accion::Dictado(Toca::Cancelar));
        g.explica(r, || if self.dictado.activo() { "Descartar · Esc".into() } else { "Cerrar · Esc".into() });
        if matches!(d.fase, Fase::Abre | Fase::Oye) {
            fin -= q + g.p(2.0);
            let (r, atajo) = ((fin, r.1, q, q), self.cfg.atajos.bonito(Atajo::Dictar));
            g.boton(l, Icono::Visto, r, 14.0, false, Accion::Dictado(Toca::Alternar));
            g.explica(r, || format!("Escribir lo dicho · {atajo}"));
        }
        if d.activo() { fin = self.pintar_modo(l, g, fin, y, h); }
        let tx = (x + g.p(42.0)) as f32;
        let max = fin as f32 - tx - 10.0 * g.s;
        if d.pega.is_none() && !corto && !d.va.is_empty() {
            // Si no cabe, interesa lo último que dijiste.
            let s = cola(&d.va, max, |s| g.ancho(s, 13.0));
            let (firme, resto) = partir(&s, d.va.chars().count().saturating_sub(d.firme));
            let mas = g.txt(l, firme, tx, by, 13.0, if d.fase == Fase::Cierra { t.tenue } else { t.texto });
            g.txt_max(l, resto, mas, by, 13.0, tx + max - mas, t.tenue);
            return;
        }
        let (s, c) = match (&d.pega, d.fase) {
            (Some(e), _) => (e.clone(), t.texto),
            (_, Fase::Cierra) => ("Terminando…".into(), t.tenue),
            _ if d.mudo => ("No llega sonido. ¿Es este tu micrófono? Se cambia en Ajustes".into(), t.texto),
            (_, Fase::Abre) if corto => ("Ya puedes hablar".into(), t.tenue),
            (_, Fase::Oye) if corto => ("Te escucho".into(), t.texto),
            (_, Fase::Abre) => ("Abriendo el modelo. Ya puedes hablar".into(), t.tenue),
            _ => (format!("Te escucho en {}", nombre(&self.cfg.dictado_idioma).to_lowercase()), t.tenue),
        };
        g.txt_max(l, &s, tx, by, 13.0, max, c);
    }
    /// En Ajustes, a la derecha de «Modelos». Devuelve dónde empieza.
    pub fn pintar_importar(&self, l: &mut Lienzo, g: &mut Grafico, fin: i32, y: i32, h: i32) -> i32 {
        if self.dictado.importa { let an = g.der(l, "Importando…", fin as f32, (y + h / 2) as f32 + 4.4 * g.s, 12.5, g.t.tenue); return fin - an as i32; }
        boton(l, g, "Importar modelo…", fin, y, h, false, Toca::Importar)
    }
    /// En Ajustes, debajo de «Modelos»: cada uno y lo que se puede hacer con él.
    pub fn pintar_modelo(&mut self, l: &mut Lienzo, g: &mut Grafico, x: i32, y: i32, w: i32) -> i32 {
        let t = g.t;
        let en = modelos::carpeta();
        let toca = self.modelo_dictado().unwrap_or_default();
        let propios = self.dictado.propios().to_vec();
        let mut y = y;
        if let Some((_, e)) = self.dictado.pega_modelo.as_ref().filter(|p| p.0.is_empty()) { g.txt_max(l, e, x as f32, (y + g.p(10.0)) as f32, 12.5, w as f32, t.rojo); y += g.p(22.0); }
        let (h, hb, pad) = (g.p(50.0), g.p(28.0), g.p(14.0));
        let alto = h * (modelos::MODELOS.len() + propios.len()) as i32;
        l.borde(x, y, w, alto, 9.0 * g.s, t.linea, 255);
        // Los importados van primero: al final de la lista no se verían.
        let filas = propios.iter().map(|p| (p.archivo.as_str(), p.nombre().to_string(), None, p.ocupa)).chain(modelos::MODELOS.iter().map(|m| (m.voz.nombre, m.nombre.to_string(), Some(m), m.ocupa())));
        for (i, (archivo, nom, m, ocupa)) in filas.enumerate() {
            if i > 0 { l.rect(x + pad, y, w - 2 * pad, 1, t.linea); }
            let (by, cy, usa) = (y + (h - hb) / 2, (y + h / 2) as f32, archivo == toca);
            let mut fin = x + w - pad;
            let baja = self.dictado.baja.as_ref().filter(|b| b.archivo == archivo).map(|b| (b.van, b.total));
            let falta = m.map_or(0, |m| m.falta(&en));
            let nota = if let Some((a, b)) = baja {
                fin = boton(l, g, "Cancelar", fin, by, hb, false, Toca::NoBajar);
                format!("Descargando: {} de {}", megas(a), megas(b))
            } else if let Some(m) = m.filter(|_| falta > 0) {
                if self.dictado.baja.is_none() { fin = boton(l, g, &format!("Descargar {}", megas(falta)), fin, by, hb, usa, Toca::Bajar(m.voz.nombre)); }
                format!("Ocupará {} en disco", megas(ocupa))
            } else {
                fin -= hb;
                let r = (fin, by, hb, hb);
                g.boton(l, Icono::Cerrar, r, 11.0, false, Accion::Dictado(Toca::Borrar(archivo.into())));
                g.explica(r, || "Borrar del equipo".into());
                fin -= g.p(6.0);
                if usa { fin -= g.der(l, "En uso", (fin - g.p(8.0)) as f32, cy + 4.4 * g.s, 12.5, t.acento) as i32 + g.p(8.0); }
                else { fin = boton(l, g, "Usar", fin, by, hb, false, Toca::Usar(archivo.into())); }
                match propios.iter().find(|p| p.archivo == archivo) {
                    Some(p) => format!("Importado · {} · {}", p.idiomas.iter().map(|i| nombre(i).to_lowercase()).collect::<Vec<_>>().join(", "), megas(ocupa)),
                    None => format!("Listo · {}", megas(ocupa)),
                }
            };
            // Acento: el que se usa. Verde: en el equipo.
            let ix = (x + g.p(20.0)) as f32;
            if baja.is_some() { giro_en(l, g, ix, cy, t.fondo); }
            else if falta == 0 && usa { g.icono(l, Icono::Visto, ix, cy, 14.0, t.acento); }
            else if m.is_none() { g.icono(l, Icono::Archivo, ix, cy, 14.0, t.verde); }
            else if falta == 0 { l.circulo(ix, cy, 3.0 * g.s, t.verde); }
            let tx = x + g.p(38.0);
            let max = (fin - tx - pad) as f32;
            g.txt_max(l, &nom, tx as f32, (y + g.p(21.0)) as f32, 13.0, max, if falta == 0 || usa || baja.is_some() { t.texto } else { mezclar(t.fondo, t.texto, 200) });
            let pega = self.dictado.pega_modelo.as_ref().filter(|p| p.0 == archivo);
            // El que se usa dice de quién es, con enlace a su página.
            let (mut tx, mut max) = (tx, max);
            if usa && falta == 0 && m.is_some() && pega.is_none() {
                let (s, ny) = ("TinyASR, de Telegram", y + g.p(38.0));
                let an = g.ancho(s, 11.5) as i32 + g.p(17.0);
                if (an as f32) < max {
                    let r = (tx, ny - g.p(12.0), an, g.p(16.0));
                    let en = g.zona(r, Accion::Dictado(Toca::Pagina));
                    g.explica(r, || "Ver su página en Hugging Face".into());
                    g.icono(l, Icono::Telegram, (tx + g.p(6.0)) as f32, ny as f32 - 4.0 * g.s, 12.0, 0x26a5e4);
                    g.txt(l, s, (tx + g.p(17.0)) as f32, ny as f32, 11.5, if en { t.acento } else { t.texto });
                    (tx, max) = (tx + an, max - an as f32);
                    g.txt_max(l, &format!("  ·  {nota}"), tx as f32, ny as f32, 11.5, max, t.tenue);
                    max = 0.0;
                }
            }
            if max > 0.0 { g.txt_max(l, pega.map_or(&nota, |p| &p.1), tx as f32, (y + g.p(38.0)) as f32, 11.5, max, if pega.is_some() { t.rojo } else { t.tenue }); }
            if let Some((a, b)) = baja {
                let r = (tx, y + h - g.p(6.0), max as i32, g.p(3.0));
                l.redondo(r.0, r.1, r.2, r.3, 1.5 * g.s, t.activo, 255);
                l.redondo(r.0, r.1, (max * (a as f32 / b.max(1) as f32).min(1.0)) as i32, r.3, 1.5 * g.s, t.acento, 255);
            }
            y += h;
        }
        y
    }
}
/// La caja del dictado, sobre la barra de abajo; `encima`, para cuando ya hay otra, y `corto`, si solo lleva los controles. Devuelve dónde va y su fondo.
pub fn recuadro(l: &mut Lienzo, g: &mut Grafico, z: Rect, encima: bool, corto: bool, borde: u32) -> (Rect, u32) {
    let (w, h) = (g.p(if corto { 400.0 } else { 620.0 }).min(z.2 - g.p(24.0)), g.p(42.0));
    let (x, y) = (z.0 + (z.2 - w) / 2, z.1 + z.3 - h - g.p(12.0) - if encima { h + g.p(8.0) } else { 0 });
    let (rad, fondo) = (12.0 * g.s, mezclar(g.t.fondo, g.t.texto, 18));
    for i in 1..=8 { l.redondo(x - i, y - i + g.p(4.0), w + 2 * i, h + 2 * i, rad + i as f32, 0, 5); }
    l.redondo(x, y, w, h, rad, fondo, 255);
    l.borde(x, y, w, h, rad, borde, 255);
    g.zona((x, y, w, h), Accion::Nada);
    ((x, y, w, h), fondo)
}
/// Un botón que termina en `fin`. Devuelve dónde empieza.
fn boton(l: &mut Lienzo, g: &mut Grafico, s: &str, fin: i32, y: i32, h: i32, fuerte: bool, que: Toca) -> i32 {
    let t = g.t;
    let an = g.ancho(s, 12.5) as i32 + g.p(24.0);
    let r = (fin - an, y, an, h);
    let sobre = g.zona(r, Accion::Dictado(que));
    l.redondo(r.0, r.1, r.2, r.3, 7.0 * g.s, if fuerte { if sobre { t.texto } else { t.acento } } else if sobre { t.activo } else { t.sobre }, 255);
    g.txt(l, s, (r.0 + g.p(12.0)) as f32, (y + h / 2) as f32 + 4.4 * g.s, 12.5, if fuerte { t.fondo } else { t.texto });
    r.0
}
/// El final de un texto que no cabe entero.
fn cola(s: &str, max: f32, mut mide: impl FnMut(&str) -> f32) -> String {
    if mide(s) <= max { return s.into(); }
    let v: Vec<usize> = s.char_indices().map(|c| c.0).collect();
    let i = v.partition_point(|i| mide(&format!("…{}", &s[*i..])) > max);
    format!("…{}", v.get(i).map_or("", |i| &s[*i..]))
}

/// Separa las últimas `k` letras.
fn partir(s: &str, k: usize) -> (&str, &str) { s.split_at(s.char_indices().rev().take(k).last().map_or(s.len(), |c| c.0)) }

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn se_ve_lo_ultimo_que_se_dijo() {
        let mide = |s: &str| s.chars().count() as f32;
        assert_eq!(cola("corto", 5.0, mide), "corto");
        assert_eq!(cola("una canción muy larga ñandú", 6.0, mide), "…ñandú");
        assert_eq!(cola("nada cabe", 0.0, mide), "…");
    }
    #[test]
    fn al_parar_la_descarga_sigue() {
        let mut d = Dictado { fase: Fase::Oye, va: "hola".into(), baja: Some(Baja { archivo: "a", van: 1, total: 2, corta: Default::default() }), ..Default::default() };
        d.parar();
        assert!(!d.activo() && d.va.is_empty() && d.baja.is_some());
        assert_eq!(d.n, 1);
    }
    #[test]
    fn lo_dictado_no_ejecuta_ni_engana() {
        assert_eq!(limpio("rm -rf /\r\n\u{1b}[31mhola\u{3}\u{85} \u{2028}ya\u{202e}sí"), "rm -rf / [31mhola yasí");
        assert_eq!(limpio("  ¿Qué   tal? \n"), "¿Qué tal?");
        assert_eq!(limpio("\u{7}\n"), "");
    }
    #[test]
    fn cada_idioma_de_la_lista_tiene_nombre() {
        for i in modelos::MODELOS.iter().flat_map(|m| m.idiomas) { assert_ne!(nombre(i), *i); }
        assert_eq!(nombre("tt"), "tt");
    }
    #[test]
    fn se_separa_lo_que_aun_cambia() {
        assert_eq!((partir("…así fue", 3), partir("ñandú", 0), partir("sí", 9)), (("…así ", "fue"), ("ñandú", ""), ("", "sí")));
    }
    #[test]
    fn viene_apagado() { let c = crate::config::Config::default(); assert!(!c.dictado); assert_eq!(c.dictado_microfono, DEL_SISTEMA); }
}
