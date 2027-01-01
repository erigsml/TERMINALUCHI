//! Los colores del código. Lo separa limn, que va dentro del programa: no hace falta instalar nada.
//! Todo lo que se sabe de limn está aquí; los demás solo ven tonos.
use crate::visor::Linea;
use limn::{Grammar, TokenKind, lang};

/// Tonos que no son de los 16 del tema: `Tema::tono` los saca de su fondo y su texto.
pub const COMENTARIO: u8 = 16;
pub const SIGNO: u8 = 17;
pub const TEXTO: u8 = 255;
/// Con una línea más larga no se colorea: en algunos lenguajes, el tiempo crece con el cuadrado de su largo.
const LINEA: usize = 20_000;
/// Los bloques de código se colorean mientras se dibuja: ahí los topes son más bajos.
const LINEA_BLOQUE: usize = 2_000;
const BLOQUE: usize = 100_000;

fn lenguaje(t: &str, nombre: &str) -> Option<&'static Grammar> {
    let r = lang::all();
    r.lookup_by_path(nombre).or_else(|| {
        // Un script sin extensión dice con qué se ejecuta: «#!/usr/bin/env python3».
        let mut p = t.lines().next()?.strip_prefix("#!")?.split_whitespace();
        let mut q = p.next()?.rsplit('/').next()?;
        if q == "env" { q = p.find(|x| !x.starts_with('-') && !x.contains('='))?; }
        r.lookup(match q.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.') { "node" | "deno" => "js", "bun" | "tsx" => "ts", "sh" | "dash" | "ksh" | "zsh" => "bash", q => q })
    })
}
fn tono(k: TokenKind) -> (u8, u8) {
    use TokenKind::*;
    match k {
        Keyword => (5, 0), Type => (3, 0), Constant | Number => (9, 0), String | Inserted => (2, 0), Escape => (6, 0), Comment => (COMENTARIO, 0),
        Func => (4, 0), Property => (14, 0), Operator | Punctuation => (SIGNO, 0), Section => (4, 1), Deleted | Error => (1, 0), _ => (TEXTO, 0),
    }
}
/// Las líneas de un texto con sus tonos, según el nombre del archivo. `None`: no se sabe qué lenguaje es.
pub fn colorear(t: &str, nombre: &str) -> Option<Vec<Linea>> {
    if t.split('\n').any(|l| l.len() > LINEA) { return None; }
    Some(separar(t, lenguaje(t, nombre)?))
}
/// Un bloque de código de un Markdown. `dice`: lo que va tras las comillas, «js», «rust,ignore» o «ts src/a.ts».
pub fn bloque(t: &str, dice: &str) -> Option<Vec<Linea>> {
    if t.len() > BLOQUE || t.split('\n').any(|l| l.len() > LINEA_BLOQUE) { return None; }
    let q = dice.trim_start_matches([' ', '{', '.']).split([' ', ',', '{', '}', ':']).next().filter(|q| !q.is_empty())?.to_lowercase();
    let r = lang::all();
    Some(separar(t, r.lookup(&q).or_else(|| r.lookup_by_path(&q))?))
}
fn separar(t: &str, g: &Grammar) -> Vec<Linea> {
    let mut v: Vec<Linea> = t.split('\n').map(|l| Linea { txt: l.into(), tonos: vec![] }).collect();
    // Línea en la que va, y el byte del texto donde empieza.
    let (mut n, mut ini) = (0, 0);
    limn::each_token(t, Some(g), Some(lang::all()), |k| {
        let (mut a, fin, (c, e)) = (k.start as usize, k.end as usize, tono(k.kind));
        while a < fin {
            while a > ini + v[n].txt.len() { ini += v[n].txt.len() + 1; n += 1; }
            let l = &mut v[n];
            let b = fin.min(ini + l.txt.len());
            // Los espacios no se ven: se quedan con el tono de antes, y así hay menos que guardar.
            if l.tonos.last().map_or((TEXTO, 0), |q| (q.1, q.2)) != (c, e) && a < b && !t[a..b].trim().is_empty() { l.tonos.push(((a - ini) as u32, c, e)); }
            a = b + 1;
        }
    });
    for l in &mut v { l.tonos.shrink_to_fit(); }
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;
    /// El tono de la primera vez que sale `q`.
    fn de(v: &[Linea], q: &str) -> u8 {
        let (l, b) = v.iter().find_map(|l| l.txt.find(q).map(|b| (l, b))).unwrap();
        l.tonos.iter().rev().find(|x| x.0 as usize <= b).map_or(TEXTO, |x| x.1)
    }
    #[test]
    fn cada_cosa_con_su_tono() {
        let v = colorear("// año ñ\nconst a = \"hola\"; /* uno\n\n  dos */ let b = 12;\n", "x/y.js").unwrap();
        assert_eq!(v.iter().map(|l| l.txt.as_str()).collect::<Vec<_>>(), ["// año ñ", "const a = \"hola\"; /* uno", "", "  dos */ let b = 12;", ""]);
        assert_eq!([de(&v, "año"), de(&v, "const"), de(&v, "a ="), de(&v, "hola"), de(&v, "uno"), de(&v, "dos"), de(&v, "let"), de(&v, "12")], [COMENTARIO, 5, TEXTO, 2, COMENTARIO, COMENTARIO, 5, 9]);
    }
    #[test]
    fn lenguajes_de_diario() {
        for n in ["a.rs", "a.js", "a.jsx", "a.ts", "a.tsx", "a.vue", "a.svelte", "a.astro", "a.prisma", "a.py", "a.cs", "a.java", "a.kt", "a.dart", "a.go", "a.php", "a.rb", "a.swift", "a.c", "a.cpp", "a.html", "a.css", "a.scss", "a.json", "a.toml", "a.yml", "a.sql", "a.sh", "a.ps1", "a.md", "Dockerfile", "Makefile", ".env", ".gitignore"] {
            assert!(lenguaje("", n).is_some(), "{n}");
        }
        for (t, n) in [("#!/bin/bash\n", "bash"), ("#!/usr/bin/env python3\n", "py"), ("#!/usr/bin/env -S node --x\n", "js")] { assert_eq!(lenguaje(t, "orden").map(|g| g.name()), lang::all().lookup(n).map(|g| g.name()), "{t}"); }
        assert!(lenguaje("hola", "LICENSE").is_none());
    }
    #[test]
    fn bloques_por_su_nombre() {
        for n in ["js", "JavaScript", "jsx", "ts", "typescript", "tsx", "rust", "rs", "rust,ignore", "python", "py", "bash", "sh", "shell", "zsh", "console", "powershell", "ps1", "json", "jsonc", "yaml", "yml", "toml", "html", "css", "scss", "sql", "go", "java", "kotlin", "swift", "dart", "php", "ruby", "c", "cpp", "c++", "c#", "csharp", "cs", "diff", "dockerfile", "docker", "xml", "markdown", "md", "vue", "svelte", "astro", "prisma", "graphql", "ini", "make", "makefile", "ts src/a.ts", "{.python}", "js{1,3}", "js:src/a.js"] {
            assert!(bloque("x", n).is_some(), "{n}");
        }
        for n in ["", " ", "esto-no-existe"] { assert!(bloque("x", n).is_none(), "{n}"); }
        assert!(bloque(&"[".repeat(LINEA_BLOQUE + 1), "js").is_none() && bloque(&"a\n".repeat(BLOQUE), "js").is_none());
    }
    #[test]
    fn nada_raro_la_tumba() {
        assert!(colorear(&"{".repeat(LINEA + 1), "a.js").is_none());
        for n in ["a.js", "a.rs", "a.md", "a.html", "a.astro"] { for t in ["", "\n", "\n\n", "`${", "/*\n", "\"ñ\n", "\r\n\r\n", "<a\n>\n", "```\nñ"] { assert_eq!(colorear(t, n).unwrap().iter().map(|l| l.txt.as_str()).collect::<Vec<_>>().join("\n"), t); } }
    }
}
