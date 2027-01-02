//! OpenGL ES 2 para las apps del Galaxy Mini. Aquí no se dibuja: se apunta lo
//! que pide la app y lo hace el motor de la GPU en un lienzo suyo. La pareja es
//! `tools/galaxy-m11/gpu/gles.h`: los números cambian a la vez.
use super::*;
use std::sync::Arc;

pub(crate) const GLES20: &str = "Landroid/opengl/GLES20;";
const ARRAYS: u32 = 0x8892;
const ELEMENTS: u32 = 0x8893;

/// Nombre y firma de todo lo que se atiende.
const API: &str = "glActiveTexture (I)V|glAttachShader (II)V|glBindAttribLocation (IILjava/lang/String;)V|glBindBuffer (II)V|glBindFramebuffer (II)V|glBindRenderbuffer (II)V|glBindTexture (II)V\
|glBlendColor (FFFF)V|glBlendEquation (I)V|glBlendEquationSeparate (II)V|glBlendFunc (II)V|glBlendFuncSeparate (IIII)V|glBufferData (IILjava/nio/Buffer;I)V|glBufferSubData (IIILjava/nio/Buffer;)V\
|glCheckFramebufferStatus (I)I|glClear (I)V|glClearColor (FFFF)V|glClearDepthf (F)V|glClearStencil (I)V|glColorMask (ZZZZ)V|glCompileShader (I)V|glCopyTexImage2D (IIIIIIII)V|glCopyTexSubImage2D (IIIIIIII)V\
|glCreateProgram ()I|glCreateShader (I)I|glCullFace (I)V|glDeleteBuffers (I[II)V|glDeleteBuffers (ILjava/nio/IntBuffer;)V|glDeleteFramebuffers (I[II)V|glDeleteFramebuffers (ILjava/nio/IntBuffer;)V|glDeleteProgram (I)V\
|glDeleteRenderbuffers (I[II)V|glDeleteRenderbuffers (ILjava/nio/IntBuffer;)V|glDeleteShader (I)V|glDeleteTextures (I[II)V|glDeleteTextures (ILjava/nio/IntBuffer;)V|glDepthFunc (I)V|glDepthMask (Z)V|glDepthRangef (FF)V\
|glDetachShader (II)V|glDisable (I)V|glDisableVertexAttribArray (I)V|glDrawArrays (III)V|glDrawElements (IIII)V|glDrawElements (IIILjava/nio/Buffer;)V|glEnable (I)V|glEnableVertexAttribArray (I)V|glFinish ()V|glFlush ()V\
|glFramebufferRenderbuffer (IIII)V|glFramebufferTexture2D (IIIII)V|glFrontFace (I)V|glGenBuffers (I[II)V|glGenBuffers (ILjava/nio/IntBuffer;)V|glGenFramebuffers (I[II)V|glGenFramebuffers (ILjava/nio/IntBuffer;)V\
|glGenRenderbuffers (I[II)V|glGenRenderbuffers (ILjava/nio/IntBuffer;)V|glGenTextures (I[II)V|glGenTextures (ILjava/nio/IntBuffer;)V|glGenerateMipmap (I)V|glGetAttribLocation (ILjava/lang/String;)I|glGetError ()I\
|glGetIntegerv (I[II)V|glGetIntegerv (ILjava/nio/IntBuffer;)V|glGetProgramInfoLog (I)Ljava/lang/String;|glGetProgramiv (II[II)V|glGetProgramiv (IILjava/nio/IntBuffer;)V|glGetShaderInfoLog (I)Ljava/lang/String;\
|glGetShaderiv (II[II)V|glGetShaderiv (IILjava/nio/IntBuffer;)V|glGetString (I)Ljava/lang/String;|glGetUniformLocation (ILjava/lang/String;)I|glHint (II)V|glIsBuffer (I)Z|glIsEnabled (I)Z|glIsFramebuffer (I)Z|glIsProgram (I)Z\
|glIsRenderbuffer (I)Z|glIsShader (I)Z|glIsTexture (I)Z|glLineWidth (F)V|glLinkProgram (I)V|glPixelStorei (II)V|glPolygonOffset (FF)V|glReadPixels (IIIIIILjava/nio/Buffer;)V|glReleaseShaderCompiler ()V\
|glRenderbufferStorage (IIII)V|glSampleCoverage (FZ)V|glScissor (IIII)V|glShaderSource (ILjava/lang/String;)V|glStencilFunc (III)V|glStencilMask (I)V|glStencilOp (III)V|glTexImage2D (IIIIIIIILjava/nio/Buffer;)V\
|glTexParameterf (IIF)V|glTexParameteri (III)V|glTexSubImage2D (IIIIIIIILjava/nio/Buffer;)V|glUniform1f (IF)V|glUniform2f (IFF)V|glUniform3f (IFFF)V|glUniform4f (IFFFF)V|glUniform1i (II)V|glUniform2i (III)V\
|glUniform3i (IIII)V|glUniform4i (IIIII)V|glUniform1fv (II[FI)V|glUniform2fv (II[FI)V|glUniform3fv (II[FI)V|glUniform4fv (II[FI)V|glUniform1fv (IILjava/nio/FloatBuffer;)V|glUniform2fv (IILjava/nio/FloatBuffer;)V\
|glUniform3fv (IILjava/nio/FloatBuffer;)V|glUniform4fv (IILjava/nio/FloatBuffer;)V|glUniform1iv (II[II)V|glUniform2iv (II[II)V|glUniform3iv (II[II)V|glUniform4iv (II[II)V|glUniformMatrix2fv (IIZ[FI)V\
|glUniformMatrix3fv (IIZ[FI)V|glUniformMatrix4fv (IIZ[FI)V|glUniformMatrix2fv (IIZLjava/nio/FloatBuffer;)V|glUniformMatrix3fv (IIZLjava/nio/FloatBuffer;)V|glUniformMatrix4fv (IIZLjava/nio/FloatBuffer;)V|glUseProgram (I)V\
|glValidateProgram (I)V|glVertexAttrib1f (IF)V|glVertexAttrib2f (IFF)V|glVertexAttrib3f (IFFF)V|glVertexAttrib4f (IFFFF)V|glVertexAttribPointer (IIIZII)V|glVertexAttribPointer (IIIZILjava/nio/Buffer;)V|glViewport (IIII)V";

