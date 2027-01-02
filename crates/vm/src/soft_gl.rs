//! OpenGL ES 1.x sin tarjeta gráfica: las mismas funciones que `gpu.rs` toma
//! del controlador, hechas a mano. Triángulos con perspectiva, dos texturas,
//! combinadores, mezcla, recorte y profundidad. Sin luces, niebla ni plantilla.
//!
//! Los colores van en un `u32` ARGB y las filas de abajo arriba, como en GL.
#![allow(non_snake_case, clippy::missing_safety_doc)]
use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::Arc;
use crate::record::{self, Op, Texture, FILL, TRI};

type Handle = *mut c_void;
type Mat = [f32; 16];
const IDENTITY: Mat = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];
const DEPTH_TEST: u32 = 0x0b71;
const CULL_FACE: u32 = 0x0b44;
const BLEND: u32 = 0x0be2;
const ALPHA_TEST: u32 = 0x0bc0;
const SCISSOR_TEST: u32 = 0x0c11;
const TEXTURE_2D: u32 = 0x0de1;
pub(super) const NAME: &str = "ASTEROID (software)";
const NAME_C: &std::ffi::CStr = c"ASTEROID (software)";
/// Un dibujo con menos píxeles que estos no se reparte entre hilos.
const SHARE_FROM: i64 = 60_000;

#[derive(Clone)]
struct Tex { w: i32, h: i32, data: Vec<u32>, alpha_only: bool, no_alpha: bool, linear: bool, repeat: [bool; 2], sent: Option<Arc<Texture>> }
impl Default for Tex {
    fn default() -> Self { Tex { w: 0, h: 0, data: vec![], alpha_only: false, no_alpha: false, linear: false, repeat: [true; 2], sent: None } }
}

/// Cómo se junta una textura con lo anterior (`glTexEnv`).
#[derive(Clone, Copy)]
struct Env { mode: u32, color: [i32; 4], rgb: u32, alpha: u32, src: [[u32; 3]; 2], op: [[u32; 3]; 2] }
impl Default for Env {
    fn default() -> Self {
        Env { mode: 0x2100, color: [0; 4], rgb: 0x2100, alpha: 0x2100, src: [[0x1702, 0x8578, 0x8576]; 2], op: [[0x300, 0x300, 0x302], [0x302; 3]] }
    }
}

#[derive(Clone, Copy, Default)]
struct Array { on: bool, size: i32, stride: i32, ptr: usize }

struct Ctx {
    w: i32, h: i32,
    color: Vec<u32>,
    depth: Vec<f32>,
    viewport: [i32; 4],
    scissor: [i32; 4],
    clear: u32,
    clear_z: f32,
    on: HashMap<u32, bool>,
    textured: [bool; 2],
    blend: (u32, u32),
    depth_func: u32,
    depth_write: bool,
    color_mask: u32,
    alpha: (u32, i32),
    cull: u32,
    front: u32,
    line: f32,
    point: f32,
    mode: u32,
    stacks: [Vec<Mat>; 4],
    now: [f32; 4],
    vertex: Array,
    colors: Array,
    coords: [Array; 2],
    client: usize,
    unit: usize,
    bound: [u32; 2],
    texs: HashMap<u32, Tex>,
    next: u32,
    env: [Env; 2],
    align: i32,
    error: u32,
    /// Lo dibujado, en órdenes para la GPU de verdad.
    orders: Vec<(Op, Option<Arc<Texture>>)>,
}

impl Ctx {
    fn new() -> Ctx {
        Ctx { w: 0, h: 0, color: vec![], depth: vec![], viewport: [0; 4], scissor: [0; 4], clear: 0, clear_z: 1.0, on: HashMap::new(), textured: [false; 2],
            blend: (1, 0), depth_func: 0x201, depth_write: true, color_mask: !0, alpha: (0x207, 0), cull: 0x405, front: 0x901, line: 1.0, point: 1.0, mode: 0x1700,
            stacks: [vec![IDENTITY], vec![IDENTITY], vec![IDENTITY], vec![IDENTITY]], now: [1.0; 4], vertex: Array::default(), colors: Array::default(), coords: Default::default(),
            client: 0, unit: 0, bound: [0; 2], texs: HashMap::new(), next: 1, env: Default::default(), align: 4, error: 0, orders: vec![] }
    }
    fn is(&self, cap: u32) -> bool { self.on.get(&cap).copied().unwrap_or(false) }
    fn stack(&mut self) -> &mut Vec<Mat> { let i = match self.mode { 0x1701 => 1, 0x1702 => 2 + self.unit, _ => 0 }; &mut self.stacks[i] }
    fn top(&mut self) -> &mut Mat { self.stack().last_mut().expect("nunca vacía") }
    fn times(&mut self, m: &Mat) { let t = self.top(); *t = mul(t, m); }
    fn tex(&mut self) -> &mut Tex { let id = self.bound[self.unit]; self.texs.entry(id).or_default() }
    /// Zona que se puede pintar: x0, y0, x1, y1.
    fn area(&self) -> [i32; 4] {
        let (mut a, s) = ([0, 0, self.w, self.h], self.scissor);
        if self.is(SCISSOR_TEST) { a = [a[0].max(s[0]), a[1].max(s[1]), a[2].min(s[0].saturating_add(s[2])), a[3].min(s[1].saturating_add(s[3]))]; }
        a
    }
}

