//! Caracteres de líneas, bloques y braille dibujados a mano para que unan sin cortes.
use crate::lienzo::Lienzo;

// Para U+2500..=U+257F: peso hacia arriba, derecha, abajo, izquierda (0 nada, 1 fina, 2 gruesa, 3 doble).
#[rustfmt::skip]
const L: [&[u8; 4]; 128] = [
b"0101",b"0202",b"1010",b"2020",b"0101",b"0202",b"1010",b"2020",b"0101",b"0202",b"1010",b"2020",b"0110",b"0210",b"0120",b"0220",
b"0011",b"0012",b"0021",b"0022",b"1100",b"1200",b"2100",b"2200",b"1001",b"1002",b"2001",b"2002",b"1110",b"1210",b"2110",b"1120",
b"2120",b"2210",b"1220",b"2220",b"1011",b"1012",b"2011",b"1021",b"2021",b"2012",b"1022",b"2022",b"0111",b"0112",b"0211",b"0212",
b"0121",b"0122",b"0221",b"0222",b"1101",b"1102",b"1201",b"1202",b"2101",b"2102",b"2201",b"2202",b"1111",b"1112",b"1211",b"1212",
b"2111",b"1121",b"2121",b"2112",b"2211",b"1122",b"1221",b"2212",b"1222",b"2122",b"2221",b"2222",b"0101",b"0202",b"1010",b"2020",
b"0303",b"3030",b"0310",b"0130",b"0330",b"0013",b"0031",b"0033",b"1300",b"3100",b"3300",b"1003",b"3001",b"3003",b"1310",b"3130",
b"3330",b"1013",b"3031",b"3033",b"0313",b"0131",b"0333",b"1303",b"3101",b"3303",b"1313",b"3131",b"3333",b"0110",b"0011",b"1001",
b"1100",b"0000",b"0000",b"0000",b"0001",b"1000",b"0100",b"0010",b"0002",b"2000",b"0200",b"0020",b"0201",b"1020",b"0102",b"2010",
];

/// Devuelve `true` si el carácter se dibujó aquí (si no, lo pone la fuente).
pub fn dibujar(l: &mut Lienzo, ch: char, x: i32, y: i32, w: i32, h: i32, c: u32) -> bool {
    let u = ch as u32;
    let fino = (h / 14).max(1);
    match u {
        0x2504..=0x250b | 0x254c..=0x254f | 0x2571..=0x2573 => return false,
        0x256d..=0x2570 => {
            // Esquinas redondeadas
            let (cx, cy) = (x + (w - fino) / 2, y + (h - fino) / 2);
            let r = (w / 2).min(h / 2);
            let (dx, dy) = match u { 0x256d => (1, 1), 0x256e => (-1, 1), 0x256f => (-1, -1), _ => (1, -1) };
            if dy > 0 { l.rect(cx, cy + r, fino, y + h - cy - r, c) } else { l.rect(cx, y, fino, cy - r - y + 1, c) }
            if dx > 0 { l.rect(cx + r, cy, x + w - cx - r, fino, c) } else { l.rect(x, cy, cx - r - x + 1, fino, c) }
            let (ox, oy) = (cx + dx * r, cy + dy * r);
            for yy in 1..=r { for xx in 1..=r {
                let d = ((xx * xx + yy * yy) as f32).sqrt();
                let a = (fino as f32 * 0.5 + 0.6 - (d - r as f32).abs()).clamp(0.0, 1.0);
                if a > 0.0 { l.pixel(ox - dx * xx, oy - dy * yy, c, (a * 255.0) as u32); }
            } }
        }
        0x2500..=0x257f => {
            let p = L[(u - 0x2500) as usize];
            let doble = p.contains(&b'3');
            let sep = fino + 1; // distancia de cada línea doble al centro
            let (mx, my) = (x + (w - fino) / 2, y + (h - fino) / 2);
            let holgura = if doble { sep } else { 0 };
            for (i, &v) in p.iter().enumerate() {
                if v == b'0' { continue; }
                let t = if v == b'2' { fino * 2 } else { fino };
                for &d in if v == b'3' { &[-1, 1][..] } else { &[0][..] } {
                    let (vx, hy) = (x + (w - t) / 2 + d * sep, y + (h - t) / 2 + d * sep);
                    match i {
                        0 => l.rect(vx, y, t, my - y + fino + holgura, c),
                        2 => l.rect(vx, my - holgura, t, y + h - my + holgura, c),
                        1 => l.rect(mx - holgura, hy, x + w - mx + holgura, t, c),
                        _ => l.rect(x, hy, mx - x + fino + holgura, t, c),
                    }
                }
            }
        }
        0x2580 => l.rect(x, y, w, h / 2, c),
        0x2581..=0x2588 => { let a = (h * (u as i32 - 0x2580) + 4) / 8; l.rect(x, y + h - a, w, a, c) }
        0x2589..=0x258f => l.rect(x, y, ((w * (0x2590 - u as i32) + 4) / 8).max(1), h, c),
        0x2590 => l.rect(x + w / 2, y, w - w / 2, h, c),
        0x2591..=0x2593 => l.rect_a(x, y, w, h, c, (u - 0x2590) * 64),
        0x2594 => l.rect(x, y, w, (h / 8).max(1), c),
        0x2595 => l.rect(x + w - (w / 8).max(1), y, (w / 8).max(1), h, c),
        0x2596..=0x259f => {
            // cuadrantes: 1 sup-izq, 2 sup-der, 4 inf-izq, 8 inf-der
            let q = [4, 8, 1, 13, 9, 7, 11, 2, 6, 14][(u - 0x2596) as usize];
            let (a, b) = (w / 2, h / 2);
            if q & 1 != 0 { l.rect(x, y, a, b, c) }
            if q & 2 != 0 { l.rect(x + a, y, w - a, b, c) }
            if q & 4 != 0 { l.rect(x, y + b, a, h - b, c) }
            if q & 8 != 0 { l.rect(x + a, y + b, w - a, h - b, c) }
        }
        0x2800..=0x28ff => {
            let r = (w as f32 / 7.0).max(0.8);
            for (i, (cx, cy)) in [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (0, 3), (1, 3)].iter().enumerate() {
                if (u - 0x2800) >> i & 1 == 1 {
                    l.circulo(x as f32 + w as f32 * (0.28 + 0.44 * *cx as f32), y as f32 + h as f32 * (0.2 + 0.2 * *cy as f32), r, c);
                }
            }
        }
        _ => return false,
    }
    true
}
