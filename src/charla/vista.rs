//! Cómo se ve el chat: lo hablado en una columna, el permiso si hace falta y, abajo, el campo para escribir.
use super::texto::{self, Adorno, Estilo, Hoja, LETRA, Tono, componer, plano};
use super::{Boton, Charla, Cosa, Fase, es_foto, motor, nombre_motor, pagina};
use crate::agentes::AGENTES;
use crate::app::{Accion, App, Rect, dentro};
use crate::fuentes::{Fuentes, MONO, UI, UI_B};
use crate::iconos::Icono;
use crate::interfaz::Grafico;
use crate::lienzo::{Lienzo, mezclar};
use crate::pedidos::claro;
use crate::terminal::Aviso;
use crate::tema::Tema;
use crate::uso::duracion;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Una foto ya achicada, y la última medida con que se dibujó.
pub struct Foto { cuando: std::time::SystemTime, im: image::RgbaImage, lista: Option<(i32, i32, Vec<u8>)> }
/// Achicada para el chat. Una página tarda: siempre fuera del hilo de la ventana.
fn leer_foto(p: &Path) -> Option<image::RgbaImage> {
    if pagina::es(p) { return pagina::foto(p); }
    crate::sistema::derecha(p).map(|i| if i.width() > 900 || i.height() > 700 { i.thumbnail(900, 700) } else { i }.into_rgba8())
}
/// Cuántas fotos o páginas se leen al mismo tiempo.
const A_LA_VEZ: usize = 3;
/// Un adjunto: las fotos se ven encima del chat; lo demás, en su pestaña.
fn tocar(p: &Path) -> Boton { if es_foto(p) { Boton::Lupa(p.into()) } else { Boton::Ver(p.into()) } }
/// Un mensaje, una respuesta o un grupo de pasos: de qué cosa a qué cosa va.
struct Bloque { de: usize, a: usize, y: i32, h: i32, hoja: Hoja, fotos: Vec<(Rect, PathBuf)>, toques: Vec<(Rect, Boton)>, x: i32, w: i32 }
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
pub struct Sitio(usize, usize, usize);
#[derive(Default)]
pub struct Vista {
    bloques: Vec<Bloque>,
    /// Desde qué cosa hay que volver a armar.
    sucio: usize,
    medida: (i32, u32, bool),
    desliza: f32,
    tope: f32,
    suelto: bool,
    area: Rect,
    /// Dónde empieza la columna: va centrada, así que casi nunca es el borde del área.
    x0: i32,
    /** Lo que se está dictando en el campo: desde dónde, hasta dónde es seguro y hasta dónde llega. */ pub dicta: Option<(usize, usize, usize)>, alto_campo: Rect,
    campo_y: f32,
    /// Cuánto se puede bajar en el campo, y el largo del texto y el cursor de la última vez: si cambian, se vuelve a él.
    tope_campo: f32,
    campo_visto: (usize, usize),
    /// La escala con la que se pintó: la de la ventana por el tamaño del chat.
    s: f32,
    abiertos: HashSet<usize>,
    /// Lo que se ha visto de cada nota propuesta.
    pub propuestas: HashMap<usize, Propuesta>,
    pub sel: Option<(Sitio, Sitio)>,
    fotos: HashMap<PathBuf, Option<Foto>>,
    /// Las que se están leyendo: mientras, se ve su hueco.
    pendientes: HashSet<PathBuf>,
    /// Cuánto se bajó en lo que pide permiso.
    pub permiso: f32,
    zona_permiso: Rect,
    tope_permiso: f32,
}
fn de_nota(b: &Boton) -> &'static str { match b { Boton::VerNota(_) => "Ver", Boton::DeshacerNota(_) => "Deshacer", Boton::AceptarNota(_, true) => "Guardar", Boton::AceptarNota(..) => "No", _ => "" } }
/// Para aceptar una nota hay que haberla visto de arriba abajo, y que el botón no acabe de llegar bajo el ratón.
#[derive(Default)]
pub struct Propuesta { alto: i32, /** Hasta dónde se ha visto, sin saltos desde el principio. */ visto: i32, boton: Option<(Rect, std::time::Instant)> }
impl Propuesta {
    /// Lo que se ve ahora, contando desde donde empieza la tarjeta.
    fn ver(&mut self, (desde, hasta): (i32, i32), alto: i32, boton: Option<Rect>, ahora: std::time::Instant) {
        if self.alto != alto { *self = Self { alto, ..Default::default() }; }
        if desde <= self.visto { self.visto = self.visto.max(hasta.min(alto)); }
        self.boton = boton.map(|z| (z, self.boton.filter(|b| b.0 == z).map_or(ahora, |b| b.1)));
    }
    pub fn entera(&self) -> bool { self.alto > 0 && self.visto >= self.alto }
    pub fn quieta(&self, ahora: std::time::Instant) -> bool { self.boton.is_some_and(|b| ahora.saturating_duration_since(b.1).as_millis() >= 400) }
}
/// Dónde va a quedar una nota propuesta y a quién le llega.
pub fn destino(ruta: &str, q: &crate::memoria::Pedido) -> String {
    match (ruta.split('/').next().unwrap_or(""), &q.proyecto) { ("Proyectos", Some(p)) => format!("Proyectos · solo en {}", p.nombre), (c, _) => format!("{c} · la recibirán los agentes en todos tus proyectos") }
}
fn metro(f: &mut Fuentes) -> impl FnMut(u8, f32, char) -> f32 + '_ { |cara, px, c| { let mut b = [0; 4]; f.ancho(cara, px, c.encode_utf8(&mut b)) } }
fn metro_de(f: &mut Fuentes, px: f32, t: &str) -> i32 { f.ancho(UI, px, t).ceil() as i32 }
fn color(t: &Tema, q: Tono) -> u32 { match q { Tono::Texto => t.texto, Tono::Tenue => t.tenue, Tono::Apagado => t.apagado, Tono::Acento => t.acento, Tono::Azul => t.base[4], Tono::Verde => t.verde, Tono::Rojo => t.rojo, Tono::Codigo(n) => t.tono(n) } }
fn recorte(r: Rect, a: Rect) -> Option<Rect> { let (x, y) = (r.0.max(a.0), r.1.max(a.1)); let (w, h) = ((r.0 + r.2).min(a.0 + a.2) - x, (r.1 + r.3).min(a.1 + a.3) - y); (w > 0 && h > 0).then_some((x, y, w, h)) }

