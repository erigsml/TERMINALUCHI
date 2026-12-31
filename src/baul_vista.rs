//! Cómo se ve el Baúl: la puerta (clave maestra) y, adentro, categorías, lista y detalle.
use super::*;
use crate::fuentes::{UI, UI_B};

/// Texto centrado en `cx`.
fn centro(l: &mut Lienzo, g: &mut Grafico, s: &str, cx: i32, base: i32, tam: f32, c: u32, negrita: bool) {
    let cara = if negrita { UI_B } else { UI };
    let w = g.fuentes.ancho(cara, tam * g.s, s);
    g.fuentes.texto(l, cara, tam * g.s, s, cx as f32 - w / 2.0, base as f32, c);
}
/// Línea de base para que un texto quede centrado en `cy`.
fn medio(g: &Grafico, cy: i32, tam: f32) -> f32 { cy as f32 + tam * 0.355 * g.s }

/// El sello del Baúl: un escudo de dos tonos, con la cerradura o, si está abierto, un visto.
fn emblema(l: &mut Lienzo, g: &mut Grafico, cx: i32, cy: i32, lado: i32, abierto: bool, c: u32) {
    let (x, y, k) = (cx as f32, cy as f32, lado as f32 / g.s);
    g.icono(l, Icono::Escudo, x, y, k, c);
    g.icono(l, Icono::EscudoMitad, x, y, k, mezclar(c, 0, 44));
    let (i, k) = if abierto { (Icono::Visto, k * 0.56) } else { (Icono::Cerradura, k) };
    g.icono(l, i, x, y, k, contraste(c));
}
/// Los iconos casi blancos no se verían en un tema claro.
fn tinte(t: &crate::tema::Tema, c: u32) -> u32 { if contraste(t.fondo) == contraste(c) && contraste(t.fondo) == contraste(0xffffff) { t.texto } else { c } }
/// Marcas que ya traemos dibujadas: sus sitios y cómo empieza su variable. No se pide ningún logo por internet: contaría qué cuentas tienes.
const MARCAS: &[(Icono, &[&str], &str)] = &[
    (Icono::Claude, &["claude.ai", "claude.com", "anthropic.com"], "ANTHROPIC_"),
    (Icono::Codex, &["openai.com", "chatgpt.com"], "OPENAI_"),
    (Icono::Gemini, &["gemini.google.com"], "GEMINI_"),
    (Icono::Grok, &["x.ai", "grok.com"], "XAI_"),
    (Icono::Cursor, &["cursor.com"], "CURSOR_"),
];
fn marca(tipo: Tipo, lugar: &str) -> Option<Icono> {
    let sitio = lugar.split_once("://").map_or(lugar, |x| x.1).split(['/', ':']).next().unwrap_or_default().to_lowercase();
    MARCAS.iter().find(|(_, d, v)| match tipo {
        Tipo::Llave => lugar.starts_with(v),
        Tipo::Cuenta => d.iter().any(|d| sitio.strip_suffix(d).is_some_and(|r| r.is_empty() || r.ends_with('.'))),
    }).map(|m| m.0)
}
/// Icono de una ficha, suelto: el logo si lo conocemos; si no, un mundo o una llave.
fn retrato(l: &mut Lienzo, g: &mut Grafico, cx: i32, cy: i32, lado: f32, f: &Ficha) {
    let t = g.t;
    let (i, c) = match marca(f.tipo, &f.lugar) {
        Some(i) => (i, tinte(&t, AGENTES.iter().find(|a| a.icono == i).map_or(t.texto, |a| a.color))),
        None => (if f.tipo == Tipo::Llave { Icono::Llave } else { Icono::Mundo }, t.tenue),
    };
    g.icono(l, i, cx as f32, cy as f32, lado, c);
}
/// Icono de un agente, suelto.
fn suelto(l: &mut Lienzo, g: &mut Grafico, cx: i32, cy: i32, a: u8) {
    let (t, a) = (g.t, &AGENTES[a as usize]);
    g.icono(l, a.icono, cx as f32, cy as f32, 20.0, tinte(&t, a.color));
}
/// Icono de un agente en su redondel. El agente llega entero: con el número y si está instalado por separado,
/// LLVM agota la memoria al compilar para Windows.
fn chapa(l: &mut Lienzo, g: &mut Grafico, cx: i32, cy: i32, d: i32, &(a, u): &(u8, Union), borde: u32) {
    let (t, a, viva) = (g.t, &AGENTES[a as usize], u != Union::Falta);
    let r = d as f32 / 2.0;
    let color = tinte(&t, a.color);
    l.circulo(cx as f32, cy as f32, r + 2.0 * g.s, borde);
    l.circulo(cx as f32, cy as f32, r, mezclar(t.fondo, color, if viva { 58 } else { 26 }));
    g.icono(l, a.icono, cx as f32, cy as f32, d as f32 * 0.52 / g.s, if viva { color } else { mezclar(t.fondo, color, 120) });
}
#[derive(Clone, Copy, PartialEq)]
enum Tono { Normal, Fuerte, Peligro, Suave }
/// Botón con texto; devuelve su ancho. `der`: `x` es el borde derecho.
fn boton(l: &mut Lienzo, g: &mut Grafico, x: i32, y: i32, h: i32, der: bool, s: &str, i: Option<Icono>, tono: Tono, a: Toca) -> i32 {
    let t = g.t;
    let w = g.ancho(s, 12.5) as i32 + g.p(24.0) + if i.is_some() { g.p(18.0) } else { 0 };
    let x = if der { x - w } else { x };
    boton_en(l, g, (x, y, w, h), s, i, tono, a);
    let _ = t;
    w
}
fn boton_en(l: &mut Lienzo, g: &mut Grafico, r: Rect, s: &str, i: Option<Icono>, tono: Tono, a: Toca) {
    let t = g.t;
    let en = g.zona(r, Accion::Baul(a));
    let lleno = |c: u32| (mezclar(c, 0xffffff, if en { 40 } else { 0 }), contraste(c));
    let (f, c) = match tono {
        Tono::Fuerte => lleno(t.acento),
        Tono::Peligro => lleno(t.rojo),
        Tono::Normal => (mezclar(t.fondo, t.texto, if en { 52 } else { 36 }), t.texto),
        Tono::Suave => (if en { t.activo } else { mezclar(t.fondo, t.texto, 18) }, if en { t.texto } else { t.tenue }),
    };
    l.redondo(r.0, r.1, r.2, r.3, 8.0 * g.s, f, 255);
    let k = if i.is_some() { g.p(18.0) } else { 0 };
    let w = g.ancho(s, 12.5) as i32 + k;
    let (x, cy) = (r.0 + (r.2 - w) / 2, r.1 + r.3 / 2);
    if let Some(i) = i { g.icono(l, i, (x + g.p(6.0)) as f32, cy as f32, 13.0, c); }
    let b = medio(g, cy, 12.5);
    g.txt(l, s, (x + k) as f32, b, 12.5, c);
}
/// Cuadro donde se escribe.
fn campo(l: &mut Lienzo, g: &mut Grafico, r: Rect, v: &Secreto, pista: &str, oculto: bool, ojo: bool, foco: bool, i: usize, icono: Option<Icono>) {
    let t = g.t;
    g.zona(r, Accion::Baul(Toca::Campo(i)));
    if foco { l.redondo(r.0 - g.p(3.0), r.1 - g.p(3.0), r.2 + g.p(6.0), r.3 + g.p(6.0), 11.0 * g.s, t.acento, 36); }
    l.redondo(r.0, r.1, r.2, r.3, 8.0 * g.s, t.fondo, 255);
    l.borde(r.0, r.1, r.2, r.3, 8.0 * g.s, if foco { t.acento } else { t.activo }, 255);
    let cy = r.1 + r.3 / 2;
    let mut max = r.2 - g.p(24.0);
    let mut x = r.0 + g.p(12.0);
    if let Some(i) = icono { g.icono(l, i, (x + g.p(6.0)) as f32, cy as f32, 13.0, t.apagado); x += g.p(20.0); max -= g.p(20.0); }
    if oculto {
        let k = g.p(26.0);
        max -= k;
        g.boton(l, if ojo { Icono::OjoTapado } else { Icono::Ojo }, (r.0 + r.2 - k - g.p(5.0), cy - k / 2, k, k), 15.0, false, Accion::Baul(Toca::Ojo));
    }
    let (tx, by, max) = (x as f32, medio(g, cy, 13.0), max as f32);
    // Se enseña el final, que es donde se escribe.
    let ver: Secreto = if oculto && !ojo { Zeroizing::new("•".repeat(v.chars().count().min(64))) } else { v.clone() };
    let mut corte = ver.char_indices().rev().take(200).last().map_or(0, |c| c.0);
    while g.ancho(&ver[corte..], 13.0) > max { corte += ver[corte..].chars().next().map_or(1, char::len_utf8); }
    if v.is_empty() { g.txt_max(l, pista, tx + if foco { 5.0 * g.s } else { 0.0 }, by, 13.0, max, t.apagado); } else { g.txt(l, &ver[corte..], tx, by, 13.0, t.texto); }
    if foco { let a = g.ancho(&ver[corte..], 13.0); l.rect((tx + a + 1.0) as i32, cy - g.p(8.0), g.p(1.0).max(1), g.p(16.0), t.acento); }
}
/// Qué tan difícil es de adivinar, de 0 a 4. Pesa el largo; repetir la misma letra no cuenta.
pub(super) fn fuerza(s: &str) -> usize {
    let n = s.chars().count();
    let u = s.chars().collect::<std::collections::HashSet<_>>().len();
    match n.min(u * 2) { 0 => 0, 1..=9 => 1, 10..=13 => 2, 14..=17 => 3, _ => 4 }
}
/// Lo que cuenta un renglón del registro.
fn frase(que: &str, t: &crate::tema::Tema) -> (&'static str, u32) {
    match que {
        "permitido una vez" => ("Lo permitiste una vez", t.verde),
        "permitido 15 min" => ("Lo permitiste 15 minutos", t.verde),
        "permiso vigente" => ("Dentro de los 15 minutos", t.verde),
        "dictado pulido" => ("Para pulir un dictado", t.verde),
        "negado" => ("Dijiste que no", t.rojo),
        "navegador aprobado" => ("Aprobaste el navegador", t.ambar),
        _ => ("No se entregó", t.ambar),
    }
}
fn de_agente(quien: &str) -> Option<u8> { AGENTES.iter().position(|a| quien.starts_with(a.nombre)).map(|i| i as u8) }

