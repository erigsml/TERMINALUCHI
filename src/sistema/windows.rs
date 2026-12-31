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
    let abierta: Vec<u16> = "Terminaluchi-Chat-abierta\0".encode_utf16().collect();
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
/// Dónde está el ratón al soltar un archivo: el aviso de Windows no lo dice.
pub fn raton(v: &winit::window::Window) -> Option<(f32, f32)> {
    let mut p = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
    let h = asa(v)?;
    (unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) != 0 && windows_sys::Win32::Graphics::Gdi::ScreenToClient(h, &mut p) != 0 }).then_some((p.x as f32, p.y as f32))
}
fn asa(v: &winit::window::Window) -> Option<windows_sys::Win32::Foundation::HWND> {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let RawWindowHandle::Win32(h) = v.window_handle().ok()?.as_raw() else { return None };
    Some(h.hwnd.get() as _)
}
/// Sacar archivos de la ventana, copiándolos o arrastrándolos. Recibirlos ya lo hace la librería de ventanas,
/// que también deja OLE listo en este hilo.
pub struct Llevar;
impl Llevar {
    pub fn nuevo(_: &winit::window::Window, _: crate::terminal::Proxy) -> Option<Self> { Some(Llevar) }
    pub fn copiar(&self, p: &[PathBuf]) -> bool {
        use windows_sys::Win32::System::Ole::{OleFlushClipboard, OleSetClipboard};
        // `OleFlushClipboard`: lo copiado sigue ahí aunque se cierre Terminaluchi.
        Objeto::de(p).is_some_and(|o| unsafe { OleSetClipboard(o.0) >= 0 && OleFlushClipboard() >= 0 })
    }
    /// ¿Hay archivos o una imagen que pegar?
    pub fn hay(&self) -> bool {
        use windows_sys::Win32::System::{DataExchange::IsClipboardFormatAvailable, Ole::{CF_DIB, CF_HDROP}};
        [CF_HDROP as u32, CF_DIB as u32, formato_png()].into_iter().any(|f| f != 0 && unsafe { IsClipboardFormatAvailable(f) != 0 })
    }
    /// Cómo leer lo copiado. Se hace en otro hilo: el otro programa puede tardar en darlo.
    pub fn traer(&self) -> Option<impl FnOnce() -> Option<crate::gestor::Traido> + Send + 'static> {
        use crate::gestor::Traido;
        use windows_sys::Win32::System::Ole::CF_DIB;
        Some(|| {
            let (png, dib) = {
                let p = Portapapeles::abrir()?;
                let v = p.archivos();
                if !v.is_empty() { return Some(Traido::Rutas(v)); }
                let png = p.datos(formato_png()).filter(|b| b.starts_with(b"\x89PNG"));
                let dib = if png.is_none() { p.datos(CF_DIB as u32) } else { None };
                (png, dib)
            };
            // Ya cerrado: convertir una captura grande no hace esperar a los demás programas.
            Some(Traido::Imagen(png.or_else(|| dib_a_png(&dib?))?, "png"))
        })
    }
    /// Vuelve cuando se suelta el botón.
    pub fn arrastrar(&self, v: &winit::window::Window, p: &[PathBuf], _: (Vec<u32>, i32, i32, i32)) -> bool {
        use windows_sys::Win32::{System::Ole::DROPEFFECT_COPY, UI::Shell::SHDoDragDrop};
        let (Some(h), Some(o)) = (asa(v), Objeto::de(p)) else { return false };
        let mut efecto = 0;
        unsafe { SHDoDragDrop(h, o.0, std::ptr::null_mut(), DROPEFFECT_COPY, &mut efecto) >= 0 }
    }
}
/// El formato con que los navegadores y la herramienta de recortes copian un PNG. 0 si no se pudo.
fn formato_png() -> u32 { unsafe { windows_sys::Win32::System::DataExchange::RegisterClipboardFormatW(ancho("PNG").as_ptr()) } }
/// El portapapeles abierto; se cierra solo.
struct Portapapeles;
impl Drop for Portapapeles { fn drop(&mut self) { unsafe { windows_sys::Win32::System::DataExchange::CloseClipboard(); } } }
impl Portapapeles {
    /// Solo lo puede tener abierto un programa a la vez: si está ocupado, se espera un poco.
    fn abrir() -> Option<Self> {
        for _ in 0..20 {
            if unsafe { windows_sys::Win32::System::DataExchange::OpenClipboard(std::ptr::null_mut()) } != 0 { return Some(Portapapeles); }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        None
    }
    fn archivos(&self) -> Vec<PathBuf> {
        use windows_sys::Win32::{System::{DataExchange::GetClipboardData, Ole::CF_HDROP}, UI::Shell::DragQueryFileW};
        let h = unsafe { GetClipboardData(CF_HDROP as u32) };
        if h.is_null() { return vec![]; }
        (0..unsafe { DragQueryFileW(h as _, u32::MAX, std::ptr::null_mut(), 0) }).map(|i| {
            let mut b = vec![0u16; unsafe { DragQueryFileW(h as _, i, std::ptr::null_mut(), 0) } as usize + 1];
            let n = unsafe { DragQueryFileW(h as _, i, b.as_mut_ptr(), b.len() as u32) } as usize;
            PathBuf::from(String::from_utf16_lossy(&b[..n]))
        }).collect()
    }
    /// Una copia de lo que haya en ese formato.
    fn datos(&self, formato: u32) -> Option<Vec<u8>> {
        use windows_sys::Win32::System::{DataExchange::GetClipboardData, Memory::{GlobalLock, GlobalSize, GlobalUnlock}};
        const TOPE: usize = 256 << 20;
        unsafe {
            let h = GetClipboardData(formato);
            if h.is_null() { return None; }
            let n = GlobalSize(h);
            if n == 0 || n > TOPE { return None; }
            let p = GlobalLock(h);
            if p.is_null() { return None; }
            let b = std::slice::from_raw_parts(p as *const u8, n).to_vec();
            GlobalUnlock(h);
            Some(b)
        }
    }
}
/// Una captura llega como un BMP sin la cabecera del archivo.
fn dib_a_png(b: &[u8]) -> Option<Vec<u8>> {
    use image::{DynamicImage, ImageFormat, codecs::bmp::BmpDecoder};
    use std::io::Cursor;
    let mut i = DynamicImage::from_decoder(BmpDecoder::new_without_file_header(Cursor::new(b)).ok()?).ok()?;
    // Hay programas que dejan la transparencia a cero sin querer decir que no se vea nada.
    if i.color().has_alpha() && i.to_rgba8().pixels().all(|p| p[3] == 0) { i = DynamicImage::ImageRgb8(i.to_rgb8()); }
    let mut s = Cursor::new(vec![]);
    i.write_to(&mut s, ImageFormat::Png).ok()?;
    Some(s.into_inner())
}
/// Un `IDataObject` con esos archivos, el mismo que daría el Explorador.
struct Objeto(*mut core::ffi::c_void);
impl Objeto {
    fn de(v: &[PathBuf]) -> Option<Self> {
        use windows_sys::Win32::UI::Shell::SHCreateDataObject;
        const IDATAOBJECT: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(0x0000010e_0000_0000_c000_000000000046);
        let ids: Vec<Ficha> = v.iter().map(|p| Ficha::de(p)).collect::<Option<_>>()?;
        let ps: Vec<_> = ids.iter().map(|i| i.0 as *const _).collect();
        let mut o = std::ptr::null_mut();
        let r = unsafe { SHCreateDataObject(std::ptr::null(), ps.len() as u32, ps.as_ptr(), std::ptr::null_mut(), &IDATAOBJECT, &mut o) };
        (r >= 0 && !o.is_null()).then_some(Objeto(o))
    }
}
/// Cómo llama el Explorador a un archivo.
struct Ficha(*mut windows_sys::Win32::UI::Shell::Common::ITEMIDLIST);
impl Ficha {
    fn de(p: &std::path::Path) -> Option<Self> {
        // No entiende las barras normales.
        let ruta = ancho(&p.to_str()?.replace('/', "\\"));
        let mut id = std::ptr::null_mut();
        (unsafe { windows_sys::Win32::UI::Shell::SHParseDisplayName(ruta.as_ptr(), std::ptr::null_mut(), &mut id, 0, std::ptr::null_mut()) } >= 0 && !id.is_null()).then_some(Ficha(id))
    }
}
impl Drop for Ficha { fn drop(&mut self) { unsafe { windows_sys::Win32::UI::Shell::ILFree(self.0); } } }
/// A la papelera de reciclaje. Si algo no cabe en ella, Windows pregunta antes de borrarlo del todo.
pub fn papelera(v: &[PathBuf]) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::*;
    let mut lista: Vec<u16> = v.iter().flat_map(|p| ancho(&p.to_string_lossy().replace('/', "\\"))).collect();
    lista.push(0);
    let mut o: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
    o.wFunc = FO_DELETE;
    o.pFrom = lista.as_ptr();
    o.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOF_SILENT) as u16;
    let r = unsafe { SHFileOperationW(&mut o) };
    if r != 0 { Err(format!("Windows respondió con el error {r}")) } else if o.fAnyOperationsAborted != 0 { Err("Quedó cancelado".into()) } else { Ok(()) }
}
/// Abre el Explorador con ese archivo ya señalado.
pub fn ver_en_carpeta(p: PathBuf) {
    if let Some(f) = Ficha::de(&p) { unsafe { windows_sys::Win32::UI::Shell::SHOpenFolderAndSelectItems(f.0, 0, std::ptr::null(), 0); } }
}
impl Drop for Objeto {
    fn drop(&mut self) {
        // Los objetos COM empiezan por su tabla de funciones: `QueryInterface`, `AddRef` y `Release`.
        unsafe { let tabla = *(self.0 as *const *const unsafe extern "system" fn(*mut core::ffi::c_void) -> u32); (*tabla.add(2))(self.0); }
    }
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
/// Este proceso no podrá pedir más memoria que esa.
pub fn limitar_memoria(bytes: usize) {
    use windows_sys::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_PROCESS_MEMORY, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject};
    // El trabajo dura lo que el proceso: no se cierra.
    unsafe {
        let mut l: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        (l.BasicLimitInformation.LimitFlags, l.ProcessMemoryLimit) = (JOB_OBJECT_LIMIT_PROCESS_MEMORY, bytes);
        let j = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        SetInformationJobObject(j, JobObjectExtendedLimitInformation, (&raw const l).cast(), size_of_val(&l) as u32);
        AssignProcessToJobObject(j, windows_sys::Win32::System::Threading::GetCurrentProcess());
    }
}
/// Lo que hay en tu perfil ya es solo tuyo por los permisos de la carpeta.
pub fn privado(o: &mut std::fs::OpenOptions) -> &mut std::fs::OpenOptions { o }

