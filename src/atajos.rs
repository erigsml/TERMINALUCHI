//! Atajos de teclado. Se cambian desde Ajustes o en config.toml (`atajo.nueva_pestana = "ctrl+shift+t"`).
use winit::keyboard::{Key, ModifiersState, NamedKey};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hacia { Izquierda, Derecha, Arriba, Abajo }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Atajo {
    Paleta, Espacios, Abajo, Agrupar, PorCarpeta, NuevaPestana, NuevaSesion, CerrarPanel, Reabrir, Siguiente, Anterior, Dividir, Ampliar, DividirLado, DividirAbajo,
    /** Al panel que hay en esa dirección. */ Ir(Hacia), /** Corre el borde del panel. */ Borde(Hacia),
    Copiar, CopiarSalida, Pegar, Buscar, Limpiar, BloqueArriba, BloqueAbajo,
    Barra, Archivos, Historial, Uso, Ajustes, Mas, Menos, TamanoNormal, Completa, Baul, Memoria, Dictar,
}
use Atajo::*;
#[rustfmt::skip]
pub const TODOS: &[(Atajo, &str, &str, &str)] = &[
    (Paleta, "paleta", "Paleta de comandos", "ctrl+shift+p"),
    (NuevaPestana, "nueva_pestana", "Nueva pestaña", "ctrl+shift+t"),
    (NuevaSesion, "nueva_sesion", "Nueva sesión de Claude Code", "ctrl+shift+n"),
    (CerrarPanel, "cerrar_panel", "Cerrar panel o pestaña", "ctrl+shift+w"),
    (Reabrir, "reabrir_pestana", "Reabrir la pestaña cerrada", "ctrl+shift+z"),
    (Siguiente, "pestana_siguiente", "Pestaña siguiente", "ctrl+tab"),
    (Anterior, "pestana_anterior", "Pestaña anterior", "ctrl+shift+tab"),
    (Espacios, "espacios", "Abrir un proyecto", "ctrl+shift+l"),
    (Abajo, "terminales_abajo", "Panel de terminales abajo", "ctrl+ñ"),
    (Agrupar, "agrupar", "Crear grupo con esta pestaña", "ctrl+shift+g"),
    (PorCarpeta, "agrupar_por_proyecto", "Agrupar pestañas por proyecto", "ctrl+alt+g"),
    (Dividir, "dividir", "Sumar una terminal al mosaico", "ctrl+shift+enter"),
    (Ampliar, "ampliar", "Ampliar el panel, o volver al mosaico", "ctrl+shift+x"),
    (DividirLado, "dividir_derecha", "Dividir a la derecha", "ctrl+shift+d"),
    (DividirAbajo, "dividir_abajo", "Dividir abajo", "ctrl+shift+e"),
    (Ir(Hacia::Izquierda), "panel_izquierda", "Ir al panel de la izquierda", "alt+left"),
    (Ir(Hacia::Derecha), "panel_derecha", "Ir al panel de la derecha", "alt+right"),
    (Ir(Hacia::Arriba), "panel_arriba", "Ir al panel de arriba", "alt+up"),
    (Ir(Hacia::Abajo), "panel_abajo", "Ir al panel de abajo", "alt+down"),
    (Borde(Hacia::Izquierda), "borde_izquierda", "Mover el borde a la izquierda", "alt+shift+left"),
    (Borde(Hacia::Derecha), "borde_derecha", "Mover el borde a la derecha", "alt+shift+right"),
    (Borde(Hacia::Arriba), "borde_arriba", "Mover el borde hacia arriba", "alt+shift+up"),
    (Borde(Hacia::Abajo), "borde_abajo", "Mover el borde hacia abajo", "alt+shift+down"),
    (Copiar, "copiar", "Copiar selección o bloque", "ctrl+shift+c"),
    (CopiarSalida, "copiar_salida", "Copiar salida del bloque", "ctrl+alt+shift+c"),
    (Pegar, "pegar", "Pegar", "ctrl+shift+v"),
    (Buscar, "buscar", "Buscar en la terminal", "ctrl+shift+f"),
    (Limpiar, "limpiar", "Limpiar la terminal", "ctrl+shift+k"),
    (BloqueArriba, "bloque_anterior", "Ir al bloque anterior", "ctrl+shift+up"),
    (BloqueAbajo, "bloque_siguiente", "Ir al bloque siguiente", "ctrl+shift+down"),
    (Barra, "barra", "Mostrar u ocultar la barra", "ctrl+shift+b"),
    (Archivos, "archivos", "Carpetas o agentes", "ctrl+shift+o"),
    (Historial, "historial", "Historial de sesiones", "ctrl+shift+h"),
    (Uso, "estadisticas", "Estadísticas de uso", "ctrl+shift+u"),
    (Memoria, "memoria", "Memoria de los agentes", "ctrl+shift+m"),
    (Dictar, "dictar", "Dictar con el micrófono", "ctrl+shift+s"),
    (Baul, "baul", "Baúl de claves", "ctrl+shift+a"),
    (Ajustes, "ajustes", "Ajustes", "ctrl+,"),
    (Mas, "texto_mas", "Agrandar todo", "ctrl++"),
    (Menos, "texto_menos", "Achicar todo", "ctrl+-"),
    (TamanoNormal, "texto_normal", "Zoom normal", "ctrl+0"),
    (Completa, "pantalla_completa", "Pantalla completa", "f11"),
];

