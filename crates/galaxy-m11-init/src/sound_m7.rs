//! Sonido del HTC One M7: altavoces por la tarjeta del núcleo de HTC.
//!
//! El camino hasta el altavoz (qué mandos abrir) lo dice la configuración que
//! HTC dejó en `/system/etc`; aquí solo se lee. El procesador de sonido carga
//! su programa (`q6.*`) de una partición propia, que se monta de solo lectura.
//! Todo lo que se ve de la tarjeta queda en `/android2rust/sonido.txt`.
use super::sound::{self, Value};
use asteroid_vm::sound::Pcm;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, OnceLock};
use std::time::{Duration, Instant};

const RATE: usize = 48_000;
/// Los amplificadores (TFA9887) van sin su programa de protección del
/// altavoz: por si acaso, nada suena a más de un tercio.
const LEVEL: f32 = 0.33;
/// Muestras por trozo. La tarjeta quiere ocho trozos de 1024 a 4096 bytes.
const PERIODS: [u32; 3] = [512, 1024, 256];

enum Order { Play(Vec<i16>), Fade }

static QUEUE: OnceLock<mpsc::Sender<Order>> = OnceLock::new();
/// Ya se oye lo primero, o se sabe que no va a sonar.
static HEARD: AtomicBool = AtomicBool::new(false);

/// Espera a que empiece a sonar, para que imagen y sonido vayan a la vez.
pub(super) fn wait_heard(most: Duration) {
    let started = Instant::now();
    while !HEARD.load(Ordering::Relaxed) && started.elapsed() < most { std::thread::sleep(Duration::from_millis(5)); }
}

fn say(msg: &str) { crate::log_sync(&format!("sonido M7: {msg}")); }
fn send(o: Order) { if let Some(q) = QUEUE.get() { let _ = q.send(o); } }

/// De 44100 a 48000 Hz, estéreo.
fn to_card(pcm: &[i16]) -> Vec<i16> {
    let frames = pcm.len() / 2;
    // En 32 bits no cabe en un usize.
    let out = (frames as u64 * RATE as u64 / 44_100) as usize;
    let mut v = Vec::with_capacity(out * 2);
    for i in 0..out {
        let at = i as f64 * 44_100.0 / RATE as f64;
        let (n, t) = (at as usize, at.fract() as f32);
        let m = (n + 1).min(frames - 1);
        for c in 0..2 { v.push(((f32::from(pcm[n * 2 + c]) * (1.0 - t) + f32::from(pcm[m * 2 + c]) * t) * LEVEL) as i16); }
    }
    v
}

fn play(pcm: &Pcm) { send(Order::Play(to_card(pcm))) }

/// El sonido de encendido del Galaxy Mini (`poweron.snd`), con su animación.
pub(super) fn boot_tune() {
    match asteroid_vm::sound::load(&Path::new(super::mini::DIR).join("arranque.pcm")) { Some(pcm) => play(&pcm), None => say("falta arranque.pcm") }
}

/// Lo que suene se apaga poco a poco.
pub(super) fn fade() { send(Order::Fade) }

pub(super) fn start() {
    let (tx, rx) = mpsc::channel();
    if QUEUE.set(tx).is_err() { return; }
    asteroid_vm::sound::set_output(play);
    let _ = std::thread::Builder::new().name("sonido".into()).spawn(move || {
        let trial = match crate::trial::begin("audio", 2) {
            Ok(Some(t)) => t,
            Ok(None) => return say("dos intentos seguidos no terminaron: esta vez no se enciende"),
            Err(e) => return say(&format!("sin sitio para la marca de seguridad: {e}")),
        };
        match bring_up() {
            // La marca se quita al abrir la tarjeta con lo primero que suene:
            // si el núcleo se cuelga ahí, se queda. (Abrirla y cerrarla sin
            // tocar nada le cuesta cinco segundos.)
            Some(route) => { say("listo"); run(&rx, &route, trial); }
            None => { HEARD.store(true, Ordering::Relaxed); trial.passed(); }
        }
    });
}

// ---- Encendido ----

