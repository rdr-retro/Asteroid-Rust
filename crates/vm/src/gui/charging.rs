//! Aviso de «cargador conectado»: lo que haya en pantalla se desenfoca y sale
//! la batería del sistema en grande, llenándose hasta su nivel. Dibujo propio.

use super::keyguard::{ModernText, BOLT};
use super::systemui17::draw_vector;
use super::*;
use std::sync::Arc;
use std::time::Instant;

/// Segundos de entrada, hasta empezar a irse y de salida.
const IN: f32 = 0.35;
const HOLD: f32 = 3.0;
const OUT: f32 = 0.4;
/// Desviación típica del desenfoque (dp).
const SIGMA_DP: f32 = 13.0;
/// El desenfoque se calcula a un cuarto del tamaño: a esa sigma no se nota.
const SHRINK: usize = 4;
const GREEN: u32 = 0x001e_cb4f;

pub struct ChargeAnim {
    since: Instant,
    /// Segundo en que empieza a irse.
    leave: f32,
    pub level: u8,
    /// Lo que hay debajo, sin desenfocar.
    pub base: Option<Arc<Framebuffer>>,
    /// Ese mismo fotograma, ya desenfocado y oscurecido del todo.
    blurred: Option<(Arc<Framebuffer>, Vec<u32>)>,
}

fn ease(t: f32) -> f32 { 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3) }

impl ChargeAnim {
    pub fn new(level: u8) -> ChargeAnim {
        ChargeAnim { since: Instant::now(), leave: HOLD, level: level.min(100), base: None, blurred: None }
    }

    /// Desconectado antes de acabar: se va ya.
    pub fn dismiss(&mut self) { self.leave = self.leave.min(self.since.elapsed().as_secs_f32()); }

    /// El fotograma de ahora encima de `base`; `None` cuando ha terminado.
    pub fn frame(&mut self) -> Option<Framebuffer> {
        let base = self.base.clone()?;
        self.frame_at(&base, self.since.elapsed().as_secs_f32())
    }

    fn frame_at(&mut self, base: &Arc<Framebuffer>, t: f32) -> Option<Framebuffer> {
        if t >= self.leave + OUT { return None; }
        let shown = ease(t / IN).min(1.0 - ease((t - self.leave) / OUT));
        let sigma = SIGMA_DP * density();
        // Casi sin desenfoque se mezcla con el original: reducirlo ya ablanda.
        let mix = ((shown * 6.0).min(1.0) * 256.0) as u32;
        let light = 256 - (shown * 92.0) as u32;
        let backdrop = |sigma: f32| -> Vec<u32> {
            base.pixels.iter().zip(gaussian_blur(base, sigma)).map(|(&a, b)| {
                let ch = |s: u32| (((a >> s & 255) * (256 - mix) + (b >> s & 255) * mix) * light >> 16) << s;
                0xff00_0000 | ch(16) | ch(8) | ch(0)
            }).collect()
        };
        let pixels = if shown < 1.0 {
            backdrop((sigma * shown).max(1.0))
        } else {
            // Mientras no cambie lo de debajo, el fondo ya está hecho.
            match &self.blurred {
                Some((of, done)) if Arc::ptr_eq(of, base) => done.clone(),
                _ => {
                    let done = backdrop(sigma);
                    self.blurred = Some((base.clone(), done.clone()));
                    done
                }
            }
        };
        let mut fb = Framebuffer { width: base.width, height: base.height, pixels };
        draw_big_battery(&mut fb, self.level, t, shown);
        Some(fb)
    }
}