#[derive(Clone, PartialEq)]
pub struct Atajos(pub Vec<String>);
impl Default for Atajos { fn default() -> Self { Atajos(TODOS.iter().map(|a| a.3.to_string()).collect()) } }
impl Atajos {
    /// `false` si ese atajo no existe.
    pub fn poner(&mut self, clave: &str, combo: &str) -> bool { let i = TODOS.iter().position(|a| a.1 == clave); if let Some(i) = i { self.0[i] = combo.to_lowercase(); } i.is_some() }
    pub fn de(&self, combo: &str) -> Option<Atajo> { if combo.is_empty() { return None; }
        // Si dos se repiten, manda el que se cambió a mano: uno nuevo de fábrica no le quita su tecla.
        let suyos = || self.0.iter().zip(TODOS).filter(|(c, _)| *c == combo);
        suyos().find(|(c, a)| *c != a.3).or_else(|| suyos().next()).map(|(_, a)| a.0)
    }
    pub fn bonito(&self, a: Atajo) -> String { TODOS.iter().position(|x| x.0 == a).map(|i| bonito(&self.0[i])).unwrap_or_default() }
}

/// Convierte una pulsación en texto: "ctrl+shift+t". Vacío si es solo un modificador.
pub fn combo(k: &Key, base: &Key, m: ModifiersState) -> String {
    let n = match (base, k) {
        (_, Key::Named(n)) => match n {
            NamedKey::Tab => "tab".into(), NamedKey::Enter => "enter".into(), NamedKey::Space => "space".into(), NamedKey::Escape => "esc".into(), NamedKey::Backspace => "backspace".into(),
            NamedKey::ArrowUp => "up".into(), NamedKey::ArrowDown => "down".into(), NamedKey::ArrowLeft => "left".into(), NamedKey::ArrowRight => "right".into(),
            NamedKey::Home => "home".into(), NamedKey::End => "end".into(), NamedKey::PageUp => "pageup".into(), NamedKey::PageDown => "pagedown".into(), NamedKey::Delete => "delete".into(), NamedKey::Insert => "insert".into(),
            o => { let s = format!("{o:?}").to_lowercase(); if s.starts_with('f') && s[1..].parse::<u8>().is_ok() { s } else { return String::new() } }
        },
        (Key::Character(c), _) | (_, Key::Character(c)) => c.to_lowercase(),
        _ => return String::new(),
    };
    let mut s = String::new();
    if m.control_key() { s += "ctrl+"; }
    if m.alt_key() { s += "alt+"; }
    if m.shift_key() { s += "shift+"; }
    if m.super_key() { s += "super+"; }
    s + &n
}
pub fn bonito(c: &str) -> String {
    if c.is_empty() { return "—".into(); }
    // El último «+» puede ser la propia tecla: "ctrl++".
    let (mods, tecla) = match c.strip_suffix("++") { Some(m) => (m, "+"), None => c.rsplit_once('+').unwrap_or(("", c)) };
    let mut v: Vec<String> = mods.split('+').filter(|m| !m.is_empty()).map(|m| match m { "ctrl" => "Ctrl", "shift" => "Mayús", "alt" => "Alt", _ => "Meta" }.to_string()).collect();
    v.push(match tecla { "up" => "↑".into(), "down" => "↓".into(), "left" => "←".into(), "right" => "→".into(), "space" => "Espacio".into(), "pageup" => "RePág".into(), "pagedown" => "AvPág".into(), t => { let mut c = t.chars(); c.next().map(|x| x.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() } });
    v.join("+")
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn sin_repetidos_y_manda_lo_elegido() {
        let mut a = Atajos::default();
        for (i, c) in a.0.iter().enumerate() { assert!(!a.0[..i].contains(c), "{c}"); }
        assert_eq!(a.de("alt+left"), Some(Ir(Hacia::Izquierda)));
        assert!(a.poner("limpiar", "alt+left"));
        assert_eq!(a.de("alt+left"), Some(Limpiar));
    }
}
