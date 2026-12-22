//! Pantalla de bloqueo de Android 2.2 (Froyo), componente de sistema
//! de la VM como la barra de estado: `LockScreen` con el
//! `SlidingTab` (pestaña izquierda desbloquea, derecha silencia),
//! dibujada con las imágenes originales de framework-res hdpi
//! (assets/lockscreen, ver NOTICE) y la disposición de
//! keyguard_screen_tab_unlock.xml.

use super::*;
use std::time::{Duration, Instant};

/// Fracción del ancho que hay que arrastrar (SlidingTab.THRESHOLD).
const THRESHOLD: f32 = 2.0 / 3.0;
/// Margen vertical de seguimiento del dedo (SlidingTab.TRACKING_MARGIN, px).
const TRACKING_MARGIN: i32 = 50;
/// Lo que dura el aviso de sonido en la línea «screenLocked».
const MESSAGE_FOR: Duration = Duration::from_millis(3500);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyguardSide {
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq)]
pub enum KeyguardEvent {
    /// Nada que hacer fuera de la pantalla de bloqueo.
    None,
    /// Pestaña izquierda llevada al objetivo: desbloquear.
    Unlock,
    /// Pestaña derecha: modo silencio activado (true) o no.
    Silent(bool),
}

/// Estado de la pantalla de bloqueo mientras se muestra.
#[derive(Debug, Clone)]
pub struct Keyguard {
    /// Pestaña agarrada y x actual del dedo.
    pub grab: Option<(KeyguardSide, i32)>,
    /// Modo silencio (AudioManager.RINGER_MODE_VIBRATE en Froyo).
    pub silent: bool,
    /// Aviso en la línea «screenLocked» (texto, color, desde).
    pub message: Option<(String, u32, Instant)>,
}

impl Keyguard {
    pub fn new(silent: bool) -> Keyguard {
        Keyguard { grab: None, silent, message: None }
    }

    fn message_visible(&self) -> Option<(&str, u32)> {
        self.message
            .as_ref()
            .filter(|(_, _, at)| at.elapsed() < MESSAGE_FOR)
            .map(|(t, c, _)| (t.as_str(), *c))
    }

    /// Clave de lo visible: si no cambia, el frame anterior vale.
    pub fn frame_key(&self, state: &StatusBarState, width: usize, height: usize) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let minute = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() / 60)
            .unwrap_or(0);
        (minute, width, height, density().to_bits()).hash(&mut h);
        (state.battery_percent, state.charging, state.battery_unknown, state.signal_level, state.wifi_level)
            .hash(&mut h);
        self.grab.hash(&mut h);
        self.silent.hash(&mut h);
        self.message_visible().map(|(t, _)| t.to_string()).hash(&mut h);
        h.finish()
    }

    /// Toque sobre la pantalla de bloqueo (fase 0 bajar, 1 mover,
    /// 2 soltar), como SlidingTab.onInterceptTouchEvent/onTouchEvent.
    pub fn touch(&mut self, phase: u8, x: i32, y: i32, width: i32, height: i32) -> KeyguardEvent {
        let g = Geometry::new(width, height);
        match phase {
            0 => {
                self.grab = None;
                let in_row = y >= g.tab_y && y < g.tab_y + g.tab_h;
                if in_row && x < g.tab_w {
                    self.grab = Some((KeyguardSide::Left, x));
                } else if in_row && x >= width - g.tab_w {
                    self.grab = Some((KeyguardSide::Right, x));
                }
                KeyguardEvent::None
            }
            1 | 2 => {
                let Some((side, _)) = self.grab else { return KeyguardEvent::None };
                // Fuera de la franja (con margen) se suelta, como el original.
                let tracking = y > g.tab_y - TRACKING_MARGIN && y < g.tab_y + g.tab_h + TRACKING_MARGIN;
                self.grab = Some((side, x));
                let reached = match side {
                    KeyguardSide::Left => x as f32 > THRESHOLD * width as f32,
                    KeyguardSide::Right => (x as f32) < (1.0 - THRESHOLD) * width as f32,
                };
                if reached {
                    self.grab = None;
                    return match side {
                        KeyguardSide::Left => KeyguardEvent::Unlock,
                        KeyguardSide::Right => {
                            self.silent = !self.silent;
                            // LockScreen.onTrigger: aviso en la línea de
                            // estado con el color de keyguard_text_color_*.
                            let (text, color) = if self.silent {
                                ("El sonido está desactivado.", 0xffff_ffff)
                            } else {
                                ("El sonido está activado.", 0xffe6_9310)
                            };
                            self.message = Some((text.to_string(), color, Instant::now()));
                            KeyguardEvent::Silent(self.silent)
                        }
                    };
                }
                if phase == 2 || !tracking {
                    self.grab = None;
                }
                KeyguardEvent::None
            }
            _ => KeyguardEvent::None,
        }
    }
}