fn mul(a: &Mat, b: &Mat) -> Mat {
    let mut o = [0.0; 16];
    for c in 0..4 { for r in 0..4 { o[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum(); } }
    o
}
fn apply(m: &Mat, v: [f32; 4]) -> [f32; 4] { std::array::from_fn(|r| (0..4).map(|k| m[k * 4 + r] * v[k]).sum()) }

thread_local! { static CURRENT: Cell<*mut Ctx> = const { Cell::new(null_mut()) }; }
/// Con el contexto de este hilo; sin él, nada.
fn with<R: Default>(f: impl FnOnce(&mut Ctx) -> R) -> R {
    let p = CURRENT.get();
    // SAFETY: lo puso `eglMakeCurrent` en este hilo y `gpu::Surface` lo suelta
    // antes de destruirlo; nadie más lo tiene mientras está puesto.
    if p.is_null() { R::default() } else { f(unsafe { &mut *p }) }
}

// ---- Píxeles ----

fn pack(c: [f32; 4]) -> u32 { let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32; b(c[3]) << 24 | b(c[0]) << 16 | b(c[1]) << 8 | b(c[2]) }
#[inline(always)]
fn mix(a: u32, b: u32, f: u32) -> u32 {
    let g = 256 - f;
    let rb = ((a & 0x00ff_00ff) * g + (b & 0x00ff_00ff) * f) >> 8 & 0x00ff_00ff;
    let ag = ((a >> 8 & 0x00ff_00ff) * g + (b >> 8 & 0x00ff_00ff) * f) & 0xff00_ff00;
    rb | ag
}
/// Por un número de 0 a 256.
#[inline(always)]
fn scale(c: u32, f: u32) -> u32 { ((c & 0x00ff_00ff) * f >> 8 & 0x00ff_00ff) | ((c >> 8 & 0x00ff_00ff) * f & 0xff00_ff00) }
#[inline(always)]
fn up(a: u32) -> u32 { a + (a >> 7) }
#[inline(always)]
fn add(a: u32, b: u32) -> u32 {
    // Suma de cuatro canales que no se pasan al vecino.
    let (l, h) = ((a & 0x00ff_00ff) + (b & 0x00ff_00ff), (a >> 8 & 0x00ff_00ff) + (b >> 8 & 0x00ff_00ff));
    let cap = |v: u32| { let over = v >> 8 & 0x0001_0001; (v | over * 255) & 0x00ff_00ff };
    cap(l) | cap(h) << 8
}
#[inline(always)]
fn times(a: u32, b: u32) -> u32 {
    let m = |s: u32| { let v = (a >> s & 255) * (b >> s & 255) + 128; (v + (v >> 8)) >> 8 << s };
    m(0) | m(8) | m(16) | m(24)
}
fn split(c: u32) -> [i32; 4] { [(c >> 16 & 255) as i32, (c >> 8 & 255) as i32, (c & 255) as i32, (c >> 24) as i32] }
fn join(c: [i32; 4]) -> u32 { let b = |v: i32| v.clamp(0, 255) as u32; b(c[3]) << 24 | b(c[0]) << 16 | b(c[1]) << 8 | b(c[2]) }

impl Tex {
    /// El color en `u`, `v`, en texeles con 8 bits de fracción.
    #[inline(always)]
    fn at(&self, u: i32, v: i32) -> u32 {
        let wrap = |p: i32, n: i32, rep: bool| if rep { p.rem_euclid(n) } else { p.clamp(0, n - 1) };
        if !self.linear { return self.data[(wrap(v >> 8, self.h, self.repeat[1]) * self.w + wrap(u >> 8, self.w, self.repeat[0])) as usize]; }
        let (u, v) = (u - 128, v - 128);
        let (x, y) = (u >> 8, v >> 8);
        let (x0, x1) = (wrap(x, self.w, self.repeat[0]), wrap(x + 1, self.w, self.repeat[0]));
        let (y0, y1) = (wrap(y, self.h, self.repeat[1]) * self.w, wrap(y + 1, self.h, self.repeat[1]) * self.w);
        let (fx, fy) = ((u & 255) as u32, (v & 255) as u32);
        let d = &self.data;
        mix(mix(d[(y0 + x0) as usize], d[(y0 + x1) as usize], fx), mix(d[(y1 + x0) as usize], d[(y1 + x1) as usize], fx), fy)
    }
}

/// Una textura sobre lo anterior, según su `glTexEnv`.
fn combine(e: &Env, t: &Tex, tex: u32, before: u32, primary: u32) -> u32 {
    match e.mode {
        0x1e01 if t.alpha_only => before & 0x00ff_ffff | tex & 0xff00_0000,
        0x1e01 if t.no_alpha => before & 0xff00_0000 | tex & 0x00ff_ffff,
        0x1e01 => tex,
        0x2101 => before & 0xff00_0000 | mix(before, tex, up(tex >> 24)) & 0x00ff_ffff,
        0x0be2 => {
            let (b, x) = (split(before), split(tex));
            join([0, 1, 2, 3].map(|i| if i == 3 { b[3] * x[3] / 255 } else { (b[i] * (255 - x[i]) + e.color[i] * x[i]) / 255 }))
        }
        0x0104 => add(before, tex & 0x00ff_ffff) & 0x00ff_ffff | times(before, tex) & 0xff00_0000,
        0x8570 => {
            let all = [split(tex), e.color, split(primary), split(before)];
            let value = |k: usize, n: usize| -> [i32; 4] {
                let s = all[match e.src[k][n] { 0x8576 => 1, 0x8577 => 2, 0x8578 => 3, _ => 0 }];
                match e.op[k][n] { 0x301 => s.map(|v| 255 - v), 0x302 => [s[3]; 4], 0x303 => [255 - s[3]; 4], _ => s }
            };
            let run = |k: usize, how: u32| -> [i32; 4] {
                let a = value(k, 0);
                let b = if how == 0x1e01 { a } else { value(k, 1) };
                let c = if how == 0x8575 { value(k, 2) } else { b };
                std::array::from_fn(|i| match how { 0x1e01 => a[i], 0x0104 => a[i] + b[i], 0x8574 => a[i] + b[i] - 128, 0x8575 => (a[i] * c[i] + b[i] * (255 - c[i])) / 255, 0x84e7 => a[i] - b[i], _ => a[i] * b[i] / 255 })
            };
            let (c, a) = (run(0, e.rgb), run(1, e.alpha));
            join([c[0], c[1], c[2], a[3]])
        }
        _ => times(before, tex),
    }
}

fn factor(f: u32, s: [i32; 4], d: [i32; 4]) -> [i32; 4] {
    match f {
        0 => [0; 4], 0x300 => s, 0x301 => s.map(|v| 255 - v), 0x302 => [s[3]; 4], 0x303 => [255 - s[3]; 4],
        0x304 => [d[3]; 4], 0x305 => [255 - d[3]; 4], 0x306 => d, 0x307 => d.map(|v| 255 - v),
        0x308 => { let m = s[3].min(255 - d[3]); [m, m, m, 255] }
        _ => [255; 4],
    }
}

// ---- Triángulos ----

/// Un vértice ya en la pantalla. `a`: 1/w, z, y por 1/w el color y las dos
/// coordenadas de textura (en texeles).
const ATTRS: usize = 10;
#[derive(Clone, Copy)]
struct Point { x: f32, y: f32, a: [f32; ATTRS] }
/// Antes de proyectar: posición de recorte, color y coordenadas.
#[derive(Clone, Copy)]
struct Vert { p: [f32; 4], a: [f32; 8] }

/// Lo que hace falta para pintar, sin el lienzo: se comparte entre hilos.
struct Paint<'a> {
    w: i32,
    area: [i32; 4],
    units: Vec<(&'a Tex, Env, usize)>,
    blend: Option<(u32, u32)>,
    alpha: Option<(u32, i32)>,
    depth: Option<(u32, bool)>,
    mask: u32,
    /// Todos los vértices del mismo color: ya hecho.
    flat: Option<u32>,
}

pub(crate) fn passes(func: u32, a: f32, b: f32) -> bool {
    match func { 0x200 => false, 0x201 => a < b, 0x202 => a == b, 0x203 => a <= b, 0x204 => a > b, 0x205 => a != b, 0x206 => a >= b, _ => true }
}

impl Paint<'_> {
    /// La parte del triángulo en las filas `rows`; `color` y `depth` empiezan en la primera.
    fn triangle(&self, t: &[Point; 3], rows: (i32, i32), color: &mut [u32], depth: &mut [f32]) {
        let mut v = *t;
        v.sort_by(|a, b| a.y.total_cmp(&b.y));
        let [p, q, r] = v;
        let det = (q.x - p.x) * (r.y - p.y) - (r.x - p.x) * (q.y - p.y);
        if !det.is_finite() || det.abs() < 1e-6 { return; }
        let dx: [f32; ATTRS] = std::array::from_fn(|i| ((q.a[i] - p.a[i]) * (r.y - p.y) - (r.a[i] - p.a[i]) * (q.y - p.y)) / det);
        let dy: [f32; ATTRS] = std::array::from_fn(|i| ((r.a[i] - p.a[i]) * (q.x - p.x) - (q.a[i] - p.a[i]) * (r.x - p.x)) / det);
        let first = ((p.y - 0.5).ceil().max(-1e6) as i32).max(rows.0).max(self.area[1]);
        let last = ((r.y - 0.5).ceil().min(1e6) as i32).min(rows.1).min(self.area[3]);
        let edge = |a: &Point, b: &Point, y: f32| a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y);
        for y in first..last {
            let c = y as f32 + 0.5;
            let long = edge(&p, &r, c);
            let short = if c < q.y { edge(&p, &q, c) } else { edge(&q, &r, c) };
            let (l, h) = if long < short { (long, short) } else { (short, long) };
            let x0 = ((l - 0.5).ceil().max(-1e6) as i32).max(self.area[0]);
            let x1 = ((h - 0.5).ceil().min(1e6) as i32).min(self.area[2]);
            if x0 >= x1 { continue; }
            let (ox, oy) = (x0 as f32 + 0.5 - p.x, c - p.y);
            let start: [f32; ATTRS] = std::array::from_fn(|i| p.a[i] + dx[i] * ox + dy[i] * oy);
            let from = ((y - rows.0) * self.w + x0) as usize;
            let n = (x1 - x0) as usize;
            let z = if self.depth.is_some() { &mut depth[from..from + n] } else { &mut [][..] };
            self.span(start, &dx, &mut color[from..from + n], z);
        }
    }

    /// Lo de casi siempre: una textura suavizada y sin repetir, de un solo
    /// color, mezclada como en Android o tapando.
    #[inline(always)]
    fn quick(&self) -> Option<(&Tex, u32)> {
        let [(t, e, 0)] = self.units[..] else { return None };
        (e.mode == 0x2100 && t.linear && t.repeat == [false; 2] && t.w < 16000 && t.h < 16000 && self.alpha.is_none() && self.mask == !0
            && matches!(self.blend, None | Some((1 | 0x302, 0x303)))).then_some((t, self.flat?))
    }

    fn span(&self, mut at: [f32; ATTRS], dx: &[f32; ATTRS], out: &mut [u32], depth: &mut [f32]) {
        // La división por w, cada 16 píxeles; en medio, en línea recta.
        const RUN: usize = 16;
        let straight = dx[0].abs() * out.len() as f32 <= at[0].abs() * 1e-4;
        let mut done = 0;
        let real = |a: &[f32; ATTRS]| { let w = 1.0 / a[0]; let mut o = *a; for v in &mut o[2..] { *v *= w; } o };
        let mut here = real(&at);
        while done < out.len() {
            let n = if straight { out.len() - done } else { RUN.min(out.len() - done) };
            let mut next = at;
            for (v, d) in next.iter_mut().zip(dx) { *v += d * n as f32; }
            let there = real(&next);
            let step = 1.0 / n as f32;
            // Coordenadas en texeles con 16 bits de fracción.
            let fix = |v: f32| (v.clamp(-32000.0, 32000.0) * 65536.0) as i64;
            let mut uv: [[i64; 2]; 2] = [[fix(here[6]), fix(here[7])], [fix(here[8]), fix(here[9])]];
            let duv: [[i64; 2]; 2] = [[(fix(there[6]) - uv[0][0]) / n as i64, (fix(there[7]) - uv[0][1]) / n as i64], [(fix(there[8]) - uv[1][0]) / n as i64, (fix(there[9]) - uv[1][1]) / n as i64]];
            let (mut z, dz) = (at[1], dx[1]);
            let (mut c, dc): ([f32; 4], [f32; 4]) = (std::array::from_fn(|i| here[2 + i]), std::array::from_fn(|i| (there[2 + i] - here[2 + i]) * step));
            if let Some((t, flat)) = self.quick() {
                let z = self.depth.map(|(func, write)| (func, write, &mut depth[done..done + n]));
                quick_run(t, flat, self.blend, uv[0], duv[0], (z0(at[1], self.depth.is_some()), dz), &mut out[done..done + n], z);
                done += n;
                (at, here) = (next, there);
                continue;
            }
            for k in 0..n {
                let i = done + k;
                let seen = match self.depth { Some((func, _)) => passes(func, z, depth[i]), None => true };
                if seen {
                    let primary = self.flat.unwrap_or_else(|| pack(c));
                    let mut s = primary;
                    for (t, e, u) in &self.units { s = combine(e, t, t.at((uv[*u][0] >> 8) as i32, (uv[*u][1] >> 8) as i32), s, primary); }
                    if self.alpha.is_none_or(|(f, r)| passes(f, (s >> 24) as f32, r as f32)) {
                        let d = out[i];
                        let new = match self.blend {
                            None => s,
                            // Lo normal en Android: el color ya lleva su opacidad.
                            Some((1, 0x303)) => if s >> 24 == 255 { s } else { add(s, scale(d, 256 - up(s >> 24))) },
                            Some((0x302, 0x303)) => mix(d, s, up(s >> 24)),
                            Some((a, b)) => {
                                let (sv, dv) = (split(s), split(d));
                                let (fa, fb) = (factor(a, sv, dv), factor(b, sv, dv));
                                join(std::array::from_fn(|i| (sv[i] * fa[i] + dv[i] * fb[i] + 127) / 255))
                            }
                        };
                        out[i] = if self.mask == !0 { new } else { d & !self.mask | new & self.mask };
                        if let Some((_, true)) = self.depth { depth[i] = z; }
                    }
                }
                z += dz;
                for ((p, d), _) in uv.iter_mut().zip(&duv).zip(&self.units) { p[0] += d[0]; p[1] += d[1]; }
                if self.flat.is_none() { for (v, d) in c.iter_mut().zip(&dc) { *v += d; } }
            }
            done += n;
            (at, here) = (next, there);
        }
    }
}

