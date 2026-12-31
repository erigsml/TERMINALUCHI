//! Lo que se ve al pulir: el recuadro, los ajustes y el editor de un modo.
use super::modos::{self, CORREGIR, Modo};
use super::red;
use super::{Arreglo, Casilla, Editor, Toca, base, proveedor, vinculo};
use crate::app::{Accion, App, Rect};
use crate::agentes::Situacion;
use crate::fuentes::UI;
use crate::iconos::Icono;
use crate::interfaz::{Grafico, contraste, giro, punto_estado};
use crate::lienzo::{Lienzo, mezclar};
use winit::keyboard::{Key, NamedKey};

/// Modelos que se enseñan de una vez: los demás se buscan escribiendo.
const MUESTRA: usize = 8;
const LETRA: f32 = 13.0;

/// Un botón de texto. `fuerte`: el principal.
fn boton(l: &mut Lienzo, g: &mut Grafico, r: Rect, s: &str, fuerte: bool, a: Toca) {
    let t = g.t;
    let en = g.zona(r, Accion::Pulir(a));
    let (f, c) = if fuerte { (mezclar(t.acento, 0xffffff, if en { 40 } else { 0 }), contraste(t.acento)) } else { (if en { t.activo } else { t.sobre }, if en { t.texto } else { t.tenue }) };
    l.redondo(r.0, r.1, r.2, r.3, 6.0 * g.s, f, 255);
    g.txt_max(l, s, (r.0 + g.p(11.0)) as f32, (r.1 + r.3 / 2) as f32 + 4.2 * g.s, 12.0, (r.2 - g.p(14.0)) as f32, c);
}
/// Lo elegido, con su icono; al tocarlo sale el menú para cambiarlo. Devuelve dónde acaba.
fn selector(l: &mut Lienzo, g: &mut Grafico, (x, y, max, h): Rect, ic: (Icono, u32), s: &str, a: Toca) -> i32 {
    let t = g.t;
    let w = (g.ancho(s, 12.5) as i32 + g.p(58.0)).min(max);
    let en = g.zona((x, y, w, h), Accion::Pulir(a));
    l.redondo(x, y, w, h, 7.0 * g.s, if en { t.activo } else { t.sobre }, 255);
    let cy = (y + h / 2) as f32;
    g.icono(l, ic.0, (x + g.p(16.0)) as f32, cy, 14.0, ic.1);
    g.txt_max(l, s, (x + g.p(29.0)) as f32, cy + 4.4 * g.s, 12.5, (w - g.p(54.0)) as f32, t.texto);
    g.icono(l, Icono::Abajo, (x + w - g.p(14.0)) as f32, cy, 12.0, t.tenue);
    x + w
}
/// Un campo de una línea. Con el cursor, enseña el final, que es donde se escribe.
fn campo(l: &mut Lienzo, g: &mut Grafico, r: Rect, v: &str, pista: &str, foco: bool, a: Toca) {
    let t = g.t;
    let en = g.zona(r, Accion::Pulir(a));
    l.redondo(r.0, r.1, r.2, r.3, 7.0 * g.s, t.fondo, 255);
    l.borde(r.0, r.1, r.2, r.3, 7.0 * g.s, if foco { t.acento } else if en { t.activo } else { t.linea }, 255);
    let (tx, by, max) = ((r.0 + g.p(11.0)) as f32, (r.1 + r.3 / 2) as f32 + 4.4 * g.s, (r.2 - g.p(22.0)) as f32);
    let mut i = 0;
    while foco && g.ancho(&v[i..], LETRA) > max { i += v[i..].chars().next().map_or(1, char::len_utf8); }
    if v.is_empty() { g.txt_max(l, pista, tx + if foco { 5.0 * g.s } else { 0.0 }, by, LETRA, max, t.apagado); } else { g.txt_max(l, &v[i..], tx, by, LETRA, max + 1.0, t.texto); }
    if foco { let a = g.ancho(&v[i..], LETRA); l.rect((tx + a + 1.0) as i32, r.1 + (r.3 - g.p(16.0)) / 2, g.p(1.0).max(1), g.p(16.0), t.acento); }
}

