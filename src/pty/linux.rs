use super::{ENTORNO, Pedido};
use crate::terminal::Medida;
use parking_lot::Mutex;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Instant;

pub struct Pty { maestro: Arc<OwnedFd>, despertar: OwnedFd, pub pid: i32, reserva: Option<OwnedFd> }
pub struct Lazo { maestro: Arc<OwnedFd>, lee: OwnedFd, hijo: Child }

fn tuberia() -> std::io::Result<(OwnedFd, OwnedFd)> {
    let mut f = [0; 2];
    if unsafe { libc::pipe2(f.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } != 0 { return Err(std::io::Error::last_os_error()); }
    unsafe { Ok((OwnedFd::from_raw_fd(f[0]), OwnedFd::from_raw_fd(f[1]))) }
}
fn medidas(m: Medida, celda: (i32, i32)) -> libc::winsize {
    libc::winsize { ws_row: m.filas as u16, ws_col: m.cols as u16, ws_xpixel: (m.cols as i32 * celda.0) as u16, ws_ypixel: (m.filas as i32 * celda.1) as u16 }
}

pub fn abrir(a: &Pedido) -> std::io::Result<(Pty, Lazo)> {
    let ws = medidas(a.medida, (0, 0));
    let (mut m, mut s) = (0, 0);
    if unsafe { libc::openpty(&mut m, &mut s, std::ptr::null_mut(), std::ptr::null_mut(), &ws as *const _ as *mut _) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    let (maestro, esclavo) = unsafe { (OwnedFd::from_raw_fd(m), OwnedFd::from_raw_fd(s)) };
    unsafe {
        libc::fcntl(m, libc::F_SETFD, libc::FD_CLOEXEC);
        libc::fcntl(s, libc::F_SETFD, libc::FD_CLOEXEC);
        libc::fcntl(m, libc::F_SETFL, libc::O_NONBLOCK);
        // Con IUTF8, borrar una tilde borra la letra entera.
        let mut t = std::mem::zeroed::<libc::termios>();
        if libc::tcgetattr(m, &mut t) == 0 { t.c_iflag |= libc::IUTF8; libc::tcsetattr(m, libc::TCSANOW, &t); }
    }
    let mut cmd = match a.programa {
        Some(p) => { let mut c = Command::new(&p[0]); c.args(&p[1..]); c }
        None => { let mut c = Command::new("/bin/bash"); c.arg("--rcfile").arg(crate::config::dir_datos().join("integracion.bash")).arg("-i"); c }
    };
    for (k, _) in std::env::vars_os() { if super::sobra(&k.to_string_lossy()) { cmd.env_remove(&k); } }
    cmd.envs(ENTORNO).env("TLU_CLAVE", a.clave).current_dir(a.cwd).env("PWD", a.cwd);
    if let Some(m) = crate::mods::carpetas() { cmd.env(crate::mods::VARIABLE, m).env(crate::mods::COLORES, crate::mods::paleta()); }
    if let Some(r) = crate::pedidos::ruta() { cmd.env(crate::pedidos::VARIABLE, r); }
    cmd.stdin(Stdio::from(esclavo.try_clone()?)).stdout(Stdio::from(esclavo.try_clone()?)).stderr(Stdio::from(esclavo));
    let mut reserva = None;
    let mut lado_hijo = None;
    if a.reserva {
        let (r, w) = tuberia()?;
        unsafe { libc::fcntl(r.as_raw_fd(), libc::F_SETFL, 0) };
        cmd.env("TLU_RESERVA", "1");
        reserva = Some(w);
        lado_hijo = Some(r);
    }
    let fd3 = lado_hijo.as_ref().map(|r| r.as_raw_fd());
    unsafe {
        cmd.pre_exec(move || {
            libc::setsid();
            libc::ioctl(0, libc::TIOCSCTTY as _, 0);
            for s in [libc::SIGCHLD, libc::SIGHUP, libc::SIGINT, libc::SIGQUIT, libc::SIGTERM, libc::SIGPIPE, libc::SIGALRM] { libc::signal(s, libc::SIG_DFL); }
            if let Some(f) = fd3 {
                if f == 3 { libc::fcntl(3, libc::F_SETFD, 0); } else { libc::dup2(f, 3); }
            }
            Ok(())
        });
    }
    let hijo = cmd.spawn()?;
    drop(cmd);
    drop(lado_hijo);
    let pid = hijo.id() as i32;
    let (lee, despertar) = tuberia()?;
    let maestro = Arc::new(maestro);
    Ok((Pty { maestro: maestro.clone(), despertar, pid, reserva }, Lazo { maestro, lee, hijo }))
}

impl Pty {
    /// Hay algo nuevo que escribirle a la shell.
    pub fn despertar(&self) { unsafe { libc::write(self.despertar.as_raw_fd(), [1u8].as_ptr() as _, 1) }; }
    pub fn redimensionar(&self, m: Medida, celda: (i32, i32)) {
        unsafe { libc::ioctl(self.maestro.as_raw_fd(), libc::TIOCSWINSZ as _, &medidas(m, celda)) };
    }
    /// Proceso que está al frente ahora mismo (la shell, vim, claude…).
    pub fn al_frente(&self) -> i32 { unsafe { libc::tcgetpgrp(self.maestro.as_raw_fd()) } }
    /// Manda a la shell de reserva a su carpeta. `false` si ya no estaba esperando.
    pub fn activar(&mut self, cwd: &Path) -> bool {
        let Some(fd) = self.reserva.take() else { return false };
        let mut b = cwd.as_os_str().as_encoded_bytes().to_vec();
        b.push(b'\n');
        unsafe { libc::write(fd.as_raw_fd(), b.as_ptr() as _, b.len()) };
        true
    }
}
impl Drop for Pty {
    fn drop(&mut self) {
        // SIGHUP a la sesión, como hace cualquier terminal al cerrarse.
        let g = self.al_frente();
        unsafe {
            if g > 1 && g != self.pid { libc::kill(-g, libc::SIGHUP); }
            libc::kill(-self.pid, libc::SIGHUP);
        }
    }
}

impl Lazo {
    /// Lee hasta que la shell termine. `f` recibe lo que llega, o `None` si venció el plazo que devolvió antes.
    pub fn correr(mut self, salida: &Mutex<Vec<u8>>, mut f: impl FnMut(Option<&[u8]>) -> Option<Instant>) {
        self.leer(salida, &mut f);
        let _ = self.hijo.wait();
    }
    fn leer(&self, salida: &Mutex<Vec<u8>>, f: &mut impl FnMut(Option<&[u8]>) -> Option<Instant>) {
        let (maestro, lee) = (self.maestro.as_raw_fd(), self.lee.as_raw_fd());
        let mut buf = vec![0u8; 64 << 10];
        let mut plazo: Option<Instant> = None;
        loop {
            let quiere = if salida.lock().is_empty() { 0 } else { libc::POLLOUT };
            let mut p = [
                libc::pollfd { fd: maestro, events: libc::POLLIN | quiere, revents: 0 },
                libc::pollfd { fd: lee, events: libc::POLLIN, revents: 0 },
            ];
            let espera = plazo.map(|t| t.saturating_duration_since(Instant::now()).as_millis() as i32 + 1).unwrap_or(-1);
            let n = unsafe { libc::poll(p.as_mut_ptr(), 2, espera) };
            if n < 0 { continue; }
            if n == 0 && espera >= 0 { plazo = f(None); }
            if p[1].revents != 0 {
                let mut x = [0u8; 256];
                unsafe { while libc::read(lee, x.as_mut_ptr() as _, 256) == 256 {} }
            }
            if p[0].revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0 {
                let n = unsafe { libc::read(maestro, buf.as_mut_ptr() as _, buf.len()) };
                if n <= 0 {
                    let e = std::io::Error::last_os_error().raw_os_error();
                    if n < 0 && matches!(e, Some(libc::EAGAIN) | Some(libc::EINTR)) { continue; }
                    return;
                }
                plazo = f(Some(&buf[..n as usize]));
            }
            let mut s = salida.lock();
            if !s.is_empty() {
                let n = unsafe { libc::write(maestro, s.as_ptr() as _, s.len()) };
                if n > 0 { s.drain(..n as usize); }
            }
        }
    }
}
