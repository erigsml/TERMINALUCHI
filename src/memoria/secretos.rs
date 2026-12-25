//! Reconoce lo que parece una contraseña, una API key o un token. En la memoria no se guardan: para eso está el Baúl.
//! No es infalible: frena lo evidente, sin repetir nunca el valor.
use super::nota::llano;

/// Cómo empiezan las claves de los servicios conocidos.
const EMPIEZAN: &[&str] = &["sk-", "sk_live_", "sk_test_", "rk_live_", "pk_live_", "ghp_", "gho_", "ghu_", "ghs_", "ghr_", "github_pat_", "glpat-", "xoxb-", "xoxp-", "xoxa-", "xoxs-", "xapp-", "AKIA", "ASIA", "AIza", "ya29.", "npm_", "pypi-", "dop_v1_", "shpat_", "SG.", "hf_", "gsk_", "xai-", "whsec_", "tskey-", "ntn_", "secret_", "AGE-SECRET-KEY-", "sbp_", "re_", "lin_api_", "figd_"];
const NOMBRES: &[&str] = &["contrasena", "password", "passwd", "passphrase", "pwd", "api key", "api-key", "api_key", "apikey", "access key", "access_key", "secret", "secreto", "token", "clave", "credencial", "pin"];

/// Qué parece haber, o nada.
pub fn parece(t: &str) -> Option<&'static str> {
    if t.contains("PRIVATE KEY-----") { return Some("una clave privada"); }
    for p in t.split(|c: char| !(c.is_ascii_alphanumeric() || "_-./+~".contains(c))) {
        let p = p.trim_matches(['.', '/', '-']);
        if p.len() >= 20 && EMPIEZAN.iter().any(|e| p.starts_with(e)) && p.bytes().any(|b| b.is_ascii_digit()) && p.split_once(['-', '_']).map_or(p, |x| x.1).split(['-', '_', '.']).any(|x| x.len() >= 12) { return Some("una API key"); }
        if p.starts_with("eyJ") && p.len() > 40 && p.matches('.').count() == 2 { return Some("un token"); }
        // Letras al azar: larga, mezclada y sin repetirse.
        if p.split(['/', '.']).any(|p| p.len() >= 32 && p.bytes().filter(u8::is_ascii_digit).count() >= 3 && p.bytes().any(|b| b.is_ascii_lowercase()) && p.bytes().any(|b| b.is_ascii_uppercase()) && entropia(p) > 4.0) { return Some("una clave larga"); }
    }
    // https://usuario:clave@sitio
    for p in t.split_whitespace() { if let Some((_, r)) = p.split_once("://") { let a = r.split('/').next().unwrap_or(""); if a.rsplit_once('@').and_then(|(u, _)| u.split_once(':')).is_some_and(|(_, c)| !c.is_empty() && !hueco(c)) { return Some("una dirección con contraseña"); } } }
    t.lines().find_map(con_nombre)
}
fn entropia(s: &str) -> f32 {
    let mut n = [0u32; 256];
    for b in s.bytes() { n[b as usize] += 1; }
    n.iter().filter(|n| **n > 0).map(|n| { let p = *n as f32 / s.len() as f32; -p * p.log2() }).sum()
}
/// Un lugar donde iría la clave, no la clave: `$TOKEN`, `<tu clave>`, `{{…}}`, `****`.
fn hueco(v: &str) -> bool { v.starts_with(['$', '<', '{', '%', '[', '(']) || v.contains("env.") || v.contains('(') || v.chars().all(|c| "*•.xX_-…".contains(c)) }
/// «La contraseña del correo es …», `API_KEY=…`
fn con_nombre(l: &str) -> Option<&'static str> {
    // Letra por letra, para que las posiciones valgan en los dos.
    let orig: Vec<char> = l.chars().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect();
    let bajo: String = orig.iter().map(|c| if c.is_ascii() { c.to_ascii_lowercase() } else { llano(&c.to_string()).chars().next().unwrap_or(' ') }).collect();
    for n in NOMBRES { let mut va = (0, 0); for (i, _) in bajo.match_indices(n) {
        // Se cuenta desde el anterior: un renglón enorme no debe tardar.
        va = (i, va.1 + bajo[va.0..i].chars().count());
        let ini = va.1 + n.chars().count();
        // Que no sea parte de otra palabra: «enclave», «tokenizar», «pino».
        let pega = |c: Option<&char>| c.is_some_and(|c| c.is_alphabetic());
        if pega(orig.get(ini - n.chars().count() - usize::from(ini > n.chars().count())).filter(|_| ini > n.chars().count())) || pega(orig.get(ini).filter(|c| **c != 's')) { continue; }
        let r: String = orig[ini..].iter().take(600).collect();
        let es = |s: &str| r.find(s).map(|i| (i, i + s.len()));
        let Some((antes, fin)) = [es(":"), es("="), es(" es "), es(" is "), es(" son ")].into_iter().flatten().min().filter(|x| r[..x.0].chars().count() <= 40) else { continue };
        let firme = !r[antes..fin].starts_with(' ');
        let q = r[fin..].trim_start_matches(['=', ':', ' ', '*']);
        let entre = q.starts_with(['"', '\'', '`', '«']);
        let v = q.trim_start_matches(['"', '\'', '`', '«']).split(|c: char| !entre && c.is_whitespace() || "\"'`»,;".contains(c)).next().unwrap_or("").trim_end_matches(['.', ')', '?', '!', ':']);
        let (largo, cifras) = (v.chars().count(), v.chars().filter(char::is_ascii_digit).count());
        if hueco(v) || largo < 4 || v.contains("://") || v.starts_with(['/', '~']) { continue; }
        let palabra = ["contrasena", "password", "passwd", "pwd", "clave", "pin", "passphrase"].contains(n);
        let raro = cifras > 0 && cifras < largo && largo >= 6 || cifras == largo && palabra || largo >= 6 && v.chars().any(|c| "!@#$%&*+=~^".contains(c));
        // Una sola palabra detrás de los dos puntos, aunque no tenga nada raro.
        let sola = firme && largo >= 6 && *n != "clave" && (entre || q.split_whitespace().count() == 1);
        if raro || sola { return Some(if palabra { "una contraseña" } else { "una clave" }); }
    } }
    None
}

