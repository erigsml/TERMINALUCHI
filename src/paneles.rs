//! Los paneles de una pestaña: el mosaico de arriba y los grupos de terminales de abajo.
use crate::app::{App, Item, Menu, Orden, Pestana, Rect, dentro};
use crate::atajos::{Atajo, Hacia};
use crate::avisos::{ARCHIVOS, Tipo};

/// Lo menos que mide una terminal al dividir, en columnas y filas.
const MINIMO: (i32, i32) = (24, 5);
/// El aire entre paneles, sin escalar.
const AIRE: f32 = 5.0;

#[derive(Debug, PartialEq)]
pub enum Nodo { Hoja(u32), Div { id: u32, lado: bool, r: f32, a: Box<Nodo>, b: Box<Nodo> } }
impl Nodo {
    pub fn hojas(&self, v: &mut Vec<u32>) {
        match self { Nodo::Hoja(i) => v.push(*i), Nodo::Div { a, b, .. } => { a.hojas(v); b.hojas(v) } }
    }
    pub fn lista(&self) -> Vec<u32> { let mut v = vec![]; self.hojas(&mut v); v }
    /// `e`: el aire que queda entre dos paneles.
    pub fn repartir(&self, r: Rect, e: i32, v: &mut Vec<(u32, Rect)>, d: &mut Vec<Divisor>) {
        match self {
            Nodo::Hoja(i) => v.push((*i, r)),
            Nodo::Div { id, lado, r: p, a, b } => {
                let (x, y, w, h) = r;
                if *lado {
                    let k = ((w - e) as f32 * p) as i32;
                    a.repartir((x, y, k, h), e, v, d);
                    b.repartir((x + k + e, y, w - k - e, h), e, v, d);
                    d.push(Divisor { id: *id, lado: true, r: (x + k, y, e, h), de: r });
                } else {
                    let k = ((h - e) as f32 * p) as i32;
                    a.repartir((x, y, w, k), e, v, d);
                    b.repartir((x, y + k + e, w, h - k - e), e, v, d);
                    d.push(Divisor { id: *id, lado: false, r: (x, y + k, w, e), de: r });
                }
            }
        }
    }
    pub fn dividir(&mut self, hoja: u32, nueva: u32, id: u32, lado: bool) {
        match self {
            Nodo::Hoja(i) if *i == hoja => *self = Nodo::Div { id, lado, r: 0.5, a: Box::new(Nodo::Hoja(hoja)), b: Box::new(Nodo::Hoja(nueva)) },
            Nodo::Div { a, b, .. } => { a.dividir(hoja, nueva, id, lado); b.dividir(hoja, nueva, id, lado) }
            _ => {}
        }
    }
    /// Quita una hoja; `None` si no quedó nada.
    pub fn quitar(self, hoja: u32) -> Option<Nodo> {
        match self {
            Nodo::Hoja(i) => (i != hoja).then_some(Nodo::Hoja(i)),
            Nodo::Div { id, lado, r, a, b } => match (a.quitar(hoja), b.quitar(hoja)) {
                (Some(a), Some(b)) => Some(Nodo::Div { id, lado, r, a: Box::new(a), b: Box::new(b) }),
                (a, b) => a.or(b),
            },
        }
    }
    /// La hoja que ocupará el sitio de otra cuando se quite.
    pub fn hereda(&self, hoja: u32) -> Option<u32> {
        let Nodo::Div { a, b, .. } = self else { return None };
        if **a == Nodo::Hoja(hoja) { return b.lista().first().copied(); }
        if **b == Nodo::Hoja(hoja) { return a.lista().last().copied(); }
        a.hereda(hoja).or_else(|| b.hereda(hoja))
    }
    fn mover(&mut self, div: u32, nuevo: f32) {
        if let Nodo::Div { id, r, a, b, .. } = self {
            if *id == div { *r = nuevo.clamp(0.1, 0.9) } else { a.mover(div, nuevo); b.mover(div, nuevo) }
        }
    }
    /// Todas las hojas con el mismo ancho, si están una al lado de otra. Devuelve cuántas son.
    fn emparejar(&mut self) -> usize {
        let Nodo::Div { r, a, b, .. } = self else { return 1 };
        let (x, y) = (a.emparejar(), b.emparejar());
        *r = x as f32 / (x + y) as f32;
        x + y
    }
}

