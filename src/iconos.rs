//! Iconos vectoriales. Los de marcas vienen de simple-icons (CC0); los demás son trazos propios.
use crate::lienzo::Lienzo;
use std::collections::HashMap;
use zeno::{Cap, Join, Mask, Stroke, Transform};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Icono {
    Claude, Antigravity, Copilot, Codex, Gemini, Grok, Cursor, OpenCode, Ollama, OpenRouter, Telegram,
    Mas, Cerrar, Minimizar, Maximizar, Barra, Buscar, Carpeta, Archivo, Chat, Pulso, Medidor,
    Historial, Globo, Derecha, Izquierda, Abajo, Copiar, Nuevo, Terminal, Volver, Ajustes, Restablecer, Persona, Codigo, Rama, Campana, Enchufe, Mundo, Visto, Lapiz, LadoALado, UnoSobreOtro, Ampliar,
    Contraste, Teclado, Info, Encender, Subir, Node, Cambios, PowerShell, GitBash, Linux, Candado, Abierto, Llave, Escudo, EscudoMitad, Cerradura, Ojo, OjoTapado, Ramas, EscudoNo, EscudoSi, Rejilla, Grafo,
    CarpetaNueva, PlegarTodo, Puntos, Micro,
}
use Icono::*;

fn trazo(i: Icono) -> (&'static str, bool) {
    // (camino en una rejilla de 24×24, ¿relleno?)
    match i {
        Claude => (include_str!("../assets/icons/claude.path"), true),
        Copilot => (include_str!("../assets/icons/githubcopilot.path"), true),
        Codex => (include_str!("../assets/icons/openai.path"), true),
        Gemini => (include_str!("../assets/icons/googlegemini.path"), true),
        Cursor => (include_str!("../assets/icons/cursor.path"), true),
        OpenCode => (include_str!("../assets/icons/opencode.path"), true),
        Ollama => (include_str!("../assets/icons/ollama.path"), true),
        OpenRouter => (include_str!("../assets/icons/openrouter.path"), true),
        Telegram => (include_str!("../assets/icons/telegram.path"), true),
        Antigravity => ("M3 21C7 20 8.5 4 12 4C15.5 4 17 20 21 21C17 21.5 15.5 14 12 14C8.5 14 7 21.5 3 21Z", true),
        Grok => ("M12 4A8 8 0 1 0 20 12M20.5 3.5L8 16", false),
        Mas => ("M12 5V19M5 12H19", false),
        Cerrar => ("M6 6L18 18M18 6L6 18", false),
        Minimizar => ("M6 12H18", false),
        Maximizar => ("M6.5 6.5H17.5V17.5H6.5Z", false),
        Barra => ("M5 4H19A2 2 0 0 1 21 6V18A2 2 0 0 1 19 20H5A2 2 0 0 1 3 18V6A2 2 0 0 1 5 4ZM9 4V20", false),
        Buscar => ("M11 4A7 7 0 1 0 11 18A7 7 0 1 0 11 4ZM16 16L21 21", false),
        Carpeta => ("M3 7A2 2 0 0 1 5 5H9L11.5 7.5H19A2 2 0 0 1 21 9.5V17A2 2 0 0 1 19 19H5A2 2 0 0 1 3 17Z", false),
        CarpetaNueva => ("M20 12V9.5A2 2 0 0 0 18 7.5H11.5L9 5H5A2 2 0 0 0 3 7V17A2 2 0 0 0 5 19H12M18 14.5V21.5M14.5 18H21.5", false),
        PlegarTodo => ("M7 10.5L12 5.5L17 10.5M7 18.5L12 13.5L17 18.5", false),
        Puntos => ("M5 10.2A1.8 1.8 0 1 1 5 13.8A1.8 1.8 0 1 1 5 10.2ZM12 10.2A1.8 1.8 0 1 1 12 13.8A1.8 1.8 0 1 1 12 10.2ZM19 10.2A1.8 1.8 0 1 1 19 13.8A1.8 1.8 0 1 1 19 10.2Z", true),
        Micro => ("M12 3A3 3 0 0 1 15 6V11.5A3 3 0 0 1 9 11.5V6A3 3 0 0 1 12 3ZM5.5 11A6.5 6.5 0 0 0 18.5 11M12 17.5V21M8.5 21H15.5", false),
        Archivo => ("M6 3H14L19 8V21H6ZM14 3V8H19", false),
        Chat => ("M5 4H19A2 2 0 0 1 21 6V15A2 2 0 0 1 19 17H11L6 21V17H5A2 2 0 0 1 3 15V6A2 2 0 0 1 5 4Z", false),
        Globo => ("M5 4H19A2 2 0 0 1 21 6V15A2 2 0 0 1 19 17H11L6 21V17H5A2 2 0 0 1 3 15V6A2 2 0 0 1 5 4Z", true),
        Medidor => ("M4.6 17.5A9 9 0 1 1 19.4 17.5M12 13L16 8.5M12 13V13.1", false),
        Pulso => ("M3 12H7L10 4L14 20L17 12H21", false),
        Historial => ("M12 4A8 8 0 1 1 4.6 9M4 4V9H9M12 8V12.5L15 14.5", false),
        Derecha => ("M9 6L15 12L9 18", false),
        Izquierda => ("M15 6L9 12L15 18", false),
        Abajo => ("M6 9L12 15L18 9", false),
        Copiar => ("M9 9H20V20H9ZM5 15H4V4H15V5", false),
        Nuevo => ("M12 4H6A2 2 0 0 0 4 6V18A2 2 0 0 0 6 20H18A2 2 0 0 0 20 18V12M18.5 3.5L20.5 5.5L12 14H10V12Z", false),
        Terminal => ("M5 7L10 12L5 17M12 18H19", false),
        Ajustes => ("M4 7H12M17 7H20M4 17H7M12 17H20M14.5 4.5A2.5 2.5 0 1 1 14.5 9.5A2.5 2.5 0 1 1 14.5 4.5ZM9.5 14.5A2.5 2.5 0 1 1 9.5 19.5A2.5 2.5 0 1 1 9.5 14.5Z", false),
        Persona => ("M12 4A3.7 3.7 0 1 1 12 11.4A3.7 3.7 0 1 1 12 4ZM4.5 20C4.5 16.5 7.5 14.6 12 14.6C16.5 14.6 19.5 16.5 19.5 20", false),
        Codigo => ("M8 7L3 12L8 17M16 7L21 12L16 17", false),
        Ampliar => ("M14 4H20V10M20 4L13.5 10.5M10 20H4V14M4 20L10.5 13.5", false),
        LadoALado => ("M4 5H20V19H4ZM12 5V19", false),
        UnoSobreOtro => ("M4 5H20V19H4ZM4 12H20", false),
        Contraste => ("M12 3A9 9 0 1 1 12 21A9 9 0 1 1 12 3ZM12 3V21M12 8H19.5M12 12H21M12 16H19.5", false),
        Teclado => ("M5 6H19A2 2 0 0 1 21 8V16A2 2 0 0 1 19 18H5A2 2 0 0 1 3 16V8A2 2 0 0 1 5 6ZM7 10H7.5M11.5 10H12M16 10H16.5M8 14H16", false),
        Info => ("M12 3A9 9 0 1 1 12 21A9 9 0 1 1 12 3ZM12 11V16.5M12 7.5V8", false),
        Subir => ("M12 19V5M6 11L12 5L18 11", false),
        Node => ("M12 2.5L20.5 7.3V16.7L12 21.5L3.5 16.7V7.3ZM9 15.5V8.8L15 15.2V8.5", false),
        Cambios => ("M12 4V14M7 9H17M7 19H17", false),
        PowerShell => ("M7 4H22L17 20H2ZM8.5 8L12 12L6.5 16M12 16H15", false),
        GitBash => ("M12 2.5L21.5 12L12 21.5L2.5 12ZM12 8V16M12 10L15 13", false),
        Linux => ("M12 2.5L20.5 7.3V16.7L12 21.5L3.5 16.7V7.3ZM3.5 7.3L12 12L20.5 7.3M12 12V21.5", false),
        Candado => ("M7 10.5H17A2 2 0 0 1 19 12.5V18.5A2 2 0 0 1 17 20.5H7A2 2 0 0 1 5 18.5V12.5A2 2 0 0 1 7 10.5ZM8 10.5V7.5A4 4 0 0 1 16 7.5V10.5M12 14.5V16.5", false),
        Abierto => ("M7 10.5H17A2 2 0 0 1 19 12.5V18.5A2 2 0 0 1 17 20.5H7A2 2 0 0 1 5 18.5V12.5A2 2 0 0 1 7 10.5ZM8 10.5V7A4 4 0 0 1 15.5 5M12 14.5V16.5", false),
        Escudo => ("M12 1.2Q12.5 1.2 13 1.4L19.8 3.8Q21 4.2 21 5.5V11.5C21 17 17.3 20.8 12 22.8C6.7 20.8 3 17 3 11.5V5.5Q3 4.2 4.2 3.8L11 1.4Q11.5 1.2 12 1.2Z", true),
        EscudoMitad => ("M12 1.2Q12.5 1.2 13 1.4L19.8 3.8Q21 4.2 21 5.5V11.5C21 17 17.3 20.8 12 22.8Z", true),
        Cerradura => ("M12 6.6A2.7 2.7 0 0 1 13.4 11.6L14.3 15.6Q14.4 16.4 13.6 16.4H10.4Q9.6 16.4 9.7 15.6L10.6 11.6A2.7 2.7 0 0 1 12 6.6Z", true),
        Llave => ("M8 11.5A4.5 4.5 0 1 1 8 20.5A4.5 4.5 0 1 1 8 11.5ZM11.2 12.8L20 4M16 8L19 11", false),
        Ojo => ("M2.5 12C6 6.5 9 5.5 12 5.5C15 5.5 18 6.5 21.5 12C18 17.5 15 18.5 12 18.5C9 18.5 6 17.5 2.5 12ZM12 9A3 3 0 1 1 12 15A3 3 0 1 1 12 9Z", false),
        OjoTapado => ("M2.5 12C6 6.5 9 5.5 12 5.5C15 5.5 18 6.5 21.5 12C18 17.5 15 18.5 12 18.5C9 18.5 6 17.5 2.5 12ZM5 19L19 5", false),
        Ramas => ("M3.5 12H7C12 12 10 5 15 5H20.5M7 12H20.5M7 12C12 12 10 19 15 19H20.5", false),
        EscudoNo => ("M8 4.4L12 3L19 5.5V11.5C19 13.2 18.6 14.7 17.8 16M15.3 18.8C14.3 19.7 13.2 20.4 12 21C7.6 19 5 16 5 11.5V6.5M3.5 3.5L20.5 20.5", false),
        EscudoSi => ("M12 3L19 5.5V11.5C19 16 16.4 19 12 21C7.6 19 5 16 5 11.5V5.5ZM8.8 12L11.2 14.4L15.4 9.8", false),
        Rejilla => ("M4.5 4.5H10V10H4.5ZM14 4.5H19.5V10H14ZM4.5 14H10V19.5H4.5ZM14 14H19.5V19.5H14Z", false),
        Grafo => ("M12 9.2A2.8 2.8 0 1 1 12 14.8A2.8 2.8 0 1 1 12 9.2ZM5 3.5A2 2 0 1 1 5 7.5A2 2 0 1 1 5 3.5ZM19 4.5A2 2 0 1 1 19 8.5A2 2 0 1 1 19 4.5ZM17 16.5A2 2 0 1 1 17 20.5A2 2 0 1 1 17 16.5ZM6.6 6.8L10 10M17.2 7.6L14.5 10.4M13.8 14.2L15.8 16.9", false),
        Encender => ("M12 3V11M7.5 6A8 8 0 1 0 16.5 6", false),
        Visto => ("M5 12.5L10 17.5L19 7", false),
        Lapiz => ("M4 20L5 15.5L16 4.5L19.5 8L8.5 19ZM14 6.5L17.5 10", false),
        Enchufe => ("M9 3V8M15 3V8M6 8H18V11A6 6 0 0 1 6 11ZM12 17V21", false),
        Mundo => ("M12 3A9 9 0 1 0 12 21A9 9 0 1 0 12 3ZM3 12H21M12 3C7.5 8 7.5 16 12 21M12 3C16.5 8 16.5 16 12 21", false),
        Campana => ("M6 10A6 6 0 0 1 18 10C18 15 20 16.5 20 16.5H4C4 16.5 6 15 6 10ZM10 20A2.2 2.2 0 0 0 14 20", false),
        Rama => ("M7 8.5V15.5M7 8.5A2.3 2.3 0 1 0 7 3.9A2.3 2.3 0 1 0 7 8.5ZM7 20.1A2.3 2.3 0 1 0 7 15.5A2.3 2.3 0 1 0 7 20.1ZM17 8.5A2.3 2.3 0 1 0 17 3.9A2.3 2.3 0 1 0 17 8.5ZM17 8.5C17 13 8 11 7 15.5", false),
        Restablecer => ("M5 9H14A5 5 0 0 1 14 19H9M5 9L9 5M5 9L9 13", false),
        Volver => ("M19 12H5M11 6L5 12L11 18", false),
    }
}