impl App {
    pub fn pintar_baul(&mut self, l: &mut Lienzo, g: &mut Grafico) {
        if !self.baul.visible { return; }
        l.rect_a(0, 0, l.w, l.h, 0, 150);
        g.zona((0, 0, l.w, l.h), Accion::Nada);
        if matches!(self.baul.hoja, Hoja::Entrar | Hoja::Crear | Hoja::Cambiar) { self.pintar_puerta(l, g) } else { self.pintar_adentro(l, g) }
    }

    fn pintar_puerta(&mut self, l: &mut Lienzo, g: &mut Grafico) {
        let (t, b) = (g.t, &self.baul);
        let rot = b.rotulos();
        let (tit, sub): (&str, &[&str]) = match b.hoja {
            Hoja::Crear => ("Crea tu Baúl", &["Tus cuentas y API keys, cifradas en este equipo.", "Si olvidas esta clave, nadie puede recuperarlas."]),
            Hoja::Cambiar => ("Cambiar la clave maestra", &["Lo guardado se vuelve a cifrar con la nueva."]),
            _ => ("Tu Baúl está cerrado", &["Escribe tu clave maestra para abrirlo."]),
        };
        let nueva = match b.hoja { Hoja::Crear => Some(0), Hoja::Cambiar => Some(1), _ => None };
        let hc = g.p(40.0);
        let resto = g.p(30.0) + sub.len() as i32 * g.p(19.0) + rot.len() as i32 * (hc + g.p(28.0)) + if nueva.is_some() { g.p(26.0) } else { 0 } + g.p(26.0) + hc + if b.hoja == Hoja::Cambiar { g.p(42.0) } else { 0 } + g.p(48.0);
        // En una ventana baja se quita el sello antes que cualquier otra cosa.
        let sello = resto + g.p(148.0) <= l.h - g.p(16.0);
        let h = (resto + g.p(if sello { 148.0 } else { 40.0 })).min(l.h);
        let w = g.p(430.0).min(l.w - g.p(20.0));
        let (x, y) = ((l.w - w) / 2, (l.h - h) / 2);
        crate::avisos::caja(l, g, (x, y, w, h));
        let (cx, m) = (x + w / 2, g.p(34.0));
        let q = g.p(28.0);
        g.boton(l, Icono::Cerrar, (x + w - q - g.p(10.0), y + g.p(10.0), q, q), 14.0, false, Accion::Baul(Toca::Salir));
        if sello { emblema(l, g, cx, y + g.p(76.0), g.p(76.0), false, t.acento); }
        let mut cy = y + g.p(if sello { 158.0 } else { 50.0 });
        centro(l, g, tit, cx, cy, 19.0, t.texto, true);
        cy += g.p(6.0);
        for s in sub { cy += g.p(19.0); centro(l, g, s, cx, cy, 12.5, t.tenue, false); }
        cy += g.p(18.0);
        let (ix, iw) = (x + m, w - 2 * m);
        for (i, (nombre, pista, oculto)) in rot.iter().enumerate() {
            let Some(v) = b.campos.get(i) else { break };
            g.txt(l, nombre, ix as f32, (cy + g.p(8.0)) as f32, 11.5, t.tenue);
            cy += g.p(16.0);
            campo(l, g, (ix, cy, iw, hc), v, pista, *oculto, b.ojo, b.foco == i && !b.ocupado, i, None);
            cy += hc + g.p(12.0);
            if nueva == Some(i) {
                let n = fuerza(v);
                let (s, c) = [("Mejor una frase larga que solo tú sepas", t.apagado), ("Muy corta", t.rojo), ("Aceptable", t.ambar), ("Buena", t.verde), ("Muy buena", t.verde)][n];
                let (an, hueco) = (g.p(26.0), g.p(4.0));
                for k in 0..4 { l.redondo(ix + k * (an + hueco), cy, an, g.p(4.0), 2.0 * g.s, if (k as usize) < n { c } else { t.activo }, 255); }
                g.txt(l, s, (ix + 4 * (an + hueco) + g.p(8.0)) as f32, (cy + g.p(6.0)) as f32, 11.5, c);
                cy += g.p(26.0);
            }
        }
        if !b.nota.0.is_empty() { centro(l, g, &b.nota.0, cx, cy + g.p(10.0), 12.0, if b.nota.1 { t.rojo } else { t.tenue }, false); }
        cy += g.p(22.0);
        let s = if b.ocupado { "Comprobando…" } else { match b.hoja { Hoja::Crear => "Crear mi Baúl", Hoja::Cambiar => "Cambiar la clave", _ => "Abrir" } };
        boton_en(l, g, (ix, cy, iw, hc), s, None, if b.ocupado { Tono::Normal } else { Tono::Fuerte }, Toca::Aceptar);
        cy += hc;
        if b.hoja == Hoja::Cambiar { boton_en(l, g, (ix, cy + g.p(8.0), iw, g.p(34.0)), "Volver", None, Tono::Suave, Toca::Volver); cy += g.p(42.0); }
        let s = "Se queda en este equipo. Nunca se envía a ningún lado.";
        let an = g.ancho(s, 11.0) as i32;
        g.icono(l, Icono::Candado, (cx - an / 2 - g.p(9.0)) as f32, (cy + g.p(24.0)) as f32, 11.0, t.apagado);
        centro(l, g, s, cx + g.p(2.0), cy + g.p(28.0), 11.0, t.apagado, false);
    }

