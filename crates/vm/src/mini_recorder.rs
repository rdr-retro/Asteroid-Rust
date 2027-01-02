//! `MediaRecorder`: graba lo que ve la cámara abierta. Las imágenes se toman
//! según llegan del sensor, en su propio hilo; la app sigue a lo suyo.
//! Sin sonido: aún no hay quien lea el micrófono.
use super::*;
use crate::film::Writer;
use crate::gui::GuiImage;
use std::io;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(crate) const RECORDER: &str = "Landroid/media/MediaRecorder;";
const FD: &str = "Ljava/io/FileDescriptor;";
pub(crate) const METHODS: [(&str, &str); 27] = [
    ("<init>", "()V"), ("setCamera", "(Landroid/hardware/Camera;)V"), ("setAudioSource", "(I)V"), ("setVideoSource", "(I)V"), ("setOutputFormat", "(I)V"),
    ("setMaxDuration", "(I)V"), ("setDurationInterval", "(I)V"), ("setFileSizeInterval", "(J)V"), ("setOutputFile", "(Ljava/io/FileDescriptor;)V"), ("setOutputFile", "(Ljava/lang/String;)V"),
    ("setVideoFrameRate", "(I)V"), ("setVideoSize", "(II)V"), ("setVideoEncodingBitRate", "(I)V"), ("setAudioEncodingBitRate", "(I)V"), ("setAudioChannels", "(I)V"),
    ("setAudioSamplingRate", "(I)V"), ("setVideoEncoder", "(I)V"), ("setAudioEncoder", "(I)V"), ("setPreviewDisplay", "(Landroid/view/Surface;)V"), ("setMaxFileSize", "(J)V"),
    ("setOnInfoListener", "(Landroid/media/MediaRecorder$OnInfoListener;)V"), ("prepare", "()V"), ("start", "()V"), ("stop", "()V"), ("reset", "()V"), ("release", "()V"), ("setZoom", "(I)V"),
];
const PAUSES: [(&str, &str); 2] = [("pause", "()V"), ("resume", "()V")];
/// `MEDIA_RECORDER_INFO_*`: los dos límites, y los de Samsung para el contador.
const MAX_TIME: u32 = 800;
const MAX_SIZE: u32 = 801;
const SIZE_NOW: u32 = 802;
const TIME_NOW: u32 = 803;
/// Calidad de cada imagen.
const QUALITY: i32 = 80;
/// Imágenes que se preparan a la vez.
const HANDS: usize = 3;

/// A quien le llegan las imágenes mientras se graba.
static FILM: Mutex<Option<SyncSender<(Instant, GuiImage)>>> = Mutex::new(None);
fn film() -> std::sync::MutexGuard<'static, Option<SyncSender<(Instant, GuiImage)>>> { FILM.lock().unwrap_or_else(|e| e.into_inner()) }

/// Una imagen del sensor. Si la grabación va atrasada, se salta.
pub(crate) fn seen(img: &GuiImage) { if PAUSED.load(Relaxed) { return; } if let Some(to) = film().as_ref() { let _ = to.try_send((Instant::now(), img.clone())); } }

/// En pausa: lo que se vea no cuenta.
static PAUSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

struct Running { done: std::thread::JoinHandle<io::Result<u32>>, bytes: Arc<AtomicU64>, since: Instant, paused: Option<Instant>, away: Arc<AtomicU64> }

#[derive(Default)]
pub(crate) struct Recorder { me: u32, path: String, fd: u32, max_ms: u32, max_bytes: u64, info: u32, run: Option<Running>, told: Option<Instant>, full: bool }
impl Recorder { pub(crate) fn roots(&self) -> [u32; 3] { [self.me, self.fd, self.info] } }

fn record(out: std::fs::File, from: std::sync::mpsc::Receiver<(Instant, GuiImage)>, began: Instant, bytes: Arc<AtomicU64>, away: Arc<AtomicU64>) -> io::Result<u32> {
    let mut writer: Option<Writer> = None;
    let mut out = Some(out);
    while let Ok(first) = from.recv() {
        let mut batch = vec![first];
        while batch.len() < HANDS { match from.try_recv() { Ok(f) => batch.push(f), Err(_) => break } }
        let made: Vec<Option<Vec<u8>>> = std::thread::scope(|s| {
            let jobs: Vec<_> = batch.iter().map(|(_, img)| s.spawn(move || pictures17::encode_jpeg(img, QUALITY))).collect();
            jobs.into_iter().map(|j| j.join().ok().flatten()).collect()
        });
        for ((t, img), jpeg) in batch.iter().zip(made) {
            let Some(jpeg) = jpeg else { continue };
            if writer.is_none() { if let Some(f) = out.take() { writer = Some(Writer::create(f, (img.width as u32, img.height as u32))?); } }
            let Some(w) = writer.as_mut() else { continue };
            let ms = (t.saturating_duration_since(began).as_millis() as u64).saturating_sub(away.load(Relaxed));
            w.frame(&jpeg, ms as u32)?;
            bytes.store(w.bytes(), Relaxed);
        }
    }
    writer.map_or_else(|| Err(io::Error::other("no llegó ninguna imagen")), Writer::finish)
}
impl Vm {
    pub(crate) fn mini_recorder_methods(&mut self) { for (name, sig) in METHODS.into_iter().chain(PAUSES) { self.mini_add(RECORDER, name, sig, 1); } }