impl Vista {
    pub fn cambio(&mut self, i: usize) { self.sucio = self.sucio.min(i); }
    pub fn al_final(&mut self) { self.suelto = false; }
    pub fn pagina(&self) -> f32 { self.area.3 as f32 * 0.85 }
    /// El asa de la barra: dónde empieza y cuánto mide. Nada si todo cabe.
    pub fn asa(&self) -> Option<(f32, f32)> {
        let alto = self.area.3 as f32;
        if self.tope <= 0.0 || alto <= 0.0 { return None; }
        let al = (alto * alto / (alto + self.tope)).max(24.0 * self.s).min(alto);
        Some((self.area.1 as f32 + (alto - al) * self.desliza / self.tope, al))
    }
    /// Se mueve hasta que el asa empiece en `en`.
    pub fn rodar(&mut self, en: f32) {
        let Some((_, al)) = self.asa() else { return };
        let libre = (self.area.3 as f32 - al).max(1.0);
        self.girar((en - self.area.1 as f32) / libre * self.tope - self.desliza);
    }
    pub fn girar(&mut self, dy: f32) { self.desliza = (self.desliza + dy).clamp(0.0, self.tope); self.suelto = self.desliza < self.tope - 1.0; }
    pub fn plegar(&mut self, i: usize) { if !self.abiertos.remove(&i) { self.abiertos.insert(i); } self.cambio(i % 1_000_000); self.sel = None; }
    pub fn codigo(&self, i: usize, n: usize) -> Option<String> { self.bloques.iter().find(|b| b.de == i)?.hoja.codigos.get(n).cloned() }
    pub fn seleccion(&self) -> Option<String> {
        let (a, b) = self.sel?;
        let (a, b) = if a <= b { (a, b) } else { (b, a) };
        let mut r = String::new();
        for i in a.0..=b.0 {
            let h = &self.bloques.get(i)?.hoja;
            if h.lineas.is_empty() { continue; }
            if !r.is_empty() { r.push_str("\n\n"); }
            r += &texto::copiar(h, if i == a.0 { (a.1, a.2) } else { (0, 0) }, if i == b.0 { (b.1, b.2) } else { (h.lineas.len() - 1, usize::MAX) });
        }
        (!r.is_empty()).then_some(r)
    }
    /// La letra más cercana a un punto de la ventana.
    fn sitio(&self, x: f32, y: f32, s: f32, f: &mut Fuentes) -> Option<Sitio> {
        let y = y as i32 - self.area.1 + self.desliza as i32;
        let i = self.bloques.iter().rposition(|b| b.y <= y && !b.hoja.lineas.is_empty()).or_else(|| self.bloques.iter().position(|b| !b.hoja.lineas.is_empty()))?;
        let b = &self.bloques[i];
        let (px, py) = (x - (self.x0 + b.x) as f32, y - b.y);
        // En una tabla hay varios renglones a la misma altura: vale el que está debajo del ratón.
        let k = b.hoja.lineas.iter().enumerate().filter(|(_, l)| l.y <= py).filter(|(_, l)| l.trozos.first().is_none_or(|t| t.x <= px + 10.0 * s)).max_by_key(|(k, l)| (l.y, *k)).map_or(0, |q| q.0);
        Some(Sitio(i, k, b.hoja.lineas[k].letra_en(px, s, &mut metro(f))))
    }
    pub fn poner_foto(&mut self, p: PathBuf, im: Option<image::RgbaImage>) { self.pendientes.remove(&p); self.fotos.insert(p, im.map(|im| Foto { cuando: std::time::SystemTime::now(), im, lista: None })); self.sucio = 0; }
    /// La página tal como se dibujó, sin achicar.
    pub fn entera(&self, p: &Path) -> Option<image::RgbaImage> { Some(self.fotos.get(p)?.as_ref()?.im.clone()) }
    /// Las fotos y páginas entre las que se pasa desde esta: las de las respuestas, o las que adjuntó la persona. Repetida, vale la última.
    pub fn hermanas(&self, p: &Path) -> Vec<PathBuf> {
        let unicas = |v: Vec<&PathBuf>| { let mut ya = HashSet::new(); let mut v: Vec<PathBuf> = v.into_iter().rev().filter(|p| ya.insert(*p)).cloned().collect(); v.reverse(); v };
        let suyas = unicas(self.bloques.iter().flat_map(|b| &b.hoja.adornos).filter_map(|a| if let Adorno::Foto(p) = &a.1 { Some(p) } else { None }).collect());
        if suyas.iter().any(|q| q == p) { return suyas; }
        unicas(self.bloques.iter().flat_map(|b| &b.fotos).map(|f| &f.1).filter(|p| es_foto(p)).collect())
    }
    /// Al terminar una respuesta, las fotos y páginas que hayan cambiado desde que se leyeron se leen otra vez.
    pub fn repasar_fotos(&self, id: u32, px: &crate::terminal::Proxy) {
        let v: Vec<_> = self.fotos.iter().filter_map(|(p, f)| Some((p.clone(), f.as_ref()?.cuando))).collect();
        if v.is_empty() { return; }
        let px = px.clone();
        std::thread::spawn(move || for (p, t) in v { if pagina::fecha(&p).is_some_and(|f| f > t) { if let Some(im) = leer_foto(&p) { let _ = px.send_event(Aviso::FotoCharla(id, p, Some(im))); } } });
    }
    /// Medidas con las que entra una foto; si aún no está, la pide.
    fn foto(&self, p: &Path, w: i32, h: i32, pide: &mut Vec<PathBuf>) -> Option<(i32, i32)> {
        match self.fotos.get(p) {
            Some(Some(f)) => { let (a, b) = (f.im.width() as f32, f.im.height() as f32); let e = (w as f32 / a).min(h as f32 / b).min(1.5); Some((((a * e) as i32).max(1), ((b * e) as i32).max(1))) }
            Some(None) => None,
            None => { if !pide.iter().any(|q| q == p) { pide.push(p.into()); } None }
        }
    }
    /// Lo mismo, pero mientras se lee deja su hueco. El de una página mide lo que medirá: así nada salta al llegar.
    fn foto_o_hueco(&self, p: &Path, w: i32, h: i32, pide: &mut Vec<PathBuf>) -> Option<(i32, i32)> {
        let m = self.foto(p, w, h, pide);
        if m.is_some() || self.fotos.contains_key(p) && !self.pendientes.contains(p) { return m; }
        let (a, b) = if pagina::es(p) { (pagina::ANCHO as f32, pagina::ALTO as f32) } else { (4.0, 3.0) };
        let e = (w as f32 / a).min(h as f32 / b);
        Some(((a * e) as i32, (b * e) as i32))
    }
    fn pintar_foto(&mut self, l: &mut Lienzo, p: &Path, r: Rect, radio: f32) -> bool {
        let Some(Some(f)) = self.fotos.get_mut(p) else { return false };
        if f.lista.as_ref().is_none_or(|q| (q.0, q.1) != (r.2, r.3)) {
            // Llena el cuadro sin deformarse: lo que sobra se corta por igual.
            let (a, b) = (f.im.width() as f32, f.im.height() as f32);
            let e = (r.2 as f32 / a).max(r.3 as f32 / b);
            let (w, h) = ((r.2 as f32 / e).round().clamp(1.0, a) as u32, (r.3 as f32 / e).round().clamp(1.0, b) as u32);
            let c = image::imageops::crop_imm(&f.im, (f.im.width() - w) / 2, (f.im.height() - h) / 2, w, h).to_image();
            let mut q = image::imageops::resize(&c, r.2 as u32, r.3 as u32, image::imageops::FilterType::Triangle);
            for (x, y, px) in q.enumerate_pixels_mut() {
                let (w, h) = (r.2 as f32, r.3 as f32);
                let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
                let (dx, dy) = ((radio - x).max(x - w + radio).max(0.0), (radio - y).max(y - h + radio).max(0.0));
                if dx > 0.0 && dy > 0.0 { px.0[3] = (px.0[3] as f32 * (radio - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0)) as u8; }
            }
            f.lista = Some((r.2, r.3, q.into_raw()));
        }
        l.imagen(r.0, r.1, r.2, r.3, &f.lista.as_ref().unwrap().2);
        true
    }
    /// Arma lo que haya cambiado y pone cada bloque en su sitio. Devuelve el alto de todo.
    fn armar(&mut self, cosas: &[Cosa], trabaja: bool, ancho: i32, s: f32, f: &mut Fuentes, cwd: &Path, pide: &mut Vec<PathBuf>) -> i32 {
        let p = |v: f32| (v * s).round() as i32;
        let m = (ancho, s.to_bits(), trabaja);
        if self.medida.0 != m.0 || self.medida.1 != m.1 { self.sucio = 0; self.sel = None; }
        // Al terminar, el último grupo de pasos se pliega.
        else if self.medida.2 != m.2 { self.sucio = self.sucio.min(self.bloques.iter().rev().find(|b| matches!(cosas.get(b.de), Some(Cosa::Paso { .. }))).map_or(usize::MAX, |b| b.de)); }
        self.medida = m;
        // Un paso nuevo puede unirse al grupo de antes.
        while self.bloques.last().is_some_and(|b| b.a >= self.sucio || b.a >= cosas.len()) { self.bloques.pop(); }
        if self.sucio < cosas.len() && matches!(cosas[self.sucio], Cosa::Paso { .. }) { while self.bloques.last().is_some_and(|b| b.a + 1 == self.bloques_fin(cosas) && matches!(cosas[b.a], Cosa::Paso { .. })) { self.bloques.pop(); } }
        self.sucio = usize::MAX;
        let mut i = self.bloques.last().map_or(0, |b| b.a + 1);
        while i < cosas.len() {
            let mut a = i;
            if matches!(cosas[i], Cosa::Paso { .. }) { while matches!(cosas.get(a + 1), Some(Cosa::Paso { .. })) { a += 1; } }
            let y = self.bloques.last().map_or(p(22.0), |b| b.y + b.h);
            let mut b = Bloque { de: i, a, y, h: 0, hoja: Hoja::default(), fotos: vec![], toques: vec![], x: 0, w: ancho };
            match &cosas[i] {
                Cosa::Yo { texto, adj, .. } => {
                    b.y += p(if i == 0 { 0.0 } else { 14.0 });
                    let mut alto = 0;
                    // Los adjuntos, arriba y a la derecha.
                    let (mut x, lado) = (ancho, p(120.0));
                    for q in adj {
                        let (w, h) = if es_foto(q) { (self.foto(q, p(220.0), lado, pide).map_or(lado, |m| (m.0 * lado / m.1.max(1)).clamp(p(60.0), p(220.0))), lado) } else { (((metro(f), q).ancho_ficha(s)) as i32, p(32.0)) };
                        if x - w < 0 && x < ancho { x = ancho; alto += lado + p(6.0); }
                        b.fotos.push(((x - w, alto, w, h), q.clone()));
                        x -= w + p(6.0);
                    }
                    if let Some(h) = b.fotos.iter().map(|q| q.0.1 + q.0.3).max() { alto = h + p(6.0); }
                    if !texto.is_empty() {
                        let max = ancho as f32 * 0.82 - p(28.0) as f32;
                        let azul = super::fotos::vistos(texto, adj);
                        let mut h = super::texto::con_azul(texto, &azul, max, Estilo::normal(), p(21.0), s, &mut metro(f));
                        let w = h.lineas.iter().filter_map(|l| l.trozos.last()).map(|t| t.x + t.w).fold(0.0, f32::max).ceil() as i32 + 1;
                        b.x = ancho - w - p(14.0);
                        b.w = w;
                        for l in &mut h.lineas { l.y += alto + p(9.0); }
                        alto += h.h + p(18.0);
                        b.hoja = h;
                    }
                    b.h = alto + p(16.0);
                }
                Cosa::Dice { texto, de } => {
                    // Lo que imprime un comando no abre páginas: solo lo que escribe un agente.
                    let paginas = de != super::ejecutar::DE;
                    let esto = &*self;
                    let mut h = componer(texto, ancho as f32, s, &mut |r| { let r = PathBuf::from(crate::config::expandir(r.strip_prefix("file://").unwrap_or(r))); let web = paginas && pagina::es(&r); (r.is_absolute() && (web || es_foto(&r)) && !(cfg!(windows) && crate::visor::de_red(&r.to_string_lossy()))).then(|| if web { esto.foto_o_hueco(&r, ancho, p(560.0), pide) } else { esto.foto_o_hueco(&r, p(440.0).min(ancho), p(320.0), pide) }).flatten().map(|m| (r, m.0, m.1)) }, &mut metro(f));
                    h.rutas(&mut |r| super::ruta_de(cwd, r).map(|p| p.to_string_lossy().into()));
                    b.h = h.h + p(12.0);
                    b.hoja = h;
                }
                Cosa::Paso { .. } => {
                    let vivo = trabaja && a + 1 == cosas.len();
                    let abierto = self.abiertos.contains(&i);
                    let n = a - i + 1;
                    let alto = p(24.0);
                    let mut h = Hoja::default();
                    let linea = |h: &mut Hoja, y: i32, x: f32, v: &[(&str, Estilo)], f: &mut Fuentes| {
                        let mut m = metro(f);
                        let mut px = x;
                        let mut trozos = vec![];
                        for (t, e) in v {
                            // Lo que no cabe en el renglón se corta.
                            let (mut w, mut q) = (0.0, String::new());
                            for c in t.chars().filter(|c| !c.is_control()) { let a = m(e.cara, e.tam * s, c); if px + w + a > ancho as f32 - p(30.0) as f32 { q.push('…'); break; } w += a; q.push(c); }
                            trozos.push(texto::Trozo { x: px, w, e: *e, t: q });
                            px += w;
                        }
                        h.lineas.push(texto::Linea { y, h: p(20.0), base: p(14.0), trozos, sigue: "\n" });
                    };
                    let (ui, tenue, mono) = (Estilo::de(UI, 12.5, Tono::Tenue), Estilo::de(UI, 12.5, Tono::Apagado), Estilo::de(MONO, 11.5, Tono::Apagado));
                    // Trabajando se ven los últimos; al terminar queda una fila que se despliega.
                    let desde = if abierto || n == 1 { i } else if vivo { (a + 1).saturating_sub(3).max(i) } else { a + 1 };
                    if n > 1 && (desde > i || abierto) {
                        let malos = cosas[i..=a].iter().filter(|c| matches!(c, Cosa::Paso { salida: Some((_, true)), .. })).count();
                        let mut nombres: Vec<&str> = vec![];
                        for c in &cosas[i..=a] { if let Cosa::Paso { nombre, .. } = c { if !nombres.contains(&nombre.as_str()) { nombres.push(nombre); } } }
                        linea(&mut h, p(2.0), p(20.0) as f32, &[(&if vivo && !abierto { format!("{} pasos antes", desde - i) } else { format!("{n} pasos") }, ui), (&format!("  {}", nombres.join(", ")), tenue), (&if malos > 0 { format!("  · {malos} con error") } else { String::new() }, Estilo { tono: Tono::Rojo, ..tenue })], f);
                        b.toques.push(((0, 0, ancho, alto), Boton::Plegar(i)));
                        h.h = alto;
                    }
                    for k in desde..=a {
                        let Cosa::Paso { nombre, dato, salida, .. } = &cosas[k] else { continue };
                        let y = h.h;
                        let mal = matches!(salida, Some((_, true)));
                        // La salida de cada uno se ve al tocarlo; el grupo usa la clave del primero.
                        let clave = k + 1_000_000;
                        linea(&mut h, y + p(2.0), p(20.0) as f32, &[(nombre, Estilo { tono: if mal { Tono::Rojo } else { Tono::Tenue }, ..ui }), ("  ", ui), (dato, mono)], f);
                        b.toques.push(((0, y, ancho, alto), Boton::Plegar(clave)));
                        h.h += alto;
                        if let Some((t, mal)) = salida.as_ref().filter(|_| self.abiertos.contains(&clave)) {
                            let n = t.lines().count();
                            let q = t.lines().take(40).collect::<Vec<_>>().join("\n");
                            let q = if t.trim().is_empty() { "(sin salida)".into() } else if n > 40 { format!("{q}\n… +{} líneas", n - 40) } else { q };
                            let y = h.h;
                            let d = plano(&q, (ancho - p(44.0)) as f32, Estilo::de(MONO, 11.5, if *mal { Tono::Rojo } else { Tono::Tenue }), p(17.0), s, &mut metro(f));
                            h.adornos.push(((p(20.0), y, ancho - p(20.0), d.h + p(12.0)), Adorno::Celda));
                            for mut l in d.lineas { l.y += y + p(6.0); for t in &mut l.trozos { t.x += p(30.0) as f32; } h.lineas.push(l); }
                            h.h += d.h + p(18.0);
                        }
                    }
                    b.h = h.h + p(8.0);
                    b.hoja = h;
                }
                Cosa::Nota(t) => {
                    let mut h = plano(t, (ancho - p(26.0)) as f32, Estilo::de(UI, 12.0, Tono::Tenue), p(18.0), s, &mut metro(f));
                    for l in &mut h.lineas { l.y += p(4.0); for t in &mut l.trozos { t.x += p(19.0) as f32; } }
                    b.h = h.h + p(18.0);
                    b.hoja = h;
                }
                Cosa::Memoria { id, ruta, titulo, de, nueva, deshecha, propuesta, quita } => {
                    let titulo = claro(titulo);
                    let t = match propuesta { _ if *deshecha && id.is_empty() => format!("«{titulo}» no se guardó en la memoria"), _ if *deshecha => format!("Deshecho: «{titulo}» quedó como estaba en la memoria"), Some(_) => format!("{} quiere {} en la memoria: «{titulo}»", nombre_motor(de), if *nueva { "guardar" } else { "actualizar" }), None => format!("{} {} en la memoria: «{titulo}»", nombre_motor(de), if *nueva { "guardó" } else { "actualizó" }) };
                    let mut h = plano(&t, (ancho - p(52.0)) as f32, Estilo::de(UI, 12.5, if *deshecha { Tono::Apagado } else { Tono::Texto }), p(19.0), s, &mut metro(f));
                    // Entera: lo que no se ve no se puede aceptar.
                    if let Some(q) = propuesta {
                        // También los caracteres que podrían disfrazar algo.
                        let ver = |t: &str| t.lines().map(claro).collect::<Vec<_>>().join("\n");
                        for (t, tono) in [(claro(&destino(ruta, q)), Tono::Apagado), (ver(&format!("{}\n\n{}", q.resumen, q.texto)), Tono::Tenue), (if quita.is_empty() { String::new() } else { format!("Se quita o cambia de sitio:\n{}", ver(quita)) }, Tono::Rojo)] {
                            if t.is_empty() { continue; }
                            let d = plano(&t, (ancho - p(52.0)) as f32, Estilo::de(UI, 12.5, tono), p(19.0), s, &mut metro(f));
                            let y = h.h + p(6.0);
                            for mut l in d.lineas { l.y += y; h.lineas.push(l); }
                            h.h = y + d.h;
                        }
                    }
                    for l in &mut h.lineas { l.y += p(10.0); for t in &mut l.trozos { t.x += p(36.0) as f32; } }
                    if !*deshecha {
                        let (mut x, y) = (p(36.0), h.h + p(17.0));
                        let v = if propuesta.is_some() { [Boton::AceptarNota(i, true), Boton::AceptarNota(i, false)] } else { [Boton::VerNota(ruta.clone()), Boton::DeshacerNota(i)] };
                        for q in v { let w = metro_de(f, 12.0 * s, de_nota(&q)) + p(26.0); b.toques.push(((x, y, w, p(28.0)), q)); x += w + p(8.0); }
                        h.h += p(36.0);
                    }
                    b.h = h.h + p(32.0);
                    b.hoja = h;
                }
                Cosa::Fin { falla, de, .. } => {
                    b.h = p(26.0);
                    if let Some(t) = falla.as_ref().filter(|t| *t != "Detenido") {
                        let mut h = plano(t, (ancho - p(48.0)) as f32, Estilo::de(UI, 12.5, Tono::Texto), p(19.0), s, &mut metro(f));
                        for l in &mut h.lineas { l.y += p(10.0); for t in &mut l.trozos { t.x += p(36.0) as f32; } }
                        // Si falló lo último, se le puede pedir lo mismo a otro.
                        if a + 1 == cosas.len() && !trabaja {
                            let (mut x, y) = (p(36.0), h.h + p(18.0));
                            if t.contains("pide iniciar sesión") {
                                let w = metro_de(f, 12.0 * s, &format!("Abrir {}", nombre_motor(de))) + p(26.0);
                                b.toques.push(((x, y, w, p(28.0)), Boton::Entrar(de.clone())));
                                x += w + p(8.0);
                            }
                            for k in super::disponibles().into_iter().filter(|k| k != de) {
                                let w = metro_de(f, 12.0 * s, &format!("Pedírselo a {}", nombre_motor(k))) + p(26.0);
                                if x + w > ancho - p(10.0) { break; }
                                b.toques.push(((x, y, w, p(28.0)), Boton::Pedirselo(k.into())));
                                x += w + p(8.0);
                            }
                            if !b.toques.is_empty() { h.h += p(38.0); }
                        }
                        b.h += h.h + p(28.0);
                        b.hoja = h;
                    }
                }
            }
            self.bloques.push(b);
            i = a + 1;
        }
        self.bloques.last().map_or(0, |b| b.y + b.h)
    }
    fn bloques_fin(&self, cosas: &[Cosa]) -> usize { self.bloques.last().map_or(0, |b| b.a + 1).min(cosas.len()) }
}
/// Cuánto mide la ficha de un archivo que no es foto.
trait Ficha { fn ancho_ficha(self, s: f32) -> f32; }
impl<F: FnMut(u8, f32, char) -> f32> Ficha for (F, &PathBuf) { fn ancho_ficha(mut self, s: f32) -> f32 { (nombre(self.1).chars().map(|c| (self.0)(UI, 12.0 * s, c)).sum::<f32>() + 40.0 * s).min(240.0 * s) } }
fn nombre(p: &Path) -> String { p.file_name().map_or_else(|| p.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned()) }

