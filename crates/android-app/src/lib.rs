//! Android2Rust host app: a modern-Android NativeActivity that boots
//! the Android 2 Rust port inside the phone. Opening the APK enters
//! the real Launcher2 desktop (white classic status bar on top,
//! all-apps handle, corpus apps registered in the port's
//! PackageManager), rendered by the port's software Canvas into the
//! phone window; touches are dispatched to the port as clicks/swipes.
//!
//! Honest scope: what runs on the phone is the port itself (Dalvik
//! VM + framework + GUI in Rust) executing the original Launcher2
//! 2.3.7 APK (deodexed from the official API 10 SDK system image) plus the
//! bundled corpus APKs (Music 2.3.3, notPipe 0.3.0). ES File
//! Explorer is NOT bundled (proprietary, and it still blocks in the
//! port). The host is only the NativeActivity shell: window, touch
//! input and framebuffer blit. No Linux kernel/init of the port runs
//! here; the phone's Android provides process and display.

use std::ffi::{c_char, c_int, c_void};
use std::sync::Mutex;
use std::time::Duration;

use asteroid_apk::layout::ApkResources;
use asteroid_apk::Apk;
use asteroid_vm::{InstalledPackage, Vm};

const WIDTH: usize = 320;
const HEIGHT: usize = 480;

static LAUNCHER_APK: &[u8] = include_bytes!("../assets/launcher2.apk");
static MUSIC_APK: &[u8] = include_bytes!("../assets/music.apk");
static NOTPIPE_APK: &[u8] = include_bytes!("../assets/notpipe.apk");

// ---- NDK FFI (android/native_activity.h, native_window.h, input.h) ----

#[repr(C)]
struct ANativeActivityCallbacks {
    on_start: Option<extern "C" fn(*mut ANativeActivity)>,
    on_resume: Option<extern "C" fn(*mut ANativeActivity)>,
    on_save_instance_state:
        Option<extern "C" fn(*mut ANativeActivity, *mut usize) -> *mut c_void>,
    on_pause: Option<extern "C" fn(*mut ANativeActivity)>,
    on_stop: Option<extern "C" fn(*mut ANativeActivity)>,
    on_destroy: Option<extern "C" fn(*mut ANativeActivity)>,
    on_window_focus_changed: Option<extern "C" fn(*mut ANativeActivity, c_int)>,
    on_native_window_created:
        Option<extern "C" fn(*mut ANativeActivity, *mut ANativeWindow)>,
    on_native_window_resized:
        Option<extern "C" fn(*mut ANativeActivity, *mut ANativeWindow)>,
    on_native_window_redraw_needed:
        Option<extern "C" fn(*mut ANativeActivity, *mut ANativeWindow)>,
    on_native_window_destroyed:
        Option<extern "C" fn(*mut ANativeActivity, *mut ANativeWindow)>,
    on_input_queue_created:
        Option<extern "C" fn(*mut ANativeActivity, *mut AInputQueue)>,
    on_input_queue_destroyed:
        Option<extern "C" fn(*mut ANativeActivity, *mut AInputQueue)>,
    on_content_rect_changed:
        Option<extern "C" fn(*mut ANativeActivity, *const ARect)>,
    on_configuration_changed: Option<extern "C" fn(*mut ANativeActivity)>,
    on_low_memory: Option<extern "C" fn(*mut ANativeActivity)>,
}

#[repr(C)]
struct ANativeActivity {
    callbacks: *mut ANativeActivityCallbacks,
    vm: *mut c_void,
    env: *mut c_void,
    clazz: *mut c_void,
    internal_data_path: *const c_char,
    external_data_path: *const c_char,
    sdk_version: i32,
    instance: *mut c_void,
    asset_manager: *mut c_void,
    obb_path: *const c_char,
}

#[repr(C)]
struct ARect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct ANativeWindowBuffer {
    width: i32,
    height: i32,
    stride: i32,
    format: i32,
    bits: *mut c_void,
    reserved: [u32; 6],
}

enum ANativeWindow {}
enum AInputQueue {}
enum AInputEvent {}

