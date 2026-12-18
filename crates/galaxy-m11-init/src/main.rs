//! android2-rust como init (PID 1) para Samsung Galaxy M11 SM-M115F.
//!
//! Sobre el kernel Samsung (SDM450, pantalla 720x1560): monta
//! /proc /sys /dev, abre el framebuffer (/dev/graphics/fb0 o
//! /dev/fb0, driver MDSS fbdev de Qualcomm) y el táctil evdev
//! (/dev/input/event* con ABS_MT_POSITION_X/Y), arranca el
//! Launcher Froyo 2.2 del paquete del sistema
//! (/android2rust/apps/*.apk) con la VM/framework/GUI Rust del
//! port y pinta el framebuffer 320x480 escalado a la pantalla.
//! Tacto = clics del port; KEY_BACK = atrás.
//!
//! Como PID 1 nunca sale: si algo falla, log en consola/kmsg y
//! página de error en pantalla, y sigue vivo (un init que muere
//! = kernel panic). Recoge zombies con waitpid(-1, WNOHANG).

use std::ffi::CString;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use android2_apk::layout::ApkResources;
use android2_apk::Apk;
use android2_vm::{InstalledPackage, Vm};

const WIDTH: usize = 320;
const HEIGHT: usize = 480;
const SYSTEM_DIR: &str = "/android2rust";
const DATA_DIR: &str = "/android2rust/data";

/// Rutas de log persistente. El v4 solo escribía en
/// /android2rust/init.log, que solo existe si el sistema se
/// encontró y se hizo bind: si algo fallaba antes, no quedaba
/// rastro y la pantalla negra no decía nada. Ahora se escribe en
/// todos los sitios montados que puedan existir (cache y SD
/// externa se montan aunque el sistema no esté), con fsync.
const LOG_PATHS: [&str; 4] = [
    "/cache/android2rust/init.log",
    "/external_sd/android2rust-init.log",
    "/android2rust/init.log",
    "/sdcard/android2rust-init.log",
];

/// Líneas generadas antes de montar cache/SD. En v5/v6 el log de
/// cmdline/montajes se escribía cuando /cache aún no existía y se
/// perdía: si el arranque moría ahí, no quedaba pista. Ahora se
/// guardan en memoria y se vuelcan al log persistente en cuanto
/// hay un sitio montado de verdad.
static EARLY_LOG: Mutex<Option<Vec<String>>> = Mutex::new(Some(Vec::new()));

fn is_mounted(target: &str) -> bool {
    let Ok(mounts) = std::fs::read_to_string("/proc/mounts") else {
        return false;
    };
    let needle = format!(" {target} ");
    mounts.lines().any(|l| l.contains(&needle))
}

fn persistent_log_ready(path: &str) -> bool {
    // Solo escribir si el directorio padre está en un montaje real;
    // si no, el archivo caería en el ramdisk y se perdería (y daría
    // falsa sensación de log guardado).
    if path.starts_with("/cache/") {
        is_mounted("/cache")
    } else if path.starts_with("/external_sd/") {
        is_mounted("/external_sd")
    } else if path.starts_with("/android2rust/") {
        is_mounted("/android2rust") || is_mounted("/cache") || is_mounted("/external_sd")
    } else if path.starts_with("/sdcard/") {
        is_mounted("/sdcard")
    } else {
        false
    }
}

fn write_persistent(line: &str) -> bool {
    let mut wrote = false;
    for path in LOG_PATHS {
        if !persistent_log_ready(path) {
            continue;
        }
        if let Some(parent) = Path::new(path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
            if f.write_all(line.as_bytes()).is_ok() {
                let _ = f.sync_all();
                wrote = true;
            }
        }
    }
    wrote
}

fn flush_early_log() {
    if !LOG_PATHS.iter().any(|p| persistent_log_ready(p)) {
        return;
    }
    let lines = {
        let mut guard = EARLY_LOG.lock().unwrap();
        guard.take()
    };
    if let Some(lines) = lines {
        if !lines.is_empty() {
            write_persistent(&format!(
                "[android2rust-init] --- log temprano ({} líneas, antes de montar cache/SD) ---\n",
                lines.len()
            ));
            for line in &lines {
                write_persistent(line);
            }
            write_persistent("[android2rust-init] --- fin log temprano ---\n");
        }
    }
}

fn log(msg: &str) {
    let line = format!("[android2rust-init] {msg}\n");
    let _ = std::io::stdout().write_all(line.as_bytes());
    if let Ok(mut f) = OpenOptions::new().write(true).custom_flags(libc::O_NONBLOCK).open("/dev/kmsg") {
        let _ = f.write_all(line.as_bytes());
    }
    if !write_persistent(&line) {
        if let Ok(mut guard) = EARLY_LOG.lock() {
            if let Some(buf) = guard.as_mut() {
                if buf.len() < 400 {
                    buf.push(line);
                }
            }
        }
    }
}

/// Marcador de etapa: log + archivo stage.txt en cache/SD. Si la
/// pantalla sigue negra, en TWRP se ve hasta qué etapa llegó el
/// init aunque el log completo no se pueda abrir bien.
fn marker(stage: &str) {
    flush_early_log();
    log(&format!("ETAPA {stage}"));
    for (mount, path) in [
        ("/cache", "/cache/android2rust/stage.txt"),
        ("/external_sd", "/external_sd/android2rust-stage.txt"),
    ] {
        if is_mounted(mount) {
            if let Some(parent) = Path::new(path).parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
                let _ = f.write_all(format!("{stage}\n").as_bytes());
                let _ = f.sync_all();
            }
        }
    }
}

fn write_sysfs(path: &str, value: &str) -> bool {
    match std::fs::write(path, value) {
        Ok(()) => true,
        Err(e) => {
            // Solo la primera vez por ruta: wake_display se repite
            // y no debe inundar el log persistente.
            use std::collections::HashSet;
            static FAILED: Mutex<Option<HashSet<String>>> = Mutex::new(None);
            let first = {
                let mut guard = FAILED.lock().unwrap();
                guard.get_or_insert_with(HashSet::new).insert(path.to_string())
            };
            if first {
                log(&format!("sysfs {path} = {value}: {e}"));
            }
            false
        }
    }
}

/// Enciende panel y backlight por sysfs. En el M11 el panel puede
/// venir apagado del bootloader y FBIOBLANK solo no basta:
/// hay que quitar el blank de fb0 y subir el brillo.
fn wake_display() {
    use std::sync::atomic::{AtomicBool, Ordering};
    static LOGGED: AtomicBool = AtomicBool::new(false);
    let verbose = !LOGGED.swap(true, Ordering::Relaxed);
    write_sysfs("/sys/class/graphics/fb0/blank", "0");
    for base in ["/sys/class/backlight", "/sys/class/leds"] {
        match std::fs::read_dir(base) {
            Ok(entries) => {
                for e in entries.flatten() {
                    let dir = e.path();
                    let name = e.file_name().to_string_lossy().to_string();
                    let cur = std::fs::read_to_string(dir.join("brightness"))
                        .map(|s| s.trim().to_string())
                        .unwrap_or_else(|_| "?".into());
                    if verbose {
                        log(&format!("{base}/{name}: brightness={cur}"));
                    }
                    if base.ends_with("leds") && !name.contains("backlight") && !name.contains("lcd") {
                        continue;
                    }
                    let max = std::fs::read_to_string(dir.join("max_brightness"))
                        .ok()
                        .and_then(|s| s.trim().parse::<u32>().ok())
                        .unwrap_or(255);
                    if dir.join("brightness").exists() {
                        if verbose {
                            log(&format!("backlight {name}: brillo -> {max}"));
                        }
                        write_sysfs(&dir.join("brightness").to_string_lossy(), &max.to_string());
                    }
                    if dir.join("bl_power").exists() {
                        write_sysfs(&dir.join("bl_power").to_string_lossy(), "0");
                    }
                }
            }
            Err(e) => {
                if verbose {
                    log(&format!("sin {base}: {e}"));
                }
            }
        }
    }
}