/// Las que pasan tal cual, con sus números.
fn plain(name: &str) -> Option<u32> {
    Some(match name {
        "glActiveTexture" => 1, "glAttachShader" => 2, "glBindFramebuffer" => 5, "glBindRenderbuffer" => 6, "glBindTexture" => 7, "glBlendColor" => 8, "glBlendEquation" => 9, "glBlendEquationSeparate" => 10,
        "glBlendFunc" => 11, "glBlendFuncSeparate" => 12, "glClear" => 16, "glClearColor" => 17, "glClearDepthf" => 18, "glClearStencil" => 19, "glColorMask" => 20, "glCompileShader" => 21, "glCopyTexImage2D" => 22,
        "glCopyTexSubImage2D" => 23, "glCullFace" => 26, "glDeleteProgram" => 29, "glDeleteShader" => 31, "glDepthFunc" => 33, "glDepthMask" => 34, "glDepthRangef" => 35, "glDetachShader" => 36, "glDisable" => 37,
        "glDisableVertexAttribArray" => 38, "glDrawArrays" => 39, "glEnable" => 42, "glEnableVertexAttribArray" => 43, "glFramebufferRenderbuffer" => 44, "glFramebufferTexture2D" => 45, "glFrontFace" => 46,
        "glGenerateMipmap" => 47, "glLineWidth" => 51, "glLinkProgram" => 52, "glPixelStorei" => 53, "glPolygonOffset" => 54, "glRenderbufferStorage" => 55, "glSampleCoverage" => 56, "glScissor" => 57,
        "glStencilFunc" => 59, "glStencilMask" => 60, "glStencilOp" => 61, "glTexParameterf" => 63, "glTexParameteri" => 64, "glUseProgram" => 69, "glViewport" => 73,
        _ => return None,
    })
}
/// Las que traen o preparan algo que luego hace falta: no se pueden perder.
fn keeps(op: u32) -> bool { matches!(op, 2 | 3 | 13 | 14 | 21 | 24 | 25 | 44 | 45 | 47..=49 | 52 | 55 | 58 | 62..=65) }