    // Cada pantalla va en su propia función también al compilar: juntas, en Windows, LLVM agota la memoria.
    fn pintar_adentro(&mut self, l: &mut Lienzo, g: &mut Grafico) {
        let t = g.t;
        let (w, h) = (g.p(920.0).min(l.w - g.p(20.0)), g.p(610.0).min(l.h - g.p(20.0)));
        let (x, y) = ((l.w - w) / 2, (l.h - h) / 2);
        crate::avisos::caja(l, g, (x, y, w, h));
        // En una ventana angosta, las categorías quedan en iconos y el detalle ocupa el lugar de la lista.
        let ancha = w >= g.p(740.0);
        self.baul.angosta = !ancha;
        let bar = g.p(if ancha { 212.0 } else { 54.0 });
        self.pintar_lado(l, g, (x + 1, y + 1, bar, h - 2), ancha);
        let r = (x + bar + 1, y, w - bar - 1, h);
        match self.baul.hoja {
            Hoja::Ficha => self.pintar_ficha(l, g, r),
            Hoja::Agentes => self.pintar_union(l, g, r),
            Hoja::Actividad if cfg!(unix) => self.pintar_actividad(l, g, r),
            _ => self.pintar_lista(l, g, r, ancha),
        }
        let q = g.p(28.0);
        g.boton(l, Icono::Cerrar, (x + w - q - g.p(10.0), y + g.p(12.0), q, q), 14.0, false, Accion::Baul(Toca::Salir));
        let (s, mal) = &self.baul.nota;
        if s.is_empty() || self.baul.hoja == Hoja::Ficha { return; }
        let an = (g.ancho(s, 12.0) as i32 + g.p(46.0)).min(r.2 - g.p(20.0));
        let (px, py, ph) = (r.0 + (r.2 - an) / 2, y + h - g.p(46.0), g.p(32.0));
        let c = if *mal { t.rojo } else { t.verde };
        l.redondo(px, py, an, ph, ph as f32 / 2.0, mezclar(t.fondo, t.texto, 44), 255);
        l.borde(px, py, an, ph, ph as f32 / 2.0, c, 110);
        g.icono(l, if *mal { Icono::Info } else { Icono::Visto }, (px + g.p(18.0)) as f32, (py + ph / 2) as f32, 13.0, c);
        let b = medio(g, py + ph / 2, 12.0);
        g.txt_max(l, s, (px + g.p(31.0)) as f32, b, 12.0, (an - g.p(42.0)) as f32, t.texto);
    }

