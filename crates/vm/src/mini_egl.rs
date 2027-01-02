//! EGL para los fondos animados que llevan OpenGL por su cuenta: piden pantalla,
//! contexto y superficie, y entregan cada fotograma con `eglSwapBuffers`. El
//! lienzo de verdad es el de `gles2`; aquí solo se contesta lo que esperan.
use super::*;

const OBJ: &str = "Ljava/lang/Object;";
const EGL10: &str = "Ljavax/microedition/khronos/egl/EGL10;";
const EGL11: &str = "Ljavax/microedition/khronos/egl/EGL11;";
const EGL14: &str = "Landroid/opengl/EGL14;";
/// Pantalla, configuración, contexto y superficie.
const KINDS: [&str; 4] = ["Display", "Config", "Context", "Surface"];
const J: &str = "Ljavax/microedition/khronos/egl/EGL";
const A: &str = "Landroid/opengl/EGL";

fn class(new: bool, kind: usize) -> String { format!("{}{};", if new { A } else { J }, KINDS[kind]) }
pub(crate) fn ours(d: &str) -> bool { matches!(d, EGL10 | EGL11 | EGL14) || [false, true].iter().any(|n| (0..4).any(|k| class(*n, k) == d)) }

impl Vm {
    pub(crate) fn register_mini_egl(&mut self) {
        let m = |n: &str, s: &str, access: u32| MethodInfo { name: n.into(), access_flags: access, signature: s.into(), kind: MethodKind::Native(NativeFn::MiniFn) };
        let put = |vm: &mut Vm, d: &str, sup: &str, methods: Vec<MethodInfo>| { vm.classes.insert(d.into(), ClassInfo { descriptor: d.into(), superclass: Some(sup.into()), static_fields: vec![], instance_fields: vec![], methods }); };
        // `#` es el desplazamiento que EGL14 pone detrás de cada vector.
        const API: &str = "eglChooseConfig (D[I#[G#I[I#)Z|eglGetConfigs (D[G#I[I#)Z|eglGetConfigAttrib (DGI[I#)Z|eglCreateContext (DGX[I#)X|eglCreateWindowSurface (DGO[I#)S|eglCreatePbufferSurface (DG[I#)S|eglDestroyContext (DX)Z\
|eglDestroySurface (DS)Z|eglGetCurrentContext ()X|eglGetCurrentDisplay ()D|eglGetCurrentSurface (I)S|eglGetError ()I|eglMakeCurrent (DSSX)Z|eglQueryContext (DXI[I#)Z|eglQueryString (DI)T|eglQuerySurface (DSI[I#)Z\
|eglSwapBuffers (DS)Z|eglTerminate (D)Z|eglWaitGL ()Z|eglWaitNative (IO)Z";
        for new in [false, true] {
            let mut methods: Vec<MethodInfo> = API.split('|').filter_map(|l| l.split_once(' ')).map(|(n, s)| {
                let s: String = s.chars().map(|c| match c { 'D' => class(new, 0), 'G' => class(new, 1), 'X' => class(new, 2), 'S' => class(new, 3), 'O' => OBJ.into(), 'T' => "Ljava/lang/String;".into(), '#' => if new { "I".into() } else { String::new() }, c => c.to_string() }).collect();
                m(n, &s, if new { 9 } else { 1 })
            }).collect();
            let d = class(new, 0);
            if new {
                methods.extend([m("eglGetDisplay", &format!("(I){d}"), 9), m("eglInitialize", &format!("({d}[II[II)Z"), 9), m("eglSwapInterval", &format!("({d}I)Z"), 9), m("eglBindAPI", "(I)Z", 9), m("eglQueryAPI", "()I", 9), m("eglReleaseThread", "()Z", 9), m("eglSurfaceAttrib", &format!("({d}{}II)Z", class(true, 3)), 9), m("eglWaitNative", "(I)Z", 9)]);
                put(self, EGL14, OBJ, methods);
            } else {
                methods.extend([m("eglGetDisplay", &format!("({OBJ}){d}"), 1), m("eglInitialize", &format!("({d}[I)Z"), 1), m("eglCopyBuffers", &format!("({d}{}{OBJ})Z", class(false, 3)), 1)]);
                put(self, "Ljavax/microedition/khronos/egl/EGL;", OBJ, vec![]);
                put(self, EGL10, "Ljavax/microedition/khronos/egl/EGL;", methods);
                put(self, EGL11, EGL10, vec![]);
            }
            for k in 0..4 {
                let mut own = vec![m("equals", "(Ljava/lang/Object;)Z", 1), m("hashCode", "()I", 1)];
                if new { own.extend([m("getNativeHandle", "()J", 1), m("getHandle", "()I", 1)]); }
                if !new && k == 2 { own.extend([m("getEGL", "()Ljavax/microedition/khronos/egl/EGL;", 9), m("getGL", "()Ljavax/microedition/khronos/opengles/GL;", 1)]); }
                put(self, &class(new, k), OBJ, own);
            }
            let owner = if new { EGL14 } else { EGL10 };
            for (k, n) in [(0, "EGL_NO_DISPLAY"), (2, "EGL_NO_CONTEXT"), (3, "EGL_NO_SURFACE")] {
                let d = class(new, k);
                if self.statics.contains_key(&(owner.into(), n.into(), d.as_str().into())) { continue; }
                if let Ok(h) = self.alloc_object(&d) { self.set_static(owner, n, &d, h); }
            }
        }
        self.classes.entry("Ljavax/microedition/khronos/opengles/GL;".into()).or_insert_with(|| ClassInfo { descriptor: "Ljavax/microedition/khronos/opengles/GL;".into(), superclass: Some(OBJ.into()), static_fields: vec![], instance_fields: vec![], methods: vec![] });
        if !self.statics.contains_key(&(EGL10.into(), "EGL_DEFAULT_DISPLAY".into(), OBJ.into())) {
            if let Ok(h) = self.alloc_object(OBJ) { self.set_static(EGL10, "EGL_DEFAULT_DISPLAY", OBJ, h); }
        }
    }

