//! El micrófono: mono, 16 bits y 16 kHz, en trozos de una décima de segundo.
use std::time::Duration;

pub const HZ: u32 = 16_000;
/// Muestras de cada trozo.
pub const TROZO: usize = HZ as usize / 10;
/// El que tenga puesto el sistema. Es el valor de fábrica de `dictado_microfono`.
pub const DEL_SISTEMA: &str = "El del sistema";
/// Cada cuánto se mira si llegó algo, y cuánto se espera como mucho.
const PASO: Duration = Duration::from_millis(20);
const PASOS: u32 = 10;

pub trait Fuente {
    /// Espera un momento a que haya audio. Vacío: todavía nada.
    fn leer(&mut self) -> Result<Vec<i16>, String>;
    /// Apaga el micrófono y entrega lo último que oyó.
    fn cerrar(self: Box<Self>) -> Vec<i16>;
}
fn muestras(b: &[u8]) -> impl Iterator<Item = i16> + '_ { b.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])) }

pub fn abrir(nombre: &str) -> Result<Box<dyn Fuente>, String> {
    // En las pruebas, un audio hace de micrófono.
    #[cfg(feature = "pruebas")]
    if let Some(p) = std::env::var_os("TLU_VOZ") { return Ok(Box::new(Grabado { v: muestras(&std::fs::read(p).map_err(|e| e.to_string())?[44..]).collect(), i: 0, desde: std::time::Instant::now() })); }
    Ok(Box::new(Micro::abrir(nombre)?))
}
/// Suena a su ritmo, como si alguien hablara, aunque el motor vaya más lento.
#[cfg(feature = "pruebas")]
struct Grabado { v: Vec<i16>, i: usize, desde: std::time::Instant }
#[cfg(feature = "pruebas")]
impl Grabado {
    fn hasta_ahora(&mut self, tope: usize) -> Vec<i16> {
        let ya = (self.desde.elapsed().as_millis() as usize * HZ as usize / 1000).min(self.v.len());
        let a = self.i;
        self.i = ya.min(a + tope).max(a);
        self.v[a..self.i].to_vec()
    }
}
#[cfg(feature = "pruebas")]
impl Fuente for Grabado {
    fn leer(&mut self) -> Result<Vec<i16>, String> { std::thread::sleep(PASO); Ok(self.hasta_ahora(TROZO)) }
    fn cerrar(mut self: Box<Self>) -> Vec<i16> { self.hasta_ahora(usize::MAX / 2) }
}

#[cfg(windows)]
pub use windows::lista;
#[cfg(windows)]
use windows::Micro;
#[cfg(windows)]
mod windows {
    use super::*;
    use windows_sys::Win32::Media::Audio::*;
    /// Seis segundos de margen: mientras se abre el modelo, nada se pierde.
    const HUECOS: usize = 64;
    const CABE: u32 = size_of::<WAVEHDR>() as u32;

    fn nombre(i: u32) -> Option<String> {
        let mut c = WAVEINCAPSW::default();
        if unsafe { waveInGetDevCapsW(i as usize, &mut c, size_of::<WAVEINCAPSW>() as u32) } != 0 { return None; }
        let n = c.szPname;
        Some(String::from_utf16_lossy(&n[..n.iter().position(|c| *c == 0).unwrap_or(n.len())]))
    }
    /// Los que hay conectados. Windows corta los nombres a 31 letras.
    pub fn lista() -> Vec<String> { (0..unsafe { waveInGetNumDevs() }).filter_map(nombre).collect() }

