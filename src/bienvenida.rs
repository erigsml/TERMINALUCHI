//! La bienvenida: por dónde empezar y, a la izquierda, lo que se puede hacer, con un dibujo de cada cosa.
//! Sale sola la primera vez; después, desde Ajustes, Acerca de, o siempre si se pide.
use crate::agentes::AGENTES;
use crate::app::{Accion, App, Rect};
use crate::charla::{self, Modo};
use crate::config;
use crate::iconos::Icono;
use crate::interfaz::{Grafico, contraste, giro};
use crate::lienzo::{Lienzo, mezclar};
use winit::keyboard::{Key, NamedKey};

#[derive(Clone, Debug, PartialEq)]
pub enum Toca { Pagina(usize), /** Con chat o con terminal. */ Empezar(bool), Agentes, Siempre, Cerrar }
pub struct Bienvenida { pag: usize }

/// Icono, nombre corto, título, explicación y pasos. La primera es la de empezar.
struct Hoja { ic: Icono, corto: &'static str, tit: &'static str, dice: &'static str, pasos: [&'static str; 3] }
const HOJAS: [Hoja; 7] = [
    Hoja { ic: Icono::Chat, corto: "Empezar", tit: "¿Por dónde empezamos?", dice: "Elige con cuál abrir. Las dos están siempre en el botón +.", pasos: ["", "", ""] },
    Hoja { ic: Icono::Carpeta, corto: "Proyectos", tit: "Tus carpetas, juntas", dice: "Un proyecto es un nombre, un color y una o varias carpetas, como la web y su servidor.", pasos: ["Toca su nombre, arriba en el chat, para cambiar", "Lo que el agente cree dentro ya es del proyecto", "Desde cero: «Proyecto nuevo…» crea su carpeta"] },
    Hoja { ic: Icono::Rejilla, corto: "Cambia de agente", tit: "Un chat, todos tus agentes", dice: "Pregúntale a Claude y sigue con Grok: el nuevo recibe lo que ya hablaron.", pasos: ["Toca el modelo, debajo de donde escribes", "Filtra por agente o escribe, por ejemplo, «opus»", "Usa las suscripciones que ya tienes abiertas"] },
    Hoja { ic: Icono::Ramas, corto: "Delega", tit: "Uno dirige, los demás trabajan", dice: "Pídele que levante otras sesiones con el agente y el modelo que tú digas.", pasos: ["«Levanta otra sesión con Grok que revise los tests»", "Sale en la barra, debajo de la que la pidió", "Al terminar le cuenta el resultado, y queda en la lista"] },
    Hoja { ic: Icono::Rama, corto: "Tareas aparte", tit: "Prueba sin tocar tu proyecto", dice: "El agente trabaja en una copia con su propia rama de git. Tú decides si se une.", pasos: ["Toca la carpeta, debajo del campo, y elige la copia", "Revisa con «Ver cambios»", "«Aceptar y unir», o descartar sin perder nada tuyo"] },
    Hoja { ic: Icono::EscudoSi, corto: "Permisos", tit: "Tú pones la confianza", dice: "Desde preguntarte todo hasta no preguntar nada. Se cambia en cualquier momento.", pasos: ["Toca el candado, debajo del campo", "Con acceso total ejecuta sin preguntar", "En Ajustes eliges con cuál empiezan los chats"] },
    Hoja { ic: Icono::Pulso, corto: "Tu consumo", tit: "Cuánto te queda, a la vista", dice: "Cada suscripción, con lo que usaste y cuándo se renueva.", pasos: ["Toca el porcentaje, debajo del chat", "O el medidor, arriba a la derecha", "Avisa si vas más rápido de la cuenta"] },
];
fn marca() -> std::path::PathBuf { config::dir_estado().join("bienvenida") }

