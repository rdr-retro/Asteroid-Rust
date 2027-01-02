//! Ubuntu GL10 subset. EGL offscreen surface, desktop compatibility OpenGL.
//! Resolve both libraries lazily so 2D applications need neither one.
#![allow(non_snake_case)]
use super::{gui::GuiImage, ObjectKind, Outcome, Vm};
#[cfg(all(target_env = "gnu", target_arch = "x86_64"))]
use libloading::Library;
use std::{
    ffi::{c_void, CStr},
    ptr::null_mut,
    sync::OnceLock,
};
type Handle = *mut c_void;
#[path = "gl11.rs"]
pub(crate) mod gl11;
#[path = "soft_gl.rs"]
mod soft;
const END: i32 = 0x3038;
const INVALID_OPERATION: u32 = 0x502;

macro_rules! api {
    ($($name:ident($($arg:ty),*) $(-> $ret:ty)?;)+) => {
        struct Api {
            #[cfg(all(target_env = "gnu", target_arch = "x86_64"))]
            _libs: Option<(Library, Library)>,
            $($name: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)+
        }
        impl Api {
            #[cfg(all(target_env = "gnu", target_arch = "x86_64"))]
            unsafe fn load() -> Result<Self, libloading::Error> {
                let egl = Library::new("libEGL.so.1")?;
                let gl = Library::new("libGL.so.1")?;
                Ok(Self {
                    $($name: {
                        let name = stringify!($name);
                        let lib = if name.starts_with("egl") { &egl } else { &gl };
                        *lib.get(name.as_bytes())?
                    },)+
                    _libs: Some((egl, gl)),
                })
            }
            /// Sin controlador de OpenGL: las nuestras.
            fn soft() -> Self { Self { $($name: soft::$name,)+ #[cfg(all(target_env = "gnu", target_arch = "x86_64"))] _libs: None } }
        }
    };
}
api! {
    eglGetPlatformDisplay(u32,Handle,*const isize) -> Handle;
    eglInitialize(Handle,*mut i32,*mut i32) -> u32;
    eglBindAPI(u32) -> u32;
    eglChooseConfig(Handle,*const i32,*mut Handle,i32,*mut i32) -> u32;
    eglCreatePbufferSurface(Handle,Handle,*const i32) -> Handle;
    eglCreateContext(Handle,Handle,Handle,*const i32) -> Handle;
    eglMakeCurrent(Handle,Handle,Handle,Handle) -> u32;
    eglGetCurrentContext() -> Handle;
    eglDestroySurface(Handle,Handle) -> u32;
    eglDestroyContext(Handle,Handle) -> u32;
    glGetString(u32) -> *const i8;
    glGetError() -> u32;
    glViewport(i32,i32,i32,i32);
    glClearColor(f32,f32,f32,f32);
    glClearDepth(f64);
    glClear(u32);
    glEnable(u32);
    glDisable(u32);
    glDepthFunc(u32);
    glBlendFunc(u32,u32);
    glShadeModel(u32);
    glMatrixMode(u32);
    glLoadIdentity();
    glPushMatrix();
    glPopMatrix();
    glFrustum(f64,f64,f64,f64,f64,f64);
    glOrtho(f64,f64,f64,f64,f64,f64);
    glTranslatef(f32,f32,f32);
    glRotatef(f32,f32,f32,f32);
    glScalef(f32,f32,f32);
    glColor4f(f32,f32,f32,f32);
    glEnableClientState(u32);
    glDisableClientState(u32);
    glVertexPointer(i32,u32,i32,*const c_void);
    glDrawArrays(u32,i32,i32);
    glDrawElements(u32,i32,u32,*const c_void);
    glColorPointer(i32,u32,i32,*const c_void);
    glTexCoordPointer(i32,u32,i32,*const c_void);
    glNormalPointer(u32,i32,*const c_void);
    glActiveTexture(u32);
    glClientActiveTexture(u32);
    glGenTextures(i32,*mut u32);
    glDeleteTextures(i32,*const u32);
    glBindTexture(u32,u32);
    glTexParameteri(u32,u32,i32);
    glTexEnvf(u32,u32,f32);
    glTexEnvfv(u32,u32,*const f32);
    glTexImage2D(u32,i32,i32,i32,i32,i32,u32,u32,*const c_void);
    glTexSubImage2D(u32,i32,i32,i32,i32,i32,u32,u32,*const c_void);
    glCopyTexImage2D(u32,i32,u32,i32,i32,i32,i32,i32);
    glCopyTexSubImage2D(u32,i32,i32,i32,i32,i32,i32,i32);
    glPixelStorei(u32,i32);
    glScissor(i32,i32,i32,i32);
    glDepthMask(u8);
    glColorMask(u8,u8,u8,u8);
    glAlphaFunc(u32,f32);
    glCullFace(u32);
    glFrontFace(u32);
    glHint(u32,u32);
    glLineWidth(f32);
    glPointSize(f32);
    glPolygonOffset(f32,f32);
    glLogicOp(u32);
    glStencilFunc(u32,i32,u32);
    glStencilOp(u32,u32,u32);
    glStencilMask(u32);
    glClearStencil(i32);
    glNormal3f(f32,f32,f32);
    glMultiTexCoord4f(u32,f32,f32,f32,f32);
    glLightf(u32,u32,f32);
    glLightfv(u32,u32,*const f32);
    glLightModelf(u32,f32);
    glLightModelfv(u32,*const f32);
    glMaterialf(u32,u32,f32);
    glMaterialfv(u32,u32,*const f32);
    glFogf(u32,f32);
    glFogfv(u32,*const f32);
    glLoadMatrixf(*const f32);
    glMultMatrixf(*const f32);
    glGetIntegerv(u32,*mut i32);
    glGetFloatv(u32,*mut f32);
    glReadPixels(i32,i32,i32,i32,u32,u32,Handle);
    glFinish();
    glFlush();
}

pub(crate) use soft::passes;

pub(crate) struct Surface {
    api: &'static Api,
    display: Handle,
    config: Handle,
    surface: Handle,
    context: Handle,
    pub size: (usize, usize),
    pub renderer: String,
    es1: gl11::State,
    error: u32,
}

// SAFETY: handles are owned exclusively by Surface. Every entry point
// releases its thread-local EGL binding before the VM can move threads.
unsafe impl Send for Surface {}

struct Binding(&'static Api, Handle);
impl Drop for Binding {
    fn drop(&mut self) {
        unsafe {
            (self.0.eglMakeCurrent)(self.1, null_mut(), null_mut(), null_mut());
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            if !self.context.is_null() {
                if (self.api.eglGetCurrentContext)() == self.context {
                    (self.api.eglMakeCurrent)(self.display, null_mut(), null_mut(), null_mut());
                }
                (self.api.eglDestroyContext)(self.display, self.context);
            }
            if !self.surface.is_null() {
                (self.api.eglDestroySurface)(self.display, self.surface);
            }
        }
    }
}

impl Surface {
    pub fn new(w: usize, h: usize) -> Result<Self, String> {
        if w == 0 || h == 0 || w > 4096 || h > 4096 || w * h > 8_388_608 {
            return Err("tamaño fuera de límites".into());
        }
        static API: OnceLock<Result<Api, String>> = OnceLock::new();
        let a = API
            // `A2_GL=software` las usa aunque haya tarjeta, para comparar.
            .get_or_init(|| {
                #[cfg(all(target_env = "gnu", target_arch = "x86_64"))]
                if std::env::var_os("A2_GL").is_none_or(|v| v != "software") {
                    if let Ok(api) = unsafe { Api::load() } { return Ok(api); }
                }
                Ok(Api::soft())
            })
            .as_ref()
            .map_err(Clone::clone)?;
        unsafe {
            // EGL_PLATFORM_SURFACELESS_MESA, shared process display.
            let d = (a.eglGetPlatformDisplay)(0x31dd, null_mut(), null_mut());
            if d.is_null()
                || (a.eglInitialize)(d, null_mut(), null_mut()) == 0
                || (a.eglBindAPI)(0x30a2) == 0
            {
                return Err("EGL sin OpenGL de escritorio".into());
            }
            // Pbuffer, OpenGL, depth >=16 and RGBA8.
            let attrs = [
                0x3033, 1, 0x3040, 8, 0x3025, 16, 0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, END,
            ];
            let mut cfg = null_mut();
            let mut n = 0;
            if (a.eglChooseConfig)(d, attrs.as_ptr(), &mut cfg, 1, &mut n) == 0 || n != 1 {
                return Err("EGL sin configuración RGBA con profundidad".into());
            }
            let dims = [0x3057, w as i32, 0x3056, h as i32, END];
            let mut s = Self {
                api: a,
                display: d,
                surface: (a.eglCreatePbufferSurface)(d, cfg, dims.as_ptr()),
                context: (a.eglCreateContext)(d, cfg, null_mut(), null_mut()),
                config: cfg,
                size: (w, h),
                renderer: String::new(),
                es1: gl11::State::default(),
                error: 0,
            };
            if s.surface.is_null() || s.context.is_null() {
                return Err("no se pudo activar el contexto EGL".into());
            }
            let _current = s.bind().ok_or("eglMakeCurrent falló")?;
            let name = (a.glGetString)(0x1f01);
            if name.is_null() {
                return Err("GL_RENDERER ausente".into());
            }
            s.renderer = CStr::from_ptr(name.cast()).to_string_lossy().into_owned();
            (a.glClearColor)(0., 0., 0., 1.);
            (a.glClear)(0x4100);
            Ok(s)
        }
    }
    /// Otro tamaño con el mismo contexto: las texturas siguen ahí, como en Android.
    pub fn resize(&mut self, w: usize, h: usize) -> bool {
        if w == 0 || h == 0 || w > 4096 || h > 4096 || w * h > 8_388_608 { return false; }
        let dims = [0x3057, w as i32, 0x3056, h as i32, END];
        // SAFETY: la superficie vieja se suelta sin estar puesta en ningún hilo.
        unsafe {
            let new = (self.api.eglCreatePbufferSurface)(self.display, self.config, dims.as_ptr());
            if new.is_null() { return false; }
            (self.api.eglDestroySurface)(self.display, std::mem::replace(&mut self.surface, new));
        }
        self.size = (w, h);
        true
    }
    fn bind(&self) -> Option<Binding> {
        unsafe {
            if (self.api.eglBindAPI)(0x30a2) == 0 || !(self.api.eglGetCurrentContext)().is_null() {
                return None;
            }
            ((self.api.eglMakeCurrent)(self.display, self.surface, self.surface, self.context) != 0)
                .then(|| Binding(self.api, self.display))
        }
    }
    /// Lo dibujado, en órdenes, si las funciones son las nuestras.
    pub(crate) fn orders(&self) -> Option<Vec<(crate::record::Op, Option<std::sync::Arc<crate::record::Texture>>)>> {
        if self.renderer != soft::NAME { return None; }
        let _current = self.bind()?;
        soft::take_orders()
    }
    pub fn read(&self, img: &mut GuiImage) -> Result<(), String> {
        let (w, h) = self.size;
        if (img.width, img.height) != self.size || img.pixels.len() != w * h {
            return Err("superficie GL incompatible".into());
        }
        let _current = self.bind().ok_or("eglMakeCurrent falló")?;
        // BGRA maps directly to ARGB u32 on little endian x86_64.
        unsafe {
            (self.api.glReadPixels)(
                0,
                0,
                w as i32,
                h as i32,
                0x80e1,
                0x1401,
                img.pixels.as_mut_ptr().cast(),
            );
        }
        for y in 0..h / 2 {
            let (top, bottom) = img.pixels.split_at_mut((h - 1 - y) * w);
            top[y * w..(y + 1) * w].swap_with_slice(&mut bottom[..w]);
        }
        Ok(())
    }
    fn fail(&mut self, code: u32) -> Outcome {
        if std::env::var_os("A2_GL").is_some() { eprintln!("GL: error {code:#x}"); }
        if self.error == 0 {
            self.error = code;
        }
        Outcome::ReturnVoid
    }
    pub fn call(&mut self, vm: &mut Vm, name: &str, args: &[u32]) -> Outcome {
        let a = self.api;
        let u = |i: usize| args.get(i).copied().unwrap_or(0);
        let f = |i| f32::from_bits(u(i));
        let d = |i| f(i) as f64;
        let Some(_current) = self.bind() else {
            if name == "glGetError" {
                return Outcome::ReturnInt(INVALID_OPERATION as i32);
            }
            return self.fail(INVALID_OPERATION);
        };
        unsafe {
            match name {
                "glGetError" => {
                    return Outcome::ReturnInt(if self.error != 0 {
                        std::mem::take(&mut self.error)
                    } else {
                        (a.glGetError)()
                    } as i32)
                }
                "glViewport" => { self.es1_viewport([u(1) as i32, u(2) as i32, u(3) as i32, u(4) as i32]); (a.glViewport)(u(1) as i32, u(2) as i32, u(3) as i32, u(4) as i32) }
                "glClearColor" => (a.glClearColor)(f(1), f(2), f(3), f(4)),
                "glClearDepthf" => (a.glClearDepth)(d(1)),
                "glClear" => (a.glClear)(u(1)),
                "glDepthFunc" => (a.glDepthFunc)(u(1)),
                "glBlendFunc" => (a.glBlendFunc)(u(1), u(2)),
                "glShadeModel" => (a.glShadeModel)(u(1)),
                "glMatrixMode" => { self.es1_mode(u(1)); (a.glMatrixMode)(u(1)) }
                "glLoadIdentity" => (a.glLoadIdentity)(),
                "glPushMatrix" => (a.glPushMatrix)(),
                "glPopMatrix" => (a.glPopMatrix)(),
                "glFrustumf" => (a.glFrustum)(d(1), d(2), d(3), d(4), d(5), d(6)),
                "glOrthof" => (a.glOrtho)(d(1), d(2), d(3), d(4), d(5), d(6)),
                "glTranslatef" => (a.glTranslatef)(f(1), f(2), f(3)),
                "glRotatef" => (a.glRotatef)(f(1), f(2), f(3), f(4)),
                "glScalef" => (a.glScalef)(f(1), f(2), f(3)),
                "glColor4f" => (a.glColor4f)(f(1), f(2), f(3), f(4)),
                "glFlush" => (a.glFlush)(),
                "glFinish" => (a.glFinish)(),
                _ => return self.es1_call(vm, name, args),
            }
        }
        Outcome::ReturnVoid
    }
}