    #[inline(never)]
    fn pintar_lado(&mut self, l: &mut Lienzo, g: &mut Grafico, r: Rect, ancha: bool) {
        let (t, b) = (g.t, &self.baul);
        let f = mezclar(t.fondo, t.texto, 8);
        let k = g.p(12.0);
        l.redondo(r.0, r.1, r.2, r.3, 10.0 * g.s, f, 255);
        l.rect(r.0 + r.2 - k, r.1, k, r.3, f);
        l.rect(r.0 + r.2, r.1, 1, r.3, t.linea);
        let m = g.p(10.0);
        let cy = r.1 + g.p(36.0);
        if ancha {
            emblema(l, g, r.0 + g.p(28.0), cy, g.p(28.0), true, t.verde);
            g.txt_b(l, "Baúl", (r.0 + g.p(52.0)) as f32, (cy - g.p(1.0)) as f32, 15.0, t.texto);
            g.txt(l, "Abierto · cifrado", (r.0 + g.p(52.0)) as f32, (cy + g.p(14.0)) as f32, 11.0, t.verde);
        } else { emblema(l, g, r.0 + r.2 / 2, cy, g.p(28.0), true, t.verde); }
        let hf = g.p(34.0);
        let fila = |l: &mut Lienzo, g: &mut Grafico, y: i32, i: Icono, s: &str, n: Option<usize>, act: bool, a: Toca| {
            let z = (r.0 + m, y, r.2 - 2 * m, hf);
            let en = g.zona(z, Accion::Baul(a));
            if act || en { l.redondo(z.0, z.1, z.2, z.3, 8.0 * g.s, if act { t.activo } else { t.sobre }, 255); }
            let c = if act { t.acento } else if en { t.texto } else { t.tenue };
            let cy = y + hf / 2;
            if !ancha { g.icono(l, i, (r.0 + r.2 / 2) as f32, cy as f32, 15.0, c); return; }
            g.icono(l, i, (z.0 + g.p(16.0)) as f32, cy as f32, 14.0, c);
            let by = medio(g, cy, 12.5);
            g.txt(l, s, (z.0 + g.p(32.0)) as f32, by, 12.5, if act { t.texto } else { c });
            if let Some(n) = n { g.der(l, &n.to_string(), (z.0 + z.2 - g.p(12.0)) as f32, by, 11.5, if act { t.acento } else { t.apagado }); }
        };
        let cuenta = |q: Option<Tipo>| b.boveda.as_ref().map(|b| b.fichas.iter().filter(|f| q.is_none_or(|q| q == f.tipo)).count());
        let mut y = r.1 + g.p(76.0);
        let en_lista = matches!(b.hoja, Hoja::Lista);
        for (i, s, q) in [(Icono::Carpeta, "Todo", None), (Icono::Mundo, "Cuentas", Some(Tipo::Cuenta)), (Icono::Llave, "API keys", Some(Tipo::Llave))] {
            fila(l, g, y, i, s, cuenta(q), en_lista && b.filtro == q, Toca::Filtro(q));
            y += hf + g.p(2.0);
        }
        // En Windows los agentes solo usan la memoria: no hay actividad del Baúl que contar.
        if cfg!(unix) || !ancha {
            y += g.p(8.0);
            l.rect(r.0 + m, y, r.2 - 2 * m, 1, t.linea);
            y += g.p(9.0);
            if cfg!(unix) { fila(l, g, y, Icono::Pulso, "Actividad", None, b.hoja == Hoja::Actividad, Toca::Actividad); y += hf + g.p(2.0); }
            if !ancha { fila(l, g, y, Icono::Enchufe, "", None, b.hoja == Hoja::Agentes, Toca::Agentes); y += hf; }
        }
        // Abajo: los agentes y lo que protege el Baúl.
        let mut by = r.1 + r.3 - m - hf;
        fila(l, g, by, Icono::Candado, "Cerrar con llave", None, false, Toca::Echar);
        by -= hf + g.p(2.0);
        if by > y { fila(l, g, by, Icono::Lapiz, "Cambiar la clave", None, false, Toca::Cambiar); }
        let hc = g.p(98.0);
        by -= hc + g.p(10.0);
        if !ancha || by <= y { return; }
        let z = (r.0 + m, by, r.2 - 2 * m, hc);
        let (en, act) = (g.zona(z, Accion::Baul(Toca::Agentes)), b.hoja == Hoja::Agentes);
        let f = mezclar(t.fondo, t.texto, if en { 34 } else { 22 });
        l.redondo(z.0, z.1, z.2, z.3, 11.0 * g.s, f, 255);
        l.borde(z.0, z.1, z.2, z.3, 11.0 * g.s, if act || en { t.acento } else { t.activo }, if act || en { 200 } else { 255 });
        let (d, paso) = (g.p(28.0), g.p(21.0));
        let n = b.agentes.len().min(7) as i32;
        for (i, x) in b.agentes.iter().take(7).enumerate().rev() { chapa(l, g, z.0 + (z.2 - (n - 1) * paso) / 2 + i as i32 * paso, z.1 + g.p(28.0), d, x, f); }
        centro(l, g, "Conectar agentes", z.0 + z.2 / 2, z.1 + g.p(65.0), 13.0, t.texto, true);
        let c = b.agentes.iter().filter(|a| a.1 == Union::Hecha).count();
        let s = match c { 0 => if cfg!(unix) { "Que usen tus claves, con permiso" } else { "Que usen tu memoria" }.to_string(), 1 => "1 conectado".into(), n => format!("{n} conectados") };
        centro(l, g, &s, z.0 + z.2 / 2, z.1 + g.p(83.0), 11.0, if c > 0 { t.verde } else { t.tenue }, false);
    }

