//! GPU del M11 (Adreno 506): lanza el motor de dibujo, un programa de 32 bits
//! que usa los controladores que trae el propio teléfono, y le manda cada
//! fotograma como órdenes. El programa está en `tools/galaxy-m11/gpu`.
//!
//! Si no arranca o deja de responder se cierra y vuelve a pintar la CPU.
use std::fs;
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use asteroid_vm::record::{Scene, Wire};

static PROGRAM: &[u8] = include_bytes!("../assets/gpu-motor");
/// Está hasta que el motor lleva un rato dibujando: si cuelga el teléfono, el
/// siguiente arranque se lo salta.
const TRYING: &str = "/data/android2rust/gpu-probando";
/// Tiempo sin fallos para darlo por seguro.
const TRUSTED: Duration = Duration::from_secs(20);

static READY: AtomicBool = AtomicBool::new(false);
static NEW: Mutex<Option<Motor>> = Mutex::new(None);

fn say(msg: &str) { crate::log_sync(&format!("gpu: {msg}")); }

/// ¿Hay que anotar en vez de pintar?
pub(super) fn ready() -> bool { READY.load(Ordering::Acquire) }

/// El motor recién arrancado; se lo queda quien presenta.
pub(super) fn take() -> Option<Motor> { if ready() { NEW.lock().unwrap().take() } else { None } }

/// Con `/vendor` y `/system` montados y los nodos creados.
pub(super) fn start() {
    if Path::new(TRYING).exists() {
        say("el intento anterior no terminó: esta vez pinta la CPU");
        let _ = fs::remove_file(TRYING);
        return;
    }
    if fs::write(TRYING, "1").and_then(|_| fs::File::open(TRYING)?.sync_all()).is_err() {
        return say("sin sitio para la marca de seguridad: pinta la CPU");
    }
    let path = Path::new("/tmp/gpu-motor");
    let (w, h) = (720, 1560);
    let made = fs::write(path, PROGRAM)
        .and_then(|_| fs::set_permissions(path, fs::Permissions::from_mode(0o700)))
        .and_then(|_| Motor::launch(crate::bench::android(path), w, h));
    match made {
        Ok(m) => {
            *NEW.lock().unwrap() = Some(m);
            READY.store(true, Ordering::Release);
            say("motor en marcha: desde ahora dibuja la GPU");
            std::thread::sleep(TRUSTED);
            if ready() {
                let _ = fs::remove_file(TRYING);
                say("sin fallos: se queda");
            }
        }
        Err(e) => {
            say(&format!("el motor no arranca: {e}"));
            let _ = fs::remove_file(TRYING);
        }
    }
}

pub(super) struct Motor {
    child: Child,
    input: BufWriter<ChildStdin>,
    output: ChildStdout,
    wire: Wire,
    refused: u32,
}

impl Motor {
    fn launch(mut program: std::process::Command, w: usize, h: usize) -> io::Result<Motor> {
        let mut child = program.arg(w.to_string()).arg(h.to_string())
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        if let Some(err) = child.stderr.take() { std::thread::spawn(move || tell(err)); }
        let input = child.stdin.take().ok_or(io::ErrorKind::BrokenPipe)?;
        let output = child.stdout.take().ok_or(io::ErrorKind::BrokenPipe)?;
        // Un tubo grande: las imágenes entran sin tanto ir y venir.
        unsafe { libc::fcntl(input.as_raw_fd(), libc::F_SETPIPE_SZ, 1 << 20) };
        let mut m = Motor { child, input: BufWriter::with_capacity(64 << 10, input), output, wire: Wire::default(), refused: 0 };
        m.answer(1, Duration::from_secs(20))?;
        Ok(m)
    }

    /// Dibuja y enseña. Devuelve milisegundos de GPU y hasta la pantalla.
    pub(super) fn show(&mut self, scene: &Scene) -> io::Result<(f64, f64)> {
        self.wire.frame(scene, &mut self.input)?;
        self.input.flush()?;
        let r = self.answer(2, Duration::from_secs(4))?;
        let word = |i: usize| r.get(i * 4..i * 4 + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()));
        // Con el panel apagado puede negarse: no es para rendirse a la primera.
        self.refused = if word(3) == 0 { 0 } else { self.refused + 1 };
        if self.refused == 1 { say(&format!("el panel no admite el fotograma (error {})", word(3))); }
        if self.refused > 60 { return Err(io::Error::other("el panel rechaza los fotogramas")); }
        Ok((word(1) as f64 / 1000.0, word(2).saturating_sub(word(1)) as f64 / 1000.0))
    }

    /// Lo que hay de verdad en la memoria de la GPU, en ARGB.
    pub(super) fn grab(&mut self) -> io::Result<Vec<u32>> {
        self.input.write_all(&[4, 0, 0, 0, 0, 0, 0, 0])?;
        self.input.flush()?;
        let p = self.answer(3, Duration::from_secs(4))?;
        Ok(p.chunks_exact(4).map(|p| 0xff00_0000 | (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32).collect())
    }

    fn answer(&mut self, kind: u32, limit: Duration) -> io::Result<Vec<u8>> {
        let mut head = [0u8; 8];
        self.read(&mut head, limit)?;
        let [k, n] = [0, 4].map(|i| u32::from_le_bytes(head[i..i + 4].try_into().unwrap()));
        if k != kind || n > 64 << 20 { return Err(io::Error::other(format!("respuesta inesperada ({k}, {n})"))); }
        let mut body = vec![0; n as usize];
        self.read(&mut body, limit)?;
        Ok(body)
    }

    fn read(&mut self, mut to: &mut [u8], limit: Duration) -> io::Result<()> {
        while !to.is_empty() {
            let mut p = libc::pollfd { fd: self.output.as_raw_fd(), events: libc::POLLIN, revents: 0 };
            match unsafe { libc::poll(&mut p, 1, limit.as_millis() as i32) } {
                0 => return Err(io::Error::other("no responde")),
                n if n < 0 => {
                    let e = io::Error::last_os_error();
                    if e.kind() != io::ErrorKind::Interrupted { return Err(e); }
                    continue;
                }
                _ => {}
            }
            match self.output.read(to)? {
                0 => return Err(io::Error::other("se ha cerrado")),
                n => to = &mut to[n..],
            }
        }
        Ok(())
    }

    /// Ya no sirve: desde ahora pinta la CPU.
    pub(super) fn retire(mut self, why: &io::Error) {
        READY.store(false, Ordering::Release);
        say(&format!("motor fuera ({why}): vuelve a pintar la CPU"));
        unsafe { libc::kill(-(self.child.id() as i32), libc::SIGKILL) };
        std::thread::spawn(move || crate::bench::wait(&mut self.child, Duration::from_secs(5)));
        let _ = fs::remove_file(TRYING);
    }
}

/// Lee siempre hasta el final: un tubo lleno pararía el programa.
fn tell(out: impl Read) {
    for (n, line) in BufReader::new(out).split(b'\n').map_while(Result::ok).enumerate() {
        if n < 200 { say(&String::from_utf8_lossy(&line)); }
    }
}
