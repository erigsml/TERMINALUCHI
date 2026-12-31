//! Lo que tiene que saber hacer un transcriptor, sea cual sea, y los que hay.
use super::modelos::Familia;
use std::path::PathBuf;
use std::time::Instant;
use tinyasr::{Event, Models, Options, Session, Word};

pub trait Motor {
    /// Recibe audio (mono, 16 kHz, de -1 a 1) y devuelve todo lo dicho hasta ahora, si cambió.
    fn oir(&mut self, audio: &[f32]) -> Option<String>;
    /// Cuántas letras de eso, desde el principio, ya son bastante seguras. Lo demás se acaba de oír y suele cambiar.
    fn firme(&self) -> usize;
    /// Ya no hay más audio: el texto definitivo.
    fn terminar(&mut self) -> String;
}

/// Lo que hace falta para abrir un modelo, como lo da `modelos::rutas`.
type Que<'a> = &'a (Familia, PathBuf, PathBuf);

/// Abre el modelo y se lo presta a `usa`.
pub fn con_motor<R>((familia, voz, silencio): Que, idioma: &str, usa: impl FnOnce(&mut dyn Motor) -> R) -> Result<R, String> {
    match familia {
        Familia::TinyAsr => {
            let mut modelo = Models::load_file(voz, silencio).map_err(|e| format!("No se pudo abrir el modelo: {e}"))?;
            // Con más de 4 no va más rápido, y le quita sitio a lo que esté corriendo.
            modelo.set_threads(std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4));
            let t = Instant::now();
            let o = Options { clock: Some(Box::new(move || t.elapsed().as_secs_f64())), ..Default::default() };
            Ok(usa(&mut Tiny { s: Session::new(&modelo, idioma, o).map_err(|_| "Ese modelo no entiende el idioma elegido")?, firme: vec![], seguras: 0 }))
        }
    }
}
/// Los idiomas que entiende.
pub fn idiomas((familia, voz, silencio): Que) -> Result<Vec<String>, String> {
    match familia { Familia::TinyAsr => Ok(Models::load_file(voz, silencio)?.langs().into_iter().map(String::from).collect()) }
}

struct Tiny<'m> { s: Session<'m>, /** Lo que ya no va a cambiar. */ firme: Vec<Word>, /** Letras que ya se releyeron con su contexto. */ seguras: usize }
impl Tiny<'_> {
    fn tomar(&mut self, v: Vec<Event>) -> Option<String> {
        let mut r = None;
        for e in v {
            match e {
                Event::Commit(w) => { self.firme.extend(w); r = Some(unir(&self.firme)); self.seguras = r.iter().flat_map(|t| t.chars()).count(); }
                Event::Replace(w) => { self.firme = w; r = Some(unir(&self.firme)); self.seguras = r.iter().flat_map(|t| t.chars()).count(); }
                Event::Partial { open, tail } => { self.seguras = unir(self.firme.iter().chain(&open)).chars().count(); r = Some(unir(self.firme.iter().chain(&open).chain(&tail))); }
                _ => {}
            }
        }
        r
    }
}
impl Motor for Tiny<'_> {
    fn oir(&mut self, audio: &[f32]) -> Option<String> { let v = self.s.push(audio); self.tomar(v) }
    fn firme(&self) -> usize { self.seguras }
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
        assert!(con_motor(&super::super::modelos::rutas("fr-de.tzf", &d).unwrap(), "fr", |_| ()).unwrap_err().starts_with("No se pudo abrir"));
    }
}
