//! La ventana del Baúl: crear la clave maestra, abrirlo, y ver o editar lo guardado. El cifrado está en `boveda.rs`.
use crate::agentes::AGENTES;
use crate::app::{Accion, App, Rect, corta};
use crate::avisos::Tipo as TipoAviso;
use crate::boveda::{self, Boveda, Fallo, Ficha, MINIMO, Secreto, Tipo, sumar};
use crate::fuentes::MONO;
use crate::iconos::Icono;
use crate::interfaz::{Grafico, contraste};
use crate::lienzo::{Lienzo, mezclar};
use crate::pedidos::{self, Pedido, Que, Respuesta, claro};
use crate::terminal::Aviso;
use std::time::{Duration, Instant, SystemTime};
use winit::keyboard::{Key, NamedKey};
use zeroize::{Zeroize, Zeroizing};

/// Cuánto dura en el portapapeles una contraseña copiada.
const COPIADA: Duration = Duration::from_secs(30);
/// Cuánto vale un permiso «por un rato».
const RATO: Duration = Duration::from_secs(15 * 60);
/// Un clic que ya iba en camino cuando apareció el pedido no cuenta como respuesta.
const CALMA: Duration = Duration::from_millis(700);
/// Lo más largo que se acepta en un campo.
const LARGO: usize = 8192;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Hoja { #[default] Entrar, Crear, Cambiar, Lista, Ficha }
/// Lo que se puede tocar en la ventana. Nunca lleva secretos: las acciones se comparan y se imprimen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Toca { Ver, Salir, Echar, Campo(usize), Ojo, Aceptar, Volver, Nueva(Tipo), Abrir(usize), Usuario(usize), Secreto(usize), Borrar, Inventar, Cambiar, Pedido(u64, Dar), Registro, Instrucciones }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dar { No, Una, Rato, Abrir }

/// Un pedido que espera tu respuesta. `quien`: el agente, o la shell si lo pidió otro programa.
struct Espera { p: Pedido, panel: u32, agente: Option<u8>, quien: i32, titulo: String }
impl Espera { fn nombre(&self) -> &'static str { self.agente.map_or("Un comando", |a| AGENTES[a as usize].nombre) } }
/// Usar una llave sin volver a preguntar, solo para quien la pidió.
struct Permiso { quien: i32, nombre: String, hasta: Instant }

#[derive(Default)]
pub struct Baul {
    pub visible: bool,
    boveda: Option<Boveda>,
    hoja: Hoja,
    /// Lo escrito en cada campo de la hoja; en la lista, el buscador.
    campos: Vec<Secreto>,
    foco: usize,
    /// Se ven las letras de los campos ocultos.
    ojo: bool,
    tipo: Option<Tipo>,
    editando: Option<usize>,
    seguro: bool,
    desliza: i32,
    /// Mensaje de abajo y si es un error.
    nota: (String, bool),
    /// Se está probando una clave; `turno` descarta la respuesta de una ventana ya cerrada.
    ocupado: bool,
    turno: u64,
    /// Cuándo se cierra solo: el reloj del programa y el de la pared, que sí avanza con el equipo suspendido.
    vence: Option<(Instant, SystemTime)>,
    copiado: Option<(Secreto, Instant)>,
    esperan: Vec<Espera>,
    permisos: Vec<Permiso>,
    /// El pedido que está en pantalla y desde cuándo.
    mostrado: Option<(u64, Instant)>,
    /// Se abrió para responder un pedido: al terminar vuelve a él.
    por_pedido: bool,
}
impl Baul {
    pub fn abierto(&self) -> bool { self.boveda.is_some() }
    pub fn hay_pedidos(&self) -> bool { !self.esperan.is_empty() }
    /// Próxima vez que hay algo que hacer: cerrarse o limpiar el portapapeles.
    pub fn proxima(&self) -> Option<Instant> { [self.vence.map(|v| v.0), self.copiado.as_ref().map(|c| c.1)].into_iter().flatten().min() }
    fn vencido(&self) -> bool { self.vence.is_some_and(|(a, b)| Instant::now() >= a || SystemTime::now() >= b) }
    fn poner(&mut self, h: Hoja, campos: Vec<Secreto>) {
        self.hoja = h;
        self.campos = campos;
        (self.foco, self.ojo, self.seguro, self.desliza) = (0, false, false, 0);
        self.nota = Default::default();
    }
    fn vacios(&mut self, h: Hoja, n: usize) { self.poner(h, vec![Secreto::default(); n]); }
    fn error(&mut self, s: impl Into<String>) { self.nota = (s.into(), true); }
    /// Título, pista y si se oculta, para cada campo.
    fn rotulos(&self) -> &'static [(&'static str, &'static str, bool)] {
        match (self.hoja, self.tipo) {
            (Hoja::Entrar, _) => &[("Clave maestra", "Escríbela para abrirlo", true)],
            (Hoja::Crear, _) => &[("Clave maestra", "Al menos 10 caracteres; una frase es más fácil de recordar", true), ("Repítela", "", true)],
            (Hoja::Cambiar, _) => &[("Clave actual", "", true), ("Clave nueva", "Al menos 10 caracteres", true), ("Repítela", "", true)],
            (Hoja::Lista, _) => &[("", "Buscar", false)],
            (Hoja::Ficha, Some(Tipo::Llave)) => &[("Nombre", "groq", false), ("Variable", "Vacía, sale del nombre: GROQ_API_KEY", false), ("API key", "Pégala aquí", true)],
            (Hoja::Ficha, _) => &[("Nombre", "lata-admin", false), ("Sitio", "lata.com", false), ("Usuario", "tu correo o usuario", false), ("Contraseña", "", true)],
        }
    }
    fn visibles(&self) -> Vec<usize> {
        let (Some(b), Some(q)) = (&self.boveda, self.campos.first()) else { return vec![] };
        let q = q.to_lowercase();
        let mut v: Vec<usize> = b.fichas.iter().enumerate().filter(|(_, f)| f.nombre.contains(&q) || f.lugar.to_lowercase().contains(&q) || f.usuario.to_lowercase().contains(&q)).map(|x| x.0).collect();
        v.sort_by(|a, b_| b.fichas[*a].nombre.cmp(&b.fichas[*b_].nombre));
        v
    }
}

impl App {
    pub fn ver_baul(&mut self) {
        self.menu = None;
        self.puertos.abierto = false;
        self.vigilar_baul();
        self.baul.visible = true;
        self.baul.por_pedido = false;
        if self.baul.abierto() { self.usar_baul(); self.baul.vacios(Hoja::Lista, 1); }
        // Solo se ofrece crear uno si de verdad no hay archivo.
        else if matches!(std::fs::symlink_metadata(boveda::ruta()), Err(e) if e.kind() == std::io::ErrorKind::NotFound) { self.baul.vacios(Hoja::Crear, 2); }
        else { self.baul.vacios(Hoja::Entrar, 1); }
        self.repintar();
    }
    fn esconder_baul(&mut self) {
        self.baul.visible = false;
        self.baul.turno += 1;
        self.baul.ocupado = false;
        self.baul.vacios(Hoja::Entrar, 0);
        self.repintar();
    }
    /// Lo cierra con llave: suelta la clave y las fichas, que se borran de la memoria.
    pub fn echar_llave(&mut self) {
        self.baul.boveda = None;
        self.baul.vence = None;
        self.baul.permisos.clear();
        crate::sistema::reservado(false);
        if self.baul.visible && !self.baul.ocupado { self.baul.vacios(Hoja::Entrar, 1); }
        self.repintar();
    }
    /// Cada uso tuyo aplaza el cierre automático; los de los agentes no. Nunca se cierra antes de que venza un permiso.
    fn usar_baul(&mut self) {
        let ahora = Instant::now();
        let t = self.baul.permisos.iter().map(|p| p.hasta.saturating_duration_since(ahora)).fold(Duration::from_secs_f32(self.cfg.baul_minutos * 60.0), Duration::max);
        if self.baul.abierto() { self.baul.vence = Some((Instant::now() + t, SystemTime::now() + t)); }
    }
    /// Lo cierra si ya pasó su tiempo y limpia lo copiado.
    pub fn vigilar_baul(&mut self) {
        if self.baul.vencido() { self.echar_llave(); }
        if self.baul.copiado.as_ref().is_some_and(|c| c.1 <= Instant::now()) { self.olvidar_copiado(); }
    }
    /// Vacía el portapapeles, si todavía tiene lo que copiamos.
    pub fn olvidar_copiado(&mut self) {
        let Some((s, _)) = self.baul.copiado.take() else { return };
        let Some(c) = &mut self.portapapeles else { return };
        if c.get_contents().is_ok_and(|t| Zeroizing::new(t) == s) { let _ = c.set_contents(String::new()); }
    }
    fn copiar_secreto(&mut self, s: Secreto, que: &str) {
        self.copiar(s.to_string());
        self.baul.copiado = Some((s, Instant::now() + COPIADA));
        self.baul.nota = (format!("{que}: se borra del portapapeles en {} s", COPIADA.as_secs()), false);
    }

    /// Argon2 tarda a propósito: se calcula en otro hilo para no congelar la ventana.
    fn probar_clave(&mut self, f: impl FnOnce() -> Result<Boveda, Fallo> + Send + 'static) {
        self.baul.ocupado = true;
        self.baul.turno += 1;
        let (n, p) = (self.baul.turno, self.proxy.clone());
        // Mientras se calcula, la clave ya está en memoria.
        crate::sistema::reservado(true);
        if std::thread::Builder::new().name("baul".into()).spawn(move || { let _ = p.send_event(Aviso::Baul(n, Box::new(f()))); }).is_err() { self.llega_baul(n, Err(Fallo::Memoria)); }
    }
    pub fn llega_baul(&mut self, turno: u64, r: Result<Boveda, Fallo>) {
        if turno != self.baul.turno { if !self.baul.abierto() { crate::sistema::reservado(false); } return; }
        self.baul.ocupado = false;
        match r {
            Ok(b) => {
                let nota = match self.baul.hoja { Hoja::Crear => "Listo. Si olvidas la clave maestra, no hay forma de recuperarlo", Hoja::Cambiar => "Clave maestra cambiada", _ => "" };
                self.baul.boveda = Some(b);
                self.usar_baul();
                self.baul.vacios(Hoja::Lista, 1);
                self.baul.nota = (nota.into(), false);
                self.repasar_pedidos();
                if self.baul.por_pedido && self.baul.hay_pedidos() { self.esconder_baul(); }
            }
            Err(e) => {
                if !self.baul.abierto() { crate::sistema::reservado(false); }
                if let Some(c) = self.baul.campos.first_mut() { c.zeroize(); }
                self.baul.foco = 0;
                self.baul.error(e.texto());
            }
        }
        self.repintar();
    }
    fn aceptar_baul(&mut self) {
        if self.baul.ocupado { return; }
        let c = self.baul.campos.clone();
        let nueva = |a: &Secreto, b: &Secreto| if a.chars().count() < MINIMO { Some("Usa al menos 10 caracteres") } else if a != b { Some("Las dos claves no son iguales") } else { None };
        match self.baul.hoja {
            Hoja::Entrar if c[0].is_empty() => {}
            Hoja::Entrar => self.probar_clave(move || Boveda::abrir(&boveda::ruta(), &c[0])),
            Hoja::Crear => match nueva(&c[0], &c[1]) { Some(e) => self.baul.error(e), None => self.probar_clave(move || Boveda::crear(&boveda::ruta(), &c[0])) },
            Hoja::Cambiar => match nueva(&c[1], &c[2]) {
                Some(e) => self.baul.error(e),
                // Abrirlo de nuevo comprueba que quien la cambia sabe la actual.
                None => self.probar_clave(move || { let mut b = Boveda::abrir(&boveda::ruta(), &c[0])?; b.cambiar_clave(&c[1])?; Ok(b) }),
            },
            Hoja::Lista => if let Some(i) = self.baul.visibles().first() { self.tocar_baul(Toca::Abrir(*i)); },
            Hoja::Ficha => self.guardar_ficha(),
        }
    }
    fn guardar_ficha(&mut self) {
        let b = &mut self.baul;
        let (Some(tipo), Some(bov)) = (b.tipo, &mut b.boveda) else { return };
        let nombre = boveda::nombre_corto(&b.campos[0]);
        let lugar = match tipo { Tipo::Cuenta => boveda::servidor(&b.campos[1]), Tipo::Llave => boveda::variable(&b.campos[1], &nombre) };
        let secreto = b.campos.last().cloned().unwrap_or_default();
        let e = if nombre.is_empty() { Some((0, "Ponle un nombre")) }
            else if bov.fichas.iter().enumerate().any(|(i, f)| f.nombre == nombre && Some(i) != b.editando) { Some((0, "Ya hay otra con ese nombre")) }
            else if lugar.is_none() { Some((1, match tipo { Tipo::Cuenta => "Escribe el sitio, por ejemplo lata.com", Tipo::Llave => "La variable solo lleva letras, números y _" })) }
            else if secreto.is_empty() { Some((b.campos.len() - 1, match tipo { Tipo::Cuenta => "Falta la contraseña", Tipo::Llave => "Falta la API key" })) }
            else { None };
        if let Some((i, e)) = e { b.foco = i; b.error(e); return; }
        let f = Ficha { tipo, nombre, lugar: lugar.unwrap_or_default(), usuario: if tipo == Tipo::Cuenta { b.campos[2].clone() } else { Default::default() }, secreto };
        let i = b.editando;
        match bov.editar(|v| match i { Some(i) => v[i] = f, None => v.push(f) }) {
            Ok(()) => { b.vacios(Hoja::Lista, 1); b.nota = ("Guardado".into(), false); }
            Err(e) => b.error(e.texto()),
        }
    }
    pub fn tocar_baul(&mut self, q: Toca) {
        self.vigilar_baul();
        self.usar_baul();
        // Si se cerró solo, los botones de la ficha que había ya no valen.
        let ficha = |a: &App, i: usize| a.baul.boveda.as_ref().and_then(|b| b.fichas.get(i)).cloned();
        if q != Toca::Borrar { self.baul.seguro = false; }
        match q {
            Toca::Ver => { if self.baul.visible { self.esconder_baul() } else { self.ver_baul() } }
            Toca::Salir => self.esconder_baul(),
            Toca::Pedido(id, d) => self.responder_pedido(id, d),
            _ if self.baul.ocupado => {}
            Toca::Registro => { self.esconder_baul(); self.ver_archivo(pedidos::registro(), None, true); }
            Toca::Instrucciones => { self.copiar(pedidos::INSTRUCCIONES.into()); self.baul.nota = ("Copiado: pégalo en tu CLAUDE.md, AGENTS.md o GEMINI.md".into(), false); }
            Toca::Echar => self.echar_llave(),
            Toca::Campo(i) => if i < self.baul.campos.len() { self.baul.foco = i },
            Toca::Ojo => self.baul.ojo = !self.baul.ojo,
            Toca::Aceptar => self.aceptar_baul(),
            Toca::Volver => if self.baul.abierto() { self.baul.vacios(Hoja::Lista, 1) },
            Toca::Cambiar => if self.baul.abierto() { self.baul.vacios(Hoja::Cambiar, 3) },
            Toca::Nueva(t) => if self.baul.abierto() { self.baul.tipo = Some(t); self.baul.editando = None; self.baul.vacios(Hoja::Ficha, if t == Tipo::Cuenta { 4 } else { 3 }); },
            Toca::Abrir(i) => if let Some(f) = ficha(self, i) {
                let mut v: Vec<Secreto> = vec![Zeroizing::new(f.nombre), Zeroizing::new(f.lugar)];
                if f.tipo == Tipo::Cuenta { v.push(f.usuario); }
                v.push(f.secreto);
                (self.baul.tipo, self.baul.editando) = (Some(f.tipo), Some(i));
                self.baul.poner(Hoja::Ficha, v);
            },
            Toca::Usuario(i) => if let Some(f) = ficha(self, i) { self.copiar(f.usuario.to_string()); self.baul.nota = ("Usuario copiado".into(), false); },
            Toca::Secreto(i) => if let Some(f) = ficha(self, i) { self.copiar_secreto(f.secreto, if f.tipo == Tipo::Cuenta { "Contraseña copiada" } else { "API key copiada" }); },
            Toca::Inventar => match boveda::inventar(24) { Ok(s) => { if let Some(c) = self.baul.campos.last_mut() { *c = s; } self.baul.ojo = true; } Err(_) => self.baul.error(Fallo::Disco.texto()) },
            Toca::Borrar if !self.baul.seguro => self.baul.seguro = true,
            Toca::Borrar => if let (Some(i), Some(b)) = (self.baul.editando, &mut self.baul.boveda) {
                match b.editar(|v| { v.remove(i); }) { Ok(()) => { self.baul.vacios(Hoja::Lista, 1); self.baul.nota = ("Borrada".into(), false); } Err(e) => self.baul.error(e.texto()) }
            },
        }
        self.repintar();
    }
    pub fn teclear_baul(&mut self, k: &Key, texto: Option<&str>, control: bool) {
        self.vigilar_baul();
        self.usar_baul();
        match k {
            Key::Named(NamedKey::Escape) => { self.tocar_baul(if matches!(self.baul.hoja, Hoja::Ficha | Hoja::Cambiar) && !self.baul.ocupado { Toca::Volver } else { Toca::Salir }); return; }
            _ if self.baul.ocupado => return,
            Key::Named(NamedKey::Enter) => { self.aceptar_baul(); self.repintar(); return; }
            _ => {}
        }
        let atras = self.mods.shift_key();
        let pega = (control && matches!(k, Key::Character(c) if c.to_lowercase() == "v")).then(|| self.portapapeles.as_mut().and_then(|c| c.get_contents().ok())).flatten().map(Zeroizing::new);
        let b = &mut self.baul;
        let n = b.campos.len();
        if n == 0 { return; }
        if matches!(k, Key::Named(NamedKey::Tab | NamedKey::ArrowDown | NamedKey::ArrowUp)) {
            b.foco = if *k == Key::Named(NamedKey::ArrowUp) || *k == Key::Named(NamedKey::Tab) && atras { (b.foco + n - 1) % n } else { (b.foco + 1) % n };
        } else {
            let c = &mut b.campos[b.foco];
            if *k == Key::Named(NamedKey::Backspace) { if control { c.zeroize(); } else { c.pop(); } }
            else if let Some(t) = pega.as_ref().map(|t| t.trim()).or(texto.filter(|_| !control)) {
                // Cortar en silencio dejaría guardada una clave que no sirve.
                if c.len() + t.len() > LARGO || t.chars().any(char::is_control) { b.error("Eso no cabe en una sola línea"); self.repintar(); return; }
                sumar(c, t);
            } else { return; }
            (b.nota, b.seguro, b.desliza) = (Default::default(), false, 0);
        }
        self.repintar();
    }
    pub fn girar_baul(&mut self, lineas: f32) { self.usar_baul(); self.baul.desliza = (self.baul.desliza - lineas.round() as i32).max(0); self.repintar(); }

    pub fn pintar_baul(&mut self, l: &mut Lienzo, g: &mut Grafico) {
        if !self.baul.visible { return; }
        let t = g.t;
        let toca = Accion::Baul;
        let rotulos = self.baul.rotulos();
        let lista = self.baul.visibles();
        let hay_registro = self.baul.hoja == Hoja::Lista && pedidos::registro().is_file();
        let b = &mut self.baul;
        l.rect_a(0, 0, l.w, l.h, 0, 130);
        g.zona((0, 0, l.w, l.h), Accion::Nada);
        let w = g.p(460.0).min(l.w - g.p(24.0));
        let (hb, paso) = (g.p(34.0), g.p(60.0));
        let intro: &[&str] = match b.hoja {
            Hoja::Crear => &["Guarda aquí tus cuentas y API keys. Todo queda cifrado en este equipo.", "Solo se abre con esta clave, y nadie puede recuperarla si la olvidas."],
            _ => &[],
        };
        let hi = if intro.is_empty() { 0 } else { intro.len() as i32 * g.p(18.0) + g.p(8.0) };
        let es_lista = b.hoja == Hoja::Lista;
        let h = if es_lista { g.p(500.0) } else { g.p(56.0) + hi + rotulos.len() as i32 * paso + g.p(66.0) }.min(l.h - g.p(24.0));
        let (x, y) = ((l.w - w) / 2, (l.h - h) / 2);
        crate::avisos::caja(l, g, (x, y, w, h));
        let m = g.p(20.0);
        let (ix, iw) = (x + m, w - 2 * m);
        let e = g.s;
        let base = move |cy: i32| cy as f32 + 4.4 * e;
        // Cabecera.
        let ty = y + g.p(28.0);
        g.icono(l, if b.boveda.is_some() { Icono::Abierto } else { Icono::Candado }, (ix + g.p(8.0)) as f32, ty as f32, 16.0, if b.boveda.is_some() { t.verde } else { t.acento });
        let tit = match (b.hoja, b.editando, b.tipo) { (Hoja::Crear, ..) => "Crea tu Baúl", (Hoja::Cambiar, ..) => "Cambiar la clave maestra", (Hoja::Ficha, None, Some(Tipo::Llave)) => "Nueva API key", (Hoja::Ficha, None, _) => "Nueva cuenta", (Hoja::Ficha, ..) => "Editar", _ => "Baúl" };
        g.txt_b(l, tit, (ix + g.p(25.0)) as f32, base(ty) + 0.6 * g.s, 15.0, t.texto);
        let q = g.p(26.0);
        let mut bx = x + w - g.p(12.0) - q;
        g.boton(l, Icono::Cerrar, (bx, ty - q / 2, q, q), 13.0, false, toca(Toca::Salir));
        if es_lista {
            for (s, a) in [("Cerrar con llave", Toca::Echar), ("Cambiar clave", Toca::Cambiar)].into_iter().chain(hay_registro.then_some(("Registro", Toca::Registro))) {
                let an = g.ancho(s, 11.5) as i32 + g.p(16.0);
                bx -= an + g.p(4.0);
                let en = g.zona((bx, ty - q / 2, an, q), toca(a));
                if en { l.redondo(bx, ty - q / 2, an, q, 6.0 * g.s, t.activo, 255); }
                g.txt(l, s, (bx + g.p(8.0)) as f32, ty as f32 + 4.0 * g.s, 11.5, if en { t.texto } else { t.tenue });
            }
        }
        let mut cy = y + g.p(56.0);
        for s in intro { g.txt_max(l, s, ix as f32, (cy + g.p(8.0)) as f32, 12.0, iw as f32, t.tenue); cy += g.p(18.0); }
        if hi > 0 { cy += g.p(8.0); }
        // Campos.
        for (i, (nombre, pista, oculto)) in rotulos.iter().enumerate() {
            let Some(v) = b.campos.get(i) else { break };
            if !nombre.is_empty() { g.txt(l, nombre, ix as f32, (cy + g.p(9.0)) as f32, 11.5, t.tenue); cy += g.p(17.0); }
            let r: Rect = (ix, cy, iw, hb);
            g.zona(r, toca(Toca::Campo(i)));
            let foco = b.foco == i && !b.ocupado;
            l.redondo(r.0, r.1, r.2, r.3, 7.0 * g.s, t.fondo, 255);
            l.borde(r.0, r.1, r.2, r.3, 7.0 * g.s, if foco { t.acento } else { t.linea }, 255);
            let mut max = r.2 - g.p(24.0);
            let k = g.p(24.0);
            if *oculto {
                max -= k;
                let z = (r.0 + r.2 - k - g.p(5.0), r.1 + (hb - k) / 2, k, k);
                g.boton(l, if b.ojo { Icono::OjoTapado } else { Icono::Ojo }, z, 14.0, false, toca(Toca::Ojo));
            }
            let (tx, by, max) = ((r.0 + g.p(11.0)) as f32, base(r.1 + hb / 2), max as f32);
            // Se enseña el final, que es donde se escribe.
            let ver: Secreto = if *oculto && !b.ojo { Zeroizing::new("•".repeat(v.chars().count().min(64))) } else { v.clone() };
            let mut corte = ver.char_indices().rev().take(200).last().map_or(0, |c| c.0);
            while g.ancho(&ver[corte..], 12.5) > max { corte += ver[corte..].chars().next().map_or(1, char::len_utf8); }
            if v.is_empty() { g.txt_max(l, pista, tx + if foco { 4.0 * g.s } else { 0.0 }, by, 12.5, max, t.apagado); } else { g.txt(l, &ver[corte..], tx, by, 12.5, t.texto); }
            if foco { let a = g.ancho(&ver[corte..], 12.5); l.rect((tx + a + 1.0) as i32, r.1 + g.p(9.0), g.p(1.0).max(1), hb - g.p(18.0), t.acento); }
            cy += if nombre.is_empty() { hb + g.p(8.0) } else { paso - g.p(17.0) };
        }
        let pie = y + h - g.p(54.0);
        if es_lista {
            let hf = g.p(44.0);
            let total = b.boveda.as_ref().map_or(0, |b| b.fichas.len());
            let caben = ((pie - cy) / hf).max(1);
            b.desliza = b.desliza.min((lista.len() as i32 - caben).max(0));
            let fichas = b.boveda.as_ref().map(|b| &b.fichas[..]).unwrap_or_default();
            for (n, i) in lista.iter().skip(b.desliza as usize).take(caben as usize).enumerate() {
                let f = &fichas[*i];
                let r = (x + g.p(12.0), cy + n as i32 * hf, w - g.p(24.0), hf - g.p(2.0));
                let en = g.zona(r, toca(Toca::Abrir(*i)));
                if en { l.redondo(r.0, r.1, r.2, r.3, 7.0 * g.s, t.activo, 255); }
                let oy = r.1 + r.3 / 2;
                g.icono(l, if f.tipo == Tipo::Cuenta { Icono::Persona } else { Icono::Llave }, (r.0 + g.p(18.0)) as f32, oy as f32, 15.0, if f.tipo == Tipo::Cuenta { t.acento } else { t.ambar });
                let mut der = r.0 + r.2 - g.p(8.0);
                if en {
                    let bs: &[(&str, Toca)] = if f.tipo == Tipo::Cuenta { &[("Contraseña", Toca::Secreto(*i)), ("Usuario", Toca::Usuario(*i))] } else { &[("Copiar", Toca::Secreto(*i))] };
                    for (s, a) in bs {
                        let an = g.ancho(s, 11.0) as i32 + g.p(27.0);
                        der -= an;
                        let z = (der, oy - g.p(12.0), an, g.p(24.0));
                        let en = g.zona(z, toca(*a));
                        l.redondo(z.0, z.1, z.2, z.3, 6.0 * g.s, mezclar(t.fondo, t.texto, if en { 60 } else { 34 }), 255);
                        g.icono(l, Icono::Copiar, (der + g.p(12.0)) as f32, oy as f32, 11.0, if en { t.texto } else { t.tenue });
                        g.txt(l, s, (der + g.p(20.0)) as f32, oy as f32 + 4.0 * g.s, 11.0, if en { t.texto } else { t.tenue });
                        der -= g.p(5.0);
                    }
                }
                let (tx, max) = ((r.0 + g.p(36.0)) as f32, (der - r.0 - g.p(42.0)) as f32);
                g.txt_max(l, &f.nombre, tx, oy as f32 - 3.0 * g.s, 12.5, max, t.texto);
                let d: Secreto = Zeroizing::new(if f.usuario.is_empty() { f.lugar.clone() } else { format!("{}  ·  {}", f.lugar, *f.usuario) });
                g.txt_max(l, &d, tx, oy as f32 + 12.0 * g.s, 11.0, max, t.apagado);
            }
            if lista.is_empty() { g.txt(l, if total == 0 { "Todavía no hay nada. Agrega tu primera cuenta o API key." } else { "Nada coincide" }, ix as f32, (cy + g.p(20.0)) as f32, 12.0, t.apagado); }
        }
        // Botones.
        l.rect(x + 1, pie + g.p(4.0), w - 2, 1, t.linea);
        let by = pie + g.p(13.0);
        let hb = g.p(30.0);
        let mut bx = x + w - g.p(14.0);
        let botones: Vec<(&str, Toca, u32)> = match b.hoja {
            _ if b.ocupado => vec![],
            Hoja::Entrar => vec![("Abrir", Toca::Aceptar, t.acento)],
            Hoja::Crear => vec![("Crear", Toca::Aceptar, t.acento)],
            Hoja::Cambiar => vec![("Cambiar", Toca::Aceptar, t.acento), ("Volver", Toca::Volver, 0)],
            Hoja::Lista => vec![("Nueva cuenta", Toca::Nueva(Tipo::Cuenta), t.acento), ("Nueva API key", Toca::Nueva(Tipo::Llave), 0)],
            Hoja::Ficha => {
                let mut v = vec![("Guardar", Toca::Aceptar, t.acento), ("Volver", Toca::Volver, 0)];
                if b.tipo == Some(Tipo::Cuenta) { v.push(("Inventar contraseña", Toca::Inventar, 0)); }
                if b.editando.is_some() { v.push((if b.seguro { "¿Seguro? Borrar" } else { "Borrar" }, Toca::Borrar, if b.seguro { t.rojo } else { 0 })); }
                v
            }
        };
        for (s, a, c) in botones {
            let an = g.ancho(s, 12.5) as i32 + g.p(24.0);
            bx -= an;
            let en = g.zona((bx, by, an, hb), toca(a));
            let f = if c == 0 { if en { t.activo } else { mezclar(t.fondo, t.texto, 34) } } else { mezclar(c, 0xffffff, if en { 40 } else { 0 }) };
            l.redondo(bx, by, an, hb, 7.0 * g.s, f, 255);
            g.txt(l, s, (bx + g.p(12.0)) as f32, base(by + hb / 2), 12.5, if c == 0 { t.texto } else { contraste(c) });
            bx -= g.p(8.0);
        }
        if es_lista && cfg!(unix) {
            let s = "Para tus agentes";
            let r = (ix - g.p(8.0), by, g.ancho(s, 11.5) as i32 + g.p(16.0), hb);
            let en = g.zona(r, toca(Toca::Instrucciones));
            if en { l.redondo(r.0, r.1, r.2, r.3, 7.0 * g.s, t.activo, 255); }
            g.txt(l, s, ix as f32, base(by + hb / 2), 11.5, if en { t.texto } else { t.tenue });
        }
        let (s, c) = if b.ocupado { ("Comprobando…", t.tenue) } else { (b.nota.0.as_str(), if b.nota.1 { t.rojo } else { t.tenue }) };
        // En la ficha los botones ocupan toda la fila: el mensaje va encima de ellos.
        let (my, max) = if b.hoja == Hoja::Ficha || es_lista { (pie - g.p(3.0), iw) } else { (by + hb / 2, bx - ix) };
        if !s.is_empty() && es_lista { l.rect(x + 1, pie - g.p(20.0), w - 2, g.p(24.0), mezclar(t.fondo, t.texto, 18)); }
        g.txt_max(l, s, ix as f32, my as f32 + if my > pie { 4.2 * g.s } else { 0.0 }, 11.5, max as f32, c);
    }
}

// ── Lo que piden los agentes ──────────────────────────────────────────────────
impl App {
    /// De qué terminal salió un proceso, y qué agente lo lanzó. Se sigue la cadena de padres: el proceso no puede mentir.
    fn de_quien(&self, pid: i32) -> Option<(u32, i32, Option<u8>)> {
        let arbol = crate::sistema::Arbol::leer();
        let mut cadena = vec![pid];
        while cadena.len() < 64 { match arbol.padre(cadena[cadena.len() - 1]) { Some((p, _)) if p > 1 => cadena.push(p), _ => break } }
        self.paneles.iter().find_map(|(id, p)| {
            let raiz = p.viva.as_ref()?.pid;
            if !cadena.contains(&raiz) { return None; }
            let a = p.agente.as_ref().filter(|a| cadena.contains(&a.pid));
            Some((*id, a.map_or(raiz, |a| a.pid), a.map(|a| a.agente)))
        })
    }
    pub fn llega_pedido(&mut self, p: Pedido) {
        self.vigilar_baul();
        let no = |p: &Pedido, s: &str| { let _ = p.responde.send(Respuesta::No(s.into())); };
        let Some((panel, quien, agente)) = self.de_quien(p.pid) else { no(&p, "Solo se puede pedir desde una terminal de esta ventana"); return };
        if matches!(p.que, Que::Lista) {
            let Some(b) = &self.baul.boveda else { no(&p, "El Baúl está cerrado. Pídele a la persona que lo abra con el botón «Baúl»"); return };
            let mut v: Vec<String> = b.fichas.iter().map(|f| format!("{}\t{}\t{}\n", f.nombre, if f.tipo == Tipo::Llave { "API key" } else { "cuenta" }, f.lugar)).collect();
            v.sort();
            let _ = p.responde.send(Respuesta::Lista(if v.is_empty() { "El Baúl está vacío\n".into() } else { v.concat() }));
            return;
        }
        if self.baul.esperan.iter().filter(|e| e.panel == panel).count() >= 4 { no(&p, "Ya hay varios pedidos esperando respuesta"); return; }
        let id = p.id;
        let titulo = claro(&self.titulo(panel));
        self.baul.esperan.push(Espera { p, panel, agente, quien, titulo: titulo.clone() });
        self.repasar_pedidos();
        if let Some(e) = self.baul.esperan.iter().find(|e| e.p.id == id) {
            let s = match &e.p.que { Que::Usar { nombre, .. } => format!("Quiere usar «{nombre}» del Baúl"), Que::Lista => String::new() };
            // En la ventana ya se ve la tarjeta del pedido.
            if !self.enfocada { let d = corta(&self.cwd(panel)); self.avisar(panel, agente, titulo, d, s, TipoAviso::Espera); }
        }
        self.repintar();
    }
    /// Quien pedía se fue o se cansó de esperar.
    pub fn retirar_pedido(&mut self, id: u64) { self.baul.esperan.retain(|e| e.p.id != id); self.repintar(); }
    /// Con el Baúl abierto, contesta lo que no necesita preguntarte.
    fn repasar_pedidos(&mut self) {
        let ahora = Instant::now();
        let (Some(b), permisos) = (&self.baul.boveda, &mut self.baul.permisos) else { return };
        permisos.retain(|p| p.hasta > ahora);
        self.baul.esperan.retain(|e| {
            let Que::Usar { nombre, orden, .. } = &e.p.que else { return false };
            let r = match b.fichas.iter().find(|f| f.nombre == *nombre) {
                None => Respuesta::No(format!("No hay nada con el nombre «{nombre}» en el Baúl. Mira los que hay con: terminaluchi baul lista")),
                Some(f) if f.tipo == Tipo::Cuenta => Respuesta::No(format!("«{nombre}» es una cuenta, no una API key: no se puede entregar a un comando")),
                Some(f) if permisos.iter().any(|p| p.quien == e.quien && p.nombre == *nombre) => {
                    pedidos::registrar("permiso vigente", nombre, &format!("{} en {}", e.nombre(), e.titulo), orden);
                    Respuesta::Si { variable: f.lugar.clone(), llave: f.secreto.clone() }
                }
                Some(_) => return true,
            };
            let _ = e.p.responde.send(r);
            false
        });
    }
    fn responder_pedido(&mut self, id: u64, d: Dar) {
        if self.baul.mostrado.is_none_or(|(i, t)| i != id || t.elapsed() < CALMA) { return; }
        let Some(i) = self.baul.esperan.iter().position(|e| e.p.id == id) else { return };
        // Si se cerró solo mientras leías, primero hay que abrirlo otra vez.
        if d == Dar::Abrir || d != Dar::No && !self.baul.abierto() { self.ver_baul(); self.baul.por_pedido = true; return; }
        let e = self.baul.esperan.remove(i);
        let Que::Usar { nombre, orden, .. } = &e.p.que else { return };
        let ficha = self.baul.boveda.as_ref().and_then(|b| b.fichas.iter().find(|f| f.nombre == *nombre && f.tipo == Tipo::Llave));
        let (que, r) = match (d, ficha) {
            (Dar::No, _) => ("negado", Respuesta::No("La persona no lo autorizó. No insistas: pregúntale".into())),
            (_, None) => ("ya no existe", Respuesta::No(format!("«{nombre}» ya no está en el Baúl"))),
            (_, Some(f)) => (if d == Dar::Rato { "permitido 15 min" } else { "permitido una vez" }, Respuesta::Si { variable: f.lugar.clone(), llave: f.secreto.clone() }),
        };
        pedidos::registrar(que, nombre, &format!("{} en {}", e.nombre(), e.titulo), orden);
        if d == Dar::Rato && matches!(r, Respuesta::Si { .. }) {
            self.baul.permisos.push(Permiso { quien: e.quien, nombre: nombre.clone(), hasta: Instant::now() + RATO });
            self.usar_baul();
        }
        let _ = e.p.responde.send(r);
        self.repasar_pedidos();
    }

    /// Tarjeta del pedido más antiguo. No toma el teclado: un Enter que era para la terminal no autoriza nada.
    pub fn pintar_pedido(&mut self, l: &mut Lienzo, g: &mut Grafico, alto: i32, pie: i32) {
        let casa = crate::config::home();
        let abierto = self.baul.abierto();
        let b = &mut self.baul;
        let Some(e) = b.esperan.first() else { b.mostrado = None; return };
        let Que::Usar { nombre, orden, programa, cwd } = &e.p.que else { return };
        let id = e.p.id;
        // Debajo de la ventana del Baúl no se ve: el tiempo cuenta desde que vuelve a verse.
        if b.visible { b.mostrado = None; } else if b.mostrado.is_none_or(|m| m.0 != id) { b.mostrado = Some((id, Instant::now())); }
        let t = g.t;
        let toca = |d| Accion::Baul(Toca::Pedido(id, d));
        let w = g.p(430.0).min(l.w - g.p(24.0));
        let m = g.p(16.0);
        let iw = w - 2 * m;
        // La orden completa, partida en renglones.
        let (tam, hl) = (12.0 * g.s, g.p(17.0));
        let caben = (((iw - g.p(20.0)) as f32 / g.fuentes.ancho(MONO, tam, "0").max(1.0)) as usize).max(8);
        let mut v: Vec<String> = vec![String::new()];
        let mut n = 0;
        for c in orden.chars() {
            let k = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
            if n + k > caben { v.push(String::new()); n = 0; }
            if let Some(u) = v.last_mut() { u.push(c); }
            n += k;
        }
        let fijo = g.p(162.0);
        let hay = ((pie - alto - g.p(20.0) - fijo) / hl).max(1) as usize;
        // Lo que no se puede leer entero no se puede autorizar.
        let entera = v.len() <= hay;
        v.truncate(hay);
        let h = fijo + v.len() as i32 * hl;
        let (x, y) = (l.w - w - g.p(12.0), pie - h - g.p(10.0));
        crate::avisos::caja(l, g, (x, y, w, h));
        g.zona((x, y, w, h), Accion::Nada);
        l.borde(x, y, w, h, 11.0 * g.s, t.ambar, 150);
        let ix = x + m;
        match e.agente { Some(a) => { let a = &AGENTES[a as usize]; g.icono(l, a.icono, (ix + g.p(8.0)) as f32, (y + g.p(24.0)) as f32, 16.0, a.color); } None => g.icono(l, Icono::Llave, (ix + g.p(8.0)) as f32, (y + g.p(24.0)) as f32, 16.0, t.ambar) }
        let mas = b.esperan.len() - 1;
        let der = if mas > 0 { g.der(l, &format!("y {mas} más"), (x + w - m) as f32, (y + g.p(28.0)) as f32, 11.0, t.apagado) } else { 0.0 };
        g.fuentes.texto_max(l, crate::fuentes::UI_B, 13.5 * g.s, &format!("{} quiere usar «{nombre}»", e.nombre()), (ix + g.p(24.0)) as f32, (y + g.p(28.5)) as f32, (iw - g.p(32.0)) as f32 - der, t.texto);
        let ruta = |p: &std::path::Path| claro(&p.strip_prefix(&casa).map(|r| if r.as_os_str().is_empty() { "~".into() } else { format!("~/{}", r.display()) }).unwrap_or_else(|_| p.display().to_string()));
        g.txt_max(l, &format!("En «{}»  ·  {}", e.titulo, ruta(cwd)), ix as f32, (y + g.p(49.0)) as f32, 11.5, iw as f32, t.tenue);
        let hc = v.len() as i32 * hl + g.p(12.0);
        let cy = y + g.p(59.0);
        l.redondo(ix, cy, iw, hc, 7.0 * g.s, t.fondo, 255);
        for (i, s) in v.iter().enumerate() { g.fuentes.texto(l, MONO, tam, s, (ix + g.p(10.0)) as f32, (cy + g.p(18.5)) as f32 + (i as i32 * hl) as f32, t.texto); }
        let ty = (cy + hc + g.p(17.0)) as f32;
        g.txt_max(l, &format!("Ejecuta {}", ruta(programa)), ix as f32, ty, 11.0, iw as f32, t.apagado);
        let (s, c) = if !entera { ("La orden no cabe: agranda la ventana para poder revisarla", t.rojo) } else if abierto { ("Quien lo pide no ve la llave; ese programa sí. 15 min: cualquier orden suya", t.apagado) } else { ("El Baúl está cerrado", t.apagado) };
        g.txt_max(l, s, ix as f32, ty + 16.0 * g.s, 11.0, iw as f32, c);
        let hb = g.p(30.0);
        let by = y + h - hb - g.p(12.0);
        let mut bx = x + w - g.p(12.0);
        let botones: &[(&str, Dar, bool)] = match (entera, abierto) { (false, _) => &[("No", Dar::No, false)], (_, false) => &[("Abrir el Baúl", Dar::Abrir, true), ("No", Dar::No, false)], _ => &[("Una vez", Dar::Una, true), ("15 minutos", Dar::Rato, false), ("No", Dar::No, false)] };
        for (s, d, si) in botones {
            let an = g.ancho(s, 12.5) as i32 + g.p(26.0);
            bx -= an;
            let en = g.zona((bx, by, an, hb), toca(*d));
            let f = if *si { mezclar(t.acento, 0xffffff, if en { 40 } else { 0 }) } else if en { t.activo } else { mezclar(t.fondo, t.texto, 34) };
            l.redondo(bx, by, an, hb, 7.0 * g.s, f, 255);
            g.txt(l, s, (bx + g.p(13.0)) as f32, (by + hb / 2) as f32 + 4.4 * g.s, 12.5, if *si { contraste(t.acento) } else { t.texto });
            bx -= g.p(8.0);
        }
    }
}
