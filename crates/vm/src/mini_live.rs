//! Fondos animados (`WallpaperService`) en el escritorio del Galaxy Mini. El
//! motor del fondo es de su app; aquí se crea, se le enseña cuándo se ve, se
//! mueve con las páginas y recibe los toques. Los de OpenGL ES 2 los dibuja la
//! GPU (`gles2`); los que pintan en un lienzo van como una imagen.
use super::*;
use crate::gui::GuiImage;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

const SERVICE: &str = "Landroid/service/wallpaper/WallpaperService;";
const ENGINE: &str = "Landroid/service/wallpaper/WallpaperService$Engine;";
const HOLDER: &str = "Landroid/view/SurfaceHolder;";
const GLVIEW: &str = "Landroid/opengl/GLSurfaceView;";
const RENDERER: &str = "Landroid/opengl/GLSurfaceView$Renderer;";
const GL_FULL: &str = "Ljavax/microedition/khronos/opengles/GL11ExtensionPack;";
const OBJ: &str = "Ljava/lang/Object;";
/// Dónde se guarda el elegido: «paquete/clase».
pub(crate) const KEY: &str = "asteroid_live_wallpaper";
/// El color de realce de los Xperia, que piden los fondos de Sony.
pub(crate) const ACCENT: (u32, u32) = (0x7eac_0001, 0xff09_afed);

/// Entre dos fotogramas, como poco.
const FRAME: Duration = Duration::from_millis(30);
/// Lo que avanza el fondo de una página a otra (TouchWiz lo dice, pero tarde).
const LIVE_STEP: f32 = 0.5;

const ENGINE_METHODS: [(&str, &str); 23] = [
    ("<init>", "(Landroid/service/wallpaper/WallpaperService;)V"), ("getSurfaceHolder", "()Landroid/view/SurfaceHolder;"), ("getDesiredMinimumWidth", "()I"), ("getDesiredMinimumHeight", "()I"),
    ("isVisible", "()Z"), ("isPreview", "()Z"), ("setTouchEventsEnabled", "(Z)V"), ("setOffsetNotificationsEnabled", "(Z)V"), ("onCreate", "(Landroid/view/SurfaceHolder;)V"), ("onDestroy", "()V"),
    ("onVisibilityChanged", "(Z)V"), ("onTouchEvent", "(Landroid/view/MotionEvent;)V"), ("onOffsetsChanged", "(FFFFII)V"), ("onCommand", "(Ljava/lang/String;IIILandroid/os/Bundle;Z)Landroid/os/Bundle;"),
    ("onDesiredSizeChanged", "(II)V"), ("onSurfaceChanged", "(Landroid/view/SurfaceHolder;III)V"), ("onSurfaceRedrawNeeded", "(Landroid/view/SurfaceHolder;)V"), ("onSurfaceCreated", "(Landroid/view/SurfaceHolder;)V"),
    ("onSurfaceDestroyed", "(Landroid/view/SurfaceHolder;)V"), ("onApplyWindowInsets", "(Landroid/view/WindowInsets;)V"), ("notifyColorsChanged", "()V"), ("setFixedSizeAllowed", "(Z)V"), ("onAmbientModeChanged", "(ZJ)V"),
];

#[derive(Default)]
pub(crate) struct LiveWall {
    package: String,
    engine: u32,
    holder: u32,
    /// Su `GLSurfaceView`, quien dibuja en ella y su contexto.
    view: u32,
    renderer: u32,
    gl: u32,
    context: Option<gles2::Context>,
    /// Lo que espera su hilo de dibujo, si lleva OpenGL por su cuenta.
    tasks: VecDeque<u32>,
    size: (u32, u32),
    visible: bool,
    touches: bool,
    offset: Option<f32>,
    /// Cuándo toca el fotograma siguiente.
    next: Option<Instant>,
    scene: Option<Arc<gles2::Live>>,
}

pub(crate) fn ours(class: &str) -> bool { class == SERVICE || class == ENGINE }