/// Desenfoque gaussiano separable de la imagen entera (sigma en píxeles).
fn gaussian_blur(fb: &Framebuffer, sigma: f32) -> Vec<u32> {
    let (w, h) = (fb.width, fb.height);
    if w == 0 || h == 0 { return Vec::new(); }
    let (sw, sh) = (w.div_ceil(SHRINK), h.div_ceil(SHRINK));
    let mut small = vec![[0f32; 3]; sw * sh];
    for sy in 0..sh {
        let ys = sy * SHRINK..((sy + 1) * SHRINK).min(h);
        for sx in 0..sw {
            let xs = sx * SHRINK..((sx + 1) * SHRINK).min(w);
            let (mut sum, n) = ([0u32; 3], (ys.len() * xs.len()) as f32);
            for y in ys.clone() {
                for p in &fb.pixels[y * w + xs.start..y * w + xs.end] {
                    sum[0] += p >> 16 & 255;
                    sum[1] += p >> 8 & 255;
                    sum[2] += p & 255;
                }
            }
            small[sy * sw + sx] = sum.map(|c| c as f32 / n);
        }
    }
    let s = (sigma / SHRINK as f32).max(0.1);
    let reach = (s * 3.0).ceil() as i32;
    let mut kernel: Vec<f32> = (-reach..=reach).map(|i| (-(i * i) as f32 / (2.0 * s * s)).exp()).collect();
    let total: f32 = kernel.iter().sum();
    kernel.iter_mut().for_each(|k| *k /= total);
    // Una pasada por filas que deja el resultado traspuesto: dos dan la imagen.
    let pass = |src: &[[f32; 3]], w: usize, h: usize| {
        let mut out = vec![[0f32; 3]; w * h];
        for y in 0..h {
            let row = &src[y * w..(y + 1) * w];
            for x in 0..w {
                let mut c = [0f32; 3];
                for (k, i) in kernel.iter().zip(x as i32 - reach..) {
                    let p = row[i.clamp(0, w as i32 - 1) as usize];
                    for j in 0..3 { c[j] += p[j] * k; }
                }
                out[x * h + y] = c;
            }
        }
        out
    };
    let small = pass(&pass(&small, sw, sh), sh, sw);
    // De vuelta a su tamaño, bilineal.
    let spot = |v: usize, max: usize| {
        let f = ((v as f32 + 0.5) / SHRINK as f32 - 0.5).clamp(0.0, (max - 1) as f32);
        (f as usize, (f as usize + 1).min(max - 1), f.fract())
    };
    let columns: Vec<_> = (0..w).map(|x| spot(x, sw)).collect();
    let mut out = Vec::with_capacity(w * h);
    let mut line = vec![[0f32; 3]; sw];
    for y in 0..h {
        let (a, b, f) = spot(y, sh);
        for (x, l) in line.iter_mut().enumerate() {
            let (p, q) = (small[a * sw + x], small[b * sw + x]);
            *l = std::array::from_fn(|j| p[j] + (q[j] - p[j]) * f);
        }
        out.extend(columns.iter().map(|&(a, b, f)| {
            let c: [u32; 3] = std::array::from_fn(|j| (line[a][j] + (line[b][j] - line[a][j]) * f + 0.5) as u32);
            0xff00_0000 | c[0] << 16 | c[1] << 8 | c[2]
        }));
    }
    out
}

