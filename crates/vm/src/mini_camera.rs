//! La cámara de Android 2.2: `android.hardware.Camera` y la `SecCamera` de
//! Samsung son las clases del teléfono; aquí están sus métodos nativos y el
//! paso a quien lleva el sensor de verdad. Sin sensor, `open()` falla.
use super::*;
use crate::gui::GuiImage;
use std::collections::VecDeque;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, MutexGuard};

pub(crate) const PLAIN: &str = "Landroid/hardware/Camera;";
pub(crate) const SAMSUNG: &str = "Lcom/sec/android/seccamera/SecCamera;";
const SURFACE: &str = "Landroid/view/Surface;";
const HOLDER: &str = "Landroid/view/SurfaceHolder;";
const OBJ: &str = "Ljava/lang/Object;";
/// Avisos de `camera.h`.
const SHUTTER: u32 = 2;
const FOCUS: u32 = 4;
const PREVIEW: u32 = 0x10;
const RAW: u32 = 0x80;
const JPEG: u32 = 0x100;
const ERROR: u32 = 1;
const SERVER_DIED: u32 = 100;

const BOTH: [(&str, &str); 17] = [
    ("native_setup", "(Ljava/lang/Object;)V"), ("native_release", "()V"), ("native_autoFocus", "()V"), ("native_cancelAutoFocus", "()V"),
    ("native_takePicture", "()V"), ("native_getParameters", "()Ljava/lang/String;"), ("native_setParameters", "(Ljava/lang/String;)V"),
    ("setPreviewDisplay", "(Landroid/view/Surface;)V"), ("setHasPreviewCallback", "(ZZ)V"), ("startPreview", "()V"), ("stopPreview", "()V"),
    ("previewEnabled", "()Z"), ("addCallbackBuffer", "([B)V"), ("reconnect", "()V"), ("lock", "()V"), ("unlock", "()V"), ("setDisplayOrientation", "(I)V"),
];
/// Modos de Samsung que necesitan su biblioteca: se aceptan y no hacen nada.
const EXTRA: [(&str, &str); 14] = [
    ("native_sendcommand", "(III)V"), ("native_initializeFrameShot", "()V"), ("native_initializeMosaicShot", "()V"), ("native_initializeStopMotion", "()V"),
    ("native_initializeBlinkDetection", "()V"), ("native_setStopMotionAppendFrame", "([BZ)V"), ("releaseFrameShot", "()V"), ("releaseMosaicShot", "()V"),
    ("releaseBlinkDetection", "()V"), ("setFrameShotIndex", "(I)V"), ("setMosaicShotBack", "()V"), ("setMosaicShotIndex", "(I)V"), ("setMosaicShotNext", "()V"),
    ("startSmoothZoom", "(I)V"),
];

pub(crate) fn ours(class: &str) -> bool { class == PLAIN || class == SAMSUNG }
pub(crate) fn real(class: &str) -> bool { class.starts_with("Landroid/hardware/Camera") }

/// La app de Samsung y los métodos suyos que se completan.
pub(crate) const APP: &str = "Lcom/sec/android/app/camera/";
const KEPT: &str = "asteroid:";
const WRAPPED: [(&str, &str, &str); 5] = [("RecordingModeResourceData", "<init>", "()V"), ("Camcorder", "onRecordingModeChanged", "(I)V"), ("PreviewFrameLayout", "setSize", "(II)Z"), ("CameraEngine", "doSwitchCameraSync", "(Z)V"), ("ShootingModeResourceData", "<init>", "(Lcom/sec/android/app/camera/AbstractCameraActivity;)V")];

/// `SHOOTINGMODE_SELF`.
const SELF_MODE: u32 = 6;

/// Su rótulo es «Autodisparo», que aquí se confunde con el temporizador.
pub(crate) fn caption(package: Option<&str>, id: u32) -> Option<String> { (id == 0x7f07_0069 && package == Some("com.sec.android.app.camera")).then(|| "Cámara frontal".into()) }

/// Lo que se le pide al sensor.
#[derive(Debug, Clone, PartialEq)]
pub enum Order { Open(usize), Lens(usize), Params(String), Start, Stop, Focus, Photo, Close }

/// Lo que cuenta.
pub enum News { Frame(GuiImage), Focused(bool), Photo(Vec<u8>), Failed, Gone }

struct Engine { params: Vec<String>, orders: Sender<Order> }
static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);
static NEWS: Mutex<VecDeque<News>> = Mutex::new(VecDeque::new());

