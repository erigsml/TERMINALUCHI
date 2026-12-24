use super::Escucha;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use windows_sys::Wdk::System::Threading::NtQueryInformationProcess;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_INSUFFICIENT_BUFFER, FILETIME, HANDLE, INVALID_HANDLE_VALUE, SYSTEMTIME, UNICODE_STRING, WAIT_TIMEOUT};
use windows_sys::Win32::NetworkManagement::IpHelper::*;
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::LibraryLoader::SetDllDirectoryW;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

fn ancho(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

/// Un HANDLE que se cierra solo.
struct Asa(HANDLE);
impl Drop for Asa { fn drop(&mut self) { unsafe { CloseHandle(self.0); } } }
fn abrir(pid: i32, permisos: u32) -> Option<Asa> {
    if pid <= 4 { return None; }
    let h = unsafe { OpenProcess(permisos, 0, pid as u32) };
    (!h.is_null()).then_some(Asa(h))
}

/// Se llama al principio de `main`, cuando todavía no hay otros hilos.
pub fn preparar() {
    // Las DLL no se buscan en la carpeta actual, que puede ser la de un repositorio ajeno.
    unsafe { SetDllDirectoryW([0u16].as_ptr()); }
    // Mientras exista, el instalador sabe que está abierta y no la cierra. Windows lo suelta al salir.
    let abierta: Vec<u16> = "Terminaluchi-abierta\0".encode_utf16().collect();
    unsafe { CreateMutexW(std::ptr::null(), 0, abierta.as_ptr()); }
    // Las shells heredan nuestro entorno: fuera el rastro de la terminal o del agente que nos abrió.
    for (k, _) in std::env::vars_os() {
        if crate::pty::sobra(&k.to_string_lossy()) { unsafe { std::env::remove_var(&k); } }
    }
}
/// ¿Windows pide volver a pintar algo de la ventana? Al cambiar de tamaño mueve por su cuenta lo que ya se veía.
pub fn pide_pintar(v: &winit::window::Window) -> bool {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(RawWindowHandle::Win32(h)) = v.window_handle().map(|h| h.as_raw()) else { return false };
    unsafe { windows_sys::Win32::Graphics::Gdi::GetUpdateRect(h.hwnd.get() as _, std::ptr::null_mut(), 0) != 0 }
}
pub fn soltar_memoria() {}
/// Dónde guardar lo nuestro. A una aplicación de Microsoft Store, Windows le aparta su propia copia de AppData y las shells
/// no la ven: por eso se usa la ruta real de esa copia, la misma para todos.
pub fn datos_locales() -> Option<PathBuf> {
    static D: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    D.get_or_init(|| {
        let d = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
        let mut n = [0u16; 256];
        let mut l = n.len() as u32;
        let r = unsafe { windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName(&mut l, n.as_mut_ptr()) };
        if r != 0 { return Some(d); }
        Some(d.join("Packages").join(String::from_utf16_lossy(&n[..(l as usize).saturating_sub(1)])).join(r"LocalCache\Local"))
    }).clone()
}
pub fn sin_prisa() { unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN); } }
/// Windows no tiene un equivalente sencillo.
pub fn reservado(_: bool) {}
pub fn bytes_al_azar(b: &mut [u8]) -> std::io::Result<()> {
    #[link(name = "advapi32")]
    unsafe extern "system" { fn SystemFunction036(b: *mut u8, n: u32) -> u8; }
    if unsafe { SystemFunction036(b.as_mut_ptr(), b.len() as u32) } == 0 { return Err(std::io::Error::other("sin números al azar")); }
    Ok(())
}

/// Un programa de consola lanzado desde una ventana abriría la suya: aquí no se ve.
pub fn orden(programa: &str) -> Command {
    let mut c = Command::new(programa);
    std::os::windows::process::CommandExt::creation_flags(&mut c, CREATE_NO_WINDOW);
    c
}
pub fn abrir_fuera(que: &str) {
    // A «C:\x» Windows le busca antes un «C:\x.exe»: con la barra o el punto al final solo puede ser lo que se pidió.
    let p = std::path::Path::new(que);
    let (verbo, que) = if p.is_dir() { ("explore", format!("{}\\", que.trim_end_matches(['\\', '/']))) }
        else if p.is_file() && p.extension().is_none() { ("open", format!("{que}.")) } else { ("open", que.to_string()) };
    let q = ancho(&que);
    std::thread::spawn(move || unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(std::ptr::null_mut(), ancho(verbo).as_ptr(), q.as_ptr(), std::ptr::null(), std::ptr::null(), windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL);
    });
}
/// Lo que hay en tu perfil ya es solo tuyo por los permisos de la carpeta.
pub fn privado(o: &mut std::fs::OpenOptions) -> &mut std::fs::OpenOptions { o }

