//! La versión Galaxy Mini en un teléfono: TouchWiz y las apps del Mini, con
//! sus imágenes en `/android2rust/mini`. Lo de la otra versión (apps y datos)
//! no se toca: volver a ella es cambiar el programa.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

pub(super) const DIR: &str = "/android2rust/mini";
/// Cada píxel del Mini son 2×2 del panel: 540×960 en 1080×1920.
pub(super) const SCALE: usize = if cfg!(feature = "mini") { 2 } else { 1 };

/// Lo que mide de pie la pantalla del Mini.
pub(super) const WIDTH: usize = 540;
pub(super) const HEIGHT: usize = 960;

/// Lo de `r` ampliado al doble, de `small` (de `w` de ancho) a `big`.
pub(super) fn double(small: &[u32], w: usize, r: super::Rect, big: &mut [u32]) -> super::Rect {
    let (x0, y0, x1, y1) = r;
    let wide = w * 2;
    if x0 < x1 && y0 < y1 {
        asteroid_vm::pool::in_bands(&mut big[y0 * 2 * wide..y1 * 2 * wide], wide, |first, rows| {
            for (n, row) in rows.chunks_mut(wide).enumerate() {
                let from = &small[(y0 + (first + n) / 2) * w..][x0..x1];
                for (o, p) in row[x0 * 2..x1 * 2].chunks_exact_mut(2).zip(from) { o.fill(*p); }
            }
        });
    }
    (x0 * 2, y0 * 2, x1 * 2, y1 * 2)
}

// ---- Animación de arranque ----

/// `arranque.arb`: la animación del Galaxy Mini al tamaño del panel, un JPEG
/// por fotograma (ver `tools/galaxy-m11/animacion-mini.sh`).
struct Animation { bytes: Vec<u8>, w: usize, h: usize, fps: usize, intro: usize, total: usize }

impl Animation {
    fn parse(bytes: Vec<u8>) -> Option<Animation> {
        if bytes.get(..4)? != b"ARB2" { return None; }
        let n = |i: usize| Some(usize::from(u16::from_le_bytes([*bytes.get(4 + 2 * i)?, *bytes.get(5 + 2 * i)?])));
        let (w, h, fps, intro, total) = (n(0)?, n(1)?, n(2)?, n(3)?, n(4)?);
        let a = Animation { w, h, fps, intro, total, bytes };
        let whole = (0..total).all(|i| a.picture(i).is_some());
        (whole && fps > 0 && w > 0 && h > 0 && intro < total).then_some(a)
    }

    fn picture(&self, i: usize) -> Option<&[u8]> {
        let at = |i: usize| Some(u32::from_le_bytes(self.bytes.get(14 + 4 * i..18 + 4 * i)?.try_into().ok()?) as usize);
        self.bytes.get(at(i)?..at(i + 1)?).filter(|b| !b.is_empty())
    }
}

/// Hilos que descomprimen: cada uno tarda más que lo que dura un fotograma.
const DECODERS: usize = 3;

/// La animación entera; acaba al cerrar el ciclo del brillo en curso.
pub(super) fn boot_animation(width: usize, height: usize, stop: &AtomicU8) -> Result<(), String> {
    use std::sync::{mpsc, Arc};
    let file = Path::new(DIR).join("arranque.arb");
    let bytes = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let a = Arc::new(Animation::parse(bytes).ok_or("arranque.arb no es válido")?);
    if (a.w, a.h) != (width, height) { return Err(format!("{}x{} no es el tamaño del panel, {width}x{height}", a.w, a.h)); }
    let mut fb = super::Framebuffer::open()?;
    fb.blit(&vec![0xff00_0000u32; width * height]);
    super::sound_m7::boot_tune();
    super::sound_m7::wait_heard(Duration::from_millis(3000));
    let start = Instant::now();
    let now = move |fps: usize| start.elapsed().as_millis() as usize * fps / 1000;
    // Cada hilo lleva uno de cada tres, con otro ya listo a la espera.
    let lines: Vec<mpsc::Receiver<(usize, Vec<u32>)>> = (0..DECODERS).map(|k| {
        let (tx, rx) = mpsc::sync_channel(1);
        let a = a.clone();
        let _ = std::thread::Builder::new().name("animacion".into()).spawn(move || {
            let mut tick = k;
            loop {
                // Si va con retraso, salta a lo que toca ahora.
                while tick < now(a.fps) { tick += DECODERS; }
                let picture = a.picture(super::boot_frame(tick, a.intro, a.total)).and_then(asteroid_vm::decode_jpeg);
                let Some((_, _, px)) = picture.filter(|p| (p.0, p.1) == (a.w, a.h)) else { return };
                if tx.send((tick, px)).is_err() { return; }
                tick += DECODERS;
            }
        });
        rx
    }).collect();
    let (mut shown, mut end) = (0u32, None);
    let mut heads: Vec<Option<(usize, Vec<u32>)>> = (0..DECODERS).map(|_| None).collect();
    loop {
        let tick = now(a.fps);
        match stop.load(Ordering::Relaxed) {
            super::BOOT_ANIM_RUN => {}
            super::BOOT_ANIM_ABORT => { super::sound_m7::fade(); break }
            _ => if tick >= *end.get_or_insert_with(|| super::boot_end(tick, a.intro, a.total)) { break },
        }
        for (head, line) in heads.iter_mut().zip(&lines) { if head.is_none() { *head = line.try_recv().ok(); } }
        // El más antiguo de los que ya tocan.
        let next = (0..DECODERS).filter(|k| heads[*k].as_ref().is_some_and(|h| h.0 <= tick)).min_by_key(|k| heads[*k].as_ref().map(|h| h.0));
        match next.and_then(|k| heads[k].take()) {
            Some((_, px)) => { fb.blit(&px); shown += 1; }
            None => std::thread::sleep(Duration::from_millis(3)),
        }
    }
    super::log(&format!("animación de arranque: {shown} fotogramas, {:.1} por segundo", shown as f32 / start.elapsed().as_secs_f32()));
    Ok(())
}