    #[inline(never)]
    fn pintar_lista(&mut self, l: &mut Lienzo, g: &mut Grafico, r: Rect, ancha: bool) {
        let t = g.t;
        let lista = self.baul.visibles();
        let b = &mut self.baul;
        let Some(bov) = &b.boveda else { return };
        let m = g.p(16.0);
        if bov.fichas.is_empty() {
            let (cx, cy) = (r.0 + r.2 / 2, r.1 + r.3 / 2);
            emblema(l, g, cx, cy - g.p(90.0), g.p(76.0), false, t.acento);
            centro(l, g, "Guarda tu primera clave", cx, cy - g.p(8.0), 17.0, t.texto, true);
            centro(l, g, "Una cuenta de un sitio web, o la API key de un servicio.", cx, cy + g.p(15.0), 12.5, t.tenue, false);
            let (hb, hueco) = (g.p(38.0), g.p(5.0));
            boton(l, g, cx - hueco, cy + g.p(38.0), hb, true, "Agregar cuenta", Some(Icono::Mundo), Tono::Fuerte, Toca::Nueva(Tipo::Cuenta));
            boton(l, g, cx + hueco, cy + g.p(38.0), hb, false, "Agregar API key", Some(Icono::Llave), Tono::Normal, Toca::Nueva(Tipo::Llave));
            return;
        }
        let elegida = b.elegida.filter(|i| lista.contains(i)).or(if ancha { lista.first().copied() } else { None });
        let wl = if ancha { g.p(286.0) } else { r.2 };
        if ancha || elegida.is_none() {
            let ty = r.1 + g.p(33.0);
            let tit = match b.filtro { None => "Todo", Some(Tipo::Cuenta) => "Cuentas", Some(Tipo::Llave) => "API keys" };
            let by = medio(g, ty, 16.0);
            let x = g.txt_b(l, tit, (r.0 + m) as f32, by, 16.0, t.texto);
            g.txt(l, &lista.len().to_string(), x + 8.0 * g.s, by, 12.5, t.apagado);
            let fin = r.0 + wl - m - if ancha { 0 } else { g.p(30.0) };
            boton(l, g, fin, ty - g.p(15.0), g.p(30.0), true, "Nueva", Some(Icono::Mas), Tono::Fuerte, Toca::Nueva(b.filtro.unwrap_or(Tipo::Cuenta)));
            let mut cy = r.1 + g.p(62.0);
            if let Some(v) = b.campos.first() { campo(l, g, (r.0 + m, cy, wl - 2 * m, g.p(36.0)), v, "Buscar", false, false, b.foco == 0, 0, Some(Icono::Buscar)); }
            cy += g.p(48.0);
            let hf = g.p(56.0);
            let caben = ((r.1 + r.3 - cy - g.p(8.0)) / hf).max(1);
            b.desliza = b.desliza.min((lista.len() as i32 - caben).max(0));
            for (n, i) in lista.iter().skip(b.desliza as usize).take(caben as usize).enumerate() {
                let f = &bov.fichas[*i];
                let z = (r.0 + m, cy + n as i32 * hf, wl - 2 * m, hf - g.p(6.0));
                let (en, act) = (g.zona(z, Accion::Baul(Toca::Elegir(*i))), ancha && elegida == Some(*i));
                l.redondo(z.0, z.1, z.2, z.3, 8.0 * g.s, if act { t.activo } else if en { t.sobre } else { mezclar(t.fondo, t.texto, 10) }, 255);
                l.borde(z.0, z.1, z.2, z.3, 8.0 * g.s, if act { t.acento } else { t.linea }, 255);
                let oy = z.1 + z.3 / 2;
                retrato(l, g, z.0 + g.p(22.0), oy, 20.0, f);
                let k = g.p(28.0);
                let tx = (z.0 + g.p(44.0)) as f32;
                let max = (z.2 - g.p(54.0) - if en { k } else { 0 }) as f32;
                g.fuentes.texto_max(l, UI_B, 13.0 * g.s, &f.nombre, tx, (oy - g.p(3.0)) as f32, max, t.texto);
                g.txt_max(l, if f.usuario.is_empty() { &f.lugar } else { &f.usuario }, tx, (oy + g.p(14.0)) as f32, 11.5, max, t.tenue);
                // Con el ratón encima, copiar sin tener que abrirla.
                if en { g.boton(l, Icono::Copiar, (z.0 + z.2 - k - g.p(8.0), oy - k / 2, k, k), 14.0, false, Accion::Baul(Toca::Secreto(*i))); }
            }
            if lista.is_empty() { let s = if b.campos.first().is_some_and(|c| !c.is_empty()) { "Nada coincide" } else { "Aquí todavía no hay nada" }; centro(l, g, s, r.0 + wl / 2, cy + g.p(30.0), 12.5, t.apagado, false); }
        }
        if ancha { l.rect(r.0 + wl, r.1 + 1, 1, r.3 - 2, t.linea); }
        let Some(i) = elegida else { return };
        let Some(f) = bov.fichas.get(i) else { return };
        // El detalle.
        let d = if ancha { (r.0 + wl + 1, r.1, r.2 - wl - 1, r.3) } else { r };
        let m = g.p(24.0);
        let (ix, iw) = (d.0 + m, d.2 - 2 * m);
        let mut cy = d.1 + g.p(26.0);
        if !ancha { boton(l, g, ix, cy, g.p(28.0), false, "Volver", Some(Icono::Volver), Tono::Suave, Toca::Volver); cy += g.p(36.0); }
        let lado = g.p(40.0);
        retrato(l, g, ix + g.p(16.0), cy + lado / 2, 32.0, f);
        let tx = ix + g.p(46.0);
        g.fuentes.texto_max(l, UI_B, 18.0 * g.s, &f.nombre, tx as f32, (cy + g.p(17.0)) as f32, (ix + iw - tx - g.p(24.0)) as f32, t.texto);
        g.txt(l, if f.tipo == Tipo::Cuenta { "Cuenta de un sitio web" } else { "API key" }, tx as f32, (cy + g.p(36.0)) as f32, 12.0, t.tenue);
        cy += lado + g.p(20.0);
        let filas: Vec<(&str, &str, bool, Toca)> = match f.tipo {
            Tipo::Cuenta => vec![("Sitio", &f.lugar, false, Toca::Lugar(i)), ("Usuario", &f.usuario, false, Toca::Usuario(i)), ("Contraseña", &f.secreto, true, Toca::Secreto(i))],
            Tipo::Llave => vec![("Variable de entorno", &f.lugar, false, Toca::Lugar(i)), ("API key", &f.secreto, true, Toca::Secreto(i))],
        };
        let hf = g.p(56.0);
        l.redondo(ix, cy, iw, filas.len() as i32 * hf, 10.0 * g.s, mezclar(t.fondo, t.texto, 8), 255);
        l.borde(ix, cy, iw, filas.len() as i32 * hf, 10.0 * g.s, t.linea, 255);
        for (n, (s, v, oculto, a)) in filas.iter().enumerate() {
            let fy = cy + n as i32 * hf;
            if n > 0 { l.rect(ix + g.p(14.0), fy, iw - g.p(28.0), 1, t.linea); }
            g.txt(l, s, (ix + g.p(14.0)) as f32, (fy + g.p(21.0)) as f32, 11.0, t.apagado);
            let k = g.p(28.0);
            let mut bx = ix + iw - k - g.p(10.0);
            if !v.is_empty() { g.boton(l, Icono::Copiar, (bx, fy + (hf - k) / 2, k, k), 14.0, false, Accion::Baul(*a)); }
            if *oculto { bx -= k + g.p(2.0); g.boton(l, if b.ojo { Icono::OjoTapado } else { Icono::Ojo }, (bx, fy + (hf - k) / 2, k, k), 15.0, false, Accion::Baul(Toca::Ojo)); }
            // Siempre los mismos puntos: el largo también es una pista.
            let (v, c) = if *oculto && !b.ojo { ("••••••••••••", t.tenue) } else if v.is_empty() { ("Sin usuario", t.apagado) } else { (*v, t.texto) };
            g.fuentes.texto_max(l, if *oculto { MONO } else { UI }, 13.5 * g.s, v, (ix + g.p(14.0)) as f32, (fy + g.p(41.0)) as f32, (bx - ix - g.p(22.0)) as f32, c);
        }
        cy += filas.len() as i32 * hf + g.p(14.0);
        if cfg!(unix) && cy + g.p(110.0) < d.1 + d.3 {
            let ult = b.actividad.iter().find(|e| e.nombre == f.nombre && e.que.starts_with("permi"));
            let hu = g.p(56.0);
            l.redondo(ix, cy, iw, hu, 10.0 * g.s, mezclar(t.fondo, t.texto, 8), 255);
            l.borde(ix, cy, iw, hu, 10.0 * g.s, t.linea, 255);
            let oy = cy + hu / 2;
            let ag = ult.and_then(|e| de_agente(&e.quien));
            if let Some(a) = ag { suelto(l, g, ix + g.p(26.0), oy, a); } else { g.icono(l, Icono::Pulso, (ix + g.p(26.0)) as f32, oy as f32, 17.0, t.apagado); }
            let (s, q) = match ult { Some(e) => (format!("{} la usó", ag.map_or("Un comando", |a| AGENTES[a as usize].nombre)), e.cuando.clone()), None => ("Ningún agente la ha usado".into(), "Siempre te pedirán permiso".to_string()) };
            let (tx, max) = ((ix + g.p(48.0)) as f32, (iw - g.p(60.0)) as f32);
            g.txt_max(l, &s, tx, (oy - g.p(3.0)) as f32, 12.5, max, t.texto);
            g.txt_max(l, &q, tx, (oy + g.p(14.0)) as f32, 11.0, max, t.tenue);
            cy += hu + g.p(14.0);
        }
        boton(l, g, ix, cy, g.p(32.0), false, "Editar", Some(Icono::Lapiz), Tono::Normal, Toca::Abrir(i));
    }