fn mount_ro(dev: &str, to: &str, kind: &str, options: &str) -> io::Result<()> {
    fs::create_dir_all(to)?;
    let c = |s: &str| crate::cstr(s);
    // SAFETY: cadenas válidas durante la llamada; siempre de solo lectura.
    if unsafe { libc::mount(c(dev).as_ptr(), c(to).as_ptr(), c(kind).as_ptr(), libc::MS_RDONLY, c(options).as_ptr().cast()) } != 0 { return Err(io::Error::last_os_error()); }
    Ok(())
}

/// ¿Es la partición FAT con el programa del procesador de sonido? El núcleo de
/// HTC puede no decir cómo se llama cada una.
fn has_q6(head: &[u8]) -> bool {
    head.get(510..512) == Some(&[0x55, 0xaa]) && [54, 82].iter().any(|i| head.get(*i..*i + 3) == Some(b"FAT"))
        && head.windows(11).any(|w| w == b"Q6      MDT")
}

fn find_q6() -> Option<String> {
    use std::io::Read;
    let mut parts: Vec<String> = fs::read_dir("/sys/class/block").ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("mmcblk0p")).collect();
    parts.sort_by_key(|n| n[8..].parse::<u32>().unwrap_or(0));
    parts.into_iter().find_map(|name| {
        let dev = crate::ensure_block_node(&name);
        let mut head = Vec::new();
        File::open(&dev).ok()?.take(2 << 20).read_to_end(&mut head).ok()?;
        has_q6(&head).then_some(dev)
    })
}

/// Sin `devtmpfs` los nodos hay que crearlos.
fn nodes(class: &str, dir: &str) -> Vec<String> {
    let _ = fs::create_dir_all(dir);
    let mut made = Vec::new();
    for e in fs::read_dir(class).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Ok(dev) = fs::read_to_string(e.path().join("dev")) else { continue };
        let Some((Ok(major), Ok(minor))) = dev.trim().split_once(':').map(|(a, b)| (a.parse::<u64>(), b.parse::<u64>())) else { continue };
        crate::mknod(&format!("{dir}/{name}"), libc::S_IFCHR as u32 | 0o600, major, minor);
        made.push(name);
    }
    made.sort();
    made
}

fn files_under(dir: &str, deep: u32, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() { if deep > 0 { files_under(&p.to_string_lossy(), deep - 1, out); } } else { out.push(p); }
    }
}

type Route = Vec<(String, String)>;

fn bring_up() -> Option<Route> {
    let started = Instant::now();
    // El Wi-Fi también usa `/system`, más tarde: lo encuentra ya montado.
    if !Path::new("/system/etc").is_dir() {
        if let Err(e) = mount_ro(&crate::ensure_block_node("mmcblk0p35"), "/system", "ext4", "noload") { say(&format!("/system: {e}")); }
    }
    match find_q6() {
        Some(dev) => match mount_ro(&dev, "/firmware/q6", "vfat", "shortname=lower") {
            Ok(()) => say(&format!("programa del procesador de sonido en {dev}")),
            Err(e) => say(&format!("{dev}: {e}")),
        },
        None => say("no encuentro la partición con q6.mdt"),
    }
    // Sin su programa no se toca la tarjeta: el núcleo de HTC lo espera unos
    // segundos y, si no llega, se bloquea él mismo y reinicia el teléfono.
    if !Path::new("/firmware/q6/q6.mdt").is_file() { say("sin q6.mdt: sin sonido"); return None; }
    let cards = || fs::read_to_string("/proc/asound/cards").unwrap_or_default();
    while !cards().contains('[') && started.elapsed() < Duration::from_secs(15) { std::thread::sleep(Duration::from_millis(200)); }
    let made = nodes("/sys/class/sound", "/dev/snd");
    let amps: Vec<String> = nodes("/sys/class/misc", "/dev").into_iter().filter(|n| n.starts_with("tfa") || n.starts_with("rt5501")).collect();
    let mut all = Vec::new();
    for dir in ["/system/etc/snd_soc_msm", "/system/etc/tfa", "/system/etc/audio"] { files_under(dir, 2, &mut all); }
    files_under("/system/etc", 0, &mut all);
    let known = |p: &PathBuf| { let n = p.to_string_lossy().to_lowercase(); ["snd_soc", "mixer", "tfa", "audio", "sound"].iter().any(|k| n.contains(k)) };
    all.retain(known);
    // El de este modelo; los demás son de otros teléfonos de HTC.
    all.sort_by_key(|p| (!p.ends_with("snd_soc_msm_2x_Fusion3"), p.clone()));
    let mut report = format!("tarjetas:\n{}\nflujos:\n{}\nnodos: {made:?}\namplificadores: {amps:?}\narchivos de HTC:\n", cards(), fs::read_to_string("/proc/asound/pcm").unwrap_or_default());
    for f in &all { report.push_str(&format!("  {} ({} bytes)\n", f.display(), fs::metadata(f).map_or(0, |m| m.len()))); }
    let mut route = None;
    for f in &all {
        let Ok(text) = fs::read_to_string(f) else { continue };
        let Some(r) = speaker_route(&text) else { continue };
        report.push_str(&format!("camino del altavoz en {}: {r:?}\n", f.display()));
        route.get_or_insert(r);
    }
    match File::options().read(true).write(true).open("/dev/snd/controlC0").and_then(|c| sound::controls(&c)) {
        Ok(names) => { report.push_str("mandos:\n"); for n in names { report.push_str(&format!("  {n}\n")); } }
        Err(e) => report.push_str(&format!("mandos: {e}\n")),
    }
    let _ = fs::write("/android2rust/sonido.txt", &report);
    if !cards().contains('[') { say("no aparece ninguna tarjeta"); return None; }
    if route.is_none() { say("HTC no dice cómo se llega al altavoz (ver sonido.txt)"); }
    route
}