impl Vm {
    pub(crate) fn register_live(&mut self) {
        let list = |m: &[(&str, &str)]| m.iter().map(|(n, s)| MethodInfo { name: (*n).into(), access_flags: 1, signature: (*s).into(), kind: MethodKind::Native(NativeFn::MiniFn) }).collect::<Vec<_>>();
        let put = |vm: &mut Vm, class: &str, sup: &str, methods| { vm.classes.insert(class.into(), ClassInfo { descriptor: class.into(), superclass: Some(sup.into()), static_fields: vec![], instance_fields: vec![], methods }); };
        put(self, SERVICE, "Landroid/app/Service;", list(&[("<init>", "()V"), ("onCreateEngine", "()Landroid/service/wallpaper/WallpaperService$Engine;"), ("onBind", "(Landroid/content/Intent;)Landroid/os/IBinder;"), ("onCreate", "()V"), ("onDestroy", "()V")]));
        put(self, ENGINE, OBJ, list(&ENGINE_METHODS));
        self.register_gles2();
    }

    /// Lo que ya hace Android en las dos clases.
    pub(crate) fn live_call(&mut self, args: &[u32], name: &str) -> Result<Outcome, VmError> {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let (me, void) = (a(0), Ok(Outcome::ReturnVoid));
        match name {
            "getSurfaceHolder" => {
                let kept = self.obj_field(me, ENGINE, "mini:holder", HOLDER);
                if kept != 0 { return Ok(Outcome::ReturnObject(kept)); }
                let h = self.alloc_object(HOLDER)?;
                let size = (self.display_width as u32, self.display_height as u32);
                self.set_obj_field(h, HOLDER, "holder:fixedW", "I", size.0);
                self.set_obj_field(h, HOLDER, "holder:fixedH", "I", size.1);
                self.set_obj_field(me, ENGINE, "mini:holder", HOLDER, h);
                Ok(Outcome::ReturnObject(h))
            }
            "getDesiredMinimumWidth" => Ok(Outcome::ReturnInt(self.display_width * 2)),
            "getDesiredMinimumHeight" => Ok(Outcome::ReturnInt(self.display_height)),
            "isVisible" => Ok(Outcome::ReturnInt(self.mini.live_visible as i32)),
            "isPreview" => Ok(Outcome::ReturnInt(self.mini.live_preview as i32)),
            "setTouchEventsEnabled" => { self.set_obj_field(me, ENGINE, "mini:touches", "I", a(1)); void }
            "onBind" => self.live_binder(me),
            "onCommand" | "onCreateEngine" => Ok(Outcome::ReturnObject(0)),
            _ => void,
        }
    }

    /// Elige un fondo animado («paquete/clase») o quita el que haya.
    pub fn set_live_wallpaper(&mut self, which: Option<&str>) -> bool {
        let which = which.unwrap_or("");
        let known = which.is_empty() || which.split_once('/').is_some_and(|(p, c)| self.package_runtimes.get(p).is_some_and(|r| r.services.iter().any(|s| plain(&s.descriptor) == plain(c))));
        if !known { self.log_framework(format!("fondo animado desconocido: {which}")); return false; }
        let old = self.settings_get("system", KEY).unwrap_or_default();
        if old == which && !self.mini.live_preview { return true; }
        self.mini.live_preview = false;
        self.settings_put("system", KEY, which);
        self.live_stop();
        self.mini.live_read = false;
        self.force_render = true;
        true
    }

    /// Los fondos animados instalados: nombre a la vista y componente.
    pub fn live_wallpapers(&self) -> Vec<(String, String)> {
        let mut all: Vec<_> = self.installed_packages.iter().flat_map(|p| {
            let services = self.package_runtimes.get(&p.package).map_or(vec![], |r| r.services.clone());
            services.into_iter().filter(|s| s.actions.iter().any(|a| a == "android.service.wallpaper.WallpaperService")).map(|s| (p.label.clone(), format!("{}/{}", p.package, s.descriptor))).collect::<Vec<_>>()
        }).collect();
        all.sort();
        all
    }

    fn live_stop(&mut self) {
        let Some(mut l) = self.mini.live.take() else { return };
        let (engine, holder) = (l.engine, l.holder);
        self.mini.live_visible = false;
        self.as_package(&l.package.clone(), |vm| vm.live_turn(&mut l, |vm, l| {
            let _ = vm.call_instance(engine, "onVisibilityChanged", "(Z)V", &[engine, 0]);
            vm.live_run(l);
            let _ = vm.call_instance(engine, "onSurfaceDestroyed", "(Landroid/view/SurfaceHolder;)V", &[engine, holder]);
            vm.live_run(l);
            let _ = vm.call_instance(engine, "onDestroy", "()V", &[engine]);
        }));
        self.live_keep(&[0; 5]);
    }