/// Lo que una app dibuja, listo para el motor.
#[derive(Debug)]
pub struct Live {
    pub id: u32,
    pub width: u32,
    pub height: u32,
    /// Lo que prepara el lienzo desde cero.
    pub base: Arc<Vec<u32>>,
    /// Los últimos fotogramas, con su número.
    pub frames: Vec<(u64, Arc<Vec<u32>>)>,
}
impl Live { pub fn last(&self) -> u64 { self.frames.last().map_or(0, |f| f.0) } }

/// El contexto de una app.
pub(crate) struct Context {
    id: u32,
    size: (u32, u32),
    words: Vec<u32>,
    /// Lo de ahora hay que repetirlo si el motor empieza de nuevo.
    lasting: bool,
    base: Vec<u32>,
    sent_base: Option<Arc<Vec<u32>>>,
    frames: Vec<(u64, Arc<Vec<u32>>)>,
    count: u64,
    next: u32,
    spot: u32,
    /// Atributos (bajo 1) y uniformes (bajo 0) ya preguntados.
    places: HashMap<(u32, u32, String), i32>,
    pub(crate) bound: [u32; 2],
    /// Lo de OpenGL ES 1, si la app lo usa.
    pub(crate) fixed: Option<Box<gles1::Fixed>>,
}

impl Context {
    pub(crate) fn new(width: u32, height: u32) -> Context {
        static ID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
        Context { id: ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed), size: (width, height), words: vec![], lasting: false, base: vec![], sent_base: None, frames: vec![], count: 0, next: 1, spot: 16, places: HashMap::new(), bound: [0; 2], fixed: None }
    }

    pub(crate) fn name(&mut self) -> u32 { self.next += 1; self.next - 1 }
    pub(crate) fn place(&mut self) -> u32 { self.spot += 1; self.spot - 1 }
    pub(crate) fn idle(&self) -> bool { self.words.is_empty() }

    pub(crate) fn put(&mut self, op: u32, parts: &[&[u32]]) {
        self.lasting |= keeps(op);
        self.words.extend([op, parts.iter().map(|p| p.len() as u32).sum()]);
        for p in parts { self.words.extend_from_slice(p); }
    }

    /// Fin de la preparación (`onSurfaceCreated`, `onSurfaceChanged`).
    pub(crate) fn prepared(&mut self) { self.base.append(&mut self.words); self.lasting = false; self.sent_base = None; }

    /// Fin de un fotograma.
    pub(crate) fn frame(&mut self) -> Arc<Live> {
        self.count += 1;
        // Lo que crea a mitad de camino también lo necesita un motor nuevo.
        const MOST: usize = 12 << 20;
        if std::mem::take(&mut self.lasting) && self.base.len() + self.words.len() < MOST { self.base.extend_from_slice(&self.words); self.sent_base = None; }
        self.frames.push((self.count, Arc::new(std::mem::take(&mut self.words))));
        if self.frames.len() > 6 { self.frames.remove(0); }
        let base = self.sent_base.get_or_insert_with(|| Arc::new(self.base.clone())).clone();
        Arc::new(Live { id: self.id, width: self.size.0, height: self.size.1, base, frames: self.frames.clone() })
    }
}

/// Un texto acabado en cero, en palabras.
pub(crate) fn text(s: &str) -> Vec<u32> { pack(&[s.as_bytes(), &[0]].concat()) }
pub(crate) fn pack(b: &[u8]) -> Vec<u32> { b.chunks(4).map(|c| { let mut w = [0; 4]; w[..c.len()].copy_from_slice(c); u32::from_le_bytes(w) }).collect() }

/// Bytes de un píxel según su formato y su tipo.
fn texel(format: u32, kind: u32) -> usize {
    match kind { 0x8363 | 0x8033 | 0x8034 => 2, _ => match format { 0x1906 | 0x1909 => 1, 0x190a => 2, 0x1907 => 3, _ => 4 } }
}

impl Vm {
    pub(crate) fn register_gles2(&mut self) {
        let methods = API.split('|').filter_map(|l| l.split_once(' ')).map(|(n, s)| MethodInfo { name: n.into(), access_flags: 9, signature: s.into(), kind: MethodKind::Native(NativeFn::MiniFn) }).collect();
        self.classes.insert(GLES20.into(), ClassInfo { descriptor: GLES20.into(), superclass: Some("Ljava/lang/Object;".into()), static_fields: vec![], instance_fields: vec![], methods });
    }