// ── Mientras se dicta ─────────────────────────────────────────────────────────
impl App {
    /// En el recuadro del dictado, el modo que se va a usar. Devuelve dónde empieza.
    pub fn pintar_modo(&self, l: &mut Lienzo, g: &mut Grafico, fin: i32, y: i32, h: i32) -> i32 {
        if !self.cfg.dictado_pulir { return fin; }
        let (ic, s) = self.modo_de_pulir().map_or((Icono::Micro, "Sin pulir"), |m| (m.icono(), &m.nombre));
        let (w, hb) = ((g.ancho(s, 12.5) as i32 + g.p(58.0)).min(g.p(190.0)), g.p(26.0).min(h));
        let x = fin - w - g.p(6.0);
        selector(l, g, (x, y + (h - hb) / 2, w, hb), (ic, g.t.tenue), s, Toca::Modos);
        g.explica((x, y, w, h), || "Cómo pulirlo al terminar".into());
        x
    }
    fn pule_en_barra(&self, g: &Grafico) -> bool { g.contenido.2 >= g.p(640.0) && self.pulir.va.as_ref().is_some_and(|v| self.se_ve_en(v.panel)) }
    /// «Puliendo…», en la barra de abajo. Devuelve dónde empieza.
    pub fn pintar_puliendo(&self, l: &mut Lienzo, g: &mut Grafico, fin: i32, y: i32, h: i32) -> i32 {
        if !self.pule_en_barra(g) { return fin; }
        let (t, cy) = (g.t, (y + h / 2) as f32);
        let mut x = fin - g.p(4.0) - h;
        g.boton(l, Icono::Cerrar, (x, y, h, h), 10.0, false, Accion::Pulir(Toca::Dejar));
        g.explica((x, y, h, h), || "Dejarlo como se dictó · Esc".into());
        x -= g.p(6.0);
        x -= g.der(l, "Puliendo…", x as f32, cy + 4.1 * g.s, 11.5, t.texto) as i32 + g.p(14.0);
        if let Some(p) = proveedor(&self.cfg) { g.icono(l, p.icono, x as f32, cy, 13.0, p.color); x -= g.p(20.0); }
        punto_estado(l, g, x as f32, cy, Situacion::Trabajando, t.barra);
        x - g.p(12.0)
    }
    /// «Puliendo…», o por qué quedó el original.
    pub fn pintar_pulir(&mut self, l: &mut Lienzo, g: &mut Grafico, z: Rect) {
        let t = g.t;
        let (va, pega) = (self.pulir.va.as_ref(), self.pulir.pega.as_ref());
        if va.is_none() && pega.is_none() || self.pule_en_barra(g) { return; }
        // El dictado puede tener algo que decir a la vez: este va encima.
        let ((x, y, w, h), fondo) = crate::dictado::recuadro(l, g, z, self.dictado.a_la_vista() && !self.dicta_en_barra(g), va.is_some_and(|v| self.se_ve_en(v.panel)), if va.is_some() { mezclar(t.fondo, t.acento, 150) } else { t.linea });
        let (q, cy, by) = (g.p(28.0), (y + h / 2) as f32, (y + h / 2) as f32 + 4.6 * g.s);
        let mut fin = x + w - g.p(7.0) - q;
        let r = (fin, y + (h - q) / 2, q, q);
        g.boton(l, Icono::Cerrar, r, 11.0, false, Accion::Pulir(if va.is_some() { Toca::Dejar } else { Toca::Callar }));
        if va.is_some() { g.explica(r, || "Dejarlo como se dictó · Esc".into()); }
        let ix = (x + g.p(22.0)) as f32;
        let Some(v) = va else {
            let Some((s, como, _)) = pega else { return };
            g.icono(l, Icono::Info, ix, cy, 14.0, t.ambar);
            if let Some(c) = como {
                let (s, a) = match c { Arreglo::Baul => ("Abrir el Baúl", Toca::AbrirBaul), Arreglo::Llave(n) => ("Usar", Toca::Llave(n.clone())), Arreglo::Ajustes => ("Elegir", Toca::Ajustes) };
                let an = g.ancho(s, 12.0) as i32 + g.p(24.0);
                fin -= an + g.p(6.0);
                boton(l, g, (fin, y + (h - q) / 2, an, q), s, matches!(c, Arreglo::Llave(_)), a);
            }
            let tx = x + g.p(42.0);
            return g.txt_max(l, &format!("Quedó sin pulir. {s}"), tx as f32, by, 13.0, (fin - tx - g.p(8.0)) as f32, t.texto);
        };
        punto_estado(l, g, ix, cy, Situacion::Trabajando, fondo);
        if let Some(p) = proveedor(&self.cfg) { g.icono(l, p.icono, ix + 22.0 * g.s, cy, 13.0, p.color); }
        let tx = (x + g.p(60.0)) as f32;
        let tx = g.txt(l, "Puliendo…", tx, by, 13.0, t.texto) + 9.0 * g.s;
        // Lo que se dictó sigue a la vista en su sitio; si ahí no se puede, aquí.
        if !self.se_ve_en(v.panel) { g.txt_max(l, &v.texto.split_whitespace().collect::<Vec<_>>().join(" "), tx, by, 13.0, (fin - g.p(8.0)) as f32 - tx, t.tenue); }
    }
    /// En la barra de abajo, por un rato: volver a lo que se dictó. Devuelve dónde empieza.
    pub fn pintar_original(&self, l: &mut Lienzo, g: &mut Grafico, fin: i32, y: i32, h: i32) -> i32 {
        if !self.pulir.original.as_ref().is_some_and(|o| o.1.is_some()) { return fin; }
        let t = g.t;
        let (a, s) = ("Pulido", "Copiar original");
        let (ax, w) = (g.ancho(a, 11.5) as i32 + g.p(34.0), g.ancho(s, 11.5) as i32);
        let w = ax + w + g.p(9.0);
        let r = (fin - w - g.p(4.0), y, w, h);
        let en = g.zona(r, Accion::Pulir(Toca::Original));
        if en { l.redondo(r.0, r.1, r.2, r.3, 6.0 * g.s, t.sobre, 255); }
        let by = (y + h / 2) as f32 + 4.1 * g.s;
        g.icono(l, Icono::Visto, (r.0 + g.p(13.0)) as f32, (y + h / 2) as f32, 12.0, t.verde);
        g.txt(l, a, (r.0 + g.p(24.0)) as f32, by, 11.5, t.verde);
        g.txt(l, s, (r.0 + ax) as f32, by, 11.5, if en { t.texto } else { t.tenue });
        g.explica(r, || "Copia lo que se dictó, por si lo prefieres".into());
        r.0
    }
}

