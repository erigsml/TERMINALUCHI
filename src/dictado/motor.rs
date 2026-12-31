//! Lo que tiene que saber hacer un transcriptor, sea cual sea, y los que hay.
use super::modelos::{Familia, Modelo};
use std::path::Path;
use std::time::Instant;
use tinyasr::{Event, Models, Options, Session, Word};

pub trait Motor {
    /// Recibe audio (mono, 16 kHz, de -1 a 1) y devuelve todo lo dicho hasta ahora, si cambió.
    fn oir(&mut self, audio: &[f32]) -> Option<String>;
    /// Ya no hay más audio: el texto definitivo.
    fn terminar(&mut self) -> String;
}

/// Abre el modelo y se lo presta a `usa`.
pub fn con_motor<R>(m: &Modelo, en: &Path, idioma: &str, usa: impl FnOnce(&mut dyn Motor) -> R) -> Result<R, String> {
    match m.familia {
        Familia::TinyAsr => {
            let mut modelo = Models::load_file(m.voz.ruta(en), m.silencio.ruta(en)).map_err(|e| format!("No se pudo abrir el modelo: {e}"))?;
            // Con más de 4 no va más rápido, y le quita sitio a lo que esté corriendo.
            modelo.set_threads(std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4));
            let t = Instant::now();
            let o = Options { clock: Some(Box::new(move || t.elapsed().as_secs_f64())), ..Default::default() };
            Ok(usa(&mut Tiny { s: Session::new(&modelo, idioma, o)?, firme: vec![] }))
        }
    }
}

struct Tiny<'m> { s: Session<'m>, /** Lo que ya no va a cambiar. */ firme: Vec<Word> }
impl Tiny<'_> {
    fn tomar(&mut self, v: Vec<Event>) -> Option<String> {
        let mut r = None;
        for e in v {
            match e {
                Event::Commit(w) => { self.firme.extend(w); r = Some(unir(&self.firme)); }
                Event::Replace(w) => { self.firme = w; r = Some(unir(&self.firme)); }
                Event::Partial { open, tail } => r = Some(unir(self.firme.iter().chain(&open).chain(&tail))),
                _ => {}
            }
        }
        r
    }
}
impl Motor for Tiny<'_> {
    fn oir(&mut self, audio: &[f32]) -> Option<String> { let v = self.s.push(audio); self.tomar(v) }
    fn terminar(&mut self) -> String { let v = self.s.finish(); self.tomar(v); unir(&self.firme) }
}
fn unir<'a>(v: impl IntoIterator<Item = &'a Word>) -> String {
    v.into_iter().fold(String::new(), |mut s, w| { if !s.is_empty() && !w.join { s.push(' '); } s += w.text.trim(); s })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn las_palabras_se_juntan() {
        let w = |t: &str, join| Word { text: t.into(), start: 0.0, end: 0.0, join };
        assert_eq!(unir(&[w("Hola,", false), w("mano", false), w(".", true)]), "Hola, mano.");
        assert_eq!(unir(&[]), "");
    }
    #[test]
    fn un_modelo_roto_se_dice() {
        let d = std::env::temp_dir().join("tlu-dictado-no-existe");
        assert!(con_motor(&super::super::modelos::MODELOS[0], &d, "es", |_| ()).unwrap_err().starts_with("No se pudo abrir"));
    }
}