#[inline(always)]
fn z0(z: f32, on: bool) -> f32 { if on { z } else { 0.0 } }

/// Un tramo de `Paint::quick`. Agrandando, varios píxeles caen entre los dos
/// mismos texeles: la mezcla de arriba y abajo de cada columna se aprovecha.
#[allow(clippy::too_many_arguments)]
fn quick_run(t: &Tex, flat: u32, blend: Option<(u32, u32)>, uv: [i64; 2], duv: [i64; 2], (z, dz): (f32, f32), out: &mut [u32], depth: Option<(u32, bool, &mut [f32])>) {
    // Si todo el tramo está delante, la profundidad se hace aparte y de golpe.
    let mut some: Option<(u32, bool, &mut [f32])> = None;
    if let Some((func, write, d)) = depth {
        let at = |i: usize| z + dz * i as f32;
        if func == 0x207 || d.iter().enumerate().all(|(i, d)| passes(func, at(i), *d)) {
            if write { for (i, d) in d.iter_mut().enumerate() { *d = at(i); } }
        } else { some = Some((func, write, d)); }
    }
    let (mut u, mut v) = (((uv[0] >> 1) - (128 << 7)) as i32, ((uv[1] >> 1) - (128 << 7)) as i32);
    let (du, dv) = ((duv[0] >> 1) as i32, (duv[1] >> 1) as i32);
    let (w, h, data) = (t.w, t.h, &t.data[..]);
    let tint = flat & 0x00ff_ffff != 0x00ff_ffff;
    let level = up(flat >> 24);
    let mut kept = (i32::MIN, i32::MIN, 0u32, 0u32);
    for (i, d) in out.iter_mut().enumerate() {
        let (x, row) = (u >> 15, v >> 7);
        let fx = (u >> 7 & 255) as u32;
        (u, v) = (u.wrapping_add(du), v.wrapping_add(dv));
        if let Some((func, write, depth)) = &mut some {
            let z = z + dz * i as f32;
            if !passes(*func, z, depth[i]) { continue; }
            if *write { depth[i] = z; }
        }
        if (kept.0, kept.1) != (x, row) {
            let y = row >> 8;
            let (y0, y1) = ((y.clamp(0, h - 1) * w) as usize, ((y + 1).clamp(0, h - 1) * w) as usize);
            let (x0, x1) = (x.clamp(0, w - 1) as usize, (x + 1).clamp(0, w - 1) as usize);
            let fy = (row & 255) as u32;
            kept = (x, row, mix(data[y0 + x0], data[y1 + x0], fy), mix(data[y0 + x1], data[y1 + x1], fy));
        }
        let mut s = mix(kept.2, kept.3, fx);
        if tint { s = times(s, flat); } else if level != 256 { s = s & 0x00ff_ffff | ((s >> 24) * level >> 8) << 24; }
        *d = match blend {
            None => s,
            _ if s >> 24 == 255 => s,
            Some((1, _)) => add(s, scale(*d, 256 - up(s >> 24))),
            _ => mix(*d, s, up(s >> 24)),
        };
    }
}

