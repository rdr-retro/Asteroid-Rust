//! Android2Rust host app: a modern-Android NativeActivity that boots
//! the Android 2 Rust port inside the phone. Opening the APK enters
//! the real Launcher2 desktop (white classic status bar on top,
//! all-apps handle, corpus apps registered in the port's
//! PackageManager), rendered by the port's software Canvas into the
//! phone window; touches are dispatched to the port as clicks/swipes.
//!
//! Honest scope: what runs on the phone is the port itself (Dalvik
//! VM + framework + GUI in Rust) executing the original Launcher2
//! 2.3.7 APK (deodexed from Google's official API 10 image) plus the
//! bundled corpus APKs (Music 2.3.3, notPipe 0.3.0). ES File
//! Explorer is NOT bundled (proprietary, and it still blocks in the
//! port). The host is only the NativeActivity shell: window, touch
//! input and framebuffer blit. No Linux kernel/init of the port runs
//! here; the phone's Android provides process and display.

use std::ffi::{c_char, c_int, c_void};
use std::sync::Mutex;
use std::time::Duration;

use android2_apk::layout::ApkResources;
use android2_apk::Apk;
use android2_vm::{InstalledPackage, Vm};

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
}

static SHARED: Mutex<Shared> = Mutex::new(Shared {
    window: None,
    queue: None,
    destroyed: false,
    started: false,
});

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
    let mut s = SHARED.lock().unwrap();
    if !s.started {
        s.started = true;
        std::thread::spawn(run_system);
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
        launcher_activity: apk
            .manifest
            .launcher_activity()
            .map(|a| apk.manifest.qualified(a)),
        home_activity: apk
            .manifest
            .home_activity()
            .map(|a| apk.manifest.qualified(a)),
    });
}

fn boot() -> Result<Vm, String> {
    let apk = Apk::open(LAUNCHER_APK).map_err(|e| format!("abriendo Launcher2: {e}"))?;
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
    let mut vm = Vm::new(apk.dex);
    vm.set_package_name(&package);
    vm.install_package(InstalledPackage {
        package: package.clone(),
        label: "Launcher".to_string(),
        launcher_activity: apk.manifest.launcher_activity().map(|a| apk.manifest.qualified(a)),
        home_activity: apk.manifest.home_activity().map(|a| apk.manifest.qualified(a)),
    });
    for (name, bytes) in [("Music", MUSIC_APK), ("notPipe", NOTPIPE_APK)] {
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
    let describe = |vm: &Vm, e: &android2_vm::VmError| match e {
        android2_vm::VmError::UncaughtException(h) => {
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

fn run_system() {
    let mut vm = match boot() {
        Ok(vm) => vm,
        Err(e) => {
            log(&format!("arranque bloqueado: {e}"));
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
    if rc != 0 || buffer.bits.is_null() || buffer.width <= 0 || buffer.height <= 0 {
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