/// Medidas en px de la fila de pestañas (hdpi escalado a la densidad).
struct Geometry {
    scale: f32,
    tab_w: i32,
    tab_h: i32,
    tab_y: i32,
}

impl Geometry {
    fn new(_width: i32, height: i32) -> Geometry {
        let scale = density() / 1.5;
        let tab_w = (162.0 * scale).round() as i32;
        let tab_h = (138.0 * scale).round() as i32;
        // alignParentBottom + marginBottom 80dip.
        let tab_y = height - dp(80.0) - tab_h;
        Geometry { scale, tab_w, tab_h, tab_y }
    }
}

macro_rules! asset {
    ($name:literal) => {
        ($name, include_bytes!(concat!("../../assets/lockscreen/", $name, ".png")).as_slice())
    };
}

const ASSETS: &[(&str, &[u8])] = &[
    asset!("jog_tab_left_normal"),
    asset!("jog_tab_left_pressed"),
    asset!("jog_tab_right_normal"),
    asset!("jog_tab_right_pressed"),
    asset!("jog_tab_bar_left_end_normal.9"),
    asset!("jog_tab_bar_left_end_pressed.9"),
    asset!("jog_tab_bar_right_end_normal.9"),
    asset!("jog_tab_bar_right_end_pressed.9"),
    asset!("jog_tab_target_green"),
    asset!("jog_tab_target_gray"),
    asset!("jog_tab_target_yellow"),
    asset!("ic_jog_dial_unlock"),
    asset!("ic_jog_dial_sound_on"),
    asset!("ic_jog_dial_sound_off"),
    asset!("ic_lock_idle_charging"),
    asset!("ic_lock_idle_low_battery"),
];

/// Imagen original escalada de hdpi a la densidad actual (caché por hilo).
fn image(name: &str) -> Option<GuiImage> {
    thread_local! {
        static CACHE: std::cell::RefCell<std::collections::HashMap<(String, u32), GuiImage>> =
            std::cell::RefCell::new(std::collections::HashMap::new());
    }
    let key = (name.to_string(), density().to_bits());
    if let Some(img) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return Some(img);
    }
    let bytes = ASSETS.iter().find(|(n, _)| *n == name)?.1;
    let png = crate::png::decode_png(bytes).ok()?;
    let src = GuiImage { width: png.width, height: png.height, pixels: png.pixels, nine_patch: false, shape: None };
    let scale = density() / 1.5;
    let img = if name.ends_with(".9") {
        scaled_bar(&src, scale)
    } else {
        src.resized(
            ((src.width as f32 * scale).round() as usize).max(1),
            ((src.height as f32 * scale).round() as usize).max(1),
        )
    };
    CACHE.with(|c| c.borrow_mut().insert(key, img.clone()));
    Some(img)
}

/// Barra nine-patch de la pestaña: sin el borde de 1 px y escalada;
/// las marcas superiores dicen qué columnas se estiran. Devuelve la
/// imagen con un tramo estirable que `draw_bar` repite al ancho.
fn scaled_bar(src: &GuiImage, scale: f32) -> GuiImage {
    let (w, h) = (src.width.saturating_sub(2), src.height.saturating_sub(2));
    let mut inner = GuiImage::new(w.max(1), h.max(1), 0);
    for y in 0..h {
        for x in 0..w {
            inner.pixels[y * w + x] = src.pixel(x + 1, y + 1);
        }
    }
    inner.resized(
        ((w as f32 * scale).round() as usize).max(1),
        ((h as f32 * scale).round() as usize).max(1),
    )
}

