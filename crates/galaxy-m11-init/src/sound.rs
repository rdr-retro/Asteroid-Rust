//! Sonido del M11: el tono de llamada por el altavoz y la voz de la llamada
//! por el auricular. Habla con la tarjeta (ALSA) directamente.
//!
//! El altavoz y el auricular cuelgan del chip principal (`pm8953`): los
//! amplificadores que nombra el núcleo no existen en este modelo. En una
//! llamada el sonido va del módem al procesador de audio sin pasar por aquí:
//! solo hay que abrir el camino y mantenerlo abierto.
use std::fs::File;
use std::io;
use std::os::fd::AsRawFd;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

fn say(msg: &str) { crate::log_sync(&format!("sonido: {msg}")); }

fn call(file: &File, order: u32, data: *mut u8) -> io::Result<()> {
    // SAFETY: cada orden lleva en su número el tamaño del bloque que se le da.
    if unsafe { libc::ioctl(file.as_raw_fd(), order as _, data) } < 0 { return Err(io::Error::last_os_error()); }
    Ok(())
}

/// Bloque de una estructura del núcleo, alineado a 8 bytes.
#[repr(C, align(8))]
struct Block<const N: usize>([u8; N]);

impl<const N: usize> Block<N> {
    fn new() -> Self { Block([0; N]) }
    fn u32(&self, at: usize) -> u32 { u32::from_ne_bytes([self.0[at], self.0[at + 1], self.0[at + 2], self.0[at + 3]]) }
    fn set(&mut self, at: usize, v: u32) { self.0[at..at + 4].copy_from_slice(&v.to_ne_bytes()); }
    fn set_long(&mut self, at: usize, v: i64) { self.0[at..at + LONG].copy_from_slice(&(v as libc::c_long).to_ne_bytes()); }
}

// ---- Mandos de la tarjeta ----

const INFO: u32 = 0xc110_5511; // struct snd_ctl_elem_info, 272 bytes
/// Las estructuras llevan `long` y punteros: miden otra cosa en 32 bits.
const LONG: usize = std::mem::size_of::<libc::c_long>();
const VALUE_SIZE: usize = if LONG == 8 { 1224 } else { 712 }; // struct snd_ctl_elem_value
const READ: u32 = 0xc000_5512 | (VALUE_SIZE as u32) << 16;
const WRITE: u32 = 0xc000_5513 | (VALUE_SIZE as u32) << 16;
const LIST_SIZE: usize = if LONG == 8 { 80 } else { 72 }; // struct snd_ctl_elem_list
const LIST: u32 = 0xc000_5510 | (LIST_SIZE as u32) << 16;
const ENUMERATED: u32 = 3;

pub(super) enum Value<'a> { Number(i64), Numbers(&'a [i64]), Name(&'a str) }
use Value::{Name, Number, Numbers};

pub(super) fn set(control: &File, name: &str, value: &Value) -> io::Result<()> {
    if name.len() >= 44 { return Err(io::Error::other("nombre demasiado largo")); }
    let mut info = Block::<272>::new();
    info.set(4, 2); // mezclador
    info.0[16..16 + name.len()].copy_from_slice(name.as_bytes());
    call(control, INFO, info.0.as_mut_ptr())?;
    let mut v = Block::<VALUE_SIZE>::new();
    v.0[..64].copy_from_slice(&info.0[..64]);
    // Los mandos de la llamada son de solo escritura: no poder leerlos no es un fallo.
    let _ = call(control, READ, v.0.as_mut_ptr());
    v.0[..64].copy_from_slice(&info.0[..64]);
    let (kind, count) = (info.u32(64), info.u32(72) as usize);
    match value {
        Name(wanted) if kind == ENUMERATED => {
            let items = info.u32(80);
            let found = (0..items).find(|i| {
                info.set(84, *i);
                call(control, INFO, info.0.as_mut_ptr()).is_ok() && info.0[88..152].split(|b| *b == 0).next() == Some(wanted.as_bytes())
            });
            v.set(72, found.ok_or_else(|| io::Error::other("no admite ese valor"))?);
        }
        Number(n) => (0..count.min(8)).for_each(|i| v.set_long(72 + LONG * i, *n)),
        Numbers(all) => all.iter().take(count.min(128)).enumerate().for_each(|(i, n)| v.set_long(72 + LONG * i, *n)),
        Name(_) => return Err(io::Error::other("no es de elegir")),
    }
    call(control, WRITE, v.0.as_mut_ptr())
}

/// Los nombres de todos los mandos de la tarjeta.
pub(super) fn controls(control: &File) -> io::Result<Vec<String>> {
    let mut l = Block::<LIST_SIZE>::new();
    call(control, LIST, l.0.as_mut_ptr())?;
    let count = l.u32(12).min(4096);
    let mut ids = vec![0u8; count as usize * 64];
    l.set(4, count);
    l.set_long(16, ids.as_mut_ptr() as usize as i64);
    call(control, LIST, l.0.as_mut_ptr())?;
    Ok(ids.chunks_exact(64).take(l.u32(8) as usize).map(|id| String::from_utf8_lossy(id[16..60].split(|b| *b == 0).next().unwrap_or(&[])).into_owned()).collect())
}

type Route = &'static [(&'static str, Value<'static>, Value<'static>)];