// ── En Ajustes ────────────────────────────────────────────────────────────────
impl App {
    /// Debajo de su interruptor, y cada paso cuando ya está el de antes: con quién, con qué llave, qué modelo y de qué modo.
    pub fn pintar_ajustes_pulir(&mut self, l: &mut Lienzo, g: &mut Grafico, x: i32, y: i32, w: i32) -> i32 {
        if self.pulir.modos.is_empty() { self.pulir.modos = modos::todos(); }
        let t = g.t;
        let (lx, hf, sep) = (g.p(92.0), g.p(28.0), g.p(12.0));
        let (cx, cw) = (x + lx, w - lx);
        let rotulo = |l: &mut Lienzo, g: &mut Grafico, y: i32, s: &str| g.txt_max(l, s, x as f32, (y + hf / 2) as f32 + 4.4 * g.s, 12.5, (lx - g.p(8.0)) as f32, t.tenue);
        let linea = |l: &mut Lienzo, g: &mut Grafico, y: i32, s: &str, c: u32| { g.txt_max(l, s, cx as f32, (y + g.p(17.0)) as f32, 12.0, cw as f32, c); y + g.p(20.0) };
        let c = &self.cfg;
        let an = cw.min(g.p(420.0));
        let mut y = y + g.p(4.0);
        rotulo(l, g, y, "Proveedor");
        let p = proveedor(c);
        selector(l, g, (cx, y, an, hf), p.map_or((Icono::Mas, t.acento), |p| (p.icono, p.color)), p.map_or("Elegir", |p| p.nombre), Toca::Proveedores);
        y += hf + sep;
        let Some(p) = p else { return y };
        let usar = g.ancho("Usar", 12.0) as i32 + g.p(24.0);
        if p.base.is_empty() {
            rotulo(l, g, y, "Dirección");
            let foco = match &self.pulir.casilla { Some((Casilla::Direccion, s)) => Some(s.clone()), _ => None };
            campo(l, g, (cx, y, an - usar - g.p(6.0), hf), foco.as_deref().unwrap_or(&c.dictado_pulir_direccion), "https://ejemplo.com/v1", foco.is_some(), Toca::Casilla(Casilla::Direccion));
            if foco.is_some_and(|f| f != c.dictado_pulir_direccion) { boton(l, g, (cx + an - usar, y, usar, hf), "Usar", true, Toca::Usar); }
            y += hf;
            y = match &self.pulir.nota {
                Some(e) => linea(l, g, y, e, t.rojo),
                None => linea(l, g, y, "Compatible con OpenAI. Con https, o con http si está en este equipo", t.apagado),
            } + sep;
        }
        let Ok(base) = base(c, p) else { return y };
        let (local, propia) = (red::local(&base), p.base.is_empty());
        if !local || propia {
            rotulo(l, g, y, "API key");
            let k = &c.dictado_pulir_llave;
            let vale = vinculo(c, p, &base).is_none_or(|v| self.llave_pulir(&v).is_some());
            let (s, a, nota) = match self.baul.abierto() {
                false if vale && !k.is_empty() => (k.as_str(), Toca::AbrirBaul, (format!("Lista hasta que cierres Terminaluchi. Solo se envía a {}", red::sitio(&base)), t.apagado)),
                false => ("Abrir el Baúl", Toca::AbrirBaul, if k.is_empty() { ("La API key se guarda en el Baúl y se elige aquí".into(), t.apagado) } else { (format!("«{k}» está en el Baúl: ábrelo una vez y queda lista"), t.ambar) }),
                true if vale && k.is_empty() => ("Ninguna", Toca::Llaves, ("Un modelo de este equipo suele no pedirla".into(), t.apagado)),
                true if vale => (k.as_str(), Toca::Llaves, (format!("La elegiste para pulir y solo se envía a {}", red::sitio(&base)), t.apagado)),
                true if k.is_empty() => ("Elegir", Toca::Llaves, (format!("Al elegirla permites usarla para pulir, y solo se envía a {}", red::sitio(&base)), t.apagado)),
                true => ("Elegir otra vez", Toca::Llaves, ("Cambió la llave, el proveedor o la dirección".into(), t.ambar)),
            };
            let ic = if a == Toca::AbrirBaul && !(vale && !k.is_empty()) { (Icono::Candado, t.ambar) } else { (Icono::Llave, if !vale { t.ambar } else if k.is_empty() { t.tenue } else { t.verde }) };
            selector(l, g, (cx, y, an, hf), ic, s, a);
            y = linea(l, g, y + hf, &nota.0, nota.1);
            if let Some(e) = self.pulir.nota.as_ref().filter(|_| !propia) { y = linea(l, g, y, e, t.rojo); }
            y += sep;
            if !vale && (self.baul.abierto() || k.is_empty()) { return y; }
        }
        rotulo(l, g, y, "Modelo");
        let foco = match &self.pulir.casilla { Some((Casilla::Modelo, s)) => Some(s.clone()), _ => None };
        let ver = "Ver los que hay";
        let av = g.ancho(ver, 12.0) as i32 + g.p(24.0);
        let ac = an - av - g.p(6.0);
        campo(l, g, (cx, y, ac, hf), foco.as_deref().unwrap_or(&c.dictado_pulir_modelo), if foco.is_some() { "Busca o escribe el nombre" } else { "Elige uno o escribe su nombre" }, foco.is_some(), Toca::Casilla(Casilla::Modelo));
        let escrito = foco.as_deref().map(str::trim).filter(|s| !s.is_empty());
        if escrito.is_some() { boton(l, g, (cx + ac + g.p(6.0), y, usar, hf), "Usar", true, Toca::Usar); } else { boton(l, g, (cx + ac + g.p(6.0), y, av, hf), ver, false, Toca::PedirModelos); }
        y += hf;
        let m = &self.pulir.modelos;
        match &m.r {
            _ if m.corta.is_some() => { giro(l, g, (cx + g.p(6.0)) as f32, (y + g.p(13.0)) as f32); g.txt(l, &format!("Preguntando a {}", red::sitio(&base)), (cx + g.p(18.0)) as f32, (y + g.p(17.0)) as f32, 12.0, t.tenue); y += g.p(20.0); }
            Some(Err(e)) => y = linea(l, g, y, e, t.rojo),
            Some(Ok(v)) if m.abierta => {
                let q = escrito.unwrap_or("").to_lowercase();
                let van: Vec<&String> = v.iter().filter(|m| q.split_whitespace().all(|p| m.to_lowercase().contains(p))).collect();
                y += g.p(4.0);
                for m in van.iter().take(MUESTRA) {
                    let (r, este) = ((cx, y, an, hf), **m == c.dictado_pulir_modelo);
                    let en = g.zona(r, Accion::Pulir(Toca::Modelo(m.to_string())));
                    if en { l.redondo(r.0, r.1, r.2, r.3, 7.0 * g.s, t.activo, 255); }
                    let cy = (y + hf / 2) as f32;
                    g.icono(l, p.icono, (cx + g.p(16.0)) as f32, cy, 14.0, p.color);
                    g.txt_max(l, m, (cx + g.p(32.0)) as f32, cy + 4.3 * g.s, 12.5, (an - g.p(60.0)) as f32, if este || en { t.texto } else { mezclar(t.fondo, t.texto, 200) });
                    if este { g.icono(l, Icono::Visto, (cx + an - g.p(15.0)) as f32, cy, 12.0, t.acento); }
                    y += hf;
                }
                if van.is_empty() { y = linea(l, g, y, "Ninguno se llama así. Si existe, «Usar» lo pone igual", t.tenue); } else if van.len() > MUESTRA { y = linea(l, g, y, &format!("Y {} más: escribe arriba para buscar", van.len() - MUESTRA), t.apagado); }
            }
            _ => {}
        }
        y += sep;
        if c.dictado_pulir_modelo.is_empty() { return y; }
        rotulo(l, g, y, "Modo");
        let act = self.modo_de_pulir();
        let mut bx = selector(l, g, (cx, y, an - 2 * hf - g.p(8.0), hf), act.map_or((Icono::Micro, t.tenue), |m| (m.icono(), t.acento)), act.map_or("Sin pulir", |m| &m.nombre), Toca::Modos) + g.p(4.0);
        for (ic, a, s) in act.map(|_| (Icono::Lapiz, Toca::Editar, "Cambiar sus instrucciones")).into_iter().chain([(Icono::Mas, Toca::Nuevo, "Crear un modo")]) {
            g.boton(l, ic, (bx, y, hf, hf), 13.0, false, Accion::Pulir(a));
            g.explica((bx, y, hf, hf), || s.into());
            bx += hf;
        }
        y += hf;
        match act.map(|m| (m.ejemplo(), m.detalle())) {
            None => linea(l, g, y, "Queda como se dictó y no se envía nada", t.apagado),
            Some((None, d)) => linea(l, g, y, &d, t.apagado),
            Some((Some((antes, despues)), d)) => {
                y = linea(l, g, y, &d, t.apagado) + g.p(6.0);
                for (ic, s, ci, ct) in [(Icono::Micro, antes, t.apagado, t.tenue), (Icono::Visto, despues, t.verde, t.texto)] {
                    g.icono(l, ic, (cx + g.p(6.0)) as f32, (y + g.p(10.0)) as f32, 12.0, ci);
                    g.txt_max(l, s, (cx + g.p(20.0)) as f32, (y + g.p(14.0)) as f32, 12.0, (cw - g.p(20.0)) as f32, ct);
                    y += g.p(20.0);
                }
                y
            }
        }
    }
}