// ANativeWindow_*/AInputQueue_*/AMotionEvent_* live in libandroid.so.
// Without this link the cdylib carried them as undefined symbols with
// no DT_NEEDED entry, so dlopen failed on the phone (BIND_NOW) and
// the app closed on open (0.1.1 crash on Xperia 5 III).
#[cfg_attr(target_os = "android", link(name = "android"))]
extern "C" {
    fn ANativeWindow_acquire(window: *mut ANativeWindow);
    fn ANativeWindow_release(window: *mut ANativeWindow);
    fn ANativeWindow_setBuffersGeometry(
        window: *mut ANativeWindow,
        width: i32,
        height: i32,
        format: i32,
    ) -> i32;
    fn ANativeWindow_lock(
        window: *mut ANativeWindow,
        out_buffer: *mut ANativeWindowBuffer,
        in_out_dirty_bounds: *mut ARect,
    ) -> i32;
    fn ANativeWindow_unlockAndPost(window: *mut ANativeWindow) -> i32;
    fn AInputQueue_getEvent(queue: *mut AInputQueue, out_event: *mut *mut AInputEvent) -> i32;
    fn AInputQueue_preDispatchEvent(queue: *mut AInputQueue, event: *mut AInputEvent) -> i32;
    fn AInputQueue_finishEvent(queue: *mut AInputQueue, event: *mut AInputEvent, handled: c_int);
    fn AInputEvent_getType(event: *const AInputEvent) -> i32;
    fn AMotionEvent_getAction(event: *const AInputEvent) -> i32;
    fn AMotionEvent_getX(event: *const AInputEvent, pointer_index: usize) -> f32;
    fn AMotionEvent_getY(event: *const AInputEvent, pointer_index: usize) -> f32;
    fn __android_log_print(prio: c_int, tag: *const c_char, fmt: *const c_char, ...) -> c_int;
}

fn log(msg: &str) {
    if let Ok(c) = std::ffi::CString::new(msg) {
        unsafe {
            __android_log_print(4, b"Android2Rust\0".as_ptr() as *const c_char,
                b"%s\0".as_ptr() as *const c_char, c.as_ptr());
        }
    }
}

// ---- Shared state between callbacks and the render thread ----

struct Shared {
    window: Option<usize>, // *mut ANativeWindow as usize (Send)
    queue: Option<usize>,  // *mut AInputQueue as usize
    destroyed: bool,
    started: bool,
    data_path: Option<String>,
    error: Option<String>,
    // JNI bridge (AEmulator Plus mode): touches/keys from the Java
    // SurfaceView, and the unpacked system package directory.
    touches: Vec<(i32, f32, f32)>,
    keys: Vec<i32>,
    system_dir: Option<String>,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared {
    window: None,
    queue: None,
    destroyed: false,
    started: false,
    data_path: None,
    error: None,
    touches: Vec::new(),
    keys: Vec::new(),
    system_dir: None,
});

/// Record a fatal boot/runtime error: logcat, a log file in the app's
/// internal storage, and an on-screen error page (never a silent close).
fn report_error(msg: String) {
    log(&format!("ERROR: {msg}"));
    let path = SHARED.lock().unwrap().data_path.clone();
    if let Some(dir) = path {
        let _ = std::fs::write(format!("{dir}/asteroid-error.log"), format!("{msg}\n"));
    }
    SHARED.lock().unwrap().error = Some(msg);
}

extern "C" fn on_window_created(_a: *mut ANativeActivity, window: *mut ANativeWindow) {
    unsafe { ANativeWindow_acquire(window) };
    // RGBA_8888 = 1
    unsafe { ANativeWindow_setBuffersGeometry(window, 0, 0, 1) };
    SHARED.lock().unwrap().window = Some(window as usize);
}

extern "C" fn on_window_destroyed(_a: *mut ANativeActivity, window: *mut ANativeWindow) {
    let mut s = SHARED.lock().unwrap();
    if s.window == Some(window as usize) {
        s.window = None;
    }
    drop(s);
    unsafe { ANativeWindow_release(window) };
}

extern "C" fn on_queue_created(_a: *mut ANativeActivity, queue: *mut AInputQueue) {
    SHARED.lock().unwrap().queue = Some(queue as usize);
}

extern "C" fn on_queue_destroyed(_a: *mut ANativeActivity, queue: *mut AInputQueue) {
    let mut s = SHARED.lock().unwrap();
    if s.queue == Some(queue as usize) {
        s.queue = None;
    }
}

extern "C" fn on_destroy(_a: *mut ANativeActivity) {
    SHARED.lock().unwrap().destroyed = true;
}

