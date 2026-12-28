//! Elegir quién contesta: a la izquierda los agentes, a la derecha todos sus modelos en una sola lista.
use super::*;
use crate::iconos::Icono;
use crate::interfaz::Grafico;
use crate::lienzo::Lienzo;
use crate::app::Accion;
use winit::keyboard::{Key, NamedKey};

#[derive(Default)]
pub struct Elige { /** `None`: todos. */ filtro: Option<&'static str>, q: String, sel: usize, des: f32, /** Hay que enseñar la elegida. */ ver: bool }
/// El agente, su modelo, cómo se llama y bajo qué título va.
type Fila = (&'static str, Option<String>, String, String);
/// Claude llama «Default» al que recomienda. opencode antepone el proveedor, que ya se ve en el título.
pub fn bonito(n: &str) -> String { if n.starts_with("Default") { "Por defecto".into() } else { n.split_once(" / ").map_or(n, |q| q.1).into() } }
fn titulo(k: &str, n: &str) -> String {
    let m = nombre_motor(k);
    match n.split_once(" / ") { Some((p, _)) if !p.eq_ignore_ascii_case(m) => format!("{m} · {p}"), _ => m.into() }
}
/// Un nombre para el que aún no se sabe el suyo: «openai/gpt-5» queda «openai / Gpt 5».
fn de_id(id: &str) -> String {
    let (p, m) = id.split_once('/').unwrap_or(("", id));
    let m = m.replace('-', " ");
    let mut c = m.chars();
    let m = c.next().map_or(String::new(), |a| a.to_uppercase().chain(c).collect());
    if p.is_empty() { m } else { format!("{p} / {m}") }
}

impl App {
    pub fn menu_modelos(&mut self, id: u32, x: f32, y: f32) {
        self.elige = Elige { ver: true, ..Default::default() };
        let Some(c) = self.charla(id) else { return };
        let act = (c.g.motor.clone(), c.modelo().map(String::from));
        let v = self.filas_modelos();
        self.elige.sel = v.iter().position(|f| f.0 == act.0 && (f.1.is_none() || f.1 == act.1)).or_else(|| v.iter().position(|f| f.0 == act.0)).unwrap_or(0);
        // Se abre con la elegida arriba.
        self.elige.des = f32::MAX;
        self.conocer(id, &act.0);
        self.mirar_modelos();
        self.menu = Some(Menu { x, y: -(y - 14.0).max(1.0), items: vec![Item::Modelos], panel: id });
        self.repintar();
    }
    /// Para saber qué modelos tiene hay que encenderlo; no gasta nada.
    fn conocer(&mut self, id: u32, k: &str) {
        if self.gustos.modelos.get(k).is_some_and(|m| m.iter().all(|q| q.0 == q.1 || q.1 != de_id(&q.0))) || !disponibles().contains(&k) { return; }
        let px = self.proxy.clone();
        if let Some(c) = self.charla(id).filter(|c| c.fase == Fase::Libre) { if let Err(e) = c.encender(k, id, &px) { c.pega = Some(e); } }
    }
    /// En opencode los proveedores los conecta la persona cuando quiere: cada vez que se abre la lista se mira qué hay.
    fn mirar_modelos(&self) {
        if !disponibles().contains(&"opencode") { return; }
        let px = self.proxy.clone();
        std::thread::spawn(move || if let Some(s) = consumo::consultar("opencode", &["models", "--standalone"]) { let _ = px.send_event(Aviso::Modelos("opencode", s.lines().map(str::trim).filter(|l| l.contains('/') && !l.contains(' ')).map(String::from).collect())); });
    }
    pub fn llegan_modelos(&mut self, k: &str, v: Vec<String>) {
        if v.is_empty() { return; }
        let antes = self.gustos.modelos.get(k);
        let v: Vec<(String, String)> = v.into_iter().map(|id| { let n = antes.and_then(|m| m.iter().find(|q| q.0 == id)).map_or_else(|| de_id(&id), |q| q.1.clone()); (id, n) }).collect();
        if antes != Some(&v) { self.gustos.modelos.insert(k.into(), v); self.gustos.guardar(); self.repintar(); }
    }
    fn filas_modelos(&self) -> Vec<Fila> {
        let q = self.elige.q.to_lowercase();
        let mut v: Vec<Fila> = vec![];
        for k in disponibles_vistos(&self.instalados).into_iter().filter(|k| self.elige.filtro.is_none_or(|f| f == *k)) {
            match self.gustos.modelos.get(k).filter(|m| !m.is_empty()) { Some(m) => v.extend(m.iter().map(|(a, n)| (k, Some(a.clone()), bonito(n), titulo(k, n)))), None => v.push((k, None, "Por defecto".into(), nombre_motor(k).into())) }
        }
        v.retain(|f| q.split_whitespace().all(|p| f.2.to_lowercase().contains(p) || f.3.to_lowercase().contains(p)));
        v
    }
    pub fn filtrar_modelos(&mut self, k: Option<&'static str>) {
        (self.elige.filtro, self.elige.sel, self.elige.des) = (k, 0, 0.0);
        if let (Some(k), Some(id)) = (k, self.menu.as_ref().map(|m| m.panel)) { self.conocer(id, k); }
        self.repintar();
    }
    pub fn eligiendo(&self) -> bool { self.menu.as_ref().is_some_and(|m| matches!(m.items.first(), Some(Item::Modelos))) }
    pub fn girar_modelos(&mut self, px: f32) { self.elige.des = (self.elige.des + px).max(0.0); self.repintar(); }
    /// Con el teclado: se busca escribiendo, ↑ ↓ mueven, Tab cambia de agente e Intro elige.
    pub fn teclear_modelos(&mut self, k: &Key, texto: Option<&str>, ct: bool) {
        let v = self.filas_modelos();
        let n = v.len().max(1);
        self.elige.ver = true;
        match k {
            Key::Named(NamedKey::ArrowDown) => self.elige.sel = (self.elige.sel + 1) % n,
            Key::Named(NamedKey::ArrowUp) => self.elige.sel = (self.elige.sel + n - 1) % n,
            Key::Named(NamedKey::Tab) => { let h = disponibles_vistos(&self.instalados); let i = self.elige.filtro.and_then(|f| h.iter().position(|k| *k == f)); self.filtrar_modelos(match i { None => h.first().copied(), Some(i) => h.get(i + 1).copied() }); }
            Key::Named(NamedKey::Enter) => if let (Some(f), Some(id)) = (v.get(self.elige.sel).cloned(), self.menu.take().map(|m| m.panel)) { self.boton_charla(id, Boton::Usar(f.0.into(), f.1)); },
            Key::Named(NamedKey::Backspace) => { self.elige.q.pop(); self.elige.sel = 0; }
            _ => if let Some(t) = texto.filter(|t| !ct && !t.chars().any(char::is_control)) { self.elige.q.push_str(t); (self.elige.sel, self.elige.des) = (0, 0.0); },
        }
        self.repintar();
    }
    pub fn pintar_modelos(&mut self, l: &mut Lienzo, g: &mut Grafico, mx: f32, my: f32, id: u32) {
        let t = g.t;
        let s = g.s;
        let act = self.paneles.get(&id).and_then(|p| p.charla.as_ref()).map(|c| (c.g.motor.clone(), c.modelo().map(String::from))).unwrap_or_default();
        let v = self.filas_modelos();
        let (w, riel, hq, hi, ht, pad) = (g.p(330.0), g.p(46.0), g.p(40.0), g.p(30.0), g.p(26.0), g.p(6.0));
        let abajo = my.abs() as i32;
        let h = g.p(360.0).min(abajo - g.p(8.0)).max(g.p(180.0)).min(l.h - g.p(8.0));
        let x = (mx as i32 - g.p(20.0)).min(l.w - w - g.p(6.0)).max(g.p(6.0));
        let y = (abajo - h).max(g.p(4.0));
        for i in 1..=10 { l.redondo(x - i, y - i + g.p(5.0), w + 2 * i, h + 2 * i, 12.0 * s + i as f32, 0, 12); }
        g.zona((x, y, w, h), Accion::Nada);
        l.redondo(x, y, w, h, 12.0 * s, crate::lienzo::mezclar(t.fondo, t.texto, 18), 255);
        l.borde(x, y, w, h, 12.0 * s, t.activo, 255);
        // Los agentes.
        l.rect(x + riel, y + 1, 1, h - 2, t.linea);
        let hay = disponibles_vistos(&self.instalados);
        for (i, k) in std::iter::once(None).chain(hay.iter().copied().map(Some)).enumerate() {
            let q = g.p(34.0);
            let r = (x + (riel - q) / 2, y + pad + i as i32 * (q + g.p(4.0)), q, q);
            let en = g.zona(r, Accion::Modelos(k));
            let este = self.elige.filtro == k;
            if este || en { l.redondo(r.0, r.1, q, q, 8.0 * s, if este { t.activo } else { t.sobre }, 255); }
            if este { l.redondo(x + 1, r.1 + g.p(8.0), g.p(3.0), q - g.p(16.0), 1.5 * s, t.acento, 255); }
            let (ic, c) = match k { None => (Icono::Rejilla, if este || en { t.texto } else { t.tenue }), Some(k) => { let a = &AGENTES[motor::agente(k) as usize]; (a.icono, a.color) } };
            g.icono(l, ic, (r.0 + q / 2) as f32, (r.1 + q / 2) as f32, 17.0, c);
        }
        // Lo que se busca.
        let lx = x + riel + 1;
        let cy = (y + hq / 2) as f32;
        g.icono(l, Icono::Buscar, (lx + g.p(18.0)) as f32, cy, 13.0, t.apagado);
        let tx = (lx + g.p(33.0)) as f32;
        let max = (x + w - g.p(12.0)) as f32 - tx;
        if self.elige.q.is_empty() { g.txt_max(l, "Buscar un modelo", tx, cy + 4.3 * s, 12.5, max, t.apagado); } else { g.txt_max(l, &self.elige.q, tx, cy + 4.3 * s, 12.5, max, t.texto); }
        let fin = g.ancho(&self.elige.q, 12.5).min(max);
        l.rect((tx + fin + 1.0) as i32, cy as i32 - g.p(8.0), g.p(1.0).max(1), g.p(16.0), t.acento);
        l.rect(lx, y + hq, w - riel - 2, 1, t.linea);
        // La lista, con el nombre de cada agente encima de los suyos.
        let (y0, y1) = (y + hq + 1, y + h - g.p(4.0));
        let mut alto = pad;
        let mut sitios = vec![];
        for (i, f) in v.iter().enumerate() {
            if i == 0 || v[i - 1].3 != f.3 { alto += ht; }
            sitios.push(alto);
            alto += hi;
        }
        let tope = (alto + pad - (y1 - y0)).max(0) as f32;
        if std::mem::take(&mut self.elige.ver) { if let Some(q) = sitios.get(self.elige.sel) { let (a, b) = ((*q - ht) as f32, (*q + hi + pad - (y1 - y0)) as f32); self.elige.des = self.elige.des.clamp(b.min(a), a); } }
        self.elige.des = self.elige.des.clamp(0.0, tope);
        let des = self.elige.des as i32;
        let clip = l.recortar(lx, y0, w - riel - 2, y1 - y0);
        for (i, f) in v.iter().enumerate() {
            let yy = y0 + sitios[i] - des;
            if i == 0 || v[i - 1].3 != f.3 { g.txt_b(l, &f.3, (lx + g.p(14.0)) as f32, yy as f32 - 8.0 * s, 11.0, t.tenue); }
            if yy + hi < y0 || yy > y1 { continue; }
            let r = (lx + pad, yy, w - riel - 1 - 2 * pad, hi);
            let (za, zb) = (yy.max(y0), (yy + hi).min(y1));
            let en = zb > za && g.zona((r.0, za, r.2, zb - za), Accion::Menu(Orden::Charla(id, Boton::Usar(f.0.into(), f.1.clone()))));
            let este = f.0 == act.0 && (f.1.is_none() || f.1 == act.1);
            if en || i == self.elige.sel { l.redondo(r.0, r.1, r.2, r.3, 7.0 * s, if en { t.activo } else { t.sobre }, 255); }
            let cy = (yy + hi / 2) as f32;
            let a = &AGENTES[motor::agente(f.0) as usize];
            g.icono(l, a.icono, (r.0 + g.p(16.0)) as f32, cy, 14.0, a.color);
            g.txt_max(l, &f.2, (r.0 + g.p(32.0)) as f32, cy + 4.3 * s, 12.5, (r.2 - g.p(60.0)) as f32, if este || en { t.texto } else { crate::lienzo::mezclar(t.fondo, t.texto, 200) });
            if este { g.icono(l, Icono::Visto, (r.0 + r.2 - g.p(15.0)) as f32, cy, 12.0, t.acento); }
        }
        if v.is_empty() { g.txt(l, "Ningún modelo se llama así", (lx + g.p(14.0)) as f32, (y0 + g.p(28.0)) as f32, 12.0, t.tenue); }
        // Dónde vas, si no cabe entera.
        if tope > 0.0 { let hv = y1 - y0; let b = (hv * hv / alto.max(1)).max(g.p(24.0)); l.redondo(x + w - g.p(5.0), y0 + ((hv - b) as f32 * self.elige.des / tope) as i32, g.p(3.0), b, 1.5 * s, t.activo, 255); }
        l.clip = clip;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn nombres_por_proveedor() {
        assert_eq!((bonito("OpenRouter / Kimi K3"), titulo("opencode", "OpenRouter / Kimi K3"), titulo("opencode", "OpenCode / Big Pickle")), ("Kimi K3".into(), "opencode · OpenRouter".into(), "opencode".into()));
        assert_eq!((titulo("claude", "Opus 5.6"), de_id("openrouter/moonshot/kimi-k3")), ("Claude Code".into(), "openrouter / Moonshot/kimi k3".into()));
    }
}