    /// Mientras dura, el lienzo de OpenGL y el hilo de dibujo son los del fondo.
    fn live_turn<R>(&mut self, l: &mut LiveWall, f: impl FnOnce(&mut Vm, &mut LiveWall) -> R) -> R {
        self.mini.gles = l.context.take();
        self.mini.live_tasks = Some(std::mem::take(&mut l.tasks));
        let r = f(self, l);
        l.context = self.mini.gles.take();
        l.tasks = self.mini.live_tasks.take().unwrap_or_default();
        r
    }

    /// `Executor.execute` desde el fondo animado: se guarda para su turno.
    pub(crate) fn live_queue(&mut self, task: u32) -> bool {
        let Some(t) = self.mini.live_tasks.as_mut().filter(|t| task != 0 && t.len() < 64) else { return false };
        t.push_back(task);
        self.mini.live_count = (self.mini.live_count + 1) % 128;
        self.statics.insert((ENGINE.into(), format!("mini:tarea{}", self.mini.live_count).as_str().into(), OBJ.into()), task);
        true
    }

    /// Hace lo que espera su hilo hasta que entrega un fotograma.
    fn live_run(&mut self, l: &mut LiveWall) {
        self.mini.live_swapped = false;
        for _ in 0..64 {
            let Some(task) = self.mini.live_tasks.as_mut().and_then(|t| t.pop_front()) else { return };
            if let Err(e) = self.call_instance(task, "run", "()V", &[task]) { let why = self.describe_error(&e); eprintln!("fondo animado: {why}"); }
            let swapped = std::mem::take(&mut self.mini.live_swapped);
            let Some(c) = self.mini.gles.as_mut() else { continue };
            if swapped { l.scene = Some(c.frame()); self.force_render = true; return; }
            if !c.idle() { c.prepared(); }
        }
    }

    /// Lo que guarda Rust no lo ve el recolector: se ancla en variables estáticas.
    fn live_keep(&mut self, all: &[u32; 5]) {
        for (i, h) in all.iter().enumerate() { self.statics.insert((ENGINE.into(), format!("mini:{i}").as_str().into(), OBJ.into()), *h); }
    }

    fn live_start(&mut self, which: &str) -> Result<(), VmError> {
        let Some((package, class)) = which.split_once('/') else { return Ok(()) };
        let (package, class) = (package.to_string(), format!("L{};", plain(class)));
        let size = (self.display_width as u32, self.display_height as u32);
        let mut l = LiveWall { package: package.clone(), size, ..Default::default() };
        let made = self.as_package(&package, |vm| -> Result<LiveWall, VmError> {
            let (service, _) = vm.live_service(&package, &class)?;
            vm.mini.live_view = 0;
            vm.live_turn(&mut l, |vm, l| vm.live_born(l, service))?;
            l.touches = vm.obj_field(l.engine, ENGINE, "mini:touches", "I") != 0;
            Ok(l)
        });
        self.mini.live = Some(made?);
        self.log_framework(format!("fondo animado {which} en marcha"));
        Ok(())
    }

    fn live_born(&mut self, l: &mut LiveWall, service: u32) -> Result<(), VmError> {
        let size = l.size;
        l.engine = match self.call_instance(service, "onCreateEngine", "()Landroid/service/wallpaper/WallpaperService$Engine;", &[service])? { Outcome::ReturnObject(h) if h != 0 => h, _ => return Err(VmError::Runtime("onCreateEngine no devuelve nada".into())) };
        self.live_keep(&[service, l.engine, 0, 0, 0]);
        l.holder = match self.call_instance(l.engine, "getSurfaceHolder", "()Landroid/view/SurfaceHolder;", &[l.engine])? { Outcome::ReturnObject(h) => h, _ => 0 };
        self.call_instance(l.engine, "onCreate", "(Landroid/view/SurfaceHolder;)V", &[l.engine, l.holder])?;
        self.call_instance(l.engine, "onSurfaceCreated", "(Landroid/view/SurfaceHolder;)V", &[l.engine, l.holder])?;
        self.call_instance(l.engine, "onSurfaceChanged", "(Landroid/view/SurfaceHolder;III)V", &[l.engine, l.holder, 1, size.0, size.1])?;
        l.view = self.mini.live_view;
        if l.view == 0 { self.live_run(l); return Ok(()); }
        l.renderer = self.obj_field(l.view, GLVIEW, "gl:renderer", RENDERER);
        l.gl = self.alloc_object(GL_FULL)?;
        self.live_keep(&[service, l.engine, l.view, l.renderer, l.gl]);
        let config = self.alloc_object("Ljavax/microedition/khronos/egl/EGLConfig;")?;
        self.mini.gles = Some(gles2::Context::new(size.0, size.1));
        let r = self.call_instance(l.renderer, "onSurfaceCreated", "(Ljavax/microedition/khronos/opengles/GL10;Ljavax/microedition/khronos/egl/EGLConfig;)V", &[l.renderer, l.gl, config])
            .and_then(|_| self.call_instance(l.renderer, "onSurfaceChanged", "(Ljavax/microedition/khronos/opengles/GL10;II)V", &[l.renderer, l.gl, size.0, size.1]));
        if let Some(c) = &mut self.mini.gles { c.prepared(); }
        r.map(|_| ())
    }