/// Las órdenes de unos triángulos y de qué textura son.
fn order(shapes: &[[Point; 3]], paint: &Paint, tall: i32) -> Vec<(Op, Option<usize>)> {
    let mut out = Vec::with_capacity(shapes.len() * paint.units.len().max(1));
    let h = tall as f32;
    let [x0, y0, x1, y1] = paint.area;
    let clip = [x0 as f32, (tall - y1) as f32, x1 as f32, (tall - y0) as f32];
    let mode = match paint.blend { None => 0, Some((0x302, _)) => 2, _ => 1 };
    for t in shapes {
        let w = t.map(|p| p.a[0]);
        if w.iter().any(|w| !w.is_finite() || *w <= 0.0) { continue; }
        let color = paint.flat.unwrap_or_else(|| pack(std::array::from_fn(|i| (0..3).map(|k| t[k].a[2 + i] / w[k]).sum::<f32>() / 3.0)));
        let (xs, ys) = (t.map(|p| p.x), t.map(|p| h - p.y));
        let z = t.map(|p| p.a[1].clamp(0.0, 1.0));
        let dst = [z[0], z[1], z[2], paint.depth.map_or(0.0, |d| d.0 as f32)];
        let mode = mode | if paint.depth.is_some_and(|d| d.1) { 8 } else { 0 };
        let mut put = |color: u32, solid: u32, unit: Option<usize>| {
            let uv: [(f32, f32); 3] = std::array::from_fn(|k| unit.map_or((0.0, 0.0), |u| (t[k].a[6 + u * 2] / w[k], t[k].a[7 + u * 2] / w[k])));
            out.push((Op { kind: TRI, color, solid: solid | if unit.is_none() { 4 } else { 0 }, dst, clip,
                src: [xs[0], ys[0], w[0], xs[1]], data: [ys[1], w[1], xs[2], ys[2]], round: [w[2], uv[0].0, uv[0].1, uv[1].0], radius: [0.0, uv[1].1, uv[2].0, uv[2].1], ..Default::default() }, unit));
        };
        let Some((_, env, unit)) = paint.units.first() else { put(color, mode, None); continue };
        put(if env.mode == 0x1e01 { !0 } else { color }, mode, Some(*unit));
        // La segunda, en la Galería, es un fundido hacia otra imagen.
        if let Some((_, env, unit)) = paint.units.get(1) {
            let k = up(if env.mode == 0x8570 { env.color[3] as u32 } else { 255 });
            put(if mode & 3 == 1 { scale(color, k) } else { color & 0x00ff_ffff | ((color >> 24) * k >> 8) << 24 }, if mode & 3 == 0 { mode | 2 } else { mode }, Some(*unit));
        }
    }
    out
}

/// Lo dibujado desde la última vez; `None` sin contexto puesto.
pub(super) fn take_orders() -> Option<Vec<(Op, Option<Arc<Texture>>)>> {
    if CURRENT.get().is_null() { return None; }
    Some(with(|c| std::mem::take(&mut c.orders)))
}

/// Corta contra el plano cercano: lo de detrás de la cámara no se proyecta.
fn clip(t: [Vert; 3], out: &mut Vec<[Vert; 3]>) {
    // Con un pelo de margen: `glDrawTex` con z = 0 cae justo en el plano.
    let inside = |v: &Vert| v.p[2] + v.p[3] + 1e-5;
    if t.iter().all(|v| inside(v) > 0.0) { out.push(t); return; }
    let mut poly: Vec<Vert> = Vec::with_capacity(4);
    for i in 0..3 {
        let (a, b) = (t[i], t[(i + 1) % 3]);
        let (da, db) = (inside(&a), inside(&b));
        if da > 0.0 { poly.push(a); }
        if (da > 0.0) != (db > 0.0) {
            let k = da / (da - db);
            poly.push(Vert { p: std::array::from_fn(|i| a.p[i] + (b.p[i] - a.p[i]) * k), a: std::array::from_fn(|i| a.a[i] + (b.a[i] - a.a[i]) * k) });
        }
    }
    for i in 2..poly.len() { out.push([poly[0], poly[i - 1], poly[i]]); }
}

impl Ctx {
    /// Dibuja los vértices `index` de los vectores activos.
    unsafe fn draw(&mut self, mode: u32, index: &[u32]) {
        if !self.vertex.on || self.vertex.ptr == 0 || self.color.is_empty() { return; }
        // SAFETY: `gpu.rs` entrega vectores de `f32` seguidos con todos los índices dentro.
        let read = |a: &Array, i: u32, k: i32| -> f32 { if k < a.size { unsafe { *((a.ptr as *const u8).add(i as usize * if a.stride == 0 { a.size as usize * 4 } else { a.stride as usize }) as *const f32).add(k as usize) } } else if k == 3 { 1.0 } else { 0.0 } };
        let world = mul(self.stacks[1].last().unwrap(), self.stacks[0].last().unwrap());
        let sizes: [(f32, f32); 2] = std::array::from_fn(|u| self.texs.get(&self.bound[u]).map_or((1.0, 1.0), |t| (t.w as f32, t.h as f32)));
        let turn: [Mat; 2] = [*self.stacks[2].last().unwrap(), *self.stacks[3].last().unwrap()];
        let verts: Vec<Vert> = index.iter().map(|&i| {
            let p = apply(&world, std::array::from_fn(|k| read(&self.vertex, i, k as i32)));
            let c: [f32; 4] = if self.colors.on { std::array::from_fn(|k| read(&self.colors, i, k as i32)) } else { self.now };
            let mut a = [c[0], c[1], c[2], c[3], 0.0, 0.0, 0.0, 0.0];
            for u in 0..2 {
                if !self.coords[u].on { continue; }
                let mut t: [f32; 4] = std::array::from_fn(|k| read(&self.coords[u], i, k as i32));
                if turn[u] != IDENTITY { t = apply(&turn[u], t); }
                let q = if t[3] == 0.0 { 1.0 } else { t[3] };
                (a[4 + u * 2], a[5 + u * 2]) = (t[0] / q * sizes[u].0, t[1] / q * sizes[u].1);
            }
            Vert { p, a }
        }).collect();
        let n = verts.len();
        let mut tris: Vec<[Vert; 3]> = Vec::with_capacity(n);
        let mut push = |a: usize, b: usize, c: usize| clip([verts[a], verts[b], verts[c]], &mut tris);
        match mode {
            4 => for i in (2..n).step_by(3) { push(i - 2, i - 1, i) },
            5 => for i in 2..n { if i % 2 == 0 { push(i - 2, i - 1, i) } else { push(i - 1, i - 2, i) } },
            6 => for i in 2..n { push(0, i - 1, i) },
            _ => {}
        }
        let vp = self.viewport.map(|v| v as f32);
        let point = |v: &Vert| -> Point {
            let w = 1.0 / v.p[3];
            let mut a = [w, (v.p[2] * w + 1.0) * 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
            for (o, s) in a[2..].iter_mut().zip(&v.a) { *o = s * w; }
            Point { x: vp[0] + (v.p[0] * w + 1.0) * 0.5 * vp[2], y: vp[1] + (v.p[1] * w + 1.0) * 0.5 * vp[3], a }
        };
        let mut shapes: Vec<[Point; 3]> = tris.iter().map(|t| [point(&t[0]), point(&t[1]), point(&t[2])]).collect();
        let cull = self.is(CULL_FACE) && mode >= 4;
        if cull {
            let (front, which) = (self.front, self.cull);
            shapes.retain(|t| {
                let area = (t[1].x - t[0].x) * (t[2].y - t[0].y) - (t[2].x - t[0].x) * (t[1].y - t[0].y);
                let facing = (area > 0.0) == (front == 0x901);
                match which { 0x404 => !facing, 0x405 => facing, _ => false }
            });
        }
        // Puntos y líneas: cuadrados y tiras en la pantalla.
        let quad = |p: [Point; 4], out: &mut Vec<[Point; 3]>| { out.push([p[0], p[1], p[2]]); out.push([p[0], p[2], p[3]]); };
        let good = |v: &Vert| v.p[3] > 1e-5 && v.p[2] + v.p[3] > -1e-5;
        if mode == 0 {
            let s = (self.point * 0.5).max(0.5);
            for v in verts.iter().filter(|v| good(v)) { let p = point(v); quad([(-s, -s), (s, -s), (s, s), (-s, s)].map(|(x, y)| Point { x: p.x + x, y: p.y + y, ..p }), &mut shapes); }
        } else if mode < 4 {
            let pairs: Vec<(usize, usize)> = match mode { 1 => (0..n / 2).map(|i| (i * 2, i * 2 + 1)).collect(), _ => (1..n).map(|i| (i - 1, i)).chain((mode == 2 && n > 2).then_some((n - 1, 0))).collect() };
            let s = (self.line * 0.5).max(0.5);
            for (i, j) in pairs {
                if !good(&verts[i]) || !good(&verts[j]) { continue; }
                let (a, b) = (point(&verts[i]), point(&verts[j]));
                let len = (b.x - a.x).hypot(b.y - a.y).max(1e-3);
                let (x, y) = (-(b.y - a.y) / len * s, (b.x - a.x) / len * s);
                quad([Point { x: a.x + x, y: a.y + y, ..a }, Point { x: b.x + x, y: b.y + y, ..b }, Point { x: b.x - x, y: b.y - y, ..b }, Point { x: a.x - x, y: a.y - y, ..a }], &mut shapes);
            }
        }
        if shapes.is_empty() { return; }
        if self.is(DEPTH_TEST) && self.depth.len() != self.color.len() { self.depth = vec![self.clear_z; self.color.len()]; }
        let area = self.area();
        if area[0] >= area[2] || area[1] >= area[3] { return; }
        let paint = Paint {
            w: self.w, area,
            units: (0..2).filter(|u| self.textured[*u]).filter_map(|u| self.texs.get(&self.bound[u]).filter(|t| t.w > 0 && t.h > 0 && t.data.len() >= (t.w * t.h) as usize).map(|t| (t, self.env[u], u))).collect(),
            blend: self.is(BLEND).then_some(self.blend).filter(|b| *b != (1, 0)),
            alpha: self.is(ALPHA_TEST).then_some(self.alpha).filter(|a| a.0 != 0x207),
            depth: self.is(DEPTH_TEST).then_some((self.depth_func, self.depth_write)),
            mask: self.color_mask,
            flat: (!self.colors.on).then(|| pack(self.now)),
        };
        if record::recording() {
            let orders = order(&shapes, &paint, self.h);
            let ids: [u32; 2] = self.bound;
            for (mut op, unit) in orders {
                let tex = unit.and_then(|u| self.texs.get_mut(&ids[u])).map(|t| t.sent.get_or_insert_with(|| record::own_texture(t.w as usize, t.h as usize, t.data.clone())).clone());
                op.tex = tex.as_ref().map_or(0, |t| t.id);
                self.orders.push((op, tex));
            }
            return;
        }
        // Filas que toca, y cuánto hay que pintar más o menos.
        let (mut low, mut high, mut load) = (f32::MAX, f32::MIN, 0.0f32);
        for t in &shapes {
            let (y0, y1) = (t[0].y.min(t[1].y).min(t[2].y), t[0].y.max(t[1].y).max(t[2].y));
            (low, high) = (low.min(y0), high.max(y1));
            load += ((t[1].x - t[0].x) * (t[2].y - t[0].y) - (t[2].x - t[0].x) * (t[1].y - t[0].y)).abs() * 0.5;
        }
        let (low, high) = ((low.max(-1e6) as i32 - 1).max(area[1]), (high.min(1e6) as i32 + 2).min(area[3]));
        if low >= high { return; }
        let w = self.w as usize;
        let color = &mut self.color[low as usize * w..high as usize * w];
        let depth = if paint.depth.is_some() { &mut self.depth[low as usize * w..high as usize * w] } else { &mut [][..] };
        let hands = if (load as i64) < SHARE_FROM { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 4) };
        let each = ((high - low) as usize).div_ceil(hands);
        let work = |from: i32, color: &mut [u32], depth: &mut [f32]| {
            let rows = (from, from + (color.len() / w) as i32);
            for t in &shapes { paint.triangle(t, rows, color, depth); }
        };
        if hands == 1 { return work(low, color, depth); }
        std::thread::scope(|s| {
            let mut z = depth.chunks_mut(each * w);
            for (i, part) in color.chunks_mut(each * w).enumerate() {
                let z = z.next().unwrap_or(&mut []);
                let work = &work;
                s.spawn(move || work(low + (i * each) as i32, part, z));
            }
        });
    }