#[no_mangle]
pub extern "C" fn ANativeActivity_onCreate(
    activity: *mut ANativeActivity,
    _saved_state: *mut c_void,
    _saved_state_size: usize,
) {
    unsafe {
        let callbacks = &mut *(*activity).callbacks;
        callbacks.on_native_window_created = Some(on_window_created);
        callbacks.on_native_window_destroyed = Some(on_window_destroyed);
        callbacks.on_input_queue_created = Some(on_queue_created);
        callbacks.on_input_queue_destroyed = Some(on_queue_destroyed);
        callbacks.on_destroy = Some(on_destroy);
    }
    let data_path = unsafe {
        let p = (*activity).internal_data_path;
        if p.is_null() {
            None
        } else {
            std::ffi::CStr::from_ptr(p).to_str().ok().map(str::to_string)
        }
    };
    let mut s = SHARED.lock().unwrap();
    if s.data_path.is_none() {
        s.data_path = data_path;
    }
    if !s.started {
        s.started = true;
        // Big stack: the Dalvik interpreter recurses per Java call.
        let _ = std::thread::Builder::new()
            .name("android2-system".into())
            .stack_size(asteroid_vm::JAVA_STACK_BYTES)
            .spawn(run_system_guarded);
    }
}

// ---- Boot the port: Launcher2 desktop with corpus installed ----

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
        launcher_activity: apk
            .manifest
            .launcher_activity()
            .map(|a| apk.manifest.qualified(a)),
        home_activity: apk
            .manifest
            .home_activity()
            .map(|a| apk.manifest.qualified(a)),
        widget_providers: apk.widget_providers(),
        min_sdk: apk.manifest.min_sdk,
        target_sdk: apk.manifest.target_sdk,
    });
}

fn boot() -> Result<Vm, String> {
    // AEmulator mode: system package unpacked by the Java activity
    // (embedded in the APK assets, hash-verified). Fall back to the
    // APKs embedded in this library.
    let system_dir = SHARED.lock().unwrap().system_dir.clone();
    let launcher_bytes: Vec<u8> = system_dir
        .as_ref()
        .and_then(|d| std::fs::read(format!("{d}/apps/launcher2.apk")).ok())
        .unwrap_or_else(|| LAUNCHER_APK.to_vec());
    let apk = Apk::open(&launcher_bytes).map_err(|e| format!("abriendo Launcher2: {e}"))?;
    let activity = apk
        .manifest
        .entry_activity()
        .ok_or("Launcher2 sin activity de entrada")?;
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
    let (min_sdk, target_sdk) = (apk.manifest.min_sdk, apk.manifest.target_sdk);
    let mut vm = Vm::new(apk.dex);
    vm.set_package_name(&package);
    vm.install_package(InstalledPackage {
        package: package.clone(),
        label: "Launcher".to_string(),
        icon,
        launcher_activity,
        home_activity,
        widget_providers,
        min_sdk,
        target_sdk,
    });
    let mut corpus: Vec<(String, Vec<u8>)> = Vec::new();
    if let Some(dir) = &system_dir {
        if let Ok(entries) = std::fs::read_dir(format!("{dir}/apps")) {
            let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
            paths.sort();
            for path in paths {
                if path.extension().map(|e| e == "apk").unwrap_or(false)
                    && path.file_name().map(|n| n != "launcher2.apk").unwrap_or(false)
                {
                    if let Ok(bytes) = std::fs::read(&path) {
                        corpus.push((path.file_name().unwrap().to_string_lossy().into_owned(), bytes));
                    }
                }
            }
        }
    }
    if corpus.is_empty() {
        corpus.push(("Music".into(), MUSIC_APK.to_vec()));
        corpus.push(("notPipe".into(), NOTPIPE_APK.to_vec()));
    }
    for (name, bytes) in &corpus {
        match Apk::open(bytes) {
            Ok(other) => {
                log(&format!("instalado en el sistema: {} ({name})", other.manifest.package));
                register(&mut vm, &other);
            }
            Err(e) => log(&format!("no se pudo instalar {name}: {e}")),
        }
    }
    vm.set_resource_provider(Box::new(resources));
    vm.set_status_bar(true);
    vm.set_window_title("");
    let describe = |vm: &Vm, e: &asteroid_vm::VmError| match e {
        asteroid_vm::VmError::UncaughtException(h) => {
            format!("excepción no capturada {}", vm.describe_exception(*h))
        }
        other => format!("{other:?}"),
    };
    let app = vm.alloc_object(&app_descriptor).map_err(|e| describe(&vm, &e))?;
    vm.call_instance(app, "<init>", "()V", &[app]).map_err(|e| describe(&vm, &e))?;
    vm.call_instance(app, "attachBaseContext", "(Landroid/content/Context;)V", &[app, app])
        .map_err(|e| describe(&vm, &e))?;
    vm.call_instance(app, "onCreate", "()V", &[app]).map_err(|e| describe(&vm, &e))?;
    let act = vm.alloc_object(&descriptor).map_err(|e| describe(&vm, &e))?;
    vm.call_instance(act, "<init>", "()V", &[act]).map_err(|e| describe(&vm, &e))?;
    vm.call_instance(act, "attachBaseContext", "(Landroid/content/Context;)V", &[act, app])
        .map_err(|e| describe(&vm, &e))?;
    let bundle = vm.alloc_object("Landroid/os/Bundle;").map_err(|e| describe(&vm, &e))?;
    vm.call_instance(bundle, "<init>", "()V", &[bundle]).map_err(|e| describe(&vm, &e))?;
    vm.call_instance(act, "onCreate", "(Landroid/os/Bundle;)V", &[act, bundle])
        .map_err(|e| describe(&vm, &e))?;
    vm.call_instance(act, "onStart", "()V", &[act]).map_err(|e| describe(&vm, &e))?;
    vm.call_instance(act, "onResume", "()V", &[act]).map_err(|e| describe(&vm, &e))?;
    let _ = vm.refresh_adapters();
    log("Launcher2 arrancado: escritorio del sistema Android 2 en el teléfono");
    Ok(vm)
}