/// Abre el diálogo de Windows para elegir una foto. `Ok(None)` si se canceló.
pub fn elegir_foto() -> Result<Option<PathBuf>, String> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::UI::Controls::Dialogs::{GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OPENFILENAMEW};
    let filtro: Vec<u16> = "Fotos\0*.jpg;*.jpeg;*.png;*.webp;*.bmp\0\0".encode_utf16().collect();
    let mut b = [0u16; 2048];
    let mut o: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    (o.lStructSize, o.lpstrFilter, o.lpstrFile, o.nMaxFile, o.Flags) = (size_of::<OPENFILENAMEW>() as u32, filtro.as_ptr(), b.as_mut_ptr(), b.len() as u32, OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR);
    let si = unsafe { GetOpenFileNameW(&mut o) } != 0;
    let n = b.iter().position(|c| *c == 0).unwrap_or(0);
    Ok((si && n > 0).then(|| std::ffi::OsString::from_wide(&b[..n]).into()))
}
/// Llama a `avisa` cada vez que cambia ese archivo. Se mira la fecha una vez por segundo.
pub fn vigilar(ruta: PathBuf, avisa: impl Fn() + Send + 'static) {
    let _ = std::thread::Builder::new().name("vigia".into()).stack_size(64 << 10).spawn(move || {
        let ver = || std::fs::metadata(&ruta).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
        let mut antes = ver();
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            let ya = ver();
            if ya.is_some() && ya != antes { antes = ya; avisa(); }
        }
    });
}

/// (día local desde 1970, día de la semana con lunes = 0, hora, mes, día del mes)
pub fn local(ts: u32) -> (i32, usize, usize, u32, u32) {
    let n = (ts as u64 + 11_644_473_600) * 10_000_000;
    let f = FILETIME { dwLowDateTime: n as u32, dwHighDateTime: (n >> 32) as u32 };
    let (mut u, mut l) = unsafe { std::mem::zeroed::<(SYSTEMTIME, SYSTEMTIME)>() };
    unsafe {
        FileTimeToSystemTime(&f, &mut u);
        if SystemTimeToTzSpecificLocalTime(std::ptr::null(), &u, &mut l) == 0 { l = u; }
    }
    // Días desde 1970 (algoritmo de Howard Hinnant).
    let (y, m, d) = (l.wYear as i32, l.wMonth as i32, l.wDay as i32);
    let y2 = if m <= 2 { y - 1 } else { y };
    let e = y2.div_euclid(400);
    let yoe = y2 - e * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    (e * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468, (l.wDayOfWeek as usize + 6) % 7, l.wHour as usize, m as u32 - 1, d as u32)
}

/// Nombre del proceso y sus argumentos.
pub fn proceso(pid: i32) -> Option<(String, Vec<String>)> {
    let h = abrir(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
    let mut b = vec![0u16; 1024];
    let mut n = b.len() as u32;
    let exe = if unsafe { QueryFullProcessImageNameW(h.0, 0, b.as_mut_ptr(), &mut n) } != 0 { String::from_utf16_lossy(&b[..n as usize]) } else { String::new() };
    // 60 = ProcessCommandLineInformation: un UNICODE_STRING seguido de su texto. u64 por la alineación.
    let mut b = vec![0u64; 8 << 10];
    let mut n = 0;
    let r = unsafe { NtQueryInformationProcess(h.0, 60, b.as_mut_ptr().cast(), (b.len() * 8) as u32, &mut n) };
    let args = if r >= 0 {
        let s = unsafe { &*(b.as_ptr() as *const UNICODE_STRING) };
        if s.Buffer.is_null() { vec![] } else { partir(&String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(s.Buffer, s.Length as usize / 2) })) }
    } else { vec![] };
    if exe.is_empty() && args.is_empty() { return None; }
    Some((super::base(&exe).to_lowercase(), args))
}
/// Separa una línea de comandos; para reconocer programas no hacen falta las reglas raras de las comillas.
fn partir(s: &str) -> Vec<String> {
    let (mut v, mut a, mut com) = (vec![], String::new(), false);
    for c in s.chars() {
        if c == '"' { com = !com; } else if c.is_whitespace() && !com { if !a.is_empty() { v.push(std::mem::take(&mut a)); } } else { a.push(c); }
    }
    if !a.is_empty() { v.push(a); }
    v
}
pub fn existe(pid: i32) -> bool { abrir(pid, PROCESS_SYNCHRONIZE).is_some_and(|h| unsafe { WaitForSingleObject(h.0, 0) } == WAIT_TIMEOUT) }
/// Windows no dice en qué carpeta está otro proceso.
pub fn carpeta(_: i32) -> PathBuf { PathBuf::new() }
pub fn terminar(pid: i32) { if let Some(h) = abrir(pid, PROCESS_TERMINATE) { unsafe { TerminateProcess(h.0, 1); } } }

