//! Pantalla de bloqueo del Galaxy Mini (`LockScreen` y `SlidingTab` de
//! Android 2.2): hora, fecha y dos tiradores. El izquierdo desbloquea y el
//! derecho quita o pone el sonido.
use super::mini::{art, draw_bar};
use super::*;
use std::time::{Duration, Instant};

/// Parte del ancho que hay que arrastrar (SlidingTab.THRESHOLD).
const THRESHOLD: f32 = 2.0 / 3.0;
const BACK: Duration = Duration::from_millis(250);
const BOTTOM_DP: f32 = 30.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Side { Left, Right }

/// El tirador que lleva el dedo, o el que vuelve a su sitio.
#[derive(Debug, Clone, Default)]
pub(crate) struct Slide { held: Option<(Side, i32, i32)>, back: Option<(Side, i32, Instant)> }

impl Slide {
    /// Qué tirador se ve movido y cuánto (siempre hacia dentro).
    fn moved(&self) -> Option<(Side, i32)> {
        if let Some((side, from, now)) = self.held {
            return Some((side, if side == Side::Left { now - from } else { from - now }.max(0)));
        }
        let (side, dx, at) = self.back?;
        let t = 1.0 - (at.elapsed().as_secs_f32() / BACK.as_secs_f32()).min(1.0);
        (t > 0.0).then_some((side, (dx as f32 * t * t) as i32))
    }

    pub(crate) fn key(&self) -> (i32, bool) {
        self.moved().map_or((0, false), |(s, d)| (if s == Side::Left { d + 1 } else { -d - 1 }, self.held.is_some()))
    }

    pub(crate) fn touch(&mut self, phase: u8, x: i32, y: i32, width: i32, height: i32) -> KeyguardEvent {
        match phase {
            0 => {
                let (tw, th, top) = tab_box(height);
                self.back = None;
                // Un poco de margen: el dedo tapa el tirador.
                let near = (top - dp(12.0)..top + th + dp(12.0)).contains(&y);
                self.held = if near && x < tw + dp(12.0) { Some((Side::Left, x, x)) } else if near && x > width - tw - dp(12.0) { Some((Side::Right, x, x)) } else { None };
            }
            1 => {
                let Some((side, from, now)) = &mut self.held else { return KeyguardEvent::None };
                *now = x;
                let far = if *side == Side::Left { x as f32 > width as f32 * THRESHOLD } else { (x as f32) < width as f32 * (1.0 - THRESHOLD) };
                if far && (x - *from).abs() > width / 3 {
                    let side = *side;
                    self.held = None;
                    if side == Side::Left { return KeyguardEvent::Unlock; }
                    self.back = Some((side, width * 2 / 3, Instant::now()));
                    return KeyguardEvent::Sound;
                }
            }
            _ => {
                if let Some((side, dx)) = self.moved() { self.back = Some((side, dx, Instant::now())); }
                self.held = None;
            }
        }
        KeyguardEvent::None
    }
}

/// Ancho y alto de un tirador, y su borde de arriba.
fn tab_box(height: i32) -> (i32, i32, i32) {
    let (w, h) = size_of("jog_tab_left_normal").unwrap_or((dp(81.0), dp(68.0)));
    (w, h, height - dp(BOTTOM_DP) - h)
}

/// Las imágenes son de 120 ppp.
fn scaled(px: usize) -> i32 { (px as f32 * density() / 0.75).round() as i32 }
fn size_of(name: &str) -> Option<(i32, i32)> { art(name).map(|i| (scaled(i.width), scaled(i.height))) }

fn image(fb: &mut Framebuffer, name: &str, x: i32, y: i32, w: i32, h: i32) {
    let Some(img) = art(name) else { return };
    let (sw, sh) = (fb.width as i32, fb.height as i32);
    draw_image(fb, (0, 0, sw, sh), &img, x, y, w, h, true);
}

fn text(fb: &mut Framebuffer, x: i32, y: i32, t: &str, size: f32, bold: bool, glow: bool) {
    let all = (0, 0, fb.width as i32, fb.height as i32);
    if glow {
        draw_text_shadowed(fb, all, x, y, t, size, bold, 0xffff_ffff, TextShadow { radius: 3.0 * density(), dx: 0.0, dy: 0.0, color: 0xc000_0000 });
    } else {
        draw_text(fb, all, x, y, t, size, bold, 0xffff_ffff);
    }
}

/// El fondo de la pantalla bajo el velo del bloqueo (#70000000).
fn backdrop(width: usize, height: usize) -> Vec<u32> {
    type Kept = Option<(usize, usize, usize, Vec<u32>)>;
    let source = super::mini::wallpaper_art();
    let which = source.as_ref().map_or(0, |i| std::sync::Arc::as_ptr(i) as usize);
    thread_local! { static KEPT: std::cell::RefCell<Kept> = const { std::cell::RefCell::new(None) }; }
    KEPT.with_borrow_mut(|kept| {
        if let Some((w, h, s, px)) = kept { if (*w, *h, *s) == (width, height, which) { return px.clone(); } }
        let mut out = vec![0xff00_0000u32; width * height];
        if let Some(src) = source {
            let img = src.resized((src.width * height / src.height.max(1)).max(width), height);
            let left = (img.width - width) / 2;
            for (row, from) in out.chunks_mut(width).zip(img.pixels.chunks(img.width)) {
                for (o, p) in row.iter_mut().zip(&from[left..]) {
                    let dim = |s: u32| (p >> s & 255) * 143 / 255 << s;
                    *o = 0xff00_0000 | dim(16) | dim(8) | dim(0);
                }
            }
        }
        *kept = Some((width, height, which, out.clone()));
        out
    })
}