#[derive(Default)]
pub struct Iconos(HashMap<(Icono, u16), (Vec<u8>, i32)>);
impl Iconos {
    /// Dibuja el icono centrado en (cx, cy) con el lado indicado.
    pub fn dibujar(&mut self, l: &mut Lienzo, i: Icono, cx: f32, cy: f32, lado: f32, color: u32) {
        let (m, n) = self.0.entry((i, (lado * 4.0) as u16)).or_insert_with(|| {
            let n = lado.ceil() as u32 + 2;
            let (d, relleno) = trazo(i);
            let e = lado / 24.0;
            let t = Transform::scale(e, e).then_translate(1.0, 1.0);
            let mut s = Stroke::new((1.35 / e).max(1.3));
            s.cap(Cap::Round).join(Join::Round);
            let mut b = vec![0u8; (n * n) as usize];
            let mut k = Mask::new(d.trim());
            k.size(n, n).transform(Some(t));
            if !relleno { k.style(s); }
            k.render_into(&mut b, None);
            (b, n as i32)
        });
        let n = *n;
        l.mascara((cx - n as f32 / 2.0).round() as i32, (cy - n as f32 / 2.0).round() as i32, n, n, m, color);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn marcas_completas() {
        // Si el trazo no se entiende, el dibujo se corta sin avisar: se nota en que casi no hay tinta.
        for i in [Claude, Antigravity, Copilot, Codex, Gemini, Cursor, OpenCode, Ollama, OpenRouter, Telegram] {
            let (n, mut b) = (48u32, vec![0u8; 48 * 48]);
            let mut k = Mask::new(trazo(i).0.trim());
            k.size(n, n).transform(Some(Transform::scale(2.0, 2.0)));
            k.render_into(&mut b, None);
            let lleno = |f: &dyn Fn(usize) -> bool| b.iter().enumerate().filter(|(q, v)| **v > 128 && f(*q)).count();
            assert!(lleno(&|_| true) > 330, "{i:?}: {}", lleno(&|_| true));
            assert!(lleno(&|q| q % 48 < 24) > 100 && lleno(&|q| q % 48 >= 24) > 100, "{i:?} salió a medias");
        }
    }
}