    /// Empieza a verse uno antes de ponerlo.
    pub(crate) fn live_preview(&mut self, which: &str) -> Result<(), VmError> {
        self.live_stop();
        (self.mini.live_preview, self.mini.live_shown) = (true, true);
        // Su ventana es transparente: detrás va el fondo, no un color.
        if let Some(root) = self.content_view.as_mut() { (root.background, root.background_image) = (None, None); root.background_states.clear(); }
        self.services.layout_requested = true;
        let r = self.live_start(which);
        if r.is_err() { self.live_preview_end(); }
        r
    }

    pub(crate) fn live_preview_end(&mut self) {
        if !self.mini.live_preview { return; }
        self.live_stop();
        self.mini.live_preview = false;
        self.force_render = true;
    }

    /// En cada vuelta: empieza, se para o dibuja lo que toque.
    pub(crate) fn live_tick(&mut self) {
        // Con el botón de inicio, la vista previa se queda atrás.
        if self.mini.live_preview && self.mini_desktop_in_front() { self.live_preview_end(); }
        let front = if self.mini.live_preview { self.mini.live_shown } else { self.mini_desktop_in_front() };
        let shown = front && !self.is_locked() && crate::record::host_recording();
        if !std::mem::replace(&mut self.mini.live_read, true) { self.mini.live_wanted = self.settings_get("system", KEY).filter(|s| !s.is_empty()); }
        if self.mini.live.is_none() {
            let Some(which) = self.mini.live_wanted.clone().filter(|_| shown && !self.mini.live_preview) else { return };
            if let Err(e) = self.live_start(&which) {
                let why = self.describe_error(&e);
                eprintln!("fondo animado {which}: {why}");
                // No se insiste en cada vuelta: queda el fondo de siempre.
                self.mini.live_wanted = None;
                self.mini.gles = None;
                return;
            }
        }
        let Some(mut l) = self.mini.live.take() else { return };
        let package = l.package.clone();
        let r = self.as_package(&package, |vm| vm.live_step(&mut l, shown));
        self.mini.live = Some(l);
        if let Err(e) = r {
            let why = self.describe_error(&e);
            eprintln!("fondo animado {package}: {why}");
            self.live_stop();
            self.mini.live_wanted = None;
            self.force_render = true;
        }
    }