// ── El editor de un modo ──────────────────────────────────────────────────────
impl App {
    pub(super) fn editar_modo(&mut self, m: Modo) {
        let mut e = Editor { abajo: !m.nombre.is_empty(), id: m.id, nombre: m.nombre, texto: Default::default(), fila: 0, zona: (0, 0, 0, 0), pega: None, seguro: false };
        e.texto.poner(m.instrucciones);
        self.pulir.editor = Some(e);
    }
    pub(super) fn tocar_editor_pulir(&mut self, q: Toca) {
        let Some(e) = &mut self.pulir.editor else { return };
        let seguro = std::mem::take(&mut e.seguro);
        let fabrica = modos::de_fabrica(&e.id);
        match q {
            Toca::Foco(b) => e.abajo = b,
            Toca::Cursor => {
                e.abajo = true;
                let Some(g) = &self.g else { return };
                let f = e.fila + ((self.raton.1 - e.zona.1 as f32) / g.p(19.0) as f32).max(0.0) as usize;
                let i = e.texto.en(f, self.raton.0 - e.zona.0 as f32);
                e.texto.poner_cursor(i, false);
            }
            Toca::Cerrar => self.pulir.editor = None,
            Toca::Guardar => {
                let m = Modo { id: e.id.clone(), nombre: e.nombre.trim().into(), instrucciones: e.texto.t.trim().into() };
                if m.nombre.is_empty() { (e.pega, e.abajo) = (Some("Ponle un nombre"), false); return; }
                if m.instrucciones.is_empty() { (e.pega, e.abajo) = (Some("Escribe qué tiene que hacer"), true); return; }
                let id = m.id.clone();
                if let Err(x) = modos::cambiar(&id, Some(m)) { e.pega = Some(x); return; }
                self.pulir.editor = None;
                self.pulir.modos = modos::todos();
                self.poner_opcion("dictado_pulir_modo", &id);
            }
            // Uno de fábrica vuelve a como venía, y se guarda al aceptar; uno propio se borra.
            Toca::Quitar => match fabrica {
                Some(m) => e.texto.poner(m.instrucciones),
                None if !seguro => e.seguro = true,
                None => {
                    if let Err(x) = modos::cambiar(&e.id, None) { e.pega = Some(x); return; }
                    self.pulir.editor = None;
                    self.pulir.modos = modos::todos();
                    self.poner_opcion("dictado_pulir_modo", CORREGIR);
                }
            },
            _ => {}
        }
    }
    /// Devuelve si la tecla era para aquí.
    pub fn teclear_pulir(&mut self, k: &Key, texto: Option<&str>, (ct, sh, al): (bool, bool, bool)) -> bool {
        let es = |s: &str| ct && !al && matches!(k, Key::Character(c) if c.to_lowercase() == s);
        let enter = *k == Key::Named(NamedKey::Enter);
        let esc = *k == Key::Named(NamedKey::Escape);
        if self.pulir.editor.is_none() {
            if esc && self.pulir.va.is_some() { self.dejar_original(); return true; }
            if self.pulir.casilla.is_some() && !self.en_ajustes_a_la_vista() { self.pulir.casilla = None; }
            if self.pulir.casilla.is_none() { return false; }
            if enter { self.tocar_pulir(Toca::Usar); return true; }
        }
        let pega = if es("v") { self.portapapeles.as_mut().and_then(|c| c.get_contents().ok()) } else { None };
        let Some(e) = &mut self.pulir.editor else {
            let Some((_, v)) = &mut self.pulir.casilla else { return false };
            if esc { self.pulir.casilla = None; } else if !escribir(v, k, texto, pega.as_deref(), ct, al) { return false; }
            self.repintar();
            return true;
        };
        (e.pega, e.seguro) = (None, false);
        let propio = modos::de_fabrica(&e.id).is_none();
        if esc { self.tocar_pulir(Toca::Cerrar); return true; }
        if enter && ct { self.tocar_pulir(Toca::Guardar); return true; }
        if *k == Key::Named(NamedKey::Tab) || enter && !e.abajo { e.abajo = !e.abajo || !propio; }
        else if !e.abajo { escribir(&mut e.nombre, k, texto, pega.as_deref(), ct, al); }
        else if let Some(p) = pega { e.texto.insertar(&p); }
        else if es("c") || es("x") {
            let s = e.texto.seleccion().unwrap_or("").to_string();
            if es("x") { e.texto.borrar(); }
            self.copiar(s);
        } else { e.texto.tecla(k, texto, ct, sh, al); }
        self.repintar();
        true
    }
    pub fn pintar_editor_pulir(&mut self, l: &mut Lienzo, g: &mut Grafico) {
        let Some(e) = &mut self.pulir.editor else { return };
        let t = g.t;
        let fabrica = modos::de_fabrica(&e.id);
        let existe = self.pulir.modos.iter().any(|m| m.id == e.id);
        l.rect_a(0, 0, l.w, l.h, 0, 130);
        g.zona((0, 0, l.w, l.h), Accion::Nada);
        let (w, h) = (g.p(600.0).min(l.w - g.p(24.0)), g.p(430.0).min(l.h - g.p(24.0)));
        let (x, y) = ((l.w - w) / 2, (l.h - h) / 2);
        crate::avisos::caja(l, g, (x, y, w, h));
        let (m, hf, hl) = (g.p(20.0), g.p(32.0), g.p(19.0));
        let (ix, iw) = (x + m, w - 2 * m);
        g.txt_b(l, &match &fabrica { Some(m) => m.nombre.clone(), None => if existe { "Editar modo" } else { "Nuevo modo" }.into() }, ix as f32, (y + g.p(33.0)) as f32, 16.0, t.texto);
        let mut yy = y + g.p(50.0);
        // El nombre de los de fábrica no se cambia.
        if fabrica.is_none() { campo(l, g, (ix, yy, iw, hf), &e.nombre, "Nombre", !e.abajo, Toca::Foco(false)); yy += hf + g.p(10.0); }
        let r = (ix, yy, iw, y + h - g.p(62.0) - yy);
        g.zona(r, Accion::Pulir(Toca::Cursor));
        l.redondo(r.0, r.1, r.2, r.3, 7.0 * g.s, t.fondo, 255);
        l.borde(r.0, r.1, r.2, r.3, 7.0 * g.s, if e.abajo { t.acento } else { t.linea }, 255);
        let z = (r.0 + g.p(11.0), r.1 + g.p(9.0), r.2 - g.p(22.0), r.3 - g.p(18.0));
        let px = LETRA * g.s;
        e.texto.medir(z.2 as f32, px, &[], &mut |cara, px, c| { let mut b = [0; 4]; g.fuentes.ancho(cara, px, c.encode_utf8(&mut b)) });
        let (fc, xc) = e.texto.donde(e.texto.cur);
        let caben = (z.3 / hl).max(1) as usize;
        e.fila = e.fila.clamp((fc + 1).saturating_sub(caben), fc).min(e.texto.filas.len().saturating_sub(caben));
        e.zona = z;
        let base = |k: usize| (z.1 + (k as i32) * hl) as f32 + 14.0 * g.s;
        if e.texto.t.is_empty() { g.fuentes.texto_max(l, UI, px, "Qué tiene que hacer con lo que dictas. Por ejemplo: hazlo formal y breve, como un correo", z.0 as f32 + 4.0 * g.s, base(0), z.2 as f32, t.apagado); }
        let (sa, sb) = e.texto.rango();
        for (k, f) in e.texto.filas.iter().enumerate().skip(e.fila).take(caben) {
            let n = k - e.fila;
            let (ini, fin) = (f[0].0, e.texto.filas.get(k + 1).map_or(e.texto.t.len(), |f| f[0].0));
            let xs = |i: usize| f.iter().rev().find(|q| q.0 <= i).map_or(0.0, |q| q.1);
            if sa < fin && sb > ini && sa != sb { let (a, b) = (xs(sa.max(ini)), xs(sb.min(fin))); l.rect_a(z.0 + a as i32, z.1 + n as i32 * hl, (b - a) as i32, hl, t.acento, 80); }
            g.fuentes.texto(l, UI, px, &e.texto.t[ini..fin].trim_end_matches('\n').replace('\t', "    "), z.0 as f32, base(n), t.texto);
        }
        if e.abajo { l.rect(z.0 + xc as i32, z.1 + (fc - e.fila) as i32 * hl + g.p(1.0), g.p(1.0).max(1), hl - g.p(2.0), t.acento); }
        let hb = g.p(30.0);
        let by = y + h - hb - g.p(16.0);
        let mut bx = x + w - m;
        for (s, a, fuerte) in [("Guardar", Toca::Guardar, true), ("Cancelar", Toca::Cerrar, false)] {
            let an = g.ancho(s, 12.0) as i32 + g.p(26.0);
            bx -= an;
            boton(l, g, (bx, by, an, hb), s, fuerte, a);
            bx -= g.p(8.0);
        }
        let quita = match &fabrica { Some(m) => (m.instrucciones != e.texto.t).then_some("Restablecer"), None => existe.then_some(if e.seguro { "¿Borrar? Haz clic otra vez" } else { "Borrar" }) };
        let mut fin = ix;
        if let Some(s) = quita { let an = g.ancho(s, 12.0) as i32 + g.p(26.0); boton(l, g, (ix, by, an, hb), s, false, Toca::Quitar); fin += an + g.p(12.0); }
        if let Some(p) = e.pega { g.txt_max(l, p, fin as f32, (by + hb / 2) as f32 + 4.4 * g.s, 12.0, (bx - fin) as f32, t.rojo); }
    }
}
/// Escribe en un campo de una línea. Devuelve si la tecla le servía.
fn escribir(v: &mut String, k: &Key, texto: Option<&str>, pega: Option<&str>, ct: bool, al: bool) -> bool {
    if *k == Key::Named(NamedKey::Backspace) { if ct { v.clear() } else { v.pop(); } return true; }
    let Some(t) = pega.map(str::trim).or(texto.filter(|_| !ct && !al)).filter(|t| !t.is_empty() && !t.chars().any(char::is_control)) else { return false };
    if v.len() + t.len() <= 500 { v.push_str(t); }
    true
}
