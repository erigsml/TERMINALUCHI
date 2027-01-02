//! Ajustes: secciones a la izquierda y opciones a la derecha. Las opciones salen de `config::OPCIONES`.
use crate::app::{Accion, App, Campo, Propia, Rect, dentro};
use crate::atajos;
use crate::avisos::{CONFIG, Tipo as TipoAviso};
use crate::config::{self, ACERCA, ATAJOS, Config, Dato, Opcion, SECCIONES, Tipo, fabrica, opcion, opciones};
use crate::fuentes::{Fuentes, MONO};
use crate::iconos::Icono;
use crate::interfaz::Grafico;
use crate::lienzo::Lienzo;
use crate::mural::Pedido;
use crate::terminal::Aviso;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Default)]
pub struct Hoja {
    pub desliza: f32,
    max: f32,
    pub busca: String,
    /// Opción con su lista desplegada.
    pub abierta: Option<&'static str>,
    pub lista: Vec<String>,
    /// Los colores de Claude Code que se señalan con el ratón: se enseñan antes de elegirlos.
    mira: Option<usize>,
}
#[derive(Clone, Copy)]
enum Cosa { Op(&'static Opcion), Temas, Fotos, Atajo(usize) }

/// Minúsculas y sin tildes, para buscar.
fn llano(s: &str) -> String {
    s.to_lowercase().chars().map(|c| match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u', c => c }).collect()
}
const ICONOS: [Icono; SECCIONES.len()] = [Icono::Contraste, Icono::Encender, Icono::Terminal, Icono::LadoALado, Icono::Chat, Icono::Claude, Icono::Teclado, Icono::Info];

// ── Cambios ───────────────────────────────────────────────────────────────────
impl App {
    /// ¿La pestaña de ahora es la de Ajustes? Entonces la barra de agentes no se muestra.
    pub fn en_ajustes(&self) -> bool { self.pestanas.get(self.activa).is_some_and(|p| p.visibles().iter().any(|i| self.paneles.get(i).is_some_and(|p| p.propia == Some(Propia::Ajustes)))) }
    pub fn con_barra(&self) -> bool { self.barra && !self.en_ajustes() }

    /// Cambia una opción, la guarda y la aplica.
    pub fn poner_opcion(&mut self, k: &'static str, v: &str) {
        let mut n = self.cfg.clone();
        if n.poner(k, v).is_err() { return; }
        config::guardar_clave(k, &n.escrito(k));
        self.aplicar_cfg(n);
    }
    /// `i`: en un número, cuántos pasos; en una lista, cuál. Un interruptor solo se invierte.
    pub fn mover_opcion(&mut self, k: &'static str, i: i32) {
        let (Some(o), Some(d)) = (opcion(k), self.cfg.dato(k)) else { return };
        let v = match (&o.tipo, d) {
            (Tipo::Si, Dato::Si(b)) => (!b).to_string(),
            (Tipo::Num { min, max, paso, .. }, Dato::Num(n)) => {
                // Los pasos caen en números redondos: de 100 se sube a 1000, no a 1100.
                let q = n / paso;
                let q = if i > 0 { (q + 0.001).floor() + i as f32 } else { (q - 0.001).ceil() + i as f32 };
                ((q * paso * 100.0).round() / 100.0).clamp(*min, *max).to_string()
            }
            (Tipo::Elige(v), _) => match v.get(i as usize) { Some(x) => x.0.into(), None => return },
            _ => return,
        };
        self.poner_opcion(k, &v);
    }
    /// 0 vuelve al 100 %.
    pub fn acercar(&mut self, pasos: i32) { if pasos == 0 { self.poner_opcion("zoom", "100") } else { self.mover_opcion("zoom", pasos) } }
    pub fn elegir_tema(&mut self, i: usize) {
        let Some(n) = self.temas.get(i).map(|t| t.0.clone()) else { return };
        // Un tema con foto la trae puesta, con la intensidad que pide.
        if let Some((_, o)) = self.temas[i].1.foto { self.poner_opcion("fondo", "tema"); self.poner_opcion("fondo_intensidad", &o.to_string()); }
        self.poner_opcion(if !self.cfg.tema_sistema { "tema" } else if self.oscuro { "tema_oscuro" } else { "tema_claro" }, &n);
    }
    pub fn desplegar(&mut self, k: &'static str) {
        if k == "memoria_carpeta" { let px = self.proxy.clone(); std::thread::spawn(move || { let _ = px.send_event(Aviso::CarpetaMemoria(crate::sistema::elegir_carpeta())); }); return; }
        if self.hoja.abierta == Some(k) { self.hoja.abierta = None; return; }
        self.hoja.lista = match opcion(k).map(|o| &o.tipo) {
            Some(Tipo::Microfono) => self.pedir_microfonos(),
            Some(Tipo::Idioma) => self.idiomas_dictado(false),
            Some(Tipo::Tema) => self.temas.iter().map(|t| t.0.clone()).collect(),
            _ => { let mut v = crate::fuentes::familias(k == "fuente"); v.retain(|f| !f.is_empty() && !f.starts_with(['.', '@'])); v.sort_by_key(|f| f.to_lowercase()); v.dedup(); v }
        };
        self.hoja.abierta = Some(k);
    }

    /// Pone en marcha una configuración nueva, tocando solo lo que cambió.
    pub fn aplicar_cfg(&mut self, mut n: Config) {
        n.ancho_barra = self.cfg.ancho_barra;
        let a = std::mem::replace(&mut self.cfg, n);
        crate::charla::ajustar(&self.cfg);
        self.repasar_llave();
        let c = &self.cfg;
        if let Some(g) = &mut self.g {
            let letra = (&a.fuente, &a.fuente_ui) != (&c.fuente, &c.fuente_ui);
            if letra { g.fuentes = Fuentes::new(&c.fuente, &c.fuente_ui); }
            if letra || (a.zoom, a.tamano, a.alto_linea) != (c.zoom, c.tamano, c.alto_linea) { g.ajustar(c); }
        }
        if (a.historial, &a.cursor) != (c.historial, &c.cursor) {
            for t in self.paneles.values().filter_map(|p| p.viva.as_ref()).chain(&self.reserva) { t.configurar(c.historial as usize, crate::app::forma_cursor(&c.cursor)); }
        }
        // La shell precargada ya nació con los de antes.
        if (a.mod_lectura, a.mod_fotos, a.mod_uso, a.mod_contexto) != (c.mod_lectura, c.mod_fotos, c.mod_uso, c.mod_contexto) { self.reserva = None; }
        if a.shell != c.shell { crate::shell::preferir(&c.shell); }
        if (&a.shell, a.reserva) != (&c.shell, c.reserva) { self.renovar_reserva(); }
        let c = &self.cfg;
        if c.tema_sistema && !a.tema_sistema { self.mirar_sistema(); }
        self.poner_tema();
        self.completa = None;
        self.repintar();
    }
    /// El tema que toca ahora, según el sistema si así se pidió.
    fn nombre_tema(&self) -> &str { let c = &self.cfg; if !c.tema_sistema { &c.tema } else if self.oscuro { &c.tema_oscuro } else { &c.tema_claro } }
    pub fn poner_tema(&mut self) {
        let v = crate::tema::todos();
        let t = v.iter().find(|t| t.0 == self.nombre_tema()).unwrap_or(&v[0]).1;
        crate::tema::poner(if self.ruta_foto(t.foto).is_some() { t.con_foto() } else { t });
    }
    fn ruta_foto(&self, del_tema: Option<(&'static str, u8)>) -> Option<PathBuf> {
        match self.cfg.fondo.as_str() { "ninguno" => None, "tema" => del_tema.map(|f| f.0.into()), p => Some(config::dir_config().join(config::expandir(p))) }
    }
    /// Pide la foto de fondo si cambió algo: el tamaño de la ventana, la foto o sus ajustes.
    pub fn mirar_mural(&mut self, w: i32, h: i32, escala: f32) {
        let t = crate::tema::actual();
        let c = &self.cfg;
        let p = self.ruta_foto(t.foto).map(|ruta| Pedido { ruta, w, h, fuerza: c.fondo_intensidad, borroso: c.fondo_desenfoque * escala, legible: c.fondo_contraste, tema: t });
        if p == self.mural.pedido || self.mural.ocupado { if !self.mural.ocupado && !self.en_ajustes() { if crate::mural::olvidar() { self.mural.minis.clear(); crate::sistema::soltar_memoria(); } } return; }
        // Con otro tema, la de antes ya no combina.
        if p.as_ref().map(|p| p.tema) != self.mural.pedido.as_ref().map(|p| p.tema) { self.mural.listo = None; }
        self.mural.pedido = p.clone();
        let Some(p) = p else { return };
        self.mural.ocupado = true;
        let px = self.proxy.clone();
        std::thread::spawn(move || {
            let r = crate::mural::hacer(&p);
            // Abrir una foto grande usa decenas de MB: se devuelven al sistema.
            crate::sistema::soltar_memoria();
            let _ = px.send_event(Aviso::Mural(r, p.w, p.h));
        });
    }
    pub fn poner_foto(&mut self, p: &Path) {
        if !crate::mural::es_foto(p) { self.mural.error = Some("Eso no es una foto que se pueda usar".into()); return; }
        self.mural.error = None;
        self.poner_opcion("fondo", &p.to_string_lossy());
    }
    pub fn elegir_foto(&mut self) {
        let px = self.proxy.clone();
        std::thread::spawn(move || if let Some(r) = crate::sistema::elegir_foto().transpose() { let _ = px.send_event(Aviso::Foto(r)); });
    }
    /// Mueve un control deslizante; se guarda al soltar.
    pub fn mover_riel(&mut self, k: &'static str, x: i32, w: i32) {
        let Some(Tipo::Riel { min, max, .. }) = opcion(k).map(|o| &o.tipo) else { return };
        let v = (min + (max - min) * ((self.raton.0 - x as f32) / w.max(1) as f32).clamp(0.0, 1.0)).round();
        let mut n = self.cfg.clone();
        if self.cfg.escrito(k) != v.to_string() && n.poner(k, &v.to_string()).is_ok() { self.aplicar_cfg(n); }
    }
    /// Pregunta al escritorio si está en claro u oscuro. Solo si el tema lo sigue.
    pub fn mirar_sistema(&self) {
        if !self.cfg.tema_sistema { return; }
        #[cfg(unix)]
        { let px = self.proxy.clone(); std::thread::spawn(move || if let Some(o) = crate::sistema::oscuro() { let _ = px.send_event(Aviso::Oscuro(o)); }); }
        #[cfg(windows)]
        if let Some(t) = self.win.as_ref().and_then(|w| w.v.theme()) { let _ = self.proxy.send_event(Aviso::Oscuro(t == winit::window::Theme::Dark)); }
    }
    /// Se guardó config.toml, desde aquí o con otro editor.
    pub fn releer_cfg(&mut self) {
        let n = Config::cargar();
        let otros = n.errores != self.cfg.errores;
        self.aplicar_cfg(n);
        if otros { self.avisar_errores(); }
    }
    pub fn avisar_errores(&mut self) {
        self.notas.olvidar(CONFIG);
        let e = &self.cfg.errores;
        let Some((l, m)) = e.first() else { return };
        let donde = if *l > 0 { format!("línea {l}") } else { "config.toml".into() };
        let m = if e.len() > 1 { format!("{m} (y {} más)", e.len() - 1) } else { m.clone() };
        self.avisar(CONFIG, None, "Configuración".into(), donde, m, TipoAviso::Error);
    }
    pub fn girar_ajustes(&mut self, lineas: f32) -> bool {
        let (x, y) = self.raton;
        let s = self.g.as_ref().map_or(1.0, |g| g.s);
        if !self.panel_de(Propia::Ajustes).filter(|_| self.en_ajustes()).and_then(|i| self.paneles.get(&i)).is_some_and(|p| dentro(p.zona, x, y)) { return false; }
        self.hoja.desliza = (self.hoja.desliza - lineas * 18.0 * s).clamp(0.0, self.hoja.max);
        self.repintar();
        true
    }
    pub fn ir_a_seccion(&mut self, i: u8) {
        self.ajustes = i;
        self.grabando = None;
        self.hoja = Hoja::default();
        self.mural.minis.clear();
        self.campo = Campo::Ninguno;
    }

    /// Lo que se ve: grupos con título y sus opciones.
    fn grupos_ajustes(&self) -> Vec<(String, Vec<Cosa>)> {
        let cosa = |o: &'static Opcion| if o.clave == "tema" { Cosa::Temas } else if o.clave == "fondo" { Cosa::Fotos } else { Cosa::Op(o) };
        let mut v: Vec<(String, Vec<Cosa>)> = vec![];
        let mut pon = |t: &str, c: Cosa| match v.last_mut() { Some(g) if g.0 == t => g.1.push(c), _ => v.push((t.into(), vec![c])) };
        let q = llano(self.hoja.busca.trim());
        if q.is_empty() {
            if self.ajustes == ATAJOS { for i in 0..atajos::TODOS.len() { pon("", Cosa::Atajo(i)); } }
            // Los temas de día y de noche solo pintan algo si se sigue al sistema.
            for o in opciones().filter(|o| o.sec == self.ajustes && (self.cfg.tema_sistema || !matches!(o.clave, "tema_claro" | "tema_oscuro")) && (self.mural.pedido.is_some() || !o.clave.starts_with("fondo_")) && (self.cfg.dictado || !o.clave.starts_with("dictado_")) && !matches!(o.tipo, Tipo::Oculta)) { pon(o.grupo, cosa(o)); }
            return v;
        }
        let va = |t: &str| { let t = llano(t); q.split_whitespace().all(|p| t.contains(p)) };
        for o in opciones().filter(|o| !matches!(o.tipo, Tipo::Oculta)) { let s = SECCIONES[o.sec as usize].0; if va(&format!("{s} {} {} {} {}", o.grupo, o.nombre, o.detalle, o.clave)) { pon(s, cosa(o)); } }
        for (i, a) in atajos::TODOS.iter().enumerate() { if va(&format!("atajos {} {}", a.2, atajos::bonito(&self.cfg.atajos.0[i]))) { pon("Atajos", Cosa::Atajo(i)); } }
        v
    }
}

// ── Dibujo ────────────────────────────────────────────────────────────────────
/// Reparte botones de texto en filas: posición y ancho de cada uno, y el alto total.
fn flujo(g: &mut Grafico, v: &[String], w: i32) -> (Vec<(i32, i32, i32)>, i32) {
    let (mut x, mut y, h, sep) = (0, 0, g.p(28.0), g.p(6.0));
    let r = v.iter().map(|s| {
        let an = (g.ancho(s, 12.0) as i32 + g.p(22.0)).min(w);
        if x > 0 && x + an > w { x = 0; y += h + sep; }
        let q = (x, y, an);
        x += an + sep;
        q
    }).collect();
    (r, y + h)
}

impl App {
    pub fn pintar_ajustes(&mut self, l: &mut Lienzo, g: &mut Grafico, z: Rect) {
        let t = g.t;
        let (zx, zy, zw, zh) = z;
        // En una ventana angosta, las secciones se quedan en sus iconos.
        let angosta = zw < g.p(640.0);
        let nw = if angosta { g.p(52.0) } else { g.p(220.0) };
        self.pintar_secciones(l, g, (zx, zy, nw, zh), angosta);
        let m = g.p(if angosta { 16.0 } else { 32.0 });
        let w = (zw - nw - 2 * m).min(g.p(840.0)).max(g.p(120.0));
        let x = zx + nw + ((zw - nw - w) / 2).max(m);
        let clip = l.recortar(zx + nw, zy, zw - nw, zh);
        // Aquí hay mucho texto pequeño: la foto se calma un poco.
        if l.mural.is_some() { l.rect_a(zx + nw, zy, zw - nw, zh, t.fondo, 110); }
        let desde = g.zonas.len();
        let arriba = zy + g.p(26.0) - self.hoja.desliza as i32;
        let mut y = arriba;
        let (tit, sub) = if self.hoja.busca.trim().is_empty() { SECCIONES[self.ajustes as usize] } else { ("Resultados", "") };
        g.txt_b(l, tit, x as f32, (y + g.p(18.0)) as f32, 23.0, t.texto);
        if !sub.is_empty() { g.txt_max(l, sub, x as f32, (y + g.p(41.0)) as f32, 13.0, w as f32, t.tenue); y += g.p(34.0); }
        y += g.p(34.0);
        if !self.cfg.errores.is_empty() { y = self.pintar_errores(l, g, x, y, w); }
        let grupos = self.grupos_ajustes();
        if grupos.is_empty() && !self.hoja.busca.trim().is_empty() { g.txt(l, "Nada coincide con eso", x as f32, (y + g.p(14.0)) as f32, 13.0, t.apagado); }
        if self.ajustes == 0 && self.hoja.busca.trim().is_empty() { y = self.pintar_muestra(l, g, x, y, w) + g.p(28.0); }
        for (k, (n, v)) in grupos.iter().enumerate() {
            if k > 0 { l.rect(x, y, w, 1, t.linea); y += g.p(26.0); }
            if !n.is_empty() { g.txt_b(l, n, x as f32, (y + g.p(13.0)) as f32, 16.0, t.texto); y += g.p(30.0); }
            for c in v {
                y = match c {
                    Cosa::Temas => self.pintar_temas(l, g, x, y, w) + g.p(14.0),
                    Cosa::Fotos => self.pintar_fotos(l, g, x, y, w) + g.p(14.0),
                    c => self.pintar_fila(l, g, *c, x, y, w),
                };
            }
            y += g.p(18.0);
        }
        if self.ajustes == ACERCA && self.hoja.busca.trim().is_empty() { y = self.pintar_acerca(l, g, x, y, w); }
        self.hoja.max = ((y - arriba + g.p(30.0)) - zh).max(0) as f32;
        // Al agrandar la ventana o cerrar una lista puede sobrar desplazamiento.
        if self.hoja.desliza > self.hoja.max { self.hoja.desliza = self.hoja.max; self.repintar(); }
        if self.hoja.max > 0.0 {
            let alto = (zh as f32 * zh as f32 / (zh as f32 + self.hoja.max)).max(g.p(30.0) as f32);
            let py = zy as f32 + (zh as f32 - alto) * self.hoja.desliza / self.hoja.max;
            l.redondo(zx + zw - g.p(7.0), py as i32 + g.p(2.0), g.p(4.0), alto as i32 - g.p(4.0), 2.0 * g.s, t.activo, 255);
        }
        l.clip = clip;
        // Lo que quedó fuera de la vista no recibe clics: arriba están las pestañas.
        for (r, _) in &mut g.zonas[desde..] {
            let (a, b) = (r.1.max(zy), (r.1 + r.3).min(zy + zh));
            *r = if b > a { (r.0, a, r.2, b - a) } else { (0, 0, 0, 0) };
        }
    }

    fn pintar_secciones(&mut self, l: &mut Lienzo, g: &mut Grafico, z: Rect, angosta: bool) {
        let t = g.t;
        let (x, y0, w, h) = z;
        l.barra(x, y0, w, h, t.barra);
        l.rect(x + w - 1, y0, 1, h, t.linea);
        let m = g.p(10.0);
        let (bx, an, hf) = (x + m, w - 2 * m, g.p(32.0));
        let base = |g: &Grafico, y: i32| (y + hf / 2) as f32 + 4.4 * g.s;
        let mut y = y0 + g.p(12.0);
        let foco = self.campo == Campo::Ajustes;
        let en = g.zona((bx, y, an, hf), Accion::BuscaAjustes);
        l.redondo(bx, y, an, hf, 7.0 * g.s, t.fondo, 255);
        l.borde(bx, y, an, hf, 7.0 * g.s, if foco { t.acento } else if en { t.activo } else { t.linea }, 255);
        g.icono(l, Icono::Buscar, (bx + g.p(16.0)) as f32, (y + hf / 2) as f32, 13.0, if self.hoja.busca.is_empty() { t.tenue } else { t.acento });
        if !angosta {
            let tx = (bx + g.p(30.0)) as f32;
            let max = (an - g.p(40.0)) as f32;
            if self.hoja.busca.is_empty() && !foco { g.txt(l, "Buscar un ajuste", tx, base(g, y), 12.5, t.apagado); }
            else {
                let q = self.hoja.busca.clone();
                let fin = g.ancho(&q, 12.5).min(max);
                g.txt_max(l, &q, tx, base(g, y), 12.5, max, t.texto);
                if foco { l.rect((tx + fin + 1.0) as i32, y + g.p(8.0), g.p(1.0).max(1), hf - g.p(16.0), t.acento); }
            }
        }
        y += hf + g.p(12.0);
        let buscando = !self.hoja.busca.trim().is_empty();
        for (i, (n, _)) in SECCIONES.iter().enumerate() {
            if i == ATAJOS as usize { l.rect(bx + g.p(4.0), y + g.p(6.0), an - g.p(8.0), 1, t.linea); y += g.p(13.0); }
            let act = !buscando && self.ajustes == i as u8;
            let en = g.zona((bx, y, an, hf), Accion::Ajustes(i as u8));
            if act || en { l.redondo(bx, y, an, hf, 7.0 * g.s, if act { t.activo } else { t.sobre }, 255); }
            let c = if act || en { t.texto } else { t.tenue };
            g.icono(l, ICONOS[i], (bx + g.p(16.0)) as f32, (y + hf / 2) as f32, 15.0, if act { t.acento } else { c });
            if !angosta { g.txt(l, n, (bx + g.p(32.0)) as f32, base(g, y), 13.0, c); }
            y += hf + g.p(2.0);
        }
        // Abajo, el archivo: si no cabe, también está en «Acerca de».
        for (i, (ic, q, a)) in [(Icono::Codigo, "Abrir config.toml", Accion::AbrirConfig), (Icono::Enchufe, "Conectar agentes", Accion::Conectar(crate::conectar::Toca::Pagina))].into_iter().enumerate() {
            let yb = y0 + h - hf - g.p(12.0) - i as i32 * (hf + g.p(6.0));
            if yb <= y { break; }
            let en = g.zona((bx, yb, an, hf), a);
            if en { l.redondo(bx, yb, an, hf, 7.0 * g.s, t.sobre, 255); }
            l.borde(bx, yb, an, hf, 7.0 * g.s, t.linea, 255);
            let c = if en { t.texto } else { t.tenue };
            g.icono(l, ic, (bx + g.p(16.0)) as f32, (yb + hf / 2) as f32, 15.0, c);
            if !angosta { g.txt(l, q, (bx + g.p(32.0)) as f32, base(g, yb), 12.5, c); }
        }
    }

    fn pintar_errores(&mut self, l: &mut Lienzo, g: &mut Grafico, x: i32, y: i32, w: i32) -> i32 {
        let t = g.t;
        let v: Vec<_> = self.cfg.errores.iter().take(6).cloned().collect();
        let h = g.p(40.0) + v.len() as i32 * g.p(18.0);
        l.redondo(x, y, w, h, 9.0 * g.s, crate::lienzo::mezclar(t.fondo, t.rojo, 28), 255);
        l.borde(x, y, w, h, 9.0 * g.s, crate::lienzo::mezclar(t.fondo, t.rojo, 110), 255);
        let tx = (x + g.p(16.0)) as f32;
        g.txt_b(l, "Hay algo que no se entiende en config.toml", tx, (y + g.p(22.0)) as f32, 12.5, t.texto);
        for (i, (n, m)) in v.iter().enumerate() {
            let s = if *n > 0 { format!("Línea {n}: {m}") } else { m.clone() };
            g.txt_max(l, &s, tx, (y + g.p(42.0) + i as i32 * g.p(18.0)) as f32, 12.0, (w - g.p(32.0)) as f32, t.tenue);
        }
        y + h + g.p(20.0)
    }

    fn pintar_fila(&mut self, l: &mut Lienzo, g: &mut Grafico, c: Cosa, x: i32, y: i32, w: i32) -> i32 {
        let t = g.t;
        let o = match c {
            Cosa::Atajo(k) => { let h = g.p(40.0); self.pintar_atajo(l, g, k, (x, y, w, h)); l.rect(x, y + h - 1, w, 1, t.linea); return y + h; }
            Cosa::Op(o) => o,
            _ => return y,
        };
        let h = g.p(54.0);
        self.pintar_opcion(l, g, o, (x, y, w, h));
        if o.clave == "mod_colores" { return if self.cfg.mod_lectura { self.pintar_colores(l, g, o, x, y + h, w) + g.p(14.0) } else { y + h }; }
        if o.clave == "dictado_modelo" { return self.pintar_modelo(l, g, x, y + h, w) + g.p(14.0); }
        if o.clave == "dictado_pulir" && self.cfg.dictado_pulir { return self.pintar_ajustes_pulir(l, g, x, y + h, w) + g.p(8.0); }
        if self.hoja.abierta != Some(o.clave) { return y + h; }
        let ver: Vec<String> = if o.clave == "dictado_idioma" { self.hoja.lista.iter().map(|i| crate::dictado::nombre(i).into()).collect() } else { self.hoja.lista.clone() };
        let (f, alto) = flujo(g, &ver, w);
        let act = match self.cfg.dato(o.clave) { Some(Dato::Txt(s)) => s.to_string(), _ => String::new() };
        for ((s, nom), (fx, fy, an)) in self.hoja.lista.iter().zip(&ver).zip(&f) {
            let r = (x + fx, y + h + fy, *an, g.p(28.0));
            // Una lista de letras puede ser larga: lo que no se ve, no se dibuja.
            if r.1 + r.3 < l.clip.1 || r.1 > l.clip.3 { continue; }
            let (en, si) = (g.zona(r, Accion::ValorOpcion(o.clave, s.clone())), *s == act);
            l.redondo(r.0, r.1, r.2, r.3, 6.0 * g.s, if en { t.activo } else { t.sobre }, 255);
            if si { l.borde(r.0, r.1, r.2, r.3, 6.0 * g.s, t.acento, 255); }
            g.txt_max(l, nom, (r.0 + g.p(11.0)) as f32, (r.1 + r.3 / 2) as f32 + 4.2 * g.s, 12.0, (r.2 - g.p(14.0)) as f32, if si || en { t.texto } else { t.tenue });
        }
        y + h + alto + g.p(14.0)
    }

    /// Un trozo de terminal con la letra, el tamaño, el cursor y el fondo de ahora.
    fn pintar_muestra(&mut self, l: &mut Lienzo, g: &mut Grafico, x: i32, y: i32, w: i32) -> i32 {
        let t = g.t;
        let (cw, ch, cb) = g.celda;
        let m = g.p(16.0);
        let h = ch * 4 + 2 * m;
        let clip = l.recortar(x, y, w, h);
        let px = g.px;
        let (tx, mut b) = ((x + m) as f32, (y + m + cb) as f32);
        let mut linea = |g: &mut Grafico, l: &mut Lienzo, v: &[(&str, u32)]| { let mut e = tx; for (s, c) in v { e = g.fuentes.texto(l, MONO, px, s, e, b, *c); } b += ch as f32; e };
        linea(g, l, &[("~/proyectos/tienda", t.tenue)]);
        linea(g, l, &[("❯ ", t.acento), ("git status", t.texto)]);
        linea(g, l, &[("En la rama ", t.texto), ("main", t.verde), (", 2 archivos con cambios: ", t.texto), ("carrito.ts", t.rojo)]);
        let e = linea(g, l, &[("❯ ", t.acento)]) as i32;
        let yy = y + m + 3 * ch;
        match self.cfg.cursor.as_str() { "bloque" => l.rect(e, yy, cw, ch, t.acento), "linea" => l.rect(e, yy + ch - g.p(2.0), cw, g.p(2.0), t.acento), _ => l.rect(e, yy, g.p(2.0), ch, t.acento) }
        l.clip = clip;
        l.borde(x, y, w, h, 9.0 * g.s, t.activo, 255);
        y + h
    }

    /// Cómo se verá Claude Code con los colores elegidos, o con los que se señalan.
    fn pintar_colores(&mut self, l: &mut Lienzo, g: &mut Grafico, o: &Opcion, x: i32, y: i32, w: i32) -> i32 {
        let t = g.t;
        let Tipo::Elige(v) = &o.tipo else { return y };
        let Some((k, nombre)) = self.hoja.mira.and_then(|i| v.get(i)).or_else(|| v.iter().find(|q| q.0 == self.cfg.mod_colores)) else { return y };
        // Sobre un fondo claro se da por hecho que Claude Code también está en claro.
        let claro = [16, 8, 0].iter().map(|b| t.fondo >> b & 255).sum::<u32>() > 3 * 128;
        let Some(c) = crate::mods::paleta(k, claro) else { return y };
        let (ch, cb, px) = (g.celda.1, g.celda.2, g.px);
        let m = g.p(16.0);
        const N: u8 = MONO + 1;
        let raya = "─".repeat(((w - 2 * m) / g.celda.0.max(1)).max(1) as usize);
        let lineas: [&[(&str, u32, u8)]; 10] = [
            &[("● Correr las pruebas…", c.haciendo, MONO)],
            &[("    npm test -- carrito", c.orden, MONO)],
            &[(&raya, c.orden, MONO)],
            &[("● ", c.titulo, MONO), ("El carrito ya suma bien", c.titulo, N)],
            &[],
            &[("  El fallo estaba en ", c.texto, MONO), ("el descuento", c.fuerte, N), (", que se aplicaba dos veces.", c.texto, MONO)],
            &[],
            &[("  • ", c.marca, MONO), ("Cambié: ", c.fuerte, N), ("src/carrito.ts", c.codigo, MONO), (" y su prueba", c.texto, MONO)],
            &[("  • ", c.marca, MONO), ("Para verlo: ", c.fuerte, N), ("npm run dev", c.codigo, MONO)],
            &[("  1. ", c.marca, MONO), ("Abre la tienda y agrega dos productos", c.texto, MONO)],
        ];
        let h = ch * lineas.len() as i32 + 2 * m;
        l.redondo(x, y, w, h, 9.0 * g.s, t.fondo, 255);
        let clip = l.recortar(x, y, w - m, h);
        for (i, v) in lineas.iter().enumerate() {
            let mut e = (x + m) as f32;
            for (s, color, cara) in *v { e = g.fuentes.texto(l, *cara, px, s, e, (y + m + cb + i as i32 * ch) as f32, *color); }
        }
        l.clip = clip;
        l.borde(x, y, w, h, 9.0 * g.s, t.activo, 255);
        // Con un tema claro todas se ven igual: se dice, para que no parezca que no cambia.
        let pie = if claro { "Con tema claro, una sola paleta" } else { nombre };
        g.der(l, pie, (x + w - m) as f32, (y + g.p(22.0)) as f32, 11.5, t.tenue);
        y + h
    }

    /// Miniatura de una foto; si aún no está, la pide.
    fn mini(&mut self, p: &Path) -> Option<Arc<Vec<u32>>> {
        if let Some(m) = self.mural.minis.get(p) { return m.clone(); }
        self.mural.minis.insert(p.into(), None);
        let (px, p) = (self.proxy.clone(), p.to_path_buf());
        std::thread::spawn(move || { let v = crate::mural::mini(&p); crate::sistema::soltar_memoria(); let _ = px.send_event(Aviso::Mini(p, v)); });
        None
    }
    fn pintar_fotos(&mut self, l: &mut Lienzo, g: &mut Grafico, x: i32, y: i32, w: i32) -> i32 {
        let t = g.t;
        let actual = self.ruta_foto(crate::tema::actual().foto);
        let mut v: Vec<PathBuf> = self.temas.iter().filter_map(|t| t.1.foto).map(|f| f.0.into()).chain(crate::mural::propias()).collect();
        v.sort();
        v.dedup();
        if let Some(a) = actual.as_ref().filter(|a| !v.contains(a)) { v.insert(0, a.clone()); }
        let sep = g.p(10.0);
        let n = (w / g.p(170.0)).max(2);
        let cw = (w - sep * (n - 1)) / n;
        let ch = cw * 9 / 16;
        let r = 8.0 * g.s;
        let total = v.len() as i32 + 2;
        for i in 0..total {
            let (cx, cy) = (x + (i % n) * (cw + sep), y + (i / n) * (ch + sep));
            if cy + ch < l.clip.1 || cy > l.clip.3 { continue; }
            let (a, act) = match i { 0 => (Accion::ElegirFoto, false), 1 => (Accion::Fondo("ninguno".into()), actual.is_none()), i => { let p = &v[i as usize - 2]; (Accion::Fondo(p.to_string_lossy().into_owned()), actual.as_ref() == Some(p)) } };
            let en = g.zona((cx, cy, cw, ch), a);
            if i < 2 {
                l.redondo(cx, cy, cw, ch, r, if i == 1 { t.fondo } else if en { t.activo } else { t.sobre }, 255);
                let c = if en || act { t.texto } else { t.tenue };
                g.icono(l, if i == 0 { Icono::Mas } else { Icono::Cerrar }, (cx + cw / 2) as f32, (cy + ch / 2 - g.p(9.0)) as f32, 18.0, c);
                let s = if i == 0 { "Elegir una foto" } else { "Sin foto" };
                let an = g.ancho(s, 12.0);
                g.txt(l, s, cx as f32 + (cw as f32 - an) / 2.0, (cy + ch / 2 + g.p(17.0)) as f32, 12.0, c);
            } else {
                l.redondo(cx, cy, cw, ch, r, t.sobre, 255);
                match self.mini(&v[i as usize - 2]) {
                    Some(m) if m.is_empty() => { g.txt_max(l, "No se pudo abrir", (cx + g.p(12.0)) as f32, (cy + ch / 2) as f32, 11.5, (cw - g.p(20.0)) as f32, t.tenue); }
                    Some(m) => l.mini(cx, cy, cw, ch, r, &m),
                    None => {}
                }
            }
            l.borde(cx, cy, cw, ch, r, if act { t.acento } else if en { t.tenue } else { t.linea }, 255);
            if act { l.borde(cx + 1, cy + 1, cw - 2, ch - 2, 7.0 * g.s, t.acento, 255); }
        }
        let mut y = y + (total + n - 1) / n * (ch + sep) - sep;
        if let Some(e) = self.mural.error.clone() { y += g.p(24.0); g.txt_max(l, &e, x as f32, y as f32, 12.0, w as f32, t.rojo); }
        y
    }

    fn pintar_opcion(&mut self, l: &mut Lienzo, g: &mut Grafico, o: &'static Opcion, r: Rect) {
        let t = g.t;
        let (x, y, w, h) = r;
        let m = 0;
        let (cy, hb) = (y + h / 2, g.p(28.0));
        let by = cy - hb / 2;
        let k = o.clave;
        let Some(d) = self.cfg.dato(k) else { return };
        // El control va a la derecha; `iz` es donde empieza.
        let mut iz = x + w - m;
        match (&o.tipo, d) {
            (Tipo::Si, Dato::Si(b)) => { iz -= g.p(32.0); g.interruptor(l, iz, cy - g.p(9.0), *b, Accion::Opcion(k, 0)); }
            (Tipo::Num { min, max, unidad, .. }, Dato::Num(n)) => {
                let an = g.p(124.0);
                iz -= an;
                l.redondo(iz, by, an, hb, 7.0 * g.s, t.sobre, 255);
                let s = format!("{n}{unidad}");
                let a = g.ancho(&s, 12.5);
                g.txt(l, &s, iz as f32 + (an as f32 - a) / 2.0, cy as f32 + 4.4 * g.s, 12.5, t.texto);
                if n > min { g.boton(l, Icono::Minimizar, (iz, by, hb, hb), 13.0, false, Accion::Opcion(k, -1)); }
                if n < max { g.boton(l, Icono::Mas, (iz + an - hb, by, hb, hb), 13.0, false, Accion::Opcion(k, 1)); }
            }
            (Tipo::Riel { min, max, unidad }, Dato::Num(n)) => {
                let (an, rx) = (g.p(180.0), iz - g.p(52.0) - g.p(180.0));
                g.der(l, &format!("{n}{unidad}"), iz as f32, cy as f32 + 4.4 * g.s, 12.5, t.texto);
                let en = g.zona((rx - g.p(8.0), by, an + g.p(16.0), hb), Accion::Riel(k, rx, an));
                let q = ((n - min) / (max - min) * an as f32) as i32;
                l.redondo(rx, cy - g.p(2.0), an, g.p(4.0), 2.0 * g.s, t.activo, 255);
                l.redondo(rx, cy - g.p(2.0), q, g.p(4.0), 2.0 * g.s, t.acento, 255);
                l.circulo((rx + q) as f32, cy as f32, if en { 8.0 } else { 7.0 } * g.s, t.texto);
                iz = rx - g.p(8.0);
            }
            (Tipo::Elige(v), Dato::Txt(s)) => {
                let an: Vec<i32> = v.iter().map(|x| g.ancho(x.1, 12.0) as i32 + g.p(22.0)).collect();
                let todo = an.iter().sum::<i32>() + g.p(4.0);
                iz -= todo;
                l.redondo(iz, by, todo, hb, 7.0 * g.s, t.sobre, 255);
                let mut bx = iz + g.p(2.0);
                if k == "mod_colores" { self.hoja.mira = None; }
                for (i, (val, nom)) in v.iter().enumerate() {
                    let en = g.zona((bx, by, an[i], hb), Accion::Opcion(k, i as i32));
                    if en && k == "mod_colores" { self.hoja.mira = Some(i); }
                    let act = *val == s;
                    if act { l.redondo(bx, by + g.p(2.0), an[i], hb - g.p(4.0), 5.5 * g.s, crate::lienzo::mezclar(t.fondo, t.texto, 52), 255); }
                    g.txt(l, nom, (bx + g.p(11.0)) as f32, cy as f32 + 4.2 * g.s, 12.0, if act || en { t.texto } else { t.tenue });
                    bx += an[i];
                }
            }
            (Tipo::Modelo, _) => iz = self.pintar_importar(l, g, iz, by, hb),
            (q, Dato::Txt(s)) => {
                let c = matches!(q, Tipo::Carpeta);
                let s = &if c { crate::memoria::donde(s) } else if matches!(q, Tipo::Idioma) { crate::dictado::nombre(s).into() } else { s.to_string() };
                let an = (g.ancho(s, 12.5) as i32 + g.p(40.0)).min(w / 2);
                iz -= an;
                let en = g.zona((iz, by, an, hb), Accion::AbrirOpcion(k));
                let ab = self.hoja.abierta == Some(k);
                l.redondo(iz, by, an, hb, 7.0 * g.s, if en || ab { t.activo } else { t.sobre }, 255);
                g.txt_max(l, s, (iz + g.p(12.0)) as f32, cy as f32 + 4.4 * g.s, 12.5, (an - g.p(36.0)) as f32, t.texto);
                g.icono(l, if c { Icono::Carpeta } else { Icono::Abajo }, (iz + an - g.p(14.0)) as f32, cy as f32, 12.0, t.tenue);
            }
            _ => {}
        }
        if self.cfg.escrito(k) != fabrica().escrito(k) {
            iz -= hb + g.p(4.0);
            g.boton(l, Icono::Restablecer, (iz, by, hb, hb), 13.0, false, Accion::RestablecerOpcion(k));
        }
        let max = (iz - x - m - g.p(12.0)) as f32;
        g.txt_max(l, o.nombre, (x + m) as f32, (y + g.p(22.0)) as f32, 13.5, max, t.texto);
        g.txt_max(l, o.detalle, (x + m) as f32, (y + g.p(40.0)) as f32, 12.0, max, t.tenue);
    }

    fn pintar_atajo(&mut self, l: &mut Lienzo, g: &mut Grafico, i: usize, r: Rect) {
        let t = g.t;
        let (x, y, w, h) = r;
        let a = &atajos::TODOS[i];
        let b = (y + h / 2) as f32 + 4.4 * g.s;
        let graba = self.grabando == Some(i);
        let c = &self.cfg.atajos.0[i];
        let choca = !c.is_empty() && self.cfg.atajos.0.iter().filter(|x| *x == c).count() > 1;
        let s = if graba { "Presiona…".into() } else if c.is_empty() { "Sin atajo".into() } else { atajos::bonito(c) };
        let (an, q) = (g.ancho(&s, 11.5) as i32 + g.p(18.0), g.p(24.0));
        let z = (x + w - an, y + (h - q) / 2, an, q);
        let en = g.zona(z, Accion::CambiarAtajo(i));
        l.redondo(z.0, z.1, z.2, z.3, 5.0 * g.s, if en || graba { t.activo } else { t.sobre }, 255);
        l.borde(z.0, z.1, z.2, z.3, 5.0 * g.s, if graba { t.acento } else if choca { t.rojo } else { t.linea }, 255);
        g.txt(l, &s, (z.0 + g.p(9.0)) as f32, b, 11.5, if graba { t.acento } else if choca { t.rojo } else if c.is_empty() { t.apagado } else { t.texto });
        let mut iz = z.0;
        if c != a.3 { iz -= q + g.p(4.0); g.boton(l, Icono::Restablecer, (iz, z.1, q, q), 12.0, false, Accion::RestablecerAtajo(i)); }
        if choca { iz -= g.p(8.0); iz -= g.der(l, "repetido", iz as f32, b, 11.0, t.rojo) as i32; }
        g.txt_max(l, a.2, x as f32, b, 13.0, (iz - x - g.p(12.0)) as f32, t.texto);
    }

    fn pintar_temas(&mut self, l: &mut Lienzo, g: &mut Grafico, x: i32, y: i32, w: i32) -> i32 {
        let t = g.t;
        let sep = g.p(10.0);
        let n = (w / g.p(170.0)).max(2);
        let (cw, ch) = ((w - sep * (n - 1)) / n, g.p(84.0));
        let ahora = self.nombre_tema().to_string();
        for (i, (nom, k)) in self.temas.clone().iter().enumerate() {
            let (cx, cy) = (x + (i as i32 % n) * (cw + sep), y + (i as i32 / n) * (ch + sep));
            if cy + ch < l.clip.1 || cy > l.clip.3 { continue; }
            let act = *nom == ahora;
            let en = g.zona((cx, cy, cw, ch), Accion::Tema(i));
            l.redondo(cx, cy, cw, ch, 8.0 * g.s, k.fondo, 255);
            if let Some(m) = k.foto.and_then(|f| self.mini(Path::new(f.0))) { l.mini(cx, cy, cw, ch, 8.0 * g.s, &m); l.redondo(cx, cy, cw, ch, 8.0 * g.s, k.fondo, 150); }
            l.borde(cx, cy, cw, ch, 8.0 * g.s, if act { t.acento } else if en { t.tenue } else { t.linea }, 255);
            if act { l.borde(cx + 1, cy + 1, cw - 2, ch - 2, 7.0 * g.s, t.acento, 255); }
            // Vista previa: un prompt y su paleta.
            let (px, tx) = (11.0 * g.s, (cx + g.p(12.0)) as f32);
            let by = (cy + g.p(21.0)) as f32;
            let e = g.fuentes.texto(l, MONO, px, "❯ ", tx, by, k.acento);
            let e = g.fuentes.texto(l, MONO, px, "ls ", e, by, k.texto);
            g.fuentes.texto(l, MONO, px, "src", e, by, k.base[4]);
            for c in 0..7 { l.redondo(cx + g.p(12.0) + c * g.p(15.0), cy + g.p(32.0), g.p(11.0), g.p(11.0), 3.0 * g.s, k.base[c as usize + 1], 255); }
            g.txt_max(l, nom, tx, (cy + ch - g.p(12.0)) as f32, 11.5, (cw - g.p(24.0)) as f32, k.tenue);
        }
        let filas = (self.temas.len() as i32 + n - 1) / n;
        y + filas * (ch + sep) - sep
    }

    fn pintar_acerca(&mut self, l: &mut Lienzo, g: &mut Grafico, x: i32, y: i32, w: i32) -> i32 {
        let t = g.t;
        let c = |p: std::path::PathBuf| match p.strip_prefix(config::home()) { Ok(r) => format!("~{}{}", std::path::MAIN_SEPARATOR, r.display()), Err(_) => p.display().to_string() };
        let v = [("Versión", env!("CARGO_PKG_VERSION").to_string()), ("Configuración", c(config::ruta())), ("Temas propios", c(crate::tema::dir_temas())), ("Historial y pestañas", c(config::dir_estado())), ("Privacidad", "Sin cuenta, sin nube y sin telemetría".into())];
        let hf = g.p(42.0);
        let h = hf * v.len() as i32;
        for (i, (a, b)) in v.iter().enumerate() {
            let yy = y + i as i32 * hf;
            l.rect(x, yy + hf - 1, w, 1, t.linea);
            let by = (yy + hf / 2) as f32 + 4.4 * g.s;
            let fin = g.txt(l, a, x as f32, by, 13.0, t.texto);
            let (der, an) = ((x + w) as f32, g.ancho(b, 12.5));
            let bx = (der - an).max(fin + 16.0 * g.s);
            g.txt_max(l, b, bx, by, 12.5, der - bx + 1.0, t.tenue);
        }
        let (yb, hb) = (y + h + g.p(16.0), g.p(30.0));
        let an = g.ancho("Abrir config.toml", 12.5) as i32 + g.p(28.0);
        let en = g.zona((x, yb, an, hb), Accion::AbrirConfig);
        l.redondo(x, yb, an, hb, 7.0 * g.s, if en { t.activo } else { t.sobre }, 255);
        l.borde(x, yb, an, hb, 7.0 * g.s, t.linea, 255);
        g.txt(l, "Abrir config.toml", (x + g.p(14.0)) as f32, (yb + hb / 2) as f32 + 4.4 * g.s, 12.5, t.texto);
        let x2 = x + an + g.p(8.0);
        let an = g.ancho("Ver la bienvenida", 12.5) as i32 + g.p(28.0);
        let en = g.zona((x2, yb, an, hb), Accion::Bienvenida(crate::bienvenida::Toca::Pagina(0)));
        l.redondo(x2, yb, an, hb, 7.0 * g.s, if en { t.activo } else { t.sobre }, 255);
        l.borde(x2, yb, an, hb, 7.0 * g.s, t.linea, 255);
        g.txt(l, "Ver la bienvenida", (x2 + g.p(14.0)) as f32, (yb + hb / 2) as f32 + 4.4 * g.s, 12.5, t.texto);
        yb + hb
    }
}
