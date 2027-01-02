//! OpenGL ES 1 (la tubería fija de Android 2) sobre el lienzo de `gles2`: las
//! matrices, los colores y las texturas de entonces se hacen con un programa de
//! ES 2 propio, y lo demás pasa tal cual.
use super::*;
use std::collections::HashSet;

type M4 = [f32; 16];
const ONE: M4 = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];
const ARRAYS: u32 = 0x8892;
const VERTEX: &str = "attribute vec4 p;attribute vec4 c;attribute vec4 t;uniform mat4 m;uniform mat4 x;uniform float s;varying vec4 k;varying vec2 u;\nvoid main(){gl_Position=m*p;k=c;u=(x*t).xy;gl_PointSize=s;}";
/// `f`: mezcla de la textura, prueba de opacidad, su umbral y si solo trae opacidad.
const PIXEL: &str = "precision highp float;uniform sampler2D d;uniform vec4 e;uniform vec4 f;varying vec4 k;varying vec2 u;\nvoid main(){vec4 q=k;\n\
if(f.x>-0.5){vec4 a=texture2D(d,u);\n\
if(f.w>0.5)q.a=f.x>0.5&&f.x<1.5?a.a:q.a*a.a;\n\
else if(f.x<0.5)q*=a;else if(f.x<1.5)q=a;else if(f.x<2.5)q.rgb=mix(q.rgb,a.rgb,a.a);\n\
else if(f.x<3.5)q=vec4(q.rgb+a.rgb,q.a*a.a);else q=vec4(mix(q.rgb,e.rgb,a.rgb),q.a*a.a);}\n\
if(f.y<6.5){bool b=f.y<0.5?false:f.y<1.5?q.a<f.z:f.y<2.5?abs(q.a-f.z)<0.002:f.y<3.5?q.a<=f.z:f.y<4.5?q.a>f.z:f.y<5.5?abs(q.a-f.z)>=0.002:q.a>=f.z;if(!b)discard;}\n\
gl_FragColor=q;}";

#[derive(Clone, Copy)]
struct Pointer { size: u32, kind: u32, stride: u32, buffer: u32, at: u32, handle: u32 }

pub(crate) struct Fixed {
    /// Dónde están m, x, s, d, e y f.
    spots: [u32; 6],
    mode: usize,
    stacks: [Vec<M4>; 3],
    color: [f32; 4],
    coord: [f32; 4],
    arrays: [Option<Pointer>; 3],
    on: [bool; 3],
    textured: bool,
    env: f32,
    env_color: [f32; 4],
    alpha: Option<(f32, f32)>,
    alpha_rule: (f32, f32),
    point: f32,
    texture: u32,
    /// Texturas que solo traen opacidad, y las que piden sus tamaños menores.
    only_alpha: HashSet<u32>,
    pub(crate) mips: HashSet<u32>,
    unit: u32,
    client_unit: u32,
}

impl Fixed {
    fn new(c: &mut gles2::Context) -> Fixed {
        let (program, vertex, pixel) = (c.name(), c.name(), c.name());
        c.put(24, &[&[program]]);
        for (id, kind, code) in [(vertex, 0x8b31, VERTEX), (pixel, 0x8b30, PIXEL)] {
            c.put(25, &[&[kind, id]]);
            c.put(58, &[&[id], &gles2::text(code)]);
            c.put(21, &[&[id]]);
            c.put(2, &[&[program, id]]);
        }
        for (i, n) in ["p", "c", "t"].iter().enumerate() { c.put(3, &[&[program, i as u32], &gles2::text(n)]); }
        c.put(52, &[&[program]]);
        let spots = ["m", "x", "s", "d", "e", "f"].map(|n| { let at = c.place(); c.put(49, &[&[program, at], &gles2::text(n)]); at });
        c.put(69, &[&[program]]);
        c.put(67, &[&[spots[3], 1, 1, 0]]);
        Fixed { spots, mode: 0, stacks: [vec![ONE], vec![ONE], vec![ONE]], color: [1.; 4], coord: [0., 0., 0., 1.], arrays: [None; 3], on: [false; 3], textured: false, env: 0., env_color: [0.; 4], alpha: None, alpha_rule: (7., 0.), point: 1., texture: 0, only_alpha: HashSet::new(), mips: HashSet::new(), unit: 0, client_unit: 0 }
    }