/// Abre el diálogo de Windows para elegir una foto. `Ok(None)` si se canceló.
pub fn elegir_foto() -> Result<Option<PathBuf>, String> { Ok(elegir("Fotos\0*.jpg;*.jpeg;*.png;*.webp;*.bmp\0\0", 0).into_iter().next()) }
/// Diálogo para elegir un modelo de dictado.
pub fn elegir_modelo() -> Result<Option<PathBuf>, String> { Ok(elegir("Modelos de TinyASR\0*.tzf;*.tzf.gz\0\0", 0).into_iter().next()) }
/// La carpeta de documentos, aunque esté en OneDrive o se haya movido.
pub fn documentos() -> PathBuf {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath};
    let mut p: *mut u16 = std::ptr::null_mut();
    unsafe {
        let r = SHGetKnownFolderPath(&FOLDERID_Documents, 0, std::ptr::null_mut(), &mut p);
        let d = (r == 0 && !p.is_null()).then(|| { let n = (0..).take_while(|i| *p.add(*i) != 0).count(); PathBuf::from(std::ffi::OsString::from_wide(std::slice::from_raw_parts(p, n))) });
        CoTaskMemFree(p as _);
        d.unwrap_or_else(|| crate::config::home().join("Documents"))
    }
}
/// Diálogo para elegir una carpeta. `Ok(None)` si se canceló.
pub fn elegir_carpeta() -> Result<Option<PathBuf>, String> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize};
    use windows_sys::Win32::UI::Shell::{BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS, BROWSEINFOW, SHBrowseForFolderW, SHGetPathFromIDListW};
    let titulo: Vec<u16> = "Elige una carpeta\0".encode_utf16().collect();
    let mut b = [0u16; 260];
    unsafe {
        let com = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) >= 0;
        let mut i: BROWSEINFOW = std::mem::zeroed();
        (i.lpszTitle, i.ulFlags) = (titulo.as_ptr(), BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE);
        let p = SHBrowseForFolderW(&i);
        if !p.is_null() { SHGetPathFromIDListW(p, b.as_mut_ptr()); CoTaskMemFree(p.cast()); }
        if com { CoUninitialize(); }
    }
    let n = b.iter().position(|c| *c == 0).unwrap_or(0);
    Ok((n > 0).then(|| std::ffi::OsString::from_wide(&b[..n]).into()))
}
/// Diálogo para elegir uno o varios archivos. Vacío si se canceló.
pub fn elegir_archivos() -> Result<Vec<PathBuf>, String> { use windows_sys::Win32::UI::Controls::Dialogs::{OFN_ALLOWMULTISELECT, OFN_EXPLORER}; Ok(elegir("Todos\0*.*\0\0", OFN_ALLOWMULTISELECT | OFN_EXPLORER)) }
fn elegir(filtro: &str, mas: u32) -> Vec<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::UI::Controls::Dialogs::{GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OPENFILENAMEW};
    let filtro: Vec<u16> = filtro.encode_utf16().collect();
    let mut b = vec![0u16; 32 << 10];
    let mut o: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    (o.lStructSize, o.lpstrFilter, o.lpstrFile, o.nMaxFile, o.Flags) = (size_of::<OPENFILENAMEW>() as u32, filtro.as_ptr(), b.as_mut_ptr(), b.len() as u32, OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | mas);
    if unsafe { GetOpenFileNameW(&mut o) } == 0 { return vec![]; }
    // Con varios, primero va la carpeta y después cada nombre.
    let v: Vec<PathBuf> = b.split(|c| *c == 0).take_while(|p| !p.is_empty()).map(|p| std::ffi::OsString::from_wide(p).into()).collect();
    if v.len() < 2 { v } else { v[1..].iter().map(|n| v[0].join(n)).collect() }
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
/// Ni a qué archivo va lo que dice.
pub fn salida(_: i32) -> Option<PathBuf> { None }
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
    /// Los que abrió directamente.
    pub fn hijos(&self, pid: i32) -> Vec<i32> { self.0.iter().filter(|(h, p)| **p == pid && **h != pid).map(|(h, _)| *h).collect() }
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
    if let Some(b) = tabla(AF_INET as u32, TCP_TABLE_OWNER_PID_LISTENER) {
        let t = b.as_ptr() as *const MIB_TCPTABLE_OWNER_PID;
        for f in unsafe { std::slice::from_raw_parts((&raw const (*t).table).cast::<MIB_TCPROW_OWNER_PID>(), (*t).dwNumEntries as usize) } {
            v.push(Escucha { pid: f.dwOwningPid as i32, puerto: puerto(f.dwLocalPort), red: f.dwLocalAddr.to_ne_bytes()[0] != 127 });
        }
    }
    if let Some(b) = tabla(AF_INET6 as u32, TCP_TABLE_OWNER_PID_LISTENER) {
        let t = b.as_ptr() as *const MIB_TCP6TABLE_OWNER_PID;
        for f in unsafe { std::slice::from_raw_parts((&raw const (*t).table).cast::<MIB_TCP6ROW_OWNER_PID>(), (*t).dwNumEntries as usize) } {
            v.push(Escucha { pid: f.dwOwningPid as i32, puerto: puerto(f.dwLocalPort), red: !std::net::Ipv6Addr::from(f.ucLocalAddr).is_loopback() });
        }
    }
    v
}
/// El proceso que se conectó desde `cliente` a 127.0.0.1:`servidor`. Lo dice Windows, no él. La dirección cuenta tanto como
/// el puerto: desde 127.0.0.2 otro programa puede usar el mismo puerto que un agente y pasar por él.
pub fn dueno(cliente: std::net::SocketAddr, servidor: u16) -> Option<i32> {
    let std::net::SocketAddr::V4(cliente) = cliente else { return None };
    let b = tabla(AF_INET as u32, TCP_TABLE_OWNER_PID_CONNECTIONS)?;
    let t = b.as_ptr() as *const MIB_TCPTABLE_OWNER_PID;
    let puerto = |p: u32| u16::from_be(p as u16);
    let es = |d: u32, p: u32, a: std::net::SocketAddrV4| d.to_ne_bytes() == a.ip().octets() && puerto(p) == a.port();
    let servidor = std::net::SocketAddrV4::new(std::net::Ipv4Addr::LOCALHOST, servidor);
    unsafe { std::slice::from_raw_parts((&raw const (*t).table).cast::<MIB_TCPROW_OWNER_PID>(), (*t).dwNumEntries as usize) }.iter()
        .find(|f| es(f.dwLocalAddr, f.dwLocalPort, cliente) && es(f.dwRemoteAddr, f.dwRemotePort, servidor) && f.dwOwningPid > 4).map(|f| f.dwOwningPid as i32)
}
/// Una tabla de conexiones. u64 por la alineación.
fn tabla(familia: u32, clase: TCP_TABLE_CLASS) -> Option<Vec<u64>> {
    let mut n = 16 << 10;
    for _ in 0..5 {
        let mut b = vec![0u64; n as usize / 8 + 1];
        n = (b.len() * 8) as u32;
        match unsafe { GetExtendedTcpTable(b.as_mut_ptr().cast(), &mut n, 0, familia, clase, 0) } {
            0 => return Some(b),
            ERROR_INSUFFICIENT_BUFFER => n += 4096,
            _ => return None,
        }
    }
    None
}

#[cfg(test)]
mod pruebas {
    use super::*;
    /// 2×1 a 32 bits, como la deja Impr Pant: rojo y azul. `tipo` 3 lleva las máscaras de color detrás de la cabecera.
    fn captura(tipo: u32) -> Vec<u8> {
        let mut b: Vec<u8> = [40u32, 2, 1, 1 | 32 << 16, tipo, 8, 0, 0, 0, 0].iter().flat_map(|n| n.to_le_bytes()).collect();
        if tipo == 3 { b.extend([0xff0000u32, 0xff00, 0xff].iter().flat_map(|n| n.to_le_bytes())); }
        b.extend([0, 0, 255, 0, 255, 0, 0, 0]);
        b
    }
    #[test]
    fn una_captura_pasa_a_png() {
        for tipo in [0, 3] {
            let i = image::load_from_memory(&dib_a_png(&captura(tipo)).unwrap()).unwrap().to_rgba8();
            assert_eq!((i.dimensions(), i.get_pixel(0, 0).0, i.get_pixel(1, 0).0), ((2, 1), [255, 0, 0, 255], [0, 0, 255, 255]));
        }
        assert!(dib_a_png(b"no es una imagen").is_none() && dib_a_png(&captura(0)[..42]).is_none());
    }
}