/// Parte un texto en renglones que quepan.
pub fn renglones(g: &mut Grafico, q: &str, tam: f32, max: f32) -> Vec<String> {
    let mut v: Vec<String> = vec![String::new()];
    for p in q.split(' ') {
        let u = v.last_mut().unwrap();
        let junto = if u.is_empty() { p.to_string() } else { format!("{u} {p}") };
        if g.ancho(&junto, tam) <= max || u.is_empty() { *u = junto; } else { v.push(p.into()); }
    }
    v
}
/// El botón que lleva a la página de los agentes; termina en `der`.
fn conectar(l: &mut Lienzo, g: &mut Grafico, der: i32, y: i32, h: i32) {
    let (t, q) = (g.t, "Conectar agentes");
    let w = g.ancho(q, 13.0) as i32 + g.p(50.0);
    let en = g.zona((der - w, y, w, h), Accion::Bienvenida(Toca::Agentes));
    l.redondo(der - w, y, w, h, 9.0 * g.s, if en { t.activo } else { t.sobre }, 255);
    l.borde(der - w, y, w, h, 9.0 * g.s, if en { t.acento } else { t.activo }, 255);
    let cy = (y + h / 2) as f32;
    g.icono(l, Icono::Enchufe, (der - w + g.p(19.0)) as f32, cy, 14.0, t.acento);
    g.txt(l, q, (der - w + g.p(33.0)) as f32, cy + 4.5 * g.s, 13.0, t.texto);
}
fn agente(k: &str) -> (Icono, u32) { let a = &AGENTES[charla::motor::agente(k) as usize]; (a.icono, a.color) }
/// Un renglón de mentira, para los dibujos.
fn raya(l: &mut Lienzo, g: &Grafico, x: i32, y: i32, w: f32, c: u32) { l.redondo(x, y, g.p(w), g.p(5.0), 2.5 * g.s, c, 255); }

