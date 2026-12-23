//! En Windows, el .exe lleva su icono y su nombre.
fn main() {
    println!("cargo:rerun-if-changed=assets/terminaluchi.ico");
    // Lo que cuenta es para qué sistema se compila, no desde cuál.
    if std::env::var_os("CARGO_CFG_WINDOWS").is_none() { return; }
    #[cfg(windows)]
    recursos();
    #[cfg(not(windows))]
    recursos_cruzados();
}
#[cfg(windows)]
fn recursos() {
    let mut r = winresource::WindowsResource::new();
    r.set_icon("assets/terminaluchi.ico").set("FileDescription", "Terminaluchi").set("ProductName", "Terminaluchi");
    r.compile().expect("no se pudo poner el icono");
}
/// Desde Linux, con el windres de mingw.
#[cfg(not(windows))]
fn recursos_cruzados() {
    let d = std::env::var("OUT_DIR").unwrap();
    let (rc, o) = (format!("{d}/icono.rc"), format!("{d}/icono.o"));
    std::fs::write(&rc, "1 ICON \"assets/terminaluchi.ico\"\n").unwrap();
    if std::process::Command::new("x86_64-w64-mingw32-windres").args([&rc, "-O", "coff", "-o", &o]).status().is_ok_and(|s| s.success()) { println!("cargo:rustc-link-arg-bins={o}"); }
}
