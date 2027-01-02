//! Cámaras de la época de Android 4 y 5 (interfaz 1 de Android): el motor de
//! `tools/camera-hal1` usa el controlador que el fabricante dejó en su
//! sistema. Vive en una raíz aparte, con sus propios `/dev` y `/data` en
//! memoria: de lo que hay en el teléfono solo lee.
//!
//! El servicio del fabricante no se cierra nunca a la fuerza: con el sensor
//! abierto, el núcleo de HTC se reinicia.
use super::factory::{self, inside, spare, ROOT};
use asteroid_vm::gui::GuiImage;
use asteroid_vm::mini_camera::{self, News, Order};
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

static PROGRAM: &[u8] = include_bytes!("../../assets/camara-hal1");

/// Dónde está cada cosa en el sistema del fabricante.
pub(super) struct Driver {
    /// Su partición `system`.
    pub system: &'static str,
    pub camera: &'static str,
    pub gralloc: &'static str,
    /// El servicio que lleva el sensor, si lo hay.
    pub daemon: Option<&'static str>,
}

// Lo que contesta el motor (`R_*` en `motor.c`).
const LIST: u32 = 1;
const FRAME: u32 = 2;
const FOCUS: u32 = 3;
const PHOTO: u32 = 4;
const FAIL: u32 = 5;

fn say(msg: &str) { crate::log_sync(&format!("cámara: {msg}")); }

pub(super) fn start(driver: &'static Driver) {
    std::thread::spawn(move || {
        // Después del arranque: no compite con el escritorio.
        std::thread::sleep(Duration::from_secs(6));
        let trial = match crate::trial::begin("camara", 2) {
            Ok(Some(t)) => t,
            Ok(None) => return say("los últimos intentos no terminaron: esta vez, sin cámara"),
            Err(e) => return say(&format!("sin sitio para la marca de seguridad ({e})")),
        };
        let mut trial = Some(trial);
        // Si el motor se cae, otro: el servicio sigue en marcha.
        let mut quick = 0;
        let mut ready = prepare(driver);
        while ready.is_ok() && quick < 3 {
            let began = Instant::now();
            ready = launch(driver).and_then(|mut child| serve(&mut child, || if let Some(t) = trial.take() { t.passed(); }));
            mini_camera::gone();
            if let Err(e) = std::mem::replace(&mut ready, Ok(())) { say(&format!("motor fuera: {e}")); }
            quick = if began.elapsed() < Duration::from_secs(10) { quick + 1 } else { 0 };
            std::thread::sleep(Duration::from_secs(1));
        }
        if let Err(e) = ready { say(&format!("sin cámara: {e}")); }
        if let Some(t) = trial { t.passed(); }
    });
}

/// Lo que diga un programa, al registro (solo el principio).
fn hear(from: impl Read + Send + 'static, who: &'static str) {
    std::thread::spawn(move || {
        for (n, line) in BufReader::new(from).split(b'\n').map_while(Result::ok).enumerate() {
            let line = String::from_utf8_lossy(&line);
            if n < 3000 && !line.starts_with("WARNING: linker") { crate::log(&format!("cámara {who}: {line}")); }
        }
    });
}

fn prepare(driver: &Driver) -> io::Result<()> {
    let at = |p: &str| format!("{ROOT}/{p}");
    factory::root(driver.system)?;
    if !Path::new(&at(driver.camera.trim_start_matches('/'))).exists() { return Err(io::Error::other("el sistema del fabricante no está: sin su controlador no hay cámara")); }
    let _ = fs::copy(format!("{}/chivato.so", crate::STATE_DIR), at("tmp/chivato.so"));
    // En el banco, uno recién compilado sin rehacer todo el sistema.
    fs::write(at("motor"), fs::read(format!("{}/camara-motor", crate::STATE_DIR)).as_deref().unwrap_or(PROGRAM))?;
    fs::set_permissions(at("motor"), fs::Permissions::from_mode(0o700))?;
    if let Some(program) = driver.daemon {
        let mut daemon = inside(program).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn()?;
        spare(&daemon, 500);
        if let Some(e) = daemon.stderr.take() { hear(e, "servicio"); }
        std::thread::sleep(Duration::from_secs(2));
    }
    Ok(())
}

fn launch(driver: &Driver) -> io::Result<Child> {
    let motor = inside("/motor").args([driver.camera, driver.gralloc]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    spare(&motor, 1000);
    Ok(motor)
}

fn message(from: &mut impl Read) -> io::Result<(u32, Vec<u8>)> {
    let mut head = [0u8; 8];
    from.read_exact(&mut head)?;
    let [kind, n] = [0, 4].map(|i| u32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]));
    if n > 64 << 20 { return Err(io::Error::other("respuesta demasiado grande")); }
    let mut data = vec![0; n as usize];
    from.read_exact(&mut data)?;
    Ok((kind, data))
}