// ---- Apps ----

pub(super) fn apps() -> PathBuf { Path::new(DIR).join("apps") }

/// Antes de abrir ninguna app: los recursos se leen a la manera del Mini.
pub(super) fn prepare() { asteroid_apk::res::set_mini(); }

/// Con la VM recién creada, antes de poner la pantalla.
pub(super) fn enable(vm: &mut asteroid_vm::Vm) {
    let art = Path::new(DIR).join("sistema");
    vm.enable_mini(art.clone());
    asteroid_apk::install::load_mini_system(vm, &art.join("marco"));
    vm.mini_about("HTC", "HTC One M7", "m7", concat!("ASTEROID ", super::version!(), " para HTC One M7 (versión Galaxy Mini)"));
    if let Err(e) = own_curl() { super::log(&format!("curl: {e}")); }
}

/// Un `curl` en el PATH que es este mismo programa, para Toby nav.
fn own_curl() -> std::io::Result<()> {
    let bin = Path::new(DIR).join("bin");
    std::fs::create_dir_all(&bin)?;
    let link = bin.join("curl");
    let _ = std::fs::remove_file(&link);
    std::os::unix::fs::symlink(std::env::current_exe()?, &link)?;
    let old = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", if old.is_empty() { bin.display().to_string() } else { format!("{}:{old}", bin.display()) });
    Ok(())
}

/// Todas las apps, enteras, antes de abrir el escritorio.
pub(super) fn register_all(vm: &mut asteroid_vm::Vm, paths: Vec<PathBuf>) {
    let start = Instant::now();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let read: std::sync::Mutex<Vec<(usize, asteroid_apk::Apk)>> = Default::default();
    std::thread::scope(|s| for _ in 0..4 {
        s.spawn(|| loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(path) = paths.get(i) else { return };
            match asteroid_apk::Apk::open_path(path) {
                Ok(apk) => read.lock().unwrap_or_else(|e| e.into_inner()).push((i, apk)),
                Err(e) => super::log(&format!("{}: {e}", path.display())),
            }
        });
    });
    let mut read = read.into_inner().unwrap_or_else(|e| e.into_inner());
    read.sort_by_key(|r| r.0);
    let (n, parsed) = (read.len(), start.elapsed().as_millis());
    for (i, mut apk) in read {
        asteroid_apk::install::enter_space(vm, &mut apk, &paths[i]);
        super::register_runtime(vm, &apk, &paths[i]);
        asteroid_apk::install::register_faces(vm, &apk);
    }
    super::log(&format!("{n} apps registradas en {} ms ({parsed} leyendo)", start.elapsed().as_millis()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amplia_solo_la_zona_que_cambia() {
        let small = [1, 2, 3, 4, 5, 6];
        let mut big = [0u32; 24];
        assert_eq!(double(&small, 3, (1, 0, 3, 1), &mut big), (2, 0, 6, 2));
        assert_eq!(big[..12], [0, 0, 2, 2, 3, 3, 0, 0, 2, 2, 3, 3]);
        assert!(big[12..].iter().all(|p| *p == 0));
    }

    #[test]
    fn lee_la_animacion_y_no_se_fia_de_una_cortada() {
        let mut b = b"ARB2".to_vec();
        for n in [2u16, 2, 30, 1, 2] { b.extend(n.to_le_bytes()); }
        for n in [26u32, 28, 31] { b.extend(n.to_le_bytes()); }
        b.extend([1, 2, 3, 4, 5]);
        let a = Animation::parse(b.clone()).unwrap();
        assert_eq!((a.picture(0).unwrap(), a.picture(1).unwrap()), (&[1u8, 2][..], &[3u8, 4, 5][..]));
        b.pop();
        assert!(Animation::parse(b).is_none(), "cortada");
    }
}