pub(crate) fn render(width: usize, height: usize, slide: &Slide, state: &StatusBarState, silent: bool) -> Framebuffer {
    let mut fb = Framebuffer { width, height, pixels: backdrop(width, height), rec: None };
    let (w, h) = (width as i32, height as i32);
    draw_bar(&mut fb, w, &[], state);
    // Operador, arriba a la derecha.
    let mut y = status_bar_h() + dp(10.0);
    let size = sp(22.0);
    let phone = crate::phone::state();
    let carrier = if phone.registered && !phone.operator.is_empty() { phone.operator } else { "Sin servicio".into() };
    text(&mut fb, w - dp(8.0) - measure_text(&carrier, size, false), y, &carrier, size, false, false);
    y += line_height(size) + dp(30.0);
    let (clock, _) = host_clock();
    text(&mut fb, dp(20.0), y, &clock, sp(72.0), false, true);
    y += line_height(sp(72.0));
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    let size = sp(18.0);
    text(&mut fb, dp(24.0), y, &crate::timefmt::format_pattern("EEEE, d 'de' MMMM", now, true), size, true, false);
    y += line_height(size) + dp(4.0);
    let status = if state.battery_unknown { None }
        else if state.charging && state.battery_percent >= 100 { Some(("ic_lock_idle_charging", "Cargada".to_string())) }
        else if state.charging { Some(("ic_lock_idle_charging", format!("Cargando ({}%)", state.battery_percent))) }
        else if state.battery_percent < 20 { Some(("ic_lock_idle_low_battery", "Conecta el cargador".to_string())) }
        else { None };
    if let Some((icon, line)) = status {
        let (iw, ih) = size_of(icon).unwrap_or((0, 0));
        image(&mut fb, icon, dp(24.0), y, iw, ih);
        text(&mut fb, dp(28.0) + iw, y + (ih - line_height(size)) / 2, &line, size, false, false);
    }
    tabs(&mut fb, w, h, slide, silent);
    fb
}

fn tabs(fb: &mut Framebuffer, w: i32, h: i32, slide: &Slide, silent: bool) {
    let (tw, th, top) = tab_box(h);
    let moved = slide.moved();
    let held = slide.held.is_some();
    for side in [Side::Left, Side::Right] {
        // Mientras se arrastra uno, el otro se esconde.
        let dx = match moved { Some((s, dx)) if s == side => dx, Some(_) => continue, None => 0 };
        let left = side == Side::Left;
        let name = if left { "left" } else { "right" };
        let look = if moved.is_some() && held { "pressed" } else { "normal" };
        let x = if left { dx } else { w - tw - dx };
        if dx > 0 {
            let bar = if left { (dx - w, top, w, th) } else { (w - dx, top, w, th) };
            image(fb, &format!("jog_tab_bar_{name}_end_{look}.9"), bar.0, bar.1, bar.2, bar.3);
            let label = if left { "Desbloquear" } else if silent { "Activar sonido" } else { "Silenciar" };
            let size = sp(18.0);
            let tx = if left { dx - dp(12.0) - measure_text(label, size, true) } else { w - dx + dp(12.0) };
            text(fb, tx, top + (th - line_height(size)) / 2, label, size, true, true);
        }
        if held {
            let target = if left { "jog_tab_target_green" } else if silent { "jog_tab_target_yellow" } else { "jog_tab_target_gray" };
            if let Some((gw, gh)) = size_of(target) {
                let gx = (THRESHOLD * w as f32) as i32 - gw + tw / 2;
                image(fb, target, if left { gx } else { w - gx - gw }, top + (th - gh) / 2, gw, gh);
            }
        }
        image(fb, &format!("jog_tab_{name}_{look}"), x, top, tw, th);
        let icon = if left { "ic_jog_dial_unlock" } else if silent { "ic_jog_dial_sound_off" } else { "ic_jog_dial_sound_on" };
        if let Some((iw, ih)) = size_of(icon) { image(fb, icon, x + (tw - iw) / 2, top + (th - ih) / 2, iw, ih); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_desbloquea_el_tirador_izquierdo_y_llegando_lejos() {
        let (w, h) = (480, 640);
        let y = { let (_, th, top) = tab_box(h); top + th / 2 };
        let drag = |x0: i32, x1: i32, y: i32| {
            let mut s = Slide::default();
            s.touch(0, x0, y, w, h);
            let e = s.touch(1, x1, y, w, h);
            s.touch(2, x1, y, w, h);
            e
        };
        assert!(drag(20, 400, y) == KeyguardEvent::Unlock);
        assert!(drag(20, 200, y) == KeyguardEvent::None, "a medio camino vuelve");
        assert!(drag(20, 400, 100) == KeyguardEvent::None, "fuera de los tiradores");
        assert!(drag(460, 60, y) == KeyguardEvent::Sound);
    }
}