    /// El objeto de cada clase: siempre el mismo, así se comparan bien.
    fn mini_egl_one(&mut self, new: bool, kind: usize) -> Result<Outcome, VmError> {
        let (owner, d, name) = (if new { EGL14 } else { EGL10 }, class(new, kind), format!("mini:{kind}"));
        let key = (owner.into(), name.as_str().into(), d.as_str().into());
        if let Some(h) = self.statics.get(&key) { return Ok(Outcome::ReturnObject(*h)); }
        let h = self.alloc_object(&d)?;
        // En los demás equipos, lo que los distingue de EGL_NO_…
        self.set_obj_field(h, &d, "egl:lo", "I", 1);
        self.statics.insert(key, h);
        Ok(Outcome::ReturnObject(h))
    }

    pub(crate) fn mini_egl_call(&mut self, declaring: &str, args: &[u32], name: &str) -> Result<Outcome, VmError> {
        let yes = |b: bool| Ok(Outcome::ReturnInt(b as i32));
        #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
        if self.mini.live_tasks.is_none() {
            if let Some(r) = self.egl_java_call(declaring, args, name) { return r; }
        }
        let new = declaring.starts_with("Landroid/");
        let root = matches!(declaring, EGL10 | EGL11 | EGL14);
        let a = |i: usize| args.get(i + (root && !new) as usize).copied().unwrap_or(0);
        if !root {
            return match name {
                "equals" => yes(a(0) == a(1)),
                "hashCode" | "getHandle" => Ok(Outcome::ReturnInt(a(0) as i32)),
                "getNativeHandle" => Ok(Outcome::ReturnWide(i64::from(a(0)))),
                "getEGL" => self.alloc_object(EGL10).map(Outcome::ReturnObject),
                // El mismo objeto que da `GLSurfaceView`: sirve de GL10 y de GL11.
                _ => self.alloc_object("Ljavax/microedition/khronos/opengles/GL11ExtensionPack;").map(Outcome::ReturnObject),
            };
        }
        let size = (self.display_width as u32, self.display_height as u32);
        // Un vector de salida y, en EGL14, desde dónde.
        let from = |i: usize| if new { a(i) as usize } else { 0 };
        // Fuera del turno del fondo no hay lienzo que dar.
        let here = self.mini.live_tasks.is_some();
        match name {
            "eglGetError" => Ok(Outcome::ReturnInt(0x3000)),
            "eglQueryAPI" => Ok(Outcome::ReturnInt(0x30a0)),
            "eglGetDisplay" | "eglGetCurrentDisplay" => self.mini_egl_one(new, 0),
            "eglInitialize" => {
                if new { self.gl_answer(a(1), a(2) as usize, &[1]); self.gl_answer(a(3), a(4) as usize, &[4]); } else if self.array_len(a(1)).is_some_and(|n| n > 1) { self.gl_answer(a(1), 0, &[1, 4]); }
                yes(here)
            }
            "eglChooseConfig" | "eglGetConfigs" => {
                let out = match (name == "eglChooseConfig", new) { (true, true) => 3, (true, false) => 2, _ => 1 };
                let (at, count) = (from(out + 1), out + 2 + new as usize);
                if a(out) != 0 && self.array_len(a(out)).is_some_and(|n| n > at) {
                    if let Outcome::ReturnObject(h) = self.mini_egl_one(new, 1)? { self.array_set_at(a(out), at, u64::from(h))?; }
                }
                if a(count) != 0 { self.gl_answer(a(count), from(count + 1), &[1]); }
                yes(here)
            }
            "eglGetConfigAttrib" | "eglQueryContext" | "eglQuerySurface" => {
                let v = match a(2) { 0x3020 => 32, 0x3021..=0x3024 => 8, 0x3025 => 24, 0x3026 => 8, 0x3028 | 0x302e => 1, 0x3033 | 0x3040 => 5, 0x3098 => 2, 0x303f => 0x308e, 0x3057 if name == "eglQuerySurface" => size.0, 0x3056 if name == "eglQuerySurface" => size.1, _ => 0 };
                self.gl_answer(a(3), from(4), &[v]);
                yes(true)
            }
            "eglCreateContext" => {
                if here && self.mini.gles.is_none() { self.mini.gles = Some(gles2::Context::new(size.0, size.1)); }
                self.mini_egl_one(new, 2)
            }
            "eglGetCurrentContext" => self.mini_egl_one(new, 2),
            "eglCreateWindowSurface" | "eglCreatePbufferSurface" | "eglGetCurrentSurface" => self.mini_egl_one(new, 3),
            "eglQueryString" => Ok(Outcome::ReturnObject(self.alloc_string(if a(1) == 0x3054 { "1.4 ASTEROID" } else { "" }))),
            "eglSwapBuffers" => { self.mini.live_swapped = true; yes(here) }
            _ => yes(true),
        }
    }
}
