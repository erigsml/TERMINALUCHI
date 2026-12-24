//! Buscar fuentes con fontconfig.
use std::ffi::{CStr, CString, c_char, c_int, c_void};

#[link(name = "fontconfig")]
unsafe extern "C" {
    fn FcInit() -> c_int;
    fn FcPatternCreate() -> *mut c_void;
    fn FcPatternDestroy(p: *mut c_void);
    fn FcPatternAddString(p: *mut c_void, o: *const c_char, s: *const u8) -> c_int;
    fn FcPatternAddInteger(p: *mut c_void, o: *const c_char, i: c_int) -> c_int;
    fn FcPatternAddCharSet(p: *mut c_void, o: *const c_char, c: *const c_void) -> c_int;
    fn FcCharSetCreate() -> *mut c_void;
    fn FcCharSetAddChar(c: *mut c_void, u: u32) -> c_int;
    fn FcCharSetDestroy(c: *mut c_void);
    fn FcConfigSubstitute(c: *mut c_void, p: *mut c_void, k: c_int) -> c_int;
    fn FcDefaultSubstitute(p: *mut c_void);
    fn FcFontMatch(c: *mut c_void, p: *mut c_void, r: *mut c_int) -> *mut c_void;
    fn FcPatternGetString(p: *mut c_void, o: *const c_char, n: c_int, s: *mut *mut u8) -> c_int;
    fn FcPatternGetInteger(p: *mut c_void, o: *const c_char, n: c_int, i: *mut c_int) -> c_int;
}

/// Pregunta a fontconfig por una fuente; devuelve (ruta, índice). Si no está instalada, una de `reserva`:
/// sin ella, fontconfig da una cualquiera, y en la terminal las letras quedarían separadas.
pub fn buscar(familia: &str, reserva: &str, peso: i32, cursiva: bool, ch: Option<char>) -> Option<(String, usize)> {
    unsafe {
        FcInit();
        let (fam, res) = (CString::new(familia).ok()?, CString::new(reserva).ok()?);
        let p = FcPatternCreate();
        FcPatternAddString(p, c"family".as_ptr(), fam.as_ptr() as _);
        FcPatternAddString(p, c"family".as_ptr(), res.as_ptr() as _);
        FcPatternAddInteger(p, c"weight".as_ptr(), peso);
        FcPatternAddInteger(p, c"slant".as_ptr(), if cursiva { 100 } else { 0 });
        if let Some(ch) = ch {
            let cs = FcCharSetCreate();
            FcCharSetAddChar(cs, ch as u32);
            FcPatternAddCharSet(p, c"charset".as_ptr(), cs);
            FcCharSetDestroy(cs);
        }
        FcConfigSubstitute(std::ptr::null_mut(), p, 0);
        FcDefaultSubstitute(p);
        let mut r = 0;
        let m = FcFontMatch(std::ptr::null_mut(), p, &mut r);
        FcPatternDestroy(p);
        if m.is_null() { return None; }
        let (mut s, mut i) = (std::ptr::null_mut(), 0);
        let res = if FcPatternGetString(m, c"file".as_ptr(), 0, &mut s) == 0 {
            FcPatternGetInteger(m, c"index".as_ptr(), 0, &mut i);
            Some((CStr::from_ptr(s as _).to_string_lossy().into_owned(), (i & 0xffff) as usize))
        } else { None };
        FcPatternDestroy(m);
        res
    }
}

/// Nombres de las letras instaladas; con `fijas`, solo las de ancho fijo.
pub fn familias(fijas: bool) -> Vec<String> {
    let o = std::process::Command::new("fc-list").args(["-f", "%{fontformat}|%{color}|%{family}\n", if fijas { ":spacing=100" } else { ":lang=es" }]).output();
    let t = o.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    // Fuera las que no se pueden dibujar (Type 1) y las de emojis. En «Inter,Inter Medium», la familia es lo primero.
    t.lines().filter_map(|l| { let mut p = l.splitn(3, '|'); let (f, c, n) = (p.next()?, p.next()?, p.next()?); (matches!(f, "TrueType" | "CFF") && c != "True").then(|| n.split(',').next().unwrap_or(n).trim().replace('\\', "")) }).collect()
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn sin_la_letra_pedida_usa_la_reserva() {
        let b = |f| super::buscar(f, "monospace", 80, false, None);
        assert!(b("monospace").is_some());
        assert_eq!(b("Letra Que Nadie Tiene"), b("monospace"));
    }
}