    #[inline(never)]
    fn pintar_ficha(&mut self, l: &mut Lienzo, g: &mut Grafico, r: Rect) {
        let (t, b) = (g.t, &self.baul);
        let m = g.p(32.0);
        let iw = (r.2 - 2 * m).min(g.p(460.0));
        let ix = r.0 + (r.2 - iw) / 2;
        let llave = b.tipo == Some(Tipo::Llave);
        let ty = r.1 + g.p(44.0);
        g.txt_b(l, if b.editando.is_some() { "Editar" } else { "Guardar una clave" }, ix as f32, ty as f32, 18.0, t.texto);
        let mut cy = ty + g.p(18.0);
        if b.editando.is_none() {
            let (z, k) = ((ix, cy, iw, g.p(38.0)), g.p(3.0));
            l.redondo(z.0, z.1, z.2, z.3, 9.0 * g.s, t.fondo, 255);
            for (n, (s, i, q)) in [("Cuenta de un sitio", Icono::Mundo, Tipo::Cuenta), ("API key", Icono::Llave, Tipo::Llave)].into_iter().enumerate() {
                let act = b.tipo == Some(q);
                let mitad = (z.2 - 2 * k) / 2;
                let f = (z.0 + k + n as i32 * mitad, z.1 + k, mitad, z.3 - 2 * k);
                let en = g.zona(f, Accion::Baul(if act { Toca::Campo(0) } else { Toca::Nueva(q) }));
                if act { l.redondo(f.0, f.1, f.2, f.3, 7.0 * g.s, t.activo, 255); }
                let c = if act || en { t.texto } else { t.tenue };
                let an = g.ancho(s, 12.5) as i32 + g.p(19.0);
                let (fx, fy) = (f.0 + (f.2 - an) / 2, f.1 + f.3 / 2);
                g.icono(l, i, (fx + g.p(6.0)) as f32, fy as f32, 13.0, if act { t.acento } else { c });
                let by = medio(g, fy, 12.5);
                g.txt(l, s, (fx + g.p(19.0)) as f32, by, 12.5, c);
            }
            cy += z.3 + g.p(16.0);
        }
        // Con poca altura los campos se juntan.
        let rot = b.rotulos();
        let hc = g.p(38.0);
        let paso = (hc + g.p(30.0)).min((r.1 + r.3 - g.p(90.0) - cy) / rot.len().max(1) as i32);
        for (i, (nombre, pista, oculto)) in rot.iter().enumerate() {
            let Some(v) = b.campos.get(i) else { break };
            g.txt(l, nombre, ix as f32, (cy + g.p(8.0)) as f32, 11.5, t.tenue);
            if *oculto && !llave {
                let s = "Inventar una segura";
                let an = g.ancho(s, 11.5) as i32;
                let en = g.zona((ix + iw - an - g.p(6.0), cy - g.p(5.0), an + g.p(12.0), g.p(20.0)), Accion::Baul(Toca::Inventar));
                g.txt(l, s, (ix + iw - an) as f32, (cy + g.p(8.0)) as f32, 11.5, if en { t.texto } else { t.acento });
            }
            campo(l, g, (ix, cy + g.p(15.0), iw, hc), v, pista, *oculto, b.ojo, b.foco == i, i, None);
            cy += paso;
        }
        let hb = g.p(36.0);
        let by = r.1 + r.3 - hb - g.p(20.0);
        if !b.nota.0.is_empty() { g.txt_max(l, &b.nota.0, ix as f32, (by - g.p(12.0)) as f32, 12.0, iw as f32, if b.nota.1 { t.rojo } else { t.tenue }); }
        let mut bx = ix + iw;
        bx -= boton(l, g, bx, by, hb, true, "Guardar", None, Tono::Fuerte, Toca::Aceptar) + g.p(8.0);
        boton(l, g, bx, by, hb, true, "Volver", None, Tono::Normal, Toca::Volver);
        if b.editando.is_some() { boton(l, g, ix, by, hb, false, if b.seguro { "¿Seguro? Borrar" } else { "Borrar" }, None, if b.seguro { Tono::Peligro } else { Tono::Suave }, Toca::Borrar); }
    }

