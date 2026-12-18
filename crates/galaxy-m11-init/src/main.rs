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
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};
use std::time::Duration;

use android2_apk::layout::ApkResources;
use android2_apk::Apk;
use android2_vm::{InstalledPackage, Vm};

const WIDTH: usize = 320;
const HEIGHT: usize = 480;
const SYSTEM_DIR: &str = "/android2rust";
const DATA_DIR: &str = "/android2rust/data";

fn log(msg: &str) {
    let line = format!("[android2rust-init] {msg}\n");
    let _ = std::io::stdout().write_all(line.as_bytes());
    if let Ok(mut f) = OpenOptions::new().write(true).open("/dev/kmsg") {
        let _ = f.write_all(line.as_bytes());
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open("/android2rust/init.log") {
        let _ = f.write_all(line.as_bytes());
    }
}

fn cstr(s: &str) -> CString {
    CString::new(s).unwrap()
}

fn mount(source: &str, target: &str, fstype: &str) -> bool {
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

/// ¿Está el sistema instalado bajo este directorio?
fn system_at(dir: &str) -> bool {
    Path::new(dir).join("android2rust/apps/launcher2.apk").exists()
}

/// Monta `dev` en `target` probando los fstype posibles y devuelve
/// true si ahí dentro está el sistema. Cache Samsung puede ser
/// ext4 o f2fs según firmware; la SD externa, vfat o exfat.
fn try_system_mount(dev: &str, target: &str) -> bool {
    if system_at(target) {
        return true;
    }
    for fstype in ["ext4", "f2fs", "vfat", "exfat"] {
        if mount(dev, target, fstype) {
            if system_at(target) {
                log(&format!("sistema encontrado en {dev} ({fstype}) montado en {target}"));
                return true;
            }
            unsafe { libc::umount(cstr(target).as_ptr()) };
        }
    }
    false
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

fn early_mounts() {
    mount("proc", "/proc", "proc");
    mount("sysfs", "/sys", "sysfs");
    mount("devtmpfs", "/dev", "devtmpfs");
    mount("devpts", "/dev/pts", "devpts");
    mount("tmpfs", "/tmp", "tmpfs");
    // Nodos por si devtmpfs no los creó (fb major 29, input major 13).
    mknod("/dev/graphics/fb0", libc::S_IFCHR | 0o660, 29, 0);
    mknod("/dev/fb0", libc::S_IFCHR | 0o660, 29, 0);
    for i in 0..16 {
        mknod(&format!("/dev/input/event{i}"), libc::S_IFCHR | 0o660, 13, 64 + i);
    }
    mknod("/dev/console", libc::S_IFCHR | 0o620, 5, 1);
    mknod("/dev/kmsg", libc::S_IFCHR | 0o620, 1, 11);
    // Sistema instalado por el zip TWRP v3: primero en /cache
    // (sin cifrar, a diferencia de /data con FBE) y, si cache no
    // montó en TWRP, en la SD externa (/external_sd/android2rust).
    // Ojo: acabamos de montar devtmpfs encima de /dev, y los enlaces
    // /dev/block/by-name/* los crea el init de Android, no el kernel:
    // no existen aquí. Las particiones se buscan en sysfs.
    let mut cache_devs: Vec<String> = vec![
        "/dev/block/by-name/cache".into(),
        "/dev/block/bootdevice/by-name/cache".into(),
    ];
    let mut sd_devs: Vec<String> = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/sys/class/block") {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let uevent = std::fs::read_to_string(e.path().join("uevent")).unwrap_or_default();
            if uevent.lines().any(|l| l.trim() == "PARTNAME=cache") {
                cache_devs.push(format!("/dev/{name}"));
            }
            // SD externa: particiones mmcblk1p* (la interna es
            // mmcblk0) o sd* si el lector va por USB/SCSI.
            if (name.starts_with("mmcblk1p") || (name.starts_with("sd") && name.len() > 3 && name[3..].chars().all(|c| c.is_ascii_digit())))
                && uevent.contains("DEVTYPE=partition")
            {
                sd_devs.push(format!("/dev/{name}"));
            }
        }
    }
    sd_devs.sort();
    let mut found: Option<String> = None; // directorio raíz con android2rust/
    for dev in &cache_devs {
        if Path::new(dev).exists() && try_system_mount(dev, "/cache") {
            found = Some("/cache".into());
            break;
        }
    }
    if found.is_none() {
        for dev in &sd_devs {
            if Path::new(dev).exists() && try_system_mount(dev, "/external_sd") {
                found = Some("/external_sd".into());
                break;
            }
        }
    }
    match &found {
        Some(root) => {
            let src = format!("{root}/android2rust");
            let _ = std::fs::create_dir_all("/android2rust");
            let rc = unsafe {
                libc::mount(cstr(&src).as_ptr(), cstr("/android2rust").as_ptr(),
                    std::ptr::null(), libc::MS_BIND, std::ptr::null())
            };
            if rc != 0 {
                log(&format!("bind {src} -> /android2rust falló (errno {})", unsafe { *libc::__errno_location() }));
            }
        }
        None => log("sistema no encontrado ni en cache ni en SD externa: ¿zip v3 instalado?"),
    }
    let _ = std::fs::create_dir_all(DATA_DIR);
    let _ = std::fs::create_dir_all("/android2rust/storage");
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
const FBIOBLANK: i32 = 0x4611;
const FB_ACTIVATE_NOW: u32 = 0;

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
}

impl Framebuffer {
    fn open() -> Result<Framebuffer, String> {
        let mut last_err = String::new();
        for path in ["/dev/graphics/fb0", "/dev/fb0"] {
            match Self::open_path(path) {
                Ok(fb) => {
                    log(&format!("framebuffer {path}: {}x{} {}bpp stride {}", fb.width, fb.height, fb.bpp * 8, fb.stride));
                    return Ok(fb);
                }
                Err(e) => last_err = format!("{path}: {e}"),
            }
        }
        Err(format!("sin framebuffer fbdev ({last_err}). Si el kernel solo expone DRM/KMS (/dev/dri/card0), falta el backend DRM."))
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
            // Despertar pantalla y fijar offset 0.
            libc::ioctl(fd, FBIOBLANK as _, 0usize);
            var.xoffset = 0;
            var.yoffset = 0;
            var.activate = FB_ACTIVATE_NOW;
            libc::ioctl(fd, FBIOPUT_VSCREENINFO as _, &mut var);
        }
        let len = fix.smem_len as usize;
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
            stride: fix.line_length as usize,
            bpp: (var.bits_per_pixel / 8) as usize,
            red_off: var.red.offset,
            green_off: var.green.offset,
            blue_off: var.blue.offset,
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
                let v = (r << self.red_off) | (g << self.green_off) | (b << self.blue_off) | 0xff00_0000;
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
            if let Ok(f) = OpenOptions::new().read(true).open(&path) {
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

fn run() {
    early_mounts();
    log("android2-rust init para Galaxy M11 SM-M115F");
    let mut fb = match Framebuffer::open() {
        Ok(fb) => fb,
        Err(e) => {
            log(&format!("ERROR framebuffer: {e}"));
            loop {
                reap_zombies();
                std::thread::sleep(Duration::from_secs(5));
            }
        }
    };
    let mut touch = Touch::open();
    let mut vm = match boot() {
        Ok(vm) => vm,
        Err(e) => {
            log(&format!("ERROR arranque: {e}"));
            let px = error_framebuffer(&e);
            loop {
                fb.blit(&px);
                reap_zombies();
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    };
    let mut press: Option<(f32, f32)> = None;
    let mut view_rect = (0.0f32, 0.0f32, 1.0f32);
    loop {
        reap_zombies();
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
        if let Some(frame) = vm.render_gui(WIDTH, HEIGHT) {
            view_rect = fb.blit(&frame.pixels);
        }
        std::thread::sleep(Duration::from_millis(33));
    }
}

fn main() {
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
        Err(e) => log(&format!("no se pudo crear hilo del sistema: {e}")),
    }
    // PID 1 no debe morir: si el hilo acabó, quedarse vivo.
    loop {
        reap_zombies();
        std::thread::sleep(Duration::from_secs(5));
    }
}