pub struct Divisor { pub id: u32, /** Separa izquierda de derecha. */ pub lado: bool, pub r: Rect, /** Lo que reparte. */ pub de: Rect }
/// Dónde va cada panel a la vista.
#[derive(Default)]
pub struct Reparto { pub hojas: Vec<(u32, Rect)>, /** De dentro hacia fuera. */ pub divs: Vec<Divisor>, /** El panel de abajo, el alto de su cabecera y el ancho de su lista. */ pub pie: Option<(Rect, i32, i32)> }
impl Reparto { fn de(&self, id: u32) -> Option<Rect> { self.hojas.iter().find(|h| h.0 == id).map(|h| h.1) } }

/// Panel de terminales de abajo, como el de VS Code. Se esconde sin cerrar nada.
/// Las de un grupo se ven a la vez, una al lado de otra.
pub struct Abajo { pub grupos: Vec<Nodo>, /** La última que se usó: se ve su grupo. */ pub act: u32, pub visible: bool, pub alto: f32, /** Las elegidas con Ctrl+clic en la lista, para juntarlas o separarlas de una vez. */ pub marcadas: Vec<u32> }
impl Abajo {
    /// `None` si no hay ninguna.
    pub fn nuevo(grupos: Vec<Nodo>, alto: f32) -> Option<Abajo> { let act = *grupos.first()?.lista().first()?; Some(Abajo { grupos, act, visible: true, alto, marcadas: vec![] }) }
    pub fn ids(&self) -> Vec<u32> { self.grupos.iter().flat_map(|g| g.lista()).collect() }
    fn grupo(&self, id: u32) -> Option<usize> { self.grupos.iter().position(|g| g.lista().contains(&id)) }
    /// Las de su grupo, con ella incluida.
    pub fn juntas(&self, id: u32) -> Vec<u32> { self.grupo(id).map(|g| self.grupos[g].lista()).unwrap_or_default() }
    pub fn sumar(&mut self, id: u32) { self.grupos.push(Nodo::Hoja(id)); self.act = id; }
    fn dividir(&mut self, hoja: u32, nueva: u32, div: u32) {
        let Some(g) = self.grupo(hoja) else { return };
        self.grupos[g].dividir(hoja, nueva, div, true);
        self.grupos[g].emparejar();
        self.act = nueva;
    }
    /// La saca de la lista. Si era la activa, sigue la de al lado, mejor si es de su grupo.
    pub fn quitar(&mut self, id: u32) {
        self.marcadas.retain(|i| *i != id);
        if self.act == id {
            let v = Some(self.juntas(id)).filter(|v| v.len() > 1).unwrap_or_else(|| self.ids());
            if let Some(i) = v.iter().position(|x| *x == id) { self.act = v.get(i + 1).or(v[..i].last()).copied().unwrap_or(0); }
        }
        self.grupos = std::mem::take(&mut self.grupos).into_iter().filter_map(|g| g.quitar(id)).collect();
    }
    /// Marca o desmarca una. La primera vez cuenta también la activa, como en VS Code.
    pub fn marcar(&mut self, id: u32) {
        if self.marcadas.is_empty() && self.act != id { self.marcadas.push(self.act); }
        if self.marcadas.contains(&id) { self.marcadas.retain(|i| *i != id); } else { self.marcadas.push(id); }
    }
    /// Las marcadas, en el orden de la lista.
    fn elegidas(&self) -> Vec<u32> { self.ids().into_iter().filter(|i| self.marcadas.contains(i)).collect() }
    /// Cómo quedaría el grupo al juntarlas: el de la primera, con las demás detrás.
    fn juntas_todas(&self) -> Vec<u32> {
        let e = self.elegidas();
        let mut v = e.first().map_or(vec![], |i| self.juntas(*i));
        v.extend(e.into_iter().filter(|i| !v.contains(i)).collect::<Vec<_>>());
        v
    }
    /// Pasa al final del grupo de otra.
    fn juntar(&mut self, id: u32, con: u32, div: u32) {
        if self.juntas(con).contains(&id) { return; }
        self.quitar(id);
        if let Some(ult) = self.juntas(con).last() { self.dividir(*ult, id, div); }
    }
    /// Sale de su grupo y queda justo debajo de él.
    fn separar(&mut self, id: u32) {
        let Some(g) = self.grupo(id).filter(|_| self.juntas(id).len() > 1) else { return };
        self.quitar(id);
        self.grupos.insert(g + 1, Nodo::Hoja(id));
        self.act = id;
    }
}

