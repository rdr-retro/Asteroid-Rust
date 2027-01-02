//! Salida de audio: mezcla sonidos cortos y los manda a la tarjeta.
//!
//! Usa la ALSA del equipo, cargada al vuelo: sin ella (o en el programa
//! estático de los móviles) no suena nada y todo lo demás sigue igual.
//! El sonido va en su propio hilo; quien toca la pantalla nunca espera.
use std::sync::Arc;

/// Muestras de 16 bits, estéreo entrelazado, a 44100 Hz.
pub type Pcm = Arc<Vec<i16>>;

/// Lee un archivo `.pcm`: muestras little-endian sin cabecera.
pub fn load(path: &std::path::Path) -> Option<Pcm> {
    let bytes = std::fs::read(path).ok()?;
    Some(Arc::new(bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect()))
}

/// Lo que manda el volumen del sistema, de 0 a 1 en milésimas.
static GAIN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1000);
pub fn set_gain(g: f32) { GAIN.store((g.clamp(0.0, 1.0) * 1000.0) as u32, std::sync::atomic::Ordering::Relaxed); }

/// Toca un sonido del sistema al volumen que haya.
pub fn effect(pcm: &Pcm) {
    match GAIN.load(std::sync::atomic::Ordering::Relaxed) {
        0 => {}
        1000 => play(pcm),
        g => play(&Arc::new(pcm.iter().map(|s| (*s as i32 * g as i32 / 1000) as i16).collect())),
    }
}

struct Voice { pcm: Pcm, at: usize }

