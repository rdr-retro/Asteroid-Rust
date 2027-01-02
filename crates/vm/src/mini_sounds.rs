//! `SoundPool`: los sonidos cortos de las apps (el disparo de la cámara, el
//! temporizador…). Se leen aparte, sin parar la app, y suenan por `sound`.
use super::*;
use std::sync::{Arc, OnceLock};

pub(crate) const POOL: &str = "Landroid/media/SoundPool;";
pub(crate) const METHODS: [(&str, &str, &str, u32); 7] = [
    (POOL, "<init>", "(III)V", 1), (POOL, "load", "(Landroid/content/Context;II)I", 1), (POOL, "load", "(Ljava/lang/String;I)I", 1),
    (POOL, "play", "(IFFIIF)I", 1), (POOL, "unload", "(I)Z", 1), (POOL, "release", "()V", 1), (POOL, "stop", "(I)V", 1),
];
/// Un sonido que se está leyendo o ya está.
type Kept = Arc<OnceLock<Option<sound::Pcm>>>;

#[derive(Default)]
pub(crate) struct Sounds { kept: HashMap<(u32, u32), Kept> }

/// Un archivo de sonido, a lo que usa la salida: 44100 Hz en estéreo.
fn read(bytes: &[u8]) -> Option<sound::Pcm> {
    let (rate, channels) = if bytes.starts_with(b"OggS") { let s = vorbis::decode(bytes)?; (s.rate, s.channels) } else { wav(bytes)? };
    let n = channels.first()?.len();
    let sides = [&channels[0], channels.last()?];
    let out = (n as u64 * 44_100 / u64::from(rate)) as usize;
    let at = |c: &Vec<f32>, i: usize| {
        let p = i as f64 * f64::from(rate) / 44_100.0;
        let (k, t) = (p as usize, p.fract() as f32);
        let v = c[k.min(n - 1)] * (1.0 - t) + c[(k + 1).min(n - 1)] * t;
        (v * 32_767.0).clamp(-32_768.0, 32_767.0) as i16
    };
    Some(Arc::new((0..out).flat_map(|i| sides.map(|c| at(c, i))).collect()))
}

/// WAV sin comprimir, de 16 bits.
fn wav(d: &[u8]) -> Option<(u32, Vec<Vec<f32>>)> {
    if d.get(..4)? != b"RIFF" || d.get(8..12)? != b"WAVE" { return None; }
    let (mut at, mut kind) = (12, None);
    while let Some(h) = d.get(at..at + 8) {
        let size = u32::from_le_bytes(h[4..8].try_into().ok()?) as usize;
        let body = d.get(at + 8..(at + 8 + size).min(d.len()))?;
        match &h[..4] {
            b"fmt " if body.len() >= 16 && body[0] == 1 && body[14] == 16 && (1..=2).contains(&body[2]) => kind = Some((body[2] as usize, u32::from_le_bytes(body[4..8].try_into().ok()?))),
            b"data" => {
                let (n, rate) = kind.filter(|k| (4_000..=192_000).contains(&k.1))?;
                let all: Vec<f32> = body.chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32_768.0).collect();
                return Some((rate, (0..n).map(|c| all.iter().skip(c).step_by(n).copied().collect()).collect()));
            }
            _ => {}
        }
        at += 8 + size + size % 2;
    }
    None
}

impl Vm {
    pub(crate) fn mini_sounds_call(&mut self, args: &[u32], sig: &str, name: &str) -> Result<Outcome, VmError> {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let me = a(0);
        Ok(match name {
            "load" => {
                let bytes = if sig.starts_with("(Landroid/content/Context;") { self.own_resources().and_then(|p| p.raw_resource(a(2))) }
                    else { self.string_value(a(1)).map(str::to_string).and_then(|p| std::fs::read(self.host_path_for(&p)).ok()) };
                let id = self.obj_field(me, POOL, "mNextId", "I") + 1;
                self.set_obj_field(me, POOL, "mNextId", "I", id);
                let kept = Kept::default();
                self.mini.sounds.kept.insert((me, id), kept.clone());
                if let Some(b) = bytes { let _ = std::thread::Builder::new().name("sonido".into()).spawn(move || kept.set(read(&b))); }
                Outcome::ReturnInt(id as i32)
            }
            "play" => {
                let pcm = self.mini.sounds.kept.get(&(me, a(1))).and_then(|k| k.get().cloned().flatten());
                let Some(pcm) = pcm else { self.log_framework(format!("SoundPool: el sonido {} no está", a(1))); return Ok(Outcome::ReturnInt(0)) };
                self.log_framework(format!("SoundPool: suena {} ({} ms)", a(1), pcm.len() / 88));
                // STREAM_SYSTEM_ENFORCED: el disparo de la cámara suena siempre.
                if self.obj_field(me, POOL, "mini:stream", "I") == 7 { sound::play(&pcm); }
                else if self.services.ringer_mode == 2 { sound::effect(&pcm); }
                Outcome::ReturnInt(1)
            }
            "unload" => Outcome::ReturnInt(self.mini.sounds.kept.remove(&(me, a(1))).is_some() as i32),
            "release" => { self.mini.sounds.kept.retain(|k, _| k.0 != me); Outcome::ReturnVoid }
            "<init>" => { self.set_obj_field(me, POOL, "mini:stream", "I", a(2)); Outcome::ReturnVoid }
            _ => Outcome::ReturnVoid,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_wav_mono_sale_en_estereo_y_a_44100() {
        let pcm: Vec<u8> = (0..2205).flat_map(|_| 1000i16.to_le_bytes()).collect();
        let mut f = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
        f.extend(22_050u32.to_le_bytes()); f.extend(44_100u32.to_le_bytes()); f.extend([2, 0, 16, 0]);
        f.extend(b"data"); f.extend((pcm.len() as u32).to_le_bytes()); f.extend(&pcm);
        let out = read(&f).unwrap();
        assert_eq!(out.len(), 4410 * 2);
        assert!(out.iter().all(|s| (999..=1000).contains(s)));
        assert!(read(&f[..40]).is_none());
    }
}