/// Vibra un poco como señal de vida del init: si vibra pero la
/// pantalla sigue negra, el init corre y el problema es display.
fn vibrate(ms: u32) {
    // timed_output: escribir ms vibra ese tiempo.
    if Path::new("/sys/class/timed_output/vibrator/enable").exists() {
        write_sysfs("/sys/class/timed_output/vibrator/enable", &ms.to_string());
        return;
    }
    // LED-class vibrator: duration + activate.
    if Path::new("/sys/class/leds/vibrator/activate").exists() {
        if Path::new("/sys/class/leds/vibrator/duration").exists() {
            write_sysfs("/sys/class/leds/vibrator/duration", &ms.to_string());
        }
        write_sysfs("/sys/class/leds/vibrator/activate", "1");
        return;
    }
    log("sin vibrador sysfs conocido (timed_output ni leds/vibrator)");
}

/// Vibraciones por etapa para saber hasta dónde llegó el arranque
/// aunque la pantalla siga negra: 1 = init vivo, 2 = framebuffer
/// abierto/patrón, 3 = Launcher arrancado, larga = error.
fn vibrate_pattern(count: u32) {
    for i in 0..count {
        vibrate(180);
        std::thread::sleep(Duration::from_millis(320));
        let _ = i;
    }
}

/// LED de notificación como señal de vida si existe (sin tocar
/// flash/torch de cámara).
fn set_led(on: bool) {
    if let Ok(entries) = std::fs::read_dir("/sys/class/leds") {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_lowercase();
            if name.contains("flash") || name.contains("torch") || name.contains("camera")
                || name.contains("backlight") || name.contains("vibrator")
            {
                continue;
            }
            if ["led", "notification", "red", "green", "blue", "white", "charging"]
                .iter()
                .any(|k| name.contains(k))
            {
                let dir = e.path();
                let max = std::fs::read_to_string(dir.join("max_brightness"))
                    .ok()
                    .and_then(|s| s.trim().parse::<u32>().ok())
                    .unwrap_or(255);
                write_sysfs(
                    &dir.join("brightness").to_string_lossy(),
                    &(if on { max } else { 0 }).to_string(),
                );
            }
        }
    }
}

fn log_file_head(path: &str, max_lines: usize) {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            for line in text.lines().take(max_lines) {
                log(&format!("{path}: {}", line.trim()));
            }
        }
        Err(e) => log(&format!("{path}: no legible ({e})")),
    }
}

fn log_dir(path: &str) {
    match std::fs::read_dir(path) {
        Ok(entries) => {
            let mut names: Vec<String> = entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect();
            names.sort();
            log(&format!("{path}: {}", names.join(" ")));
        }
        Err(e) => log(&format!("{path}: no legible ({e})")),
    }
}

/// Diagnóstico de pantalla/kernel al log persistente: qué fb hay,
/// si existe DRM, cmdline y líneas del dmesg sobre display. Es la
/// pista que faltaba con la pantalla negra de v4/v6.
fn diagnostics() {
    log_file_head("/proc/cmdline", 2);
    log_file_head("/proc/fb", 8);
    log_dir("/sys/class/graphics");
    log_dir("/dev/graphics");
    log_dir("/dev/dri");
    log_dir("/sys/class/backlight");
    log_dir("/sys/class/leds");
    if let Ok(mounts) = std::fs::read_to_string("/proc/mounts") {
        for line in mounts.lines() {
            if line.contains(" /cache ") || line.contains(" /external_sd ")
                || line.contains(" /android2rust ") || line.contains(" /dev ")
            {
                log(&format!("mount: {line}"));
            }
        }
    }
    // dmesg filtrado (SYSLOG_ACTION_READ_ALL = 3).
    let mut buf = vec![0u8; 256 * 1024];
    let n = unsafe { libc::klogctl(3, buf.as_mut_ptr() as *mut libc::c_char, buf.len() as i32) };
    if n > 0 {
        let text = String::from_utf8_lossy(&buf[..n as usize]);
        let keys = [
            "mdss", "fb0", "framebuffer", "display", "panel", "dsi", "backlight",
            "initramfs", "selinux", "android2rust", "panic", "watchdog", "drm",
        ];
        let mut shown = 0;
        for line in text.lines() {
            let low = line.to_lowercase();
            if keys.iter().any(|k| low.contains(k)) && shown < 80 {
                log(&format!("dmesg: {}", line.trim()));
                shown += 1;
            }
        }
        log(&format!("dmesg: {shown} líneas de display/kernel copiadas al log"));
    } else {
        log("dmesg no legible vía klogctl");
    }
}

/// Watchdog: si nadie lo alimenta, el SoC reinicia en bucle y
/// parece pantalla negra eterna. Se abre y se alimenta en los
/// bucles; escribir cualquier byte (menos 'V') lo reinicia.
fn open_watchdog() -> Option<File> {
    for path in ["/dev/watchdog", "/dev/watchdog0"] {
        if let Ok(f) = OpenOptions::new().write(true).open(path) {
            log(&format!("watchdog abierto en {path}, se alimenta en el bucle"));
            return Some(f);
        }
    }
    log("sin /dev/watchdog accesible");
    None
}

fn pet_watchdog(wd: &mut Option<File>) {
    if let Some(f) = wd {
        let _ = f.write_all(b"\0");
    }
}

fn cstr(s: &str) -> CString {
    CString::new(s).unwrap()
}

fn mount(source: &str, target: &str, fstype: &str) -> bool {
    if is_mounted(target) {
        return true;
    }
    let _ = std::fs::create_dir_all(target);
    let rc = unsafe {
        libc::mount(
            cstr(source).as_ptr(),
            cstr(target).as_ptr(),
            cstr(fstype).as_ptr(),
            0,
            std::ptr::null(),
        )
    };
    if rc != 0 {
        log(&format!("mount {source} ({fstype}) en {target} falló (errno {})", unsafe { *libc::__errno_location() }));
        false
    } else {
        true
    }
}