    /// `cabezas` apunta a `datos`: ninguno de los dos se mueve hasta cerrar.
    pub struct Micro { h: HWAVEIN, cabezas: Box<[WAVEHDR]>, _datos: Vec<Box<[u8]>>, sigue: usize }
    impl Micro {
        pub fn abrir(quien: &str) -> Result<Self, String> {
            let cuantos = unsafe { waveInGetNumDevs() };
            if cuantos == 0 { return Err("No hay ningún micrófono conectado".into()); }
            let cual = if quien == DEL_SISTEMA { WAVE_MAPPER } else { (0..cuantos).find(|i| nombre(*i).as_deref() == Some(quien)).ok_or_else(|| format!("No encuentro «{quien}». Elige otro en Ajustes"))? };
            let f = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 1, nSamplesPerSec: HZ, nAvgBytesPerSec: HZ * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
            let mut h: HWAVEIN = std::ptr::null_mut();
            let e = unsafe { waveInOpen(&mut h, cual, &f, 0, 0, CALLBACK_NULL) };
            if e != 0 { return Err(format!("No se pudo usar el micrófono. Revisa su permiso en la privacidad de Windows (error {e})")); }
            let mut datos: Vec<Box<[u8]>> = (0..HUECOS).map(|_| vec![0u8; TROZO * 2].into_boxed_slice()).collect();
            let cabezas = datos.iter_mut().map(|d| WAVEHDR { lpData: d.as_mut_ptr(), dwBufferLength: d.len() as u32, ..Default::default() }).collect();
            // Desde aquí, si algo falla, `Drop` lo cierra todo.
            let mut m = Micro { h, cabezas, _datos: datos, sigue: 0 };
            let bien = m.cabezas.iter_mut().all(|c| unsafe { waveInPrepareHeader(h, c, CABE) == 0 && waveInAddBuffer(h, c, CABE) == 0 }) && unsafe { waveInStart(h) } == 0;
            bien.then_some(m).ok_or_else(|| "El micrófono no arrancó".into())
        }
        /// Lo que ya se llenó, en orden. `otra`: el hueco vuelve a la cola.
        fn listo(&mut self, otra: bool) -> Result<Option<Vec<i16>>, String> {
            let c = &mut self.cabezas[self.sigue];
            // Lo escribe el sistema desde otro hilo. Se lee entera: sus campos no están alineados.
            if unsafe { std::ptr::read_volatile(c) }.dwFlags & WHDR_DONE == 0 { return Ok(None); }
            std::sync::atomic::fence(std::sync::atomic::Ordering::Acquire);
            let n = c.dwBytesRecorded.min(c.dwBufferLength) as usize;
            let v = muestras(unsafe { std::slice::from_raw_parts(c.lpData, n) }).collect();
            c.dwBytesRecorded = 0;
            if otra && unsafe { waveInAddBuffer(self.h, c, CABE) } != 0 { return Err("Se desconectó el micrófono".into()); }
            if !otra { c.dwFlags &= !WHDR_DONE; }
            self.sigue = (self.sigue + 1) % HUECOS;
            Ok(Some(v))
        }
    }
    impl Fuente for Micro {
        fn leer(&mut self) -> Result<Vec<i16>, String> {
            for _ in 0..PASOS { if let Some(v) = self.listo(true)? { return Ok(v); } std::thread::sleep(PASO); }
            Ok(vec![])
        }
        fn cerrar(mut self: Box<Self>) -> Vec<i16> {
            unsafe { waveInReset(self.h); }
            let mut v = vec![];
            for _ in 0..HUECOS { match self.listo(false) { Ok(Some(t)) => v.extend(t), _ => break } }
            v
        }
    }
    impl Drop for Micro {
        fn drop(&mut self) {
            unsafe {
                waveInReset(self.h);
                for c in &mut self.cabezas { waveInUnprepareHeader(self.h, c, CABE); }
                waveInClose(self.h);
            }
        }
    }
}