    fn top(&mut self) -> &mut M4 { let s = &mut self.stacks[self.mode]; if s.is_empty() { s.push(ONE); } s.last_mut().unwrap() }
    fn by(&mut self, m: &M4) { let t = self.top(); *t = times(t, m); }
    pub(crate) fn texture(&self) -> u32 { self.texture }
}

/// a · b, por columnas como en OpenGL.
fn times(a: &M4, b: &M4) -> M4 {
    let mut o = [0.; 16];
    for c in 0..4 { for r in 0..4 { o[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum(); } }
    o
}

fn turn(degrees: f32, x: f32, y: f32, z: f32) -> M4 {
    let long = (x * x + y * y + z * z).sqrt();
    if long == 0. { return ONE; }
    let (x, y, z) = (x / long, y / long, z / long);
    let (s, c) = degrees.to_radians().sin_cos();
    let n = 1. - c;
    [x * x * n + c, y * x * n + z * s, x * z * n - y * s, 0., x * y * n - z * s, y * y * n + c, y * z * n + x * s, 0., x * z * n + y * s, y * z * n - x * s, z * z * n + c, 0., 0., 0., 0., 1.]
}

fn window(v: &[f32], far: bool) -> M4 {
    let [l, r, b, t, n, f] = [v[0], v[1], v[2], v[3], v[4], v[5]];
    if l == r || b == t || n == f { return ONE; }
    if far { [2. * n / (r - l), 0., 0., 0., 0., 2. * n / (t - b), 0., 0., (r + l) / (r - l), (t + b) / (t - b), -(f + n) / (f - n), -1., 0., 0., -2. * f * n / (f - n), 0.] }
    else { [2. / (r - l), 0., 0., 0., 0., 2. / (t - b), 0., 0., 0., 0., -2. / (f - n), 0., -(r + l) / (r - l), -(t + b) / (t - b), -(f + n) / (f - n), 1.] }
}

fn wide(kind: u32) -> u32 { match kind { 0x1400 | 0x1401 => 1, 0x1402 | 0x1403 => 2, _ => 4 } }
fn bits(v: &[f32]) -> Vec<u32> { v.iter().map(|f| f.to_bits()).collect() }

impl Vm {
    /// Una llamada de `GL10` o `GL11`; `args[0]` es el objeto.
    pub(crate) fn gles1_call(&mut self, args: &[u32], sig: &str, name: &str) -> Result<Outcome, VmError> {
        let Some(mut c) = self.mini.gles.take() else { return Ok(Outcome::ReturnVoid) };
        let mut g = match c.fixed.take() { Some(g) => g, None => Box::new(Fixed::new(&mut c)) };
        let done = self.gles1_fixed(&mut c, &mut g, args, sig, name);
        c.fixed = Some(g);
        self.mini.gles = Some(c);
        if let Some(r) = done { return r; }
        match self.gles2_call(args.get(1..).unwrap_or(&[]), sig, name) {
            Err(VmError::NoSuchMethod(_)) => { self.log_framework(format!("GL10.{name}: no se dibuja")); Ok(Outcome::ReturnVoid) }
            r => r,
        }
    }

    /// Lo que ES 2 ya no tiene; `None` si pasa tal cual.
    fn gles1_fixed(&mut self, c: &mut gles2::Context, g: &mut Fixed, args: &[u32], sig: &str, name: &str) -> Option<Result<Outcome, VmError>> {
        let a = |i: usize| args.get(i + 1).copied().unwrap_or(0);
        let void = Some(Ok(Outcome::ReturnVoid));
        // Las de coma fija son las mismas con otros números.
        let fixed = name.ends_with('x') && name != "glLoadMatrix";
        let whole = matches!(name, "glAlphaFuncx" | "glTexEnvx" | "glTexParameterx") as usize;
        let base = if fixed { &name[..name.len() - 1] } else { name.strip_suffix('f').unwrap_or(name) };
        let f = |i: usize| if fixed && i >= whole { a(i) as i32 as f32 / 65536. } else { f32::from_bits(a(i)) };
        let all = |n: usize| (0..n).map(f).collect::<Vec<f32>>();
        match base {
            "glMatrixMode" => { g.mode = match a(0) { 0x1701 => 1, 0x1702 => 2, _ => 0 }; void }
            "glLoadIdentity" => { *g.top() = ONE; void }
            "glPushMatrix" => { let m = *g.top(); let s = &mut g.stacks[g.mode]; if s.len() < 64 { s.push(m); } void }
            "glPopMatrix" => { let s = &mut g.stacks[g.mode]; if s.len() > 1 { s.pop(); } void }
            "glTranslate" => { let v = all(3); let mut m = ONE; m[12..15].copy_from_slice(&v); g.by(&m); void }
            "glScale" => { let v = all(3); let mut m = ONE; (m[0], m[5], m[10]) = (v[0], v[1], v[2]); g.by(&m); void }
            "glRotate" => { let v = all(4); g.by(&turn(v[0], v[1], v[2], v[3])); void }
            "glOrtho" | "glFrustum" => { g.by(&window(&all(6), base == "glFrustum")); void }
            "glLoadMatrix" | "glMultMatrix" => {
                let w = self.gl_words(a(0), a(1) as usize, 16);
                let mut m = ONE;
                for (o, x) in m.iter_mut().zip(w) { *o = if fixed { x as i32 as f32 / 65536. } else { f32::from_bits(x) }; }
                if base == "glLoadMatrix" { *g.top() = m; } else { g.by(&m); }
                void
            }
            "glColor4" => { g.color.copy_from_slice(&all(4)); void }
            "glColor4ub" => { for i in 0..4 { g.color[i] = (a(i) & 255) as f32 / 255.; } void }
            "glMultiTexCoord4" => { if a(0) == 0x84c0 { for i in 0..4 { g.coord[i] = f(i + 1); } } void }
            "glNormal3" | "glShadeModel" | "glHint" | "glLight" | "glLightModel" | "glMaterial" | "glFog" | "glLogicOp" | "glClipPlane" | "glSampleCoverage" | "glNormalPointer"
            | "glLightfv" | "glLightModelfv" | "glMaterialfv" | "glFogfv" => void,
            "glPointSize" => { g.point = f(0); void }
            "glLineWidth" if fixed => { c.put(51, &[&[f(0).to_bits()]]); void }
            "glClearColor" if fixed => { c.put(17, &[&bits(&all(4))]); void }
            "glClearDepth" => { c.put(18, &[&[f(0).to_bits()]]); void }
            "glDepthRange" if fixed => { c.put(35, &[&bits(&all(2))]); void }
            "glAlphaFunc" => { g.alpha_rule = (a(0).saturating_sub(0x200).min(7) as f32, f(1)); if g.alpha.is_some() { g.alpha = Some(g.alpha_rule); } void }
            "glActiveTexture" => { g.unit = a(0).saturating_sub(0x84c0); void }
            "glClientActiveTexture" => { g.client_unit = a(0).saturating_sub(0x84c0); void }
            "glBindTexture" => { if g.unit != 0 { return void; } g.texture = a(1); None }
            "glTexEnv" | "glTexEnvi" | "glTexEnvfv" | "glTexEnviv" | "glTexEnvxv" => {
                if g.unit != 0 { return void; }
                if a(1) == 0x2200 {
                    let v = if base.ends_with('v') { self.gl_words(a(2), a(3) as usize, 1)[0] } else { a(2) };
                    let v = if v > 0xffff { f32::from_bits(v) as u32 } else { v };
                    g.env = match v { 0x1e01 => 1., 0x2101 => 2., 0x0104 => 3., 0x0be2 => 4., _ => 0. };
                } else if a(1) == 0x2201 && base == "glTexEnvfv" {
                    for (o, x) in g.env_color.iter_mut().zip(self.gl_words(a(2), a(3) as usize, 4)) { *o = f32::from_bits(x); }
                }
                void
            }
            "glTexParameter" | "glTexParameteri" => {
                if g.unit != 0 { return void; }
                if a(1) == 0x8191 { if a(2) != 0 { g.mips.insert(g.texture); } else { g.mips.remove(&g.texture); } return void; }
                if fixed { c.put(64, &[&[a(0), a(1), a(2)]]); return void; }
                None
            }
            "glTexImage2D" => {
                if g.unit != 0 { return void; }
                if a(6) == 0x1906 { g.only_alpha.insert(g.texture); } else { g.only_alpha.remove(&g.texture); }
                None
            }
            "glEnable" | "glDisable" => {
                let on = base == "glEnable";
                match a(0) {
                    0x0de1 => { if g.unit == 0 { g.textured = on; } }
                    0x0bc0 => g.alpha = on.then_some(g.alpha_rule),
                    0x0be2 | 0x0b44 | 0x0b71 | 0x0bd0 | 0x8037 | 0x809e | 0x80a0 | 0x0c11 | 0x0b90 => return None,
                    _ => {}
                }
                void
            }
            "glEnableClientState" | "glDisableClientState" => {
                let on = base == "glEnableClientState";
                match a(0) { 0x8074 => g.on[0] = on, 0x8076 => g.on[1] = on, 0x8078 if g.client_unit == 0 => g.on[2] = on, _ => {} }
                void
            }
            "glVertexPointer" | "glColorPointer" | "glTexCoordPointer" => {
                let k = match base { "glVertexPointer" => 0, "glColorPointer" => 1, _ => 2 };
                if k == 2 && g.client_unit != 0 { return void; }
                let memory = sig.contains("Buffer;");
                let at = if !memory { a(3) } else if let Some(ObjectKind::RustByteBuffer { pos, scale, .. }) = self.object(a(3)).map(|o| &o.kind) { (*pos * *scale) as u32 } else { 0 };
                let handle = if memory { a(3) } else { 0 };
                // OpenGL se lo queda hasta que dibuja: que no se recoja.
                if args[0] != 0 { self.set_obj_field(args[0], "Ljavax/microedition/khronos/opengles/GL10;", &format!("gl:{base}"), "Ljava/nio/Buffer;", handle); }
                g.arrays[k] = Some(Pointer { size: a(0).clamp(1, 4), kind: a(1), stride: a(2), buffer: if memory { 0 } else { c.bound[0] }, at, handle });
                void
            }
            "glGetString" if a(0) == 0x1f02 => Some(Ok(Outcome::ReturnObject(self.alloc_string("OpenGL ES-CM 1.1 ASTEROID")))),
            "glGetFloatv" | "glGetFixedv" => {
                let k = match a(0) { 0x0ba6 => 0, 0x0ba7 => 1, 0x0ba8 => 2, _ => return void };
                let m = bits(g.stacks[k].last().unwrap_or(&ONE));
                self.gl_answer(a(1), a(2) as usize, &m);
                void
            }
            "glDrawArrays" => {
                let (first, count) = (a(1), a(2));
                if count == 0 || count > 1 << 20 || !self.gles1_ready(c, g, first.saturating_add(count)) { return void; }
                c.put(39, &[&[a(0), first, count]]);
                void
            }
            "glDrawElements" => {
                let (count, one) = (a(1), wide(a(2)));
                if count == 0 || count > 1 << 20 { return void; }
                if !sig.contains("Buffer;") {
                    if self.gles1_ready(c, g, u32::MAX) { c.put(40, &[&[a(0), count, a(2), a(3)]]); }
                    return void;
                }
                let Some(raw) = self.gl_bytes(a(3)).and_then(|b| b.get(..(count * one) as usize)).map(|b| b.to_vec()) else { return void };
                let most = raw.chunks_exact(one as usize).map(|b| b.iter().rev().fold(0u32, |v, x| v << 8 | *x as u32)).max().unwrap_or(0);
                if self.gles1_ready(c, g, most.saturating_add(1)) { c.put(41, &[&[a(0), count, a(2)], &gles2::pack(&raw)]); }
                void
            }
            _ => None,
        }
    }

    /// Manda al programa el estado de ahora y los `n` primeros vértices.
    fn gles1_ready(&mut self, c: &mut gles2::Context, g: &mut Fixed, n: u32) -> bool {
        if !g.on[0] || g.arrays[0].is_none() { return false; }
        for k in 0..3 {
            let wanted = g.on[k] && (k != 2 || g.textured);
            let Some(p) = g.arrays[k].filter(|_| wanted) else {
                c.put(38, &[&[k as u32]]);
                if k > 0 { c.put(70, &[&[k as u32], &bits(if k == 1 { &g.color } else { &g.coord })]); }
                continue;
            };
            let head = [k as u32, p.size, p.kind, (k == 1 && p.kind == 0x1401) as u32, p.stride];
            if p.buffer != 0 {
                c.put(4, &[&[ARRAYS, p.buffer]]);
                c.put(71, &[&head, &[p.at]]);
            } else {
                let one = p.size * wide(p.kind);
                let step = if p.stride == 0 { one } else { p.stride };
                let Some(ObjectKind::RustByteBuffer { data, .. }) = self.object(p.handle).map(|o| &o.kind) else { return false };
                let from = (p.at as usize).min(data.len());
                let need = ((n - 1) as usize).saturating_mul(step as usize).saturating_add(one as usize);
                let raw = &data[from..data.len().min(from.saturating_add(need))];
                if raw.len() < one as usize || raw.len() > 64 << 20 { return false; }
                c.put(72, &[&head, &gles2::pack(raw)]);
            }
            c.put(43, &[&[k as u32]]);
        }
        let back = c.bound[0];
        c.put(4, &[&[ARRAYS, back]]);
        let last = |k: usize| *g.stacks[k].last().unwrap_or(&ONE);
        c.put(68, &[&[g.spots[0], 4, 1, 0], &bits(&times(&last(1), &last(0)))]);
        c.put(68, &[&[g.spots[1], 4, 1, 0], &bits(&last(2))]);
        c.put(66, &[&[g.spots[2], 1, 1, g.point.to_bits()]]);
        c.put(66, &[&[g.spots[4], 4, 1], &bits(&g.env_color)]);
        let (rule, edge) = g.alpha.unwrap_or((7., 0.));
        let textured = g.textured && g.texture != 0;
        c.put(66, &[&[g.spots[5], 4, 1], &bits(&[if textured { g.env } else { -1. }, rule, edge, g.only_alpha.contains(&g.texture) as u32 as f32])]);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(m: &M4, p: [f32; 3]) -> [f32; 3] { [0, 1, 2].map(|r| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r]) }

    #[test]
    fn las_matrices_son_las_de_opengl() {
        let mut move_ = ONE;
        move_[12] = 5.;
        // Primero gira y luego mueve, como glTranslatef y después glRotatef.
        let p = at(&times(&move_, &turn(90., 0., 0., 1.)), [1., 0., 0.]);
        assert!((p[0] - 5.).abs() < 1e-5 && (p[1] - 1.).abs() < 1e-5, "{p:?}");
        let o = window(&[0., 540., 960., 0., -1., 1.], false);
        assert_eq!(at(&o, [0., 0., 0.]), [-1., 1., 0.]);
        assert_eq!(at(&o, [540., 960., 0.]), [1., -1., 0.]);
    }
}