impl Pestana {
    pub fn todas(&self) -> Vec<u32> { let mut v = self.raiz.lista(); if let Some(a) = &self.abajo { v.extend(a.ids()); } v }
    fn ampliado(&self) -> Option<u32> { self.amplia.filter(|i| *i == self.foco) }
    pub fn visibles(&self) -> Vec<u32> { if let Some(i) = self.ampliado() { return vec![i]; } let mut v = self.raiz.lista(); if let Some(a) = self.abajo.as_ref().filter(|a| a.visible) { v.extend(a.juntas(a.act)); } v }
    /// Si comparte su parte, arriba o abajo, con otros: entonces lleva borde.
    pub fn con_borde(&self, id: u32) -> bool {
        let junto = |n: &Nodo| !matches!(n, Nodo::Hoja(_)) && n.lista().contains(&id);
        self.ampliado().is_none() && (junto(&self.raiz) || self.abajo.as_ref().is_some_and(|a| a.grupos.iter().any(junto)))
    }
    pub fn abajo_act(&self) -> Option<u32> { self.abajo.as_ref().filter(|a| a.visible).map(|a| a.act) }
    fn es_de_abajo(&self, id: u32) -> bool { self.abajo.as_ref().is_some_and(|a| a.grupo(id).is_some()) }
    /// El panel que da nombre a la pestaña: nunca uno de los de abajo.
    pub fn principal(&self) -> u32 { let v = self.raiz.lista(); if v.contains(&self.foco) { self.foco } else { v[0] } }
    pub fn enfocar(&mut self, id: u32) {
        if self.foco != id { self.amplia = None; }
        self.foco = id;
        if self.es_de_abajo(id) && let Some(a) = &mut self.abajo { (a.act, a.visible) = (id, true); }
    }
    /// Reparte el contenido entre el mosaico y el panel de abajo; `s` es la escala.
    pub fn repartir(&self, z: Rect, s: f32) -> Reparto {
        let mut q = Reparto::default();
        if let Some(i) = self.ampliado() { q.hojas.push((i, z)); return q; }
        // Arriba y abajo van por separado: con varios, aire entre ellos y alrededor; uno solo ocupa toda su parte.
        let e = (AIRE * s).round() as i32;
        let dentro = |n: &Nodo, r: Rect| if matches!(n, Nodo::Hoja(_)) { r } else { (r.0 + e, r.1 + e, r.2 - 2 * e, r.3 - 2 * e) };
        let Some(a) = self.abajo.as_ref().filter(|a| a.visible) else { self.raiz.repartir(dentro(&self.raiz, z), e, &mut q.hojas, &mut q.divs); return q };
        let k = (z.3 as f32 * (1.0 - a.alto)) as i32;
        self.raiz.repartir(dentro(&self.raiz, (z.0, z.1, z.2, k)), e, &mut q.hojas, &mut q.divs);
        let b = (z.0, z.1 + k + 1, z.2, z.3 - k - 1);
        let (hc, lista) = ((30.0 * s).round() as i32, if a.ids().len() > 1 { ancho_lista(b.2, s) } else { 0 });
        if let Some(g) = a.grupo(a.act) { a.grupos[g].repartir(dentro(&a.grupos[g], (b.0, b.1 + hc, b.2 - lista, b.3 - hc)), e, &mut q.hojas, &mut q.divs); }
        q.pie = Some((b, hc, lista));
        q
    }
    /// Lleva un divisor a otra parte de lo que reparte, de 0 a 1.
    pub fn mover(&mut self, div: u32, r: f32) {
        self.raiz.mover(div, r);
        for g in self.abajo.iter_mut().flat_map(|a| &mut a.grupos) { g.mover(div, r); }
    }
    /// Quita un panel. `false` si la pestaña se quedó sin nada.
    pub fn quitar(&mut self, id: u32) -> bool {
        self.amplia = None;
        let mut sigue = self.raiz.hereda(id);
        if let Some(a) = &mut self.abajo { a.quitar(id); }
        let mut raiz = std::mem::replace(&mut self.raiz, Nodo::Hoja(id)).quitar(id);
        // Si se cierra lo de arriba, suben las terminales que se veían abajo.
        if raiz.is_none() && let Some(a) = &mut self.abajo && let Some(g) = a.grupo(a.act) {
            sigue = Some(a.act);
            raiz = Some(a.grupos.remove(g));
            a.act = a.ids().first().copied().unwrap_or(0);
        }
        if self.abajo.as_ref().is_some_and(|a| a.grupos.is_empty()) { self.abajo = None; }
        let Some(raiz) = raiz else { return false };
        self.raiz = raiz;
        let v = self.visibles();
        if !v.contains(&self.foco) { self.foco = sigue.or(self.abajo_act()).filter(|i| v.contains(i)).unwrap_or(v[0]); }
        true
    }
}

