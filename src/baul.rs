//! La ventana del Baúl: crear la clave maestra, abrirlo, y ver o editar lo guardado. El cifrado está en `boveda.rs`.
use crate::agentes::AGENTES;
use crate::app::{Accion, App, Rect, corta};
use crate::avisos::Tipo as TipoAviso;
use crate::boveda::{self, Boveda, Fallo, Ficha, MINIMO, Secreto, Tipo, Vinculo, sumar};
use crate::fuentes::MONO;
use crate::iconos::Icono;
use crate::interfaz::{Grafico, contraste};
use crate::lienzo::{Lienzo, mezclar};
use crate::pedidos::{self, Evento, Pedido, Que, Respuesta, claro};
use crate::terminal::Aviso;
use std::time::{Duration, Instant, SystemTime};
use winit::keyboard::{Key, NamedKey};
use zeroize::{Zeroize, Zeroizing};

/// Cuánto dura en el portapapeles una contraseña copiada.
const COPIADA: Duration = Duration::from_secs(30);
#[path = "baul_vista.rs"]
mod vista;

/// Cuánto vale un permiso «por un rato».
const RATO: Duration = Duration::from_secs(15 * 60);
/// Un clic que ya iba en camino cuando apareció el pedido no cuenta como respuesta.
const CALMA: Duration = Duration::from_millis(700);
/// Lo más largo que se acepta en un campo.
const LARGO: usize = 8192;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Hoja { #[default] Entrar, Crear, Cambiar, Lista, Ficha, Agentes, Actividad }
/// Lo que se puede tocar en la ventana. Nunca lleva secretos: las acciones se comparan y se imprimen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Toca { Ver, Salir, Echar, Campo(usize), Ojo, Aceptar, Volver, Nueva(Tipo), Abrir(usize), Usuario(usize), Secreto(usize), Borrar, Inventar, Cambiar, Pedido(u64, Dar), Registro, Instrucciones, Filtro(Option<Tipo>), Elegir(usize), Lugar(usize), Agentes, Actividad, Conectar(u8) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dar { No, Una, Rato, Abrir }

/// Cómo está cada agente con el Baúl. `Guia`: no sabemos conectarlo solos, se copian las instrucciones.
#[derive(Clone, Copy, PartialEq, Debug)]
#[cfg_attr(windows, allow(dead_code))]
pub enum Union { Falta, Lista, Hecha, Guia }

/// Un pedido que espera tu respuesta. `quien`: el agente, o la shell si lo pidió otro programa.
struct Espera { p: Pedido, panel: u32, agente: Option<u8>, quien: i32, titulo: String }
impl Espera { fn nombre(&self) -> &'static str { self.agente.map_or("Un comando", |a| AGENTES[a as usize].nombre) } }
/// Por dónde va la lectura de una nota larga, en renglones. No se acepta sin haber pasado por toda.
#[derive(Default)]
struct Lectura { id: u64, total: usize, caben: usize, desde: f32, visto: usize, zona: Rect }
impl Lectura {
    fn poner(&mut self, id: u64, total: usize, caben: usize, zona: Rect) -> usize {
        // Con otro ancho los renglones son otros: se empieza de nuevo.
        if (self.id, self.total) != (id, total) { *self = Self { id, total, ..Default::default() }; }
        (self.caben, self.zona) = (caben, zona);
        self.girar(0.0);
        let d = self.desde as usize;
        if d <= self.visto { self.visto = self.visto.max((d + caben).min(total)); }
        d
    }
    fn girar(&mut self, n: f32) { self.desde = (self.desde - n).clamp(0.0, self.total.saturating_sub(self.caben) as f32); }
    fn entera(&self, id: u64) -> bool { self.id == id && self.total > 0 && self.visto >= self.total }
}
/// Parte un texto en renglones de `caben` columnas; con `palabras`, sin cortarlas si se puede.
pub fn renglones(s: &str, caben: usize, palabras: bool) -> Vec<String> {
    let ancho = |c: char| unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
    let mut v = vec![];
    for l in s.split('\n') {
        let (mut u, mut n) = (String::new(), 0);
        for c in l.chars() {
            if n + ancho(c) > caben {
                let corte = u.rfind(' ').filter(|i| palabras && c != ' ' && !u[..*i].trim().is_empty()).map_or(u.len(), |i| i + 1);
                let resto = u.split_off(corte);
                v.push(std::mem::replace(&mut u, resto));
                n = u.chars().map(ancho).sum();
            }
            u.push(c);
            n += ancho(c);
        }
        v.push(u);
    }
    v
}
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
    lectura: Lectura,
    /// Se abrió para responder un pedido: al terminar vuelve a él.
    por_pedido: bool,
    /// Qué se ve en la lista: todo, solo cuentas o solo API keys.
    filtro: Option<Tipo>,
    /// La ficha que se ve a la derecha.
    elegida: Option<usize>,
    /// La ventana es angosta: el detalle ocupa el lugar de la lista.
    angosta: bool,
    agentes: Vec<(u8, Union)>,
    conectando: Option<u8>,
    actividad: Vec<Evento>,
}
impl Baul {
    pub fn fichas(&self) -> Option<&[Ficha]> { self.boveda.as_ref().map(|b| b.fichas.as_slice()) }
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
            (Hoja::Crear, _) => &[("Clave maestra", "Al menos 10 caracteres", true), ("Repítela", "", true)],
            (Hoja::Cambiar, _) => &[("Clave actual", "", true), ("Clave nueva", "Al menos 10 caracteres", true), ("Repítela", "", true)],
            (Hoja::Lista, _) => &[("", "Buscar", false)],
            (Hoja::Ficha, Some(Tipo::Llave)) => &[("Nombre", "groq", false), ("Variable", "Vacía, sale del nombre: GROQ_API_KEY", false), ("API key", "Pégala aquí", true)],
            (Hoja::Agentes | Hoja::Actividad, _) => &[],
            (Hoja::Ficha, _) => &[("Nombre", "lata-admin", false), ("Sitio", "lata.com", false), ("Usuario", "tu correo o usuario", false), ("Contraseña", "", true)],
        }
    }
    fn visibles(&self) -> Vec<usize> {
        let (Some(b), Some(q)) = (&self.boveda, self.campos.first()) else { return vec![] };
        let q = q.to_lowercase();
        let mut v: Vec<usize> = b.fichas.iter().enumerate().filter(|(_, f)| self.filtro.is_none_or(|t| t == f.tipo)).filter(|(_, f)| f.nombre.contains(&q) || f.lugar.to_lowercase().contains(&q) || f.usuario.to_lowercase().contains(&q)).map(|x| x.0).collect();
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
        (self.baul.filtro, self.baul.elegida) = (None, None);
        self.poner_al_dia_baul();
        if self.baul.abierto() { self.usar_baul(); self.baul.vacios(Hoja::Lista, 1); }
        // Solo se ofrece crear uno si de verdad no hay archivo.
        else if matches!(std::fs::symlink_metadata(boveda::ruta()), Err(e) if e.kind() == std::io::ErrorKind::NotFound) { self.baul.vacios(Hoja::Crear, 2); }
        else { self.baul.vacios(Hoja::Entrar, 1); }
        self.repintar();
    }
    fn poner_al_dia_baul(&mut self) {
        self.baul.actividad = pedidos::actividad();
        self.baul.agentes = crate::enlazar::uniones();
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
        self.pulir.olvidar_llave();
        self.cerrar_boveda();
    }
    fn cerrar_boveda(&mut self) {
        self.baul.boveda = None;
        self.baul.vence = None;
        self.baul.permisos.clear();
        // Una clave que se estuviera comprobando ya no lo abre.
        self.baul.turno += 1;
        self.baul.ocupado = false;
        crate::sistema::reservado(self.pulir.con_llave());
        if self.baul.visible { self.baul.vacios(Hoja::Entrar, 1); }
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
        if self.baul.vencido() { self.conservar_llave(); self.cerrar_boveda(); }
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
        if turno != self.baul.turno { if !self.baul.abierto() && !self.baul.ocupado { crate::sistema::reservado(false); } return; }
        self.baul.ocupado = false;
        match r {
            Ok(b) => {
                let nota = match self.baul.hoja { Hoja::Crear => "Listo. Si olvidas la clave maestra, no hay forma de recuperarlo", Hoja::Cambiar => "Clave maestra cambiada", _ => "" };
                crate::sistema::reservado(true);
                self.baul.boveda = Some(b);
                self.usar_baul();
                self.baul.vacios(Hoja::Lista, 1);
                self.baul.nota = (nota.into(), false);
                self.repasar_pedidos();
                if self.baul.por_pedido { self.esconder_baul(); }
            }
            Err(e) => {
                if !self.baul.abierto() { crate::sistema::reservado(self.pulir.con_llave()); }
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
            Hoja::Lista => if let Some(i) = self.baul.visibles().first() { self.tocar_baul(Toca::Elegir(*i)); },
            Hoja::Agentes | Hoja::Actividad => {}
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
            Ok(()) => { let n = bov.fichas.len() - 1; b.elegida = Some(i.unwrap_or(n)); b.filtro = None; b.vacios(Hoja::Lista, 1); b.nota = ("Guardado".into(), false); }
            Err(e) => b.error(e.texto()),
        }
    }
    pub fn llega_conexion(&mut self, a: u8, r: Result<(), String>) {
        self.baul.conectando = None;
        self.poner_al_dia_baul();
        self.baul.nota = match r { Ok(()) => (format!("Listo. Vale para los {} que abras desde ahora", AGENTES[a as usize].nombre), false), Err(e) => (e, true) };
        self.repintar();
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
            #[cfg(windows)]
            Toca::Instrucciones => { self.copiar(crate::puente::guia()); self.baul.nota = ("Guía copiada: pégasela a ese agente y se conecta él".into(), false); }
            #[cfg(unix)]
            Toca::Instrucciones => { self.copiar(pedidos::INSTRUCCIONES.into()); self.baul.nota = ("Guía copiada: pégala en el AGENTS.md o GEMINI.md de ese agente".into(), false); }
            Toca::Conectar(a) => if self.baul.conectando.is_none() {
                self.baul.conectando = Some(a);
                self.baul.nota = Default::default();
                let p = self.proxy.clone();
                #[cfg(unix)]
                use crate::navegador::conectar;
                #[cfg(windows)]
                use crate::puente::conectar;
                std::thread::spawn(move || { let _ = p.send_event(Aviso::Conecta(a, conectar(a))); });
            },
            Toca::Agentes => if self.baul.abierto() { self.poner_al_dia_baul(); self.baul.vacios(Hoja::Agentes, 0); },
            Toca::Actividad => if self.baul.abierto() { self.poner_al_dia_baul(); self.baul.vacios(Hoja::Actividad, 0); },
            Toca::Filtro(f) => if self.baul.abierto() { (self.baul.filtro, self.baul.elegida) = (f, None); self.baul.vacios(Hoja::Lista, 1); },
            Toca::Elegir(i) => { (self.baul.elegida, self.baul.ojo) = (Some(i), false); self.baul.nota = Default::default(); }
            Toca::Lugar(i) => if let Some(f) = ficha(self, i) { self.copiar(f.lugar); self.baul.nota = (if f.tipo == Tipo::Cuenta { "Sitio copiado" } else { "Variable copiada" }.into(), false); },
            Toca::Echar => self.echar_llave(),
            Toca::Campo(i) => if i < self.baul.campos.len() { self.baul.foco = i },
            Toca::Ojo => self.baul.ojo = !self.baul.ojo,
            Toca::Aceptar => self.aceptar_baul(),
            Toca::Volver => if self.baul.abierto() { if self.baul.hoja == Hoja::Lista { self.baul.elegida = None; } self.baul.vacios(Hoja::Lista, 1) },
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
                match b.editar(|v| { v.remove(i); }) { Ok(()) => { self.baul.elegida = None; self.baul.vacios(Hoja::Lista, 1); self.baul.nota = ("Borrada".into(), false); } Err(e) => self.baul.error(e.texto()) }
            },
        }
        self.repintar();
    }
    pub fn teclear_baul(&mut self, k: &Key, texto: Option<&str>, control: bool) {
        self.vigilar_baul();
        self.usar_baul();
        match k {
            Key::Named(NamedKey::Escape) => { self.tocar_baul(if matches!(self.baul.hoja, Hoja::Ficha | Hoja::Cambiar | Hoja::Agentes | Hoja::Actividad) && !self.baul.ocupado || self.baul.angosta && self.baul.elegida.is_some() && self.baul.abierto() { Toca::Volver } else { Toca::Salir }); return; }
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
}

// ── La llave para pulir el dictado ────────────────────────────────────────────
impl App {
    /// Las API keys guardadas; `None` si está cerrado.
    pub fn llaves_baul(&self) -> Option<Vec<&str>> { self.baul.boveda.as_ref().map(|b| b.fichas.iter().filter(|f| f.tipo == Tipo::Llave).map(|f| f.nombre.as_str()).collect()) }
    pub fn ligar_llave(&mut self, v: Vinculo) -> Result<(), &'static str> {
        self.vigilar_baul();
        self.usar_baul();
        self.baul.boveda.as_mut().ok_or("El Baúl está cerrado")?.ligar(v).map_err(Fallo::texto)
    }
    /// La llave ligada a ese sitio. Pedirla no aplaza el cierre automático.
    pub fn llave_ligada(&self, v: &Vinculo) -> Option<&Secreto> { self.baul.boveda.as_ref()?.ligada(v) }
    /// Para abrirlo desde otra parte: al terminar se esconde solo.
    pub fn pedir_baul(&mut self) { self.ver_baul(); self.baul.por_pedido = self.baul.hoja == Hoja::Entrar; }
}

