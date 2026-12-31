//! Dibujo por CPU sobre el búfer de la ventana (0xRRGGBB por píxel).

pub struct Lienzo<'a> {
    pub buf: &'a mut [u32],
    pub w: i32,
    pub h: i32,
    pub clip: (i32, i32, i32, i32), // x0, y0, x1, y1
    /// Foto de fondo, ya mezclada con el color del tema.
    pub mural: Option<crate::mural::Lamina>,
}

#[inline]
pub fn mezclar(bg: u32, fg: u32, a: u32) -> u32 {
    // a: 0..=255
    let a = a + (a >> 7); // 0..=256
    let ia = 256 - a;
    let rb = ((bg & 0xff00ff) * ia + (fg & 0xff00ff) * a) >> 8 & 0xff00ff;
    let g = ((bg & 0x00ff00) * ia + (fg & 0x00ff00) * a) >> 8 & 0x00ff00;
    rb | g
}

impl<'a> Lienzo<'a> {
    pub fn new(buf: &'a mut [u32], w: i32, h: i32) -> Self {
        Self { buf, w, h, clip: (0, 0, w, h), mural: None }
    }
    /// Limita el dibujo a un rectángulo; devuelve el recorte anterior para restaurarlo.
    pub fn recortar(&mut self, x: i32, y: i32, w: i32, h: i32) -> (i32, i32, i32, i32) {
        let v = self.clip;
        self.clip = (x.max(v.0), y.max(v.1), (x + w).min(v.2), (y + h).min(v.3));
        v
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let (x0, x1) = (x.max(self.clip.0), (x + w).min(self.clip.2));
        if x0 >= x1 { return; }
        for yy in y.max(self.clip.1)..(y + h).min(self.clip.3) {
            let b = (yy * self.w) as usize;
            self.buf[b + x0 as usize..b + x1 as usize].fill(c);
        }
    }
    /// Fondo de la ventana: la foto si hay una; si no, el color.
    pub fn base(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        self.rect(x, y, w, h, c);
        let Some((m, mw, mh)) = self.mural.clone() else { return };
        let (x0, x1) = (x.max(self.clip.0), (x + w).min(self.clip.2).min(mw));
        if x0 >= x1 { return; }
        for yy in y.max(self.clip.1)..(y + h).min(self.clip.3).min(mh) {
            let (b, d) = ((yy * self.w) as usize, (yy * mw) as usize);
            self.buf[b + x0 as usize..b + x1 as usize].copy_from_slice(&m[d + x0 as usize..d + x1 as usize]);
        }
    }
    /// Barras y paneles laterales: dejan ver la foto, más apagada.
    pub fn barra(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        if self.mural.is_none() { return self.rect(x, y, w, h, c); }
        self.base(x, y, w, h, c);
        self.rect_a(x, y, w, h, c, 150);
    }
    /// Miniatura estirada a `w`×`h`, con las esquinas redondeadas.
    pub fn mini(&mut self, x: i32, y: i32, w: i32, h: i32, r: f32, m: &[u32]) {
        let (mw, mh) = crate::mural::MINI;
        if m.len() != (mw * mh) as usize { return; }
        for yy in (y.max(self.clip.1) - y)..((y + h).min(self.clip.3) - y) {
            for xx in (x.max(self.clip.0) - x)..((x + w).min(self.clip.2) - x) {
                let a = Self::cobertura(xx as f32 + 0.5, yy as f32 + 0.5, w as f32, h as f32, r);
                let (fx, fy) = ((xx * (mw - 1) * 256 / w.max(1)), (yy * (mh - 1) * 256 / h.max(1)));
                let i = ((fy >> 8) * mw + (fx >> 8)) as usize;
                let (dx, dy) = ((fx & 255) as u32, (fy & 255) as u32);
                let c = mezclar(mezclar(m[i], m[i + 1], dx), mezclar(m[i + mw as usize], m[i + mw as usize + 1], dx), dy);
                if a > 0.0 { self.pixel(x + xx, y + yy, c, (a * 255.0) as u32); }
            }
        }
    }
    pub fn rect_a(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32, a: u32) {
        let (x0, x1) = (x.max(self.clip.0), (x + w).min(self.clip.2));
        if x0 >= x1 { return; }
        for yy in y.max(self.clip.1)..(y + h).min(self.clip.3) {
            let b = (yy * self.w) as usize;
            for p in &mut self.buf[b + x0 as usize..b + x1 as usize] { *p = mezclar(*p, c, a); }
        }
    }
    #[inline]
    pub fn pixel(&mut self, x: i32, y: i32, c: u32, a: u32) {
        if x >= self.clip.0 && x < self.clip.2 && y >= self.clip.1 && y < self.clip.3 {
            let p = &mut self.buf[(y * self.w + x) as usize];
            *p = mezclar(*p, c, a);
        }
    }
    fn cobertura(px: f32, py: f32, w: f32, h: f32, r: f32) -> f32 {
        let dx = (r - px).max(px - (w - r)).max(0.0);
        let dy = (r - py).max(py - (h - r)).max(0.0);
        if dx == 0.0 || dy == 0.0 { return if px > 0.0 && py > 0.0 && px < w && py < h { 1.0 } else { 0.0 }; }
        (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0)
    }
    /// Rectángulo con esquinas redondeadas y suavizadas.
    pub fn redondo(&mut self, x: i32, y: i32, w: i32, h: i32, r: f32, c: u32, a: u32) {
        let r = r.min(w as f32 / 2.0).min(h as f32 / 2.0).max(0.0);
        let ri = r.ceil() as i32;
        self.rect_a(x, y + ri, w, h - 2 * ri, c, a);
        for k in 0..ri {
            for yy in [k, h - 1 - k] {
                self.rect_a(x + ri, y + yy, w - 2 * ri, 1, c, a);
                for i in 0..ri {
                    for xx in [i, w - 1 - i] {
                        let cov = Self::cobertura(xx as f32 + 0.5, yy as f32 + 0.5, w as f32, h as f32, r);
                        if cov > 0.0 { self.pixel(x + xx, y + yy, c, (cov * a as f32) as u32); }
                    }
                }
            }
        }
    }
    /// Borde de 1 px con esquinas redondeadas.
    pub fn borde(&mut self, x: i32, y: i32, w: i32, h: i32, r: f32, c: u32, a: u32) {
        let ri = r.ceil() as i32;
        self.rect_a(x + ri, y, w - 2 * ri, 1, c, a);
        self.rect_a(x + ri, y + h - 1, w - 2 * ri, 1, c, a);
        self.rect_a(x, y + ri, 1, h - 2 * ri, c, a);
        self.rect_a(x + w - 1, y + ri, 1, h - 2 * ri, c, a);
        for k in 0..ri {
            for yy in [k, h - 1 - k] {
                for i in 0..ri {
                    for xx in [i, w - 1 - i] {
                        let (px, py) = (xx as f32 + 0.5, yy as f32 + 0.5);
                        let cov = Self::cobertura(px, py, w as f32, h as f32, r)
                            - Self::cobertura(px - 1.0, py - 1.0, w as f32 - 2.0, h as f32 - 2.0, r - 1.0);
                        if cov > 0.0 { self.pixel(x + xx, y + yy, c, (cov * a as f32) as u32); }
                    }
                }
            }
        }
    }
    /// Borde grueso y redondeado que va de un color a otro, en diagonal.
    #[allow(clippy::too_many_arguments)]
    pub fn aro(&mut self, x: i32, y: i32, w: i32, h: i32, r: f32, g: i32, (c1, c2): (u32, u32), a: u32) {
        if w <= 2 * g || h <= 2 * g { return; }
        let r = r.min(w as f32 / 2.0).min(h as f32 / 2.0);
        let (ri, gf) = ((r.ceil() as i32).max(g), g as f32);
        let punto = |l: &mut Self, i: i32, j: i32, esquina: bool| {
            let cov = if esquina {
                let (px, py) = (i as f32 + 0.5, j as f32 + 0.5);
                Self::cobertura(px, py, w as f32, h as f32, r) - Self::cobertura(px - gf, py - gf, w as f32 - 2.0 * gf, h as f32 - 2.0 * gf, (r - gf).max(0.0))
            } else { 1.0 };
            if cov > 0.0 { l.pixel(x + i, y + j, mezclar(c1, c2, (i as i64 * 127 / w as i64 + j as i64 * 127 / h as i64) as u32), (cov * a as f32) as u32); }
        };
        for j in 0..h {
            let punta = j < ri || j >= h - ri;
            let n = if punta { ri } else { g };
            for i in 0..n { punto(self, i, j, punta); punto(self, w - 1 - i, j, punta); }
            if j < g || j >= h - g { for i in ri..w - ri { punto(self, i, j, false); } }
        }
    }
    pub fn circulo(&mut self, cx: f32, cy: f32, r: f32, c: u32) {
        for y in (cy - r - 1.0) as i32..=(cy + r + 1.0) as i32 {
            for x in (cx - r - 1.0) as i32..=(cx + r + 1.0) as i32 {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                let cov = (r - d + 0.5).clamp(0.0, 1.0);
                if cov > 0.0 { self.pixel(x, y, c, (cov * 255.0) as u32); }
            }
        }
    }
    /// Mancha de tinta: máscara alfa de 8 bits teñida con un color.
    pub fn mascara(&mut self, x: i32, y: i32, w: i32, h: i32, m: &[u8], c: u32) {
        let (x0, x1) = (x.max(self.clip.0), (x + w).min(self.clip.2));
        if x0 >= x1 { return; }
        for yy in y.max(self.clip.1)..(y + h).min(self.clip.3) {
            let src = &m[((yy - y) * w + x0 - x) as usize..((yy - y) * w + x1 - x) as usize];
            let b = (yy * self.w) as usize;
            for (p, &a) in self.buf[b + x0 as usize..b + x1 as usize].iter_mut().zip(src) {
                match a { 0 => {} 255 => *p = c, a => *p = mezclar(*p, c, a as u32) }
            }
        }
    }
    pub fn imagen(&mut self, x: i32, y: i32, w: i32, h: i32, rgba: &[u8]) {
        for yy in 0..h {
            for xx in 0..w {
                let i = ((yy * w + xx) * 4) as usize;
                let c = (rgba[i] as u32) << 16 | (rgba[i + 1] as u32) << 8 | rgba[i + 2] as u32;
                if rgba[i + 3] > 0 { self.pixel(x + xx, y + yy, c, rgba[i + 3] as u32); }
            }
        }
    }
}