fn ancho_lista(w: i32, s: f32) -> i32 { ((168.0 * s).round() as i32).min(w / 3) }
/// Por dónde partir un panel (`true`: al lado). Sin pedirlo, por su lado más largo. `None` si no caben dos.
fn lado_para(r: Rect, pide: Option<bool>, min: (i32, i32)) -> Option<bool> {
    let cabe = |l: &bool| if *l { (r.2 - 1) / 2 >= min.0 } else { (r.3 - 1) / 2 >= min.1 };
    let largo = r.2 > r.3;
    match pide { Some(l) => Some(l).filter(cabe), None => [largo, !largo].into_iter().find(cabe) }
}
/// Cuál partir para sumar otra al mosaico, y por dónde: la más grande en la que quepan dos. Entre
/// iguales (o casi: las mitades se llevan un píxel), la activa, y si no, la primera.
fn a_partir(hojas: &[(u32, Rect)], foco: u32, min: (i32, i32)) -> Option<(u32, bool)> {
    let area = |r: Rect| r.2 as i64 * r.3 as i64;
    let v: Vec<(u32, bool, i64)> = hojas.iter().filter_map(|(i, r)| Some((*i, lado_para(*r, None, min)?, area(*r)))).collect();
    let mayor = v.iter().map(|x| x.2).max()?;
    let v: Vec<_> = v.into_iter().filter(|x| x.2 * 100 >= mayor * 97).collect();
    v.iter().find(|x| x.0 == foco).or(v.first()).map(|x| (x.0, x.1))
}
/// El panel que hay en esa dirección: primero los que tiene enfrente, y de ellos el más cercano.
fn vecino(z: Rect, otros: &[(u32, Rect)], d: Hacia) -> Option<u32> {
    // Se gira todo para mirar siempre a lo largo de la misma línea: dónde empieza y acaba, y lo mismo de través.
    let ejes = |r: Rect| { let (x, y) = ((r.0, r.0 + r.2), (r.1, r.1 + r.3)); match d { Hacia::Derecha => (x, y), Hacia::Izquierda => ((-x.1, -x.0), y), Hacia::Abajo => (y, x), Hacia::Arriba => ((-y.1, -y.0), x) } };
    let (l, t) = ejes(z);
    otros.iter().filter_map(|(id, r)| {
        let (m, u) = ejes(*r);
        (m.0 >= l.1).then(|| ((u.1 <= t.0 || u.0 >= t.1, m.0 - l.1, (u.0 + u.1 - t.0 - t.1).abs()), *id))
    }).min().map(|x| x.1)
}