/// Árbol de procesos en este instante: de cada uno, su padre.
pub struct Arbol(HashMap<i32, i32>);
impl Arbol {
    pub fn leer() -> Arbol {
        let mut m = HashMap::new();
        unsafe {
            let h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if h == INVALID_HANDLE_VALUE { return Arbol(m); }
            let h = Asa(h);
            let mut e = std::mem::zeroed::<PROCESSENTRY32W>();
            e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut hay = Process32FirstW(h.0, &mut e);
            while hay != 0 { m.insert(e.th32ProcessID as i32, e.th32ParentProcessID as i32); hay = Process32NextW(h.0, &mut e); }
        }
        Arbol(m)
    }
    /// Aquí no hay sesiones como en Linux: la segunda parte es el mismo proceso.
    pub fn padre(&self, pid: i32) -> Option<(i32, i32)> { self.0.get(&pid).map(|p| (*p, pid)) }
    /// Todo lo que cuelga de `pid`, de lo más cercano a lo más lejano.
    pub fn descendientes(&self, pid: i32) -> Vec<i32> {
        let mut v = vec![pid];
        let mut i = 0;
        while i < v.len() { let p = v[i]; let mut h: Vec<i32> = self.0.iter().filter(|(k, q)| **q == p && !v.contains(k)).map(|(k, _)| *k).collect(); h.sort(); v.extend(h); i += 1; }
        v.remove(0);
        v
    }
}

pub fn escuchas() -> Vec<Escucha> {
    let mut v = vec![];
    // Los puertos vienen en el orden de la red.
    let puerto = |p: u32| u16::from_be(p as u16);
    if let Some(b) = tabla(AF_INET as u32) {
        let t = b.as_ptr() as *const MIB_TCPTABLE_OWNER_PID;
        for f in unsafe { std::slice::from_raw_parts((&raw const (*t).table).cast::<MIB_TCPROW_OWNER_PID>(), (*t).dwNumEntries as usize) } {
            v.push(Escucha { pid: f.dwOwningPid as i32, puerto: puerto(f.dwLocalPort), red: f.dwLocalAddr.to_ne_bytes()[0] != 127 });
        }
    }
    if let Some(b) = tabla(AF_INET6 as u32) {
        let t = b.as_ptr() as *const MIB_TCP6TABLE_OWNER_PID;
        for f in unsafe { std::slice::from_raw_parts((&raw const (*t).table).cast::<MIB_TCP6ROW_OWNER_PID>(), (*t).dwNumEntries as usize) } {
            v.push(Escucha { pid: f.dwOwningPid as i32, puerto: puerto(f.dwLocalPort), red: !std::net::Ipv6Addr::from(f.ucLocalAddr).is_loopback() });
        }
    }
    v
}
/// La tabla de conexiones en escucha. u64 por la alineación.
fn tabla(familia: u32) -> Option<Vec<u64>> {
    let mut n = 16 << 10;
    for _ in 0..5 {
        let mut b = vec![0u64; n as usize / 8 + 1];
        n = (b.len() * 8) as u32;
        match unsafe { GetExtendedTcpTable(b.as_mut_ptr().cast(), &mut n, 0, familia, TCP_TABLE_OWNER_PID_LISTENER, 0) } {
            0 => return Some(b),
            ERROR_INSUFFICIENT_BUFFER => n += 4096,
            _ => return None,
        }
    }
    None
}
