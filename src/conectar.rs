//! La página «Agentes»: instalar cada uno en una terminal a la vista y ejemplos de cómo pedirles trabajo.
use crate::agentes::{self, AGENTES, ANTIGRAVITY, CLAUDE, GROK};
use crate::app::{Accion, App, Propia, Rect};
use crate::bienvenida::renglones;
use crate::fuentes::MONO;
use crate::iconos::Icono;
use crate::interfaz::{Grafico, contraste, giro};
use crate::lienzo::{Lienzo, mezclar};
use crate::shell::Shell;

#[derive(Clone, Debug, PartialEq)]
pub enum Toca { Pagina, Instalar(u8), Guia(&'static str), Copiar(String) }

/// Cómo se instala un agente, según su página oficial. Sin comando, solo queda su guía.
struct Receta { agente: u8, linux: &'static str, windows: Option<&'static str>, guia: &'static str }
const RECETAS: [Receta; 6] = [
    Receta { agente: CLAUDE, linux: "curl -fsSL https://claude.ai/install.sh | bash", windows: Some("irm https://claude.ai/install.ps1 | iex"), guia: "https://code.claude.com/docs/en/setup" },
    Receta { agente: ANTIGRAVITY, linux: "curl -fsSL https://antigravity.google/cli/install.sh | bash", windows: Some("irm https://antigravity.google/cli/install.ps1 | iex"), guia: "https://antigravity.google/download" },
    Receta { agente: GROK, linux: "curl -fsSL https://x.ai/cli/unified/install.sh | bash", windows: Some("irm https://x.ai/cli/unified/install.ps1 | iex"), guia: "https://docs.grok.com/build/overview" },
    Receta { agente: 7, linux: "curl -fsSL https://opencode.ai/v2/install | bash", windows: None, guia: "https://opencode.ai/docs/" },
    Receta { agente: 3, linux: "curl -fsSL https://chatgpt.com/codex/install.sh | sh", windows: Some("irm https://chatgpt.com/codex/install.ps1 | iex"), guia: "https://github.com/openai/codex" },
    Receta { agente: 2, linux: "curl -fsSL https://gh.io/copilot-install | bash", windows: Some("winget install GitHub.Copilot"), guia: "https://github.com/github/copilot-cli" },
];
impl Receta {
    fn comando(&self, win: bool) -> Option<&'static str> { if win { self.windows } else { Some(self.linux) } }
}
/// ¿Queda alguno por instalar de los que se ofrecen aquí?
pub fn falta_alguno(hay: &[u8]) -> bool { RECETAS.iter().any(|r| !hay.contains(&r.agente)) }

/// ¿Está el programa con que empieza un comando? `irm` viene con PowerShell.
fn hay_programa(p: &str) -> bool {
    // Windows deja winget como un alias que no se puede abrir como archivo: basta con que esté.
    p == "irm" || agentes::ruta(p).is_some() || cfg!(windows) && std::env::var_os("LOCALAPPDATA").is_some_and(|d| std::path::PathBuf::from(d).join(format!(r"Microsoft\WindowsApps\{p}.exe")).symlink_metadata().is_ok())
}

#[derive(Debug, PartialEq)]
enum Estado { Instalado, /** El panel donde corre. */ Instalando(u32), /** Terminó y el programa no aparece. */ Fallo, /** El programa que hace falta antes. */ Falta(&'static str), SoloGuia, Nuevo }

#[derive(Default)]
pub struct Conectar {
    pub des: f32,
    /// Lo que no cupo la última vez.
    max: f32,
    /// El alto de entonces.
    alto: i32,
    /// Lo que se está instalando, y en qué panel.
    curso: Vec<(u8, u32)>,
    fallo: Vec<u8>,
    /// Programas que piden los comandos y no están.
    faltan: Vec<&'static str>,
    copiado: String,
}
impl Conectar {
    fn estado(&self, a: u8, hay: &[u8], win: bool) -> Estado {
        if hay.contains(&a) { return Estado::Instalado; }
        if let Some(c) = self.curso.iter().find(|c| c.0 == a) { return Estado::Instalando(c.1); }
        let Some(c) = RECETAS.iter().find(|r| r.agente == a).and_then(|r| r.comando(win)) else { return Estado::SoloGuia };
        let p = c.split(' ').next().unwrap_or(c);
        if self.faltan.contains(&p) { Estado::Falta(p) } else if self.fallo.contains(&a) { Estado::Fallo } else { Estado::Nuevo }
    }
}

/// Los que el chat puede dirigir: con ellos se arman los ejemplos.
fn dirigibles(hay: &[u8]) -> Vec<u8> { RECETAS.iter().map(|r| r.agente).filter(|a| hay.contains(a) && crate::charla::motor::MOTORES.iter().any(|m| m.0 == AGENTES[*a as usize].bins[0])).collect() }
/// Qué pedir con lo instalado; si no alcanza para dos, cuál falta.
fn ejemplos(hay: &[u8]) -> Result<[String; 3], String> {
    let v = dirigibles(hay);
    let n = |a: u8| AGENTES[a as usize].nombre;
    match v[..] {
        [] => Err("Hacen falta dos: Claude Code, que reparte el trabajo, y otro que lo haga, como Grok u opencode.".into()),
        [CLAUDE] => Err("Ya tienes Claude Code, que reparte el trabajo. Falta otro que lo haga: Antigravity, Grok u opencode.".into()),
        [a] => Err(format!("Ya tienes {}. Falta Claude Code, que reparte el trabajo.", n(a))),
        // El primero dirige; si está Claude, es él.
        [_, a] => Ok([
            format!("Levanta {} y que revise los tests. Tú vigila y dime cómo quedó", n(a)),
            format!("Pídele a {} que busque por qué falla el inicio de sesión. Tú sigue con el menú", n(a)),
            format!("Abre dos sesiones de {}: una revisa la seguridad y otra los textos. Júntame lo que encuentren", n(a)),
        ]),
        [_, a, b, ..] => Ok([
            format!("Levanta {} y que revise los tests. Tú vigila y dime cómo quedó", n(*v.last().unwrap())),
            format!("Pídele a {} que rehaga el menú del celular. Tú sigue con el servidor", n(a)),
            format!("Que {} y {} busquen el mismo error, cada uno por su lado. Compara lo que digan", n(a), n(b)),
        ]),
    }
}
fn donde(hay: &[u8], win: bool) -> &'static str {
    // En Windows el agente de una terminal todavía no puede abrir sesiones por aquí.
    if win { "Funciona en el chat. Cada agente sale en la barra, debajo del que lo llamó, y si necesita un permiso te lo pide a ti." }
    else if hay.contains(&CLAUDE) { "Funciona en el chat y en Claude Code dentro de la terminal. Cada agente sale en la barra, debajo del que lo llamó, y si necesita un permiso te lo pide a ti." }
    else { "Funciona en el chat; en la terminal hace falta Claude Code. Cada agente sale en la barra, debajo del que lo llamó, y si necesita un permiso te lo pide a ti." }
}

impl App {
    pub fn tocar_conectar(&mut self, q: Toca) {
        match q {
            Toca::Pagina => { self.abrir_propia(Propia::Agentes); self.mirar_instalados(); }
            Toca::Guia(u) => crate::app::abrir_fuera(u),
            Toca::Copiar(s) => { self.conectar.copiado = s.clone(); self.copiar(s); }
            Toca::Instalar(a) => self.instalar_agente(a),
        }
        self.repintar();
    }
    /// Escribe el comando oficial en una pestaña nueva: todo lo que pasa se ve ahí.
    fn instalar_agente(&mut self, a: u8) {
        if let Some(c) = self.conectar.curso.iter().find(|c| c.0 == a) { return self.ir_a(c.1); }
        let Some(c) = RECETAS.iter().find(|r| r.agente == a).and_then(|r| r.comando(cfg!(windows))) else { return };
        let id = self.nuevo_panel(crate::config::home(), Some(c.into()), None);
        // Los comandos de Windows son de PowerShell, aunque la shell de siempre sea otra.
        if let Some(p) = self.paneles.get_mut(&id) { p.shell = if cfg!(windows) { Shell::PowerShell } else { Shell::Bash }; }
        self.conectar.fallo.retain(|x| *x != a);
        self.conectar.curso.push((a, id));
        self.insertar_pestana(id);
    }
    /// Vuelve a mirar qué agentes hay y cómo va lo que se estaba instalando.
    pub fn mirar_instalados(&mut self) {
        let v = agentes::instalados();
        // La shell que espera ya cargada no conoce las carpetas de uno nuevo.
        if v.iter().any(|a| !self.instalados.contains(a)) { self.renovar_reserva(); }
        self.instalados = v;
        let c = &mut self.conectar;
        c.curso.retain(|(a, id)| {
            // Sin su pestaña, ya no se está instalando.
            let Some(p) = self.paneles.get(id).filter(|_| !self.instalados.contains(a)) else { return false };
            let acabo = p.error.is_some() || p.viva.as_ref().is_some_and(|t| t.comun.estado.lock().bloques.back().is_some_and(|b| b.dur.is_some()));
            if acabo { c.fallo.push(*a); }
            !acabo
        });
        c.faltan = RECETAS.iter().filter_map(|r| r.comando(cfg!(windows))?.split(' ').next()).collect();
        c.faltan.dedup();
        c.faltan.retain(|p| !hay_programa(p));
    }
    /// Un comando terminó: si se estaba instalando algo o la página está abierta, puede haber uno nuevo.
    pub fn termino_en(&mut self, id: u32) {
        if self.conectar.curso.iter().any(|c| c.1 == id) || self.panel_de(Propia::Agentes).is_some() { self.mirar_instalados(); self.repintar(); }
    }
    pub fn pintar_conectar(&mut self, l: &mut Lienzo, g: &mut Grafico, z: Rect) { self.conectar.pintar(l, g, z, &self.instalados, cfg!(windows)); }
}

/// Un botón de texto que termina en `der`; devuelve dónde empieza.
fn boton(l: &mut Lienzo, g: &mut Grafico, der: i32, cy: i32, q: &str, fuerte: bool, a: Accion) -> i32 {
    let t = g.t;
    let (w, h) = (g.ancho(q, 12.5).ceil() as i32 + g.p(24.0), g.p(28.0));
    let r = (der - w, cy - h / 2, w, h);
    let en = g.zona(r, a);
    let f = match (fuerte, en) { (true, false) => t.acento, (true, true) => mezclar(t.acento, t.texto, 60), (_, true) => t.activo, _ => t.sobre };
    l.redondo(r.0, r.1, w, h, 7.0 * g.s, f, 255);
    g.txt(l, q, (r.0 + g.p(12.0)) as f32, cy as f32 + 4.4 * g.s, 12.5, if fuerte { contraste(f) } else { t.texto });
    r.0
}
/// Un texto que se toca, sin fondo.
fn enlace(l: &mut Lienzo, g: &mut Grafico, der: i32, cy: i32, q: &str, a: Accion) -> i32 {
    let w = g.ancho(q, 12.5).ceil() as i32;
    let x = der - w;
    let en = g.zona((x - g.p(6.0), cy - g.p(14.0), w + g.p(12.0), g.p(28.0)), a);
    g.txt(l, q, x as f32, cy as f32 + 4.4 * g.s, 12.5, if en { g.t.texto } else { g.t.tenue });
    if en { l.rect(x, cy + g.p(7.0), w, 1, g.t.tenue); }
    x
}

impl Conectar {
    pub fn girar(&mut self, cuanto: f32) { self.des = (self.des - cuanto).clamp(0.0, self.max); }
    /// Copiar, a la derecha de lo que copia; después dice que ya está.
    fn copiar(&self, l: &mut Lienzo, g: &mut Grafico, der: i32, cy: i32, q: &str) {
        let ya = self.copiado == q;
        let lado = g.p(24.0);
        let r = (der - lado, cy - lado / 2, lado, lado);
        g.boton(l, if ya { Icono::Visto } else { Icono::Copiar }, r, 14.0, false, Accion::Conectar(Toca::Copiar(q.into())));
        g.explica(r, || if ya { "Copiado" } else { "Copiar" }.into());
    }
    fn pintar(&mut self, l: &mut Lienzo, g: &mut Grafico, z: Rect, hay: &[u8], win: bool) {
        let (t, s) = (g.t, g.s);
        let m = g.p(if z.2 < g.p(560.0) { 16.0 } else { 32.0 });
        let w = (z.2 - 2 * m).min(g.p(760.0)).max(g.p(120.0));
        let x = z.0 + (z.2 - w) / 2;
        if l.mural.is_some() { l.rect_a(z.0, z.1, z.2, z.3, t.fondo, 110); }
        // Al agrandar la ventana puede sobrar desplazamiento.
        self.des = self.des.min((self.max + self.alto as f32 - z.3 as f32).max(0.0));
        let desde = g.zonas.len();
        let arriba = z.1 - self.des as i32;
        let mut y = arriba + g.p(44.0);
        g.txt_b(l, "Agentes", x as f32, y as f32, 23.0, t.texto);
        y += g.p(23.0);
        for q in renglones(g, "Instalar abre una terminal, a la vista. La primera vez, cada agente te pide iniciar sesión.", 13.0, w as f32) { g.txt(l, &q, x as f32, y as f32, 13.0, t.tenue); y += g.p(19.0); }
        y += g.p(5.0);

        let sangra = g.p(28.0);
        // Los que ya no se ofrecen salen solo si están.
        for a in RECETAS.iter().map(|r| r.agente).chain(hay.iter().copied().filter(|a| RECETAS.iter().all(|r| r.agente != *a))) {
            let (ag, receta) = (&AGENTES[a as usize], RECETAS.iter().find(|r| r.agente == a));
            let est = self.estado(a, hay, win);
            l.rect(x, y, w, 1, t.linea);
            let cy = y + g.p(26.0);
            let base = cy as f32 + 4.4 * s;
            g.icono(l, ag.icono, (x + g.p(9.0)) as f32, cy as f32, 17.0, ag.color);
            g.txt_b(l, ag.nombre, (x + sangra) as f32, base + 0.3 * s, 14.0, t.texto);
            let der = x + w;
            match est {
                Estado::Instalado => {
                    let iz = boton(l, g, der, cy, "Abrir", false, Accion::NuevaSesion(a)) - g.p(14.0);
                    let an = g.der(l, "Instalado", iz as f32, base, 12.5, t.tenue);
                    g.icono(l, Icono::Visto, iz as f32 - an - 11.0 * s, cy as f32, 13.0, t.verde);
                }
                Estado::Instalando(id) => {
                    let iz = boton(l, g, der, cy, "Ver", false, Accion::IrPanel(id)) - g.p(14.0);
                    let an = g.der(l, "Instalando en su pestaña…", iz as f32, base, 12.5, t.tenue);
                    giro(l, g, iz as f32 - an - 12.0 * s, cy as f32);
                }
                _ => {
                    let iz = match est { Estado::Nuevo | Estado::Fallo => boton(l, g, der, cy, if est == Estado::Nuevo { "Instalar" } else { "Reintentar" }, true, Accion::Conectar(Toca::Instalar(a))) - g.p(16.0), _ => der };
                    if let Some(r) = receta { enlace(l, g, iz, cy, "Guía oficial", Accion::Conectar(Toca::Guia(r.guia))); }
                }
            }
            y += g.p(52.0);
            let an = w - sangra - g.p(36.0);
            let aviso = match est {
                Estado::Fallo => Some("No quedó instalado. Mira qué dijo su pestaña y reintenta, o sigue la guía."),
                Estado::Falta("winget") => Some("Hace falta winget. En Microsoft Store se llama «Instalador de aplicación»."),
                Estado::Falta(_) => Some("Hace falta curl. Instálalo con el gestor de paquetes de tu sistema y vuelve aquí."),
                Estado::SoloGuia => Some("En Windows se instala siguiendo su guía."),
                _ => None,
            };
            if let Some(q) = aviso {
                let c = if est == Estado::SoloGuia { t.tenue } else { t.ambar };
                for q in renglones(g, q, 12.5, (w - sangra) as f32) { g.txt(l, &q, (x + sangra) as f32, y as f32, 12.5, c); y += g.p(18.0); }
                y += g.p(4.0);
            }
            if let Some(c) = receta.and_then(|r| r.comando(win)).filter(|_| !matches!(est, Estado::Instalado | Estado::Falta(_))) {
                let caben = (an as f32 / g.fuentes.ancho(MONO, 12.0 * s, "0")) as usize;
                y += g.p(4.0);
                let cop = y - g.p(4.0);
                for q in crate::baul::renglones(c, caben.max(8), true) { g.fuentes.texto(l, MONO, 12.0 * s, &q, (x + sangra) as f32, y as f32, t.tenue); y += g.p(18.0); }
                self.copiar(l, g, der, cop, c);
                y += g.p(4.0);
            } else if aviso.is_some() { y += g.p(4.0); }
        }
        l.rect(x, y, w, 1, t.linea);

        y += g.p(42.0);
        g.txt_b(l, "Pídeselo con tus palabras", x as f32, y as f32, 16.0, t.texto);
        y += g.p(22.0);
        let ej = ejemplos(hay);
        let dice = match &ej { Ok(_) => donde(hay, win), Err(e) => e };
        for q in renglones(g, dice, 13.0, w as f32) { g.txt(l, &q, x as f32, y as f32, 13.0, t.tenue); y += g.p(19.0); }
        y += g.p(2.0);
        for q in ej.iter().flatten() {
            let v = renglones(g, &format!("«{q}»"), 13.5, (w - g.p(44.0)) as f32);
            let h = g.p(20.0) * v.len() as i32 + g.p(18.0);
            for (i, r) in v.iter().enumerate() { g.txt(l, r, x as f32, (y + g.p(23.0) + g.p(20.0) * i as i32) as f32, 13.5, t.texto); }
            self.copiar(l, g, x + w, y + h / 2, q);
            y += h;
            l.rect(x, y, w, 1, t.linea);
        }
        y += g.p(28.0);

        let sobra = (y - arriba - z.3).max(0) as f32;
        (self.max, self.alto) = (sobra, z.3);
        if sobra > 0.0 {
            let h = (z.3 as f32 * z.3 as f32 / (z.3 as f32 + sobra)).max(28.0 * s) as i32;
            l.redondo(z.0 + z.2 - g.p(6.0), z.1 + ((z.3 - h) as f32 * (self.des / sobra).min(1.0)) as i32, g.p(3.0), h, 1.5 * s, t.activo, 255);
        }
        // Lo que quedó fuera de la vista no recibe clics: arriba están las pestañas.
        for (r, _) in &mut g.zonas[desde..] {
            let (a, b) = (r.1.max(z.1), (r.1 + r.3).min(z.1 + z.3));
            *r = if b > a { (r.0, a, r.2, b - a) } else { (0, 0, 0, 0) };
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn cada_sistema_con_su_comando() {
        for r in &RECETAS {
            let b = AGENTES[r.agente as usize].bins[0];
            assert!(r.linux.starts_with("curl -fsSL https://") && r.linux.ends_with("sh") && r.guia.starts_with("https://"), "{b}");
            match r.comando(true) { Some(c) => assert!(c.starts_with("irm https://") && c.ends_with(".ps1 | iex") || c == "winget install GitHub.Copilot", "{b}"), None => assert_eq!(b, "opencode") }
        }
        let de = |b: &str| RECETAS.iter().find(|r| AGENTES[r.agente as usize].bins[0] == b).unwrap();
        assert!(de("grok").linux.contains("x.ai/") && de("codex").linux.contains("/codex/") && de("copilot").linux.contains("copilot") && de("agy").linux.contains("antigravity") && de("claude").linux.contains("claude"));
        assert!(falta_alguno(&[CLAUDE]) && !falta_alguno(&[0, 1, 2, 3, 5, 7]));
    }
    #[test]
    fn los_ejemplos_usan_lo_instalado() {
        assert!(ejemplos(&[]).unwrap_err().contains("Claude Code"));
        assert!(ejemplos(&[CLAUDE, 3]).unwrap_err().contains("Falta otro"));
        assert!(ejemplos(&[GROK]).unwrap_err().contains("Ya tienes Grok. Falta Claude Code"));
        let v = ejemplos(&[CLAUDE, 7]).unwrap();
        assert!(v.iter().all(|q| q.contains("opencode") && !q.contains("Grok") && !q.contains("Claude")));
        let v = ejemplos(&[CLAUDE, ANTIGRAVITY, GROK, 7]).unwrap().join(" ");
        assert!(["Antigravity", "Grok", "opencode"].iter().all(|n| v.contains(n)) && !v.contains("Claude"));
        assert!(donde(&[CLAUDE], false).contains("dentro de la terminal") && !donde(&[CLAUDE], true).contains("terminal") && donde(&[GROK, 7], false).contains("hace falta Claude Code"));
    }
    #[test]
    fn como_va_cada_uno() {
        let c = Conectar { curso: vec![(GROK, 9), (CLAUDE, 8)], fallo: vec![3], ..Default::default() };
        let e = |a| c.estado(a, &[CLAUDE], false);
        assert_eq!((e(CLAUDE), e(GROK), e(3), e(7)), (Estado::Instalado, Estado::Instalando(9), Estado::Fallo, Estado::Nuevo));
        assert_eq!(c.estado(7, &[], true), Estado::SoloGuia);
        let c = Conectar { faltan: vec!["curl", "winget"], ..Default::default() };
        assert_eq!((c.estado(7, &[], false), c.estado(2, &[], true), c.estado(3, &[], true)), (Estado::Falta("curl"), Estado::Falta("winget"), Estado::Nuevo));
    }
    #[test]
    fn se_dibuja_sin_cortes() {
        let foto = |c: &mut Conectar, (w, h): (i32, i32), hay: &[u8], win: bool, n: &str| {
            let mut g = Grafico::new(&crate::config::Config::default(), 1.0);
            (g.t, g.raton) = (g.t.derivar(), (-1.0, -1.0));
            let mut b = vec![g.t.fondo; (w * h) as usize];
            c.pintar(&mut Lienzo::new(&mut b, w, h), &mut g, (0, 0, w, h), hay, win);
            if let Some(d) = std::env::var_os("TLU_FOTOS") { image::RgbImage::from_fn(w as u32, h as u32, |x, y| { let c = b[(y * w as u32 + x) as usize]; image::Rgb([(c >> 16) as u8, (c >> 8) as u8, c as u8]) }).save(std::path::PathBuf::from(d).join(format!("{n}.png"))).unwrap(); }
            // Nada se sale por los lados: los márgenes quedan limpios, menos la barra.
            for y in 0..h { for x in (0..13).chain(w - 14..w - 7) { assert_eq!(b[(y * w + x) as usize], g.t.fondo, "{n}: {x},{y}"); } }
            let v: Vec<_> = g.zonas.into_iter().filter(|z| z.0.2 > 0).collect();
            for (i, a) in v.iter().enumerate() {
                assert!(a.0.0 >= 0 && a.0.1 >= 0 && a.0.3 > 0 && a.0.0 + a.0.2 <= w && a.0.1 + a.0.3 <= h, "{n}: {a:?}");
                for b in &v[i + 1..] { assert!(a.0.0 + a.0.2 <= b.0.0 || b.0.0 + b.0.2 <= a.0.0 || a.0.1 + a.0.3 <= b.0.1 || b.0.1 + b.0.3 <= a.0.1, "{n}: {a:?} pisa {b:?}"); }
            }
            v
        };
        let nada = || Conectar { curso: vec![(GROK, 9)], fallo: vec![3], ..Default::default() };
        for t in [(1366, 768), (900, 600), (420, 600)] {
            let n = t.0;
            let mut c = nada();
            let v = foto(&mut c, t, &[], false, &format!("nada-{n}"));
            assert!(v.iter().any(|z| z.1 == Accion::Conectar(Toca::Instalar(CLAUDE))) && !v.iter().any(|z| matches!(z.1, Accion::NuevaSesion(_))));
            // Hasta el final, y sin pasarse.
            c.des = c.max;
            foto(&mut c, t, &[], false, &format!("nada-{n}-fin"));
            let mut c = Conectar::default();
            foto(&mut c, t, &[0, 1, 4, 5, 7], false, &format!("varios-{n}"));
            c.des = c.max;
            let v = foto(&mut c, t, &[0, 1, 4, 5, 7], false, &format!("varios-{n}-fin"));
            assert_eq!(v.iter().filter(|z| matches!(&z.1, Accion::Conectar(Toca::Copiar(q)) if !q.starts_with("curl"))).count(), 3);
            let v = foto(&mut Conectar { faltan: vec!["winget"], ..Default::default() }, t, &[0], true, &format!("windows-{n}"));
            assert!(!v.iter().any(|z| matches!(z.1, Accion::Conectar(Toca::Instalar(2 | 7)))));
        }
        foto(&mut Conectar { faltan: vec!["curl"], ..Default::default() }, (900, 600), &[], false, "sin-curl");
        for z in foto(&mut nada(), (300, 200), &[0], false, "minima") { assert!(z.0.2 >= 0); }
    }
}