/// El icono de batería (24x13 y su rayo) en el centro, a cualquier tamaño.
fn draw_big_battery(fb: &mut Framebuffer, level: u8, t: f32, shown: f32) {
    let _text = ModernText::on();
    let (w, h) = (fb.width as f32, fb.height as f32);
    let whole = (w.min(h) * 0.62).min(280.0 * density()) * (0.8 + 0.2 * shown);
    // Una unidad del icono: 24 de cuerpo y 7 de rayo.
    let u = whole / 31.0;
    let (bw, bh, r) = (24.0 * u, 13.0 * u, 4.0 * u);
    let (x0, y0) = ((w - whole) / 2.0, (h - bh) / 2.0);
    let filled = level as f32 / 100.0 * ease((t - 0.2) / 1.3);
    let pulse = 0.5 + 0.5 * (t * 3.6).sin();
    let glow = 5.0 * u;
    let shine = x0 + bw * ((t * 0.75).fract() * 1.6 - 0.3);
    let argb = |rgb: u32, a: f32| ((a * shown).clamp(0.0, 1.0) * 255.0).round() as u32 * 0x0100_0000 | rgb;
    for y in (y0 - glow * 2.0) as i32..(y0 + bh + glow * 2.0) as i32 {
        let py = y as f32 + 0.5;
        // Borde del nivel, con una ola mientras no esté llena.
        let wave = if level < 100 { (py / u * 0.75 + t * 5.0).sin() * 0.35 * u } else { 0.0 };
        let edge = x0 + bw * filled + wave * (filled * 8.0).min(1.0);
        for x in (x0 - glow * 2.0) as i32..(x0 + bw + glow * 2.0) as i32 {
            let px = x as f32 + 0.5;
            // Distancia al rectángulo redondeado (negativa dentro).
            let (dx, dy) = ((px - x0 - bw / 2.0).abs() - bw / 2.0 + r, (py - y0 - bh / 2.0).abs() - bh / 2.0 + r);
            let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r;
            let inside = (0.5 - d).clamp(0.0, 1.0);
            if inside < 1.0 {
                let a = (-(d * d) / (glow * glow * 0.8)).exp() * (0.22 + 0.16 * pulse) * (1.0 - inside);
                fb.blend_pixel(x, y, argb(GREEN, a));
            }
            if inside > 0.0 {
                let on = (edge - px + 0.5).clamp(0.0, 1.0);
                fb.blend_pixel(x, y, argb(0x00ff_ffff, 0.35 * inside * (1.0 - on)));
                fb.blend_pixel(x, y, argb(GREEN, inside * on));
                let s = (px - shine + (py - y0) * 0.35) / (2.6 * u);
                fb.blend_pixel(x, y, argb(0x00ff_ffff, inside * on * 0.4 * (-s * s).exp()));
            }
        }
    }
    let text = ((level as f32 * ease((t - 0.2) / 1.3)).round() as u32).to_string();
    let size = 8.6 * u;
    let (tw, lh) = (measure_text(&text, size, true), line_height(size));
    let at = ((x0 + bw / 2.0) as i32 - tw / 2, (y0 + bh / 2.0) as i32 - lh / 2);
    let shadow = TextShadow { radius: 0.9 * u, dx: 0.0, dy: 0.0, color: argb(0, 0.45) };
    draw_text_shadowed(fb, (0, 0, w as i32, h as i32), at.0, at.1, &text, size, true, argb(0x00ff_ffff, 1.0), shadow);
    // El rayo late despacio.
    let k = 1.0 + 0.08 * pulse;
    let (rw, rh) = (8.0 * u * k, 11.0 * u * k);
    let (cx, cy) = (x0 + bw + 3.0 * u, h / 2.0);
    draw_vector(fb, &[(BOLT, argb(0x00ff_ffff, 1.0))], 15.0, 20.0, (cx - rw / 2.0, cy - rh / 2.0, rw, rh), false);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tablero blanco y negro: lo más duro que puede haber debajo.
    fn board(w: usize, h: usize) -> Arc<Framebuffer> {
        let pixels = (0..w * h).map(|i| if (i % w / 40 + i / w / 40) % 2 == 0 { 0xffff_ffff } else { 0xff00_0000 }).collect();
        Arc::new(Framebuffer { width: w, height: h, pixels })
    }

    #[test]
    fn blur_keeps_flat_colour_and_size() {
        let flat = Framebuffer { width: 101, height: 67, pixels: vec![0xff12_80f0; 101 * 67] };
        assert_eq!(gaussian_blur(&flat, 20.0), flat.pixels);
        let soft = gaussian_blur(&board(200, 200), 26.0);
        let mut inner = (60..140).flat_map(|y| &soft[y * 200 + 60..y * 200 + 140]);
        assert!(inner.all(|p| (90..166).contains(&(p & 255))), "el tablero queda gris");
    }

    #[test]
    fn animation_fills_and_ends() {
        let _turn = crate::profile_turn();
        set_density(2.0);
        let (w, h) = (720, 1280);
        let base = board(w, h);
        let mut anim = ChargeAnim::new(80);
        let first = anim.frame_at(&base, 0.0).unwrap();
        assert!(first.pixels.iter().zip(&base.pixels).filter(|(a, b)| (**a & 255).abs_diff(**b & 255) > 8).count() < 200, "empieza sin salto");
        let green = |fb: &Framebuffer| fb.pixels.iter().filter(|p| (**p >> 8 & 255) > (**p >> 16 & 255) + 120).count();
        let early = green(&anim.frame_at(&base, 0.4).unwrap());
        let full = anim.frame_at(&base, 2.0).unwrap();
        assert!(green(&full) > early * 2, "se va llenando: {early} -> {}", green(&full));
        // Fuera de la batería, el fondo ya no tiene bordes duros.
        assert!(full.pixels[..w * 100].chunks(w).all(|row| row.windows(2).all(|p| (p[0] & 255).abs_diff(p[1] & 255) < 8)));
        assert!(anim.frame_at(&base, HOLD + OUT).is_none());
        anim.dismiss();
        assert!(anim.frame_at(&base, OUT + 0.1).is_none(), "al desconectar se va");
        // Pantallas pequeñas y apaisadas: sin salirse.
        for (w, h) in [(120, 90), (1560, 720), (1, 1)] { ChargeAnim::new(100).frame_at(&board(w, h), 1.0).unwrap(); }
    }
}