// ── Lo que piden los agentes ──────────────────────────────────────────────────
/// Una API key solo va a un comando, y una cuenta solo a su propio sitio.
fn sirve(f: &Ficha, q: &Que) -> bool {
    match q {
        #[cfg(unix)]
        Que::Entrar { sitio, .. } => f.tipo == Tipo::Cuenta && crate::navegador::mismo_sitio(&f.lugar, sitio),
        Que::Usar { .. } => f.tipo == Tipo::Llave,
        _ => false,
    }
}
/// Escribir una contraseña en un navegador que no aprobaste siempre se pregunta.
fn conocido(b: &Boveda, q: &Que) -> bool { match q { Que::Entrar { navegador, .. } => b.navegador() == Some(navegador.as_str()), _ => true } }
fn entrega(f: &Ficha) -> Respuesta {
    match f.tipo { Tipo::Llave => Respuesta::Si { variable: f.lugar.clone(), llave: f.secreto.clone() }, Tipo::Cuenta => Respuesta::Cuenta { usuario: f.usuario.clone(), clave: f.secreto.clone() } }
}
impl App {
    /// De qué terminal o chat salió un proceso, y qué agente lo lanzó. Se sigue la cadena de padres: el proceso no puede mentir.
    pub fn de_quien(&self, pid: i32) -> Option<(u32, i32, Option<u8>)> {
        let arbol = crate::sistema::Arbol::leer();
        let mut cadena = vec![pid];
        while cadena.len() < 64 { match arbol.padre(cadena[cadena.len() - 1]) { Some((p, _)) if p > 1 => cadena.push(p), _ => break } }
        self.paneles.iter().find_map(|(id, p)| {
            if let Some((pid, a)) = p.charla.as_ref().and_then(|c| c.proceso()) { return cadena.contains(&pid).then_some((*id, pid, Some(a))); }
            let raiz = p.viva.as_ref()?.pid;
            if !cadena.contains(&raiz) { return None; }
            let a = p.agente.as_ref().filter(|a| cadena.contains(&a.pid));
            Some((*id, a.map_or(raiz, |a| a.pid), a.map(|a| a.agente)))
        })
    }
    pub fn llega_pedido(&mut self, p: Pedido) {
        self.vigilar_baul();
        let no = |p: &Pedido, s: &str| { let _ = p.responde.send(Respuesta::No(s.into())); };
        let Some((panel, quien, agente)) = self.de_quien(p.pid) else { no(&p, "Solo se puede pedir desde una terminal o un chat de esta ventana"); return };
        // El chat tiene su propia herramienta, que exige la cita de la persona y no deja guardar a las delegadas.
        if matches!(p.que, Que::Nota(_)) && self.charla(panel).is_some() { no(&p, "En un chat, las notas se guardan con la herramienta de memoria del chat"); return; }
        if self.baul.esperan.iter().filter(|e| e.panel == panel).count() >= 4 { no(&p, "Ya hay varios pedidos esperando respuesta"); return; }
        let id = p.id;
        let titulo = claro(&self.titulo(panel));
        self.baul.esperan.push(Espera { p, panel, agente, quien, titulo: titulo.clone() });
        self.repasar_pedidos();
        if let Some(e) = self.baul.esperan.iter().find(|e| e.p.id == id) {
            let s = match &e.p.que { Que::Usar { nombre, .. } => format!("Quiere usar «{nombre}» del Baúl"), Que::Entrar { sitio, .. } => format!("Quiere entrar a {sitio}"), Que::Lista => "Quiere ver qué hay en el Baúl".into(), Que::Nota(_) => "Quiere guardar una nota en tu memoria".into() };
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
            // Una nota no toca el Baúl: siempre la decides tú.
            if matches!(e.p.que, Que::Nota(_)) { return true; }
            let (nombre, orden) = e.p.que.partes();
            if matches!(e.p.que, Que::Lista) {
                let mut v: Vec<String> = b.fichas.iter().map(|f| format!("{}\t{}\t{}\n", f.nombre, if f.tipo == Tipo::Llave { "API key" } else { "cuenta" }, f.lugar)).collect();
                v.sort();
                let _ = e.p.responde.send(Respuesta::Lista(if v.is_empty() { "El Baúl está vacío\n".into() } else { v.concat() }));
                return false;
            }
            let r = match b.fichas.iter().find(|f| f.nombre == nombre) {
                None => Respuesta::No(format!("No hay nada con el nombre «{nombre}» en el Baúl. Mira los que hay con: terminaluchi baul lista")),
                Some(f) if !sirve(f, &e.p.que) => Respuesta::No(match (&e.p.que, f.tipo) {
                    (Que::Entrar { sitio, .. }, Tipo::Cuenta) => format!("«{nombre}» es una cuenta de {}, no de {sitio}", f.lugar),
                    (Que::Entrar { .. }, _) => format!("«{nombre}» es una API key, no una cuenta: úsala con un comando"),
                    _ => format!("«{nombre}» es una cuenta, no una API key: no se puede entregar a un comando"),
                }),
                Some(f) if permisos.iter().any(|p| p.quien == e.quien && p.nombre == nombre) && conocido(b, &e.p.que) => {
                    pedidos::registrar("permiso vigente", nombre, &format!("{} en {}", e.nombre(), e.titulo), orden);
                    entrega(f)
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
        if matches!(self.baul.esperan[i].p.que, Que::Nota(_)) { self.responder_nota(i, d == Dar::Una); return; }
        // Si se cerró solo mientras leías, primero hay que abrirlo otra vez.
        if d == Dar::Abrir || d != Dar::No && !self.baul.abierto() { self.ver_baul(); self.baul.por_pedido = true; return; }
        let e = self.baul.esperan.remove(i);
        let (nombre, orden) = e.p.que.partes();
        if let (Que::Entrar { navegador, con, .. }, Some(b)) = (&e.p.que, &mut self.baul.boveda) && d != Dar::No && b.navegador() != Some(navegador) {
            if let Err(x) = b.aprobar_navegador(navegador) { let _ = e.p.responde.send(Respuesta::No(x.texto().into())); return; }
            pedidos::registrar("navegador aprobado", nombre, &format!("{} en {}", e.nombre(), e.titulo), con);
        }
        let ficha = self.baul.boveda.as_ref().and_then(|b| b.fichas.iter().find(|f| f.nombre == nombre && sirve(f, &e.p.que)));
        let (que, r) = match (d, ficha) {
            (Dar::No, _) => ("negado", Respuesta::No("La persona no lo autorizó. No insistas: pregúntale".into())),
            (_, None) => ("ya no existe", Respuesta::No(format!("«{nombre}» ya no está en el Baúl"))),
            (_, Some(f)) => (if d == Dar::Rato { "permitido 15 min" } else { "permitido una vez" }, entrega(f)),
        };
        pedidos::registrar(que, nombre, &format!("{} en {}", e.nombre(), e.titulo), orden);
        if d == Dar::Rato && !matches!(r, Respuesta::No(_)) {
            self.baul.permisos.push(Permiso { quien: e.quien, nombre: nombre.into(), hasta: Instant::now() + RATO });
            self.usar_baul();
        }
        let _ = e.p.responde.send(r);
        self.repasar_pedidos();
    }

    fn responder_nota(&mut self, i: usize, si: bool) {
        if si && !self.baul.lectura.entera(self.baul.esperan[i].p.id) { return; }
        let e = self.baul.esperan.remove(i);
        let de = e.agente.map_or("Una terminal", |a| AGENTES[a as usize].nombre);
        let Que::Nota(p) = e.p.que else { return };
        let r = if !si { Respuesta::No("La persona no quiso guardar esa nota. No la propongas otra vez: pregúntale".into()) } else {
            let mut n = p.nota;
            n.origen = de.into();
            match crate::memoria::casa().and_then(|m| m.guardar(&n)) { Ok(c) => Respuesta::Lista(format!("La persona aceptó «{}»: ya está en la memoria", c.titulo)), Err(x) => Respuesta::No(x) }
        };
        let _ = e.p.responde.send(r);
        self.mirar_memoria();
        self.repintar();
    }
    /// La rueda sobre la tarjeta de una nota la recorre.
    pub fn girar_pedido(&mut self, lineas: f32) -> bool {
        let Some(e) = self.baul.esperan.first().filter(|e| matches!(e.p.que, Que::Nota(_))) else { return false };
        let z = self.baul.lectura.zona;
        if self.baul.lectura.id != e.p.id || !crate::app::dentro(z, self.raton.0, self.raton.1) { return false; }
        self.baul.lectura.girar(lineas);
        self.repintar();
        true
    }

    /// Tarjeta del pedido más antiguo. No toma el teclado: un Enter que era para la terminal no autoriza nada.
    pub fn pintar_pedido(&mut self, l: &mut Lienzo, g: &mut Grafico, alto: i32, pie: i32) {
        let casa = crate::config::home();
        let b = &mut self.baul;
        let Some(e) = b.esperan.first() else { b.mostrado = None; return };
        let nota = if let Que::Nota(n) = &e.p.que { Some(n) } else { None };
        let abierto = b.boveda.is_some() || nota.is_some();
        let (nombre, orden) = e.p.que.partes();
        let nuevo = b.boveda.as_ref().is_some_and(|b| !conocido(b, &e.p.que));
        let orden = match &e.p.que { Que::Lista => "Solo verá los nombres y los sitios, no las claves".to_string(), Que::Entrar { con, .. } if nuevo => format!("{orden}\nCon el navegador {con}"), _ => orden.to_string() };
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
        let mut v = renglones(&orden, caben, nota.is_some());
        let fijo = g.p(162.0);
        let hay = ((pie - alto - g.p(20.0) - fijo) / hl).max(1) as usize;
        // Lo que no se puede leer entero no se puede autorizar.
        let mut entera = v.len() <= hay;
        let (total, hay) = (v.len(), if nota.is_some() { hay.min(16) } else { hay });
        v.truncate(hay);
        let h = fijo + v.len() as i32 * hl;
        let (x, y) = (l.w - w - g.p(12.0), pie - h - g.p(10.0));
        if nota.is_some() {
            let d = b.lectura.poner(id, total, hay, (x, y, w, h));
            v = renglones(&orden, caben, true).into_iter().skip(d).take(hay).collect();
            if b.visible { b.lectura.visto = 0; }
            entera = b.lectura.entera(id);
        }
        crate::avisos::caja(l, g, (x, y, w, h));
        g.zona((x, y, w, h), Accion::Nada);
        l.borde(x, y, w, h, 11.0 * g.s, t.ambar, 150);
        let ix = x + m;
        match e.agente { Some(a) => { let a = &AGENTES[a as usize]; g.icono(l, a.icono, (ix + g.p(8.0)) as f32, (y + g.p(24.0)) as f32, 16.0, a.color); } None => g.icono(l, if nota.is_some() { Icono::Grafo } else { Icono::Llave }, (ix + g.p(8.0)) as f32, (y + g.p(24.0)) as f32, 16.0, t.ambar) }
        let mas = b.esperan.len() - 1;
        let der = if mas > 0 { g.der(l, &format!("y {mas} más"), (x + w - m) as f32, (y + g.p(28.0)) as f32, 11.0, t.apagado) } else { 0.0 };
        g.fuentes.texto_max(l, crate::fuentes::UI_B, 13.5 * g.s, &match &e.p.que { Que::Usar { .. } => format!("{} quiere usar «{nombre}»", e.nombre()), Que::Entrar { sitio, .. } => format!("{} quiere entrar a {sitio}", e.nombre()), Que::Lista => format!("{} quiere ver qué hay en tu Baúl", e.nombre()), Que::Nota(n) => format!("{} quiere {} en tu memoria", e.nombre(), if n.nueva { "guardar una nota" } else { "cambiar una nota" }) }, (ix + g.p(24.0)) as f32, (y + g.p(28.5)) as f32, (iw - g.p(32.0)) as f32 - der, t.texto);
        let ruta = |p: &std::path::Path| claro(&p.strip_prefix(&casa).map(|r| if r.as_os_str().is_empty() { "~".into() } else { format!("~/{}", r.display()) }).unwrap_or_else(|_| p.display().to_string()));
        g.txt_max(l, &if let Que::Usar { cwd, .. } = &e.p.que { format!("En «{}»  ·  {}", e.titulo, ruta(cwd)) } else { format!("En «{}»", e.titulo) }, ix as f32, (y + g.p(49.0)) as f32, 11.5, iw as f32, t.tenue);
        let hc = v.len() as i32 * hl + g.p(12.0);
        let cy = y + g.p(59.0);
        l.redondo(ix, cy, iw, hc, 7.0 * g.s, t.fondo, 255);
        for (i, s) in v.iter().enumerate() { g.fuentes.texto(l, MONO, tam, s, (ix + g.p(10.0)) as f32, (cy + g.p(18.5)) as f32 + (i as i32 * hl) as f32, t.texto); }
        let ty = (cy + hc + g.p(17.0)) as f32;
        g.txt_max(l, &match &e.p.que { Que::Usar { programa, .. } => format!("Ejecuta {}", ruta(programa)), Que::Entrar { .. } => format!("Con tu cuenta «{nombre}»"), Que::Lista => String::new(), Que::Nota(n) => n.destino.clone() }, ix as f32, ty, 11.0, iw as f32, t.apagado);
        let cita = nota.map(|n| format!("Dice que dijiste: «{}»", n.cita)).unwrap_or_default();
        let (s, c) = if nota.is_some() { if entera { (cita.as_str(), t.apagado) } else { ("Baja con la rueda hasta el final para poder guardarla", t.ambar) } } else if !entera { ("La orden no cabe: agranda la ventana para poder revisarla", t.rojo) } else if nuevo { ("Navegador nuevo o actualizado: acepta solo si es el tuyo", t.ambar) } else if abierto { (if matches!(e.p.que, Que::Entrar { .. }) { "No verá tu contraseña, pero podrá hacer cosas con tu sesión" } else { "Ese programa recibe la llave. 15 min: cualquier orden suya" }, t.apagado) } else { ("El Baúl está cerrado", t.apagado) };
        g.txt_max(l, s, ix as f32, ty + 16.0 * g.s, 11.0, iw as f32, c);
        let hb = g.p(30.0);
        let by = y + h - hb - g.p(12.0);
        let mut bx = x + w - g.p(12.0);
        let botones: &[(&str, Dar, bool)] = if nota.is_some() { if entera { &[("Guardar", Dar::Una, true), ("No", Dar::No, false)] } else { &[("No", Dar::No, false)] } } else { match (entera, abierto) { (false, _) => &[("No", Dar::No, false)], (_, false) => &[("Abrir el Baúl", Dar::Abrir, true), ("No", Dar::No, false)], _ => &[("Una vez", Dar::Una, true), ("15 minutos", Dar::Rato, false), ("No", Dar::No, false)] } };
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

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn parte_en_renglones() {
        assert_eq!(renglones("uno dos tres", 8, true), ["uno dos ", "tres"]);
        assert_eq!(renglones("uno dos tres", 8, false), ["uno dos ", "tres"]);
        assert_eq!(renglones("hola mundo", 7, true), ["hola ", "mundo"]);
        assert_eq!(renglones("hola mundo", 7, false), ["hola mu", "ndo"]);
        // Una palabra enorme o con sangría no se pierde ni se queda dando vueltas.
        assert_eq!(renglones("  abcdefghij\n\nk", 5, true), ["  abc", "defgh", "ij", "", "k"]);
        for s in ["", "a", "日本語 日本語", "    ", "a  b   c    d"] { for n in 2..9 { assert_eq!(renglones(s, n, true).concat(), s); } }
    }
    #[test]
    fn una_nota_se_lee_entera() {
        let mut l = Lectura::default();
        let z = (0, 0, 10, 10);
        assert!(!l.entera(1) && l.poner(1, 5, 16, z) == 0 && l.entera(1) && !l.entera(2));
        // Larga: bajar de golpe al final deja un hueco sin leer.
        assert!(l.poner(2, 40, 16, z) == 0 && !l.entera(2));
        l.girar(-100.0);
        assert!(l.poner(2, 40, 16, z) == 24 && !l.entera(2));
        l.girar(100.0);
        for _ in 0..8 { l.girar(-3.0); l.poner(2, 40, 16, z); }
        assert!(l.entera(2));
        // Otra nota, o el mismo texto partido de otra manera, empieza de nuevo.
        l.poner(2, 44, 16, z);
        assert!(!l.entera(2));
    }
}