    fn live_step(&mut self, l: &mut LiveWall, shown: bool) -> Result<(), VmError> {
        self.mini.live_visible = shown;
        if l.visible != shown {
            l.visible = shown;
            self.live_turn(l, |vm, l| {
                let r = vm.call_instance(l.engine, "onVisibilityChanged", "(Z)V", &[l.engine, shown as u32]);
                // Al taparse, su hilo acaba lo que tenía y se para.
                if !shown { vm.live_run(l); vm.live_run(l); }
                r
            })?;
            l.next = None;
        }
        if !shown { return Ok(()); }
        let at = self.mini.wallpaper;
        if l.offset != Some(at) {
            l.offset = Some(at);
            let px = -(at * l.size.0 as f32) as i32;
            self.live_turn(l, |vm, l| vm.call_instance(l.engine, "onOffsetsChanged", "(FFFFII)V", &[l.engine, at.to_bits(), 0, LIVE_STEP.to_bits(), 0, px as u32, 0]))?;
        }
        let now = Instant::now();
        if l.next.is_some_and(|t| now < t) { return Ok(()); }
        if l.view == 0 {
            if !l.tasks.is_empty() { l.next = Some(now + FRAME); self.live_turn(l, |vm, l| vm.live_run(l)); }
            return Ok(());
        }
        let asked = self.obj_field(l.view, GLVIEW, "gl:requestRender", "I") != 0;
        let idle = self.obj_field(l.view, GLVIEW, "gl:renderModeSet", "I") != 0 && self.obj_field(l.view, GLVIEW, "gl:renderMode", "I") == 0 && !asked;
        if idle || l.context.is_none() || self.obj_field(l.view, GLVIEW, "gl:paused", "I") != 0 { return Ok(()); }
        self.set_obj_field(l.view, GLVIEW, "gl:requestRender", "I", 0);
        self.mini.live_rest = Some(Duration::ZERO);
        let r = self.live_turn(l, |vm, l| {
            let r = vm.call_instance(l.renderer, "onDrawFrame", "(Ljavax/microedition/khronos/opengles/GL10;)V", &[l.renderer, l.gl]);
            l.scene = vm.mini.gles.as_mut().map(|c| c.frame());
            r
        });
        // Lo que quería dormir la app entre fotogramas; como poco, 30 por segundo.
        let rest = self.mini.live_rest.take().unwrap_or_default();
        l.next = Some(now + rest.clamp(FRAME, Duration::from_millis(1000)));
        self.force_render = true;
        r.map(|_| ())
    }

    /// El dedo en el escritorio también es cosa del fondo, si lo quiere.
    pub(crate) fn live_touch(&mut self, phase: u8, x: i32, y: i32) {
        let Some(l) = self.mini.live.as_ref().filter(|l| l.visible && l.touches) else { return };
        let (engine, package) = (l.engine, l.package.clone());
        if phase == 0 && !self.home_free(x, y) { return; }
        let Some(root) = self.content_view.as_ref().map(|r| r.handle) else { return };
        let Some(event) = self.touch_event(root, match phase { 0 => 0, 1 => 2, _ => 1 }, x, y) else { return };
        let Some(mut l) = self.mini.live.take() else { return };
        let r = self.as_package(&package, |vm| vm.live_turn(&mut l, |vm, _| vm.call_instance(engine, "onTouchEvent", "(Landroid/view/MotionEvent;)V", &[engine, event])));
        self.mini.live = Some(l);
        if let Err(e) = r { let why = self.describe_error(&e); self.log_framework(format!("fondo animado, toque: {why}")); }
    }

    /// Un hilo de dibujo que se echa a dormir: aquí solo se apunta cuánto.
    pub(crate) fn live_rests(&mut self, ms: u64) -> bool {
        let Some(t) = &mut self.mini.live_rest else { return false };
        *t += Duration::from_millis(ms.min(1000));
        true
    }

    /// Hay un fondo animado dibujando: el anfitrión no se duerme.
    pub fn live_moving(&self) -> bool { self.mini.live.as_ref().is_some_and(|l| l.visible && l.context.is_some()) }

    pub(crate) fn live_scene(&self) -> Option<Arc<gles2::Live>> { self.mini.live.as_ref().filter(|l| l.visible)?.scene.clone() }

    /// Lo que pinta en un lienzo (`lockCanvas`), si no usa OpenGL.
    pub(crate) fn live_picture(&self) -> Option<GuiImage> {
        let l = self.mini.live.as_ref().filter(|l| l.visible && l.context.is_none())?;
        let b = self.obj_field(l.holder, HOLDER, "holder:bitmap", "Landroid/graphics/Bitmap;");
        self.bitmaps.get(&b).filter(|i| !i.pixels.is_empty()).cloned()
    }

    /// `WallpaperManager.sendWallpaperCommand`: un toque en el escritorio.
    pub(crate) fn live_command(&mut self, args: &[u32]) -> Result<(), VmError> {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let Some((engine, package)) = self.mini.live.as_ref().filter(|l| l.visible).map(|l| (l.engine, l.package.clone())) else { return Ok(()) };
        self.as_package(&package, |vm| vm.call_instance(engine, "onCommand", "(Ljava/lang/String;IIILandroid/os/Bundle;Z)Landroid/os/Bundle;", &[engine, a(2), a(3), a(4), a(5), a(6), 0])).map(|_| ())
    }
}

/// «Lcom/x/Y;», «com.x.Y» o «com/x/Y», todo igual.
fn plain(class: &str) -> String { class.trim_start_matches('L').trim_end_matches(';').replace('.', "/") }