/// Los mandos del altavoz, de un archivo UCM (`'mando':tipo:valor`) o de un
/// `mixer_paths.xml`. `None`: el archivo no habla de él.
fn speaker_route(text: &str) -> Option<Route> {
    let r = if text.contains("<path") { from_xml(text) } else { from_ucm(text) };
    (!r.is_empty()).then_some(r)
}

fn from_ucm(text: &str) -> Route {
    let (mut verb, mut own, mut speaker) = (Vec::new(), Vec::new(), Vec::new());
    let (mut section, mut name, mut on) = ("", "", false);
    for line in text.lines().map(str::trim) {
        if line.starts_with('#') || line.is_empty() { continue; }
        if let Some(s) = line.strip_prefix("Section") { (section, name, on) = (s.split_whitespace().next().unwrap_or(""), "", false); continue; }
        if let Some(n) = line.strip_prefix("Name") { name = n.trim().trim_matches('"'); continue; }
        if line.starts_with("EnableSequence") { on = true; continue; }
        if line.starts_with("EndSequence") || line.starts_with("DisableSequence") { on = false; continue; }
        if !on { continue; }
        let quote = line.chars().next().filter(|c| matches!(c, '\'' | '"'));
        let Some((control, rest)) = quote.and_then(|q| line[1..].split_once(q)) else { continue };
        let Some((_, value)) = rest.trim_start_matches(':').split_once(':') else { continue };
        let pair = (control.to_string(), value.trim().trim_matches(['\'', '"']).to_string());
        // HTC tiene un modo de reproducir para cada salida.
        if section.starts_with("Verb") && name == "HiFiSpeaker" { own.push(pair) }
        else if section.starts_with("Verb") && (name.is_empty() || name == "HiFi") { verb.push(pair) }
        else if section.starts_with("Device") && name == "Speaker" { speaker.push(pair) }
    }
    if !own.is_empty() { verb = own; }
    if speaker.is_empty() && !verb.iter().any(|(c, _)| c.starts_with("MI2S_RX")) { return speaker; }
    verb.append(&mut speaker);
    verb
}