    /// Los bytes de un búfer de Java, desde donde va.
    pub(crate) fn gl_bytes(&self, h: u32) -> Option<&[u8]> {
        let ObjectKind::RustByteBuffer { data, pos, limit, scale, .. } = &self.object(h)?.kind else { return None };
        data.get(pos.saturating_mul(*scale)..limit.saturating_mul(*scale).min(data.len()))
    }

    /// `n` palabras de un vector (desde `from`) o de un búfer.
    pub(crate) fn gl_words(&self, h: u32, from: usize, n: usize) -> Vec<u32> {
        let mut v: Vec<u32> = match self.array_len(h) {
            Some(len) => (from..len.min(from.saturating_add(n))).map(|i| self.array_get_at(h, i).unwrap_or(0) as u32).collect(),
            None => self.gl_bytes(h).map_or(vec![], |b| b.chunks_exact(4).take(n).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()),
        };
        v.resize(n, 0);
        v
    }

    pub(crate) fn gl_answer(&mut self, h: u32, from: usize, v: &[u32]) {
        if self.array_len(h).is_some() { for (i, x) in v.iter().enumerate() { let _ = self.array_set_at(h, from + i, u64::from(*x)); } return; }
        if let Some(ObjectKind::RustByteBuffer { data, pos, scale, .. }) = self.heap.get_mut(h.wrapping_sub(1) as usize).map(|o| &mut o.kind) {
            let at = *pos * *scale;
            for (i, x) in v.iter().enumerate() { if let Some(d) = data.get_mut(at + i * 4..at + i * 4 + 4) { d.copy_from_slice(&x.to_le_bytes()); } }
        }
    }