    /// Una imagen de la app a ARGB. `None`: formato que no hay en GL ES 1.
    unsafe fn pixels(&self, w: i32, h: i32, format: u32, ty: u32, p: *const c_void) -> Option<Vec<u32>> {
        let per = match (format, ty) { (_, 0x8033 | 0x8034 | 0x8363) | (0x190a, 0x1401) => 2, (0x1906 | 0x1909, 0x1401) => 1, (0x1907, 0x1401) => 3, (0x1908 | 0x80e1, 0x1401) => 4, _ => return None };
        let (w, h) = (w.max(0) as usize, h.max(0) as usize);
        if p.is_null() { return Some(vec![0; w * h]); }
        let align = self.align.max(1) as usize;
        let row = (w * per).div_ceil(align) * align;
        let mut out = Vec::with_capacity(w * h);
        for y in 0..h {
            // SAFETY: `gl11.rs` comprueba que hay `h` filas de este ancho.
            let line = unsafe { std::slice::from_raw_parts(p.cast::<u8>().add(y * row), w * per) };
            out.extend(line.chunks_exact(per).map(|b| {
                let b = |i: usize| b[i] as u32;
                let half = || b(0) | b(1) << 8;
                let wide = |v: u32, bits: u32| v * 255 / ((1 << bits) - 1);
                match (format, ty) {
                    (_, 0x8363) => { let v = half(); 0xff00_0000 | wide(v >> 11, 5) << 16 | wide(v >> 5 & 63, 6) << 8 | wide(v & 31, 5) }
                    (_, 0x8033) => { let v = half(); wide(v & 15, 4) << 24 | wide(v >> 12, 4) << 16 | wide(v >> 8 & 15, 4) << 8 | wide(v >> 4 & 15, 4) }
                    (_, 0x8034) => { let v = half(); (v & 1) * 0xff00_0000 | wide(v >> 11, 5) << 16 | wide(v >> 6 & 31, 5) << 8 | wide(v >> 1 & 31, 5) }
                    (0x1906, _) => b(0) << 24 | 0x00ff_ffff,
                    (0x1909, _) => 0xff00_0000 | b(0) * 0x01_0101,
                    (0x190a, _) => b(1) << 24 | b(0) * 0x01_0101,
                    (0x1907, _) => 0xff00_0000 | b(0) << 16 | b(1) << 8 | b(2),
                    (0x80e1, _) => b(3) << 24 | b(2) << 16 | b(1) << 8 | b(0),
                    _ => b(3) << 24 | b(0) << 16 | b(1) << 8 | b(2),
                }
            }));
        }
        Some(out)
    }
}

// ---- EGL: lo justo para tener un lienzo y un contexto ----