/// Columnas estirables de la barra original (marcas del borde superior).
fn stretch_span(name: &str) -> (f32, f32) {
    let Some(bytes) = ASSETS.iter().find(|(n, _)| *n == name).map(|a| a.1) else { return (0.0, 1.0) };
    let Ok(png) = crate::png::decode_png(bytes) else { return (0.0, 1.0) };
    let marks: Vec<usize> = (1..png.width - 1).filter(|&x| png.pixels[x] >> 24 != 0).collect();
    let inner = (png.width - 2) as f32;
    match (marks.first(), marks.last()) {
        (Some(&a), Some(&b)) => ((a - 1) as f32 / inner, b as f32 / inner),
        _ => (0.0, 1.0),
    }
}

/// Barra de ancho arbitrario: partes fijas a tamaño, tramo central estirado.
fn draw_bar(fb: &mut Framebuffer, name: &str, x: i32, y: i32, w: i32, h: i32) {
    let Some(img) = image(name) else { return };
    let (a, b) = stretch_span(name);
    let iw = img.width as i32;
    let left = (a * iw as f32) as i32;
    let right = iw - (b * iw as f32) as i32;
    let mid_src = (iw - left - right).max(1);
    let mid_dst = (w - left - right).max(0);
    let clip = (0, 0, fb.width as i32, fb.height as i32);
    let part = |from: i32, len: i32| -> GuiImage {
        let mut out = GuiImage::new(len.max(1) as usize, img.height, 0);
        for yy in 0..img.height {
            for xx in 0..len.max(1) as usize {
                out.pixels[yy * out.width + xx] = img.pixel(from as usize + xx, yy);
            }
        }
        out
    };
    part(0, left).blit(fb, clip, x, y, left, h);
    part(left, mid_src).blit(fb, clip, x + left, y, mid_dst, h);
    part(iw - right, right).blit(fb, clip, x + left + mid_dst, y, right, h);
}

fn blit_at(fb: &mut Framebuffer, name: &str, x: i32, y: i32) -> (i32, i32) {
    let Some(img) = image(name) else { return (0, 0) };
    let clip = (0, 0, fb.width as i32, fb.height as i32);
    img.blit(fb, clip, x, y, img.width as i32, img.height as i32);
    (img.width as i32, img.height as i32)
}

fn image_size(name: &str) -> (i32, i32) {
    image(name).map(|i| (i.width as i32, i.height as i32)).unwrap_or((0, 0))
}

const DAYS_ES: [&str; 7] = ["jueves", "viernes", "sábado", "domingo", "lunes", "martes", "miércoles"];
const MONTHS_ES: [&str; 12] = [
    "enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre",
    "noviembre", "diciembre",
];

/// Hora («%-k:%M») y fecha («EEEE d 'de' MMMM») del reloj del sistema
/// (UTC, igual que la barra de estado).
fn clock_and_date() -> (String, String) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let clock = format!("{}:{:02}", (secs / 3600) % 24, (secs / 60) % 60);
    let days = (secs / 86_400) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let date = format!("{} {d} de {}", DAYS_ES[days.rem_euclid(7) as usize], MONTHS_ES[(m - 1) as usize]);
    (clock, date)
}