/// Las líneas de una hoja, con su selección. `o`: dónde empieza.
fn pintar_hoja(l: &mut Lienzo, g: &mut Grafico, h: &Hoja, o: (i32, i32), corte: Rect, sel: Option<((usize, usize), (usize, usize))>, id: u32) {
    let (t, s) = (g.t, g.s);
    for (i, q) in h.lineas.iter().enumerate() {
        let y = o.1 + q.y;
        if y + q.h < corte.1 || y > corte.1 + corte.3 { continue; }
        for r in &q.trozos { if r.e.codigo { l.redondo((o.0 as f32 + r.x - 2.0 * s) as i32, y + g.p(2.5), (r.w + 4.0 * s) as i32, q.h - g.p(5.0), 4.0 * s, t.sobre, 255); } }
        if let Some((a, b)) = sel.filter(|(a, b)| (a.0..=b.0).contains(&i)) {
            let n = q.letras();
            let x0 = q.x_de(if i == a.0 { a.1.min(n) } else { 0 }, s, &mut metro(&mut g.fuentes));
            let x1 = if i == b.0 { q.x_de(b.1.min(n), s, &mut metro(&mut g.fuentes)) } else { q.x_de(n, s, &mut metro(&mut g.fuentes)) + 5.0 * s };
            if x1 > x0 { l.rect_a(o.0 + x0 as i32, y, (x1 - x0).ceil() as i32, q.h, t.acento, 80); }
        }
        for r in &q.trozos {
            let x = o.0 as f32 + r.x;
            let c = color(&t, r.e.tono);
            g.fuentes.texto(l, r.e.cara, r.e.tam * s, &r.t, x, (y + q.base) as f32, c);
            if let Some(u) = r.e.enlace.and_then(|n| h.enlaces.get(n as usize)) {
                if let Some(z) = recorte((x as i32, y, r.w.ceil() as i32, q.h), corte) { if g.zona(z, Accion::Charla(id, Boton::Enlace(u.clone()))) { l.rect(x as i32, y + q.base + g.p(3.0), r.w as i32, 1, c); } }
            }
        }
    }
}
fn ficha(l: &mut Lienzo, g: &mut Grafico, p: &Path, r: Rect) {
    let t = g.t;
    l.redondo(r.0, r.1, r.2, r.3, 8.0 * g.s, t.sobre, 255);
    l.borde(r.0, r.1, r.2, r.3, 8.0 * g.s, t.linea, 255);
    let cy = (r.1 + r.3 / 2) as f32;
    g.icono(l, if p.is_dir() { Icono::Carpeta } else { Icono::Archivo }, (r.0 + g.p(16.0)) as f32, cy, 13.0, t.tenue);
    g.txt_max(l, &nombre(p), (r.0 + g.p(28.0)) as f32, cy + 4.2 * g.s, 12.0, (r.2 - g.p(36.0)) as f32, t.texto);
}

impl App {
    /// Dónde cae el ratón: `true` si es en el campo de escribir.
    pub fn pulsar_charla(&mut self, id: u32, x: f32, y: f32, veces: u8, sigue: bool) -> bool {
        let (Some(g), Some(c)) = (&mut self.g, self.paneles.get_mut(&id).and_then(|p| p.charla.as_deref_mut())) else { return false };
        c.sug = None;
        if dentro(c.v.alto_campo, x, y) { c.v.sel = None; let i = Self::en_campo(c, x, y); c.campo.poner_cursor(i, sigue); if veces == 2 { c.campo.elegir_palabra(); } else if veces == 3 { (c.campo.ancla, c.campo.cur) = (0, c.campo.t.len()); } return true; }
        c.v.sel = if dentro(c.v.area, x, y) { c.v.sitio(x, y, c.v.s, &mut g.fuentes).map(|q| (q, q)) } else { None };
        if let (Some((a, b)), true) = (&mut c.v.sel, veces > 1) {
            // Dos clics, la palabra; tres, el renglón.
            let n: Vec<char> = c.v.bloques[a.0].hoja.lineas[a.1].trozos.iter().flat_map(|t| t.t.chars()).collect();
            if veces == 3 { (a.2, b.2) = (0, n.len()); } else { while a.2 > 0 && !n[a.2 - 1].is_whitespace() { a.2 -= 1; } while b.2 < n.len() && !n[b.2].is_whitespace() { b.2 += 1; } }
        }
        false
    }
    fn en_campo(c: &Charla, x: f32, y: f32) -> usize { let z = c.v.alto_campo; let f = ((y - z.1 as f32 + c.v.campo_y) / (20.0 * c.v.s)).max(0.0) as usize; c.campo.en(f, x - z.0 as f32) }
    pub fn arrastrar_charla(&mut self, id: u32, campo: bool, x: f32, y: f32) {
        let (Some(g), Some(c)) = (&mut self.g, self.paneles.get_mut(&id).and_then(|p| p.charla.as_deref_mut())) else { return };
        if campo { let i = Self::en_campo(c, x, y); c.campo.poner_cursor(i, true); return; }
        if y < c.v.area.1 as f32 { c.v.girar(-20.0 * g.s); } else if y > (c.v.area.1 + c.v.area.3) as f32 { c.v.girar(20.0 * g.s); }
        if let (Some(q), Some((_, b))) = (c.v.sitio(x, y, c.v.s, &mut g.fuentes), &mut c.v.sel) { *b = q; }
    }
    /// Al soltar: lo elegido, para el portapapeles del clic central.
    pub fn soltar_charla(&mut self, id: u32, campo: bool) -> Option<String> {
        let c = self.charla(id)?;
        if campo { return c.campo.seleccion().map(String::from); }
        if c.v.sel.is_some_and(|(a, b)| a == b) { c.v.sel = None; }
        c.v.seleccion()
    }
    pub fn girar_charla(&mut self, id: u32, dy: f32) {
        let r = self.raton;
        let Some(c) = self.charla(id) else { return };
        if c.permiso.is_some() && dentro(c.v.zona_permiso, r.0, r.1) { c.v.permiso = (c.v.permiso + dy).clamp(0.0, c.v.tope_permiso); }
        else if c.v.tope_campo > 0.0 && dentro(c.v.alto_campo, r.0, r.1) { c.v.campo_y = (c.v.campo_y + dy).clamp(0.0, c.v.tope_campo); }
        else { c.v.girar(dy); }
    }