#[cfg(test)]
pub mod pruebas {
    use super::*;
    /// Un valor de mentira, armado al vuelo: así este repositorio no tiene escrito nada que parezca una clave.
    pub fn falsa() -> String { ["ejemplo", "123", "!"].concat() }
    pub fn con(antes: &str) -> String { format!("{antes}{}", falsa()) }
    /// Letras y cifras mezcladas, siempre las mismas.
    fn azar(n: usize) -> String { (0..n).map(|i| b"aZ3bY4cX5dW6eV7fU8gT9hS2iR1jQkPlOmN"[i * 11 % 35] as char).collect() }
    #[test]
    fn un_renglon_enorme_no_traba() {
        let t = std::time::Instant::now();
        assert_eq!(parece(&"el pin ".repeat(36_000)), None);
        assert!(parece(&format!("{}{}", "ñandú pin ".repeat(9_000), con("la contraseña es "))).is_some());
        assert!(t.elapsed().as_secs() < 5);
    }
    #[test]
    fn frena_claves() {
        let junta = |v: &[&str]| v.concat();
        for t in [
            junta(&["usa s", "k-", "proj-", &azar(20)]), junta(&["gh", "p_", &azar(36)]), junta(&["AK", "IA", &azar(16)]), junta(&["-----BEGIN OPENSSH PRIV", "ATE KEY-----"]),
            junta(&["ey", "J", &azar(17), ".", &azar(20), ".", &azar(20)]), azar(33),
            con("La contraseña del correo es "), con("API_KEY="), junta(&["pass", "word: ", "perrito"]), junta(&["contra", "seña = ", "\"solo letras\""]),
            junta(&["postgres://ana:", &falsa(), "@host/db"]), junta(&["El p", "in: ", "4821"]), junta(&["**Contra", "seña:** `", &falsa(), "`"]),
        ] { assert!(parece(&t).is_some(), "{t}"); }
    }
    #[test]
    fn deja_lo_normal() {
        for t in ["Ningún commit lleva «Co-Authored-By»", "Las contraseñas van en el Baúl, nunca aquí", "La clave es ir despacio y con calma", "El token se guarda en `$GITHUB_TOKEN`", "API_KEY=<la tuya>", "commit 3919569abcdef0123456789abcdef0123456789a", "Contexto de 48000 tokens: son 16 000 palabras", "https://github.com/erigsml/TERMINALUCHI/blob/main/README.md", "tokenizar: abc123", "Token de diseño: color del fondo", "Ver docs/memoria/PLAN.md y src/charla/orquesta.rs", "Compila con CARGO_TARGET_DIR=$HOME/.cache/terminaluchi-aparte"] { assert_eq!(parece(t), None, "{t}"); }
    }
}