const SPEAKER: Route = &[
    ("PRI_MI2S_RX Audio Mixer MultiMedia1", Number(1), Number(0)),
    ("RX3 Digital Volume", Number(84), Number(84)),
    ("RX3 MIX1 INP1", Name("RX1"), Name("ZERO")),
    ("SPK", Name("Switch"), Name("ZERO")),
];

/// La llamada, unida a los conectores del códec.
const LINE: Route = &[
    ("PRI_MI2S_RX_Voice Mixer VoiceMMode1", Number(1), Number(0)),
    ("VoiceMMode1_Tx Mixer TERT_MI2S_TX_MMode1", Number(1), Number(0)),
];

/// Altavoz y micrófono de arriba.
const HANDS_FREE: Route = &[
    ("RX3 Digital Volume", Number(84), Number(84)),
    ("RX3 MIX1 INP1", Name("RX1"), Name("ZERO")),
    ("SPK", Name("Switch"), Name("ZERO")),
    ("ADC3 Volume", Number(6), Number(4)),
    ("ADC2 MUX", Name("INP3"), Name("ZERO")),
    ("DEC1 MUX", Name("ADC2"), Name("ZERO")),
];

const EARPIECE: Route = &[
    ("RX1 MIX1 INP1", Name("RX1"), Name("ZERO")),
    ("RDAC2 MUX", Name("RX1"), Name("ZERO")),
    ("RX1 Digital Volume", Number(84), Number(84)),
    ("EAR PA Gain", Name("POS_6_DB"), Name("POS_6_DB")),
    ("EAR_S", Name("Switch"), Name("ZERO")),
    ("ADC1 Volume", Number(6), Number(4)),
    ("DEC1 MUX", Name("ADC1"), Name("ZERO")),
    ("ADC1_INP1 Switch", Number(1), Number(0)),
];

/// Camino abierto por la tarjeta; se cierra al soltarlo.
struct Path { control: File, route: Route }

impl Path {
    fn open(route: Route) -> io::Result<Path> {
        let control = File::options().read(true).write(true).open("/dev/snd/controlC0")?;
        for (name, on, _) in route {
            if let Err(e) = set(&control, name, on) { say(&format!("{name}: {e}")); }
        }
        Ok(Path { control, route })
    }
}

impl Drop for Path {
    fn drop(&mut self) {
        for (name, _, off) in self.route.iter().rev() { let _ = set(&self.control, name, off); }
    }
}

// ---- Flujo de sonido ----

const HW_SIZE: usize = if LONG == 8 { 608 } else { 604 };
const SW_SIZE: usize = if LONG == 8 { 136 } else { 104 };
const HW_PARAMS: u32 = 0xc000_4111 | (HW_SIZE as u32) << 16;
const SW_PARAMS: u32 = 0xc000_4113 | (SW_SIZE as u32) << 16;
const PREPARE: u32 = 0x4140;
const START: u32 = 0x4142;
const DROP: u32 = 0x4143;
const WRITE_FRAMES: u32 = 0x4000_4150 | (3 * LONG as u32) << 16; // struct snd_xferi