impl App {
    /// Dónde va el contenido, la escala y lo menos que mide un panel.
    fn medidas(&self) -> Option<(Rect, f32, (i32, i32))> {
        let g = self.g.as_ref()?;
        Some((g.contenido, g.s, (MINIMO.0 * g.celda.0 + 2 * g.pad.0, MINIMO.1 * g.celda.1 + 2 * g.pad.1)))
    }
    pub fn reparto(&self) -> Reparto { self.medidas().and_then(|(z, s, _)| Some(self.pestanas.get(self.activa)?.repartir(z, s))).unwrap_or_default() }
    /// Si un atajo sirve en esta pestaña. Si no, la tecla es del programa.
    pub fn aplica(&self, a: Atajo) -> bool {
        let Some(p) = self.pestanas.get(self.activa) else { return true };
        match a {
            // Debajo de una terminal sin agente, otra terminal sobra: para eso está el mosaico.
            Atajo::Abajo => p.abajo.is_some() || p.raiz.lista().iter().any(|i| self.paneles.get(i).is_some_and(|p| !p.solo_terminal())),
            Atajo::Ir(_) | Atajo::Borde(_) | Atajo::Ampliar => p.ampliado().is_some() || p.visibles().len() > 1,
            Atajo::Dictar => self.cfg.dictado,
            _ => true,
        }
    }
    fn no_cabe(&mut self) { self.avisar(ARCHIVOS, None, "No cabe otra terminal".into(), "Paneles".into(), "Cierra una o agranda este panel".into(), Tipo::Error); }
    /// Cuántas terminales caben una al lado de otra en el panel de abajo, con su lista.
    fn caben_abajo(&self) -> usize { self.medidas().map_or(0, |(z, s, min)| ((z.2 - ancho_lista(z.2, s)) / min.0.max(1)) as usize) }
    /// Con `lado`, parte el panel activo; sin él, el más grande del mosaico, por donde es más largo. Los de abajo solo se parten al lado, en su grupo.
    pub fn dividir(&mut self, lado: Option<bool>) {
        self.reducir();
        let f = self.foco();
        let q = self.reparto();
        let (Some(z), Some((.., min))) = (q.de(f), self.medidas()) else { return };
        let juntas = self.pestanas[self.activa].abajo.as_ref().map_or(0, |a| a.juntas(f).len());
        let raiz = self.pestanas[self.activa].raiz.lista();
        let parte = if juntas > 0 { (juntas < self.caben_abajo()).then_some((f, true)) }
            else if lado.is_some() { lado_para(z, lado, min).map(|l| (f, l)) }
            else { a_partir(&q.hojas.into_iter().filter(|h| raiz.contains(&h.0)).collect::<Vec<_>>(), f, min) };
        let Some((hoja, lado)) = parte else { self.no_cabe(); return };
        let id = self.nuevo_panel(self.cwd(f), None, None);
        self.misma_shell(f, id);
        let d = self.id();
        let p = &mut self.pestanas[self.activa];
        match p.abajo.as_mut().filter(|_| juntas > 0) { Some(a) => a.dividir(f, id, d), None => p.raiz.dividir(hoja, id, d, lado) }
        p.enfocar(id);
        self.guardar();
        self.al_enfocar();
    }
    /// Reparte terminales en mosaico, partiendo siempre la más grande. Las que no caben van en otro.
    pub fn mosaico(&mut self, ids: Vec<u32>) -> Vec<Nodo> {
        let (z, _, min) = self.medidas().unwrap_or_default();
        let mut v: Vec<Nodo> = vec![];
        for id in ids {
            let d = self.id();
            let parte = v.last().and_then(|n| {
                let mut h = vec![];
                n.repartir(z, 1, &mut h, &mut vec![]);
                a_partir(&h, 0, min)
            });
            match (v.last_mut(), parte) { (Some(n), Some((hoja, lado))) => n.dividir(hoja, id, d, lado), _ => v.push(Nodo::Hoja(id)) }
        }
        v
    }
    /// El panel activo ocupa todo el sitio, para leer algo largo; otra vez, y vuelve a su lugar.
    pub fn ampliar(&mut self) {
        let Some(p) = self.pestanas.get_mut(self.activa) else { return };
        p.amplia = if p.ampliado().is_some() { None } else { Some(p.foco) };
        self.repintar();
    }
    fn reducir(&mut self) { if let Some(p) = self.pestanas.get_mut(self.activa) && p.amplia.take().is_some() { self.repintar(); } }
    pub fn mover_foco(&mut self, d: Hacia) {
        self.reducir();
        let q = self.reparto();
        let Some(i) = q.de(self.foco()).and_then(|z| vecino(z, &q.hojas, d)) else { return };
        self.pestanas[self.activa].enfocar(i);
        self.repintar();
    }
    /// Corre el borde del panel activo hacia ese lado.
    pub fn mover_borde(&mut self, d: Hacia) {
        self.reducir();
        let q = self.reparto();
        let (Some(z), Some((todo, s, _))) = (q.de(self.foco()), self.medidas()) else { return };
        let (lado, signo) = match d { Hacia::Izquierda => (true, -1.0), Hacia::Derecha => (true, 1.0), Hacia::Arriba => (false, -1.0), Hacia::Abajo => (false, 1.0) };
        let paso = signo * 24.0 * s;
        let p = &mut self.pestanas[self.activa];
        // El primero que lo contiene es el más cercano.
        if let Some(v) = q.divs.iter().find(|v| v.lado == lado && dentro(v.de, z.0 as f32, z.1 as f32)) {
            let (en, total) = if lado { (v.r.0 - v.de.0, v.de.2) } else { (v.r.1 - v.de.1, v.de.3) };
            p.mover(v.id, (en as f32 + paso) / total as f32);
        } else if let Some(a) = p.abajo.as_mut().filter(|a| a.visible && !lado) { a.alto = (a.alto - paso / todo.3 as f32).clamp(0.12, 0.85); }
        // Con la tecla pulsada no se escribe en el disco a cada paso.
        if !self.repite { self.guardar(); }
        self.repintar();
    }
    /// Junta la terminal de abajo con el grupo de otra; sin otra, la saca del suyo.
    pub fn agrupar_abajo(&mut self, id: u32, con: Option<u32>) {
        let (d, caben) = (self.id(), self.caben_abajo());
        let Some(a) = self.pestanas.get_mut(self.activa).and_then(|p| p.abajo.as_mut()) else { return };
        match con {
            Some(c) if a.juntas(c).len() >= caben => { self.no_cabe(); return; }
            Some(c) => a.juntar(id, c, d),
            None => a.separar(id),
        }
        self.guardar();
        self.al_enfocar();
    }
    /// Junta o separa de una vez las marcadas en la lista.
    pub fn agrupar_marcadas(&mut self, juntar: bool) {
        let caben = self.caben_abajo();
        let n = self.pestanas.get(self.activa).and_then(|p| p.abajo.as_ref()).map_or(0, |a| a.elegidas().len());
        let divs: Vec<u32> = (0..n).map(|_| self.id()).collect();
        let Some(a) = self.pestanas.get_mut(self.activa).and_then(|p| p.abajo.as_mut()) else { return };
        if juntar && a.juntas_todas().len() > caben { self.no_cabe(); return; }
        let v = a.elegidas();
        if juntar { for (i, d) in v.iter().zip(divs).skip(1) { a.juntar(*i, v[0], d); } } else { for i in v.iter().rev() { a.separar(*i); } }
        a.marcadas.clear();
        let act = v.first().copied().unwrap_or(a.act);
        self.pestanas[self.activa].enfocar(act);
        self.guardar();
        self.al_enfocar();
    }
    pub fn agente_en(&self, id: u32) -> Option<u8> { self.paneles.get(&id)?.agente.as_ref().map(|v| v.agente) }
    /// La carpeta de un panel, con «~» si es de la persona.
    pub fn carpeta_corta(&self, id: u32) -> String {
        let c = self.cwd(id);
        c.strip_prefix(crate::config::home()).map(|r| if r.as_os_str().is_empty() { "~".into() } else { format!("~/{}", r.display()) }).unwrap_or_else(|_| c.display().to_string())
    }
    /// Clic derecho en la lista de terminales de abajo.
    pub fn menu_abajo(&mut self, id: u32, x: f32, y: f32) {
        let Some(a) = self.pestanas.get(self.activa).and_then(|p| p.abajo.as_ref()) else { return };
        let op = |t: String, a: Option<Atajo>, o: Orden, ok: bool| Item::Op(t, a.map(|a| self.cfg.atajos.bonito(a)).unwrap_or_default(), o, ok);
        let corto = |i: &u32| { let t = self.titulo(*i); if t.chars().count() > 20 { t.chars().take(19).collect::<String>() + "…" } else { t } };
        if a.marcadas.len() > 1 && a.marcadas.contains(&id) {
            let (v, grupo) = (a.elegidas(), a.juntas_todas());
            let ya = a.juntas(v[0]).len() == grupo.len();
            let items = vec![op(format!("Juntar las {}", v.len()), None, Orden::JuntarMarcadas, !ya), op(format!("Separar las {}", v.len()), None, Orden::SepararMarcadas, v.iter().any(|i| a.juntas(*i).len() > 1))];
            self.menu = Some(Menu { x, y, items, panel: id });
            return self.repintar();
        }
        let mut items = vec![op("Dividir".into(), Some(Atajo::DividirLado), Orden::Dividir(true), true), Item::Sep];
        for g in a.grupos.iter().map(|g| g.lista()).filter(|g| !g.contains(&id)) {
            // A la derecha, su carpeta; si el grupo está en varias, cuántas son.
            let mut d: Vec<String> = g.iter().map(|i| self.carpeta_corta(*i)).collect();
            d.sort();
            d.dedup();
            let d = if d.len() > 1 { format!("{} carpetas", d.len()) } else { d.remove(0) };
            items.push(Item::Op(format!("Juntar con {}", g.iter().map(corto).collect::<Vec<_>>().join(" + ")), d, Orden::Juntar(g[0], g.iter().find_map(|i| self.agente_en(*i))), true));
        }
        items.extend([op("Separar".into(), None, Orden::Separar, a.juntas(id).len() > 1), Item::Sep, op("Cerrar".into(), Some(Atajo::CerrarPanel), Orden::CerrarPanel, true)]);
        self.menu = Some(Menu { x, y, items, panel: id });
        self.repintar();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    const Z: Rect = (0, 0, 1000, 600);
    fn hojas(n: &Nodo) -> Vec<(u32, Rect)> { let mut v = vec![]; n.repartir(Z, 1, &mut v, &mut vec![]); v }
    fn cuatro() -> Nodo { let mut n = Nodo::Hoja(1); n.dividir(1, 2, 10, true); n.dividir(1, 3, 11, false); n.dividir(2, 4, 12, false); n }
    fn abajo() -> Abajo { Abajo::nuevo(vec![Nodo::Hoja(1), Nodo::Hoja(2), Nodo::Hoja(3)], 0.3).unwrap() }
    fn grupos(a: &Abajo) -> Vec<Vec<u32>> { a.grupos.iter().map(|g| g.lista()).collect() }

    #[test]
    fn se_parte_por_el_lado_mas_largo() {
        let min = (200, 90);
        assert_eq!(lado_para((0, 0, 1000, 600), None, min), Some(true));
        assert_eq!(lado_para((0, 0, 500, 600), None, min), Some(false));
        // Por el largo ya no cabe, pero por el otro sí; y al final, por ninguno.
        assert_eq!(lado_para((0, 0, 390, 300), None, min), Some(false));
        assert_eq!(lado_para((0, 0, 390, 150), None, min), None);
        assert_eq!(lado_para((0, 0, 390, 300), Some(true), min), None);
    }
    #[test]
    fn se_parte_la_mas_grande() {
        // Dándole seguido: mitades, cuatro iguales, y luego cada cuarto antes que un octavo.
        let (mut n, mut foco, mut orden) = (Nodo::Hoja(1), 1, vec![]);
        for id in 2..=8 {
            let (hoja, lado) = a_partir(&hojas(&n), foco, (100, 90)).unwrap();
            n.dividir(hoja, id, 10 + id, lado);
            (foco, orden) = (id, [orden, vec![(hoja, lado)]].concat());
            let v = hojas(&n);
            if id == 4 { assert!(v.iter().all(|h| (h.1.2 - 500).abs() <= 1 && (h.1.3 - 300).abs() <= 1)); }
        }
        assert_eq!(orden, [(1, true), (2, false), (1, false), (4, true), (1, true), (2, true), (3, true)]);
        assert_eq!(a_partir(&hojas(&n), 8, (300, 200)), None);
    }
    #[test]
    fn el_vecino_es_el_de_enfrente() {
        let h = hojas(&cuatro());
        let de = |i: u32, d| vecino(h.iter().find(|x| x.0 == i).unwrap().1, &h, d);
        assert_eq!((de(1, Hacia::Derecha), de(1, Hacia::Abajo), de(4, Hacia::Izquierda), de(4, Hacia::Arriba)), (Some(2), Some(3), Some(3), Some(2)));
        assert_eq!((de(1, Hacia::Izquierda), de(1, Hacia::Arriba), de(4, Hacia::Derecha)), (None, None, None));
    }
    #[test]
    fn al_cerrar_el_foco_pasa_a_quien_ocupa_el_sitio() {
        let n = cuatro();
        assert_eq!((n.hereda(3), n.hereda(2)), (Some(1), Some(4)));
        let mut p = Pestana { raiz: n, foco: 2, grupo: None, nombre: String::new(), abajo: Some(Abajo::nuevo(vec![Nodo::Hoja(7)], 0.3).unwrap()), salio: None, amplia: None };
        assert!(p.quitar(2) && p.foco == 4);
        for i in [4, 3] { assert!(p.quitar(i)); }
        // Al irse lo último de arriba sube la de abajo.
        assert!(p.quitar(1) && p.raiz == Nodo::Hoja(7) && p.foco == 7 && p.abajo.is_none());
        assert!(!p.quitar(7));
    }
    #[test]
    fn el_ampliado_ocupa_todo_hasta_perder_el_foco() {
        let mut p = Pestana { raiz: cuatro(), foco: 2, grupo: None, nombre: String::new(), abajo: Abajo::nuevo(vec![Nodo::Hoja(7)], 0.3), salio: None, amplia: Some(2) };
        let r = p.repartir(Z, 1.0);
        assert!(r.hojas == [(2, Z)] && r.pie.is_none() && p.visibles() == [2] && p.todas().len() == 5);
        p.enfocar(3);
        p.enfocar(2);
        assert!(p.amplia.is_none() && p.visibles().len() == 5);
        // Al cerrar el ampliado vuelve el mosaico.
        p.amplia = Some(2);
        assert!(p.quitar(2) && p.foco == 4 && p.repartir(Z, 1.0).hojas.len() == 4);
    }
    #[test]
    fn uno_solo_en_su_parte_va_sin_borde_ni_aire() {
        // Un archivo arriba y dos terminales juntas abajo.
        let mut a = abajo();
        a.juntar(3, 1, 20);
        let mut p = Pestana { raiz: Nodo::Hoja(9), foco: 9, grupo: None, nombre: String::new(), abajo: Some(a), salio: None, amplia: None };
        let r = p.repartir(Z, 1.0);
        assert_eq!((r.de(9), r.de(1).map(|r| r.0)), (Some((0, 0, 1000, 420)), Some(5)));
        assert_eq!([9, 1, 3, 2].map(|i| p.con_borde(i)), [false, true, true, false]);
        // Con dos arriba y una abajo, al revés.
        p.raiz.dividir(9, 8, 21, true);
        p.enfocar(2);
        let r = p.repartir(Z, 1.0);
        assert_eq!((r.de(9).map(|r| (r.0, r.1)), r.de(2).map(|r| r.0)), (Some((5, 5)), Some(0)));
        assert_eq!([9, 8, 2].map(|i| p.con_borde(i)), [true, true, false]);
    }
    #[test]
    fn grupos_de_abajo() {
        let mut a = abajo();
        a.juntar(3, 1, 20);
        assert_eq!((grupos(&a), a.act), (vec![vec![1, 3], vec![2]], 3));
        a.dividir(1, 4, 21);
        assert_eq!((grupos(&a), a.act), (vec![vec![1, 4, 3], vec![2]], 4));
        // Las tres quedan igual de anchas.
        let h = hojas(&a.grupos[0]);
        assert!(h.iter().all(|x| (x.1.2 - 333).abs() < 3), "{h:?}");
        a.separar(4);
        assert_eq!((grupos(&a), a.act), (vec![vec![1, 3], vec![4], vec![2]], 4));
        // Juntar con uno de su propio grupo o separar una suelta no hace nada.
        a.juntar(1, 3, 22);
        a.separar(2);
        assert_eq!(grupos(&a), vec![vec![1, 3], vec![4], vec![2]]);
    }
    #[test]
    fn se_marcan_varias_de_abajo() {
        let mut a = abajo();
        // La activa entra sola; el orden es el de la lista, no el de los clics.
        a.marcar(3);
        assert_eq!((a.elegidas(), a.juntas_todas()), (vec![1, 3], vec![1, 3]));
        a.marcar(2);
        a.marcar(1);
        assert_eq!(a.elegidas(), [2, 3]);
        // Lo que ya estaba junto con la primera cuenta para saber si cabe.
        a.juntar(1, 2, 20);
        assert_eq!(a.juntas_todas(), [2, 1, 3]);
        a.quitar(3);
        assert_eq!(a.elegidas(), [2]);
    }
    #[test]
    fn al_cerrar_una_de_abajo_sigue_la_de_al_lado() {
        let mut a = abajo();
        a.juntar(3, 1, 20);
        a.quitar(3);
        assert_eq!((grupos(&a), a.act), (vec![vec![1], vec![2]], 1));
        a.quitar(1);
        assert_eq!((grupos(&a), a.act), (vec![vec![2]], 2));
        a.quitar(2);
        assert!(a.grupos.is_empty());
    }
}
