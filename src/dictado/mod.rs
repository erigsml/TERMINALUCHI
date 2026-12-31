//! Dictar con el micrófono, en la terminal y en el chat. Es beta y viene apagado: mientras no se usa, no hay modelo
//! en la memoria ni en el disco.
mod microfono;
mod modelos;
mod motor;
mod proceso;

use crate::app::{Accion, App, Item, Menu, Orden, Rect};
use crate::atajos::Atajo;
use crate::config::{Tipo, opcion};
use crate::iconos::Icono;
use crate::interfaz::Grafico;
use crate::lienzo::{Lienzo, mezclar};
use crate::terminal::Aviso;
pub use microfono::DEL_SISTEMA;
pub use proceso::{Dicho, correr};
use std::io::{BufRead, BufReader, Write};
use std::process::{ChildStdin, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// Los que se pueden elegir en Ajustes.
pub fn microfonos() -> Vec<String> {
    #[cfg(windows)]
    let v = microfono::lista();
    #[cfg(unix)]
    let v = vec![];
    [DEL_SISTEMA.to_string()].into_iter().chain(v).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub enum Toca { Alternar, Cancelar, /** El menú de idiomas. */ Idiomas, Idioma(&'static str), Ajustes, Bajar, NoBajar, Borrar }
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Fase { #[default] Quieto, /** Abriendo el modelo; el micrófono ya oye. */ Abre, Oye, /** Falta el texto definitivo. */ Cierra }

#[derive(Default)]
pub struct Dictado {
    fase: Fase,
    va: String,
    mudo: bool,
    pega: Option<String>,
    /// Al soltarla, el proceso entiende que ya no hace falta y sale.
    habla: Option<ChildStdin>,
    /// Qué dictado es: lo que llegue de otro anterior no cuenta.
    n: u64,
    baja: Option<(u64, u64, Arc<AtomicBool>)>,
    pega_baja: Option<String>,
}
impl Dictado {
    pub fn activo(&self) -> bool { self.fase != Fase::Quieto }
    pub fn a_la_vista(&self) -> bool { self.activo() || self.pega.is_some() }
    fn parar(&mut self) { *self = Dictado { n: self.n + 1, baja: self.baja.take(), pega_baja: self.pega_baja.take(), ..Default::default() }; }
}

fn nombre(idioma: &str) -> &'static str {
    match opcion("dictado_idioma").map(|o| &o.tipo) { Some(Tipo::Elige(v)) => v.iter().find(|q| q.0 == idioma).map_or("", |q| q.1), _ => "" }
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
                self.poner_opcion("dictado_idioma", k);
                // Con algo ya dicho, el nuevo vale desde el próximo.
                if self.dictado.activo() && self.dictado.va.is_empty() { self.dictado.parar(); self.empezar_dictado(); }
            }
            Toca::Ajustes => { self.temas = crate::tema::todos(); self.abrir_propia(crate::app::Propia::Ajustes); self.ir_a_seccion(1); self.hoja.busca = "dictado".into(); }
            Toca::Bajar => self.bajar_modelo(),
            Toca::NoBajar => if let Some(b) = &self.dictado.baja { b.2.store(true, Relaxed); },
            Toca::Borrar => {
                self.dictado.parar();
                if let Some(Err(e)) = modelos::para(&self.cfg.dictado_idioma).map(|m| m.borrar(&modelos::carpeta())) { self.dictado.pega_baja = Some(format!("No se pudo borrar: {e}")); }
            }
        }
        self.repintar();
    }
    fn empezar_dictado(&mut self) {
        if !modelos::para(&self.cfg.dictado_idioma).is_some_and(|m| m.esta(&modelos::carpeta())) { self.tocar_dictado(Toca::Ajustes); return; }
        self.dictado.parar();
        let n = self.dictado.n;
        let r = crate::sistema::orden(&crate::charla::orquesta::programa()).args(["dictar", &self.cfg.dictado_idioma, &self.cfg.dictado_microfono]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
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
            Dicho::Va(t) => { d.va = t; d.mudo = false; }
            Dicho::Mudo => d.mudo = true,
            Dicho::Falla(e) => { d.parar(); d.pega = Some(e); }
            Dicho::Fin(t) => { d.parar(); self.escribir_dictado(&t); }
        }
        self.repintar();
    }
    /// Lo deja escrito donde se esté escribiendo. Nunca lo envía ni lo ejecuta.
    fn escribir_dictado(&mut self, t: &str) {
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        if t.is_empty() { self.dictado.pega = Some("No se entendió nada".into()); return; }
        let f = self.foco();
        if let Some(c) = self.charla(f) {
            let pegado = c.campo.t[..c.campo.rango().0].chars().next_back().is_some_and(|c| !c.is_whitespace());
            return self.pegar_texto(&if pegado { format!(" {t}") } else { t });
        }
        if self.panel().is_some_and(|p| p.viva.is_some() || p.vista.is_some()) { return self.pegar_texto(&(t + " ")); }
        self.copiar(t);
        self.dictado.pega = Some("Aquí no se puede escribir: lo dictado quedó copiado".into());
    }
    fn bajar_modelo(&mut self) {
        let Some(m) = modelos::para(&self.cfg.dictado_idioma) else { return };
        if self.dictado.baja.is_some() { return; }
        let (px, corta, en) = (self.proxy.clone(), Arc::new(AtomicBool::new(false)), modelos::carpeta());
        self.dictado.pega_baja = None;
        self.dictado.baja = Some((0, m.falta(&en), corta.clone()));
        std::thread::spawn(move || {
            let r = m.bajar(&en, &corta, |b| { let _ = px.send_event(Aviso::BajaDictado(b, None)); });
            let r = if corta.load(Relaxed) { Ok(()) } else { r };
            let _ = px.send_event(Aviso::BajaDictado(0, Some(r)));
        });
    }
    pub fn llega_baja(&mut self, van: u64, fin: Option<Result<(), String>>) {
        match fin {
            None => if let Some(b) = &mut self.dictado.baja { b.0 = van; },
            Some(r) => { self.dictado.baja = None; self.dictado.pega_baja = r.err(); }
        }
        self.repintar();
    }
    fn menu_idiomas(&mut self) {
        let Some(Tipo::Elige(v)) = opcion("dictado_idioma").map(|o| &o.tipo) else { return };
        let mut items: Vec<Item> = v.iter().map(|(k, n)| Item::Op((*n).into(), if *k == self.cfg.dictado_idioma { "el de ahora".into() } else { String::new() }, Orden::Dictado(Toca::Idioma(k)), true)).collect();
        items.extend([Item::Sep, Item::Op("Ajustes del dictado…".into(), String::new(), Orden::Dictado(Toca::Ajustes), true)]);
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
        let cod = self.cfg.dictado_idioma.to_uppercase();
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
    /// Lo que se va oyendo, encima de la barra de abajo.
    pub fn pintar_dictado(&mut self, l: &mut Lienzo, g: &mut Grafico, z: Rect) {
        if !self.dictado.a_la_vista() { return; }
        let t = g.t;
        let d = &self.dictado;
        let (w, h) = (g.p(620.0).min(z.2 - g.p(24.0)), g.p(38.0));
        let (x, y) = (z.0 + (z.2 - w) / 2, z.1 + z.3 - h - g.p(10.0));
        l.redondo(x, y, w, h, 10.0 * g.s, mezclar(t.fondo, t.texto, 22), 255);
        l.borde(x, y, w, h, 10.0 * g.s, if d.activo() { mezclar(t.fondo, t.rojo, 150) } else { t.linea }, 255);
        g.zona((x, y, w, h), Accion::Nada);
        let (cy, by, q) = ((y + h / 2) as f32, (y + h / 2) as f32 + 4.4 * g.s, g.p(26.0));
        g.icono(l, Icono::Micro, (x + g.p(19.0)) as f32, cy, 14.0, if d.activo() { t.rojo } else { t.tenue });
        let (s, c) = match (&d.pega, d.fase) {
            (Some(e), _) => (e.clone(), t.texto),
            (_, Fase::Cierra) if d.va.is_empty() => ("Terminando…".into(), t.tenue),
            _ if !d.va.is_empty() => (d.va.clone(), t.texto),
            _ if d.mudo => ("No llega sonido. ¿Es este tu micrófono? Se cambia en Ajustes".into(), t.ambar),
            (_, Fase::Abre) => ("Ya puedes hablar…".into(), t.tenue),
            _ => (format!("Te escucho en {}…", nombre(&self.cfg.dictado_idioma).to_lowercase()), t.tenue),
        };
        let mut fin = x + w - g.p(6.0) - q;
        g.boton(l, Icono::Cerrar, (fin, y + (h - q) / 2, q, q), 11.0, false, Accion::Dictado(Toca::Cancelar));
        if matches!(self.dictado.fase, Fase::Abre | Fase::Oye) { fin -= q + g.p(2.0); g.boton(l, Icono::Visto, (fin, y + (h - q) / 2, q, q), 14.0, false, Accion::Dictado(Toca::Alternar)); }
        let tx = x + g.p(36.0);
        let max = (fin - tx - g.p(8.0)) as f32;
        // Si no cabe, interesa lo último que dijiste.
        let s = if self.dictado.pega.is_none() { cola(&s, max, |s| g.ancho(s, 12.5)) } else { s };
        g.txt_max(l, &s, tx as f32, by, 12.5, max, c);
    }
    /// En Ajustes, debajo del interruptor: si el modelo está, si falta o cuánto va.
    pub fn pintar_modelo(&mut self, l: &mut Lienzo, g: &mut Grafico, x: i32, y: i32, w: i32) -> i32 {
        let Some(m) = modelos::para(&self.cfg.dictado_idioma) else { return y };
        let t = g.t;
        let h = g.p(66.0);
        l.redondo(x, y, w, h, 9.0 * g.s, mezclar(t.fondo, t.texto, 12), 255);
        l.borde(x, y, w, h, 9.0 * g.s, t.linea, 255);
        let en = modelos::carpeta();
        let (falta, baja) = (m.falta(&en), self.dictado.baja.as_ref().map(|b| (b.0, b.1)));
        let (nota, boton, que) = match (&self.dictado.pega_baja, baja) {
            (_, Some((a, b))) => (format!("Descargando: {} de {}", megas(a), megas(b)), "Cancelar".to_string(), Toca::NoBajar),
            (Some(e), _) => (e.clone(), if falta > 0 { "Reintentar" } else { "Borrar" }.into(), if falta > 0 { Toca::Bajar } else { Toca::Borrar }),
            _ if falta > 0 => ("Se baja una vez de Hugging Face. Tu voz se procesa en esta PC y no se envía".into(), format!("Descargar {}", megas(falta)), Toca::Bajar),
            _ => (format!("Listo. Ocupa {} en disco, y unos 100 MB de RAM solo mientras dictas", megas(m.ocupa())), "Borrar".into(), Toca::Borrar),
        };
        let pad = g.p(16.0);
        let (an, hb) = (g.ancho(&boton, 12.5) as i32 + g.p(28.0), g.p(30.0));
        let r = (x + w - pad - an, y + (h - hb) / 2, an, hb);
        let fuerte = que == Toca::Bajar;
        let sobre = g.zona(r, Accion::Dictado(que));
        l.redondo(r.0, r.1, r.2, r.3, 7.0 * g.s, if fuerte { if sobre { t.texto } else { t.acento } } else if sobre { t.activo } else { t.sobre }, 255);
        g.txt(l, &boton, (r.0 + g.p(14.0)) as f32, (r.1 + hb / 2) as f32 + 4.4 * g.s, 12.5, if fuerte { t.fondo } else { t.texto });
        let max = (r.0 - x - 2 * pad) as f32;
        g.txt_max(l, m.nombre, (x + pad) as f32, (y + g.p(27.0)) as f32, 13.0, max, t.texto);
        g.txt_max(l, &nota, (x + pad) as f32, (y + g.p(46.0)) as f32, 12.0, max, if self.dictado.pega_baja.is_some() && baja.is_none() { t.rojo } else { t.tenue });
        if let Some((a, b)) = baja { l.redondo(x + pad, y + h - g.p(9.0), (max * (a as f32 / b.max(1) as f32).min(1.0)) as i32, g.p(3.0), 1.5 * g.s, t.acento, 255); }
        y + h
    }
}
/// El final de un texto que no cabe entero.
fn cola(s: &str, max: f32, mut mide: impl FnMut(&str) -> f32) -> String {
    if mide(s) <= max { return s.into(); }
    let v: Vec<usize> = s.char_indices().map(|c| c.0).collect();
    let i = v.partition_point(|i| mide(&format!("…{}", &s[*i..])) > max);
    format!("…{}", v.get(i).map_or("", |i| &s[*i..]))
}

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
        let mut d = Dictado { fase: Fase::Oye, va: "hola".into(), baja: Some((1, 2, Default::default())), ..Default::default() };
        d.parar();
        assert!(!d.activo() && d.va.is_empty() && d.baja.is_some());
        assert_eq!(d.n, 1);
    }
    #[test]
    fn viene_apagado() { let c = crate::config::Config::default(); assert!(!c.dictado); assert_eq!(c.dictado_microfono, DEL_SISTEMA); }
}