    #[inline(never)]
    fn pintar_union(&mut self, l: &mut Lienzo, g: &mut Grafico, r: Rect) {
        let (t, b) = (g.t, &self.baul);
        let m = g.p(26.0);
        let cx = r.0 + r.2 / 2;
        let hf = g.p(62.0);
        let filas = (b.agentes.len() as i32 + 1) / 2;
        // El collage: el candado al centro y los agentes alrededor, unidos los que ya están conectados.
        let collage = r.3 >= g.p(300.0) + filas * hf;
        let mut cy = r.1 + g.p(36.0);
        if collage {
            let oy = r.1 + g.p(88.0);
            let k = (r.2 as f32 / g.p(700.0) as f32).min(1.0);
            let sitio = |g: &Grafico, i: usize| {
                let n = (i / 2) as i32;
                let dx = (g.p(92.0) + n * g.p(66.0)) as f32 * k;
                (cx + if i % 2 == 0 { -dx } else { dx } as i32, oy + g.p([-20.0, 20.0, -14.0, 16.0][n as usize % 4] * if i % 2 == 0 { 1.0 } else { -1.0 }))
            };
            for (i, (_, u)) in b.agentes.iter().enumerate().take(8) {
                let (ax, ay) = sitio(g, i);
                let hecha = *u == Union::Hecha;
                for p in 0..40 { let f = p as f32 / 40.0; l.circulo(cx as f32 + (ax - cx) as f32 * f, oy as f32 + (ay - oy) as f32 * f, if hecha { 1.4 } else { 0.8 } * g.s, if hecha { t.verde } else { t.activo }); }
            }
            let f = mezclar(t.fondo, t.texto, 18);
            for (i, x @ (_, u)) in b.agentes.iter().enumerate().take(8) { let (ax, ay) = sitio(g, i); chapa(l, g, ax, ay, g.p(44.0 - 3.0 * (i / 2) as f32), x, if *u == Union::Hecha { t.verde } else { f }); }
            l.circulo(cx as f32, oy as f32, 34.0 * g.s, f);
            emblema(l, g, cx, oy, g.p(62.0), false, t.acento);
            cy = r.1 + g.p(178.0);
        }
        centro(l, g, "Conecta tus agentes", cx, cy, 18.0, t.texto, true);
        centro(l, g, if cfg!(unix) { "Pídeles «entra a mi cuenta» y usarán lo que necesiten. Siempre te piden permiso." } else { "Tendrán tu memoria también en la terminal. Para guardar una nota, te piden permiso." }, cx, cy + g.p(22.0), 12.5, t.tenue, false);
        cy += g.p(42.0);
        let hueco = g.p(10.0);
        let an = (r.2 - 2 * m - hueco) / 2;
        for (n, x @ (a, u)) in b.agentes.iter().enumerate() {
            let z = (r.0 + m + (n as i32 % 2) * (an + hueco), cy + (n as i32 / 2) * hf, an, hf - g.p(8.0));
            if z.1 + z.3 > r.1 + r.3 - g.p(8.0) { break; }
            let ag = &AGENTES[*a as usize];
            let f = mezclar(t.fondo, t.texto, if *u == Union::Falta { 14 } else { 26 });
            l.redondo(z.0, z.1, z.2, z.3, 10.0 * g.s, f, 255);
            l.borde(z.0, z.1, z.2, z.3, 10.0 * g.s, if *u == Union::Hecha { mezclar(t.fondo, t.verde, 110) } else { t.linea }, 255);
            let oy = z.1 + z.3 / 2;
            chapa(l, g, z.0 + g.p(29.0), oy, g.p(34.0), x, f);
            let hb = g.p(28.0);
            let fin = z.0 + z.2 - g.p(12.0);
            let bw = match u {
                Union::Lista if b.conectando == Some(*a) => { let s = "Conectando…"; let by = medio(g, oy, 12.0); g.der(l, s, fin as f32, by, 12.0, t.tenue) as i32 }
                Union::Lista => boton(l, g, fin, oy - hb / 2, hb, true, "Conectar", None, Tono::Fuerte, Toca::Conectar(*a)),
                Union::Guia => boton(l, g, fin, oy - hb / 2, hb, true, "Copiar guía", None, Tono::Normal, Toca::Instrucciones),
                Union::Hecha => { g.icono(l, Icono::Visto, (fin - g.p(8.0)) as f32, oy as f32, 17.0, t.verde); g.p(20.0) }
                Union::Falta => 0,
            };
            let (s, c) = match u { Union::Falta => ("No está instalado", t.apagado), Union::Lista => ("Listo para conectar", t.tenue), Union::Hecha => ("Conectado", t.verde), Union::Guia => ("Con una guía", t.tenue) };
            let (tx, max) = ((z.0 + g.p(56.0)) as f32, (fin - bw - g.p(8.0) - z.0 - g.p(56.0)) as f32);
            g.fuentes.texto_max(l, UI_B, 13.0 * g.s, ag.nombre, tx, (oy - g.p(3.0)) as f32, max, if *u == Union::Falta { t.tenue } else { t.texto });
            g.txt_max(l, s, tx, (oy + g.p(14.0)) as f32, 11.0, max, c);
        }
    }

