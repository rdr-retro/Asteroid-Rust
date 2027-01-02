//! El resto de OpenGL ES 1.1 (`GL11`, `GL11Ext`): texturas, búferes, luces y
//! `glDrawTexOES`, sobre el OpenGL de escritorio de `gpu.rs`.
//!
//! Los búferes de vértices se guardan aquí: cada dibujo copia y comprueba lo
//! que usa, así que al controlador nunca le llega un puntero de la app.
use super::*;
use std::collections::HashMap;

const FLOAT: u32 = 0x1406;
const TEXTURE_2D: u32 = 0x0de1;
const MODELVIEW: u32 = 0x1700;
const PROJECTION: u32 = 0x1701;
const CROP_RECT: u32 = 0x8b9d;
const ELEMENTS: u32 = 0x8893;
/// Más vértices que esto en un dibujo es un error de la app.
const MAX_COUNT: usize = 1_000_000;
/// Las listas de métodos públicos de GL, GL10, GL11 y sus extensiones.
pub(crate) const API: &str = include_str!("gl11_api.txt");

#[derive(Clone, Copy, Default)]
enum Src { #[default] None, Client(u32, usize), Buffer(u32, usize) }

#[derive(Clone, Copy, Default)]
struct Array { on: bool, size: usize, ty: u32, stride: usize, src: Src }

#[derive(Clone, Copy, Default)]
struct Texture { size: (i32, i32), crop: [i32; 4] }

pub(super) struct State {
    vertex: Array,
    color: Array,
    normal: Array,
    tex: [Array; 2],
    /// Unidad de los vectores de la app y unidad activa.
    client: usize,
    unit: usize,
    bound: [u32; 2],
    textured: [bool; 2],
    textures: HashMap<u32, Texture>,
    buffers: HashMap<u32, Vec<u8>>,
    next_buffer: u32,
    array_buffer: u32,
    element_buffer: u32,
    mode: u32,
    viewport: [i32; 4],
}

impl Default for State {
    fn default() -> Self {
        State {
            vertex: Array::default(), color: Array::default(), normal: Array::default(), tex: Default::default(),
            client: 0, unit: 0, bound: [0; 2], textured: [false; 2], textures: HashMap::new(), buffers: HashMap::new(),
            next_buffer: 1, array_buffer: 0, element_buffer: 0, mode: MODELVIEW, viewport: [0; 4],
        }
    }
}

fn width(ty: u32) -> Option<usize> {
    Some(match ty { 0x1400 | 0x1401 => 1, 0x1402 | 0x1403 => 2, FLOAT | 0x140c => 4, _ => return None })
}

/// Un número de la app, sea cual sea su tipo, en coma flotante.
fn number(b: &[u8], ty: u32, unit: bool) -> f32 {
    match ty {
        0x1400 => b[0] as i8 as f32,
        0x1401 => if unit { b[0] as f32 / 255.0 } else { b[0] as f32 },
        0x1402 => i16::from_le_bytes([b[0], b[1]]) as f32,
        0x1403 => u16::from_le_bytes([b[0], b[1]]) as f32,
        0x140c => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 65536.0,
        _ => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
    }
}

impl Surface {
    /// Los bytes de un búfer de Java desde su posición hasta su límite.
    fn client<'a>(vm: &'a Vm, h: u32, from: usize) -> Option<&'a [u8]> {
        let ObjectKind::RustByteBuffer { data, limit, scale, .. } = &vm.object(h)?.kind else { return None };
        data.get(from..limit.saturating_mul(*scale).min(data.len()))
    }

    fn position(vm: &Vm, h: u32) -> usize {
        match vm.object(h).map(|o| &o.kind) { Some(ObjectKind::RustByteBuffer { pos, scale, .. }) => pos.saturating_mul(*scale), _ => 0 }
    }

    fn bytes<'a>(&'a self, vm: &'a Vm, src: Src) -> Option<&'a [u8]> {
        match src {
            Src::None => None,
            Src::Client(h, at) => Self::client(vm, h, at),
            Src::Buffer(id, at) => self.es1.buffers.get(&id)?.get(at..),
        }
    }

    /// `n` elementos de un vector, seguidos. `None`: no caben.
    fn fetch(&self, vm: &Vm, a: &Array, n: usize, unit: bool) -> Option<Vec<f32>> {
        let one = width(a.ty)?;
        let stride = if a.stride == 0 { a.size * one } else { a.stride };
        let data = self.bytes(vm, a.src)?;
        let last = (n.checked_sub(1)?).checked_mul(stride)?.checked_add(a.size * one)?;
        if last > data.len() { return None; }
        let mut out = Vec::with_capacity(n * a.size);
        for i in 0..n { for k in 0..a.size { out.push(number(&data[i * stride + k * one..], a.ty, unit)); } }
        Some(out)
    }

    /// Dibuja `count` vértices desde `first`, o los índices dados.
    fn draw(&mut self, vm: &Vm, mode: u32, first: usize, count: usize, index: Option<Vec<u32>>) -> Outcome {
        if mode > 6 { return self.fail(0x500); }
        if count == 0 || !self.es1.vertex.on { return Outcome::ReturnVoid; }
        let n = match &index { Some(v) => v.iter().max().map_or(0, |m| *m as usize + 1), None => first.saturating_add(count) };
        if n > MAX_COUNT { return self.fail(0x501); }
        let Some(vertex) = self.fetch(vm, &self.es1.vertex, n, false) else { return self.fail(INVALID_OPERATION) };
        let get = |a: &Array, unit| if a.on { self.fetch(vm, a, n, unit) } else { None };
        let color = get(&self.es1.color, true);
        let normal = get(&self.es1.normal, false);
        let tex = [get(&self.es1.tex[0], false), get(&self.es1.tex[1], false)];
        if std::env::var_os("A2_GL").is_some() {
            eprintln!("GL: dibuja modo {mode} n {n} índices {:?} textura {:?} {:?} tex {:?} color {} vértices {:?}", index.as_ref().map(Vec::len), self.es1.bound, self.es1.textured,
                tex[0].as_ref().map(|t| t[..t.len().min(8)].to_vec()), color.is_some(), &vertex[..vertex.len().min(12)]);
        }
        let a = self.api;
        // SAFETY: cada vector tiene `n` elementos y ningún índice llega a `n`;
        // el dibujo termina de leerlos antes de volver.
        unsafe {
            (a.glEnableClientState)(0x8074);
            (a.glVertexPointer)(self.es1.vertex.size as i32, FLOAT, 0, vertex.as_ptr().cast());
            if let Some(c) = &color { (a.glEnableClientState)(0x8076); (a.glColorPointer)(self.es1.color.size as i32, FLOAT, 0, c.as_ptr().cast()); }
            if let Some(c) = &normal { (a.glEnableClientState)(0x8075); (a.glNormalPointer)(FLOAT, 0, c.as_ptr().cast()); }
            for (i, t) in tex.iter().enumerate() {
                let Some(t) = t else { continue };
                (a.glClientActiveTexture)(0x84c0 + i as u32);
                (a.glEnableClientState)(0x8078);
                (a.glTexCoordPointer)(self.es1.tex[i].size as i32, FLOAT, 0, t.as_ptr().cast());
            }
            match &index {
                Some(v) => (a.glDrawElements)(mode, v.len() as i32, 0x1405, v.as_ptr().cast()),
                None => (a.glDrawArrays)(mode, first as i32, count as i32),
            }
            for i in 0..2 { (a.glClientActiveTexture)(0x84c0 + i); (a.glDisableClientState)(0x8078); }
            for s in [0x8074, 0x8075, 0x8076] { (a.glDisableClientState)(s); }
        }
        Outcome::ReturnVoid
    }

    /// `glDrawTexOES`: un trozo de la textura en píxeles de la pantalla.
    fn draw_tex(&mut self, [x, y, z, w, h]: [f32; 5]) {
        let a = self.api;
        let (sw, sh) = (self.size.0 as i32, self.size.1 as i32);
        let quad = [x, y, -z, x + w, y, -z, x + w, y + h, -z, x, y + h, -z];
        let mut coords = [None; 2];
        for (i, c) in coords.iter_mut().enumerate().filter(|(i, _)| self.es1.textured[*i]) {
            let t = self.es1.textures.get(&self.es1.bound[i]).copied().unwrap_or_default();
            let (tw, th) = (t.size.0.max(1) as f32, t.size.1.max(1) as f32);
            let [u, v, cw, ch] = t.crop.map(|v| v as f32);
            let (l, r, b, t) = (u / tw, (u + cw) / tw, v / th, (v + ch) / th);
            *c = Some([l, b, r, b, r, t, l, t]);
        }
        let v = self.es1.viewport;
        // SAFETY: cuatro vértices en cada vector.
        unsafe {
            (a.glViewport)(0, 0, sw, sh);
            (a.glMatrixMode)(PROJECTION); (a.glPushMatrix)(); (a.glLoadIdentity)(); (a.glOrtho)(0.0, sw as f64, 0.0, sh as f64, 0.0, 1.0);
            (a.glMatrixMode)(MODELVIEW); (a.glPushMatrix)(); (a.glLoadIdentity)();
            (a.glEnableClientState)(0x8074);
            (a.glVertexPointer)(3, FLOAT, 0, quad.as_ptr().cast());
            for (i, c) in coords.iter().enumerate() {
                let Some(c) = c else { continue };
                (a.glClientActiveTexture)(0x84c0 + i as u32);
                (a.glEnableClientState)(0x8078);
                (a.glTexCoordPointer)(2, FLOAT, 0, c.as_ptr().cast());
            }
            (a.glDrawArrays)(6, 0, 4);
            for i in 0..2 { (a.glClientActiveTexture)(0x84c0 + i); (a.glDisableClientState)(0x8078); }
            (a.glDisableClientState)(0x8074);
            (a.glMatrixMode)(PROJECTION); (a.glPopMatrix)();
            (a.glMatrixMode)(MODELVIEW); (a.glPopMatrix)();
            (a.glMatrixMode)(self.es1.mode);
            (a.glViewport)(v[0], v[1], v[2], v[3]);
        }
    }

    /// `GLUtils.texImage2D` y `texSubImage2D`: un Bitmap a la textura actual.
    pub fn upload(&mut self, level: i32, at: Option<(i32, i32)>, img: &GuiImage) {
        let Some(_current) = self.bind() else { return };
        let (w, h) = (img.width as i32, img.height as i32);
        // Las texturas de Android llevan el color multiplicado por su opacidad.
        let data: Vec<u32> = img.pixels.iter().map(|p| {
            let a = p >> 24;
            if a == 255 { return *p; }
            let m = |s: u32| ((p >> s & 255) * a + 127) / 255 << s;
            a << 24 | m(16) | m(8) | m(0)
        }).collect();
        if data.len() < img.width * img.height { return; }
        // SAFETY: `data` tiene w × h píxeles BGRA.
        unsafe {
            (self.api.glPixelStorei)(0x0cf5, 4);
            match at {
                Some((x, y)) => (self.api.glTexSubImage2D)(TEXTURE_2D, level, x, y, w, h, 0x80e1, 0x1401, data.as_ptr().cast()),
                None => (self.api.glTexImage2D)(TEXTURE_2D, level, 0x8058, w, h, 0, 0x80e1, 0x1401, data.as_ptr().cast()),
            }
        }
        if at.is_none() && level == 0 { self.sized(w, h); }
    }

    fn sized(&mut self, w: i32, h: i32) {
        let id = self.es1.bound[self.es1.unit];
        self.es1.textures.entry(id).or_default().size = (w, h);
    }

    /// Números de un vector de Java o de un búfer: `(v, desde)` o `(búfer)`.
    fn list(vm: &Vm, h: u32, from: usize, n: usize) -> Vec<u32> {
        if let Some(len) = vm.array_len(h) {
            return (from..len.min(from + n)).map(|i| vm.array_get_at(h, i).unwrap_or(0) as u32).collect();
        }
        Self::client(vm, h, Self::position(vm, h)).map_or(vec![], |b| b.chunks_exact(4).take(n).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
    }

    fn put_list(vm: &mut Vm, h: u32, from: usize, v: &[u32]) {
        for (i, x) in v.iter().enumerate() { let _ = vm.array_set_at(h, from + i, u64::from(*x)); }
    }

    fn pointer(&self, vm: &Vm, size: usize, ty: u32, stride: u32, p: u32, client: bool) -> Array {
        let src = if client { Src::Client(p, Self::position(vm, p)) } else { Src::Buffer(self.es1.array_buffer, p as usize) };
        Array { on: false, size: size.clamp(1, 4), ty, stride: stride as usize, src }
    }

    /// Lo que `call` no atiende. El contexto ya está activo.
    pub(super) fn es1_call(&mut self, vm: &mut Vm, name: &str, args: &[u32]) -> Outcome {
        let a = self.api;
        let u = |i: usize| args.get(i).copied().unwrap_or(0);
        let i = |k: usize| u(k) as i32;
        let f = |k: usize| f32::from_bits(u(k));
        // Las variantes `x` llevan coma fija 16.16.
        let x = |k: usize| u(k) as i32 as f32 / 65536.0;
        // SAFETY: tipos y tamaños comprobados antes de cada llamada con punteros.
        unsafe {
            match name {
                "glEnable" | "glDisable" => {
                    let (cap, on) = (u(1), name == "glEnable");
                    let known = matches!(cap, 0x0b10 | 0x0b20 | 0x0b44 | 0x0b50 | 0x0b57 | 0x0b60 | 0x0b71 | 0x0b90 | 0x0ba1 | 0x0bc0 | 0x0bd0 | 0x0be2 | 0x0bf2 | 0x0c11 | TEXTURE_2D | 0x3000..=0x3005 | 0x4000..=0x4007
                        | 0x803a | 0x809d..=0x80a0 | 0x8037);
                    if !known { return self.fail(0x500); }
                    if cap == TEXTURE_2D { self.es1.textured[self.es1.unit] = on; }
                    if on { (a.glEnable)(cap) } else { (a.glDisable)(cap) }
                }
                "glEnableClientState" | "glDisableClientState" => {
                    let on = name == "glEnableClientState";
                    match u(1) {
                        0x8074 => self.es1.vertex.on = on,
                        0x8075 => self.es1.normal.on = on,
                        0x8076 => self.es1.color.on = on,
                        0x8078 => self.es1.tex[self.es1.client].on = on,
                        _ => return self.fail(0x500),
                    }
                }
                "glVertexPointer" | "glColorPointer" | "glTexCoordPointer" | "glNormalPointer" => {
                    let normal = name == "glNormalPointer";
                    let k = usize::from(!normal);
                    let p = u(3 + k);
                    // El último argumento es un búfer o un desplazamiento en el VBO.
                    let client = self.es1.array_buffer == 0;
                    let mut new = self.pointer(vm, if normal { 3 } else { u(1) as usize }, u(1 + k), u(2 + k), p, client);
                    if width(new.ty).is_none() { return self.fail(0x500); }
                    let c = self.es1.client;
                    let old = match name { "glVertexPointer" => &mut self.es1.vertex, "glColorPointer" => &mut self.es1.color, "glNormalPointer" => &mut self.es1.normal, _ => &mut self.es1.tex[c] };
                    new.on = old.on;
                    *old = new;
                }
                "glDrawArrays" => return self.draw(vm, u(1), u(2) as usize, u(3) as usize, None),
                "glDrawElements" => {
                    let (count, ty, p) = (u(2) as usize, u(3), u(4));
                    let Some(one) = width(ty).filter(|w| *w < 4 && count <= MAX_COUNT) else { return self.fail(0x500) };
                    let src = if self.es1.element_buffer != 0 { Src::Buffer(self.es1.element_buffer, p as usize) } else { Src::Client(p, Self::position(vm, p)) };
                    let index = self.bytes(vm, src).filter(|b| b.len() >= count * one)
                        .map(|b| b[..count * one].chunks_exact(one).map(|c| if one == 1 { u32::from(c[0]) } else { u32::from(u16::from_le_bytes([c[0], c[1]])) }).collect());
                    let Some(index) = index else { return self.fail(INVALID_OPERATION) };
                    return self.draw(vm, u(1), 0, count, Some(index));
                }
                "glDrawTexfOES" => self.draw_tex([f(1), f(2), f(3), f(4), f(5)]),
                "glDrawTexiOES" | "glDrawTexsOES" => self.draw_tex([1, 2, 3, 4, 5].map(|k| i(k) as f32)),
                "glDrawTexxOES" => self.draw_tex([x(1), x(2), x(3), x(4), x(5)]),
                "glDrawTexfvOES" => if let [x, y, z, w, h] = Self::list(vm, u(1), u(2) as usize, 5)[..] { self.draw_tex([x, y, z, w, h].map(f32::from_bits)) },
                // Búferes.
                "glGenBuffers" => {
                    let n = u(1).min(4096);
                    let first = self.es1.next_buffer;
                    self.es1.next_buffer += n;
                    let ids: Vec<u32> = (first..first + n).collect();
                    for id in &ids { self.es1.buffers.insert(*id, vec![]); }
                    Self::put_list(vm, u(2), u(3) as usize, &ids);
                }
                "glDeleteBuffers" => for id in Self::list(vm, u(2), u(3) as usize, u(1) as usize) {
                    self.es1.buffers.remove(&id);
                    if self.es1.array_buffer == id { self.es1.array_buffer = 0; }
                    if self.es1.element_buffer == id { self.es1.element_buffer = 0; }
                },
                "glBindBuffer" => if u(1) == ELEMENTS { self.es1.element_buffer = u(2) } else { self.es1.array_buffer = u(2) },
                "glBufferData" | "glBufferSubData" => {
                    let id = if u(1) == ELEMENTS { self.es1.element_buffer } else { self.es1.array_buffer };
                    let sub = name == "glBufferSubData";
                    let (at, size, h) = if sub { (u(2) as usize, u(3) as usize, u(4)) } else { (0, u(2) as usize, u(3)) };
                    if id == 0 || size > 64 << 20 { return self.fail(INVALID_OPERATION); }
                    let new = Self::client(vm, h, Self::position(vm, h)).map(|b| b[..size.min(b.len())].to_vec()).unwrap_or_default();
                    let data = self.es1.buffers.entry(id).or_default();
                    if !sub { data.clear(); data.resize(size, 0); }
                    match data.get_mut(at..at + new.len()) { Some(d) => d.copy_from_slice(&new), None => return self.fail(0x501) }
                }
                // Texturas.
                "glActiveTexture" => { self.es1.unit = (u(1).wrapping_sub(0x84c0)).min(1) as usize; (a.glActiveTexture)(0x84c0 + self.es1.unit as u32) }
                "glClientActiveTexture" => self.es1.client = (u(1).wrapping_sub(0x84c0)).min(1) as usize,
                "glGenTextures" => {
                    let mut ids = vec![0u32; u(1).min(4096) as usize];
                    (a.glGenTextures)(ids.len() as i32, ids.as_mut_ptr());
                    Self::put_list(vm, u(2), u(3) as usize, &ids);
                }
                "glDeleteTextures" => {
                    let ids = Self::list(vm, u(2), u(3) as usize, u(1) as usize);
                    (a.glDeleteTextures)(ids.len() as i32, ids.as_ptr());
                    for id in ids {
                        self.es1.textures.remove(&id);
                        for b in &mut self.es1.bound { if *b == id { *b = 0; } }
                    }
                }
                "glBindTexture" => { self.es1.bound[self.es1.unit] = u(2); (a.glBindTexture)(TEXTURE_2D, u(2)) }
                "glTexParameteriv" | "glTexParameterfv" | "glTexParameterxv" => {
                    let v = Self::list(vm, u(3), u(4) as usize, 4);
                    if u(2) == CROP_RECT {
                        if let [x, y, w, h] = v[..] {
                            let id = self.es1.bound[self.es1.unit];
                            self.es1.textures.entry(id).or_default().crop = [x, y, w, h].map(|n| if name.ends_with("fv") { f32::from_bits(n) as i32 } else { n as i32 });
                        }
                    } else if let Some(n) = v.first() {
                        (a.glTexParameteri)(TEXTURE_2D, u(2), if name.ends_with("fv") { f32::from_bits(*n) as i32 } else { *n as i32 })
                    }
                }
                "glTexParameterf" => (a.glTexParameteri)(TEXTURE_2D, u(2), f(3) as i32),
                "glTexParameteri" | "glTexParameterx" => (a.glTexParameteri)(TEXTURE_2D, u(2), i(3)),
                "glTexEnvf" => (a.glTexEnvf)(u(1), u(2), f(3)),
                "glTexEnvi" | "glTexEnvx" => (a.glTexEnvf)(u(1), u(2), i(3) as f32),
                "glTexEnvfv" | "glTexEnviv" => {
                    let mut v = [0f32; 4];
                    for (o, n) in v.iter_mut().zip(Self::list(vm, u(3), u(4) as usize, 4)) { *o = if name == "glTexEnvfv" { f32::from_bits(n) } else { n as f32 }; }
                    (a.glTexEnvfv)(u(1), u(2), v.as_ptr())
                }
                "glTexImage2D" | "glTexSubImage2D" => {
                    let sub = name == "glTexSubImage2D";
                    let (w, h) = if sub { (i(5), i(6)) } else { (i(4), i(5)) };
                    let (format, ty, p) = (u(7), u(8), u(9));
                    let per = match (format, ty) { (_, 0x8033 | 0x8034 | 0x8363) => 2, (0x1906 | 0x1909, 0x1401) => 1, (0x190a, 0x1401) => 2, (0x1907, 0x1401) => 3, (0x1908, 0x1401) => 4, _ => return self.fail(0x500) };
                    if !(0..=4096).contains(&w) || !(0..=4096).contains(&h) { return self.fail(0x501); }
                    // Cada fila puede acabar en relleno hasta múltiplo de 4.
                    let need = (w as usize * per + 3) / 4 * 4 * h as usize;
                    let data = Self::client(vm, p, Self::position(vm, p)).map(|b| { let mut v = b[..need.min(b.len())].to_vec(); v.resize(need, 0); v });
                    let ptr: *const c_void = data.as_ref().map_or(std::ptr::null(), |d| d.as_ptr().cast());
                    if sub {
                        if !ptr.is_null() { (a.glTexSubImage2D)(TEXTURE_2D, i(2), i(3), i(4), w, h, format, ty, ptr) }
                    } else {
                        (a.glTexImage2D)(TEXTURE_2D, i(2), format as i32, w, h, 0, format, ty, ptr);
                        if i(2) == 0 { self.sized(w, h); }
                    }
                }
                "glCopyTexImage2D" => { (a.glCopyTexImage2D)(TEXTURE_2D, i(2), u(3), i(4), i(5), i(6), i(7), 0); if i(2) == 0 { self.sized(i(6), i(7)); } }
                "glCopyTexSubImage2D" => (a.glCopyTexSubImage2D)(TEXTURE_2D, i(2), i(3), i(4), i(5), i(6), i(7), i(8)),
                "glPixelStorei" => if matches!(i(2), 1 | 2 | 4 | 8) { (a.glPixelStorei)(u(1), i(2)) },
                // Estado.
                "glScissor" => (a.glScissor)(i(1), i(2), i(3), i(4)),
                "glDepthMask" => (a.glDepthMask)(u(1) as u8),
                "glColorMask" => (a.glColorMask)(u(1) as u8, u(2) as u8, u(3) as u8, u(4) as u8),
                "glAlphaFunc" => (a.glAlphaFunc)(u(1), f(2)),
                "glAlphaFuncx" => (a.glAlphaFunc)(u(1), x(2)),
                "glCullFace" => (a.glCullFace)(u(1)),
                "glFrontFace" => (a.glFrontFace)(u(1)),
                "glHint" => (a.glHint)(u(1), u(2)),
                "glLineWidth" => (a.glLineWidth)(f(1)),
                "glLineWidthx" => (a.glLineWidth)(x(1)),
                "glPointSize" => (a.glPointSize)(f(1)),
                "glPointSizex" => (a.glPointSize)(x(1)),
                "glPolygonOffset" => (a.glPolygonOffset)(f(1), f(2)),
                "glLogicOp" => (a.glLogicOp)(u(1)),
                "glStencilFunc" => (a.glStencilFunc)(u(1), i(2), u(3)),
                "glStencilOp" => (a.glStencilOp)(u(1), u(2), u(3)),
                "glStencilMask" => (a.glStencilMask)(u(1)),
                "glClearStencil" => (a.glClearStencil)(i(1)),
                "glNormal3f" => (a.glNormal3f)(f(1), f(2), f(3)),
                "glMultiTexCoord4f" => (a.glMultiTexCoord4f)(u(1), f(2), f(3), f(4), f(5)),
                "glLightf" => (a.glLightf)(u(1), u(2), f(3)),
                "glLightModelf" => (a.glLightModelf)(u(1), f(2)),
                "glMaterialf" => (a.glMaterialf)(u(1), u(2), f(3)),
                "glFogf" => (a.glFogf)(u(1), f(2)),
                "glLightfv" | "glMaterialfv" | "glLightModelfv" | "glFogfv" => {
                    let two = matches!(name, "glLightfv" | "glMaterialfv");
                    let k = if two { 3 } else { 2 };
                    let mut v = [0f32; 4];
                    for (o, n) in v.iter_mut().zip(Self::list(vm, u(k), u(k + 1) as usize, 4)) { *o = f32::from_bits(n); }
                    match name {
                        "glLightfv" => (a.glLightfv)(u(1), u(2), v.as_ptr()),
                        "glMaterialfv" => (a.glMaterialfv)(u(1), u(2), v.as_ptr()),
                        "glLightModelfv" => (a.glLightModelfv)(u(1), v.as_ptr()),
                        _ => (a.glFogfv)(u(1), v.as_ptr()),
                    }
                }
                "glLoadMatrixf" | "glMultMatrixf" | "glLoadMatrixx" | "glMultMatrixx" => {
                    let v: Vec<f32> = Self::list(vm, u(1), u(2) as usize, 16).into_iter().map(|n| if name.ends_with('x') { n as i32 as f32 / 65536.0 } else { f32::from_bits(n) }).collect();
                    if v.len() < 16 { return self.fail(0x501); }
                    if name.starts_with("glLoad") { (a.glLoadMatrixf)(v.as_ptr()) } else { (a.glMultMatrixf)(v.as_ptr()) }
                }
                // Coma fija.
                "glClearColorx" => (a.glClearColor)(x(1), x(2), x(3), x(4)),
                "glClearDepthx" => (a.glClearDepth)(x(1) as f64),
                "glColor4x" => (a.glColor4f)(x(1), x(2), x(3), x(4)),
                "glColor4ub" => (a.glColor4f)(u(1) as u8 as f32 / 255.0, u(2) as u8 as f32 / 255.0, u(3) as u8 as f32 / 255.0, u(4) as u8 as f32 / 255.0),
                "glTranslatex" => (a.glTranslatef)(x(1), x(2), x(3)),
                "glRotatex" => (a.glRotatef)(x(1), x(2), x(3), x(4)),
                "glScalex" => (a.glScalef)(x(1), x(2), x(3)),
                "glFrustumx" => (a.glFrustum)(x(1) as f64, x(2) as f64, x(3) as f64, x(4) as f64, x(5) as f64, x(6) as f64),
                "glOrthox" => (a.glOrtho)(x(1) as f64, x(2) as f64, x(3) as f64, x(4) as f64, x(5) as f64, x(6) as f64),
                // Consultas.
                "glGetIntegerv" => {
                    let mut v = [0i32; 64];
                    (a.glGetIntegerv)(u(1), v.as_mut_ptr());
                    let n = vm.array_len(u(2)).unwrap_or(0).saturating_sub(u(3) as usize).min(16);
                    let v: Vec<u32> = v[..n].iter().map(|v| *v as u32).collect();
                    Self::put_list(vm, u(2), u(3) as usize, &v);
                }
                "glGetFloatv" => {
                    let mut v = [0f32; 64];
                    (a.glGetFloatv)(u(1), v.as_mut_ptr());
                    let n = vm.array_len(u(2)).unwrap_or(0).saturating_sub(u(3) as usize).min(16);
                    let v: Vec<u32> = v[..n].iter().map(|v| v.to_bits()).collect();
                    Self::put_list(vm, u(2), u(3) as usize, &v);
                }
                "glIsTexture" => return Outcome::ReturnInt(self.es1.textures.contains_key(&u(1)) as i32),
                "glIsBuffer" => return Outcome::ReturnInt(self.es1.buffers.contains_key(&u(1)) as i32),
                _ => {
                    vm.log_framework(format!("GL11.{name}: sin hacer todavía"));
                    self.fail(INVALID_OPERATION);
                    if name.starts_with("glIs") || name.starts_with("glCheck") || name.starts_with("glQuery") { return Outcome::ReturnInt(0); }
                }
            }
        }
        Outcome::ReturnVoid
    }

    pub(super) fn es1_mode(&mut self, mode: u32) { self.es1.mode = mode; }
    pub(super) fn es1_viewport(&mut self, v: [i32; 4]) { self.es1.viewport = v; }
}