fn run_system_guarded() {
    let result = std::panic::catch_unwind(run_system);
    if let Err(payload) = result {
        let msg = if let Some(s) = payload.downcast_ref::<&str>() {
            s.to_string()
        } else if let Some(s) = payload.downcast_ref::<String>() {
            s.clone()
        } else {
            "panic sin mensaje".to_string()
        };
        report_error(format!("El sistema se ha detenido (panic): {msg}"));
        error_loop();
    }
}

/// Keep the window alive showing the recorded error until destroyed.
fn error_loop() {
    loop {
        let (window, destroyed, error) = {
            let s = SHARED.lock().unwrap();
            (s.window, s.destroyed, s.error.clone())
        };
        if destroyed {
            return;
        }
        if let (Some(w), Some(msg)) = (window, error) {
            let fb = error_framebuffer(&msg);
            blit(w as *mut ANativeWindow, &fb);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// White error page with Droid Sans text, wrapped to 320px.
fn error_framebuffer(msg: &str) -> Vec<u32> {
    use ab_glyph::{Font, FontArc, PxScale, ScaleFont};
    let mut px = vec![0xffff_ffffu32; WIDTH * HEIGHT];
    for y in 0..44 {
        for x in 0..WIDTH {
            px[y * WIDTH + x] = 0xffb0_0020;
        }
    }
    let Ok(font) = FontArc::try_from_slice(include_bytes!(
        "../../vm/assets/fonts/DroidSans.ttf"
    )) else {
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
    draw("Android2Rust: error", 12.0, 8.0, 20.0, 0xffff_ffff, &mut px);
    // Word-wrap the message at ~34 chars.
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
    draw("Dile a Muse este mensaje.", 12.0, 440.0, 15.0, 0xff55_5555, &mut px);
    px
}

fn run_system() {
    let mut vm = match boot() {
        Ok(vm) => vm,
        Err(e) => {
            report_error(format!("No se pudo arrancar el sistema: {e}"));
            error_loop();
            return;
        }
    };
    let mut press: Option<(f32, f32)> = None;
    let mut view_rect: (f32, f32, f32) = (0.0, 0.0, 1.0); // offset x, y, scale
    loop {
        let (window, queue, destroyed) = {
            let s = SHARED.lock().unwrap();
            (s.window, s.queue, s.destroyed)
        };
        if destroyed {
            return;
        }
        // Drain touch input, map phone coords -> 320x480 system coords.
        if let Some(q) = queue {
            loop {
                let mut event: *mut AInputEvent = std::ptr::null_mut();
                let rc = unsafe { AInputQueue_getEvent(q as *mut AInputQueue, &mut event) };
                if rc < 0 || event.is_null() {
                    break;
                }
                if unsafe { AInputQueue_preDispatchEvent(q as *mut AInputQueue, event) } != 0 {
                    continue;
                }
                let mut handled = 0;
                if unsafe { AInputEvent_getType(event) } == 2 {
                    // AINPUT_EVENT_TYPE_MOTION
                    let action = unsafe { AMotionEvent_getAction(event) } & 0xff;
                    let x = unsafe { AMotionEvent_getX(event, 0) };
                    let y = unsafe { AMotionEvent_getY(event, 0) };
                    let (ox, oy, scale) = view_rect;
                    let sx = ((x - ox) / scale) as i32;
                    let sy = ((y - oy) / scale) as i32;
                    match action {
                        0 => press = Some((sx as f32, sy as f32)), // DOWN
                        1 => {
                            // UP: swipe from status bar toggles shade, else click.
                            if let Some((px, py)) = press.take() {
                                if vm.swipe_vertical(py as i32, sy) {
                                    log("cortina de notificaciones conmutada");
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
                        _ => {}
                    }
                    handled = 1;
                }
                unsafe { AInputQueue_finishEvent(q as *mut AInputQueue, event, handled) };
            }
        }
        // JNI touches/keys (AEmulator SurfaceView).
        let (touches, keys) = {
            let mut s = SHARED.lock().unwrap();
            (std::mem::take(&mut s.touches), std::mem::take(&mut s.keys))
        };
        for key in keys {
            let r = if key == 0 { vm.press_back() } else { vm.press_home() };
            match r {
                Ok(what) => log(&what),
                Err(e) => log(&format!("tecla bloqueada: {e:?}")),
            }
            let _ = vm.refresh_adapters();
        }
        for (action, x, y) in touches {
            let (ox, oy, scale) = view_rect;
            let sx = ((x - ox) / scale) as i32;
            let sy = ((y - oy) / scale) as i32;
            match action {
                0 => press = Some((sx as f32, sy as f32)),
                1 => {
                    if let Some((px, py)) = press.take() {
                        if vm.swipe_vertical(py as i32, sy) {
                            log("cortina de notificaciones conmutada");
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
                _ => {}
            }
        }
        if let Some(w) = window {
            if let Some(fb) = vm.render_gui(WIDTH, HEIGHT) {
                view_rect = blit(w as *mut ANativeWindow, &fb.pixels);
            }
        }
        std::thread::sleep(Duration::from_millis(33));
    }
}

/// Blit the 320x480 ARGB framebuffer scaled (nearest, aspect kept,
/// black bars) into the phone window. Returns (offset_x, offset_y,
/// scale) for touch mapping.
fn blit(window: *mut ANativeWindow, pixels: &[u32]) -> (f32, f32, f32) {
    let mut buffer = ANativeWindowBuffer {
        width: 0,
        height: 0,
        stride: 0,
        format: 0,
        bits: std::ptr::null_mut(),
        reserved: [0; 6],
    };
    let rc = unsafe { ANativeWindow_lock(window, &mut buffer, std::ptr::null_mut()) };
    // Only 32-bit formats (RGBA_8888=1, RGBX_8888=2): writing u32
    // pixels into e.g. RGB_565 would overflow the buffer.
    if rc != 0 || buffer.bits.is_null() || buffer.width <= 0 || buffer.height <= 0
        || !(1..=2).contains(&buffer.format) || buffer.stride < buffer.width
    {
        if rc == 0 {
            unsafe { ANativeWindow_unlockAndPost(window) };
        }
        return (0.0, 0.0, 1.0);
    }
    let (ww, wh, stride) = (buffer.width as usize, buffer.height as usize, buffer.stride as usize);
    let scale = (ww as f32 / WIDTH as f32).min(wh as f32 / HEIGHT as f32);
    let dw = (WIDTH as f32 * scale) as usize;
    let dh = (HEIGHT as f32 * scale) as usize;
    let ox = (ww - dw) / 2;
    let oy = (wh - dh) / 2;
    let dst = buffer.bits as *mut u32;
    for y in 0..wh {
        for x in 0..ww {
            let px = if x >= ox && x < ox + dw && y >= oy && y < oy + dh {
                let sx = ((x - ox) as f32 / scale) as usize;
                let sy = ((y - oy) as f32 / scale) as usize;
                let argb = pixels[sy.min(HEIGHT - 1) * WIDTH + sx.min(WIDTH - 1)];
                // ARGB -> RGBA byte order in a u32 LE word: ABGR
                let a = (argb >> 24) & 0xff;
                let r = (argb >> 16) & 0xff;
                let g = (argb >> 8) & 0xff;
                let b = argb & 0xff;
                (a << 24) | (b << 16) | (g << 8) | r
            } else {
                0xff00_0000
            };
            unsafe { *dst.add(y * stride + x) = px };
        }
    }
    unsafe { ANativeWindow_unlockAndPost(window) };
    (ox as f32, oy as f32, scale)
}


// ---- JNI bridge for the AEmulator Plus Android2RustActivity ----
// The Java side unpacks the embedded system package (assets, hash
// verified, download only as an update path), then hands us its
// SurfaceView surface + touches. Loading is protected in Java with
// try/catch Throwable, and boot errors render as an error page.

#[cfg_attr(target_os = "android", link(name = "android"))]
extern "C" {
    fn ANativeWindow_fromSurface(env: *mut c_void, surface: *mut c_void) -> *mut ANativeWindow;
}

/// Minimal JNI string access via the JNIEnv vtable
/// (GetStringUTFChars = 169, ReleaseStringUTFChars = 170).
unsafe fn jni_string(env: *mut c_void, jstr: *mut c_void) -> Option<String> {
    if env.is_null() || jstr.is_null() {
        return None;
    }
    let vtable = *(env as *const *const usize);
    let get: extern "C" fn(*mut c_void, *mut c_void, *mut u8) -> *const c_char =
        std::mem::transmute(*vtable.add(169));
    let release: extern "C" fn(*mut c_void, *mut c_void, *const c_char) =
        std::mem::transmute(*vtable.add(170));
    let chars = get(env, jstr, std::ptr::null_mut());
    if chars.is_null() {
        return None;
    }
    let out = std::ffi::CStr::from_ptr(chars).to_str().ok().map(str::to_string);
    release(env, jstr, chars);
    out
}

#[no_mangle]
pub extern "C" fn Java_app_aemu_ui_Android2RustActivity_nativeStart(
    env: *mut c_void,
    _this: *mut c_void,
    surface: *mut c_void,
    system_dir: *mut c_void,
) {
    let dir = unsafe { jni_string(env, system_dir) };
    let window = unsafe { ANativeWindow_fromSurface(env, surface) };
    if window.is_null() {
        report_error("ANativeWindow_fromSurface devolvió null".into());
        return;
    }
    unsafe { ANativeWindow_setBuffersGeometry(window, 0, 0, 1) };
    let mut s = SHARED.lock().unwrap();
    if let Some(old) = s.window.replace(window as usize) {
        if old != window as usize {
            unsafe { ANativeWindow_release(old as *mut ANativeWindow) };
        }
    }
    s.destroyed = false;
    if dir.is_some() {
        s.system_dir = dir.clone();
        s.data_path = dir;
    }
    if !s.started {
        s.started = true;
        drop(s);
        log("Android2Rust: puente JNI conectado, arrancando sistema");
        let _ = std::thread::Builder::new()
            .name("android2-system".into())
            .stack_size(asteroid_vm::JAVA_STACK_BYTES)
            .spawn(run_system_guarded);
    }
}

#[no_mangle]
pub extern "C" fn Java_app_aemu_ui_Android2RustActivity_nativeTouch(
    _env: *mut c_void,
    _this: *mut c_void,
    action: i32,
    x: f32,
    y: f32,
) {
    SHARED.lock().unwrap().touches.push((action, x, y));
}

#[no_mangle]
pub extern "C" fn Java_app_aemu_ui_Android2RustActivity_nativeKey(
    _env: *mut c_void,
    _this: *mut c_void,
    key: i32,
) {
    SHARED.lock().unwrap().keys.push(key);
}

#[no_mangle]
pub extern "C" fn Java_app_aemu_ui_Android2RustActivity_nativeStop(
    _env: *mut c_void,
    _this: *mut c_void,
) {
    let mut s = SHARED.lock().unwrap();
    if let Some(w) = s.window.take() {
        unsafe { ANativeWindow_release(w as *mut ANativeWindow) };
    }
}