fn from_xml(text: &str) -> Route {
    let attr = |tag: &str, key: &str| tag.split_once(&format!("{key}=\"")).and_then(|(_, r)| r.split_once('"')).map(|(v, _)| v.to_string());
    // Caminos por nombre; dentro de uno puede ir otro.
    let mut paths: Vec<(String, Vec<Result<(String, String), String>>)> = Vec::new();
    let mut open = 0;
    for tag in text.split('<').skip(1).filter_map(|t| t.split_once('>')).map(|(t, _)| t) {
        if tag.starts_with("path") {
            let Some(name) = attr(tag, "name") else { continue };
            if tag.ends_with('/') { if let (1, Some(p)) = (open, paths.last_mut()) { p.1.push(Err(name)); } } else { paths.push((name, vec![])); open = 1; }
        } else if tag.starts_with("/path") {
            open = 0;
        } else if tag.starts_with("ctl") && open == 1 {
            if let (Some(n), Some(v), Some(p)) = (attr(tag, "name"), attr(tag, "value"), paths.last_mut()) { p.1.push(Ok((n, v))); }
        }
    }
    fn collect(paths: &[(String, Vec<Result<(String, String), String>>)], name: &str, deep: u32, out: &mut Route) {
        let Some((_, items)) = paths.iter().find(|p| p.0 == name).filter(|_| deep < 5) else { return };
        for i in items { match i { Ok(p) => out.push(p.clone()), Err(other) => collect(paths, other, deep + 1, out) } }
    }
    let mut out = Vec::new();
    collect(&paths, "speaker", 0, &mut out);
    if out.is_empty() { return out; }
    for name in ["deep-buffer-playback", "low-latency-playback"] {
        let before = out.len();
        collect(&paths, name, 0, &mut out);
        if out.len() > before { break; }
    }
    out
}

// ---- Tarjeta ----

struct Card { stream: File, period: usize }

impl Card {
    fn open(route: &Route) -> io::Result<Card> {
        let control = File::options().read(true).write(true).open("/dev/snd/controlC0")?;
        static ONCE: std::sync::Once = std::sync::Once::new();
        let mut wrong = Vec::new();
        for (name, value) in route {
            let numbers: Option<Vec<i64>> = value.split([' ', ',']).filter(|s| !s.is_empty()).map(|s| s.parse().ok()).collect();
            let numbers = numbers.unwrap_or_default();
            let v = match numbers[..] { [] => Value::Name(value), [n] => Value::Number(n), _ => Value::Numbers(&numbers) };
            if let Err(e) = sound::set(&control, name, &v) { wrong.push(format!("{name}={value}: {e}")); }
        }
        ONCE.call_once(|| if !wrong.is_empty() { say(&format!("mandos que no se dejan: {}", wrong.join("; "))) });
        let mut last = io::Error::other("sin tamaños");
        for period in PERIODS {
            match sound::stream("pcmC0D0p", 2, RATE as u32, period, 8) {
                Ok(stream) => return Ok(Card { stream, period: period as usize }),
                Err(e) => last = e,
            }
        }
        Err(last)
    }
}