    pub fn pintar_charla(&mut self, l: &mut Lienzo, g: &mut Grafico, id: u32, r: Rect, foco: bool) {
        let activo = foco && self.enfocada && self.menu.is_none() && self.renombra.is_none() && self.paleta.is_none() && self.campo == crate::app::Campo::Ninguno;
        let suelta = self.gustos.modelos.clone();
        let normal = g.s;
        let rodando = self.rodando(id);
        let vacio = self.paneles.get(&id).and_then(|p| p.charla.as_ref()).map(|c| (c.g.cosas.is_empty(), c.g.casa()));
        let Some((vacia, casa)) = vacio else { return };
        let marca = self.proyecto_de(&casa);
        let sitios = if vacia && casa == crate::config::home() {
            let mut v: Vec<(String, PathBuf)> = self.espacios.iter().map(|e| (e.nombre.clone(), e.principal.carpeta.clone())).filter(|e| e.1.is_dir()).collect();
            v.extend(self.carpetas_chat(12).into_iter().filter(|d| self.proyecto_de(d).is_none()).map(|d| (crate::app::corta(&d), d)));
            v.truncate(5);
            v
        } else { vec![] };
        let hermanas: Vec<PathBuf> = self.carpetas_de(&casa).into_iter().filter(|d| *d != casa).collect();
        let tonos: Vec<Option<u32>> = sitios.iter().map(|d| self.proyecto_de(&d.1).map(|p| p.1)).collect();
        let r = if vacia { r } else { Self::pintar_cabeza(l, g, id, r, &casa, &marca, self.paneles[&id].charla.as_ref().unwrap()) };
        let hay_otros = super::disponibles_vistos(&self.instalados).len() > 1;
        let Some(c) = self.paneles.get_mut(&id).and_then(|p| p.charla.as_deref_mut()) else { return };
        c.hermanas = hermanas;
        g.s *= self.cfg.chat_tamano / 100.0;
        let (t, s) = (g.t, g.s);
        c.v.s = s;
        // Al reabrir la app todavía no se sabe qué cambió.
        if c.est.is_none() && c.pega.is_none() { c.mirar_tarea(id, &self.proxy); }
        let caja = mezclar(t.fondo, t.texto, 12);
        let mut pide = vec![];
        let col = (r.2 - g.p(32.0)).min(g.p(self.cfg.chat_ancho)).max(g.p(120.0));
        let x0 = r.0 + (r.2 - col) / 2;
        let ag = |k: &str| { let a = &AGENTES[motor::agente(k) as usize]; (a.icono, a.color, a.nombre) };

        // ── Campo de escribir ──
        let (pad, hl) = (g.p(14.0), g.p(20.0));
        let piezas: Vec<_> = super::fotos::vistos(&c.campo.t, &c.adj).into_iter().map(|(a, b, q)| (a, b, g.ancho(&q, LETRA))).collect();
        c.campo.medir((col - 2 * pad) as f32, LETRA * s, &piezas, &mut metro(&mut g.fuentes));
        let max = (r.3 / 3 / hl).clamp(1, 9) as usize;
        let n = c.campo.filas.len();
        let (hf, ha, hb) = (n.min(max) as i32 * hl, if c.adj.is_empty() { 0 } else { g.p(66.0) }, g.p(40.0));
        let h = pad + ha + hf + hb;
        let y = r.1 + r.3 - h - g.p(30.0);
        l.redondo(x0, y, col, h, 14.0 * s, caja, 255);
        l.borde(x0, y, col, h, 14.0 * s, if activo && c.campo.t.starts_with('!') { t.verde } else if activo { mezclar(t.fondo, t.texto, 62) } else { t.linea }, 255);
        let mut ax = x0 + pad;
        for (i, p) in c.adj.clone().iter().enumerate() {
            let lado = g.p(56.0);
            let w = if es_foto(p) { lado } else { (metro(&mut g.fuentes), p).ancho_ficha(s) as i32 + g.p(16.0) };
            if ax + w > x0 + col - pad { g.txt(l, &format!("+{}", c.adj.len() - i), ax as f32, (y + pad + lado / 2) as f32, 12.0, t.tenue); break; }
            let z = (ax, y + g.p(12.0), w, lado);
            g.zona(z, Accion::Charla(id, tocar(p)));
            if es_foto(p) { c.v.foto(p, lado, lado, &mut pide); if !c.v.pintar_foto(l, p, z, 9.0 * s) { l.redondo(z.0, z.1, w, lado, 9.0 * s, t.sobre, 255); g.icono(l, Icono::Archivo, (ax + w / 2) as f32, (z.1 + lado / 2) as f32, 16.0, t.apagado); } } else { ficha(l, g, p, z); }
            // La × va en la esquina.
            let q = g.p(18.0);
            let e = (ax + w - q + g.p(4.0), z.1 - g.p(4.0), q, q);
            let en = g.zona(e, Accion::Charla(id, Boton::Quitar(i)));
            let (cx, cy) = (e.0 as f32 + q as f32 / 2.0, e.1 as f32 + q as f32 / 2.0);
            l.circulo(cx, cy, q as f32 / 2.0, if en { t.texto } else { mezclar(t.fondo, t.texto, 70) });
            g.icono(l, Icono::Cerrar, cx, cy, 9.0, if en { t.fondo } else { t.texto });
            ax += w + g.p(8.0);
        }
        let z = (x0 + pad, y + pad + ha, col - 2 * pad, hf);
        c.v.alto_campo = (z.0, z.1 - g.p(6.0), z.2, z.3 + g.p(10.0));
        let (fc, xc) = c.campo.donde(c.campo.cur);
        // Al escribir o mover el cursor, su renglón queda a la vista. Con la rueda se mira lo demás.
        c.v.tope_campo = (n.saturating_sub(max) as i32 * hl) as f32;
        let visto = (c.campo.t.len(), c.campo.cur);
        if std::mem::replace(&mut c.v.campo_visto, visto) != visto { c.v.campo_y = c.v.campo_y.clamp(((fc + 1).saturating_sub(max) as i32 * hl) as f32, (fc as i32 * hl) as f32); }
        c.v.campo_y = c.v.campo_y.clamp(0.0, c.v.tope_campo).round();
        let (ve, dy) = ((c.v.campo_y as i32 / hl) as usize, c.v.campo_y as i32);
        c.v.alto_campo = (z.0, z.1, z.2, z.3);
        g.zona((x0, y + pad + ha - g.p(4.0), col, hf + g.p(8.0)), Accion::Panel(id));
        let v = l.recortar(z.0 - 2, z.1, z.2 + 4, z.3);
        if c.campo.t.is_empty() {
            let de = if c.g.cosas.is_empty() { format!("Pídele algo a {}", ag(&c.g.motor).2) } else if c.fase != Fase::Libre { "Escribe lo siguiente: se enviará al terminar".into() } else { format!("Responde con {}", ag(&c.g.motor).2) };
            g.txt(l, &de, z.0 as f32 + 3.0 * s, z.1 as f32 + 14.5 * s, LETRA, t.apagado);
        }
        let (sa, sb) = c.campo.rango();
        let azul = super::fotos::vistos(&c.campo.t, &c.adj);
        for (k, f) in c.campo.filas.iter().enumerate().skip(ve).take(max + 1) {
            let fy = z.1 + k as i32 * hl - dy;
            let (ini, fin) = (f[0].0, c.campo.filas.get(k + 1).map_or(c.campo.t.len(), |f| f[0].0));
            if sa < fin.max(ini + 1) && sb > ini && sa != sb {
                let xs = |i: usize| f.iter().rev().find(|q| q.0 <= i).map_or(0.0, |q| q.1);
                let (a, b) = (xs(sa.max(ini)), if sb >= fin && k + 1 < n { f[f.len() - 1].1 + 5.0 * s } else { xs(sb) });
                l.rect_a(z.0 + a as i32, fy, (b - a) as i32, hl, t.acento, 80);
            }
            // Las fotos, con su nombre corto y en azul.
            let mut i = ini;
            let mut pinta = |i: usize, txt: &str, color: u32| {
                let txt = txt.trim_end_matches('\n').replace('\t', "    ");
                let x = f.iter().find(|q| q.0 >= i).map_or(0.0, |q| q.1);
                g.txt(l, &txt, z.0 as f32 + x, fy as f32 + 14.5 * s, LETRA, color);
            };
            // De lo que se dicta, lo que aún puede cambiar va más apagado.
            let normal = |pinta: &mut dyn FnMut(usize, &str, u32), i: usize, j: usize| {
                let (p, q) = c.v.dicta.map_or((j, j), |d| (d.1.clamp(i, j), d.2.clamp(i, j)));
                for (a, b, color) in [(i, p, t.texto), (p, q, t.tenue), (q, j, t.texto)] { if a < b { pinta(a, &c.campo.t[a..b], color); } }
            };
            for (a, b, ve) in azul.iter().filter(|q| q.0 >= ini && q.1 <= fin) { normal(&mut pinta, i, *a); pinta(*a, ve, t.base[4]); i = *b; }
            normal(&mut pinta, i, fin);
            if let Some((a, _, b)) = c.v.dicta.filter(|d| d.0 < fin && d.2 > ini) {
                let xs = |i: usize| f.iter().rev().find(|q| q.0 <= i).map_or(0.0, |q| q.1);
                let (a, b) = (xs(a.max(ini)), xs(b.min(fin.saturating_sub(1).max(ini)).max(ini)).max(if b >= fin && k + 1 == n { xc } else { 0.0 }));
                l.rect(z.0 + a as i32, fy + hl - g.p(1.0).max(1), (b - a) as i32, g.p(1.0).max(1), mezclar(caja, t.acento, 130));
            }
        }
        l.clip = v;
        let yc = fc as i32 * hl - dy;
        if activo && yc >= 0 && yc + hl <= hf { g.fijar_caret(l, id, z.0 + xc as i32, z.1 + yc + (hl - g.celda.1) / 2); }
        if n > max {
            let (total, an) = ((n as i32 * hl) as f32, g.p(4.0));
            let alto = (hf as f32 * hf as f32 / total).max(g.p(18.0) as f32);
            let en = dentro((x0, y, col, h), g.raton.0, g.raton.1);
            l.redondo(x0 + col - g.p(5.0) - an, z.1 + ((hf as f32 - alto) * c.v.campo_y / c.v.tope_campo.max(1.0)) as i32, an, alto as i32, an as f32 / 2.0, if en { t.apagado } else { t.activo }, 255);
        }

        // ── Debajo del texto: adjuntar, motor, modelo y enviar ──
        let by = y + h - g.p(35.0);
        let q = g.p(27.0);
        g.boton(l, Icono::Mas, (x0 + g.p(8.0), by, q, q), 14.0, false, Accion::Charla(id, Boton::Adjuntar));
        let bx = x0 + g.p(8.0) + q + g.p(4.0);
        let fin = x0 + col - g.p(8.0) - q;
        // Quién contesta: su icono y el modelo, todo en un botón.
        let (ic, cc, nom) = ag(&c.g.motor);
        let modelo = c.modelo().and_then(|m| suelta.get(&c.g.motor)?.iter().find(|q| q.0 == m).map(|q| if q.1.starts_with("Default") { nom.to_string() } else { super::modelos::bonito(&q.1) })).unwrap_or_else(|| nom.into());
        let w = (g.ancho(&modelo, 12.0) as i32 + g.p(51.0)).min(fin - bx - g.p(8.0));
        if w >= g.p(44.0) {
            let en = g.zona((bx, by, w, q), Accion::Charla(id, Boton::Modelo));
            if en { l.redondo(bx, by, w, q, 8.0 * s, t.activo, 255); }
            let cy = (by + q / 2) as f32;
            g.icono(l, ic, (bx + g.p(15.0)) as f32, cy, 14.0, cc);
            g.txt_max(l, &modelo, (bx + g.p(27.0)) as f32, cy + 4.2 * s, 12.0, (w - g.p(49.0)) as f32, t.texto);
            g.icono(l, Icono::Abajo, (bx + w - g.p(12.0)) as f32, cy, 9.0, t.apagado);
        }
        // Lo que se dicta todavía no está escrito: no hay nada que enviar.
        let vacio = c.adj.is_empty() && c.v.dicta.map_or(c.campo.t.as_str(), |d| &c.campo.t[..d.0]).trim().is_empty();
        let para = (c.fase != Fase::Libre || c.corre.is_some()) && vacio;
        let en = g.zona((fin, by, q, q), Accion::Charla(id, if para { Boton::Parar } else { Boton::Enviar }));
        let (cx, cy) = (fin as f32 + q as f32 / 2.0, by as f32 + q as f32 / 2.0);
        let lleno = para || !vacio;
        l.circulo(cx, cy, q as f32 / 2.0, if !lleno { t.activo } else if en { t.texto } else { t.acento });
        let tinta = if lleno { t.fondo } else { t.apagado };
        if para { let k = g.p(9.0); l.redondo(cx as i32 - k / 2, cy as i32 - k / 2, k, k, 2.0 * s, tinta, 255); } else { g.icono(l, Icono::Subir, cx, cy, 14.0, tinta); }
        // La carpeta donde trabaja, cómo, y lo que queda.
        let py = (y + h + g.p(19.0)) as f32;
        let mut der = (x0 + col - g.p(6.0)) as f32;
        let mut izq = x0 + g.p(4.0);
        // De izquierda a derecha: dónde y con qué permiso. Lo que no cabe no se pone.
        let personal = crate::config::home();
        let dir = c.g.tarea.as_ref().map_or(c.g.cwd.as_path(), |t| t.repo.as_path());
        let cwd = if c.g.tarea.is_some() || c.aparte { format!("{} · copia aparte", crate::app::corta(dir)) } else { dir.strip_prefix(&personal).map_or_else(|_| dir.to_string_lossy().into_owned(), |p| if p.as_os_str().is_empty() { "~".into() } else { format!("~/{}", p.display()) }) };
        let copia = c.g.tarea.is_some() || c.aparte;
        for (ic, txt, b, fuerte) in [(if copia { Icono::Rama } else { Icono::Carpeta }, cwd, Boton::Donde, copia), (c.g.modo.icono(), c.g.modo.nombre().to_string(), Boton::Permisos, c.g.modo != super::Modo::Pregunta)] {
            // La ruta cede sitio: con qué permiso trabaja se tiene que ver siempre.
            let hueco = der as i32 - izq - if b == Boton::Donde { g.p(120.0) } else { 0 };
            let w = (g.ancho(&txt, 11.0) as i32 + g.p(30.0)).min(g.p(260.0));
            let w = if b == Boton::Donde { if hueco < g.p(50.0) { continue; } w.min(hueco) } else { w };
            if izq + w > der as i32 { break; }
            let z = (izq, y + h + g.p(4.0), w, g.p(22.0));
            let total = b == Boton::Permisos && c.g.modo == super::Modo::Todo;
            let en = g.zona(z, Accion::Charla(id, b));
            if en { l.redondo(z.0, z.1, z.2, z.3, 6.0 * s, t.sobre, 255); }
            let k = if en { t.texto } else if total { t.ambar } else if fuerte { t.tenue } else { t.apagado };
            g.icono(l, ic, izq as f32 + 11.0 * s, py - 4.0 * s, 11.0, k);
            g.txt_max(l, &txt, izq as f32 + 21.0 * s, py, 11.0, (w - g.p(26.0)) as f32, k);
            izq += w + g.p(2.0);
        }
        // A la derecha, lo que ocupa la conversación y la ventana más apretada de la suscripción.
        if self.cfg.chat_limites {
            let mut v: Vec<(String, f32, f32, f32)> = vec![];
            if let Some(q) = self.consumo.peor(&c.g.motor) { let u = q.ahora(); v.push((format!("{} {} % libre", q.nombre.split(" · ").next().unwrap_or_default(), ((1.0 - u) * 100.0).round()), u, 0.75, 0.9)); }
            if let Some((a, b)) = c.llena.get(&c.g.motor).filter(|q| q.1 > 0) { let u = (*a as f32 / *b as f32).min(1.0); v.push((format!("Contexto {} %", (u * 100.0).ceil()), u, 0.8, 0.9)); }
            // Escribiendo una orden, ahí va qué pasará con ella.
            if c.campo.t.starts_with('!') { v.clear(); }
            for (txt, u, medio, alto) in v {
                let (wt, wb) = (g.ancho(&txt, 11.0), 30.0 * s);
                let w = wt + wb + 8.0 * s;
                if der - w < izq as f32 + 10.0 * s { break; }
                let z = ((der - w) as i32 - g.p(6.0), y + h + g.p(4.0), w as i32 + g.p(12.0), g.p(22.0));
                let en = g.zona(z, Accion::Limites);
                if en { l.redondo(z.0, z.1, z.2, z.3, 6.0 * s, t.sobre, 255); }
                let k = if u >= alto { t.rojo } else if u >= medio { t.ambar } else if en { t.texto } else { t.apagado };
                let (bx, by, bh) = ((der - w) as i32, py as i32 - g.p(6.0), g.p(4.0));
                l.redondo(bx, by, wb as i32, bh, 2.0 * s, t.activo, 255);
                if u > 0.0 { l.redondo(bx, by, ((wb * u) as i32).max(bh), bh, 2.0 * s, if u >= medio { k } else { t.tenue }, 255); }
                g.txt(l, &txt, der - wt, py, 11.0, k);
                der -= w + 18.0 * s;
            }
        }
        // Las teclas solo mientras se empieza: después sobran.
        if c.campo.t.starts_with('!') {
            let q = "Se ejecuta en tu terminal";
            if der - g.ancho(q, 11.0) > izq as f32 + 10.0 * s { g.der(l, q, der, py, 11.0, t.verde); }
        } else if c.g.cosas.is_empty() {
            let q = if self.cfg.chat_enviar == "ctrl_intro" { "Ctrl+Intro envía · @ archivos · / comandos · ! terminal" } else { "Mayús+Intro, otra línea · @ archivos · / comandos · ! terminal" };
            if der - g.ancho(q, 11.0) > izq as f32 + 10.0 * s { g.der(l, q, der, py, 11.0, t.apagado); }
        }
        let mut abajo = y - g.p(10.0);

        // ── La tarea: qué cambió y qué hacer con ello ──
        let aviso = c.pega.clone().map(|p| (p, t.rojo)).or_else(|| (!c.choca.is_empty()).then(|| (format!("{} avanzó y toca lo mismo que esta tarea: {}. No se cambió nada.", c.g.tarea.as_ref().map_or("La rama", |t| &t.origen), c.choca.join(", ")), t.ambar)));
        if c.g.tarea.is_some() || c.ocupada.is_some() || aviso.is_some() {
            let libre = c.fase == Fase::Libre && c.ocupada.is_none();
            let hay = c.est.is_some_and(|e| e.archivos > 0);
            let mut bs: Vec<(String, Boton, bool)> = vec![];
            if c.g.tarea.is_some() && c.ocupada.is_none() {
                if !c.choca.is_empty() { bs.push((format!("Que lo arregle {}", ag(&c.g.motor).2), Boton::Arreglar, true)); } else if hay && libre { bs.push(("Aceptar y unir".into(), Boton::Unir, true)); }
                if hay { bs.push(("Ver cambios".into(), Boton::VerTarea, false)); }
                if libre { bs.push((if c.seguro.is_some() { "¿Seguro? Descartar".into() } else { "Descartar".into() }, Boton::Descartar, false)); }
            } else if aviso.is_some() { bs.push(("Entendido".into(), Boton::Callar, false)); }
            let hh = aviso.as_ref().map(|(q, _)| plano(q, (col - g.p(52.0)) as f32, Estilo::de(UI, 12.0, Tono::Texto), g.p(18.0), s, &mut metro(&mut g.fuentes)));
            let anchos: Vec<i32> = bs.iter().map(|b| g.ancho(&b.0, 12.0) as i32 + g.p(24.0)).collect();
            let wb: i32 = anchos.iter().map(|w| w + g.p(6.0)).sum();
            // Si el nombre y los botones no caben juntos, van en dos filas.
            let dos = wb > 0 && col - wb < g.p(230.0);
            let (hn, ha) = (g.p(42.0), hh.as_ref().map_or(0, |h| h.h + g.p(12.0)));
            let ht = hn + ha + if dos { g.p(36.0) } else { 0 };
            abajo -= ht;
            let ya = abajo;
            l.redondo(x0, ya, col, ht, 12.0 * s, caja, 255);
            l.borde(x0, ya, col, ht, 12.0 * s, aviso.as_ref().map_or(t.linea, |a| mezclar(t.fondo, a.1, 150)), 255);
            g.zona((x0, ya, col, ht), Accion::Panel(id));
            if let (Some(h), Some((_, k))) = (&hh, &aviso) {
                g.icono(l, Icono::Info, (x0 + g.p(19.0)) as f32, ya as f32 + 20.0 * s, 13.0, *k);
                pintar_hoja(l, g, h, (x0 + g.p(36.0), ya + g.p(11.0)), (x0, ya, col, ht), None, id);
            }
            let cy = (ya + ha + hn / 2) as f32;
            let tope = (x0 + col - if dos { 0 } else { wb } - g.p(12.0)) as f32;
            if let Some(q) = c.ocupada { crate::interfaz::giro(l, g, x0 as f32 + 19.0 * s, cy); g.txt_max(l, q, x0 as f32 + 36.0 * s, cy + 4.2 * s, 12.5, tope - x0 as f32 - 36.0 * s, t.tenue); }
            else if let Some(q) = &c.g.tarea {
                g.icono(l, Icono::Rama, x0 as f32 + 19.0 * s, cy, 13.0, t.acento);
                let mut x = x0 as f32 + 36.0 * s;
                match c.est.filter(|e| e.archivos > 0) {
                    Some(e) => {
                        x = g.txt(l, &if e.archivos == 1 { "1 archivo".to_string() } else { format!("{} archivos", e.archivos) }, x, cy + 4.2 * s, 12.5, t.texto) + 8.0 * s;
                        x = g.txt(l, &format!("+{}", e.mas), x, cy + 4.2 * s, 12.0, t.verde) + 5.0 * s;
                        x = g.txt(l, &format!("−{}", e.menos), x, cy + 4.2 * s, 12.0, t.rojo) + 10.0 * s;
                    }
                    None => x = g.txt(l, if c.est.is_none() { "Mirando los cambios…" } else { "Sin cambios todavía" }, x, cy + 4.2 * s, 12.5, t.tenue) + 10.0 * s,
                }
                if tope - x > 60.0 * s { g.txt_max(l, &format!("{}  →  {}", q.rama, q.origen), x, cy + 4.2 * s, 11.5, tope - x, t.apagado); }
            }
            let mut bx = if dos { x0 + g.p(12.0) } else { x0 + col - wb - g.p(4.0) };
            let yb = if dos { ya + ha + hn - g.p(4.0) } else { cy as i32 - g.p(14.0) };
            for ((txt, b, fuerte), w) in bs.into_iter().zip(anchos) {
                let z = (bx, yb, w, g.p(28.0));
                let duda = b == Boton::Descartar && c.seguro.is_some();
                let en = g.zona(z, Accion::Charla(id, b));
                l.redondo(z.0, z.1, z.2, z.3, 8.0 * s, if fuerte { if en { t.texto } else { t.acento } } else if en { t.activo } else { t.sobre }, 255);
                g.txt(l, &txt, z.0 as f32 + 12.0 * s, z.1 as f32 + 18.4 * s, 12.0, if fuerte { t.fondo } else if duda { t.rojo } else { t.texto });
                bx += w + g.p(6.0);
            }
            abajo -= g.p(6.0);
        }

        // ── En cola, y lo que ya va en camino ──
        let tecla = if self.cfg.chat_enviar == "ctrl_intro" { "Ctrl+Intro" } else { "Intro" };
        let va = c.yendo.len();
        for i in (0..va + c.cola.len()).rev() {
            let m = if i < va { &c.yendo[i].1 } else { &c.cola[i - va] };
            // Sin tarjeta: el texto suelto y, a la derecha, qué se puede hacer y con qué tecla.
            let hq = g.p(24.0);
            abajo -= hq;
            let cy = (abajo + hq / 2) as f32 + 4.2 * s;
            let mut xq = x0 + col - g.p(14.0);
            if i < va {
                let e = "Enviando";
                xq -= g.ancho(e, 11.5) as i32;
                g.txt(l, e, xq as f32, cy, 11.5, t.apagado);
            } else {
                let q = g.p(20.0);
                xq -= q;
                g.boton(l, Icono::Cerrar, (xq, abajo + (hq - q) / 2, q, q), 9.0, false, Accion::Charla(id, Boton::QuitarCola(i - va)));
                if let Some(corta) = c.fuerza(m) {
                    // La tecla envía el primero; a los demás se les da con el ratón.
                    let (que, con) = (if corta { "interrumpir y enviar" } else { "enviar" }, if i == va { tecla } else { "" });
                    let (w, wt) = (g.ancho(que, 11.5) as i32, if con.is_empty() { 0 } else { g.ancho(con, 11.5) as i32 + g.p(7.0) });
                    xq -= w + wt + g.p(8.0);
                    let en = g.zona((xq - g.p(4.0), abajo, w + wt + g.p(8.0), hq), Accion::Charla(id, Boton::Forzar(i - va)));
                    g.txt(l, que, xq as f32, cy, 11.5, if en { t.texto } else { t.tenue });
                    g.txt(l, con, (xq + w + g.p(7.0)) as f32, cy, 11.5, t.apagado);
                }
            }
            let dice = match (m.sola.as_deref().unwrap_or(m.texto.lines().next().unwrap_or_default()), m.adj.len()) { (t, 0) => t.to_string(), ("", n) => format!("Adjuntos: {n}"), (t, n) => format!("[+{n}] {t}") };
            let x = (x0 + g.p(14.0)) as f32;
            g.txt_max(l, &dice, x, cy, 12.5, xq as f32 - x - 12.0 * s, t.tenue);
        }

        // ── Permiso ──
        let espera = c.permiso.is_some();
        // Desde que se ve, no desde que llegó: así un clic para otra cosa no lo contesta.
        if let Some((_, d)) = &mut c.permiso { d.get_or_insert_with(std::time::Instant::now); }
        if let Some((p, _)) = &c.permiso {
            // Lo invisible se enseña: nadie debería autorizar algo que no ve.
            let det = p.detalle.lines().map(crate::pedidos::claro).collect::<Vec<_>>().join("\n");
            let ancho = col - g.p(48.0);
            let mut d = plano(&det, ancho as f32, Estilo::de(MONO, 12.0, Tono::Texto), g.p(18.0), s, &mut metro(&mut g.fuentes));
            for q in &mut d.lineas { if let Some(t) = q.trozos.first_mut() { if t.t.starts_with("+ ") { t.e.tono = Tono::Verde; } else if t.t.starts_with("- ") { t.e.tono = Tono::Rojo; } } }
            let hd = d.h.min((r.3 / 3).max(g.p(54.0)));
            // Los botones pasan a otra fila si no caben.
            let hb = g.p(30.0);
            let (mut filas, mut bx, mut bs) = (0, 0, vec![]);
            for o in &p.opciones { let w = (g.ancho(&o.texto, 12.5) as i32 + g.p(28.0)).min(col - g.p(28.0)); if bx > 0 && bx + w > col - g.p(28.0) { filas += 1; bx = 0; } bs.push((bx, filas, w)); bx += w + g.p(8.0); }
            let hp = g.p(42.0) + hd + g.p(30.0) + (filas + 1) * (hb + g.p(8.0));
            abajo -= hp + g.p(6.0);
            l.redondo(x0, abajo, col, hp, 14.0 * s, caja, 255);
            l.borde(x0, abajo, col, hp, 14.0 * s, mezclar(t.fondo, t.ambar, 150), 255);
            g.zona((x0, abajo, col, hp), Accion::Panel(id));
            let k = c.turno.as_ref().map_or(c.g.motor.as_str(), |t| &t.motor);
            let (ic, cc, nom) = ag(k);
            let cy = (abajo + g.p(21.0)) as f32;
            g.icono(l, ic, (x0 + g.p(23.0)) as f32, cy, 14.0, cc);
            g.fuentes.texto_max(l, UI_B, 13.0 * s, &format!("{nom} quiere {}", p.titulo), (x0 + g.p(38.0)) as f32, cy + 4.5 * s, col as f32 - 60.0 * s, t.texto);
            let zd = (x0 + g.p(14.0), abajo + g.p(40.0), col - g.p(28.0), hd + g.p(16.0));
            l.redondo(zd.0, zd.1, zd.2, zd.3, 8.0 * s, t.fondo, 255);
            c.v.zona_permiso = zd;
            c.v.tope_permiso = (d.h - hd) as f32;
            c.v.permiso = c.v.permiso.min(c.v.tope_permiso);
            let corte = (zd.0, zd.1 + g.p(8.0), zd.2, hd);
            let v = l.recortar(corte.0, corte.1, corte.2, corte.3);
            pintar_hoja(l, g, &d, (zd.0 + g.p(10.0), corte.1 - c.v.permiso as i32), corte, None, id);
            l.clip = v;
            if c.v.permiso + 1.0 < c.v.tope_permiso { let w = g.p(96.0); let e = (zd.0 + zd.2 - w - g.p(6.0), zd.1 + zd.3 - g.p(24.0), w, g.p(19.0)); l.redondo(e.0, e.1, e.2, e.3, 6.0 * s, t.ambar, 255); g.txt(l, "Hay más abajo", e.0 as f32 + 9.0 * s, e.1 as f32 + 13.5 * s, 11.0, t.fondo); }
            for (i, (o, (bx, f, w))) in p.opciones.iter().zip(bs).enumerate() {
                let z = (x0 + g.p(14.0) + bx, zd.1 + zd.3 + g.p(10.0) + f * (hb + g.p(8.0)), w, hb);
                let en = g.zona(z, Accion::Charla(id, Boton::Permiso(i)));
                let fuerte = i == 0 && o.si;
                l.redondo(z.0, z.1, z.2, z.3, 8.0 * s, if fuerte { if en { t.texto } else { t.acento } } else if en { t.activo } else { t.sobre }, 255);
                g.txt_max(l, &o.texto, (z.0 + g.p(14.0)) as f32, z.1 as f32 + 19.5 * s, 12.5, (w - g.p(27.0)) as f32, if fuerte { t.fondo } else { t.texto });
            }
        }

        // ── Lo hablado ──
        let area = (r.0, r.1, r.2, (abajo - r.1).max(0));
        c.v.area = area;
        c.v.x0 = x0;
        let trabaja = c.fase != Fase::Libre;
        let alto = c.v.armar(&c.g.cosas, trabaja, col, s, &mut g.fuentes, &c.g.cwd, &mut pide) + if trabaja && !espera { g.p(34.0) } else { g.p(6.0) };
        c.v.tope = (alto - area.3).max(0) as f32;
        if !c.v.suelto || c.v.desliza > c.v.tope { c.v.desliza = c.v.tope; }
        let base = area.1 - c.v.desliza as i32;
        let v = l.recortar(area.0, area.1, area.2, area.3);
        if c.g.cosas.is_empty() { Self::pintar_vacia(l, g, id, c, area, x0, col, &casa, &marca, (&sitios, &tonos)); }
        let revisable = c.g.madre.is_none() && c.ocupada.is_none() && hay_otros;
        let sel = c.v.sel.map(|(a, b)| if a <= b { (a, b) } else { (b, a) });
        let bloques = std::mem::take(&mut c.v.bloques);
        for (i, b) in bloques.iter().enumerate() {
            let y = base + b.y;
            if let Some((z, Boton::AceptarNota(k, _))) = b.toques.first() {
                let z = (x0 + z.0, y + z.1, z.2, z.3);
                c.v.propuestas.entry(*k).or_default().ver((area.1 - y, area.1 + area.3 - y), z.1 + z.3 - y, Some(z).filter(|z| recorte(*z, area) == Some(*z)), std::time::Instant::now());
            }
            if y + b.h < area.1 - g.p(40.0) || y > area.1 + area.3 { continue; }
            let en = dentro((x0, y, col, b.h), g.raton.0, g.raton.1) && dentro(area, g.raton.0, g.raton.1);
            for (z, q) in &b.fotos {
                let z = (x0 + z.0, y + z.1, z.2, z.3);
                if let Some(k) = recorte(z, area) { g.zona(k, Accion::Charla(id, tocar(q))); }
                if !es_foto(q) { ficha(l, g, q, z); } else if !c.v.pintar_foto(l, q, z, 12.0 * s) { l.redondo(z.0, z.1, z.2, z.3, 12.0 * s, t.sobre, 255); g.icono(l, Icono::Archivo, (z.0 + z.2 / 2) as f32, (z.1 + z.3 / 2) as f32, 18.0, t.apagado); }
            }
            let cosa = &c.g.cosas[b.de];
            if let (Cosa::Yo { .. }, Some(p), Some(u)) = (cosa, b.hoja.lineas.first(), b.hoja.lineas.last()) { l.redondo(x0 + b.x - g.p(14.0), y + p.y - g.p(9.0), b.w + g.p(28.0), u.y + u.h - p.y + g.p(18.0), 14.0 * s, mezclar(t.fondo, t.texto, 22), 255); }
            if let Cosa::Nota(n) = cosa { g.icono(l, if n.starts_with(super::AHORA_EN) { Icono::Carpeta } else { Icono::Rama }, x0 as f32 + 7.0 * s, y as f32 + 13.0 * s, 12.0, t.apagado); }
            if let Cosa::Memoria { deshecha, .. } = cosa {
                l.redondo(x0, y, col, b.hoja.h + g.p(20.0), 10.0 * s, mezclar(t.fondo, t.acento, if *deshecha { 8 } else { 20 }), 255);
                g.icono(l, Icono::Grafo, (x0 + g.p(19.0)) as f32, y as f32 + 19.5 * s, 14.0, if *deshecha { t.apagado } else { t.acento });
            }
            if let Cosa::Fin { falla: Some(_), .. } = cosa { if !b.hoja.lineas.is_empty() {
                l.redondo(x0, y, col, b.hoja.h + g.p(20.0), 10.0 * s, mezclar(t.fondo, t.rojo, 26), 255);
                g.icono(l, Icono::Info, (x0 + g.p(19.0)) as f32, y as f32 + 19.5 * s, 14.0, t.rojo);
            } }
            for ((ax, ay, aw, ah), q) in &b.hoja.adornos {
                let z = (x0 + b.x + ax, y + ay, *aw, *ah);
                if recorte(z, area).is_none() { continue; }
                match q {
                    Adorno::Codigo(n) => { l.redondo(z.0, z.1, z.2, z.3, 9.0 * s, mezclar(t.fondo, t.texto, 14), 255); l.borde(z.0, z.1, z.2, z.3, 9.0 * s, t.linea, 255); if en { let q = g.p(24.0); let k = (z.0 + z.2 - q - g.p(5.0), z.1 + g.p(5.0), q, q); if recorte(k, area) == Some(k) { g.boton(l, Icono::Copiar, k, 12.0, false, Accion::Charla(id, Boton::Codigo(b.de, *n))); } } }
                    Adorno::Cita => l.redondo(z.0, z.1, z.2, z.3, 1.5 * s, t.activo, 255),
                    Adorno::Raya => l.rect(z.0, z.1, z.2, 1, t.linea),
                    Adorno::Celda => l.borde(z.0, z.1, z.2, z.3, 0.0, t.linea, 255),
                    Adorno::Foto(p) => if c.v.pintar_foto(l, p, z, 9.0 * s) { if let Some(k) = recorte(z, area) { g.zona(k, Accion::Charla(id, Boton::Lupa(p.clone()))); } } else {
                        l.redondo(z.0, z.1, z.2, z.3, 9.0 * s, mezclar(t.fondo, t.texto, 14), 255);
                        l.borde(z.0, z.1, z.2, z.3, 9.0 * s, t.linea, 255);
                        let q = if pagina::es(p) { "Dibujando la página…" } else { "Cargando la imagen…" };
                        let (cx, cy) = (z.0 as f32 + (z.2 as f32 - g.ancho(q, 12.5) - 16.0 * s) / 2.0, (z.1 + z.3 / 2) as f32);
                        crate::interfaz::giro(l, g, cx, cy);
                        g.txt(l, q, cx + 16.0 * s, cy + 4.4 * s, 12.5, t.tenue);
                    },
                }
            }
            for (z, q) in &b.toques {
                let z = (x0 + z.0, y + z.1, z.2, z.3);
                let Some(k) = recorte(z, area) else { continue };
                let en = g.zona(k, Accion::Charla(id, q.clone()));
                if let Boton::Pedirselo(k) | Boton::Entrar(k) = q { l.redondo(z.0, z.1, z.2, z.3, 8.0 * s, if en { t.activo } else { t.sobre }, 255); g.txt(l, &format!("{} {}", if matches!(q, Boton::Entrar(_)) { "Abrir" } else { "Pedírselo a" }, nombre_motor(k)), z.0 as f32 + 13.0 * s, z.1 as f32 + 18.4 * s, 12.0, t.texto); continue; }
                if !de_nota(q).is_empty() { let fuerte = matches!(q, Boton::AceptarNota(_, true)); l.redondo(z.0, z.1, z.2, z.3, 8.0 * s, if fuerte { if en { t.texto } else { t.acento } } else if en { t.activo } else { t.sobre }, 255); g.txt(l, de_nota(q), z.0 as f32 + 13.0 * s, z.1 as f32 + 18.4 * s, 12.0, if fuerte { t.fondo } else { t.texto }); continue; }
                if en { l.redondo(z.0 - g.p(4.0), z.1, z.2 + g.p(8.0), z.3, 6.0 * s, t.sobre, 255); }
                let Boton::Plegar(k) = q else { continue };
                let (cx, cy) = (z.0 as f32 + 8.0 * s, z.1 as f32 + z.3 as f32 / 2.0);
                let abierto = c.v.abiertos.contains(k);
                if *k < 1_000_000 || en || abierto { g.icono(l, if abierto { Icono::Abajo } else { Icono::Derecha }, cx, cy, 10.0, t.tenue); }
                else if let Some(Cosa::Paso { salida, .. }) = c.g.cosas.get(k - 1_000_000) { l.circulo(cx, cy, 2.8 * s, match salida { Some((_, true)) => t.rojo, Some(_) => t.verde, None if trabaja => t.ambar, None => t.apagado }); }
            }
            let ss = sel.filter(|(a, b)| (a.0..=b.0).contains(&i)).map(|(a, b)| (if i == a.0 { (a.1, a.2) } else { (0, 0) }, if i == b.0 { (b.1, b.2) } else { (usize::MAX - 1, usize::MAX) }));
            pintar_hoja(l, g, &b.hoja, (x0 + b.x, y), area, ss, id);
            // Quién contestó, en cuánto tiempo, y copiar.
            if let Cosa::Fin { de, modelo, ms, falla } = cosa {
                let cy = (y + b.h - g.p(16.0)) as f32;
                let (ic, cc, nom) = ag(de);
                g.icono(l, ic, x0 as f32 + 7.0 * s, cy, 11.0, cc);
                let mut q = nom.to_string();
                if let Some(m) = suelta.get(de).and_then(|v| v.iter().find(|q| q.0 == *modelo)).map(|q| super::modelos::bonito(&q.1)) { q += &format!(" · {m}"); }
                if *ms > 0 { q += &format!(" · {}", duracion(*ms)); }
                if falla.as_deref() == Some("Detenido") { q += " · detenido"; }
                let x = g.txt(l, &q, x0 as f32 + 19.0 * s, cy + 4.0 * s, 11.0, t.apagado);
                if let Some(k) = c.g.cosas[..b.de].iter().rposition(|c| !matches!(c, Cosa::Paso { .. })).filter(|k| matches!(c.g.cosas[*k], Cosa::Dice { .. })) {
                    let w = g.p(22.0);
                    let z = (x as i32 + g.p(6.0), cy as i32 - w / 2, w, w);
                    if recorte(z, area) == Some(z) { g.boton(l, Icono::Copiar, z, 11.0, false, Accion::Charla(id, Boton::Copiar(k))); }
                    // Solo en la última: revisar algo ya superado no sirve.
                    if b.a + 1 == c.g.cosas.len() && falla.is_none() && revisable && !trabaja && matches!(&c.g.cosas[k], Cosa::Dice { de, .. } if de != super::ejecutar::DE) {
                        let f = "Que otro lo revise";
                        let wf = g.ancho(f, 11.0) as i32 + g.p(33.0);
                        let z = (z.0 + w + g.p(4.0), z.1, wf, w);
                        if z.0 + wf <= x0 + col && recorte(z, area) == Some(z) {
                            let en = g.zona(z, Accion::Charla(id, Boton::Revisar));
                            if en { l.redondo(z.0, z.1, z.2, z.3, 6.0 * s, t.sobre, 255); }
                            let k = if en { t.texto } else { t.apagado };
                            g.icono(l, Icono::EscudoSi, (z.0 + g.p(12.0)) as f32, cy, 12.0, k);
                            g.txt(l, f, (z.0 + g.p(23.0)) as f32, cy + 4.0 * s, 11.0, k);
                        }
                    }
                }
            }
        }
        c.v.bloques = bloques;
        if trabaja && !espera {
            let cy = (base + alto - g.p(20.0)) as f32;
            let k = c.turno.as_ref();
            let (_, cc, nom) = ag(k.map_or(c.g.motor.as_str(), |t| &t.motor));
            crate::interfaz::giro(l, g, x0 as f32 + 7.0 * s, cy);
            let q = if c.fase == Fase::Abre { format!("Abriendo {nom}…") } else if k.is_some_and(|t| t.parado) { "Deteniendo…".into() } else { format!("{nom} está trabajando") };
            let x = g.txt(l, &q, x0 as f32 + 19.0 * s, cy + 4.2 * s, 12.0, mezclar(t.tenue, cc, 110));
            if let Some(d) = k.map(|t| t.desde) { let w = g.ancho("59m", 11.5); g.reloj(l, d, x + w + 10.0 * s, cy + 4.2 * s, 11.5, t.apagado); }
        }
        // Cuánto hay y por dónde se va.
        if let Some((ya, al)) = c.v.asa() {
            let en = g.zona(g.carril(area), Accion::Rodar(id)) || rodando;
            let an = g.p(if en { 7.0 } else { 4.0 });
            l.redondo(area.0 + area.2 - g.p(5.0) - an, ya as i32, an, al as i32, an as f32 / 2.0, t.tenue, if en { 200 } else { 130 });
        }
        l.clip = v;
        if c.v.suelto && c.v.tope - c.v.desliza > 80.0 * s {
            let q = g.p(30.0);
            let z = (x0 + col / 2 - q / 2, area.1 + area.3 - q - g.p(8.0), q, q);
            let en = g.zona(z, Accion::Charla(id, Boton::AlFinal));
            let (cx, cy, ra) = (z.0 as f32 + q as f32 / 2.0, z.1 as f32 + q as f32 / 2.0, q as f32 / 2.0);
            l.circulo(cx, cy, ra + 1.0, t.linea);
            l.circulo(cx, cy, ra, if en { t.activo } else { caja });
            g.icono(l, Icono::Abajo, cx, cy, 13.0, t.texto);
        }
        // ── Lo que se ofrece al escribir «@» o «/» ──
        if let Some(q) = c.sug.as_ref().filter(|_| activo) {
            let hq = g.p(30.0);
            let n = q.ops.len() as i32;
            let (hs, ys) = (n * hq + g.p(10.0), y - n * hq - g.p(16.0));
            for i in 1..=6 { l.redondo(x0 - i, ys - i + g.p(3.0), col + 2 * i, hs + 2 * i, 12.0 * s + i as f32, 0, 12); }
            l.redondo(x0, ys, col, hs, 12.0 * s, mezclar(t.fondo, t.texto, 20), 255);
            l.borde(x0, ys, col, hs, 12.0 * s, t.activo, 255);
            g.zona((x0, ys, col, hs), Accion::Panel(id));
            let orden = c.campo.t.starts_with('/');
            for (i, (nom, det)) in q.ops.iter().enumerate() {
                let z = (x0 + g.p(5.0), ys + g.p(5.0) + i as i32 * hq, col - g.p(10.0), hq);
                let en = g.zona(z, Accion::Charla(id, Boton::Sugerencia(i)));
                if en || i == q.sel { l.redondo(z.0, z.1, z.2, z.3, 8.0 * s, if i == q.sel { t.activo } else { t.sobre }, 255); }
                let cy = (z.1 + hq / 2) as f32 + 4.3 * s;
                let mut x = z.0 as f32 + 11.0 * s;
                if !orden { g.icono(l, if c.campo.t.starts_with("!cd ") { Icono::Carpeta } else { Icono::Archivo }, x + 5.0 * s, cy - 4.3 * s, 12.0, t.tenue); x += 18.0 * s; }
                let nom = if orden { format!("/{nom}") } else { nom.clone() };
                let wn = g.ancho(&nom, 12.5).min(col as f32 * 0.6);
                g.txt_max(l, &nom, x, cy, 12.5, wn + 1.0, t.texto);
                x += wn + 10.0 * s;
                g.txt_max(l, det, x, cy, 11.5, (z.0 + z.2) as f32 - x - 10.0 * s, t.apagado);
            }
        }
        g.s = normal;
        // Las fotos nuevas se preparan aparte, unas pocas a la vez: cada página abre un navegador.
        if !pide.is_empty() {
            for p in &pide { c.v.fotos.insert(p.clone(), None); c.v.pendientes.insert(p.clone()); }
            let (hilos, cola) = (pide.len().min(A_LA_VEZ), std::sync::Arc::new(std::sync::Mutex::new(std::collections::VecDeque::from(pide))));
            for _ in 0..hilos {
                let (cola, px) = (cola.clone(), self.proxy.clone());
                std::thread::spawn(move || loop {
                    let Some(p) = cola.lock().unwrap().pop_front() else { break };
                    let im = leer_foto(&p);
                    let _ = px.send_event(Aviso::FotoCharla(id, p, im));
                });
            }
        }
    }
    /// Arriba, siempre a la vista: en qué proyecto y en qué rama se está. Devuelve lo que queda para el chat.
    fn pintar_cabeza(l: &mut Lienzo, g: &mut Grafico, id: u32, r: Rect, casa: &Path, marca: &Option<(String, u32)>, c: &Charla) -> Rect {
        let (t, s, h) = (g.t, g.s, g.p(38.0));
        if r.3 < g.p(260.0) { return r; }
        let by = r.1 as f32 + 23.5 * s;
        let cy = (r.1 + h / 2) as f32;
        l.rect(r.0, r.1 + h - 1, r.2, 1, t.linea);
        let sin = casa == crate::config::home();
        let nom = if sin { "Sin proyecto".into() } else { marca.as_ref().map_or_else(|| crate::app::corta(casa), |m| m.0.clone()) };
        // La rama, a la derecha: la de la tarea si trabaja en una copia.
        let rama = c.g.tarea.as_ref().map(|t| t.rama.clone()).or_else(|| c.rama.clone());
        let mut fin = (r.0 + r.2 - g.p(16.0)) as f32;
        if let Some(q) = rama.filter(|_| r.2 > g.p(420.0)) {
            let w = g.ancho(&q, 11.5).min(200.0 * s);
            let k = if c.g.tarea.is_some() { t.acento } else { t.tenue };
            g.txt_max(l, &q, fin - w, by, 11.5, w + 1.0, k);
            g.icono(l, Icono::Rama, fin - w - 11.0 * s, cy, 12.0, k);
            fin -= w + 34.0 * s;
        }
        let x = r.0 + g.p(10.0);
        let w = g.fuentes.ancho(UI_B, 13.0 * s, &nom).min((fin - x as f32) * 0.55);
        let z = (x, r.1 + g.p(5.0), w as i32 + g.p(48.0), h - g.p(10.0));
        let en = g.zona(z, Accion::Charla(id, Boton::Proyecto));
        let tono = marca.as_ref().map_or(if sin { t.tenue } else { t.acento }, |m| m.1);
        if en { l.redondo(z.0, z.1, z.2, z.3, 7.0 * s, t.sobre, 255); }
        g.icono(l, Icono::Carpeta, (x + g.p(15.0)) as f32, cy, 14.0, tono);
        g.fuentes.texto_max(l, UI_B, 13.0 * s, &nom, (x + g.p(28.0)) as f32, by, w + 1.0, t.texto);
        g.icono(l, Icono::Abajo, (z.0 + z.2 - g.p(11.0)) as f32, cy, 9.0, t.apagado);
        let mut x = (z.0 + z.2 + g.p(10.0)) as f32;
        // En un proyecto de varias carpetas, en cuál está.
        let sub = crate::app::corta(casa);
        if !sin && marca.is_some() && sub.to_lowercase() != nom.to_lowercase() && fin > x + 200.0 * s {
            g.icono(l, Icono::Derecha, x, cy, 9.0, t.apagado);
            let w = g.ancho(&sub, 12.5).min(160.0 * s);
            g.txt_max(l, &sub, x + 13.0 * s, by, 12.5, w + 1.0, t.texto);
            x += w + 25.0 * s;
        }
        g.icono(l, Icono::Derecha, x, cy, 9.0, t.apagado);
        if fin > x + 40.0 * s { g.txt_max(l, &c.titulo(), x + 13.0 * s, by, 12.5, fin - x - 13.0 * s, t.tenue); }
        (r.0, r.1 + h, r.2, r.3 - h)
    }
    fn pintar_vacia(l: &mut Lienzo, g: &mut Grafico, id: u32, c: &Charla, a: Rect, x0: i32, col: i32, casa: &Path, marca: &Option<(String, u32)>, (sitios, tonos): (&[(String, PathBuf)], &[Option<u32>])) {
        let (t, s) = (g.t, g.s);
        let hf = g.p(40.0);
        let n = c.recientes.len().min(((a.3 - g.p(150.0)) / hf).max(0) as usize) as i32;
        let alto = g.p(70.0) + if n > 0 { g.p(38.0) + n * hf } else { 0 };
        let mut y = a.1 + ((a.3 - alto) / 2).max(g.p(20.0));
        // El proyecto va en la pregunta, y al tocarlo se cambia.
        let sin = casa == crate::config::home();
        let nom = marca.as_ref().map_or_else(|| crate::app::corta(casa), |m| m.0.clone());
        let tono = marca.as_ref().map_or(t.acento, |m| m.1);
        let (a1, a2) = if sin { ("¿En qué ", "proyecto") } else { ("¿Qué hacemos en ", nom.as_str()) };
        let a3 = if sin { " trabajamos?" } else { "?" };
        let tam = 22.0 * s;
        let (w1, w3) = (g.fuentes.ancho(UI_B, tam, a1), g.fuentes.ancho(UI_B, tam, a3));
        let w2 = g.fuentes.ancho(UI_B, tam, a2).min(col as f32 - w1 - w3 - 44.0 * s);
        let (w1, flecha) = (w1 + 5.0 * s, 18.0 * s);
        let x = x0 as f32 + (col as f32 - w1 - w2 - w3 - flecha) / 2.0;
        let by = (y + g.p(24.0)) as f32;
        g.fuentes.texto(l, UI_B, tam, a1, x, by, t.texto);
        let z = ((x + w1) as i32 - g.p(6.0), y - g.p(3.0), (w2 + flecha) as i32 + g.p(10.0), g.p(37.0));
        let en = g.zona(z, Accion::Charla(id, Boton::Proyecto));
        l.redondo(z.0, z.1, z.2, z.3, 9.0 * s, mezclar(t.fondo, tono, if en { 60 } else { 32 }), 255);
        g.fuentes.texto_max(l, UI_B, tam, a2, x + w1, by, w2 + 1.0, tono);
        g.icono(l, Icono::Abajo, x + w1 + w2 + 10.0 * s, by - 7.0 * s, 11.0, tono);
        g.fuentes.texto(l, UI_B, tam, a3, x + w1 + w2 + flecha + 5.0 * s, by, t.texto);
        // Debajo, dónde está; o, si no hay proyecto, los de siempre a un toque.
        if sitios.is_empty() {
            let sub = if sin { "Estás en tu carpeta personal. Toca «proyecto» para elegir dónde trabajar.".to_string() } else { super::bonita(casa) + &match c.hermanas.len() { 0 => String::new(), 1 => "  y 1 carpeta más".into(), n => format!("  y {n} carpetas más") } + &c.rama.as_ref().map_or(String::new(), |r| format!("  ·  rama {r}")) };
            let w = g.ancho(&sub, 12.5).min(col as f32);
            g.txt_max(l, &sub, x0 as f32 + (col as f32 - w) / 2.0, (y + g.p(56.0)) as f32, 12.5, col as f32, t.tenue);
        } else {
            let mut v: Vec<(String, f32)> = vec![];
            let mut total = 0.0;
            let mas = "Proyecto nuevo";
            let wm = g.ancho(mas, 12.0) + 38.0 * s;
            total += wm + 8.0 * s;
            for (n, _) in sitios { let n = n.clone(); let w = g.ancho(&n, 12.0).min(150.0 * s) + 38.0 * s; if total + w > col as f32 { break; } total += w + 8.0 * s; v.push((n, w)); }
            let mut x = x0 as f32 + (col as f32 - total + 8.0 * s) / 2.0;
            for (((n, w), (_, d)), tono) in v.iter().zip(sitios).zip(tonos) {
                let z = (x as i32, y + g.p(44.0), *w as i32, g.p(27.0));
                let en = g.zona(z, Accion::Charla(id, Boton::EnProyecto(d.clone())));
                l.redondo(z.0, z.1, z.2, z.3, 13.5 * s, if en { t.activo } else { t.sobre }, 255);
                g.icono(l, Icono::Carpeta, x + 16.0 * s, (z.1 + z.3 / 2) as f32, 12.0, tono.unwrap_or(t.tenue));
                g.txt_max(l, n, x + 27.0 * s, z.1 as f32 + 17.7 * s, 12.0, w - 36.0 * s, t.texto);
                x += w + 8.0 * s;
            }
            let z = (x as i32, y + g.p(44.0), wm as i32, g.p(27.0));
            let en = g.zona(z, Accion::Menu(crate::app::Orden::NuevoProyecto));
            if en { l.redondo(z.0, z.1, z.2, z.3, 13.5 * s, t.activo, 255); }
            l.borde(z.0, z.1, z.2, z.3, 13.5 * s, t.activo, 255);
            g.icono(l, Icono::Mas, x + 16.0 * s, (z.1 + z.3 / 2) as f32, 11.0, t.tenue);
            g.txt(l, mas, x + 27.0 * s, z.1 as f32 + 17.7 * s, 12.0, if en { t.texto } else { t.tenue });
        }
        if n == 0 { return; }
        y += g.p(98.0);
        g.txt(l, "Recientes", (x0 + g.p(10.0)) as f32, y as f32, 11.5, t.apagado);
        y += g.p(10.0);
        for r in c.recientes.iter().take(n as usize) {
            let z = (x0, y, col, hf);
            let en = g.zona(z, Accion::Charla(id, Boton::Abrir(r.id.clone())));
            if en { l.redondo(z.0, z.1, z.2, z.3, 9.0 * s, t.sobre, 255); }
            let cy = (y + hf / 2) as f32;
            let q = &AGENTES[motor::agente(&r.motor) as usize];
            g.icono(l, q.icono, (x0 + g.p(19.0)) as f32, cy, 13.0, q.color);
            let w = g.reloj(l, r.t, (x0 + col - g.p(12.0)) as f32, cy + 4.2 * s, 11.0, t.apagado);
            let w = w + 12.0 * s + g.der(l, &crate::app::corta(&r.casa()), (x0 + col - g.p(24.0)) as f32 - w, cy + 4.2 * s, 11.0, t.apagado);
            g.txt_max(l, &r.titulo, (x0 + g.p(36.0)) as f32, cy + 4.5 * s, 13.0, col as f32 - w - 64.0 * s, if en { t.texto } else { mezclar(t.fondo, t.texto, 215) });
            y += hf;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::config::Config;
    /// La columna centrada en un panel de 1116 a la derecha de la barra, como en una pantalla de 1366.
    fn vista(s: f32) -> (Vista, Grafico, i32) {
        let mut g = Grafico::new(&Config::default(), s);
        let r = (250, 40, 1116, 700);
        let col = (r.2 - g.p(32.0)).min(g.p(760.0));
        let x0 = r.0 + (r.2 - col) / 2;
        let cosas = [
            Cosa::Yo { texto: "Hola, ¿qué tal?".into(), adj: vec![], de: "claude".into() },
            Cosa::Dice { texto: "# Título\nUna **negrita** con `código` y ✅ emoji\n\n- lista uno\n  - dentro\n1. número\n\n> cita\n\n```\nfn a() {}\n```\n\n| uno | dos |\n|---|---|\n| tres | cuatro cinco |".into(), de: "claude".into() },
            Cosa::Nota("Una nota".into()),
        ];
        let mut v = Vista { area: r, x0, s, ..Default::default() };
        v.armar(&cosas, false, col, s, &mut g.fuentes, Path::new("/"), &mut vec![]);
        (v, g, x0)
    }
    /// De qué x a qué x queda pintado lo marcado en ese renglón, leído de los píxeles.
    fn marcado(v: &Vista, g: &mut Grafico, x0: i32, i: usize, k: usize, a: usize, b: usize) -> Option<(f32, f32, f32)> {
        let q = &v.bloques[i];
        let (w, h) = (1366, 768);
        let mut buf = vec![0; (w * h) as usize];
        let y = v.area.1 - v.desliza as i32 + q.y;
        pintar_hoja(&mut Lienzo::new(&mut buf, w, h), g, &q.hoja, (x0 + q.x, y), v.area, Some(((k, a), (k, b))), 1);
        let fila = y + q.hoja.lineas[k].y;
        let xs: Vec<i32> = (0..w).filter(|x| buf[(fila * w + x) as usize] != 0).collect();
        Some((*xs.first()? as f32, (*xs.last()? + 1) as f32, fila as f32 + 4.0))
    }
    #[test]
    fn se_marca_lo_que_esta_bajo_el_raton() {
        for s in [1.0, 1.1, 1.25] {
            let (v, mut g, x0) = vista(s);
            for i in 0..v.bloques.len() { for k in 0..v.bloques[i].hoja.lineas.len() { for n in 0..v.bloques[i].hoja.lineas[k].letras() {
                let Some((a, b, y)) = marcado(&v, &mut g, x0, i, k, n, n + 1) else { panic!("no se pintó {i} {k} {n}") };
                let en = |x: f32, f: &mut Fuentes| v.sitio(x, y, s, f);
                let w = b - a;
                assert_eq!(en(a + w * 0.2, &mut g.fuentes), Some(Sitio(i, k, n)), "escala {s}, pintada de {a} a {b}");
                assert_eq!(en(b - w * 0.2, &mut g.fuentes), Some(Sitio(i, k, n + 1)), "escala {s}, pintada de {a} a {b}");
            } } }
        }
    }
    #[test]
    fn se_copia_lo_marcado() {
        let (mut v, mut g, x0) = vista(1.0);
        // De «negrita» a «lista», en los dos sentidos.
        let (a, _, ya) = marcado(&v, &mut g, x0, 1, 1, 4, 11).unwrap();
        let (_, b, yb) = marcado(&v, &mut g, x0, 1, 2, 2, 7).unwrap();
        let (a, b) = (v.sitio(a, ya, 1.0, &mut g.fuentes).unwrap(), v.sitio(b, yb, 1.0, &mut g.fuentes).unwrap());
        for par in [(a, b), (b, a)] { v.sel = Some(par); assert_eq!(v.seleccion().as_deref(), Some("negrita con código y ✅ emoji\n\n• lista")); }
    }
    #[test]
    fn mientras_llega_deja_su_hueco() {
        let (mut v, mut pide) = (Vista::default(), vec![]);
        let p = Path::new("/a/b.html");
        assert_eq!(v.foto_o_hueco(p, 640, 560, &mut pide), Some((640, 400)));
        assert_eq!(pide, [p]);
        (v.fotos.insert(p.into(), None), v.pendientes.insert(p.into()));
        assert_eq!(v.foto_o_hueco(p, 640, 560, &mut pide), Some((640, 400)));
        // Si no se pudo, vuelve a ser un enlace. Si llegó, ocupa lo mismo.
        v.poner_foto(p.into(), None);
        assert_eq!(v.foto_o_hueco(p, 640, 560, &mut pide), None);
        v.poner_foto(p.into(), Some(image::RgbaImage::new(1280, 800)));
        assert_eq!((v.foto_o_hueco(p, 640, 560, &mut pide), pide.len()), (Some((640, 400)), 1));
    }
    #[test]
    fn la_barra_se_arrastra() {
        let mut v = Vista { area: (0, 100, 800, 500), s: 1.0, ..Default::default() };
        assert!(v.asa().is_none());
        (v.tope, v.desliza) = (1500.0, 1500.0);
        assert_eq!(v.asa(), Some((475.0, 125.0)));
        // Arriba del todo, a la mitad y al final, donde vuelve a seguir lo que llega.
        v.rodar(100.0);
        assert!(v.desliza == 0.0 && v.suelto);
        v.rodar(287.5);
        assert_eq!((v.desliza, v.asa().unwrap().0), (750.0, 287.5));
        v.rodar(9999.0);
        assert!(v.desliza == 1500.0 && !v.suelto);
        // En una conversación larguísima el asa no se hace invisible.
        v.tope = 1e6;
        assert_eq!(v.asa().unwrap().1, 24.0);
    }
    #[test]
    fn una_nota_se_acepta_vista_y_quieta() {
        let t = std::time::Instant::now();
        let d = |n| t + std::time::Duration::from_millis(n);
        let z = (0, 300, 60, 28);
        let mut p = Propuesta::default();
        assert!(!p.entera() && !p.quieta(d(900)));
        // Solo se ve el final, que es donde está el botón.
        p.ver((500, 900), 800, Some(z), t);
        assert!(!p.entera() && p.quieta(d(400)));
        // Saltar al principio no basta: falta lo de en medio.
        p.ver((-10, 390), 800, None, d(500));
        p.ver((500, 900), 800, Some(z), d(600));
        assert!(!p.entera() && !p.quieta(d(900)) && p.quieta(d(1000)));
        p.ver((200, 600), 800, None, d(1100));
        p.ver((500, 900), 800, Some(z), d(1200));
        assert!(p.entera());
        // Si el botón se mueve, se vuelve a esperar. Si la nota cambia de forma, se vuelve a mirar.
        p.ver((490, 890), 800, Some((0, 310, 60, 28)), d(2000));
        assert!(p.entera() && !p.quieta(d(2399)) && p.quieta(d(2400)));
        p.ver((490, 890), 900, Some(z), d(3000));
        assert!(!p.entera());
    }
}
