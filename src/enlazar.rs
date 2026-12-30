//! Qué agentes ya tienen nuestro servidor MCP. Agregarlo cambia con el sistema: `navegador.rs` en Linux y `puente.rs` en Windows.
use crate::agentes::AGENTES;
use crate::baul::Union;
use serde_json::{Value, json};

/// Servidores MCP que ya tiene cada agente. `None` si no se pudo leer o no se conecta así.
pub fn servidores(a: &str) -> Option<serde_json::Map<String, Value>> {
    let r = match a { "claude" => ".claude.json", "agy" => ".gemini/config/mcp_config.json", "gemini" => ".gemini/settings.json", _ => return None };
    let b = std::fs::read(crate::config::home().join(r)).unwrap_or_default();
    // Recién instalado, el archivo no existe o está vacío.
    if b.iter().all(u8::is_ascii_whitespace) { return Some(Default::default()); }
    Some(serde_json::from_slice::<Value>(&b).ok()?["mcpServers"].as_object().cloned().unwrap_or_default())
}
/// La ruta de esta app que se le da a los agentes.
pub fn propio() -> Option<String> {
    #[cfg(windows)]
    if let Some(a) = std::env::current_exe().ok().zip(std::env::var_os("LOCALAPPDATA")).and_then(|(e, d)| alias(&e, d.as_ref())) { return a.to_str().map(String::from); }
    // Si se actualizó mientras corría, Linux le agrega esto a la ruta.
    Some(std::env::current_exe().ok()?.to_str()?.trim_end_matches(" (deleted)").to_string())
}
/// En la tienda, la carpeta del programa lleva la versión y cambia al actualizarse. El alias que pone Windows no.
#[cfg(windows)]
fn alias(exe: &std::path::Path, local: &std::path::Path) -> Option<std::path::PathBuf> {
    if !exe.components().any(|c| c.as_os_str().eq_ignore_ascii_case("WindowsApps")) { return None; }
    let a = local.join(r"Microsoft\WindowsApps\terminaluchi.exe");
    // Es un enlace especial: seguirlo falla aunque exista.
    a.symlink_metadata().is_ok().then_some(a)
}
/// ¿Ya tiene nuestro servidor, con la ruta de esta app?
pub fn unido(a: &str) -> bool {
    let Some(p) = propio() else { return false };
    let toml = |r: &str| std::fs::read_to_string(crate::config::home().join(r)).is_ok_and(|t| t.contains("[mcp_servers.baul]") && (t.contains(&json!(p).to_string()) || t.contains(&format!("'{p}'"))));
    if a == "codex" { return toml(".codex/config.toml"); }
    // Grok usa además los servidores que ya tiene Claude Code.
    if a == "grok" { return toml(".grok/config.toml") || unido("claude"); }
    servidores(a).is_some_and(|s| s.values().any(|v| v["command"] == json!(p) && v["args"] == json!(["baul", "mcp"])))
}
/// Cómo está cada agente: primero los que tienes instalados.
pub fn uniones() -> Vec<(u8, Union)> {
    let hay = crate::agentes::instalados();
    let mut v: Vec<(u8, Union)> = AGENTES.iter().enumerate().map(|(i, a)| {
        let n = a.bins[0];
        (i as u8, if !hay.contains(&(i as u8)) { Union::Falta } else if unido(n) { Union::Hecha } else if matches!(n, "claude" | "agy" | "codex" | "gemini" | "grok") { Union::Lista } else { Union::Guia })
    }).collect();
    v.sort_by_key(|x| x.1 == Union::Falta);
    v
}

#[cfg(all(test, windows))]
mod pruebas {
    #[test]
    fn en_la_tienda_se_da_el_alias() {
        let d = std::env::temp_dir().join(format!("tlu-alias-{}", std::process::id()));
        let tienda = std::path::Path::new(r"C:\Program Files\WindowsApps\Soerig.Terminaluchi_0.9.2.0_x64__yxyhj7maxvy3t\terminaluchi.exe");
        assert_eq!(super::alias(tienda, &d), None);
        let a = d.join(r"Microsoft\WindowsApps\terminaluchi.exe");
        std::fs::create_dir_all(a.parent().unwrap()).unwrap();
        std::fs::write(&a, "").unwrap();
        assert_eq!(super::alias(tienda, &d), Some(a));
        assert_eq!(super::alias(std::path::Path::new(r"C:\Terminaluchi\terminaluchi.exe"), &d), None);
        let _ = std::fs::remove_dir_all(&d);
    }
}