    pub(crate) fn mini_recorder_call(&mut self, args: &[u32], sig: &str, name: &str) -> Result<Outcome, VmError> {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let wide = || u64::from(a(1)) | u64::from(a(2)) << 32;
        let bad = |why: &str| VmError::Throw("Ljava/lang/IllegalStateException;".into(), why.into());
        if name == "<init>" { self.mini_film_stop(); self.mini.recorder = Recorder { me: a(0), ..Default::default() }; return Ok(Outcome::ReturnVoid); }
        if self.mini.recorder.me != a(0) { return Ok(Outcome::ReturnVoid); }
        match name {
            "setOutputFile" if sig.starts_with("(Ljava/lang/String;)") => self.mini.recorder.path = self.string_value(a(1)).unwrap_or("").to_string(),
            "setOutputFile" => self.mini.recorder.fd = a(1),
            "setMaxDuration" => self.mini.recorder.max_ms = (a(1) as i32).max(0) as u32,
            "setMaxFileSize" => self.mini.recorder.max_bytes = wide(),
            "setOnInfoListener" => self.mini.recorder.info = a(1),
            "start" => {
                if self.mini.recorder.run.is_some() { return Err(bad("ya graba")); }
                let out = self.mini_film_file().map_err(|e| { self.log_framework(format!("vídeo: {e}")); VmError::Throw("Ljava/lang/RuntimeException;".into(), "start failed.".into()) })?;
                let (to, from) = sync_channel(HANDS * 2);
                let (since, bytes, away) = (Instant::now(), Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
                let (b, w) = (bytes.clone(), away.clone());
                let done = std::thread::Builder::new().name("grabar".into()).spawn(move || record(out, from, since, b, w)).map_err(|e| VmError::Io(e.to_string()))?;
                PAUSED.store(false, Relaxed);
                *film() = Some(to);
                (self.mini.recorder.run, self.mini.recorder.full) = (Some(Running { done, bytes, since, paused: None, away }), false);
                self.log_framework("vídeo: grabando".into());
            }
            "pause" => { PAUSED.store(true, Relaxed); if let Some(r) = self.mini.recorder.run.as_mut() { r.paused.get_or_insert_with(Instant::now); } }
            "resume" => { PAUSED.store(false, Relaxed); if let Some(r) = self.mini.recorder.run.as_mut() { if let Some(t) = r.paused.take() { r.away.fetch_add(t.elapsed().as_millis() as u64, Relaxed); } } }
            // Sin nada grabado, Android también lo dice con una excepción.
            "stop" => if !self.mini_film_stop() { return Err(VmError::Throw("Ljava/lang/RuntimeException;".into(), "stop failed.".into())); },
            "reset" | "release" => { self.mini_film_stop(); let me = a(0); self.mini.recorder = Recorder { me: if name == "reset" { me } else { 0 }, ..Default::default() }; }
            _ => {}
        }
        Ok(Outcome::ReturnVoid)
    }

    fn mini_film_file(&mut self) -> io::Result<std::fs::File> {
        let (path, fd) = (self.mini.recorder.path.clone(), self.mini.recorder.fd);
        if !path.is_empty() {
            let to = self.host_path_for(&path);
            if let Some(dir) = std::path::Path::new(&to).parent() { std::fs::create_dir_all(dir)?; }
            return std::fs::File::create(to);
        }
        // Otra app ha pedido el vídeo y da ella el archivo.
        let n = self.obj_field(fd, FD, "descriptor", "I") as i32;
        if fd == 0 || n <= 2 { return Err(io::Error::other("sin archivo de salida")); }
        // SAFETY: descriptor abierto de la app; se duplica, no se le quita.
        let own = unsafe { libc::dup(n) };
        if own < 0 { return Err(io::Error::last_os_error()); }
        // SAFETY: recién duplicado y de nadie más.
        Ok(unsafe { <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(own) })
    }

    /// Cierra la grabación. Cierto si ha quedado un vídeo.
    fn mini_film_stop(&mut self) -> bool {
        *film() = None;
        let Some(r) = self.mini.recorder.run.take() else { return false };
        let end = self.blocking(move || r.done.join());
        match end {
            Ok(Ok(ms)) => { self.log_framework(format!("vídeo: {ms} ms")); true }
            Ok(Err(e)) => { self.log_framework(format!("vídeo: {e}")); false }
            Err(_) => { self.log_framework("vídeo: el hilo de grabar se cayó".into()); false }
        }
    }

    /// El contador de la app y los límites que puso.
    pub(crate) fn mini_recorder_tick(&mut self) {
        let r = &mut self.mini.recorder;
        let Some(run) = r.run.as_ref() else { return };
        if r.told.is_some_and(|t| t.elapsed() < Duration::from_millis(250)) { return; }
        r.told = Some(Instant::now());
        let now = run.paused.unwrap_or_else(Instant::now);
        let ms = (now.duration_since(run.since).as_millis() as u64).saturating_sub(run.away.load(Relaxed)) as u32;
        let bytes = run.bytes.load(Relaxed);
        let (me, info) = (r.me, r.info);
        if info == 0 || r.full { return; }
        let mut news = vec![(TIME_NOW, ms), (SIZE_NOW, bytes.min(0x7fff_ffff) as u32)];
        if r.max_ms > 0 && ms >= r.max_ms { news.push((MAX_TIME, 0)); }
        else if r.max_bytes > 0 && bytes + 200_000 >= r.max_bytes { news.push((MAX_SIZE, 0)); }
        r.full = news.len() > 2;
        for (what, extra) in news {
            let told = self.run_as_owner(&[info], |vm| vm.call_instance(info, "onInfo", "(Landroid/media/MediaRecorder;II)V", &[info, me, what, extra]));
            if let Err(e) = told { let why = self.describe_error(&e); self.log_framework(format!("onInfo {what}: {why}")); }
        }
    }
}