/// Suma las voces en `out` y retira las que han acabado.
fn mix(voices: &mut Vec<Voice>, out: &mut [i16]) {
    out.fill(0);
    for v in voices.iter_mut() {
        let rest = &v.pcm[v.at..];
        for (o, s) in out.iter_mut().zip(rest) { *o = o.saturating_add(*s); }
        v.at += rest.len().min(out.len());
    }
    voices.retain(|v| v.at < v.pcm.len());
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub use alsa::play;
/// La salida de un teléfono, que la pone su programa.
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
static OUTPUT: std::sync::OnceLock<fn(&Pcm)> = std::sync::OnceLock::new();
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
pub fn play(pcm: &Pcm) { if let Some(out) = OUTPUT.get() { out(pcm) } }
pub fn set_output(_out: fn(&Pcm)) {
    #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
    let _ = OUTPUT.set(_out);
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod alsa {
    use super::{mix, Pcm, Voice};
    use libc::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
    use std::sync::{mpsc, OnceLock};
    use std::time::Duration;

    /// Trozos de 5 ms.
    const FRAMES: usize = 220;
    /// Silencio que se sigue mandando tras el último sonido (medio segundo).
    const TAIL: u32 = 100;
    const LATENCY_US: c_uint = 40_000;
    /// Sin sonidos este rato, se suelta la tarjeta.
    const KEEP: Duration = Duration::from_secs(5);

    #[derive(Clone, Copy)]
    struct Api {
        open: unsafe extern "C" fn(*mut *mut c_void, *const c_char, c_int, c_int) -> c_int,
        set_params: unsafe extern "C" fn(*mut c_void, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int,
        writei: unsafe extern "C" fn(*mut c_void, *const c_void, c_ulong) -> c_long,
        recover: unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int,
        prepare: unsafe extern "C" fn(*mut c_void) -> c_int,
        drain: unsafe extern "C" fn(*mut c_void) -> c_int,
        close: unsafe extern "C" fn(*mut c_void) -> c_int,
    }

    impl Api {
        fn load() -> Option<Api> {
            // SAFETY: son las firmas públicas de alsa-lib; la biblioteca no se cierra nunca.
            unsafe {
                let lib = libc::dlopen(c"libasound.so.2".as_ptr(), libc::RTLD_NOW);
                if lib.is_null() { return None; }
                let find = |name: &std::ffi::CStr| Some(libc::dlsym(lib, name.as_ptr())).filter(|f| !f.is_null());
                Some(Api {
                    open: std::mem::transmute(find(c"snd_pcm_open")?),
                    set_params: std::mem::transmute(find(c"snd_pcm_set_params")?),
                    writei: std::mem::transmute(find(c"snd_pcm_writei")?),
                    recover: std::mem::transmute(find(c"snd_pcm_recover")?),
                    prepare: std::mem::transmute(find(c"snd_pcm_prepare")?),
                    drain: std::mem::transmute(find(c"snd_pcm_drain")?),
                    close: std::mem::transmute(find(c"snd_pcm_close")?),
                })
            }
        }
    }

    struct Card { api: Api, pcm: *mut c_void }

    impl Card {
        fn open(api: Api) -> Option<Card> {
            let mut pcm = std::ptr::null_mut();
            // SAFETY: `pcm` solo se usa si snd_pcm_open lo ha rellenado.
            unsafe {
                if (api.open)(&mut pcm, c"default".as_ptr(), 0, 0) < 0 { return None; }
                let card = Card { api, pcm };
                // S16_LE (2), entrelazado (3), estéreo, con conversión si hace falta.
                ((api.set_params)(pcm, 2, 3, 2, 44_100, 1, LATENCY_US) >= 0).then_some(card)
            }
        }

        fn write(&self, samples: &[i16]) -> bool {
            let mut rest = samples;
            while !rest.is_empty() {
                // SAFETY: `rest` tiene rest.len() / 2 tramas estéreo.
                let n = unsafe { (self.api.writei)(self.pcm, rest.as_ptr().cast(), (rest.len() / 2) as c_ulong) };
                if n < 0 {
                    // SAFETY: tarjeta abierta.
                    if unsafe { (self.api.recover)(self.pcm, n as c_int, 1) } < 0 { return false; }
                } else {
                    rest = &rest[n as usize * 2..];
                }
            }
            true
        }
    }

    impl Drop for Card {
        // SAFETY: se cierra una sola vez.
        fn drop(&mut self) { unsafe { (self.api.close)(self.pcm); } }
    }

    /// Reproduce un sonido, encima de los que ya estén sonando.
    pub fn play(pcm: &Pcm) {
        static QUEUE: OnceLock<Option<mpsc::Sender<Pcm>>> = OnceLock::new();
        let queue = QUEUE.get_or_init(|| {
            let api = Api::load().or_else(|| { eprintln!("sonido: este equipo no tiene ALSA (libasound.so.2)"); None })?;
            let (tx, rx) = mpsc::channel();
            std::thread::Builder::new().name("sonido".into()).spawn(move || run(api, &rx)).ok()?;
            Some(tx)
        });
        if let Some(q) = queue { let _ = q.send(pcm.clone()); }
    }

    fn run(api: Api, rx: &mpsc::Receiver<Pcm>) {
        while let Ok(first) = rx.recv() {
            let Some(card) = Card::open(api) else {
                eprintln!("sonido: no se pudo abrir la salida de audio");
                continue;
            };
            let mut voices = vec![Voice { pcm: first, at: 0 }];
            let mut chunk = [0i16; FRAMES * 2];
            let mut quiet = 0;
            loop {
                voices.extend(rx.try_iter().map(|pcm| Voice { pcm, at: 0 }));
                if voices.is_empty() { quiet += 1 } else { quiet = 0 }
                if quiet > TAIL {
                    // SAFETY: tarjeta abierta.
                    unsafe { (api.drain)(card.pcm); }
                    let Ok(pcm) = rx.recv_timeout(KEEP) else { break };
                    // SAFETY: igual.
                    if unsafe { (api.prepare)(card.pcm) } < 0 { break; }
                    voices.push(Voice { pcm, at: 0 });
                    quiet = 0;
                }
                mix(&mut voices, &mut chunk);
                if !card.write(&chunk) { break; }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voices_add_up_saturate_and_end() {
        let loud = Arc::new(vec![30_000i16; 4]);
        let mut voices = vec![Voice { pcm: loud.clone(), at: 0 }, Voice { pcm: loud, at: 2 }];
        let mut out = [7i16; 6];
        mix(&mut voices, &mut out);
        assert_eq!(out, [i16::MAX, i16::MAX, 30_000, 30_000, 0, 0]);
        assert!(voices.is_empty());
    }
}