/// mount con timeout real: se hace en un hijo fork y si el
/// syscall se atasca (cache/SD que no responde) se mata al hijo
/// y el init sigue vivo pintando y vibrando. En v8 un mount
/// colgado en early_mounts dejaba el logo Samsung para siempre,
/// sin stage.txt ni log, porque el marcador iba al final.
fn mount_bounded(source: &str, target: &str, fstype: &str, secs: u64) -> bool {
    if is_mounted(target) {
        return true;
    }
    let _ = std::fs::create_dir_all(target);
    let pid = unsafe { libc::fork() };
    if pid == 0 {
        let rc = unsafe {
            libc::mount(cstr(source).as_ptr(), cstr(target).as_ptr(), cstr(fstype).as_ptr(), 0, std::ptr::null())
        };
        unsafe { libc::_exit(if rc == 0 { 0 } else { 1 }) };
    }
    if pid < 0 {
        log(&format!("fork para mount {source} en {target} falló; intento directo"));
        return mount(source, target, fstype);
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(secs);
    loop {
        let mut status = 0;
        let r = unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) };
        if r == pid {
            let ok = libc::WIFEXITED(status) && libc::WEXITSTATUS(status) == 0;
            if !ok {
                log(&format!("mount {source} ({fstype}) en {target} falló"));
            }
            return ok;
        }
        if std::time::Instant::now() >= deadline {
            log(&format!("mount {source} ({fstype}) en {target}: TIMEOUT {secs}s, sigo sin colgarme"));
            unsafe {
                libc::kill(pid, libc::SIGKILL);
                let mut st = 0;
                libc::waitpid(pid, &mut st, 0);
            }
            return is_mounted(target);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Nodo de bloque desde sysfs: devtmpfs puede no poblar /dev
/// (o tapar los nodos del ramdisk stock al montarse encima), así
/// que el nodo se crea con major:minor de /sys/class/block/*/dev.
fn ensure_block_node(name: &str) -> String {
    let path = format!("/dev/{name}");
    if !Path::new(&path).exists() {
        if let Ok(dev) = std::fs::read_to_string(format!("/sys/class/block/{name}/dev")) {
            if let Some((maj, min)) = dev.trim().split_once(':') {
                if let (Ok(maj), Ok(min)) = (maj.parse::<u64>(), min.parse::<u64>()) {
                    mknod(&path, libc::S_IFBLK | 0o660, maj, min);
                    log(&format!("nodo de bloque creado {path} ({maj}:{min}) desde sysfs"));
                }
            }
        }
    }
    path
}

/// ¿Está el sistema instalado bajo este directorio?
fn system_at(dir: &str) -> bool {
    Path::new(dir).join("android2rust/apps/launcher2.apk").exists()
}

/// Monta `dev` en `target` probando fstypes con timeout y DEJA
/// el montaje puesto aunque ahí no esté el sistema: en v8 se
/// desmontaba si no había launcher, perdiendo el único sitio
/// donde escribir stage.txt/log. Devuelve el fstype que montó.
fn try_mount_keep(dev: &str, target: &str, fstypes: &[&str]) -> Option<String> {
    if is_mounted(target) {
        return Some("ya-montado".into());
    }
    for fstype in fstypes {
        log(&format!("intentando mount {dev} ({fstype}) en {target} (timeout 4s)"));
        if mount_bounded(dev, target, fstype, 4) {
            log(&format!("montado {dev} ({fstype}) en {target}"));
            // En cuanto hay un destino real, volcar log temprano
            // y marcador: que quede rastro aunque lo siguiente
            // se atasque.
            flush_early_log();
            marker(&format!("almacenamiento-montado-{target}"));
            return Some(fstype.to_string());
        }
    }
    None
}

fn mknod(path: &str, mode: u32, major: u64, minor: u64) {
    if Path::new(path).exists() {
        return;
    }
    if let Some(parent) = Path::new(path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let dev = libc::makedev(major as _, minor as _);
    unsafe { libc::mknod(cstr(path).as_ptr(), mode, dev) };
}

/// Montajes básicos sin almacenamiento: proc/sys/dev y nodos.
/// Nada aquí puede esperar a cache/SD (eso va después de pintar
/// colores, en un hilo con timeout global).
fn basic_mounts() {
    mount("proc", "/proc", "proc");
    mount("sysfs", "/sys", "sysfs");
    if let Ok(cmdline) = std::fs::read_to_string("/proc/cmdline") {
        log(&format!("cmdline: {}", cmdline.trim()));
    }
    mount("selinuxfs", "/sys/fs/selinux", "selinuxfs");
    if let Ok(enforce) = std::fs::read_to_string("/sys/fs/selinux/enforce") {
        log(&format!("selinux enforce={}", enforce.trim()));
        if enforce.trim() == "1" {
            write_sysfs("/sys/fs/selinux/enforce", "0");
        }
    }
    mount("devtmpfs", "/dev", "devtmpfs");
    mount("devpts", "/dev/pts", "devpts");
    mount("tmpfs", "/tmp", "tmpfs");
    mknod("/dev/graphics/fb0", libc::S_IFCHR | 0o660, 29, 0);
    mknod("/dev/fb0", libc::S_IFCHR | 0o660, 29, 0);
    for i in 0..16 {
        mknod(&format!("/dev/input/event{i}"), libc::S_IFCHR | 0o660, 13, 64 + i);
    }
    mknod("/dev/console", libc::S_IFCHR | 0o620, 5, 1);
    mknod("/dev/kmsg", libc::S_IFCHR | 0o620, 1, 11);
    mknod("/dev/watchdog", libc::S_IFCHR | 0o620, 10, 130);
    log("montajes básicos hechos (proc/sys/dev), sin esperar almacenamiento");
}

/// Busca y monta cache y SD por PARTNAME en sysfs (los enlaces
/// /dev/block/by-name los crea el init de Android, no existen
/// aquí), cada mount con timeout, dejando log en cuanto algo
/// monte. Devuelve la raíz con el sistema, si está.
fn discover_storage() -> Option<String> {
    // Espera acotada a que el kernel enumere bloques: 5 s máximo.
    for attempt in 0..25 {
        let mut seen = false;
        if let Ok(entries) = std::fs::read_dir("/sys/class/block") {
            for e in entries.flatten() {
                let uevent = std::fs::read_to_string(e.path().join("uevent")).unwrap_or_default();
                if uevent.lines().any(|l| l.trim() == "PARTNAME=cache") {
                    seen = true;
                }
            }
        }
        if seen {
            if attempt > 0 {
                log(&format!("partición cache apareció tras {} ms", attempt * 200));
            }
            break;
        }
        if attempt == 24 {
            log("partición cache no apareció en sysfs tras 5 s; sigo con lo que haya");
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let mut cache_devs: Vec<String> = Vec::new();
    let mut sd_devs: Vec<String> = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/sys/class/block") {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let uevent = std::fs::read_to_string(e.path().join("uevent")).unwrap_or_default();
            if uevent.lines().any(|l| l.trim() == "PARTNAME=cache") {
                cache_devs.push(ensure_block_node(&name));
            }
            if (name.starts_with("mmcblk1p")
                || name == "mmcblk1"
                || (name.starts_with("sd") && name.len() > 3 && name[3..].chars().all(|c| c.is_ascii_digit())))
                && (uevent.contains("DEVTYPE=partition") || name == "mmcblk1")
            {
                sd_devs.push(ensure_block_node(&name));
            }
        }
    }
    for cand in ["/dev/block/by-name/cache", "/dev/block/bootdevice/by-name/cache"] {
        if Path::new(cand).exists() {
            cache_devs.push(cand.into());
        }
    }
    sd_devs.sort();
    sd_devs.dedup();
    log(&format!("particiones cache candidatas: {}", cache_devs.join(" ")));
    log(&format!("particiones SD candidatas: {}", sd_devs.join(" ")));

    // Cache primero: es donde el instalador deja el sistema y
    // el primer sitio donde puede quedar log persistente.
    let mut cache_mounted = is_mounted("/cache");
    if !cache_mounted {
        for dev in &cache_devs {
            if try_mount_keep(dev, "/cache", &["ext4", "f2fs"]).is_some() {
                cache_mounted = true;
                break;
            }
        }
    }
    if cache_mounted {
        flush_early_log();
        marker("cache-montada");
        if system_at("/cache") {
            log("sistema encontrado en /cache");
        }
    }
    // SD después, también para log aunque el sistema esté en cache.
    let mut sd_mounted = is_mounted("/external_sd");
    if !sd_mounted {
        for dev in &sd_devs {
            if try_mount_keep(dev, "/external_sd", &["vfat", "exfat", "ext4", "f2fs"]).is_some() {
                sd_mounted = true;
                break;
            }
        }
    }
    if sd_mounted {
        flush_early_log();
        marker("sd-montada");
    }
    let found = if system_at("/cache") {
        Some("/cache".to_string())
    } else if system_at("/external_sd") {
        Some("/external_sd".to_string())
    } else {
        None
    };
    match &found {
        Some(root) => {
            let src = format!("{root}/android2rust");
            let _ = std::fs::create_dir_all("/android2rust");
            if !is_mounted("/android2rust") {
                let rc = unsafe {
                    libc::mount(cstr(&src).as_ptr(), cstr("/android2rust").as_ptr(),
                        std::ptr::null(), libc::MS_BIND, std::ptr::null())
                };
                if rc != 0 {
                    log(&format!("bind {src} -> /android2rust falló (errno {})", unsafe { *libc::__errno_location() }));
                }
            }
            marker(&format!("02-sistema-encontrado-en-{root}"));
        }
        None => {
            log("sistema no encontrado ni en cache ni en SD externa");
            marker("02-sin-sistema");
        }
    }
    let _ = std::fs::create_dir_all(DATA_DIR);
    let _ = std::fs::create_dir_all("/android2rust/storage");
    found
}

// ---- Framebuffer fbdev ----

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct FbBitfield {
    offset: u32,
    length: u32,
    msb_right: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct FbVarScreeninfo {
    xres: u32,
    yres: u32,
    xres_virtual: u32,
    yres_virtual: u32,
    xoffset: u32,
    yoffset: u32,
    bits_per_pixel: u32,
    grayscale: u32,
    red: FbBitfield,
    green: FbBitfield,
    blue: FbBitfield,
    transp: FbBitfield,
    nonstd: u32,
    activate: u32,
    height: u32,
    width: u32,
    accel_flags: u32,
    pixclock: u32,
    left_margin: u32,
    right_margin: u32,
    upper_margin: u32,
    lower_margin: u32,
    hsync_len: u32,
    vsync_len: u32,
    sync: u32,
    vmode: u32,
    rotate: u32,
    colorspace: u32,
    reserved: [u32; 4],
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct FbFixScreeninfo {
    id: [u8; 16],
    smem_start: usize,
    smem_len: u32,
    type_: u32,
    type_aux: u32,
    visual: u32,
    xpanstep: u16,
    ypanstep: u16,
    ywrapstep: u16,
    line_length: u32,
    mmio_start: usize,
    mmio_len: u32,
    accel: u32,
    capabilities: u16,
    reserved: [u16; 2],
}

const FBIOGET_VSCREENINFO: i32 = 0x4600;
const FBIOPUT_VSCREENINFO: i32 = 0x4601;
const FBIOGET_FSCREENINFO: i32 = 0x4602;
const FBIOPAN_DISPLAY: i32 = 0x4606;
const FBIOBLANK: i32 = 0x4611;
const FB_ACTIVATE_NOW: u32 = 0;
const FB_ACTIVATE_FORCE: u32 = 128;
// MDSS (Qualcomm): escribir en la memoria del fb NO presenta el
// frame en paneles command-mode; hace falta commit explícito.
// Sin esto el v4 pintaba en RAM y la pantalla seguía negra.
// _IOW('m', 0x0e, struct msmfb_display_commit { u32 flags;
// struct fb_var_screeninfo var; }) — linux/msm_mdp.h.
const MSMFB_DISPLAY_COMMIT: i32 = 0x40a4_6d0e;
const MSMFB_COMMIT_PRESENT: u32 = 0x0000_0001;

#[repr(C)]
struct MsmfbDisplayCommit {
    flags: u32,
    var: FbVarScreeninfo,
}

struct Framebuffer {
    file: File,
    ptr: *mut u8,
    len: usize,
    width: usize,
    height: usize,
    stride: usize, // bytes por línea
    bpp: usize,
    red_off: u32,
    green_off: u32,
    blue_off: u32,
    transp_off: u32,
    transp_len: u32,
    var: FbVarScreeninfo,
    commit_ok: bool,
    commit_logged: bool,
}

impl Framebuffer {
    fn open() -> Result<Framebuffer, String> {
        // Esperar a fb0: el driver MDSS puede tardar en registrarlo.
        let mut last_err = String::new();
        for attempt in 0..25 {
            for path in ["/dev/graphics/fb0", "/dev/fb0"] {
                match Self::open_path(path) {
                    Ok(fb) => {
                        log(&format!(
                            "framebuffer {path}: {}x{} virtual {}x{} {}bpp stride {} smem {} offsets r{} g{} b{} a{}/{} rotate {} vmode {} grayscale {}",
                            fb.width, fb.height, fb.var.xres_virtual, fb.var.yres_virtual,
                            fb.bpp * 8, fb.stride, fb.len,
                            fb.red_off, fb.green_off, fb.blue_off, fb.transp_off, fb.transp_len,
                            fb.var.rotate, fb.var.vmode, fb.var.grayscale
                        ));
                        return Ok(fb);
                    }
                    Err(e) => last_err = format!("{path}: {e}"),
                }
            }
            if attempt == 0 {
                log(&format!("fb0 aún no abre ({last_err}), esperando hasta 5 s"));
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        Err(format!("sin framebuffer fbdev ({last_err}). Si el kernel solo expone DRM/KMS (/dev/dri/card0), falta el backend DRM."))
    }

    /// Presenta el frame: pan + commit MDSS. Sin commit, en
    /// panel command-mode no se ve nada aunque la RAM esté pintada.
    fn commit(&mut self) {
        let fd = self.file.as_raw_fd();
        unsafe {
            let pan_rc = libc::ioctl(fd, FBIOPAN_DISPLAY as _, &self.var);
            let pan_errno = *libc::__errno_location();
            let commit = MsmfbDisplayCommit {
                flags: MSMFB_COMMIT_PRESENT,
                var: self.var,
            };
            let rc = libc::ioctl(fd, MSMFB_DISPLAY_COMMIT as _, &commit);
            let errno = *libc::__errno_location();
            if !self.commit_logged {
                self.commit_logged = true;
                log(&format!(
                    "primer commit: FBIOPAN rc={pan_rc} errno={pan_errno}, MSMFB_DISPLAY_COMMIT rc={rc} errno={errno}"
                ));
            }
            if rc != 0 && self.commit_ok {
                self.commit_ok = false;
                log(&format!(
                    "MSMFB_DISPLAY_COMMIT falló (errno {errno}): puede que este kernel presente solo con pan/deferred-io"
                ));
            } else if rc == 0 && !self.commit_ok {
                self.commit_ok = true;
                log("MSMFB_DISPLAY_COMMIT ok");
            }
        }
    }

    /// Patrón de prueba a pantalla completa ANTES del Launcher:
    /// si se ven los colores, fb+panel+backlight funcionan y el
    /// fallo está en el arranque de apps; si no, es display.
    fn test_pattern(&mut self) {
        let colors = [0xffff_0000u32, 0xff00_ff00, 0xff00_00ff, 0xffff_ffff];
        for y in 0..self.height {
            for x in 0..self.width {
                let q = (if x >= self.width / 2 { 1 } else { 0 })
                    + (if y >= self.height / 2 { 2 } else { 0 });
                let border = x < 8 || y < 8 || x >= self.width - 8 || y >= self.height - 8;
                self.put_pixel(x, y, if border { 0xffff_ff00 } else { colors[q] });
            }
        }
        self.commit();
        log("patrón de prueba pintado (rojo/verde/azul/blanco, borde amarillo)");
    }

    fn solid(&mut self, argb: u32) {
        for y in 0..self.height {
            for x in 0..self.width {
                self.put_pixel(x, y, argb);
            }
        }
        self.commit();
    }

    fn open_path(path: &str) -> Result<Framebuffer, String> {
        let file = OpenOptions::new().read(true).write(true).open(path).map_err(|e| e.to_string())?;
        let fd = file.as_raw_fd();
        let mut var = FbVarScreeninfo::default();
        let mut fix = FbFixScreeninfo::default();
        unsafe {
            if libc::ioctl(fd, FBIOGET_VSCREENINFO as _, &mut var) != 0 {
                return Err("FBIOGET_VSCREENINFO falló".into());
            }
            if libc::ioctl(fd, FBIOGET_FSCREENINFO as _, &mut fix) != 0 {
                return Err("FBIOGET_FSCREENINFO falló".into());
            }
            // Despertar pantalla y fijar offset 0. FORCE para que
            // MDSS reaplique el modo aunque no cambie nada.
            libc::ioctl(fd, FBIOBLANK as _, 0usize);
            var.xoffset = 0;
            var.yoffset = 0;
            var.activate = FB_ACTIVATE_NOW | FB_ACTIVATE_FORCE;
            if libc::ioctl(fd, FBIOPUT_VSCREENINFO as _, &mut var) != 0 {
                log(&format!("FBIOPUT_VSCREENINFO falló (errno {})", *libc::__errno_location()));
            }
            libc::ioctl(fd, FBIOBLANK as _, 0usize);
        }
        let id = String::from_utf8_lossy(&fix.id).trim_matches('\0').trim().to_string();
        log(&format!(
            "fb fix {path}: id={id} smem_len={} type={} visual={} line_length={} accel={} capabilities={}",
            fix.smem_len, fix.type_, fix.visual, fix.line_length, fix.accel, fix.capabilities
        ));
        if var.xres == 0 || var.yres == 0 || var.bits_per_pixel == 0 {
            return Err(format!(
                "fb con modo inválido {}x{} {}bpp",
                var.xres, var.yres, var.bits_per_pixel
            ));
        }
        let bpp = (var.bits_per_pixel / 8) as usize;
        let mut stride = fix.line_length as usize;
        if stride < var.xres as usize * bpp {
            log(&format!(
                "line_length {stride} menor que ancho*bpp {}; uso ancho*bpp como stride",
                var.xres as usize * bpp
            ));
            stride = var.xres as usize * bpp;
        }
        let mut len = fix.smem_len as usize;
        let need = stride * var.yres as usize;
        if len < need {
            log(&format!("smem_len {len} menor que stride*alto {need}; mmap de {need}"));
            len = need;
        }
        let ptr = unsafe {
            libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, 0)
        };
        if ptr == libc::MAP_FAILED {
            return Err("mmap del framebuffer falló".into());
        }
        Ok(Framebuffer {
            file,
            ptr: ptr as *mut u8,
            len,
            width: var.xres as usize,
            height: var.yres as usize,
            stride,
            bpp,
            red_off: var.red.offset,
            green_off: var.green.offset,
            blue_off: var.blue.offset,
            transp_off: var.transp.offset,
            transp_len: var.transp.length,
            var,
            commit_ok: true,
            commit_logged: false,
        })
    }

    /// Pinta el framebuffer 320x480 ARGB escalado (bilineal, aspecto
    /// conservado, centrado, fondo negro) a la pantalla del M11.
    /// Devuelve (offset_x, offset_y, escala) para mapear el tacto.
    fn blit(&mut self, pixels: &[u32]) -> (f32, f32, f32) {
        let scale = (self.width as f32 / WIDTH as f32).min(self.height as f32 / HEIGHT as f32);
        let dw = (WIDTH as f32 * scale) as usize;
        let dh = (HEIGHT as f32 * scale) as usize;
        let ox = (self.width - dw) / 2;
        let oy = (self.height - dh) / 2;
        for y in 0..self.height {
            for x in 0..self.width {
                let argb = if x >= ox && x < ox + dw && y >= oy && y < oy + dh {
                    let sx = (x - ox) as f32 / scale;
                    let sy = (y - oy) as f32 / scale;
                    sample_bilinear(pixels, sx, sy)
                } else {
                    0xff00_0000
                };
                self.put_pixel(x, y, argb);
            }
        }
        self.commit();
        (ox as f32, oy as f32, scale)
    }

    fn put_pixel(&mut self, x: usize, y: usize, argb: u32) {
        let r = (argb >> 16) & 0xff;
        let g = (argb >> 8) & 0xff;
        let b = argb & 0xff;
        let off = y * self.stride + x * self.bpp;
        if off + self.bpp > self.len {
            return;
        }
        unsafe {
            let p = self.ptr.add(off);
            if self.bpp == 4 {
                // Alpha según el bitfield real (en MDSS suele ser
                // offset 24 len 8; si len=0, sin alpha). El v4
                // forzaba 0xff000000 siempre.
                let alpha = if self.transp_len > 0 {
                    ((0xffu32 >> (8 - self.transp_len.min(8))) << self.transp_off) as u32
                } else {
                    0
                };
                let v = (r << self.red_off) | (g << self.green_off) | (b << self.blue_off) | alpha;
                (p as *mut u32).write_volatile(v);
            } else if self.bpp == 2 {
                let v = (((r >> 3) << 11) | ((g >> 2) << 5) | (b >> 3)) as u16;
                (p as *mut u16).write_volatile(v);
            }
        }
    }
}

fn sample_bilinear(pixels: &[u32], sx: f32, sy: f32) -> u32 {
    let x0 = sx.floor().clamp(0.0, (WIDTH - 1) as f32) as usize;
    let y0 = sy.floor().clamp(0.0, (HEIGHT - 1) as f32) as usize;
    let x1 = (x0 + 1).min(WIDTH - 1);
    let y1 = (y0 + 1).min(HEIGHT - 1);
    let fx = (sx - x0 as f32).clamp(0.0, 1.0);
    let fy = (sy - y0 as f32).clamp(0.0, 1.0);
    let mut out = 0xff00_0000u32;
    for shift in [16, 8, 0] {
        let c = |x: usize, y: usize| ((pixels[y * WIDTH + x] >> shift) & 0xff) as f32;
        let v = c(x0, y0) * (1.0 - fx) * (1.0 - fy)
            + c(x1, y0) * fx * (1.0 - fy)
            + c(x0, y1) * (1.0 - fx) * fy
            + c(x1, y1) * fx * fy;
        out |= (v.round() as u32) << shift;
    }
    out
}

// ---- Táctil evdev ----

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct InputEvent {
    sec: i64,
    usec: i64,
    type_: u16,
    code: u16,
    value: i32,
}

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_ABS: u16 = 3;
const ABS_X: u16 = 0;
const ABS_Y: u16 = 1;
const ABS_MT_POSITION_X: u16 = 0x35;
const ABS_MT_POSITION_Y: u16 = 0x36;
const ABS_MT_TRACKING_ID: u16 = 0x39;
const BTN_TOUCH: u16 = 0x14a;
const KEY_BACK: u16 = 158;
const KEY_HOME: u16 = 172;

struct Touch {
    files: Vec<File>,
    x: i32,
    y: i32,
    down: bool,
    max_x: i32,
    max_y: i32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct InputAbsinfo {
    value: i32,
    minimum: i32,
    maximum: i32,
    fuzz: i32,
    flat: i32,
    resolution: i32,
}

fn eviocgabs(code: u16) -> i32 {
    // _IOR('E', 0x40 + code, struct input_absinfo)
    (0x8000_0000u32 | ((std::mem::size_of::<InputAbsinfo>() as u32) << 16) | (0x45 << 8) | (0x40 + code as u32)) as i32
}

impl Touch {
    fn open() -> Touch {
        let mut files = Vec::new();
        let (mut max_x, mut max_y) = (719, 1559);
        for i in 0..16 {
            let path = format!("/dev/input/event{i}");
            if let Ok(f) = OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&path) {
                let fd = f.as_raw_fd();
                let mut info = InputAbsinfo::default();
                let has_mt = unsafe { libc::ioctl(fd, eviocgabs(ABS_MT_POSITION_X) as _, &mut info) } == 0 && info.maximum > 0;
                if has_mt {
                    max_x = info.maximum;
                    let mut info_y = InputAbsinfo::default();
                    if unsafe { libc::ioctl(fd, eviocgabs(ABS_MT_POSITION_Y) as _, &mut info_y) } == 0 && info_y.maximum > 0 {
                        max_y = info_y.maximum;
                    }
                    log(&format!("táctil evdev {path}: rango {max_x}x{max_y}"));
                }
                // No bloquear: el bucle principal hace poll.
                unsafe { libc::fcntl(fd, libc::F_SETFL, libc::O_NONBLOCK) };
                files.push(f);
            }
        }
        if files.is_empty() {
            log("sin dispositivos evdev: el sistema pinta pero no recibe tacto");
        }
        Touch { files, x: 0, y: 0, down: false, max_x, max_y }
    }

    /// Devuelve eventos (tipo, x_pantalla, y_pantalla): 0=down,1=up,2=back,3=home.
    fn poll(&mut self, fb_w: usize, fb_h: usize) -> Vec<(i32, f32, f32)> {
        let mut out = Vec::new();
        let (max_x, max_y) = (self.max_x, self.max_y);
        let (mut cur_x, mut cur_y, mut down) = (self.x, self.y, self.down);
        let mut buf = [0u8; std::mem::size_of::<InputEvent>() * 32];
        for f in &mut self.files {
            loop {
                match f.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let count = n / std::mem::size_of::<InputEvent>();
                        for i in 0..count {
                            let ev: InputEvent = unsafe { std::ptr::read_unaligned(buf.as_ptr().add(i * std::mem::size_of::<InputEvent>()) as *const InputEvent) };
                            match (ev.type_, ev.code) {
                                (EV_ABS, ABS_MT_POSITION_X) | (EV_ABS, ABS_X) => cur_x = ev.value,
                                (EV_ABS, ABS_MT_POSITION_Y) | (EV_ABS, ABS_Y) => cur_y = ev.value,
                                (EV_ABS, ABS_MT_TRACKING_ID) => {
                                    if ev.value >= 0 && !down {
                                        down = true;
                                        out.push((0, cur_x as f32 * fb_w as f32 / (max_x + 1) as f32, cur_y as f32 * fb_h as f32 / (max_y + 1) as f32));
                                    } else if ev.value < 0 && down {
                                        down = false;
                                        out.push((1, cur_x as f32 * fb_w as f32 / (max_x + 1) as f32, cur_y as f32 * fb_h as f32 / (max_y + 1) as f32));
                                    }
                                }
                                (EV_KEY, BTN_TOUCH) => {
                                    if ev.value == 1 && !down {
                                        down = true;
                                        out.push((0, cur_x as f32 * fb_w as f32 / (max_x + 1) as f32, cur_y as f32 * fb_h as f32 / (max_y + 1) as f32));
                                    } else if ev.value == 0 && down {
                                        down = false;
                                        out.push((1, cur_x as f32 * fb_w as f32 / (max_x + 1) as f32, cur_y as f32 * fb_h as f32 / (max_y + 1) as f32));
                                    }
                                }
                                (EV_KEY, KEY_BACK) if ev.value == 1 => out.push((2, 0.0, 0.0)),
                                (EV_KEY, KEY_HOME) if ev.value == 1 => out.push((3, 0.0, 0.0)),
                                (EV_SYN, _) => {}
                                _ => {}
                            }
                        }
                        if n < buf.len() {
                            break;
                        }
                    }
                }
            }
        }
        self.x = cur_x; self.y = cur_y; self.down = down;
        out
    }

    fn sx(&self, fb_w: usize) -> f32 {
        if self.max_x > 0 { self.x as f32 * fb_w as f32 / (self.max_x + 1) as f32 } else { self.x as f32 }
    }
    fn sy(&self, fb_h: usize) -> f32 {
        if self.max_y > 0 { self.y as f32 * fb_h as f32 / (self.max_y + 1) as f32 } else { self.y as f32 }
    }
}

// ---- Arranque del sistema (Launcher Froyo + corpus) ----

fn register(vm: &mut Vm, apk: &Apk) {
    let label = apk
        .manifest
        .application_label
        .clone()
        .and_then(|label| {
            label
                .strip_prefix("@0x")
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .and_then(|id| apk.resolve_string(id))
                .or(Some(label))
        })
        .unwrap_or_else(|| apk.manifest.package.clone());
    vm.install_package(InstalledPackage {
        package: apk.manifest.package.clone(),
        label,
        icon: apk.icon_image(),
        launcher_activity: apk.manifest.launcher_activity().map(|a| apk.manifest.qualified(a)),
        home_activity: apk.manifest.home_activity().map(|a| apk.manifest.qualified(a)),
        widget_providers: apk.widget_providers(),
    });
}

fn boot() -> Result<Vm, String> {
    let apps_dir = PathBuf::from(SYSTEM_DIR).join("apps");
    let launcher_path = apps_dir.join("launcher2.apk");
    let launcher_bytes = std::fs::read(&launcher_path)
        .map_err(|e| format!("leyendo {}: {e}. El paquete del sistema debe estar en {SYSTEM_DIR}/apps/", launcher_path.display()))?;
    let apk = Apk::open(&launcher_bytes).map_err(|e| format!("abriendo Launcher2: {e}"))?;
    let activity = apk.manifest.entry_activity().ok_or("Launcher2 sin activity de entrada")?;
    let qualified = apk.manifest.qualified(activity);
    let descriptor = format!("L{};", qualified.replace('.', "/"));
    let app_descriptor = apk
        .manifest
        .qualified_application()
        .map(|q| format!("L{};", q.replace('.', "/")))
        .unwrap_or_else(|| "Landroid/app/Application;".to_string());
    let package = apk.manifest.package.clone();
    let resources = ApkResources::from_apk(&apk);
    let icon = apk.icon_image();
    let launcher_activity = apk.manifest.launcher_activity().map(|a| apk.manifest.qualified(a));
    let home_activity = apk.manifest.home_activity().map(|a| apk.manifest.qualified(a));
    let widget_providers = apk.widget_providers();
    let mut vm = Vm::new(apk.dex);
    vm.set_package_name(&package);
    vm.set_data_dir(PathBuf::from(DATA_DIR));
    vm.set_storage_dir(PathBuf::from(SYSTEM_DIR).join("storage"));
    vm.install_package(InstalledPackage {
        package: package.clone(),
        label: "Launcher".to_string(),
        icon,
        launcher_activity,
        home_activity,
        widget_providers,
    });
    if let Ok(entries) = std::fs::read_dir(&apps_dir) {
        let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            if path.extension().map(|e| e == "apk").unwrap_or(false)
                && path.file_name().map(|n| n != "launcher2.apk").unwrap_or(false)
            {
                match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| Apk::open(&b).map_err(|e| e.to_string())) {
                    Ok(other) => {
                        log(&format!("instalado: {} ({})", other.manifest.package, path.file_name().unwrap().to_string_lossy()));
                        register(&mut vm, &other);
                    }
                    Err(e) => log(&format!("no se pudo instalar {}: {e}", path.display())),
                }
            }
        }
    }
    vm.set_resource_provider(Box::new(resources));
    vm.set_status_bar(true);
    vm.set_window_title("");
    let describe = |vm: &Vm, e: &android2_vm::VmError| match e {
        android2_vm::VmError::UncaughtException(h) => format!("excepción no capturada {}", vm.describe_exception(*h)),
        other => format!("{other:?}"),
    };
    let app = vm.alloc_object(&app_descriptor).map_err(|e| describe(&vm, &e))?;
    vm.call_instance(app, "<init>", "()V", &[app]).map_err(|e| describe(&vm, &e))?;
    vm.call_instance(app, "attachBaseContext", "(Landroid/content/Context;)V", &[app, app]).map_err(|e| describe(&vm, &e))?;
    vm.call_instance(app, "onCreate", "()V", &[app]).map_err(|e| describe(&vm, &e))?;
    let act = vm.alloc_object(&descriptor).map_err(|e| describe(&vm, &e))?;
    vm.call_instance(act, "<init>", "()V", &[act]).map_err(|e| describe(&vm, &e))?;
    vm.call_instance(act, "attachBaseContext", "(Landroid/content/Context;)V", &[act, app]).map_err(|e| describe(&vm, &e))?;
    let bundle = vm.alloc_object("Landroid/os/Bundle;").map_err(|e| describe(&vm, &e))?;
    vm.call_instance(bundle, "<init>", "()V", &[bundle]).map_err(|e| describe(&vm, &e))?;
    vm.call_instance(act, "onCreate", "(Landroid/os/Bundle;)V", &[act, bundle]).map_err(|e| describe(&vm, &e))?;
    vm.call_instance(act, "onStart", "()V", &[act]).map_err(|e| describe(&vm, &e))?;
    vm.call_instance(act, "onResume", "()V", &[act]).map_err(|e| describe(&vm, &e))?;
    let _ = vm.refresh_adapters();
    log("Launcher Froyo 2.2 arrancado en el Galaxy M11");
    Ok(vm)
}

fn error_framebuffer(msg: &str) -> Vec<u32> {
    use ab_glyph::{Font, FontArc, PxScale, ScaleFont};
    let mut px = vec![0xffff_ffffu32; WIDTH * HEIGHT];
    for y in 0..44 {
        for x in 0..WIDTH {
            px[y * WIDTH + x] = 0xffb0_0020;
        }
    }
    let Ok(font) = FontArc::try_from_slice(include_bytes!("../../vm/assets/fonts/DroidSans.ttf")) else {
        return px;
    };
    let mut draw = |text: &str, x0: f32, y0: f32, size: f32, color: u32, px: &mut Vec<u32>| {
        let scaled = font.as_scaled(PxScale::from(size));
        let mut cx = x0;
        for ch in text.chars() {
            let glyph = scaled.scaled_glyph(ch);
            let advance = scaled.h_advance(glyph.id);
            if let Some(outlined) = font.outline_glyph(glyph) {
                let bounds = outlined.px_bounds();
                outlined.draw(|gx, gy, cov| {
                    let x = (cx + bounds.min.x) as i32 + gx as i32;
                    let y = (y0 + bounds.min.y) as i32 + gy as i32;
                    if x >= 0 && (x as usize) < WIDTH && y >= 0 && (y as usize) < HEIGHT && cov > 0.3 {
                        px[y as usize * WIDTH + x as usize] = color;
                    }
                });
            }
            cx += advance;
        }
    };
    draw("Android2Rust M11: error", 12.0, 8.0, 20.0, 0xffff_ffff, &mut px);
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in msg.split_whitespace() {
        if cur.len() + word.len() > 34 && !cur.is_empty() {
            lines.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    for (i, line) in lines.iter().take(18).enumerate() {
        draw(line, 12.0, 60.0 + i as f32 * 20.0, 15.0, 0xff11_1111, &mut px);
    }
    draw("Log en /android2rust/init.log", 12.0, 440.0, 15.0, 0xff55_5555, &mut px);
    px
}

fn reap_zombies() {
    unsafe {
        let mut status = 0;
        while libc::waitpid(-1, &mut status, libc::WNOHANG) > 0 {}
    }
}

fn console_banner() {
    for path in ["/dev/tty0", "/dev/console"] {
        if let Ok(mut f) = OpenOptions::new().write(true).open(path) {
            let _ = f.write_all(b"\nandroid2-rust init v9 Galaxy M11\n");
            log(&format!("banner escrito en {path}"));
        }
    }
}

fn run() {
    log("android2-rust init v9 para Galaxy M11 SM-M115F (PID 1 vivo)");
    basic_mounts();
    set_led(true);
    console_banner();
    // Watchdog alimentado por hilo independiente: aunque una
    // etapa se atasque, el SoC no reinicia en bucle.
    let mut watchdog = open_watchdog();
    if let Some(mut wd) = watchdog.take() {
        std::thread::spawn(move || loop {
            let _ = wd.write_all(b"\0");
            std::thread::sleep(Duration::from_secs(2));
        });
    }
    // Pantalla ANTES que almacenamiento: en v8 el init vibró 3
    // veces y se quedó en el logo sin stage.txt ni log, atascado
    // en early_mounts (mount sin timeout) antes de abrir fb0.
    // Ahora: fb0 temprano, vibración 1 y colores; el
    // almacenamiento se busca en un hilo con timeout global
    // mientras se repinta el patrón y se alimenta el watchdog.
    wake_display();
    let mut fb = match Framebuffer::open() {
        Ok(fb) => fb,
        Err(e) => {
            log(&format!("ERROR framebuffer: {e}"));
            vibrate(900);
            // Sin pantalla, al menos buscar almacenamiento para
            // dejar log persistente, reintentando sin colgarse.
            loop {
                let _ = discover_storage();
                marker("ERROR-sin-framebuffer");
                diagnostics();
                wake_display();
                set_led(true);
                reap_zombies();
                std::thread::sleep(Duration::from_secs(5));
                set_led(false);
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    };
    marker("01-framebuffer-abierto");
    wake_display();
    vibrate_pattern(1);
    marker("02-patron-colores");
    fb.test_pattern();

    // Almacenamiento en hilo: timeout global de 30 s por
    // intento; si vence, se pinta error y se reintenta. Nunca
    // logo Samsung eterno sin pista.
    let mut attempt = 0u32;
    let found_root = loop {
        attempt += 1;
        let (tx, rx) = std::sync::mpsc::channel::<Option<String>>();
        std::thread::spawn(move || {
            let _ = tx.send(discover_storage());
        });
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        let mut tick = 0u32;
        let result = loop {
            match rx.recv_timeout(Duration::from_millis(500)) {
                Ok(found) => break Some(found),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    tick += 1;
                    wake_display();
                    if tick % 2 == 0 {
                        fb.test_pattern();
                    } else {
                        fb.solid(0xff00_ffff);
                    }
                    reap_zombies();
                    if std::time::Instant::now() >= deadline {
                        break None;
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break Some(None),
            }
        };
        match result {
            Some(Some(root)) => break root,
            Some(None) => {
                log(&format!("intento {attempt}: sistema no encontrado; pinto error y reintento en 10 s"));
                marker("ERROR-sin-sistema-reintentando");
                vibrate(900);
                let px = error_framebuffer(
                    "Sistema no encontrado en cache ni SD. Log en external_sd/android2rust-init.log. Reintentando...",
                );
                for _ in 0..10 {
                    fb.blit(&px);
                    wake_display();
                    reap_zombies();
                    std::thread::sleep(Duration::from_secs(1));
                }
            }
            None => {
                log(&format!("intento {attempt}: almacenamiento no respondió en 30 s; pinto error y reintento"));
                marker("ERROR-almacenamiento-timeout-reintentando");
                vibrate(900);
                let px = error_framebuffer(
                    "Cache/SD no responden (timeout). Log en external_sd/android2rust-init.log. Reintentando...",
                );
                for _ in 0..10 {
                    fb.blit(&px);
                    wake_display();
                    reap_zombies();
                    std::thread::sleep(Duration::from_secs(1));
                }
            }
        }
    };
    log(&format!("sistema listo desde {found_root}"));
    marker("03-sistema-encontrado");
    vibrate_pattern(2);
    diagnostics();
    // Colores sólidos breves tras encontrar sistema, antes de
    // cargar apps: separa fallo de display de fallo de apps.
    for color in [0xffff_0000u32, 0xff00_ff00, 0xff00_00ff] {
        wake_display();
        fb.solid(color);
        std::thread::sleep(Duration::from_millis(700));
        fb.commit();
    }
    marker("04-cargando-launcher");
    let mut touch = Touch::open();
    let mut vm = match boot() {
        Ok(vm) => vm,
        Err(e) => {
            marker("ERROR-arranque-launcher");
            log(&format!("ERROR arranque: {e}"));
            diagnostics();
            vibrate(900);
            let px = error_framebuffer(&e);
            loop {
                fb.blit(&px);
                wake_display();
                reap_zombies();
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    };
    marker("06-launcher-arrancado");
    vibrate_pattern(3);
    let mut press: Option<(f32, f32)> = None;
    let mut view_rect = (0.0f32, 0.0f32, 1.0f32);
    let mut frames: u64 = 0;
    let mut none_frames: u64 = 0;
    loop {
        reap_zombies();
        pet_watchdog(&mut watchdog);
        for (kind, x, y) in touch.poll(fb.width, fb.height) {
            let (ox, oy, scale) = view_rect;
            let sx = (x - ox) / scale;
            let sy = (y - oy) / scale;
            match kind {
                0 => press = Some((sx, sy)),
                1 => {
                    if let Some((px, py)) = press.take() {
                        if vm.swipe_vertical(py as i32, sy as i32) {
                            log("cortina conmutada");
                        } else {
                            match vm.click_at(px as i32, py as i32) {
                                Ok(Some(what)) => log(&format!("click: {what}")),
                                Ok(None) => {}
                                Err(e) => log(&format!("click bloqueado: {e:?}")),
                            }
                        }
                        let _ = vm.refresh_adapters();
                    }
                }
                2 => match vm.press_back() {
                    Ok(what) => log(&format!("atrás: {what}")),
                    Err(e) => log(&format!("atrás bloqueado: {e:?}")),
                },
                _ => {}
            }
        }
        match vm.render_gui(WIDTH, HEIGHT) {
            Some(frame) => {
                view_rect = fb.blit(&frame.pixels);
                frames += 1;
                if frames == 1 {
                    marker("07-primer-frame-launcher");
                    log("primer frame del Launcher presentado en pantalla");
                }
            }
            None => {
                // Sin content view el v4 no pintaba nada: negro
                // eterno sin pista. Ahora página de diagnóstico.
                none_frames += 1;
                if none_frames == 1 || none_frames % 300 == 0 {
                    log(&format!("render_gui sin content view ({none_frames} veces): pintando diagnóstico"));
                    let px = error_framebuffer(
                        "Launcher arrancó pero no hay content view (setContentView no llegó). Log en cache/android2rust/init.log",
                    );
                    fb.blit(&px);
                }
            }
        }
        if frames > 0 && frames % 900 == 0 {
            log(&format!("latido: {frames} frames presentados"));
        }
        std::thread::sleep(Duration::from_millis(33));
    }
}

/// Primera señal inconfundible (v8): antes de crear hilos y antes
/// de esperar/montar almacenamiento. Con v4-v7 no hubo log ni
/// stage.txt ni vibración: o el init nunca corrió (skip_initramfs
/// de system-as-root legacy, que el instalador v8 parchea en el
/// kernel) o se bloqueó antes de la primera vibración, que iba
/// tras early_mounts con su espera de hasta 10 s a cache. Ahora
/// lo primero es montar proc/sys/dev y vibrar 3 veces: si vibra,
/// el init corre y el fallo está después.
fn first_signal() {
    unsafe { libc::fcntl(1, libc::F_SETFL, libc::O_NONBLOCK) };
    mount("proc", "/proc", "proc");
    mount("sysfs", "/sys", "sysfs");
    mount("devtmpfs", "/dev", "devtmpfs");
    log("android2-rust init v9: PRIMERA SEÑAL, PID 1 vivo, vibrando 3 veces");
    set_led(true);
    vibrate_pattern(3);
}

fn main() {
    first_signal();
    std::panic::set_hook(Box::new(|info| {
        log(&format!("PANIC hook: {info}"));
    }));
    // Pila grande: el intérprete Dalvik recursa por llamada Java.
    let child = std::thread::Builder::new()
        .name("android2-system".into())
        .stack_size(64 * 1024 * 1024)
        .spawn(|| {
            if let Err(payload) = std::panic::catch_unwind(run) {
                let msg = payload
                    .downcast_ref::<&str>()
                    .map(|s| s.to_string())
                    .or_else(|| payload.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "panic sin mensaje".into());
                log(&format!("PANIC: {msg}"));
            }
        });
    match child {
        Ok(handle) => {
            let _ = handle.join();
        }
        Err(e) => {
            log(&format!("no se pudo crear hilo del sistema: {e}; ejecuto en el hilo principal"));
            if let Err(payload) = std::panic::catch_unwind(run) {
                log(&format!("PANIC en hilo principal: {:?}", payload.downcast_ref::<&str>()));
            }
        }
    }
    // PID 1 no debe morir: si el hilo acabó, quedarse vivo.
    loop {
        reap_zombies();
        std::thread::sleep(Duration::from_secs(5));
    }
}
