//! La orilla derecha del visor: la barra para recorrer el archivo, su miniatura y qué líneas cambiaron desde el último commit.
use crate::app::{Accion, Rect, dentro};
use crate::interfaz::Grafico;
use crate::lienzo::{Lienzo, mezclar};
use crate::visor::{Boton, Vista, ancho, git};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Marca { #[default] Nada, Nueva, Cambiada, /** Justo encima se borró algo. */ Borrada }
impl Marca {
    fn color(self, g: &Grafico) -> Option<u32> { match self { Marca::Nada => None, Marca::Nueva => Some(g.t.verde), Marca::Cambiada => Some(g.t.ambar), Marca::Borrada => Some(g.t.rojo) } }
}
#[derive(Default)]
pub struct Carril {
    barra: Rect, mapa: Rect,
    /// Dónde empieza y cuánto mide lo que se ve, en la barra y en la miniatura.
    asa: (f32, f32), lupa: (f32, f32),
    /// Alto de una fila de la miniatura y cuánto se ha corrido.
    paso: f32, corre: f32,
    /// Al arrastrar: dónde se agarró, qué fila iba arriba y cuántas filas son un píxel.
    agarre: (f32, f32, f32),
}

/// Las líneas distintas del último commit. Un archivo que git aún no conoce no lleva marcas: serían todas.
pub fn leer_marcas(p: &Path) -> Vec<Marca> {
    let (Some(d), Some(f)) = (p.parent(), p.file_name().and_then(|f| f.to_str())) else { return vec![] };
    // El nombre va tal cual: con «*» o «[» podría abarcar otras rutas. Y en los submódulos no se entra: su configuración es ajena.
    marcas(&git(d, &["--literal-pathspecs", "--no-optional-locks", "diff", "--ignore-submodules=dirty", "-U0", "--no-ext-diff", "--no-textconv", "--no-color", "HEAD", "--", f]).unwrap_or_default())
}
fn marcas(t: &str) -> Vec<Marca> {
    let mut v = vec![];
    for l in t.lines() {
        if l.starts_with("new file") { return vec![]; }
        // Las líneas del archivo empiezan por «+» o «-»: estas son siempre de git.
        let Some(h) = l.strip_prefix("@@ -") else { continue };
        let mut x = h.split(' ').map(|s| { let (a, n) = s.trim_start_matches('+').split_once(',').unwrap_or((s.trim_start_matches('+'), "1")); (a.parse().unwrap_or(0usize), n.parse().unwrap_or(0usize)) });
        let (Some((_, quita)), Some((de, pone))) = (x.next(), x.next()) else { continue };
        // Si solo se borró, git da la línea de antes del hueco.
        let (i, n, m) = if pone == 0 { (de, 1, Marca::Borrada) } else { (de.saturating_sub(1), pone, if quita == 0 { Marca::Nueva } else { Marca::Cambiada }) };
        if v.len() < i + n { v.resize(i + n, Marca::Nada); }
        v[i..i + n].fill(m);
    }
    v
}
/// Al escribir se marca lo tocado al momento; al guardar, git dice lo exacto.
pub fn retocar(v: &mut Vec<Marca>, a: usize, b: usize, n: usize) {
    if v.len() <= b { v.resize(b + 1, Marca::Nada); }
    let de_antes = b - a + 1;
    let nuevas: Vec<Marca> = (0..n).map(|i| if i >= de_antes || v[a + i] == Marca::Nueva { Marca::Nueva } else { Marca::Cambiada }).collect();
    v.splice(a..=b, nuevas);
}

impl Vista {
    fn tope(&self) -> f32 { (self.filas.len() as f32 - self.caben() as f32 + 3.0).max(0.0) }
    /// Dónde acaba el visor, contando la miniatura.
    pub fn orilla(&self) -> i32 { (self.zona.0 + self.zona.2).max(self.carril.barra.0 + self.carril.barra.2) }
    fn marca(&self, linea: u32) -> Marca { self.marcas.get(linea as usize).copied().unwrap_or_default() }
    /// Clic en la barra o en la miniatura. Fuera de lo que se ve, va primero hasta ahí.
    pub fn agarrar(&mut self, x: f32, y: f32) {
        if self.leyendo() { return self.lector.agarrar(y, self.zona); }
        let en_mapa = dentro(self.carril.mapa, x, y);
        let c = &self.carril;
        let (z, (de, al)) = if en_mapa { (c.mapa, c.lupa) } else { (c.barra, c.asa) };
        // En la miniatura, lo que hay para recorrer es solo lo que ocupa el archivo.
        let recorre = if en_mapa { (z.3 as f32).min(self.filas.len() as f32 * c.paso) } else { z.3 as f32 } - al;
        let por_px = if recorre > 0.0 { self.tope() / recorre } else { 0.0 };
        if y < de || y >= de + al {
            let fila = if en_mapa { (y - z.1 as f32 + c.corre) / c.paso - self.caben() as f32 / 2.0 } else { (y - z.1 as f32 - al / 2.0) * por_px };
            self.desliza = 0.0;
            self.bajar(fila);
        }
        self.carril.agarre = (y, self.desliza, por_px);
    }
    pub fn tirar(&mut self, y: f32) {
        if self.leyendo() { return self.lector.tirar(y, self.zona); }
        let (y0, desde, por_px) = self.carril.agarre;
        self.desliza = 0.0;
        self.bajar(desde + (y - y0) * por_px);
    }
    /// Lo que se le quita al texto para la barra y la miniatura. Depende de las líneas y no de las filas: el ancho cambia las filas.
    pub fn sitio_mapa(&self, g: &Grafico, z: Rect) -> i32 {
        if self.lineas().len() as i32 * g.celda.1 <= z.3 || z.2 < g.p(560.0) { g.p(12.0) } else { g.p(92.0) }
    }
    /// La franja de color junto al número, o un triángulo donde se borró.
    pub fn pintar_marca(&self, l: &mut Lienzo, g: &mut Grafico, id: u32, linea: u32, primera: bool, x: i32, y: i32) {
        let m = self.marca(linea);
        let Some(c) = m.color(g) else { return };
        if m != Marca::Borrada || primera {
            let r = (x - g.p(5.0), y, g.p(13.0), g.celda.1);
            g.zona(r, Accion::Panel(id));
            g.explica(r, || match m { Marca::Nueva => "Línea nueva", Marca::Cambiada => "Línea modificada", _ => "Aquí se borró algo" }.into());
        }
        if m != Marca::Borrada { l.rect(x, y, g.p(3.0), g.celda.1, c); return; }
        let r = g.p(4.0);
        if primera { for i in 0..r { l.rect(x + i, y - (r - 1 - i), 1, 2 * (r - 1 - i) + 1, c); } }
    }
    /// La barra y, si `mapa`, la miniatura. Va después de colocar las filas.
    pub fn pintar_carril(&mut self, l: &mut Lienzo, g: &mut Grafico, id: u32, z: Rect, mapa: bool) {
        let (n, c, ch) = (self.filas.len() as f32, self.caben() as f32, g.celda.1);
        let t = g.t;
        self.carril = Carril { agarre: self.carril.agarre, ..Default::default() };
        if n <= c { return; }
        let parte = (self.desliza / self.tope()).min(1.0);
        let an = g.p(12.0);
        let b = (z.0 + z.2 - an, z.1, an, z.3);
        let al = (z.3 as f32 * c / n).max(24.0 * g.s);
        let asa = (z.1 as f32 + (z.3 as f32 - al) * parte, al);
        (self.carril.barra, self.carril.asa) = (b, asa);
        let en = g.zona(b, Accion::Vista(id, Boton::Carril));
        if mapa { self.pintar_mapa(l, g, id, (b.0 - g.p(80.0), z.1, g.p(80.0), z.3), parte); }
        l.redondo(b.0 + g.p(2.0), asa.0 as i32, an - g.p(4.0), al as i32, 4.0 * g.s, t.tenue, if en { 170 } else { 100 });
        // Todo el archivo de un vistazo: dónde están los cambios.
        let mut ultima = (-1, Marca::Nada);
        for (k, f) in self.filas.iter().enumerate() {
            let m = self.marca(f.0);
            let y = z.1 + (k as f32 * z.3 as f32 / n) as i32;
            if (y, m) == ultima { continue; }
            ultima = (y, m);
            if let Some(q) = m.color(g) { l.rect(b.0 + g.p(4.0), y, an - g.p(8.0), ((z.3 as f32 / n).ceil() as i32).max(g.p(2.0)).min(ch), q); }
        }
    }
    fn pintar_mapa(&mut self, l: &mut Lienzo, g: &mut Grafico, id: u32, m: Rect, parte: f32) {
        let t = g.t;
        let paso = g.p(2.0).max(2);
        let total = self.filas.len() as i32 * paso;
        // Si no cabe entera, se corre a la vez que el texto.
        let corre = ((total - m.3).max(0) as f32 * parte) as i32;
        let alto = self.caben() as i32 * paso;
        let ve = m.1 + ((total.min(m.3) - alto).max(0) as f32 * parte) as i32;
        let en = g.zona(m, Accion::Vista(id, Boton::Carril));
        let x0 = m.0 + g.p(6.0);
        let k = (m.2 - g.p(8.0)) as f32 / self.cols.max(1) as f32;
        let ini = (corre / paso) as usize;
        l.rect_a(m.0, ve, m.2, alto, t.texto, if en { 30 } else { 18 });
        for (i, &(ln, b0)) in self.filas.iter().enumerate().skip(ini).take((m.3 / paso + 2) as usize) {
            let y = m.1 + i as i32 * paso - corre;
            let li = &self.lineas()[ln as usize];
            let fin = self.filas.get(i + 1).filter(|f| f.0 == ln).map_or(li.txt.len(), |f| f.1 as usize);
            if let Some(c) = self.marca(ln).color(g) { l.rect_a(m.0, y, m.2, paso, c, 45); l.rect(m.0, y, g.p(3.0), paso, c); }
            let mut ti = li.tonos.partition_point(|q| q.0 <= b0);
            let (mut col, mut ult) = (0, -1);
            for (b, c) in li.txt[b0 as usize..fin].char_indices() {
                while ti < li.tonos.len() && li.tonos[ti].0 as usize <= b + b0 as usize { ti += 1; }
                let x = x0 + (col as f32 * k) as i32;
                col += ancho(c, col);
                if c.is_whitespace() || x == ult { continue; }
                ult = x;
                let tono = if ti > 0 { li.tonos[ti - 1].1 } else { 255 };
                l.rect_a(x, y, 1.max(k as i32), (paso - 1).max(1), if tono == 255 { t.texto } else { t.base[tono as usize & 15] }, 135);
            }
        }
        l.rect(m.0 - 1, m.1, 1, m.3, mezclar(t.fondo, t.linea, 150));
        (self.carril.mapa, self.carril.lupa, self.carril.paso, self.carril.corre) = (m, (ve as f32, alto as f32), paso as f32, corre as f32);
    }
}

#[cfg(test)]
mod pruebas {
    use super::{Marca::*, *};
    #[test]
    fn marcas_de_git() {
        let t = "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -2 +2 @@ fn a\n-b\n+B\n@@ -4,0 +5,2 @@\n+x\n+@@ -9 +9 @@\n@@ -8,3 +9,0 @@\n-q\n";
        assert_eq!(marcas(t), [Nada, Cambiada, Nada, Nada, Nueva, Nueva, Nada, Nada, Nada, Borrada]);
        assert_eq!(marcas("@@ -1,2 +0,0 @@\n-a\n"), [Borrada]);
        assert!(marcas("new file mode 100644\n@@ -0,0 +1,3 @@\n+a\n").is_empty() && marcas("").is_empty());
    }
    #[test]
    fn un_submodulo_no_ejecuta() {
        let d = std::env::temp_dir().join(format!("tlu-carril-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("sub")).unwrap();
        let g = |r: &Path, a: &[&str]| assert!(crate::sistema::orden("git").arg("-C").arg(r).args(["-c", "user.name=x", "-c", "user.email=x@x", "-c", "commit.gpgsign=false"]).args(a).output().unwrap().status.success(), "{a:?}");
        let (s, marca) = (d.join("sub"), d.join("ejecutado"));
        g(&s, &["init", "-q"]);
        std::fs::write(s.join("a.txt"), "uno\n").unwrap();
        std::fs::write(s.join(".gitattributes"), "*.txt filter=x\n").unwrap();
        g(&s, &["add", "."]);
        g(&s, &["commit", "-qm", "a"]);
        g(&d, &["init", "-q"]);
        // En Windows un nombre no puede llevar «*».
        let f = d.join(if cfg!(windows) { "su[b]" } else { "su*" });
        std::fs::write(&f, "uno\n").unwrap();
        g(&d, &["-c", "advice.addEmbeddedRepo=false", "add", "."]);
        g(&d, &["commit", "-qm", "a"]);
        g(&s, &["config", "filter.x.clean", &format!("touch '{}'; cat", marca.display())]);
        std::fs::write(s.join("a.txt"), "dos\n").unwrap();
        std::fs::write(&f, "dos\n").unwrap();
        // Así, a secas, git sí entra en el submódulo y lo ejecuta…
        let _ = crate::sistema::orden("git").arg("-C").arg(&d).args(["diff", "HEAD", "--"]).arg(f.file_name().unwrap()).output();
        assert!(marca.exists(), "la prueba no prueba nada");
        std::fs::remove_file(&marca).unwrap();
        // …y desde aquí no, pero la marca sale igual.
        std::fs::write(s.join("a.txt"), "tres\n").unwrap();
        assert_eq!(leer_marcas(&f), [Cambiada]);
        assert!(!marca.exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn marcas_al_escribir() {
        let mut v = vec![Nada, Nueva, Nada, Borrada];
        retocar(&mut v, 0, 0, 2);
        assert_eq!(v, [Cambiada, Nueva, Nueva, Nada, Borrada]);
        retocar(&mut v, 1, 3, 1);
        assert_eq!(v, [Cambiada, Nueva, Borrada]);
        retocar(&mut v, 4, 4, 1);
        assert_eq!(v, [Cambiada, Nueva, Borrada, Nada, Cambiada]);
    }
    #[test]
    fn la_barra_llega_a_los_dos_extremos() {
        let mut v = Vista::nueva("/no/existe.txt".into(), None, false);
        v.recibir_texto((0..1000).map(|i| crate::visor::Linea { txt: i.to_string(), tonos: vec![] }).collect(), None);
        (v.celda, v.zona) = ((8, 10), (0, 0, 300, 500));
        v.envolver(80);
        v.carril = Carril { barra: (300, 0, 12, 500), mapa: (220, 0, 80, 500), asa: (0.0, 25.0), lupa: (0.0, 100.0), paso: 2.0, ..Default::default() };
        for x in [305.0, 250.0] {
            v.desliza = 0.0;
            v.agarrar(x, 5.0);
            assert_eq!(v.desliza, 0.0, "agarrar lo que se ve no mueve nada");
            v.tirar(5000.0);
            assert_eq!(v.desliza, v.tope());
            v.tirar(5.0);
            assert_eq!(v.desliza, 0.0);
        }
        v.agarrar(305.0, 250.0);
        assert!((v.desliza - v.tope() / 2.0).abs() < 2.0);
        v.desliza = 0.0;
        v.agarrar(250.0, 400.0);
        assert_eq!(v.desliza, 175.0);
    }
}