/// Junta lo que suena a la vez y lo manda a la tarjeta.
fn run(rx: &mpsc::Receiver<Order>, route: &Route, trial: crate::trial::Trial) {
    let mut trial = Some(trial);
    while let Ok(first) = rx.recv() {
        let Order::Play(first) = first else { continue };
        let opened = Card::open(route);
        if let Some(t) = trial.take() { t.passed(); }
        let card = match opened { Ok(c) => c, Err(e) => { HEARD.store(true, Ordering::Relaxed); say(&format!("no se abre: {e}")); continue } };
        let (began, mut sent) = (Instant::now(), 0usize);
        let mut voices = vec![(first, 0usize)];
        let (mut gain, mut falling, mut quiet, mut failures) = (1.0f32, false, 0, 0);
        let mut chunk = vec![0i16; card.period * 2];
        // Un segundo y medio de silencio antes de cerrarla.
        while quiet * card.period < RATE * 3 / 2 {
            while let Ok(o) = rx.try_recv() {
                match o { Order::Play(v) => { voices.push((v, 0)); if falling { voices.drain(..voices.len() - 1); (gain, falling) = (1.0, false); } } Order::Fade => falling = !voices.is_empty() }
            }
            chunk.fill(0);
            for (v, at) in &mut voices {
                let n = (v.len() - *at).min(chunk.len());
                for (o, s) in chunk.iter_mut().zip(&v[*at..*at + n]) { *o = o.saturating_add(*s); }
                *at += n;
            }
            voices.retain(|(v, at)| *at < v.len());
            if falling {
                // Se apaga en un segundo.
                let step = 1.0 / RATE as f32;
                for f in chunk.chunks_exact_mut(2) { gain = (gain - step).max(0.0); for s in f { *s = (f32::from(*s) * gain) as i16; } }
                if gain == 0.0 { voices.clear(); (gain, falling) = (1.0, false); }
            }
            if voices.is_empty() { quiet += 1 } else { quiet = 0 }
            sent += 1;
            if let Err(e) = sound::write_frames(&card.stream, &chunk) {
                if failures == 0 { say(&format!("trozo {sent}: {e}")); }
                failures += 1;
                if failures > 50 { say(&format!("se para: {e}")); break; }
                let _ = sound::again(&card.stream);
            }
            // Con la tarjeta llena, ya está sonando.
            if sent == 8 { HEARD.store(true, Ordering::Relaxed); }
        }
        // Solo lo largo: los toques llenarían el registro.
        if sent * card.period > RATE * 3 { say(&format!("{} ms de sonido en {} ms, {failures} cortes", (sent * card.period) as u64 * 1000 / RATE as u64, began.elapsed().as_millis())); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(a: &str, b: &str) -> (String, String) { (a.into(), b.into()) }

    #[test]
    fn camino_de_un_archivo_ucm() {
        let text = "SectionVerb\n Name \"HiFi\"\n EnableSequence\n  'SLIMBUS_0_RX Audio Mixer MultiMedia1':1:1\n EndSequence\n DisableSequence\n  'X':1:0\n EndSequence\nEndSection\n\
            SectionDevice\n Name \"Headset\"\n EnableSequence\n  'HPHL DAC Switch':1:1\n EndSequence\nEndSection\n\
            SectionDevice\n Name \"Speaker\"\n EnableSequence\n  'RX3 MIX1 INP1':0:RX1\n  'LINEOUT1 Volume':1:87 87\n EndSequence\nEndSection\n";
        assert_eq!(speaker_route(text).unwrap(), [pair("SLIMBUS_0_RX Audio Mixer MultiMedia1", "1"), pair("RX3 MIX1 INP1", "RX1"), pair("LINEOUT1 Volume", "87 87")]);
        assert!(speaker_route("SectionDevice\n Name \"Headset\"\n").is_none());
        // El M7: sus altavoces cuelgan de otra salida, con su propio modo.
        let m7 = "SectionVerb\n Name \"HiFi\"\n EnableSequence\n  'SLIMBUS_0_RX Audio Mixer MultiMedia1':1:1\n EndSequence\nSectionVerb\n Name \"HiFiSpeaker\"\n EnableSequence\n  'MI2S_RX Audio Mixer MultiMedia1':1:1\n EndSequence\n";
        assert_eq!(speaker_route(m7).unwrap(), [pair("MI2S_RX Audio Mixer MultiMedia1", "1")]);
    }

    #[test]
    fn camino_de_un_xml_con_caminos_dentro() {
        let text = r#"<mixer><ctl name="A" value="0"/><path name="amp"><ctl name="B" value="Switch"/></path>
            <path name="speaker"><path name="amp"/><ctl name="C" value="1"/></path><path name="deep-buffer-playback"><ctl name="D" value="1"/></path></mixer>"#;
        assert_eq!(speaker_route(text).unwrap(), [pair("B", "Switch"), pair("C", "1"), pair("D", "1")]);
    }

    #[test]
    fn reconoce_la_particion_del_procesador_de_sonido() {
        let mut head = vec![0u8; 4096];
        (head[510], head[511]) = (0x55, 0xaa);
        head[54..57].copy_from_slice(b"FAT");
        assert!(!has_q6(&head));
        head[2048..2059].copy_from_slice(b"Q6      MDT");
        assert!(has_q6(&head));
    }

    #[test]
    fn cambia_la_frecuencia_sin_cambiar_el_tono() {
        let v = to_card(&vec![1000i16; 44_100 * 2]);
        assert_eq!(v.len(), 96_000);
        assert!(v.iter().all(|s| (329..=330).contains(s)));
        assert!(to_card(&[]).is_empty());
    }
}
