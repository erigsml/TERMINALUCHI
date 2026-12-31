//! `terminaluchi dictar`: oye y transcribe en un proceso aparte. Al cerrarse, el sistema recupera toda su memoria,
//! y si el modelo falla no se lleva la ventana.
//!
//! Dice lo que va oyendo por la salida, una línea de JSON cada vez. Por la entrada espera `fin` para dar el texto
//! definitivo; si se cierra sin eso (se canceló o la ventana ya no está), sale sin más.
use super::microfono::{self, Fuente, HZ};
use super::modelos;
use super::motor::{Motor, con_motor};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Dicho {
    /// El modelo ya está abierto.
    Oye,
    /// Lo dicho hasta ahora; todavía puede cambiar.
    Va(String),
    /// Lleva un rato sin que llegue sonido.
    Mudo,
    Fin(String),
    Falla(String),
}
pub const FIN: &str = "fin";
/// Por si alguien se lo deja encendido.
const TOPE: usize = 10 * 60 * HZ as usize;
/// Por debajo de esto no es que hables bajo: es que no llega nada.
const SILENCIO: i16 = 60;
const MUDO_TRAS: usize = 3 * HZ as usize;

fn decir(d: &Dicho) -> bool {
    let Ok(s) = serde_json::to_string(d) else { return false };
    let mut o = std::io::stdout().lock();
    writeln!(o, "{s}").and_then(|()| o.flush()).is_ok()
}

pub fn correr(args: &[String]) -> i32 {
    let [idioma, micro] = args else { eprintln!("Uso: terminaluchi dictar <idioma> <micrófono>"); return 2 };
    let fin = Arc::new(AtomicBool::new(false));
    let f = fin.clone();
    std::thread::spawn(move || {
        for l in std::io::stdin().lock().lines().map_while(Result::ok) { if l.trim() == FIN { f.store(true, Relaxed); return; } }
        std::process::exit(0);
    });
    match dictar(idioma, micro, &fin) { Ok(t) => { decir(&Dicho::Fin(t)); 0 } Err(e) => { decir(&Dicho::Falla(e)); 1 } }
}
fn dictar(idioma: &str, micro: &str, fin: &AtomicBool) -> Result<String, String> {
    let m = modelos::para(idioma).ok_or("No hay un modelo para ese idioma")?;
    // Antes que el modelo: así no se pierde la primera palabra.
    let f = microfono::abrir(micro)?;
    con_motor(m, &modelos::carpeta(), idioma, |motor| { decir(&Dicho::Oye); oir(motor, f, fin, &decir) })?
}
/// Va pasando el audio al motor hasta que se pida parar.
fn oir(motor: &mut dyn Motor, mut f: Box<dyn Fuente>, fin: &AtomicBool, dice: &dyn Fn(&Dicho) -> bool) -> Result<String, String> {
    let a_f32 = |v: &[i16]| v.iter().map(|x| *x as f32 / 32768.0).collect::<Vec<_>>();
    let (mut total, mut callado, mut antes) = (0, 0, String::new());
    while !fin.load(Relaxed) && total < TOPE {
        let v = f.leer()?;
        if v.is_empty() { continue; }
        total += v.len();
        let suena = v.iter().any(|x| x.unsigned_abs() > SILENCIO as u16);
        let previo = callado;
        callado = if suena { 0 } else { previo + v.len() };
        if previo < MUDO_TRAS && callado >= MUDO_TRAS && antes.is_empty() { dice(&Dicho::Mudo); }
        // Vuelve el sonido después de avisar.
        if previo >= MUDO_TRAS && callado == 0 && antes.is_empty() { dice(&Dicho::Oye); }
        if let Some(t) = motor.oir(&a_f32(&v)).filter(|t| *t != antes) { if !dice(&Dicho::Va(t.clone())) { break; } antes = t; }
    }
    let resto = f.cerrar();
    if !resto.is_empty() { motor.oir(&a_f32(&resto)); }
    Ok(motor.terminar())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;
    /// Cuenta lo que oye.
    #[derive(Default)]
    struct Cuenta(usize);
    impl Motor for Cuenta {
        fn oir(&mut self, a: &[f32]) -> Option<String> { if a.iter().all(|x| *x == 0.0) { return None; } self.0 += a.len(); Some(self.0.to_string()) }
        fn terminar(&mut self) -> String { format!("{}.", self.0) }
    }
    /// Entrega sus trozos, pide parar y al cerrar suelta el último.
    struct Cinta(std::vec::IntoIter<Vec<i16>>, Rc<AtomicBool>);
    impl Fuente for Cinta {
        fn leer(&mut self) -> Result<Vec<i16>, String> { Ok(self.0.next().unwrap_or_else(|| { self.1.store(true, Relaxed); vec![] })) }
        fn cerrar(self: Box<Self>) -> Vec<i16> { vec![900; 5] }
    }
    fn correr(v: Vec<Vec<i16>>) -> (String, Vec<Dicho>) {
        let (fin, d) = (Rc::new(AtomicBool::new(false)), RefCell::new(vec![]));
        let t = oir(&mut Cuenta::default(), Box::new(Cinta(v.into_iter(), fin.clone())), &fin, &|x| { d.borrow_mut().push(x.clone()); true }).unwrap();
        (t, d.into_inner())
    }
    #[test]
    fn lo_ultimo_que_se_dijo_tambien_cuenta() {
        let (t, d) = correr(vec![vec![900; 10], vec![], vec![900; 10]]);
        assert_eq!(t, "25.");
        assert_eq!(d, [Dicho::Va("10".into()), Dicho::Va("20".into())]);
    }
    #[test]
    fn avisa_una_vez_si_no_llega_sonido() {
        let s = || vec![0; HZ as usize];
        let (_, d) = correr(vec![s(), s(), s(), s(), s(), vec![900; 10]]);
        assert_eq!(d, [Dicho::Mudo, Dicho::Oye, Dicho::Va("10".into())]);
    }
    #[test]
    fn no_se_queda_encendido() { let (t, _) = correr(vec![vec![900; TOPE], vec![900; 10]]); assert_eq!(t, format!("{}.", TOPE + 5)); }
    #[test]
    fn cada_aviso_va_en_una_linea() {
        let d = Dicho::Fin("dos\nlíneas «ñ»".into());
        let s = serde_json::to_string(&d).unwrap();
        assert!(!s.contains('\n'));
        assert_eq!(serde_json::from_str::<Dicho>(&s).unwrap(), d);
    }
}