pub(super) unsafe extern "C" fn eglGetPlatformDisplay(_: u32, _: Handle, _: *const isize) -> Handle { 1 as Handle }
pub(super) unsafe extern "C" fn eglInitialize(_: Handle, _: *mut i32, _: *mut i32) -> u32 { 1 }
pub(super) unsafe extern "C" fn eglBindAPI(_: u32) -> u32 { 1 }
pub(super) unsafe extern "C" fn eglChooseConfig(_: Handle, _: *const i32, out: *mut Handle, _: i32, n: *mut i32) -> u32 { unsafe { *out = 1 as Handle; *n = 1; } 1 }
pub(super) unsafe extern "C" fn eglCreatePbufferSurface(_: Handle, _: Handle, dims: *const i32) -> Handle {
    // SAFETY: `gpu.rs` pasa [ANCHO, w, ALTO, h, FIN].
    let (w, h) = unsafe { (*dims.add(1), *dims.add(3)) };
    Box::into_raw(Box::new((w, h))).cast()
}
pub(super) unsafe extern "C" fn eglCreateContext(_: Handle, _: Handle, _: Handle, _: *const i32) -> Handle { Box::into_raw(Box::new(Ctx::new())).cast() }
pub(super) unsafe extern "C" fn eglMakeCurrent(_: Handle, draw: Handle, _: Handle, ctx: Handle) -> u32 {
    CURRENT.set(ctx.cast());
    if ctx.is_null() || draw.is_null() { return 1; }
    // SAFETY: los dos los creó este módulo y siguen vivos.
    let (c, (w, h)) = unsafe { (&mut *ctx.cast::<Ctx>(), *draw.cast::<(i32, i32)>()) };
    if (c.w, c.h) != (w, h) {
        if c.color.is_empty() { c.viewport = [0, 0, w, h]; c.scissor = [0, 0, w, h]; }
        (c.w, c.h) = (w, h); c.color = vec![0xff00_0000; (w * h) as usize]; c.depth = vec![];
    }
    1
}
pub(super) unsafe extern "C" fn eglGetCurrentContext() -> Handle { CURRENT.get().cast() }
// SAFETY: cada asa se destruye una vez, en `Surface::drop`.
pub(super) unsafe extern "C" fn eglDestroySurface(_: Handle, s: Handle) -> u32 { drop(unsafe { Box::from_raw(s.cast::<(i32, i32)>()) }); 1 }
pub(super) unsafe extern "C" fn eglDestroyContext(_: Handle, c: Handle) -> u32 { drop(unsafe { Box::from_raw(c.cast::<Ctx>()) }); 1 }

// ---- GL ----