fn lock<T>(m: &'static Mutex<T>) -> MutexGuard<'static, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

/// Hay cámaras: de cada una, su `CameraParameters.flatten()`; primero la de
/// atrás y, si la hay, la de delante. Devuelve las órdenes.
pub fn offer(params: Vec<String>) -> Receiver<Order> {
    let (orders, rx) = channel();
    *lock(&ENGINE) = Some(Engine { params, orders });
    rx
}
/// El sensor se ha ido.
pub fn gone() { *lock(&ENGINE) = None; tell(News::Gone); }

pub fn tell(n: News) {
    if let News::Frame(img) = &n { mini_recorder::seen(img); }
    let mut q = lock(&NEWS);
    // De la vista previa solo interesa la última imagen.
    if matches!(n, News::Frame(_)) { q.retain(|o| !matches!(o, News::Frame(_))); }
    q.push_back(n);
}
fn order(o: Order) -> bool { lock(&ENGINE).as_ref().is_some_and(|e| e.orders.send(o).is_ok()) }

/// ¿Hay cámara delante?
fn two() -> bool { lock(&ENGINE).as_ref().is_some_and(|e| e.params.len() > 1) }
fn about(lens: usize) -> Option<String> { lock(&ENGINE).as_ref().and_then(|e| e.params.get(lens).cloned()) }

/// Una orden sin app de por medio, para el banco de pruebas.
pub fn ask(o: Order) { order(o); }

/// Una cámara abierta por una app.
pub(crate) struct Open { pub(crate) me: u32, class: &'static str, view: u32, params: String, running: bool, callback: bool, package: String }

/// `a=1;b=2`, con lo de `new` encima.
fn merge(old: &str, new: &str) -> String {
    let split = |s: &str| s.split(';').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>();
    let mut all = split(old);
    for (k, v) in split(new) { match all.iter_mut().find(|p| p.0 == k) { Some(p) => p.1 = v, None => all.push((k, v)) } }
    all.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(";")
}
pub fn param<'a>(all: &'a str, key: &str) -> Option<&'a str> { all.split(';').filter_map(|p| p.split_once('=')).find(|p| p.0 == key).map(|p| p.1) }

/// NV21, el formato de la vista previa en Android 2.
fn nv21(img: &GuiImage) -> Vec<u8> {
    let (w, h) = (img.width & !1, img.height & !1);
    let rgb = |x: usize, y: usize| { let p = img.pixels[y * img.width + x]; [(p >> 16 & 255) as i32, (p >> 8 & 255) as i32, (p & 255) as i32] };
    let mut out = Vec::with_capacity(w * h * 3 / 2);
    for y in 0..h { for x in 0..w { let [r, g, b] = rgb(x, y); out.push(((66 * r + 129 * g + 25 * b + 128 >> 8) + 16) as u8); } }
    for y in (0..h).step_by(2) { for x in (0..w).step_by(2) {
        let [r, g, b] = rgb(x, y);
        out.push(((112 * r - 94 * g - 18 * b + 128 >> 8) + 128) as u8);
        out.push(((-38i32 * r - 74 * g + 112 * b + 128 >> 8) + 128) as u8);
    } }
    out
}

impl Vm {
    pub(crate) fn mini_camera_methods(&mut self) {
        for (name, sig) in BOTH { for class in [PLAIN, SAMSUNG] { self.mini_add(class, name, sig, 1); } }
        for (name, sig) in EXTRA { self.mini_add(SAMSUNG, name, sig, 1); }
        for class in [PLAIN, SAMSUNG] { self.mini_add(class, "stopSmoothZoom", "()V", 1); }
        self.mini_add(PLAIN, "startSmoothZoom", "(I)V", 1);
    }

    /// La app Cámara de Samsung se pone en marcha. Trae el modo para hacerse
    /// una foto uno mismo, pero en su menú no sale: el Galaxy Mini no tenía
    /// cámara delante. Si este teléfono sí, se añade.
    pub(crate) fn mini_camera_app(&mut self, activity: u32) {
        match self.object_class(activity) { Some(c) if c.starts_with(APP) => if c == format!("{APP}Camera;") { self.mini.front = false; }, _ => return }
        for (class, name, sig) in WRAPPED {
            let Some(info) = self.classes.get_mut(&format!("{APP}{class};")) else { continue };
            let kept = format!("{KEPT}{name}");
            if info.methods.iter().any(|m| m.name == kept) { continue; }
            if let Some(m) = info.methods.iter_mut().find(|m| m.name == name && m.signature == sig) { m.name = kept; } else { continue }
            self.mini_add(&format!("{APP}{class};"), name, sig, 1);
        }
    }

    /// Los métodos de la app que se completan: primero hacen lo suyo.
    pub(crate) fn mini_camera_wrapped(&mut self, args: &[u32], sig: &str, name: &str) -> Result<Outcome, VmError> {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        if name == "setSize" {
            // En puntos de la pantalla del Galaxy Mini: aquí, lo que quepa.
            let (w, h) = (a(1).max(1) as i64, a(2).max(1) as i64);
            let (long, short) = (self.display_width.max(self.display_height) as i64, self.display_width.min(self.display_height) as i64);
            let (w, h) = if w * short > h * long { (long, h * long / w) } else { (w * short / h, short) };
            return self.call_instance(a(0), &format!("{KEPT}{name}"), sig, &[a(0), w as u32, h as u32]);
        }
        if name == "onRecordingModeChanged" {
            // El nuestro cambia de cámara; los suyos vuelven a la de atrás.
            let front = a(1) == SELF_MODE;
            self.mini_camera_lens(front);
            let mode = if front { 0 } else { a(1) };
            return self.call_instance(a(0), &format!("{KEPT}{name}"), sig, &[a(0), mode]);
        }
        let out = self.call_instance(a(0), &format!("{KEPT}{name}"), sig, args)?;
        if name == "doSwitchCameraSync" {
            self.mini_camera_lens(a(1) == 0);
        } else if two() {
            const BUNDLE: &str = "Lcom/sec/android/app/camera/MenuResourceBundle;";
            let row = self.alloc_array("[I", 8)?;
            self.local_roots.push(row);
            // Icono, pulsado y apagado, su nombre y el modo: `SHOOTINGMODE_SELF`.
            for (i, v) in [0x7f02_0356u64, 0x7f02_0357, 0x7f02_0355, 0x7f07_0069, u64::from(SELF_MODE)].into_iter().enumerate() { self.array_set_at(row, i, v)?; }
            let bundle = self.alloc_object(BUNDLE)?;
            self.local_roots.push(bundle);
            self.call_instance(bundle, "<init>", "([I)V", &[bundle, row])?;
            let list = self.obj_field(a(0), "Lcom/sec/android/app/camera/MenuResourceBase;", "mMenuResource", "Ljava/util/ArrayList;");
            // El límite de tamaño para MMS deja su sitio: el menú es de dos filas.
            if sig == "()V" { self.call_instance(list, "remove", "(I)Ljava/lang/Object;", &[list, 1])?; }
            let r = self.call_instance(list, "add", "(ILjava/lang/Object;)V", &[list, 1, bundle]);
            let n = self.local_roots.len(); self.local_roots.truncate(n - 2);
            r?;
        }
        Ok(out)
    }

    fn mini_camera_lens(&mut self, front: bool) {
        if self.mini.front == front { return; }
        self.mini.front = front;
        let lens = usize::from(front && two());
        if let (Some(cam), Some(params)) = (self.mini.camera.as_mut(), about(lens)) {
            // Lo que pidió la app se conserva si la otra cámara también lo tiene.
            let kept: Vec<String> = ["preview-size", "picture-size"].iter().filter_map(|k| {
                let v = param(&cam.params, k)?;
                param(&params, &format!("{k}-values"))?.split(',').any(|o| o == v).then(|| format!("{k}={v}"))
            }).collect();
            cam.params = merge(&params, &kept.join(";"));
            order(Order::Lens(lens));
            order(Order::Params(cam.params.clone()));
        }
    }

    pub(crate) fn mini_camera_root(&self) -> Option<u32> { self.mini.camera.as_ref().map(|c| c.me) }

    pub(crate) fn mini_camera_call(&mut self, declaring: &str, args: &[u32], name: &str) -> Result<Outcome, VmError> {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let me = a(0);
        let void = Ok(Outcome::ReturnVoid);
        let class = if declaring == PLAIN { PLAIN } else { SAMSUNG };
        if name == "native_setup" {
            self.mini_camera_close();
            let lens = usize::from(self.mini.front && two());
            let Some(params) = about(lens).filter(|_| order(Order::Open(lens))) else {
                self.log_framework("cámara: no hay sensor".into());
                return Err(VmError::Throw("Ljava/lang/RuntimeException;".into(), "Fail to connect to camera service".into()));
            };
            lock(&NEWS).clear();
            self.set_obj_field(me, class, "mini:self", OBJ, a(1));
            self.mini.camera = Some(Open { me, class, view: 0, params, running: false, callback: false, package: self.package_name.clone().unwrap_or_default() });
            return void;
        }
        // Una ya cerrada no manda sobre la que está abierta.
        let Some(cam) = self.mini.camera.as_mut().filter(|c| c.me == me) else {
            return if name == "native_getParameters" { Ok(Outcome::ReturnObject(self.alloc_string(""))) } else if name == "previewEnabled" { Ok(Outcome::ReturnInt(0)) } else { void };
        };
        match name {
            "native_release" => self.mini_camera_close(),
            "native_getParameters" => { let p = cam.params.clone(); return Ok(Outcome::ReturnObject(self.alloc_string(&p))); }
            "native_setParameters" => {
                let new = self.string_value(a(1)).unwrap_or("").to_string();
                let cam = self.mini.camera.as_mut().expect("recién mirada");
                cam.params = merge(&cam.params, &new);
                // La Videocámara pide los 320x240 de aquella pantalla.
                const GOOD: &str = "640x480";
                let small = param(&cam.params, "preview-size").and_then(|s| s.split_once('x')).and_then(|(w, _)| w.parse::<u32>().ok()).is_some_and(|w| w < 640);
                if small && param(&cam.params, "preview-size-values").is_some_and(|l| l.split(',').any(|s| s == GOOD)) { cam.params = merge(&cam.params, &format!("preview-size={GOOD}")); }
                order(Order::Params(cam.params.clone()));
            }
            "setPreviewDisplay" => {
                let holder = if a(1) == 0 { 0 } else { self.obj_field(a(1), SURFACE, "surface:holder", HOLDER) };
                let view = if holder == 0 { 0 } else { self.obj_field(holder, HOLDER, "holder:view", "Landroid/view/View;") };
                if let Some(c) = &mut self.mini.camera { c.view = view; }
            }
            "setHasPreviewCallback" => cam.callback = a(1) != 0,
            "startPreview" => { cam.running = true; order(Order::Start); }
            "stopPreview" => { cam.running = false; order(Order::Stop); }
            "previewEnabled" => return Ok(Outcome::ReturnInt(cam.running as i32)),
            "native_autoFocus" => { order(Order::Focus); }
            "native_takePicture" => { cam.running = false; order(Order::Photo); self.mini_camera_post(SHUTTER, 0, 0); }
            _ => {}
        }
        void
    }

    fn mini_camera_close(&mut self) { if self.mini.camera.take().is_some() { order(Order::Close); } }

    /// `postEventFromNative`: la app lo recibe en su hilo, como en Android.
    fn mini_camera_post(&mut self, what: u32, arg: u32, data: u32) {
        let Some((me, class, package)) = self.mini.camera.as_ref().map(|c| (c.me, c.class, c.package.clone())) else { return };
        let weak = self.obj_field(me, class, "mini:self", OBJ);
        let roots = self.local_roots.len();
        if data != 0 { self.local_roots.push(data); }
        let r = self.as_package(&package, |vm| vm.call_static_sig(class, "postEventFromNative", "(Ljava/lang/Object;IIILjava/lang/Object;)V", &[weak, what, arg, 0, data]));
        self.local_roots.truncate(roots);
        if let Err(e) = r { let why = self.describe_error(&e); self.log_framework(format!("cámara: aviso {what}: {why}")); }
    }

    /// Reparte lo que ha contado el sensor. Cierto si hay algo nuevo que ver.
    pub(crate) fn mini_camera_poll(&mut self) -> bool {
        if self.mini.camera.is_none() { return false; }
        let news = std::mem::take(&mut *lock(&NEWS));
        let mut fresh = false;
        for n in news {
            let Some(cam) = self.mini.camera.as_ref() else { break };
            match n {
                News::Frame(img) => {
                    if !cam.running { continue; }
                    let (view, callback) = (cam.view, cam.callback);
                    // Como el `Camera` de Android 2: cada aviso se pide; quien los quiere
                    // todos lo vuelve a pedir al recibirlo.
                    if let (true, Some(c)) = (callback, self.mini.camera.as_mut()) { c.callback = false; }
                    if callback { let data = self.alloc_byte_array(&nv21(&img)); self.mini_camera_post(PREVIEW, 0, data); }
                    if let Some(node) = self.find_view_node_mut(view) {
                        node.surface_image = Some(img);
                        node.dirty_rect = Some((0, 0, node.bounds.2, node.bounds.3));
                        fresh = true;
                    }
                }
                News::Focused(ok) => self.mini_camera_post(FOCUS, ok as u32, 0),
                News::Photo(jpeg) => {
                    self.log_framework(format!("cámara: foto de {} bytes", jpeg.len()));
                    self.mini_camera_post(RAW, 0, 0);
                    let data = self.alloc_byte_array(&jpeg);
                    self.mini_camera_post(JPEG, 0, data);
                }
                // CAMERA_ERROR_UNKNOWN: la app lo dice y se cierra.
                News::Failed => self.mini_camera_post(ERROR, 1, 0),
                News::Gone => self.mini_camera_post(ERROR, SERVER_DIED, 0),
            }
        }
        if fresh { self.force_render = true; }
        fresh
    }
}

/// Lo que dice un sensor corriente de sí mismo.
pub fn usual_params(preview: &str, photos: &str) -> String {
    let first = |l: &str| l.split(',').next().unwrap_or("").to_string();
    format!("preview-size={};preview-size-values={preview};picture-size={};picture-size-values={photos};preview-format=yuv420sp;preview-format-values=yuv420sp;picture-format=jpeg;picture-format-values=jpeg;preview-frame-rate=30;preview-frame-rate-values=15,30;jpeg-quality=95;jpeg-thumbnail-width=320;jpeg-thumbnail-height=240;jpeg-thumbnail-size-values=320x240,0x0;focus-mode=auto;focus-mode-values=auto,macro,infinity;whitebalance=auto;whitebalance-values=auto;effect=none;effect-values=none;antibanding=auto;antibanding-values=auto,50hz,60hz,off;zoom=0;zoom-supported=false;max-zoom=0;focal-length=3.82;horizontal-view-angle=60.0;vertical-view-angle=45.0;exposure-compensation=0;min-exposure-compensation=0;max-exposure-compensation=0;exposure-compensation-step=0", first(preview), first(photos))
}

/// Un sensor de mentira para las pruebas del PC: una carta de colores que se mueve.
pub fn rehearse() {
    use std::time::Duration;
    let rx = offer(vec![usual_params("640x480,320x240", "2048x1536,1600x1200,640x480"), usual_params("640x480,320x240", "1600x1200,640x480")]);
    std::thread::spawn(move || {
        let chart = |front: bool, w: usize, h: usize, t: usize| GuiImage { width: w, height: h, nine_patch: false, shape: None, pixels: (0..w * h).map(|i| {
            let (x, y) = (i % w * 640 / w, i / w * 480 / h);
            if x.abs_diff(t * 4 % 640) < 12 { return 0xffff_ffff; }
            if x < 60 && y < 60 { return 0xffff_0000; }
            // La de delante, en grises.
            if front { return 0xff00_0000 | (40 + x / 160 * 50 + y / 8) as u32 * 0x01_0101; }
            [0xff20_5080u32, 0xff30_8040, 0xffa0_8020, 0xff80_3060][x / 160] + (y / 8) as u32 * 0x01_0101
        }).collect() };
        let (mut on, mut params, mut t, mut front) = (false, String::new(), 0, false);
        loop {
            match rx.recv_timeout(Duration::from_millis(50)) {
                Ok(Order::Start) => on = true,
                Ok(Order::Params(p)) => params = p,
                Ok(Order::Focus) => tell(News::Focused(true)),
                Ok(Order::Photo) => {
                    on = false;
                    let (w, h) = param(&params, "picture-size").and_then(|s| s.split_once('x')).and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).unwrap_or((640, 480));
                    if let Some(j) = pictures17::encode_jpeg(&chart(front, w, h, t), 90) { tell(News::Photo(j)); }
                }
                Ok(Order::Stop | Order::Close) => on = false,
                Ok(Order::Open(n) | Order::Lens(n)) => front = n == 1,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => return,
            }
            if on { t += 1; tell(News::Frame(chart(front, 640, 480, t))); }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_ajustes_se_juntan_sin_perder_los_demas() {
        let p = merge("zoom=0;picture-size=1x1", "picture-size=2x2;rotation=90");
        assert_eq!(p, "zoom=0;picture-size=2x2;rotation=90");
        assert_eq!((param(&p, "rotation"), param(&p, "nada")), (Some("90"), None));
    }

    #[test]
    fn nv21_ocupa_vez_y_media() {
        let img = GuiImage { width: 4, height: 2, pixels: vec![0xffff_ffff; 8], nine_patch: false, shape: None };
        let d = nv21(&img);
        assert_eq!(d.len(), 12);
        assert!(d[0] > 230 && d[8].abs_diff(128) < 2);
    }
}