    /// Una llamada de `GLES20`.
    pub(crate) fn gles2_call(&mut self, args: &[u32], sig: &str, name: &str) -> Result<Outcome, VmError> {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let void = Ok(Outcome::ReturnVoid);
        let int = |v: i32| Ok(Outcome::ReturnInt(v));
        let most = 64usize << 20;
        // Sin lienzo (fuera de su hilo) Android tampoco hace nada.
        let Some(mut c) = self.mini.gles.take() else {
            return match sig.rsplit(')').next() { Some("V") => void, Some("Ljava/lang/String;") => Ok(Outcome::ReturnObject(0)), _ => int(0) };
        };
        let r = (|| {
            if let Some(op) = plain(name) { c.put(op, &[args]); return void; }
            match name {
                "glFinish" | "glFlush" | "glReleaseShaderCompiler" | "glValidateProgram" | "glHint" | "glReadPixels" => void,
                "glGetError" | "glIsEnabled" => int(0),
                "glCheckFramebufferStatus" => int(0x8cd5),
                "glIsBuffer" | "glIsFramebuffer" | "glIsProgram" | "glIsRenderbuffer" | "glIsShader" | "glIsTexture" => int((a(0) != 0 && a(0) < c.next) as i32),
                "glCreateProgram" | "glCreateShader" => {
                    let id = c.next; c.next += 1;
                    if name == "glCreateProgram" { c.put(24, &[&[id]]); } else { c.put(25, &[&[a(0), id]]); }
                    int(id as i32)
                }
                "glGenBuffers" | "glGenFramebuffers" | "glGenRenderbuffers" | "glGenTextures" => {
                    let n = a(0).min(4096);
                    let ids: Vec<u32> = (c.next..c.next + n).collect();
                    c.next += n;
                    self.gl_answer(a(1), a(2) as usize, &ids);
                    void
                }
                "glDeleteBuffers" | "glDeleteFramebuffers" | "glDeleteRenderbuffers" | "glDeleteTextures" => {
                    let op = match name { "glDeleteBuffers" => 27, "glDeleteFramebuffers" => 28, "glDeleteRenderbuffers" => 30, _ => 32 };
                    for id in self.gl_words(a(1), a(2) as usize, a(0).min(4096) as usize) { if id != 0 { c.put(op, &[&[id]]); } }
                    void
                }
                "glBindBuffer" => { c.bound[usize::from(a(0) == ELEMENTS)] = a(1); c.put(4, &[args]); void }
                "glBindAttribLocation" => {
                    let s = self.string_value(a(2)).unwrap_or("").to_string();
                    c.places.insert((1, a(0), s.clone()), a(1) as i32);
                    c.put(3, &[&args[..2], &text(&s)]);
                    void
                }
                "glGetAttribLocation" | "glGetUniformLocation" => {
                    let (kind, s) = ((name == "glGetAttribLocation") as u32, self.string_value(a(1)).unwrap_or("").to_string());
                    if let Some(at) = c.places.get(&(kind, a(0), s.clone())) { return int(*at); }
                    let at = c.spot; c.spot += 1;
                    c.put(if kind == 1 { 48 } else { 49 }, &[&[a(0), at], &text(&s)]);
                    c.places.insert((kind, a(0), s), at as i32);
                    int(at as i32)
                }
                "glShaderSource" => { let s = self.string_value(a(1)).unwrap_or("").to_string(); c.put(58, &[&[a(0)], &text(&s)]); void }
                "glGetProgramInfoLog" | "glGetShaderInfoLog" => Ok(Outcome::ReturnObject(self.alloc_string(""))),
                "glGetProgramiv" | "glGetShaderiv" => { let v = matches!(a(1), 0x8b81..=0x8b83) as u32; self.gl_answer(a(2), a(3) as usize, &[v]); void }
                "glGetIntegerv" => {
                    let v = match a(0) { 0x0d33 | 0x851c | 0x84e8 => 4096, 0x8869 => 16, 0x8872 | 0x8b4d => 16, 0x8b4c => 4, 0x8dfb => 251, 0x8dfd => 221, 0x8dfc => 8, 0x0d57 => 8, 0x0d56 => 24, 0x8894 => c.bound[0], 0x8895 => c.bound[1], _ => 0 };
                    self.gl_answer(a(1), a(2) as usize, &[v]);
                    void
                }
                "glGetString" => {
                    let s = match a(0) { 0x1f00 => "Qualcomm", 0x1f01 => "Adreno (TM) 320", 0x1f02 => "OpenGL ES 2.0 ASTEROID", 0x8b8c => "OpenGL ES GLSL ES 1.00", _ => "GL_OES_texture_npot GL_OES_depth24 GL_OES_element_index_uint" };
                    Ok(Outcome::ReturnObject(self.alloc_string(s)))
                }
                "glBufferData" => {
                    let size = a(1) as usize;
                    if size > most { return void; }
                    let data = self.gl_bytes(a(2)).map(|b| &b[..size.min(b.len())]);
                    let mut w = data.map_or(vec![], pack);
                    if data.is_some() { w.resize(size.div_ceil(4), 0); }
                    c.put(13, &[&[a(0), a(1), a(3), data.is_some() as u32], &w]);
                    void
                }
                "glBufferSubData" => {
                    let w = self.gl_bytes(a(3)).map_or(vec![], |b| pack(&b[..(a(2) as usize).min(b.len())]));
                    c.put(14, &[&[a(0), a(1), (a(2)).min(w.len() as u32 * 4)], &w]);
                    void
                }
                "glDrawElements" => {
                    if !sig.contains("Buffer;") { c.put(40, &[args]); return void; }
                    let one = match a(2) { 0x1401 => 1, 0x1403 => 2, _ => 4 };
                    let Some(w) = self.gl_bytes(a(3)).and_then(|b| b.get(..(a(1) as usize).saturating_mul(one))).map(pack) else { return void };
                    c.put(41, &[&args[..3], &w]);
                    void
                }
                "glVertexAttribPointer" => {
                    if !sig.contains("Buffer;") { c.put(71, &[args]); return void; }
                    // Con un búfer puesto, el motor de Android tampoco miraría el suyo.
                    let Some(w) = self.gl_bytes(a(5)).filter(|b| b.len() <= most).map(pack) else { return void };
                    c.put(72, &[&args[..5], &w]);
                    let back = c.bound[0];
                    c.put(4, &[&[ARRAYS, back]]);
                    void
                }
                "glTexImage2D" | "glTexSubImage2D" => {
                    let sub = name == "glTexSubImage2D";
                    let (w, h) = if sub { (a(4), a(5)) } else { (a(3), a(4)) };
                    let need = (w as usize).saturating_mul(h as usize).saturating_mul(texel(a(6), a(7)));
                    if w > 8192 || h > 8192 { return void; }
                    let data = self.gl_bytes(a(8));
                    let mut words = data.map_or(vec![], |b| pack(&b[..need.min(b.len())]));
                    if data.is_some() { words.resize(need.div_ceil(4), 0); }
                    if sub { if data.is_some() { c.put(65, &[&args[..8], &words]); } } else { c.put(62, &[&args[..8], &[data.is_some() as u32], &words]); }
                    void
                }
                _ if name.starts_with("glUniformMatrix") => {
                    let n = name.as_bytes()[15] as u32 - 48;
                    let count = a(1).min(256);
                    let w = self.gl_words(a(3), a(4) as usize, (n * n * count) as usize);
                    c.put(68, &[&[a(0), n, count, a(2)], &w]);
                    void
                }
                _ if name.starts_with("glUniform") => {
                    let n = name.as_bytes()[9] as u32 - 48;
                    let whole = name.as_bytes()[10] == b'i';
                    let (count, w) = if name.ends_with('v') { let k = a(1).min(1024); (k, self.gl_words(a(2), a(3) as usize, (n * k) as usize)) } else { (1, args[1..].to_vec()) };
                    c.put(if whole { 67 } else { 66 }, &[&[a(0), n, count], &w]);
                    void
                }
                _ if name.starts_with("glVertexAttrib") => {
                    let mut v = [0, 0, 0, 1f32.to_bits()];
                    for (o, x) in v.iter_mut().zip(&args[1..]) { *o = *x; }
                    c.put(70, &[&[a(0)], &v]);
                    void
                }
                _ => Err(VmError::NoSuchMethod(format!("GLES20.{name}{sig}"))),
            }
        })();
        self.mini.gles = Some(c);
        r
    }