    #[inline(never)]
    fn pintar_actividad(&mut self, l: &mut Lienzo, g: &mut Grafico, r: Rect) {
        let t = g.t;
        let b = &mut self.baul;
        let m = g.p(26.0);
        g.txt_b(l, "Actividad", (r.0 + m) as f32, (r.1 + g.p(38.0)) as f32, 18.0, t.texto);
        g.txt_max(l, "Cada vez que un agente pidió algo, y qué respondiste.", (r.0 + m) as f32, (r.1 + g.p(59.0)) as f32, 12.5, (r.2 - 2 * m) as f32, t.tenue);
        if b.actividad.is_empty() {
            let (cx, cy) = (r.0 + r.2 / 2, r.1 + r.3 / 2);
            emblema(l, g, cx, cy - g.p(30.0), g.p(62.0), false, t.acento);
            centro(l, g, "Todavía nadie ha pedido nada", cx, cy + g.p(40.0), 14.0, t.texto, true);
            return;
        }
        boton(l, g, r.0 + r.2 - g.p(48.0), r.1 + g.p(12.0), g.p(28.0), true, "Ver archivo", Some(Icono::Archivo), Tono::Suave, Toca::Registro);
        let (y0, hf) = (r.1 + g.p(78.0), g.p(54.0));
        let caben = ((r.1 + r.3 - y0 - g.p(8.0)) / hf).max(1);
        b.desliza = b.desliza.min((b.actividad.len() as i32 - caben).max(0));
        for (n, e) in b.actividad.iter().skip(b.desliza as usize).take(caben as usize).enumerate() {
            let y = y0 + n as i32 * hf;
            if n > 0 { l.rect(r.0 + m, y, r.2 - 2 * m, 1, t.linea); }
            let oy = y + hf / 2;
            let ag = de_agente(&e.quien);
            if let Some(a) = ag { suelto(l, g, r.0 + m + g.p(12.0), oy, a); } else { g.icono(l, Icono::Terminal, (r.0 + m + g.p(12.0)) as f32, oy as f32, 16.0, t.tenue); }
            let (s, c) = frase(&e.que, &t);
            let fin = (r.0 + r.2 - m) as f32;
            let a1 = g.der(l, s, fin, (oy - g.p(3.0)) as f32, 12.0, c);
            let a2 = g.der(l, &e.cuando, fin, (oy + g.p(14.0)) as f32, 11.0, t.apagado);
            let tx = (r.0 + m + g.p(36.0)) as f32;
            let max = fin - a1.max(a2) - 14.0 * g.s - tx;
            g.fuentes.texto_max(l, UI_B, 13.0 * g.s, &format!("{} · {}", ag.map_or(if e.quien == "Dictado" { "El dictado" } else { "Un comando" }, |a| AGENTES[a as usize].nombre), e.nombre), tx, (oy - g.p(3.0)) as f32, max, t.texto);
            g.txt_max(l, &e.detalle, tx, (oy + g.p(14.0)) as f32, 11.0, max, t.tenue);
        }
    }
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn logos_de_su_sitio() {
        use super::{Icono, Tipo::*, marca};
        for (t, s, i) in [(Cuenta, "https://platform.openai.com/login", Some(Icono::Codex)), (Cuenta, "Claude.ai", Some(Icono::Claude)), (Cuenta, "openai.com.malo.net", None), (Cuenta, "noopenai.com", None), (Llave, "OPENAI_API_KEY", Some(Icono::Codex)), (Llave, "GROQ_API_KEY", None)] { assert_eq!(marca(t, s), i, "{s}"); }
    }
    #[test]
    fn mide_la_clave() {
        for (s, n) in [("", 0), ("corta", 1), ("aaaaaaaaaaaaaaaaaaaaaaaa", 1), ("abcdefghij", 2), ("caballo azul 7", 3), ("tres tristes tigres comen", 4)] { assert_eq!(super::fuerza(s), n, "{s}"); }
    }
}