/// Pinta la pantalla de bloqueo completa: fondo de pantalla con el
/// velo #70000000, barra de estado, textos y las dos pestañas.
pub fn render_keyguard(width: usize, height: usize, kg: &Keyguard, state: &StatusBarState) -> Framebuffer {
    let mut pixels = Vec::with_capacity(width * height);
    if !wallpaper_frame(width, height, &mut pixels) {
        pixels.resize(width * height, 0xff00_0000);
    }
    let mut fb = Framebuffer { width, height, pixels };
    let (w, h) = (width as i32, height as i32);
    fb.fill_rect(0, 0, w, h, 0x7000_0000);
    let clip = (0, 0, w, h);
    let white = 0xffff_ffff;
    let shadow = TextShadow { radius: 3.0 * density(), dx: 0.0, dy: 0.0, color: 0xc000_0000 };
    let top = status_bar_h();

    // Operador (arriba a la derecha). Sin radio en el port: «(Sin cobertura)».
    let carrier = "(Sin cobertura)";
    let carrier_y = top + dp(10.0);
    let cw = measure_text(carrier, sp(22.0), false);
    draw_text(&mut fb, clip, w - dp(8.0) - cw, carrier_y, carrier, sp(22.0), false, white);

    // Reloj grande y fecha.
    let (clock, date) = clock_and_date();
    let clock_y = carrier_y + line_height(sp(22.0)) + dp(52.0);
    draw_text_shadowed(&mut fb, clip, dp(20.0), clock_y, &clock, sp(72.0), false, white, shadow);
    let date_y = clock_y + line_height(sp(72.0)) + dp(10.0) + dp(8.0);
    draw_text(&mut fb, clip, dp(24.0), date_y, &date, sp(18.0), false, white);

    // Estado de batería (LockScreen.refreshBatteryStringAndIcon).
    let mut line_y = date_y + line_height(sp(18.0)) + dp(4.0);
    let battery = if state.battery_unknown {
        None
    } else if state.charging {
        Some((
            "ic_lock_idle_charging",
            if state.battery_percent >= 100 {
                "Cargado".to_string()
            } else {
                format!("Cargando ({}%)", state.battery_percent)
            },
        ))
    } else if state.battery_percent < 15 {
        Some(("ic_lock_idle_low_battery", "Conecta el cargador".to_string()))
    } else {
        None
    };
    if let Some((icon, text)) = battery {
        let (iw, ih) = image_size(icon);
        let lh = line_height(sp(18.0)).max(ih);
        blit_at(&mut fb, icon, dp(24.0), line_y + (lh - ih) / 2);
        let th = line_height(sp(18.0));
        draw_text(&mut fb, clip, dp(24.0) + iw + dp(4.0), line_y + (lh - th) / 2, &text, sp(18.0), false, white);
        line_y += lh + dp(4.0);
    }
    // Línea «screenLocked»: aquí aparece el aviso del modo silencio.
    if let Some((text, color)) = kg.message_visible() {
        draw_text(&mut fb, clip, dp(24.0), line_y + dp(12.0), text, sp(18.0), false, color);
    }

    // SlidingTab.
    let g = Geometry::new(w, h);
    let hint_size = sp(28.0);
    let hint_color = 0xff80_8080; // textColorTertiary (tertiary_text_dark)
    let grabbed = kg.grab.map(|(s, _)| s);
    // Izquierda: desbloquear.
    if grabbed != Some(KeyguardSide::Right) {
        let pressed = grabbed == Some(KeyguardSide::Left);
        let tab_x = match kg.grab {
            Some((KeyguardSide::Left, fx)) => (fx - g.tab_w / 2).clamp(0, w - g.tab_w),
            _ => 0,
        };
        if pressed {
            let (tw, th) = image_size("jog_tab_target_green");
            let tx = (THRESHOLD * w as f32) as i32 - tw + g.tab_w / 2;
            blit_at(&mut fb, "jog_tab_target_green", tx, g.tab_y + (g.tab_h - th) / 2);
        }
        let tab = if pressed { "jog_tab_left_pressed" } else { "jog_tab_left_normal" };
        blit_at(&mut fb, tab, tab_x, g.tab_y);
        let (iw, ih) = image_size("ic_jog_dial_unlock");
        blit_at(&mut fb, "ic_jog_dial_unlock", tab_x + (g.tab_w - iw) / 2, g.tab_y + (g.tab_h - ih) / 2);
        // Barra con el texto de ayuda, a la izquierda de la pestaña.
        if tab_x > 0 {
            let bar = if pressed { "jog_tab_bar_left_end_pressed.9" } else { "jog_tab_bar_left_end_normal.9" };
            draw_bar(&mut fb, bar, tab_x - w, g.tab_y, w, g.tab_h);
            let label = "Desbloquear";
            let lw = measure_text(label, hint_size, false);
            let ly = g.tab_y + (g.tab_h - line_height(hint_size)) / 2;
            draw_text(&mut fb, (0, g.tab_y, tab_x, g.tab_h), tab_x - lw - (24.0 * g.scale) as i32, ly, label, hint_size, false, hint_color);
        }
    }
    // Derecha: sonido.
    if grabbed != Some(KeyguardSide::Left) {
        let pressed = grabbed == Some(KeyguardSide::Right);
        let rest = w - g.tab_w;
        let tab_x = match kg.grab {
            Some((KeyguardSide::Right, fx)) => (fx - g.tab_w / 2).clamp(0, rest),
            _ => rest,
        };
        if pressed {
            let target = if kg.silent { "jog_tab_target_yellow" } else { "jog_tab_target_gray" };
            let (_, th) = image_size(target);
            let tx = ((1.0 - THRESHOLD) * w as f32) as i32 - g.tab_w / 2;
            blit_at(&mut fb, target, tx, g.tab_y + (g.tab_h - th) / 2);
        }
        let tab = if pressed { "jog_tab_right_pressed" } else { "jog_tab_right_normal" };
        blit_at(&mut fb, tab, tab_x, g.tab_y);
        let icon = if kg.silent { "ic_jog_dial_sound_off" } else { "ic_jog_dial_sound_on" };
        let (iw, ih) = image_size(icon);
        blit_at(&mut fb, icon, tab_x + (g.tab_w - iw) / 2, g.tab_y + (g.tab_h - ih) / 2);
        if tab_x < rest {
            let bar = if pressed { "jog_tab_bar_right_end_pressed.9" } else { "jog_tab_bar_right_end_normal.9" };
            let bx = tab_x + g.tab_w;
            draw_bar(&mut fb, bar, bx, g.tab_y, w, g.tab_h);
            let label = if kg.silent { "Activar sonido" } else { "Desactivar sonido" };
            let ly = g.tab_y + (g.tab_h - line_height(hint_size)) / 2;
            draw_text(&mut fb, (bx, g.tab_y, w - bx, g.tab_h), bx + (24.0 * g.scale) as i32, ly, label, hint_size, false, hint_color);
        }
    }
    // Barra de estado de Froyo encima, como en el original.
    draw_status_bar(&mut fb, w, &[], state);
    fb
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dump(fb: &Framebuffer, name: &str) {
        if let Ok(dir) = std::env::var("A2_KEYGUARD_DUMP") {
            let mut out = format!("P6\n{} {}\n255\n", fb.width, fb.height).into_bytes();
            for p in &fb.pixels {
                out.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8]);
            }
            std::fs::write(format!("{dir}/{name}.ppm"), out).unwrap();
        }
    }

    #[test]
    fn sliding_tab_unlocks_only_past_two_thirds() {
        set_density(2.0);
        let (w, h) = (720, 1560);
        let g = Geometry::new(w, h);
        let y = g.tab_y + g.tab_h / 2;
        let mut kg = Keyguard::new(false);
        // Tap / short drag: nothing.
        assert_eq!(kg.touch(0, 60, y, w, h), KeyguardEvent::None);
        assert_eq!(kg.touch(1, 300, y, w, h), KeyguardEvent::None);
        let state = StatusBarState { battery_percent: 64, charging: true, ..StatusBarState::default() };
        dump(&render_keyguard(w as usize, h as usize, &kg, &state), "drag-left");
        assert_eq!(kg.touch(2, 300, y, w, h), KeyguardEvent::None);
        assert!(kg.grab.is_none());
        // Outside the tab row: no grab.
        kg.touch(0, 60, 400, w, h);
        assert!(kg.grab.is_none());
        // Right tab past one third: silent on.
        kg.touch(0, 660, y, w, h);
        kg.touch(1, 420, y, w, h);
        dump(&render_keyguard(w as usize, h as usize, &kg, &state), "drag-right");
        assert_eq!(kg.touch(1, 200, y, w, h), KeyguardEvent::Silent(true));
        // Left tab past two thirds: unlock.
        kg.touch(0, 60, y, w, h);
        assert_eq!(kg.touch(1, 500, y, w, h), KeyguardEvent::Unlock);
    }
}