pub(super) unsafe extern "C" fn glGetString(_: u32) -> *const i8 { NAME_C.as_ptr().cast() }
pub(super) unsafe extern "C" fn glGetError() -> u32 { with(|c| std::mem::take(&mut c.error)) }
pub(super) unsafe extern "C" fn glViewport(x: i32, y: i32, w: i32, h: i32) { with(|c| c.viewport = [x, y, w, h]) }
pub(super) unsafe extern "C" fn glClearColor(r: f32, g: f32, b: f32, a: f32) { with(|c| c.clear = pack([r, g, b, a])) }
pub(super) unsafe extern "C" fn glClearDepth(z: f64) { with(|c| c.clear_z = z as f32) }
pub(super) unsafe extern "C" fn glClear(what: u32) {
    with(|c| {
        let [x0, y0, x1, y1] = c.area();
        if record::recording() {
            if what & 0x4100 == 0 || x0 >= x1 || y0 >= y1 { return; }
            let (color, z) = (what & 0x4000 != 0, what & 0x100 != 0);
            if color && [x0, y0, x1, y1] == [0, 0, c.w, c.h] { c.orders.clear(); }
            let b = [x0 as f32, (c.h - y1) as f32, x1 as f32, (c.h - y0) as f32];
            c.orders.push((Op { kind: FILL, solid: if z { record::RESET } else { 0 }, color: if color { c.clear | 0xff00_0000 } else { 0 }, dst: b, clip: b, ..Default::default() }, None));
            return;
        }
        for y in y0..y1 {
            if x0 >= x1 { break; }
            let row = (y * c.w + x0) as usize..(y * c.w + x1) as usize;
            if what & 0x4000 != 0 { let (v, m) = (c.clear, c.color_mask); for p in &mut c.color[row.clone()] { *p = *p & !m | v & m; } }
            if what & 0x100 != 0 && c.depth_write && !c.depth.is_empty() { let z = c.clear_z; c.depth[row].fill(z); }
        }
    })
}
fn set(cap: u32, on: bool) { with(|c| { if cap == TEXTURE_2D { c.textured[c.unit] = on; } else { c.on.insert(cap, on); } }) }
pub(super) unsafe extern "C" fn glEnable(cap: u32) { set(cap, true) }
pub(super) unsafe extern "C" fn glDisable(cap: u32) { set(cap, false) }
pub(super) unsafe extern "C" fn glDepthFunc(f: u32) { with(|c| c.depth_func = f) }
pub(super) unsafe extern "C" fn glBlendFunc(a: u32, b: u32) { with(|c| c.blend = (a, b)) }
pub(super) unsafe extern "C" fn glShadeModel(_: u32) {}
pub(super) unsafe extern "C" fn glMatrixMode(m: u32) { with(|c| c.mode = m) }
pub(super) unsafe extern "C" fn glLoadIdentity() { with(|c| *c.top() = IDENTITY) }
pub(super) unsafe extern "C" fn glPushMatrix() { with(|c| { let s = c.stack(); if s.len() < 64 { let t = s[s.len() - 1]; s.push(t); } else { c.error = 0x503; } }) }
pub(super) unsafe extern "C" fn glPopMatrix() { with(|c| { if c.stack().len() > 1 { c.stack().pop(); } else { c.error = 0x504; } }) }
pub(super) unsafe extern "C" fn glFrustum(l: f64, r: f64, b: f64, t: f64, n: f64, f: f64) {
    let [l, r, b, t, n, f] = [l, r, b, t, n, f].map(|v| v as f32);
    with(|c| c.times(&[2. * n / (r - l), 0., 0., 0., 0., 2. * n / (t - b), 0., 0., (r + l) / (r - l), (t + b) / (t - b), -(f + n) / (f - n), -1., 0., 0., -2. * f * n / (f - n), 0.]))
}
pub(super) unsafe extern "C" fn glOrtho(l: f64, r: f64, b: f64, t: f64, n: f64, f: f64) {
    let [l, r, b, t, n, f] = [l, r, b, t, n, f].map(|v| v as f32);
    with(|c| c.times(&[2. / (r - l), 0., 0., 0., 0., 2. / (t - b), 0., 0., 0., 0., -2. / (f - n), 0., -(r + l) / (r - l), -(t + b) / (t - b), -(f + n) / (f - n), 1.]))
}
pub(super) unsafe extern "C" fn glTranslatef(x: f32, y: f32, z: f32) { let mut m = IDENTITY; (m[12], m[13], m[14]) = (x, y, z); with(|c| c.times(&m)) }
pub(super) unsafe extern "C" fn glScalef(x: f32, y: f32, z: f32) { let mut m = IDENTITY; (m[0], m[5], m[10]) = (x, y, z); with(|c| c.times(&m)) }
pub(super) unsafe extern "C" fn glRotatef(angle: f32, x: f32, y: f32, z: f32) {
    let len = (x * x + y * y + z * z).sqrt();
    if len < 1e-9 { return; }
    let (x, y, z) = (x / len, y / len, z / len);
    let (s, k) = angle.to_radians().sin_cos();
    let i = 1.0 - k;
    with(|c| c.times(&[x * x * i + k, y * x * i + z * s, z * x * i - y * s, 0., x * y * i - z * s, y * y * i + k, z * y * i + x * s, 0., x * z * i + y * s, y * z * i - x * s, z * z * i + k, 0., 0., 0., 0., 1.]))
}
pub(super) unsafe extern "C" fn glLoadMatrixf(m: *const f32) { let m = unsafe { *m.cast::<Mat>() }; with(|c| *c.top() = m) }
pub(super) unsafe extern "C" fn glMultMatrixf(m: *const f32) { let m = unsafe { *m.cast::<Mat>() }; with(|c| c.times(&m)) }
pub(super) unsafe extern "C" fn glColor4f(r: f32, g: f32, b: f32, a: f32) { with(|c| c.now = [r, g, b, a]) }
fn array(c: &mut Ctx, which: u32) -> Option<&mut Array> { Some(match which { 0x8074 => &mut c.vertex, 0x8076 => &mut c.colors, 0x8078 => { let u = c.client; &mut c.coords[u] } _ => return None }) }
pub(super) unsafe extern "C" fn glEnableClientState(w: u32) { with(|c| if let Some(a) = array(c, w) { a.on = true }) }
pub(super) unsafe extern "C" fn glDisableClientState(w: u32) { with(|c| if let Some(a) = array(c, w) { a.on = false }) }
fn point_to(which: u32, size: i32, stride: i32, p: *const c_void) { with(|c| if let Some(a) = array(c, which) { (a.size, a.stride, a.ptr) = (size, stride, p as usize) }) }
pub(super) unsafe extern "C" fn glVertexPointer(n: i32, _: u32, s: i32, p: *const c_void) { point_to(0x8074, n, s, p) }
pub(super) unsafe extern "C" fn glColorPointer(n: i32, _: u32, s: i32, p: *const c_void) { point_to(0x8076, n, s, p) }
pub(super) unsafe extern "C" fn glTexCoordPointer(n: i32, _: u32, s: i32, p: *const c_void) { point_to(0x8078, n, s, p) }
pub(super) unsafe extern "C" fn glNormalPointer(_: u32, _: i32, _: *const c_void) {}
pub(super) unsafe extern "C" fn glDrawArrays(mode: u32, first: i32, n: i32) { let v: Vec<u32> = (first.max(0) as u32..(first.max(0) + n.max(0)) as u32).collect(); with(|c| unsafe { c.draw(mode, &v) }) }
pub(super) unsafe extern "C" fn glDrawElements(mode: u32, n: i32, _: u32, p: *const c_void) {
    // SAFETY: `gl11.rs` pasa siempre `n` índices de 32 bits.
    let v = unsafe { std::slice::from_raw_parts(p.cast::<u32>(), n.max(0) as usize) };
    with(|c| unsafe { c.draw(mode, v) })
}
pub(super) unsafe extern "C" fn glActiveTexture(u: u32) { with(|c| c.unit = u.wrapping_sub(0x84c0).min(1) as usize) }
pub(super) unsafe extern "C" fn glClientActiveTexture(u: u32) { with(|c| c.client = u.wrapping_sub(0x84c0).min(1) as usize) }
pub(super) unsafe extern "C" fn glGenTextures(n: i32, out: *mut u32) { with(|c| for i in 0..n.max(0) as usize { unsafe { *out.add(i) = c.next; } c.next += 1; }) }
pub(super) unsafe extern "C" fn glDeleteTextures(n: i32, ids: *const u32) {
    with(|c| for i in 0..n.max(0) as usize { let id = unsafe { *ids.add(i) }; c.texs.remove(&id); for b in &mut c.bound { if *b == id { *b = 0; } } })
}
pub(super) unsafe extern "C" fn glBindTexture(_: u32, id: u32) { with(|c| c.bound[c.unit] = id) }
pub(super) unsafe extern "C" fn glTexParameteri(_: u32, what: u32, v: i32) {
    with(|c| { let t = c.tex(); match what { 0x2801 => t.linear = matches!(v, 0x2601 | 0x2701 | 0x2703), 0x2802 => t.repeat[0] = v == 0x2901, 0x2803 => t.repeat[1] = v == 0x2901, _ => {} } })
}
pub(super) unsafe extern "C" fn glTexEnvf(_: u32, what: u32, v: f32) {
    with(|c| { let e = &mut c.env[c.unit]; let v = v as u32; match what {
        0x2200 => e.mode = v, 0x8571 => e.rgb = v, 0x8572 => e.alpha = v,
        0x8580..=0x8582 => e.src[0][(what - 0x8580) as usize] = v, 0x8588..=0x858a => e.src[1][(what - 0x8588) as usize] = v,
        0x8590..=0x8592 => e.op[0][(what - 0x8590) as usize] = v, 0x8598..=0x859a => e.op[1][(what - 0x8598) as usize] = v,
        _ => {} } })
}
pub(super) unsafe extern "C" fn glTexEnvfv(_: u32, what: u32, v: *const f32) { let v = unsafe { *v.cast::<[f32; 4]>() }; if what == 0x2201 { with(|c| c.env[c.unit].color = split(pack(v))) } else { unsafe { glTexEnvf(0, what, v[0]) } } }
pub(super) unsafe extern "C" fn glTexImage2D(_: u32, level: i32, _: i32, w: i32, h: i32, _: i32, format: u32, ty: u32, p: *const c_void) {
    // Los niveles pequeños no se usan: se filtra siempre el grande.
    if level != 0 { return; }
    with(|c| match unsafe { c.pixels(w, h, format, ty, p) } {
        Some(data) => { let t = c.tex(); (t.w, t.h, t.data, t.alpha_only, t.no_alpha) = (w, h, data, format == 0x1906, matches!(format, 0x1907 | 0x1909)); t.sent = None; }
        None => c.error = 0x500,
    })
}
pub(super) unsafe extern "C" fn glTexSubImage2D(_: u32, level: i32, x: i32, y: i32, w: i32, h: i32, format: u32, ty: u32, p: *const c_void) {
    if level != 0 { return; }
    with(|c| {
        let Some(data) = (unsafe { c.pixels(w, h, format, ty, p) }) else { c.error = 0x500; return };
        let t = c.tex();
        if x < 0 || y < 0 || w < 0 || h < 0 || x + w > t.w || y + h > t.h { c.error = 0x501; return; }
        if w == 0 { return; }
        t.sent = None;
        for (i, row) in data.chunks_exact(w as usize).enumerate() { let at = ((y as usize + i) * t.w as usize) + x as usize; t.data[at..at + w as usize].copy_from_slice(row); }
    })
}
pub(super) unsafe extern "C" fn glCopyTexImage2D(a: u32, level: i32, format: u32, x: i32, y: i32, w: i32, h: i32, _: i32) {
    if level != 0 || w < 0 || h < 0 || w > 4096 || h > 4096 { return; }
    with(|c| { let t = c.tex(); (t.w, t.h, t.data, t.alpha_only, t.no_alpha) = (w, h, vec![0; (w * h) as usize], false, format == 0x1907); t.sent = None; });
    unsafe { glCopyTexSubImage2D(a, 0, 0, 0, x, y, w, h) }
}
pub(super) unsafe extern "C" fn glCopyTexSubImage2D(_: u32, level: i32, tx: i32, ty: i32, x: i32, y: i32, w: i32, h: i32) {
    if level != 0 { return; }
    with(|c| {
        let (cw, ch, id) = (c.w, c.h, c.bound[c.unit]);
        let Some(t) = c.texs.get_mut(&id) else { return };
        for j in 0..h { for i in 0..w {
            let (sx, sy, dx, dy) = (x + i, y + j, tx + i, ty + j);
            if (0..cw).contains(&sx) && (0..ch).contains(&sy) && (0..t.w).contains(&dx) && (0..t.h).contains(&dy) { t.data[(dy * t.w + dx) as usize] = c.color[(sy * cw + sx) as usize]; }
        } }
    })
}
pub(super) unsafe extern "C" fn glPixelStorei(what: u32, v: i32) { if what == 0x0cf5 { with(|c| c.align = v) } }
pub(super) unsafe extern "C" fn glScissor(x: i32, y: i32, w: i32, h: i32) { with(|c| c.scissor = [x, y, w, h]) }
pub(super) unsafe extern "C" fn glDepthMask(on: u8) { with(|c| c.depth_write = on != 0) }
pub(super) unsafe extern "C" fn glColorMask(r: u8, g: u8, b: u8, a: u8) { with(|c| c.color_mask = [(r, 16), (g, 8), (b, 0), (a, 24)].iter().filter(|m| m.0 != 0).map(|m| 255u32 << m.1).sum()) }
pub(super) unsafe extern "C" fn glAlphaFunc(f: u32, r: f32) { with(|c| c.alpha = (f, (r.clamp(0.0, 1.0) * 255.0 + 0.5) as i32)) }
pub(super) unsafe extern "C" fn glCullFace(f: u32) { with(|c| c.cull = f) }
pub(super) unsafe extern "C" fn glFrontFace(f: u32) { with(|c| c.front = f) }
pub(super) unsafe extern "C" fn glLineWidth(w: f32) { with(|c| c.line = w) }
pub(super) unsafe extern "C" fn glPointSize(w: f32) { with(|c| c.point = w) }
pub(super) unsafe extern "C" fn glHint(_: u32, _: u32) {}
pub(super) unsafe extern "C" fn glPolygonOffset(_: f32, _: f32) {}
pub(super) unsafe extern "C" fn glLogicOp(_: u32) {}
pub(super) unsafe extern "C" fn glStencilFunc(_: u32, _: i32, _: u32) {}
pub(super) unsafe extern "C" fn glStencilOp(_: u32, _: u32, _: u32) {}
pub(super) unsafe extern "C" fn glStencilMask(_: u32) {}
pub(super) unsafe extern "C" fn glClearStencil(_: i32) {}
pub(super) unsafe extern "C" fn glNormal3f(_: f32, _: f32, _: f32) {}
pub(super) unsafe extern "C" fn glMultiTexCoord4f(_: u32, _: f32, _: f32, _: f32, _: f32) {}
pub(super) unsafe extern "C" fn glLightf(_: u32, _: u32, _: f32) {}
pub(super) unsafe extern "C" fn glLightfv(_: u32, _: u32, _: *const f32) {}
pub(super) unsafe extern "C" fn glLightModelf(_: u32, _: f32) {}
pub(super) unsafe extern "C" fn glLightModelfv(_: u32, _: *const f32) {}
pub(super) unsafe extern "C" fn glMaterialf(_: u32, _: u32, _: f32) {}
pub(super) unsafe extern "C" fn glMaterialfv(_: u32, _: u32, _: *const f32) {}
pub(super) unsafe extern "C" fn glFogf(_: u32, _: f32) {}
pub(super) unsafe extern "C" fn glFogfv(_: u32, _: *const f32) {}
pub(super) unsafe extern "C" fn glGetIntegerv(what: u32, out: *mut i32) {
    with(|c| {
        let v: &[i32] = &match what { 0x0d33 => vec![2048], 0x84e2 => vec![2], 0x0ba2 => c.viewport.to_vec(), 0x0d3a => vec![4096, 4096], 0x8069 => vec![c.bound[c.unit] as i32], 0x0ba0 => vec![c.mode as i32], 0x0d52..=0x0d55 => vec![8], 0x0d56 => vec![24], _ => vec![0] };
        // SAFETY: quien llama da sitio para 64.
        for (i, n) in v.iter().enumerate() { unsafe { *out.add(i) = *n; } }
    })
}
pub(super) unsafe extern "C" fn glGetFloatv(what: u32, out: *mut f32) {
    with(|c| {
        let v: Vec<f32> = match what { 0x0ba6 => c.stacks[0].last().unwrap().to_vec(), 0x0ba7 => c.stacks[1].last().unwrap().to_vec(), 0x0ba8 => c.stacks[2 + c.unit].last().unwrap().to_vec(), 0x0b00 => c.now.to_vec(), _ => vec![0.0] };
        // SAFETY: quien llama da sitio para 64.
        for (i, n) in v.iter().enumerate() { unsafe { *out.add(i) = *n; } }
    })
}
pub(super) unsafe extern "C" fn glReadPixels(x: i32, y: i32, w: i32, h: i32, _: u32, _: u32, out: Handle) {
    // Solo la lee `Surface::read`, entera y en ARGB, que es como está.
    with(|c| if (x, y, w, h) == (0, 0, c.w, c.h) { unsafe { std::ptr::copy_nonoverlapping(c.color.as_ptr(), out.cast::<u32>(), c.color.len()) } })
}
pub(super) unsafe extern "C" fn glFinish() {}
pub(super) unsafe extern "C" fn glFlush() {}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un contexto de 16 x 16, puesto en este hilo mientras dura `f`.
    fn scene(f: impl FnOnce()) -> Vec<u32> {
        unsafe {
            let s = eglCreatePbufferSurface(null_mut(), null_mut(), [0, 16, 0, 16, 0].as_ptr());
            let c = eglCreateContext(null_mut(), null_mut(), null_mut(), std::ptr::null());
            eglMakeCurrent(null_mut(), s, s, c);
            glClearColor(0., 0., 0., 1.); glClear(0x4100);
            f();
            let mut out = vec![0u32; 256];
            glReadPixels(0, 0, 16, 16, 0, 0, out.as_mut_ptr().cast());
            eglMakeCurrent(null_mut(), null_mut(), null_mut(), null_mut());
            eglDestroyContext(null_mut(), c); eglDestroySurface(null_mut(), s);
            out
        }
    }
    const FULL: [f32; 8] = [-1., -1., 1., -1., -1., 1., 1., 1.];
    unsafe fn quad(v: &[f32]) { unsafe { glEnableClientState(0x8074); glVertexPointer(2, 0x1406, 0, v.as_ptr().cast()); glDrawArrays(5, 0, 4); } }

    #[test]
    fn un_cuadrado_lo_llena_todo_una_sola_vez() {
        let out = scene(|| unsafe { glEnable(BLEND); glBlendFunc(0x302, 1); glColor4f(1., 0., 0., 0.5); quad(&FULL); });
        assert!(out.iter().all(|p| (p >> 16 & 255).abs_diff(64) < 3 || (p >> 16 & 255).abs_diff(128) < 3), "{:x}", out[0]);
        assert!(out.iter().all(|p| *p == out[0]), "la diagonal no se pinta dos veces");
    }

    #[test]
    fn la_textura_cae_en_su_sitio() {
        let px = [0xff00_00ffu32, 0xff00_ff00, 0xffff_0000, 0xffff_ffff];
        let uv = [0f32, 0., 1., 0., 0., 1., 1., 1.];
        let out = scene(|| unsafe {
            let mut id = 0; glGenTextures(1, &mut id); glBindTexture(TEXTURE_2D, id); glEnable(TEXTURE_2D);
            glTexImage2D(TEXTURE_2D, 0, 0, 2, 2, 0, 0x80e1, 0x1401, px.as_ptr().cast());
            glEnableClientState(0x8078); glTexCoordPointer(2, 0x1406, 0, uv.as_ptr().cast());
            quad(&FULL);
        });
        assert_eq!([out[0], out[15], out[240], out[255]], px);
    }

    #[test]
    fn lo_cercano_tapa_a_lo_lejano_y_lo_de_detras_se_corta() {
        let out = scene(|| unsafe {
            glMatrixMode(0x1701); glLoadIdentity(); glFrustum(-1., 1., -1., 1., 1., 10.); glMatrixMode(0x1700);
            glEnable(DEPTH_TEST); glClear(0x100);
            let at = |z: f32| [-9., -9., z, 9., -9., z, -9., 9., z, 9., 9., z];
            let (near, far) = (at(-2.), at(-5.));
            glEnableClientState(0x8074);
            glColor4f(0., 1., 0., 1.); glVertexPointer(3, 0x1406, 0, near.as_ptr().cast()); glDrawArrays(5, 0, 4);
            glColor4f(1., 0., 0., 1.); glVertexPointer(3, 0x1406, 0, far.as_ptr().cast()); glDrawArrays(5, 0, 4);
            // Un suelo que pasa por debajo de la cámara.
            let floor = [-9f32, -0.5, 5., 9., -0.5, 5., -9., -0.5, -9., 9., -0.5, -9.];
            glColor4f(0., 0., 1., 1.); glVertexPointer(3, 0x1406, 0, floor.as_ptr().cast()); glDrawArrays(5, 0, 4);
        });
        assert_eq!(out[255], 0xff00_ff00);
        assert_eq!((out[4 * 16 + 8], out[8]), (0xff00_00ff, 0xff00_ff00), "el suelo empieza en el plano cercano");
    }

    #[test]
    fn sumar_y_mezclar_no_se_pasan_al_canal_vecino() {
        assert_eq!(add(0xff80_40ff, 0xffff_0102), 0xffff_41ff);
        assert_eq!(mix(0x1020_3040, 0xffff_ffff, 0), 0x1020_3040);
        assert_eq!(times(0xffff_ffff, 0x1234_5678), 0x1234_5678);
    }
}