impl App {
    /// Al abrir: la primera vez, o siempre si se eligió así.
    pub fn saludar(&mut self) { if self.dueno.is_some() && (self.cfg.bienvenida || !marca().exists()) { self.bienvenida = Some(Bienvenida { pag: 0 }); } }
    pub fn tocar_bienvenida(&mut self, t: Toca) {
        match t {
            Toca::Pagina(i) => self.bienvenida = Some(Bienvenida { pag: i.min(HOJAS.len() - 1) }),
            Toca::Siempre => { let v = !self.cfg.bienvenida; self.poner_opcion("bienvenida", if v { "true" } else { "false" }); }
            Toca::Cerrar => self.cerrar_bienvenida(),
            Toca::Agentes => { self.cerrar_bienvenida(); self.tocar_conectar(crate::conectar::Toca::Pagina); }
            Toca::Empezar(chat) => { self.cerrar_bienvenida(); self.empezar_con(chat); }
        }
        self.repintar();
    }
    fn cerrar_bienvenida(&mut self) { self.bienvenida = None; let _ = std::fs::write(marca(), b""); }
    pub fn teclear_bienvenida(&mut self, k: &Key) {
        let Some(b) = &self.bienvenida else { return };
        let (i, n) = (b.pag, HOJAS.len());
        match k {
            Key::Named(NamedKey::Escape) => self.tocar_bienvenida(Toca::Cerrar),
            Key::Named(NamedKey::ArrowRight | NamedKey::ArrowDown | NamedKey::Tab) => self.tocar_bienvenida(Toca::Pagina((i + 1) % n)),
            Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp) => self.tocar_bienvenida(Toca::Pagina((i + n - 1) % n)),
            Key::Named(NamedKey::Enter) if i > 0 => self.tocar_bienvenida(Toca::Pagina((i + 1) % n)),
            _ => {}
        }
    }
    pub fn pintar_bienvenida(&mut self, l: &mut Lienzo, g: &mut Grafico) {
        let Some(b) = &self.bienvenida else { return };
        let (pag, t) = (b.pag, g.t);
        // Si la ventana es chica, todo se achica con ella.
        let normal = g.s;
        g.s *= ((l.w - g.p(24.0)) as f32 / g.p(840.0) as f32).min((l.h - g.p(24.0)) as f32 / g.p(520.0) as f32).clamp(0.55, 1.0);
        let s = g.s;
        let (w, h) = (g.p(840.0), g.p(520.0));
        let (x, y) = ((l.w - w) / 2, (l.h - h) / 2);
        l.rect_a(0, 0, l.w, l.h, 0, 140);
        g.zonas.clear();
        g.divs.clear();
        g.sin_giros();
        // Un clic fuera no la cierra: es fácil darlo sin querer y perderse la elección.
        g.zona((0, 0, l.w, l.h), Accion::Nada);
        let r = 18.0 * s;
        for i in 1..=14 { l.redondo(x - i, y - i + g.p(8.0), w + 2 * i, h + 2 * i, r + i as f32, 0, 10); }
        let papel = mezclar(t.fondo, t.texto, 10);
        l.redondo(x, y, w, h, r, papel, 255);

        // ── A la izquierda, de un color a otro: qué es y qué trae ──
        let wi = g.p(246.0);
        let (c0, c1) = (mezclar(t.fondo, t.acento, 150), mezclar(t.fondo, 0xd97757, 70));
        for i in 0..h {
            let d = r - (i.min(h - 1 - i) as f32).min(r);
            let mete = (r - (r * r - d * d).max(0.0).sqrt()).round() as i32;
            l.rect(x + mete, y + i, wi - mete, 1, mezclar(c0, c1, (i * 255 / h) as u32));
        }
        let claro = contraste(c0);
        let suave = mezclar(c0, claro, 190);
        for (i, k) in ["claude", "grok", "agy"].into_iter().enumerate() {
            let (ic, c) = agente(k);
            let (cx, cy) = ((x + g.p(40.0 + 27.0 * i as f32)) as f32, (y + g.p(44.0)) as f32);
            l.circulo(cx, cy, 18.0 * s, mezclar(c0, c1, 30));
            l.circulo(cx, cy, 16.0 * s, t.fondo);
            g.icono(l, ic, cx, cy, 16.0, c);
        }
        g.txt_b(l, "Terminaluchi", (x + g.p(24.0)) as f32, (y + g.p(94.0)) as f32, 21.0, claro);
        for (i, q) in renglones(g, "Tu terminal y todos tus agentes, en una sola ventana.", 12.5, 196.0 * s).iter().enumerate() { g.txt(l, q, (x + g.p(24.0)) as f32, (y + g.p(116.0 + 18.0 * i as f32)) as f32, 12.5, suave); }
        for (i, q) in HOJAS.iter().enumerate() {
            let z = (x + g.p(12.0), y + g.p(168.0 + 40.0 * i as f32), wi - g.p(24.0), g.p(36.0));
            let en = g.zona(z, Accion::Bienvenida(Toca::Pagina(i)));
            if i == pag { l.redondo(z.0, z.1, z.2, z.3, 9.0 * s, claro, 38); } else if en { l.redondo(z.0, z.1, z.2, z.3, 9.0 * s, claro, 18); }
            let cy = (z.1 + z.3 / 2) as f32;
            g.icono(l, q.ic, (z.0 + g.p(19.0)) as f32, cy, 15.0, if i == pag || en { claro } else { suave });
            g.txt(l, q.corto, (z.0 + g.p(37.0)) as f32, cy + 4.5 * s, 13.0, if i == pag || en { claro } else { suave });
        }
        g.zona((x + g.p(20.0), y + h - g.p(44.0), wi - g.p(30.0), g.p(26.0)), Accion::Bienvenida(Toca::Siempre));
        g.interruptor(l, x + g.p(24.0), y + h - g.p(40.0), self.cfg.bienvenida, Accion::Bienvenida(Toca::Siempre));
        g.txt(l, "Mostrar siempre al abrir", (x + g.p(64.0)) as f32, (y + h) as f32 - 26.5 * s, 11.5, suave);

        // ── A la derecha, la hoja ──
        let (dx, dw) = (x + wi + g.p(30.0), w - wi - g.p(60.0));
        let q = &HOJAS[pag];
        g.boton(l, Icono::Cerrar, (x + w - g.p(42.0), y + g.p(14.0), g.p(28.0), g.p(28.0)), 13.0, false, Accion::Bienvenida(Toca::Cerrar));
        if pag == 0 { self.hoja_empezar(l, g, (dx, y, dw, h)); } else {
            let zd = (dx, y + g.p(52.0), dw, g.p(200.0));
            l.redondo(zd.0, zd.1, zd.2, zd.3, 14.0 * s, t.fondo, 255);
            l.borde(zd.0, zd.1, zd.2, zd.3, 14.0 * s, t.linea, 255);
            self.dibujo(l, g, pag, zd);
            let mut yy = y + g.p(286.0);
            g.txt_b(l, q.tit, dx as f32, yy as f32, 20.0, t.texto);
            yy += g.p(25.0);
            for q in renglones(g, q.dice, 13.0, dw as f32) { g.txt(l, &q, dx as f32, yy as f32, 13.0, t.tenue); yy += g.p(19.0); }
            yy += g.p(13.0);
            for (i, p) in q.pasos.iter().enumerate() {
                l.circulo((dx + g.p(10.0)) as f32, yy as f32 - 4.0 * s, 10.0 * s, mezclar(papel, t.acento, 60));
                let n = (i + 1).to_string();
                let wn = g.ancho(&n, 11.0);
                g.txt(l, &n, dx as f32 + 10.0 * s - wn / 2.0, yy as f32, 11.0, t.acento);
                g.txt_max(l, p, (dx + g.p(30.0)) as f32, yy as f32 + 0.5 * s, 13.0, (dw - g.p(30.0)) as f32, t.texto);
                yy += g.p(28.0);
            }
            // Seguir mirando, o volver a elegir.
            let ultima = pag + 1 == HOJAS.len();
            let txt = if ultima { "Empezar" } else { "Siguiente" };
            let wb = g.ancho(txt, 13.0) as i32 + g.p(36.0);
            let z = (x + w - g.p(30.0) - wb, y + h - g.p(52.0), wb, g.p(34.0));
            let en = g.zona(z, Accion::Bienvenida(Toca::Pagina(if ultima { 0 } else { pag + 1 })));
            l.redondo(z.0, z.1, z.2, z.3, 9.0 * s, if en { t.texto } else { t.acento }, 255);
            g.txt(l, txt, (z.0 + g.p(18.0)) as f32, z.1 as f32 + 21.5 * s, 13.0, contraste(if en { t.texto } else { t.acento }));
            if pag == 3 { conectar(l, g, z.0 - g.p(10.0), z.1, z.3); }
            for i in 0..HOJAS.len() { l.circulo((dx + g.p(4.0 + 13.0 * i as f32)) as f32, (z.1 + z.3 / 2) as f32, if i == pag { 3.5 } else { 2.5 } * s, if i == pag { t.acento } else { t.apagado }); }
        }
        l.borde(x, y, w, h, r, t.activo, 255);
        g.s = normal;
    }
    /// Las dos formas de empezar y, debajo, un vistazo a lo demás.
    fn hoja_empezar(&self, l: &mut Lienzo, g: &mut Grafico, (dx, y, dw, _): Rect) {
        let (t, s) = (g.t, g.s);
        g.txt_b(l, HOJAS[0].tit, dx as f32, (y + g.p(50.0)) as f32, 23.0, t.texto);
        g.txt(l, HOJAS[0].dice, dx as f32, (y + g.p(74.0)) as f32, 13.0, t.tenue);
        let hay: Vec<&str> = charla::disponibles();
        let m = g.p(14.0);
        let w = (dw - m) / 2;
        for i in 0..2 {
            let chat = i == 0;
            let z = (dx + i * (w + m), y + g.p(96.0), w, g.p(238.0));
            let en = g.zona(z, Accion::Bienvenida(Toca::Empezar(chat)));
            l.redondo(z.0, z.1, z.2, z.3, 14.0 * s, mezclar(t.fondo, t.texto, if en { 26 } else { 16 }), 255);
            l.borde(z.0, z.1, z.2, z.3, 14.0 * s, if en { t.acento } else { t.linea }, 255);
            let v = (z.0 + g.p(12.0), z.1 + g.p(12.0), w - g.p(24.0), g.p(124.0));
            l.redondo(v.0, v.1, v.2, v.3, 9.0 * s, t.fondo, 255);
            if chat {
                l.redondo(v.0 + v.2 - g.p(104.0), v.1 + g.p(12.0), g.p(92.0), g.p(22.0), 9.0 * s, mezclar(t.fondo, t.acento, 90), 255);
                raya(l, g, v.0 + v.2 - g.p(94.0), v.1 + g.p(20.0), 70.0, t.texto);
                for (k, (a, w1, w2)) in [("claude", 120.0, 84.0), ("grok", 98.0, 0.0)].into_iter().enumerate() {
                    let yy = v.1 + g.p(50.0 + 36.0 * k as f32);
                    let (ic, c) = agente(a);
                    g.icono(l, ic, (v.0 + g.p(20.0)) as f32, yy as f32 + 5.0 * s, 15.0, c);
                    raya(l, g, v.0 + g.p(36.0), yy, w1, t.tenue);
                    if w2 > 0.0 { raya(l, g, v.0 + g.p(36.0), yy + g.p(11.0), w2, t.apagado); }
                }
            } else {
                let mono = crate::fuentes::MONO;
                for (k, (a, b, c)) in [("$ ", "git status", t.texto), ("", "nada para commitear", t.tenue), ("$ ", "claude", t.texto)].into_iter().enumerate() {
                    let yy = (v.1 + g.p(28.0 + 22.0 * k as f32)) as f32;
                    let fin = g.fuentes.texto(l, mono, 11.5 * s, a, (v.0 + g.p(14.0)) as f32, yy, t.verde);
                    let fin = g.fuentes.texto_max(l, mono, 11.5 * s, b, fin, yy, (v.0 + v.2) as f32 - fin - 8.0 * s, c);
                    let _ = fin;
                }
                let yy = v.1 + g.p(92.0);
                g.fuentes.texto(l, mono, 11.5 * s, "$ ", (v.0 + g.p(14.0)) as f32, yy as f32 + 2.0 * s, t.verde);
                l.rect(v.0 + g.p(30.0), yy - g.p(9.0), g.p(7.0), g.p(14.0), t.acento);
            }
            let ty = z.1 + g.p(162.0);
            g.icono(l, if chat { Icono::Chat } else { Icono::Terminal }, (z.0 + g.p(23.0)) as f32, ty as f32 - 5.0 * s, 16.0, if en { t.acento } else { t.texto });
            g.txt_b(l, if chat { "Chat" } else { "Terminal" }, (z.0 + g.p(38.0)) as f32, ty as f32, 15.0, t.texto);
            let que = match (chat, hay.is_empty()) { (true, true) => "Necesita Claude Code, Grok, Antigravity u opencode instalado.".to_string(), (true, false) => {
                let v: Vec<_> = hay.iter().map(|k| charla::nombre_motor(k).to_string()).collect();
                let (fin, ini) = v.split_last().unwrap();
                format!("Conversa con {}{fin}.", if ini.is_empty() { String::new() } else { ini.join(", ") + " y " })
            }, _ => "La de siempre: tus comandos y tus agentes, tal como son.".into() };
            for (i, q) in renglones(g, &que, 12.0, (w - g.p(30.0)) as f32).iter().take(3).enumerate() { g.txt(l, q, (z.0 + g.p(15.0)) as f32, (ty + g.p(22.0 + 17.0 * i as f32)) as f32, 12.0, t.tenue); }
        }
        if crate::conectar::falta_alguno(&self.instalados) { conectar(l, g, dx + dw, y + g.p(342.0), g.p(28.0)); }
        g.txt(l, "Y ADEMÁS", dx as f32, (y + g.p(366.0)) as f32, 10.5, t.apagado);
        for (k, (i, q)) in [(1, "Varias carpetas que van juntas"), (2, "Claude, Grok y Antigravity en un chat"), (3, "Uno dirige y los demás trabajan"), (4, "Prueba en una copia y luego une")].into_iter().enumerate() {
            let z = (dx + (k as i32 % 2) * (w + m), y + g.p(378.0 + 60.0 * (k / 2) as f32), w, g.p(52.0));
            let en = g.zona(z, Accion::Bienvenida(Toca::Pagina(i)));
            l.redondo(z.0, z.1, z.2, z.3, 10.0 * s, if en { t.activo } else { t.sobre }, 255);
            let cy = z.1 + z.3 / 2;
            g.icono(l, HOJAS[i].ic, (z.0 + g.p(21.0)) as f32, cy as f32, 16.0, t.acento);
            g.txt(l, HOJAS[i].corto, (z.0 + g.p(42.0)) as f32, cy as f32 - 4.0 * s, 13.0, t.texto);
            g.txt_max(l, q, (z.0 + g.p(42.0)) as f32, cy as f32 + 13.0 * s, 11.0, (w - g.p(50.0)) as f32, t.tenue);
        }
    }
    fn dibujo(&self, l: &mut Lienzo, g: &mut Grafico, pag: usize, z: Rect) {
        let (t, s) = (g.t, g.s);
        let (cx, cy) = (z.0 + z.2 / 2, z.1 + z.3 / 2);
        let ficha = |l: &mut Lienzo, g: &mut Grafico, x: i32, y: i32, w: i32, k: &str, q: &str, sit: u8| {
            let (ic, c) = agente(k);
            l.redondo(x, y, w, g.p(38.0), 10.0 * g.s, mezclar(t.fondo, t.texto, 18), 255);
            l.borde(x, y, w, g.p(38.0), 10.0 * g.s, t.linea, 255);
            g.icono(l, ic, (x + g.p(20.0)) as f32, (y + g.p(19.0)) as f32, 16.0, c);
            g.txt_max(l, q, (x + g.p(37.0)) as f32, y as f32 + 23.5 * g.s, 12.5, (w - g.p(62.0)) as f32, t.texto);
            let (px, py) = ((x + w - g.p(16.0)) as f32, (y + g.p(19.0)) as f32);
            match sit { 0 => {} 1 => giro(l, g, px, py), _ => g.icono(l, Icono::Visto, px, py, 13.0, t.verde) }
        };
        match pag {
            2 => {
                let w = g.p(300.0);
                let x = cx - w / 2;
                for (i, (k, a)) in [("claude", "Opus 5.6 propone el plan"), ("grok", "Grok lo revisa"), ("agy", "Antigravity hace la pantalla")].into_iter().enumerate() {
                    let y = z.1 + g.p(26.0 + 52.0 * i as f32);
                    if i > 0 { l.rect(x + g.p(20.0), y - g.p(14.0), g.p(2.0), g.p(14.0), t.activo); }
                    ficha(l, g, x, y, w, k, a, 2);
                }
            }
            3 => {
                let w = g.p(176.0);
                let (x1, x2) = (z.0 + g.p(28.0), z.0 + z.2 - w - g.p(28.0));
                let medio = cy - g.p(19.0);
                for (i, (k, a, q)) in [("claude", "Revisar la API", 2), ("grok", "Correr los tests", 1), ("agy", "Rehacer el menú", 1)].into_iter().enumerate() {
                    let y = z.1 + g.p(24.0 + 57.0 * i as f32);
                    let (a0, b0, ym, yd) = (x1 + w, x2, medio + g.p(19.0) - z.1, y + g.p(19.0) - z.1);
                    let (an, mi) = ((b0 - a0) as f32, (b0 - a0) as f32 / 2.0);
                    g.curva(l, &format!("M0 {ym}C{mi} {ym} {mi} {yd} {an} {yd}"), a0, z.1, b0 - a0, z.3, 1.6 * s, t.acento);
                    ficha(l, g, x2, y, w, k, a, q);
                }
                ficha(l, g, x1, medio, w, "claude", "Tu chat", 0);
            }
            4 => {
                let (x1, x2, y1, y2) = (z.0 + g.p(60.0), z.0 + z.2 - g.p(60.0), z.1 + g.p(140.0), z.1 + g.p(72.0));
                l.rect(x1, y1 - g.p(1.0), x2 - x1, g.p(2.0), t.tenue);
                let (a, b) = (x1 + g.p(80.0), x2 - g.p(80.0));
                let (w, h, k) = (b - a, y1 - y2, g.p(50.0));
                g.curva(l, &format!("M0 {h}C{} {h} {} 2 {k} 2L{} 2C{} 2 {} {h} {w} {h}", k / 2, k / 2, w - k, w - k / 2, w - k / 2), a, y2, w, h + 2, 2.0 * s, t.acento);
                for x in [x1, a, b, x2] { l.circulo(x as f32, y1 as f32, 5.5 * s, t.tenue); }
                for i in 0..3 { l.circulo((a + k + (w - 2 * k) * i / 2) as f32, (y2 + g.p(1.0)) as f32, 6.0 * s, t.acento); }
                l.circulo(b as f32, y1 as f32, 9.0 * s, t.verde);
                g.icono(l, Icono::Visto, b as f32, y1 as f32, 10.0, contraste(t.verde));
                g.txt(l, "tarea/menu-nuevo", (a + k) as f32, (y2 - g.p(18.0)) as f32, 12.0, t.acento);
                g.txt(l, "main", x1 as f32, (y1 + g.p(26.0)) as f32, 12.0, t.tenue);
            }
            5 => {
                let m = g.p(10.0);
                let w = (z.2 - g.p(40.0) - 3 * m) / 4;
                for (i, q) in Modo::TODOS.into_iter().enumerate() {
                    let r = (z.0 + g.p(20.0) + i as i32 * (w + m), z.1 + g.p(34.0), w, g.p(132.0));
                    let c = [t.tenue, t.acento, t.verde, t.ambar][i];
                    l.redondo(r.0, r.1, r.2, r.3, 12.0 * s, mezclar(t.fondo, t.texto, 14), 255);
                    l.circulo((r.0 + w / 2) as f32, (r.1 + g.p(42.0)) as f32, 21.0 * s, mezclar(t.fondo, c, 60));
                    g.icono(l, q.icono(), (r.0 + w / 2) as f32, (r.1 + g.p(42.0)) as f32, 19.0, c);
                    let wt = g.ancho(q.nombre(), 11.5).min(w as f32 - 6.0);
                    g.txt_max(l, q.nombre(), (r.0 + w / 2) as f32 - wt / 2.0, (r.1 + g.p(88.0)) as f32, 11.5, w as f32, t.texto);
                    for k in 0..4 { l.redondo(r.0 + w / 2 - g.p(23.0) + k * g.p(12.0), r.1 + g.p(104.0), g.p(9.0), g.p(4.0), 2.0 * s, if k <= i as i32 { c } else { t.activo }, 255); }
                }
            }
            6 => for (i, (k, n, u, q)) in [("claude", "Claude Code", 0.41, "59 % libre"), ("grok", "Grok", 0.18, "82 % libre"), ("agy", "Antigravity", 0.78, "22 % libre")].into_iter().enumerate() {
                let y = z.1 + g.p(28.0 + 52.0 * i as f32);
                let (x, w) = (z.0 + g.p(34.0), z.2 - g.p(68.0));
                let (ic, c) = agente(k);
                g.icono(l, ic, (x + g.p(9.0)) as f32, (y + g.p(9.0)) as f32, 16.0, c);
                g.txt(l, n, (x + g.p(27.0)) as f32, y as f32 + 13.5 * s, 12.5, t.texto);
                g.der(l, q, (x + w) as f32, y as f32 + 13.5 * s, 12.0, if u > 0.75 { t.ambar } else { t.tenue });
                l.redondo(x, y + g.p(25.0), w, g.p(7.0), 3.5 * s, t.activo, 255);
                l.redondo(x, y + g.p(25.0), (w as f32 * u) as i32, g.p(7.0), 3.5 * s, if u > 0.75 { t.ambar } else { t.acento }, 255);
            }
            _ => {
                let w = g.p(300.0);
                let (x, y) = (cx - w / 2, z.1 + g.p(22.0));
                l.redondo(x, y, w, g.p(156.0), 13.0 * s, mezclar(t.fondo, t.acento, 26), 255);
                l.borde(x, y, w, g.p(156.0), 13.0 * s, mezclar(t.fondo, t.acento, 120), 255);
                l.circulo((x + g.p(20.0)) as f32, (y + g.p(21.0)) as f32, 5.0 * s, t.acento);
                g.txt_b(l, "Mi tienda", (x + g.p(33.0)) as f32, y as f32 + 25.5 * s, 13.5, t.texto);
                for (i, (n, q)) in [("tienda-web", "aquí arranca"), ("tienda-api", ""), ("tienda-app", "")].into_iter().enumerate() {
                    let yy = y + g.p(41.0 + 36.0 * i as f32);
                    l.redondo(x + g.p(12.0), yy, w - g.p(24.0), g.p(31.0), 8.0 * s, mezclar(t.fondo, t.texto, 16), 255);
                    g.icono(l, Icono::Carpeta, (x + g.p(30.0)) as f32, yy as f32 + 15.5 * s, 14.0, t.acento);
                    g.txt(l, n, (x + g.p(46.0)) as f32, yy as f32 + 20.0 * s, 12.5, t.texto);
                    g.der(l, q, (x + w - g.p(24.0)) as f32, yy as f32 + 20.0 * s, 11.0, t.tenue);
                }
            }
        }
    }
}
