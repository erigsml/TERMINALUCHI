//! Traducción de teclas a las secuencias que esperan los programas (clásicas y protocolo de Kitty).
use alacritty_terminal::term::TermMode;
use winit::keyboard::{Key, ModifiersState, NamedKey};

pub fn codificar(tecla: &Key, base: &Key, texto: Option<&str>, m: ModifiersState, modo: TermMode, agente: bool) -> Option<Vec<u8>> {
    let (sh, al, ct) = (m.shift_key(), m.alt_key(), m.control_key());
    let n = 1 + sh as u8 + 2 * al as u8 + 4 * ct as u8;
    let kitty = modo.contains(TermMode::DISAMBIGUATE_ESC_CODES) || modo.contains(TermMode::REPORT_ALL_KEYS_AS_ESC);
    let todo = modo.contains(TermMode::REPORT_ALL_KEYS_AS_ESC);
    let u = |c: u32| if n > 1 { format!("\x1b[{c};{n}u") } else { format!("\x1b[{c}u") }.into_bytes();
    let letra = |c: char| if n > 1 { format!("\x1b[1;{n}{c}") } else if modo.contains(TermMode::APP_CURSOR) { format!("\x1bO{c}") } else { format!("\x1b[{c}") }.into_bytes();
    let tilde = |c: u8| if n > 1 { format!("\x1b[{c};{n}~") } else { format!("\x1b[{c}~") }.into_bytes();
    let alt = |b: &[u8]| { let mut v = if al { vec![0x1b] } else { vec![] }; v.extend_from_slice(b); v };
    if let Key::Named(k) = tecla {
        use NamedKey::*;
        return Some(match k {
            Enter if todo || kitty && n > 1 => u(13),
            // Mayús+Enter: salto de línea dentro de un agente.
            Enter if agente && sh => b"\x1b\r".to_vec(),
            Enter => alt(b"\r"),
            Tab if todo || kitty && n > 1 && !(sh && !al && !ct) => u(9),
            Tab if sh => b"\x1b[Z".to_vec(),
            Tab => alt(b"\t"),
            Backspace if todo || kitty && n > 1 => u(127),
            Backspace => alt(if ct { b"\x08" } else { b"\x7f" }),
            Escape if kitty => u(27),
            Escape => alt(b"\x1b"),
            Space if todo || kitty && (al || ct) => u(32),
            Space if ct => alt(b"\0"),
            Space => alt(b" "),
            ArrowUp => letra('A'), ArrowDown => letra('B'), ArrowRight => letra('C'), ArrowLeft => letra('D'),
            Home => letra('H'), End => letra('F'),
            Insert => tilde(2), Delete => tilde(3), PageUp => tilde(5), PageDown => tilde(6),
            F1 | F2 | F3 | F4 => {
                let c = match k { F1 => 'P', F2 => 'Q', F3 => 'R', _ => 'S' };
                if n > 1 { format!("\x1b[1;{n}{c}") } else { format!("\x1bO{c}") }.into_bytes()
            }
            F5 => tilde(15), F6 => tilde(17), F7 => tilde(18), F8 => tilde(19), F9 => tilde(20), F10 => tilde(21), F11 => tilde(23), F12 => tilde(24),
            _ => return None,
        });
    }
    let c0 = match base { Key::Character(s) => s.chars().next(), _ => None };
    if ct || (kitty && al) || (todo && c0.is_some()) {
        let c = c0.or_else(|| match tecla { Key::Character(s) => s.chars().next(), _ => None })?;
        if kitty { return Some(u(c.to_lowercase().next().unwrap_or(c) as u32)); }
        // Ctrl+símbolo usa el carácter ya combinado con Mayús (por ejemplo Ctrl+_).
        let c = match tecla { Key::Character(s) => s.chars().next().unwrap_or(c), _ => c };
        let b = match c.to_ascii_lowercase() {
            c @ 'a'..='z' => c as u8 & 0x1f,
            '@' | '2' => 0, '[' | '3' => 0x1b, '\\' | '4' => 0x1c, ']' | '5' => 0x1d, '^' | '6' => 0x1e, '_' | '/' | '-' | '7' => 0x1f, '8' => 0x7f,
            _ => return None,
        };
        return Some(alt(&[b]));
    }
    let t = texto.or(match tecla { Key::Character(s) => Some(s.as_str()), _ => None })?;
    if t.is_empty() { return None; }
    Some(alt(t.as_bytes()))
}