fn serve(child: &mut Child, mut ready: impl FnMut()) -> io::Result<()> {
    let (Some(input), Some(mut output), Some(err)) = (child.stdin.take(), child.stdout.take(), child.stderr.take()) else { return Err(io::ErrorKind::BrokenPipe.into()) };
    // SAFETY: descriptor abierto; solo agranda el tubo.
    unsafe { libc::fcntl(std::os::fd::AsRawFd::as_raw_fd(&output), libc::F_SETPIPE_SZ, 1 << 20) };
    hear(err, "motor");
    let mut input = Some(input);
    let mut seen = 0u32;
    loop {
        let (kind, data) = message(&mut output)?;
        match kind {
            LIST => {
                let known: Vec<String> = String::from_utf8_lossy(&data).lines().map(str::to_string).collect();
                for (n, k) in known.iter().enumerate() { say(&format!("lista: {n}: {k}")); }
                ready();
                let Some(mut to) = input.take() else { continue };
                let orders = mini_camera::offer(known.iter().map(|k| asked(k, k)).collect());
                std::thread::spawn(move || {
                    let (mut stop, mut lens) = (Stop::default(), 0);
                    loop {
                        let next = if stop.held { orders.recv_timeout(STOP_WAIT) } else { orders.recv().map_err(|_| RecvTimeoutError::Disconnected) };
                        let lines = match next {
                            Ok(o) => {
                                if let Order::Open(n) | Order::Lens(n) = o { lens = n; }
                                stop.lines(o, |p| known.get(lens).map_or_else(|| p.to_string(), |k| asked(p, k)))
                            }
                            Err(RecvTimeoutError::Timeout) => stop.late(),
                            Err(RecvTimeoutError::Disconnected) => break,
                        };
                        if lines.iter().any(|l| to.write_all(format!("{l}\n").as_bytes()).is_err()) { break; }
                    }
                });
                if Path::new(crate::STATE_DIR).join("prueba-camara").exists() { rehearse(); }
            }
            FRAME if data.len() > 8 => {
                let n = |i: usize| u32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as usize;
                let (w, h) = (n(0), n(4));
                if data.len() < 8 + w * h * 3 / 2 { continue; }
                seen += 1;
                let img = GuiImage { width: w, height: h, pixels: argb(&data[8..], w, h), nine_patch: false, shape: None };
                if seen == 1 || seen == 60 { say(&format!("imagen {seen} de {w}x{h}")); keep(&img, seen); }
                mini_camera::tell(News::Frame(img));
            }
            FOCUS => mini_camera::tell(News::Focused(data.first() == Some(&1))),
            PHOTO => { say(&format!("foto de {} bytes", data.len())); mini_camera::tell(News::Photo(data)); }
            FAIL => {
                let why = String::from_utf8_lossy(&data);
                say(&format!("falla: {why}"));
                // Que la app no se quede esperando una foto que no va a llegar.
                if why == "sin foto" { mini_camera::tell(News::Failed); }
            }
            _ => {}
        }
    }
}

/// Lo que se espera por si tras parar la imagen viene una foto.
const STOP_WAIT: Duration = Duration::from_millis(700);

/// Samsung para la imagen justo antes de disparar, y estos controladores solo
/// hacen fotos con ella en marcha: el alto espera un momento, y si lo que
/// viene es una foto, no se da.
#[derive(Default)]
struct Stop { held: bool }
impl Stop {
    fn lines(&mut self, o: Order, sizes: impl Fn(&str) -> String) -> Vec<String> {
        let held = self.held;
        let line = match o {
            Order::Stop => { self.held = true; return vec![]; }
            // Los ajustes de la foto llegan entre el alto y el disparo.
            Order::Params(p) => return vec![format!("ajustes {}", sizes(&p))],
            Order::Photo => { self.held = false; return vec!["foto".into()]; }
            Order::Open(n) => format!("abre {n}"), Order::Lens(n) => format!("lente {n}"),
            Order::Start => "vista".into(), Order::Focus => "enfoca".into(), Order::Close => "cierra".into(),
        };
        self.held = false;
        if held { vec!["para".into(), line] } else { vec![line] }
    }
    fn late(&mut self) -> Vec<String> { self.held = false; vec!["para".into()] }
}

/// Pruebas en el banco: deja ver lo que dio el sensor.
fn keep(img: &GuiImage, n: u32) {
    let dir = Path::new(crate::STATE_DIR);
    if !dir.join("prueba-camara.hecha").exists() { return; }
    let mut out = format!("P6 {} {} 255\n", img.width, img.height).into_bytes();
    out.extend(img.pixels.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]));
    let _ = fs::write(dir.join(format!("prueba-{n}.ppm")), out).and_then(|()| File::open(dir)?.sync_all());
}

/// `prueba-camara`: una orden por línea, o los segundos que hay que esperar.
fn rehearse() {
    let file = Path::new(crate::STATE_DIR).join("prueba-camara");
    let text = fs::read_to_string(&file).unwrap_or_default();
    // Una sola vez: si algo se cuelga, el siguiente arranque va limpio.
    let _ = fs::write(file.with_file_name("prueba-camara.hecha"), "").and_then(|()| fs::remove_file(&file)).and_then(|()| File::open(crate::STATE_DIR)?.sync_all());
    std::thread::spawn(move || for l in text.lines() {
        say(&format!("> {l}"));
        mini_camera::ask(match l { "abre" => Order::Open(0), "abre 1" => Order::Open(1), "lente 0" => Order::Lens(0), "lente 1" => Order::Lens(1), "vista" => Order::Start, "para" => Order::Stop, "enfoca" => Order::Focus, "foto" => Order::Photo, "cierra" => Order::Close,
            p if p.contains('=') => Order::Params(p.into()),
            n => { std::thread::sleep(Duration::from_secs(n.trim().parse().unwrap_or(1))); continue; } });
    });
}