/// Muestras de 16 bits, `periods` trozos de `period` muestras por canal.
pub(super) fn stream(node: &str, channels: u32, rate: u32, period: u32, periods: u32) -> io::Result<File> {
    let file = File::options().read(true).write(true).open(format!("/dev/snd/{node}"))?;
    let mut hw = Block::<HW_SIZE>::new();
    for (i, bit) in [3u32, 2, 0].into_iter().enumerate() { // acceso intercalado, S16_LE, normal
        hw.set(4 + 32 * i, 1 << bit);
    }
    for i in 0..12 { hw.set(260 + 12 * i + 4, u32::MAX); }
    for (which, v) in [(0, 16), (1, 16 * channels), (2, channels), (3, rate), (5, period), (7, periods)] {
        let at = 260 + 12 * which;
        hw.set(at, v);
        hw.set(at + 4, v);
        hw.set(at + 8, 4); // entero
    }
    hw.set(512, u32::MAX);
    hw.set(520, u32::MAX);
    call(&file, HW_PARAMS, hw.0.as_mut_ptr())?;
    let size = i64::from(period * periods);
    let mut sw = Block::<SW_SIZE>::new();
    sw.set(4, 1);
    // avail_min, umbral de inicio, el de parada y el límite de la cuenta.
    let first = if LONG == 8 { 16 } else { 12 };
    for (n, v) in [(0, 1), (2, size / 2), (3, size), (6, size << (30 - size.ilog2().min(30)))] { sw.set_long(first + n * LONG, v); }
    call(&file, SW_PARAMS, sw.0.as_mut_ptr())?;
    call(&file, PREPARE, std::ptr::null_mut())?;
    Ok(file)
}

/// Entre qué valores se deja la tarjeta: (bytes por trozo, trozos, bytes en total).
pub(super) fn limits(node: &str, channels: u32, rate: u32) -> io::Result<[(u32, u32); 3]> {
    const HW_REFINE: u32 = 0xc000_4110 | (HW_SIZE as u32) << 16;
    let file = File::options().read(true).write(true).open(format!("/dev/snd/{node}"))?;
    let mut hw = Block::<HW_SIZE>::new();
    for (i, bit) in [3u32, 2, 0].into_iter().enumerate() { hw.set(4 + 32 * i, 1 << bit); }
    for i in 0..12 { hw.set(260 + 12 * i + 4, u32::MAX); }
    for (which, v) in [(0, 16), (1, 16 * channels), (2, channels), (3, rate)] {
        hw.set(260 + 12 * which, v);
        hw.set(260 + 12 * which + 4, v);
        hw.set(260 + 12 * which + 8, 4);
    }
    hw.set(512, u32::MAX);
    hw.set(520, u32::MAX);
    call(&file, HW_REFINE, hw.0.as_mut_ptr())?;
    Ok([6, 7, 10].map(|i| (hw.u32(260 + 12 * i), hw.u32(260 + 12 * i + 4))))
}

/// Tras quedarse sin datos, a seguir.
pub(super) fn again(file: &File) -> io::Result<()> { call(file, PREPARE, std::ptr::null_mut()) }

pub(super) fn write_frames(file: &File, stereo: &[i16]) -> io::Result<()> {
    let mut x = [0usize, stereo.as_ptr() as usize, stereo.len() / 2];
    call(file, WRITE_FRAMES, x.as_mut_ptr().cast())
}

// ---- Tono de llamada ----

/// `asteroidTheme` en IMA ADPCM: un canal a 48 kHz, bloques de 1024 bytes.
static TUNE: &[u8] = include_bytes!("../assets/tono.ima");
const RATE: u32 = 48_000;
const PERIOD: usize = 1920;

const STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130, 143,
    157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552,
    1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487,
    12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

fn decode(block: &[u8], out: &mut Vec<i16>) {
    let [a, b, index, _, data @ ..] = block else { return };
    let (mut value, mut index) = (i32::from(i16::from_le_bytes([*a, *b])), i32::from(*index).min(88));
    out.push(value as i16);
    for code in data.iter().flat_map(|b| [b & 15, b >> 4]) {
        let step = STEPS[index as usize];
        let change = (step >> 3) + (0..3).map(|i| if code & (4 >> i) != 0 { step >> i } else { 0 }).sum::<i32>();
        value = (value + if code & 8 != 0 { -change } else { change }).clamp(-32768, 32767);
        index = (index + [-1, -1, -1, -1, 2, 4, 6, 8][usize::from(code & 7)]).clamp(0, 88);
        out.push(value as i16);
    }
}

/// El tono sonando en bucle; calla al soltarlo.
pub(super) struct Ringing { stop: Arc<AtomicBool>, thread: Option<JoinHandle<()>> }