    /// `GLUtils.texImage2D` y `texSubImage2D` sobre ese lienzo.
    pub(crate) fn gles2_bitmap(&mut self, args: &[u32], sig: &str, name: &str) -> bool {
        if self.mini.gles.is_none() { return false; }
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let sub = name == "texSubImage2D";
        let Some(at) = sig.trim_start_matches('(').find("Landroid/graphics/Bitmap;") else { return false };
        let Some(img) = self.bitmaps.get(&a(at)) else { return true };
        // De ARGB a los bytes R, G, B, A, con el color ya por su opacidad.
        let words: Vec<u32> = img.pixels.iter().map(|p| {
            let alpha = p >> 24;
            let m = |s: u32| if alpha == 255 { p >> s & 255 } else { ((p >> s & 255) * alpha + 127) / 255 };
            m(16) | m(8) << 8 | m(0) << 16 | alpha << 24
        }).collect();
        let (w, h) = (img.width as u32, img.height as u32);
        if let Some(c) = &mut self.mini.gles {
            let mips = c.fixed.as_ref().is_some_and(|g| g.mips.contains(&g.texture()));
            if sub { c.put(65, &[&[a(0), a(1), a(2), a(3), w, h, 0x1908, 0x1401], &words]); } else { c.put(62, &[&[a(0), a(1), 0x1908, w, h, 0, 0x1908, 0x1401, 1], &words]); }
            if mips { c.put(47, &[&[a(0)]]); }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_motor_nuevo_recibe_lo_preparado_y_lo_creado_despues() {
        let mut c = Context::new(4, 4);
        c.put(17, &[&[0, 0, 0, 0]]);
        c.prepared();
        c.put(16, &[&[0x4000]]);
        let first = c.frame();
        assert_eq!((first.base.len(), first.last()), (6, 1), "borrar no se repite");
        c.put(24, &[&[1]]);
        let second = c.frame();
        assert_eq!(second.base[6..], [24, 1, 1], "crear un programa sí");
        for _ in 0..9 { c.frame(); }
        assert_eq!(c.frame().frames.len(), 6);
    }

    #[test]
    fn la_lista_de_funciones_no_tiene_huecos() {
        for l in API.split('|') { let (n, s) = l.split_once(' ').unwrap(); assert!(n.starts_with("gl") && s.starts_with('(') && !n.contains('\n'), "{l}"); }
        assert_eq!((text("ab").as_slice(), pack(&[1, 0, 0, 0, 2]).as_slice()), (&[0x6261][..], &[1, 2][..]));
    }
}
