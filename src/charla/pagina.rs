//! Un `.html` del equipo, visto dentro del chat: el navegador que ya tienes lo dibuja sin ventana y aquí queda la foto.
//! Sin red y con un perfil vacío: verlo no avisa a nadie ni toca tus sesiones.
use image::RgbaImage;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant, SystemTime};

const ANCHO: u32 = 1280;
const ALTO: u32 = 800;
const ESPERA: Duration = Duration::from_secs(20);

pub fn es(p: &Path) -> bool { p.extension().is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm")) }
pub fn fecha(p: &Path) -> Option<SystemTime> { std::fs::metadata(p).ok()?.modified().ok() }

#[cfg(unix)]
fn navegador() -> Option<PathBuf> {
    let v = ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "brave-browser", "microsoft-edge"];
    let rutas: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("PATH")?).collect();
    v.iter().find_map(|n| rutas.iter().map(|d| d.join(n)).find(|p| p.is_file()))
}
#[cfg(windows)]
fn navegador() -> Option<PathBuf> {
    let v = [r"Google\Chrome\Application\chrome.exe", r"Microsoft\Edge\Application\msedge.exe", r"BraveSoftware\Brave-Browser\Application\brave.exe"];
    let casas: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"].iter().filter_map(|k| std::env::var_os(k).map(PathBuf::from)).collect();
    v.iter().find_map(|n| casas.iter().map(|d| d.join(n)).find(|p| p.is_file()))
}

/// Tarda lo que un navegador en abrir: siempre fuera del hilo de la ventana.
pub fn foto(p: &Path) -> Option<RgbaImage> {
    if !p.is_file() { return None; }
    let nav = navegador()?;
    let dir = crate::config::dir_cache().join("paginas").join(crate::sistema::azar().ok()?);
    std::fs::create_dir_all(&dir).ok()?;
    let r = dibujar(&nav, p, &dir);
    let _ = std::fs::remove_dir_all(&dir);
    r
}
fn dibujar(nav: &Path, p: &Path, dir: &Path) -> Option<RgbaImage> {
    let sale = dir.join("foto.png");
    let con = |k: &str, v: &Path| { let mut o = std::ffi::OsString::from(k); o.push(v); o };
    let mut c = crate::sistema::orden(&nav.to_string_lossy());
    c.args(["--headless=new", "--disable-gpu", "--hide-scrollbars", "--mute-audio", "--no-first-run", "--no-default-browser-check", "--disable-extensions", "--disable-background-networking"]);
    // Nada sale a internet, tampoco por un proxy.
    c.args(["--no-proxy-server", "--host-resolver-rules=MAP * ~NOTFOUND", "--force-webrtc-ip-handling-policy=disable_non_proxied_udp"]);
    c.arg("--virtual-time-budget=2000").arg(format!("--window-size={ANCHO},{ALTO}"));
    c.arg(con("--user-data-dir=", &dir.join("perfil"))).arg(con("--screenshot=", &sale)).arg(p);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    let mut h = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()?;
    let t = Instant::now();
    let bien = loop {
        match h.try_wait() { Ok(Some(e)) => break e.success(), Ok(None) if t.elapsed() < ESPERA => std::thread::sleep(Duration::from_millis(40)), _ => break false }
    };
    if !bien {
        // Con todo lo que haya abierto.
        #[cfg(unix)]
        unsafe { libc::killpg(h.id() as i32, libc::SIGKILL); }
        let _ = h.kill();
        let _ = h.wait();
        return None;
    }
    Some(image::open(&sale).ok()?.into_rgba8())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn reconoce_paginas() {
        assert!(es(Path::new("/a/b.html")) && es(Path::new("/a/B.HTM")));
        assert!(!es(Path::new("/a/b.png")) && !es(Path::new("/a/html")));
    }
    /// Necesita un navegador: `cargo test -- --ignored pagina`.
    #[test]
    #[ignore]
    fn dibuja_sin_red() {
        use std::io::Read;
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.set_nonblocking(true).unwrap();
        let d = std::env::temp_dir().join(format!("tl-pagina-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("con espacio ñ.html");
        std::fs::write(&f, format!("<body style='margin:0;background:#f00'><script>document.body.style.background='#00ff00'</script><img src='http://{}/x'>", l.local_addr().unwrap())).unwrap();
        let im = foto(&f).unwrap();
        assert_eq!((im.width(), im.height()), (ANCHO, ALTO));
        assert_eq!(im.get_pixel(1000, 600).0, [0, 255, 0, 255]);
        if let Ok((mut s, _)) = l.accept() { let mut b = [0; 200]; let n = s.read(&mut b).unwrap_or(0); panic!("salió a la red: {}", String::from_utf8_lossy(&b[..n])); }
        assert!(foto(&d.join("no.html")).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }
}