impl Ringing {
    pub(super) fn start() -> Ringing {
        let stop = Arc::new(AtomicBool::new(false));
        let theirs = stop.clone();
        let thread = std::thread::Builder::new().name("tono".into())
            .spawn(move || if let Err(e) = play(&theirs) { say(&format!("tono: {e}")); }).ok();
        Ringing { stop, thread }
    }
}

impl Drop for Ringing {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() { let _ = t.join(); }
    }
}

fn play(stop: &AtomicBool) -> io::Result<()> {
    let _path = Path::open(SPEAKER)?;
    let out = stream("pcmC0D0p", 2, RATE, PERIOD as u32, 4)?;
    let (mut ready, mut failures) = (Vec::with_capacity(PERIOD * 2 + 4096), 0);
    for block in TUNE.chunks_exact(1024).cycle() {
        decode(block, &mut ready);
        while ready.len() >= PERIOD {
            if stop.load(Ordering::Relaxed) { return call(&out, DROP, std::ptr::null_mut()); }
            let stereo: Vec<i16> = ready.drain(..PERIOD).flat_map(|s| [s, s]).collect();
            if let Err(e) = write_frames(&out, &stereo) {
                // Se quedó sin datos (móvil muy ocupado): seguir desde aquí.
                failures += 1;
                if failures > 50 { return Err(e); }
                call(&out, PREPARE, std::ptr::null_mut())?;
            }
        }
    }
    Ok(())
}

// ---- Voz de la llamada ----

/// Número con que el controlador conoce la llamada (VoiceMMode1).
const CALL: i64 = 0x11c0_5000;

/// La llamada, conectada al auricular y al micrófono hasta soltarla.
/// Los flujos se cierran antes que el camino.
pub(super) struct Voice { _streams: [File; 2], ends: Option<Path>, line: Path }

impl Voice {
    pub(super) fn start() -> io::Result<Voice> {
        let path = Path::open(LINE)?;
        let ends = Some(Path::open(EARPIECE)?);
        // Sin las calibraciones del fabricante el DSP rechaza su cancelador de eco: se pide sin él.
        // El controlador lo olvida al colgar, así que hay que repetirlo en cada llamada.
        if let Err(e) = set(&path.control, "Voice Topology Disable", &Numbers(&[1, CALL])) { say(&format!("sin filtro: {e}")); }
        // El controlador solo admite trozos de 2048 a 4096 bytes.
        let streams = [stream("pcmC0D34p", 1, 8000, 1024, 2)?, stream("pcmC0D34c", 1, 8000, 1024, 2)?];
        for s in &streams { call(s, START, std::ptr::null_mut())?; }
        // Los mandos de la llamada solo se admiten con ella ya abierta.
        for (name, v) in [("Voice Tx Mute", Numbers(&[0, CALL, 500])), ("Voice Rx Device Mute", Numbers(&[0, CALL, 20])), ("Voice Rx Gain", Numbers(&[4, CALL, 20]))] {
            if let Err(e) = set(&path.control, name, &v) { say(&format!("{name}: {e}")); }
        }
        Ok(Voice { _streams: streams, ends, line: path })
    }

    pub(super) fn mute(&self, on: bool) -> io::Result<()> {
        set(&self.line.control, "Voice Tx Mute", if on { &Numbers(&[1, CALL, 20]) } else { &Numbers(&[0, CALL, 20]) })
    }

    /// Entre el auricular y el altavoz, sin cortar la llamada.
    pub(super) fn speaker(&mut self, on: bool) -> io::Result<()> {
        // Antes se cierra el otro: comparten mandos.
        self.ends = None;
        self.ends = Some(Path::open(if on { HANDS_FREE } else { EARPIECE })?);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tune_decodes_whole_and_is_not_noise() {
        assert_eq!(TUNE.len() % 1024, 0);
        let mut out = Vec::new();
        TUNE.chunks_exact(1024).for_each(|b| decode(b, &mut out));
        assert!((14.0..17.0).contains(&(out.len() as f32 / RATE as f32)));
        let loud = out.iter().map(|s| i32::from(*s).abs()).max().unwrap();
        let mean = |f: &dyn Fn(usize) -> i64| (1..out.len()).map(f).sum::<i64>() / out.len() as i64;
        let level = mean(&|i| i64::from(out[i]).abs());
        let jumps = mean(&|i| (i64::from(out[i]) - i64::from(out[i - 1])).abs());
        assert!(loud > 8000 && jumps < level, "pico {loud}, nivel {level}, saltos {jumps}");
        // Cortado o vacío no falla.
        decode(&[1, 2], &mut out);
    }
}
