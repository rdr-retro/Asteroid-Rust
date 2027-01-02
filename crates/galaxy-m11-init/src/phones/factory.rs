//! El sistema que el fabricante dejó en el teléfono, en una raíz aparte con sus
//! propios `/dev` y `/data` en memoria: de ahí salen los controladores de la
//! cámara y de la GPU. Solo se lee.
use std::fs;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command};
use std::sync::Mutex;

pub(super) const ROOT: &str = "/tmp/fabrica";

/// La prepara quien llegue primero.
pub(super) fn root(system: &str) -> io::Result<()> {
    static DONE: Mutex<bool> = Mutex::new(false);
    let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
    if *done { return Ok(()); }
    let at = |p: &str| format!("{ROOT}/{p}");
    fs::create_dir_all(ROOT)?;
    // El sonido ya suele tenerla montada en `/system`.
    if crate::is_mounted("/system") { mount("/system", &at("system"), "", libc::MS_BIND)?; }
    else { mount(&crate::ensure_block_node(system), &at("system"), "ext4", libc::MS_RDONLY | libc::MS_NOATIME | libc::MS_NODEV)?; }
    mount("tmpfs", &at("dev"), "tmpfs", 0)?;
    mount("tmpfs", &at("data"), "tmpfs", 0)?;
    mount("proc", &at("proc"), "proc", 0)?;
    mount("sysfs", &at("sys"), "sysfs", 0)?;
    fs::create_dir_all(at("tmp"))?;
    let _ = std::os::unix::fs::symlink("/system/vendor", at("vendor"));
    crate::log_sync(&format!("fábrica: dispositivos: {}", nodes()));
    *done = true;
    Ok(())
}

fn mount(from: &str, to: &str, kind: &str, flags: libc::c_ulong) -> io::Result<()> {
    fs::create_dir_all(to)?;
    if crate::is_mounted(to) { return Ok(()); }
    let (f, t, k) = (crate::cstr(from), crate::cstr(to), crate::cstr(kind));
    // SAFETY: cadenas acabadas en cero y sin opciones.
    if unsafe { libc::mount(f.as_ptr(), t.as_ptr(), k.as_ptr(), flags, std::ptr::null()) } != 0 { return Err(io::Error::other(format!("montar {to}: {}", io::Error::last_os_error()))); }
    Ok(())
}

/// Los dispositivos que usan esos controladores, con el nombre y número que dice el núcleo.
fn nodes() -> String {
    let wanted = ["video", "config", "media", "v4l-subdev", "msm_camera/", "ion", "kgsl", "gemini", "mercury", "rawchip", "msm_rotator", "fb", "ashmem", "null", "zero", "urandom"];
    let mut made = Vec::new();
    for e in fs::read_dir("/sys/dev/char").into_iter().flatten().flatten() {
        let text = fs::read_to_string(e.path().join("uevent")).unwrap_or_default();
        let get = |k: &str| text.lines().find_map(|l| l.strip_prefix(k)).map(str::to_string);
        let (Some(name), Some(major), Some(minor)) = (get("DEVNAME="), get("MAJOR=").and_then(|v| v.parse().ok()), get("MINOR=").and_then(|v| v.parse().ok())) else { continue };
        if !wanted.iter().any(|w| name.starts_with(w)) { continue; }
        // El núcleo de HTC los nombra sin su carpeta.
        let name = if name.starts_with("config") { format!("msm_camera/{name}") } else { name };
        let name = if name.starts_with("fb") { format!("graphics/{name}") } else { name };
        let path = format!("{ROOT}/dev/{name}");
        if let Some(dir) = Path::new(&path).parent() { let _ = fs::create_dir_all(dir); }
        // SAFETY: cadena acabada en cero.
        if unsafe { libc::mknod(crate::cstr(&path).as_ptr(), libc::S_IFCHR | 0o666, libc::makedev(major, minor)) } == 0 { made.push(name); }
    }
    made.join(" ")
}

/// Un programa dentro de la raíz aparte.
pub(super) fn inside(program: &str) -> Command {
    let mut c = Command::new(program);
    c.env_clear().env("ANDROID_ROOT", "/system").env("ANDROID_DATA", "/data").env("LD_LIBRARY_PATH", "/vendor/lib:/system/lib").env("TZ", asteroid_vm::tz_value())
        // Lo que se cierren entre ellos no puede alcanzar a ASTEROID.
        .process_group(0);
    if Path::new(ROOT).join("tmp/chivato.so").exists() { c.env("LD_PRELOAD", "/tmp/chivato.so"); }
    let root = crate::cstr(ROOT);
    // SAFETY: entre fork y exec solo hay llamadas al núcleo.
    unsafe { c.pre_exec(move || if libc::chroot(root.as_ptr()) == 0 && libc::chdir(c"/".as_ptr()) == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }); }
    c
}

/// Si falta memoria, que caiga este y no ASTEROID.
pub(super) fn spare(c: &Child, score: i32) { let _ = fs::write(format!("/proc/{}/oom_score_adj", c.id()), score.to_string()); }