type Size = (u32, u32);
fn size(t: &str) -> Option<Size> { let (w, h) = t.trim().split_once('x')?; Some((w.parse().ok()?, h.parse().ok()?)) }

/// El tamaño del sensor que mejor hace de `want`: la misma forma y el más
/// parecido; si no hay ninguno así, el más parecido de todos.
fn nearest(want: Size, all: &[Size]) -> Option<Size> {
    let shape = |s: &Size| s.0 as f32 / s.1.max(1) as f32;
    let far = |s: &Size| (i64::from(s.0) * i64::from(s.1) - i64::from(want.0) * i64::from(want.1)).abs();
    let same: Vec<Size> = all.iter().copied().filter(|s| (shape(s) - shape(&want)).abs() < 0.03).collect();
    (if same.is_empty() { all } else { &same[..] }).iter().copied().min_by_key(far)
}

/// Lo que pide la app con medidas que este sensor sí tiene.
fn asked(params: &str, known: &str) -> String {
    let all = |key: &str| mini_camera::param(known, key).map(|v| v.split(',').filter_map(size).collect::<Vec<_>>()).unwrap_or_default();
    params.split(';').map(|p| match p.split_once('=') {
        // La vista del Mini es de 320x240: aquí hay pantalla para más.
        Some(("preview-size", v)) => match nearest(size(v).map_or((640, 480), |s| (s.0.max(640), s.1.max(480))), &all("preview-size-values")) { Some((w, h)) => format!("preview-size={w}x{h}"), None => p.into() },
        Some(("picture-size", v)) => match size(v).and_then(|s| nearest(s, &all("picture-size-values"))) { Some((w, h)) => format!("picture-size={w}x{h}"), None => p.into() },
        _ => p.to_string(),
    }).collect::<Vec<_>>().join(";")
}

/// NV21 a los colores de la pantalla.
fn argb(d: &[u8], w: usize, h: usize) -> Vec<u32> {
    let (ys, vu) = d.split_at(w * h);
    let mut out = vec![0xff00_0000u32; w * h];
    asteroid_vm::pool::in_bands(&mut out, w, |first, rows| {
        for (n, row) in rows.chunks_mut(w).enumerate() {
            let y = first + n;
            let (ly, lc) = (&ys[y * w..][..w], &vu[(y / 2) * w..][..w]);
            for ((px, l), c) in row.chunks_mut(2).zip(ly.chunks(2)).zip(lc.chunks(2)) {
                let (v, u) = (i32::from(c[0]) - 128, i32::from(c[c.len() - 1]) - 128);
                let (r, g, b) = (359 * v, -88 * u - 183 * v, 454 * u);
                for (p, l) in px.iter_mut().zip(l) {
                    let l = i32::from(*l) << 8;
                    let c = |x: i32| ((l + x) >> 8).clamp(0, 255) as u32;
                    *p = 0xff00_0000 | c(r) << 16 | c(g) << 8 | c(b);
                }
            }
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pide_medidas_que_el_sensor_tiene() {
        let known = "preview-size-values=1920x1080,1280x720,640x480;picture-size-values=2688x1520,2048x1536,640x480";
        assert_eq!(asked("zoom=0;preview-size=320x240;picture-size=1600x1200", known), "zoom=0;preview-size=640x480;picture-size=2048x1536");
        assert_eq!(nearest((800, 480), &[(1280, 720), (640, 480)]), Some((640, 480)));
    }

    #[test]
    fn la_foto_no_deja_parar_la_imagen() {
        let mut s = Stop::default();
        let same = |p: &str| p.to_string();
        assert!(s.lines(Order::Stop, same).is_empty());
        assert_eq!(s.lines(Order::Params("a=1".into()), same), ["ajustes a=1"]);
        assert_eq!(s.lines(Order::Photo, same), ["foto"]);
        assert_eq!(s.lines(Order::Start, same), ["vista"]);
        s.lines(Order::Stop, same);
        assert_eq!(s.lines(Order::Close, same), ["para", "cierra"]);
        s.lines(Order::Stop, same);
        assert_eq!(s.late(), ["para"]);
        s.lines(Order::Stop, same);
        assert_eq!(s.lines(Order::Lens(1), same), ["para", "lente 1"]);
        assert!(!s.held);
    }

    #[test]
    fn nv21_gris_y_rojo() {
        let gray = argb(&[128, 128, 128, 128, 128, 128], 2, 2);
        assert!(gray.iter().all(|p| *p == 0xff80_8080));
        let red = argb(&[76, 76, 76, 76, 255, 85], 2, 2)[0];
        assert!(red >> 16 & 255 > 245 && red & 255 < 8, "{red:x}");
    }
}