#[cfg(unix)]
pub use linux::lista;
#[cfg(unix)]
use linux::Micro;
#[cfg(unix)]
mod linux {
    use super::*;
    use std::io::Read;
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command, Stdio};
    use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};

    /// Los que hay conectados. Pregunta al sistema de sonido, que puede tardar.
    pub fn lista() -> Vec<String> { fuentes().into_iter().map(|f| f.0).collect() }
    /// Cómo se ve cada micrófono y cómo lo llama el sistema.
    fn fuentes() -> Vec<(String, String)> {
        let o = Command::new("pactl").args(["--format=json", "list", "sources"]).stdin(Stdio::null()).stderr(Stdio::null()).output();
        o.map_or(vec![], |o| leer(&o.stdout))
    }
    pub(super) fn leer(b: &[u8]) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = vec![];
        for f in serde_json::from_slice::<Vec<serde_json::Value>>(b).unwrap_or_default() {
            let (p, txt) = (&f["properties"], |x: &serde_json::Value| x.as_str().unwrap_or_default().chars().filter(|c| !c.is_control() && *c != '"').collect::<String>());
            // Lo que suena por los altavoces también figura como fuente.
            if p["device.class"] == "monitor" || f["monitor_source"].as_str().is_some_and(|m| !m.is_empty()) { continue; }
            let (id, largo, corto) = (txt(&f["name"]), txt(&f["description"]), txt(&p["device.profile.description"]));
            // Los de la placa traen delante el nombre entero del chip, y lo que los distingue queda al final.
            let n = if largo.chars().count() > 48 && !corto.is_empty() && v.iter().all(|x| x.0 != corto) { corto } else { largo };
            if !id.is_empty() && !n.is_empty() { v.push((n, id)); }
        }
        v
    }

    /// Graba el programa que traiga el escritorio: PipeWire y PulseAudio entienden `parec`; si no está, ALSA.
    pub struct Micro { h: Child, r: Receiver<Vec<i16>> }
    impl Micro {
        pub fn abrir(quien: &str) -> Result<Self, String> {
            let mut parec = Command::new("parec");
            parec.args(["--raw", "--rate=16000", "--channels=1", "--format=s16le", "--latency-msec=100"]);
            let mut ordenes = vec![parec];
            if quien == DEL_SISTEMA {
                let mut a = Command::new("arecord");
                a.args(["-q", "-t", "raw", "-f", "S16_LE", "-r", "16000", "-c", "1"]);
                ordenes.push(a);
            } else {
                let id = fuentes().into_iter().find(|f| f.0 == quien).ok_or_else(|| format!("No encuentro «{quien}». Elige otro en Ajustes"))?.1;
                ordenes[0].arg(format!("--device={id}"));
            }
            let mut h = ordenes.iter_mut().find_map(|c| {
                // Que no siga grabando si este proceso se cae.
                unsafe { c.pre_exec(|| { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL); Ok(()) }); }
                c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()
            }).ok_or("Para dictar hace falta «parec» (pulseaudio-utils) o «arecord» (alsa-utils)")?;
            let mut sale = h.stdout.take().ok_or("El micrófono no arrancó")?;
            let (tx, r) = channel();
            std::thread::spawn(move || loop {
                let mut b = vec![];
                // Al apagarlo, el último trozo llega a medias.
                if !(&mut sale).take(TROZO as u64 * 2).read_to_end(&mut b).is_ok_and(|n| n > 0) || tx.send(muestras(&b).collect()).is_err() { return; }
            });
            Ok(Micro { h, r })
        }
    }
    impl Fuente for Micro {
        fn leer(&mut self) -> Result<Vec<i16>, String> {
            match self.r.recv_timeout(PASO * PASOS) { Ok(v) => Ok(v), Err(RecvTimeoutError::Timeout) => Ok(vec![]), Err(_) => Err("El micrófono dejó de grabar".into()) }
        }
        fn cerrar(mut self: Box<Self>) -> Vec<i16> { let _ = self.h.kill(); self.r.iter().flatten().collect() }
    }
    impl Drop for Micro { fn drop(&mut self) { let _ = self.h.kill(); let _ = self.h.wait(); } }
}

#[cfg(all(test, unix))]
mod pruebas {
    #[test]
    fn los_microfonos_se_reconocen() {
        let chip = "500 Series Chipset Family On-Package High Definition Audio (HD Audio)";
        let v = serde_json::json!([
            { "name": "salida.monitor", "description": "Monitor of Altavoces", "monitor_source": "salida", "properties": { "device.class": "monitor" } },
            { "name": "a", "description": format!("{chip} Digital Microphone"), "monitor_source": "", "properties": { "device.class": "sound", "device.profile.description": "Digital Microphone" } },
            { "name": "b", "description": "Blue Yeti Analog Stereo", "monitor_source": "", "properties": { "device.profile.description": "Analog Stereo" } },
        ]);
        let v = super::linux::leer(v.to_string().as_bytes());
        assert_eq!(v, [("Digital Microphone".into(), "a".into()), ("Blue Yeti Analog Stereo".to_string(), "b".to_string())]);
        assert!(super::linux::leer(b"pactl viejo").is_empty());
    }
}
