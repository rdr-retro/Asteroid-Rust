//! SystemUI del Galaxy Mini (GT-S5570, Android 2.2.1, TouchWiz 3): barra de
//! estado y panel rápido con las medidas de sus propios layouts
//! (`status_bar.xml`, `status_bar_expanded.xml`) y sus imágenes, que se leen
//! de una carpeta local y no van en el programa.
use super::*;
use std::sync::OnceLock;

static ART: OnceLock<std::path::PathBuf> = OnceLock::new();

/// Activa la SystemUI del Mini con las imágenes de `dir`.
pub fn set_mini(dir: std::path::PathBuf) { let _ = ART.set(dir); }
pub fn mini() -> bool { ART.get().is_some() }

pub const BAR_DP: f32 = 25.0;
const HEADER_DP: f32 = 98.0;
const CARRIER_DP: f32 = 45.0;
const TITLE_DP: f32 = 25.0;
const ROW_DP: f32 = 75.0;
const CLOSE_DP: f32 = 35.0;
const CLEAR_W: f32 = 82.0;

/// Botones del panel: icono, texto y ajuste rápido del sistema al que mandan.
const TOGGLES: [(&str, &str, usize); 5] = [
    ("wifi", "Wi-Fi", 0),
    ("bluetooth", "Bluetooth", 1),
    ("gps", "GPS", 7),
    ("silent", "Silencio", 3),
    ("rotation", "Rotación", 4),
];

/// Imagen original, con sus marcas de nine-patch si las tiene.
pub(crate) fn art(name: &str) -> Option<std::sync::Arc<GuiImage>> {
    type Kept = std::collections::HashMap<String, Option<std::sync::Arc<GuiImage>>>;
    thread_local! { static KEPT: std::cell::RefCell<Kept> = Default::default(); }
    KEPT.with_borrow_mut(|kept| kept.entry(name.to_string()).or_insert_with(|| {
        let bytes = std::fs::read(ART.get()?.join(format!("{name}.png"))).ok()?;
        let png = crate::png::decode_png(&bytes).ok()?;
        let (width, height, pixels, nine_patch) = match &png.nine_patch {
            Some(np) => { let (w, h, p) = crate::png::with_nine_patch_border(&png, np); (w, h, p, true) }
            None => (png.width, png.height, png.pixels, false),
        };
        let img = GuiImage { width, height, pixels, nine_patch, shape: None };
        Some(std::sync::Arc::new(if nine_patch { img.scaled_nine(density() / 0.75) } else { img }))
    }).clone())
}

pub(crate) fn wallpaper_art() -> Option<std::sync::Arc<GuiImage>> { art("default_wallpaper") }

fn put(fb: &mut Framebuffer, name: &str, (x, y, w, h): (i32, i32, i32, i32), stretch: bool) -> bool {
    let Some(img) = art(name) else { return false };
    draw_image(fb, (x, y, w, h), &img, x, y, w, h, stretch);
    true
}

/// Texto centrado en vertical dentro de una franja.
fn label(fb: &mut Framebuffer, area: (i32, i32, i32, i32), text: &str, px: f32, bold: bool, centred: bool) {
    ink_label(fb, area, text, px, bold, centred, 0xffff_ffff);
}

fn ink_label(fb: &mut Framebuffer, (x, y, w, h): (i32, i32, i32, i32), text: &str, px: f32, bold: bool, centred: bool, ink: u32) {
    let text = truncate_text(text, w, px, bold);
    let tx = if centred { x + (w - measure_text(&text, px, bold)) / 2 } else { x };
    draw_text(fb, (x, y, w, h), tx, y + (h - line_height(px)) / 2, &text, px, bold, ink);
}

pub(crate) fn draw_bar(fb: &mut Framebuffer, width: i32, notifications: &[NotificationItem], state: &StatusBarState) {
    let bar = status_bar_h();
    fb.fill_rect(0, 0, width, bar, 0xff00_0000);
    put(fb, "statusbar_background.9", (0, 0, width, bar), true);
    let edge = dp(6.0);
    let (clock, _) = host_clock();
    let size = sp(16.0);
    let tw = measure_text(&clock, size, true);
    let mut x = width - edge - tw;
    label(fb, (x, 0, tw + 1, bar), &clock, size, true, false);
    x -= dp(2.0);
    // De derecha a izquierda: batería, cobertura, Wi-Fi.
    let level = [100, 80, 60, 40, 20, 10, 0].into_iter().find(|l| state.battery_percent >= *l).unwrap_or(0);
    let frame = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() % 6);
    let battery = if state.battery_unknown { "stat_sys_battery_unknown".into() }
        else if state.charging { format!("stat_sys_battery_charge_anim{frame}") }
        else { format!("stat_sys_battery_{level}") };
    let radio = if qs_state().airplane { "stat_sys_signal_flightmode".into() } else { format!("stat_sys_signal_{}", state.signal_level.min(4)) };
    let mut icons = vec![battery, radio];
    if let Some(w) = state.wifi_level { icons.push(format!("stat_sys_wifi_signal_{}", w.min(4))); }
    if qs_state().bluetooth { icons.push("stat_sys_data_bluetooth".into()); }
    if qs_state().dnd { icons.push("stat_sys_ringer_silent".into()); }
    for name in icons {
        x -= bar;
        put(fb, &name, (x, 0, bar, bar), true);
    }
    // Avisos a la izquierda, y el texto del último.
    let mut left = edge;
    for n in notifications.iter().take(((x - edge) / bar).clamp(0, 6) as usize) {
        draw_notification_icon(fb, left + dp(3.0), dp(3.0), bar - dp(6.0), &n.app_label);
        left += bar;
    }
    if let Some(last) = notifications.iter().rev().find(|n| !n.ticker.is_empty()) {
        if x - left > dp(30.0) { label(fb, (left + dp(2.0), 0, x - left - dp(4.0), bar), &last.ticker, sp(14.0), false, false); }
    }
}

/// El panel entero, para una pantalla de `width`x`height`.
fn draw_panel(fb: &mut Framebuffer, width: i32, height: i32, notifications: &[NotificationItem], state: &StatusBarState) {
    fb.fill_rect(0, 0, width, height, 0xff00_0000);
    let top = status_bar_h();
    put(fb, "status_bar_background", (0, top, width, height - top), true);
    let header = dp(HEADER_DP);
    if !put(fb, "status_bar_header_background_01", (0, top, width, header), true) { put(fb, "quick_panel_bg", (0, top, width, header), true); }
    let cell = width / TOGGLES.len() as i32;
    for (i, (icon, name, tile)) in TOGGLES.iter().enumerate() {
        let x = i as i32 * cell;
        let on = toggle_on(*tile, state);
        let side = dp(44.0);
        put(fb, &format!("quick_panel_icon_{icon}_{}", if on { "on" } else { "off" }), (x + (cell - side) / 2, top + dp(12.0), side, side), true);
        label(fb, (x + dp(2.0), top + dp(63.0), cell - dp(4.0), dp(28.0)), name, sp(13.0), false, true);
    }
    // Operador y botón de borrar.
    let y = top + header;
    label(fb, (dp(9.0), y, width - dp(CLEAR_W + 20.0), dp(CARRIER_DP)), "ASTEROID", sp(16.0), false, false);
    if notifications.iter().any(|n| !n.ongoing) {
        let b = clear_box(width);
        put(fb, "quick_panel_button_black_bg.9", b, true);
        label(fb, b, "Borrar", sp(14.0), false, true);
    }
    let mut y = y + dp(CARRIER_DP);
    let title = |fb: &mut Framebuffer, y: i32, text: &str| {
        put(fb, "quick_panel_list_bg_01.9", (0, y, width, dp(TITLE_DP)), true);
        label(fb, (dp(5.0), y, width - dp(10.0), dp(TITLE_DP)), text, sp(17.0), false, false);
    };
    if notifications.is_empty() { title(fb, y, "Sin notificaciones"); }
    for (ongoing, text) in [(true, "En curso"), (false, "Notificaciones")] {
        if !notifications.iter().any(|n| n.ongoing == ongoing) { continue; }
        title(fb, y, text);
        y += dp(TITLE_DP);
        for n in notifications.iter().filter(|n| n.ongoing == ongoing) {
            let row = dp(ROW_DP);
            put(fb, "status_bar_item_background_normal.9", (0, y, width, row), true);
            let icon = dp(25.0);
            draw_notification_icon(fb, dp(5.0), y + dp(10.0), icon, &n.app_label);
            let name = if n.title.is_empty() { &n.app_label } else { &n.title };
            label(fb, (dp(34.0), y + dp(8.0), width - dp(44.0), dp(28.0)), name, sp(18.0), true, false);
            let tw = measure_text(&n.when_label, sp(14.0), false);
            label(fb, (dp(9.0), y + dp(38.0), width - tw - dp(24.0), dp(24.0)), &n.text, sp(14.0), false, false);
            label(fb, (width - tw - dp(9.0), y + dp(38.0), tw + 1, dp(24.0)), &n.when_label, sp(14.0), false, false);
            y += row;
            fb.fill_rect(0, y - 1, width, 1, 0xff3a_3a3a);
        }
    }
    let close = dp(CLOSE_DP);
    put(fb, "status_bar_close_on", (0, height - close, width, close), true);
}

/// El panel cuelga de su borde de abajo, que es lo que lleva el dedo.
pub(crate) fn draw_shade(fb: &mut Framebuffer, reveal: i32, notifications: &[NotificationItem], state: &StatusBarState) {
    let (w, h) = (fb.width, fb.height as i32);
    let mut panel = Framebuffer::new(w, h as usize, 0xff00_0000);
    draw_panel(&mut panel, w as i32, h, notifications, state);
    let reveal = reveal.clamp(0, h);
    for y in status_bar_h()..reveal {
        let (from, to) = ((y + h - reveal) as usize * w, y as usize * w);
        fb.pixels[to..to + w].copy_from_slice(&panel.pixels[from..from + w]);
    }
}

fn toggle_on(tile: usize, state: &StatusBarState) -> bool {
    let qs = qs_state();
    match tile { 0 => state.wifi_level.is_some(), 1 => qs.bluetooth, 3 => qs.dnd, 4 => qs.auto_rotate, _ => qs.location }
}

fn clear_box(width: i32) -> (i32, i32, i32, i32) {
    (width - dp(CLEAR_W + 6.0), status_bar_h() + dp(HEADER_DP + 4.0), dp(CLEAR_W), dp(CARRIER_DP - 8.0))
}

pub(crate) fn hit(x: i32, y: i32, width: i32, height: i32, notifications: &[NotificationItem]) -> Option<ShadeHit> {
    let top = status_bar_h();
    if y < top { return None; }
    if y >= height - dp(CLOSE_DP) { return Some(ShadeHit::Close); }
    if y < top + dp(HEADER_DP) {
        let i = (x * TOGGLES.len() as i32 / width.max(1)).clamp(0, TOGGLES.len() as i32 - 1) as usize;
        return Some(ShadeHit::Tile(TOGGLES[i].2));
    }
    let b = clear_box(width);
    if x >= b.0 && x < b.0 + b.2 && y >= b.1 && y < b.1 + b.3 { return Some(ShadeHit::Clear); }
    let mut at = top + dp(HEADER_DP + CARRIER_DP);
    for ongoing in [true, false] {
        if !notifications.iter().any(|n| n.ongoing == ongoing) { continue; }
        at += dp(TITLE_DP);
        for (i, _) in notifications.iter().enumerate().filter(|(_, n)| n.ongoing == ongoing) {
            if y >= at && y < at + dp(ROW_DP) { return Some(ShadeHit::Row(i)); }
            at += dp(ROW_DP);
        }
    }
    None
}

/// Teclas del Galaxy Mini bajo la pantalla: menú, inicio y atrás. Solo en la
/// ventana del escritorio; en un teléfono son botones de verdad.
pub fn mini_keys(width: usize, height: usize, pressed: Option<NavButton>) -> Vec<u32> {
    let mut fb = Framebuffer::new(width, height, 0xff10_1112);
    let (w, h) = (width as f32, height as f32);
    let ink = |b| if pressed == Some(b) { 0xffff_ffffu32 } else { 0xffa8_acb0 };
    fb.fill_rect(0, 0, width as i32, 1, 0xff2c_2e30);
    let u = h / 64.0;
    let line = (2.4 * u).max(1.5);
    let cy = h / 2.0;
    let x = w / 6.0;
    for dy in [-8.0, 0.0, 8.0] { stroke_segment(&mut fb, x - 13.0 * u, cy + dy * u, x + 13.0 * u, cy + dy * u, line, ink(NavButton::Menu)); }
    let (bw, bh) = (92.0 * u, 34.0 * u);
    let at = |v: f32| v.round() as i32;
    let home = (at((w - bw) / 2.0), at(cy - bh / 2.0), at(bw), at(bh));
    systemui17::fill_round(&mut fb, home, at(10.0 * u), if pressed == Some(NavButton::Home) { 0xffd8_dbde } else { 0xff8b_9094 });
    systemui17::fill_round(&mut fb, (home.0 + 2, home.1 + 2, home.2 - 4, home.3 - 4), at(9.0 * u), 0xff1d_1f21);
    let x = w * 5.0 / 6.0;
    let c = ink(NavButton::Back);
    for (x0, y0, x1, y1) in [(-13.0, -4.0, 6.0, -4.0), (-13.0, -4.0, -6.0, -11.0), (-13.0, -4.0, -6.0, 3.0), (6.0, -4.0, 12.0, 2.0), (12.0, 2.0, 6.0, 9.0), (6.0, 9.0, -4.0, 9.0)] {
        stroke_segment(&mut fb, x + x0 * u, cy + y0 * u, x + x1 * u, cy + y1 * u, line, c);
    }
    fb.pixels
}

/// Dónde empieza el texto de un icono con etiqueta, como lo pinta `draw_node`.
pub(crate) fn text_top(n: &ViewNode) -> i32 {
    if n.src_image.is_none() { return n.padding[1]; }
    dp(4.0) + dp(48.0).min(n.bounds.2).min((n.bounds.3 - dp(26.0)).max(dp(24.0))) + dp(2.0)
}

/// Líneas, ancho del texto, ancho disponible, alto de línea y si va centrado.
pub(crate) fn text_box(n: &ViewNode) -> (i32, f32, i32, i32, bool) {
    let room = (n.bounds.2 - n.padding[0] - n.padding[2]).max(0);
    let width = measure_text_width(&n.text, sp(n.text_size_sp), n.bold).min(room as f32);
    let centred = n.src_image.is_some() || n.gravity & 7 == 1;
    (i32::from(!n.text.is_empty()), width, room, line_height(sp(n.text_size_sp)), centred)
}

/// `android.R.drawable`: la imagen del framework del teléfono, ya a escala.
pub fn framework_art(id: u32) -> Option<std::sync::Arc<GuiImage>> {
    type Names = std::collections::HashMap<u32, String>;
    static NAMES: OnceLock<Names> = OnceLock::new();
    let names = NAMES.get_or_init(|| {
        let text = ART.get().and_then(|d| std::fs::read_to_string(d.join("framework.txt")).ok()).unwrap_or_default();
        text.lines().filter_map(|l| l.split_once(' ')).filter_map(|(id, n)| Some((u32::from_str_radix(id, 16).ok()?, n.to_string()))).collect()
    });
    let name = names.get(&id)?;
    // De los selectores vale el estado normal.
    let img = [name.clone(), format!("{name}.9"), format!("{name}_normal.9"), format!("{name}_normal")].iter().find_map(|n| art(n))?;
    if img.nine_patch { return Some(img); }
    let f = density() / 0.75;
    let side = |v: usize| ((v as f32 * f).round() as usize).max(1);
    Some(std::sync::Arc::new(img.resized(side(img.width), side(img.height))))
}

impl GuiImage {
    /// Un nine-patch más grande: se escala lo de dentro y las marcas lo siguen.
    pub fn scaled_nine(&self, f: f32) -> GuiImage {
        if self.width < 3 || self.height < 3 || (f - 1.0).abs() < 0.001 { return self.clone(); }
        let (iw, ih) = (self.width - 2, self.height - 2);
        let mut inner = GuiImage::new(iw, ih, 0);
        for y in 0..ih { for x in 0..iw { inner.pixels[y * iw + x] = self.pixel(x + 1, y + 1); } }
        let (w, h) = (((iw as f32 * f).round() as usize).max(1), ((ih as f32 * f).round() as usize).max(1));
        let inner = inner.resized(w, h);
        let mut out = GuiImage::new(w + 2, h + 2, 0);
        out.nine_patch = true;
        for y in 0..h { out.pixels[(y + 1) * (w + 2) + 1..][..w].copy_from_slice(&inner.pixels[y * w..][..w]); }
        for x in 0..w {
            let from = (x * iw / w).min(iw - 1) + 1;
            out.pixels[x + 1] = self.pixel(from, 0);
            out.pixels[(h + 1) * (w + 2) + x + 1] = self.pixel(from, self.height - 1);
        }
        for y in 0..h {
            let from = (y * ih / h).min(ih - 1) + 1;
            out.pixels[(y + 1) * (w + 2)] = self.pixel(0, from);
            out.pixels[(y + 1) * (w + 2) + w + 1] = self.pixel(self.width - 1, from);
        }
        out
    }
}

/// Menú de opciones: rejilla con icono y texto sobre el fondo del teléfono.
pub(crate) fn draw_menu(fb: &mut Framebuffer, m: &MenuPanel, width: i32, height: i32) {
    let mh = menu_height(m);
    let top = height - mh;
    let over = dp(16.0);
    let back = (0, top - over, width, mh + over);
    if let Some(img) = art("menu_background_fill_parent_width.9") { draw_image(fb, back, &img, back.0, back.1, back.2, back.3, true); }
    else { fb.fill_rect(0, top, width, mh, 0xffe8_e8e8); }
    let cols = if m.items.len() > 3 { 3 } else { m.items.len().max(1) as i32 };
    let (cw, ch) = (width / cols, menu_row_h());
    for (i, item) in m.items.iter().enumerate() {
        let (col, row) = (i as i32 % cols, i as i32 / cols);
        let (x, y) = (col * cw, top + mh - (m.items.len() as i32 + cols - 1) / cols * ch + row * ch);
        if col > 0 { fb.fill_rect(x, y + dp(6.0), 1, ch - dp(12.0), 0xffb8_b8b8); }
        if row > 0 { fb.fill_rect(x + dp(4.0), y, cw - dp(8.0), 1, 0xffb8_b8b8); }
        let side = dp(36.0);
        let icon = m.icons.get(i).and_then(Option::as_ref);
        if let Some(img) = icon { draw_image(fb, (x, y, cw, ch), img, x + (cw - side) / 2, y + dp(6.0), side, side, false); }
        let area = if icon.is_some() { (x + dp(3.0), y + dp(42.0), cw - dp(6.0), dp(22.0)) } else { (x + dp(3.0), y, cw - dp(6.0), ch) };
        ink_label(fb, area, item, sp(14.0), false, true, 0xff00_0000);
    }
}

/// Diálogo con las piezas `popup_*` y los botones del teléfono.
pub(crate) fn draw_dialog(fb: &mut Framebuffer, d: &DialogItem, width: i32, height: i32) {
    fb.fill_rect(0, 0, width, height, 0x9900_0000);
    let (dx, dy, dw, dh) = dialog_rect(width, height, d);
    if !put(fb, "popup_full_dark.9", (dx - dp(6.0), dy - dp(6.0), dw + dp(12.0), dh + dp(24.0)), true) { fb.fill_rect(dx, dy, dw, dh, 0xff2e_2e2e); }
    let mut cy = dy + dp(8.0);
    if !d.title.is_empty() {
        label(fb, (dx + dp(14.0), cy, dw - dp(28.0), dp(30.0)), &d.title, sp(18.0), true, false);
        cy += dp(30.0);
        fb.fill_rect(dx + dp(8.0), cy, dw - dp(16.0), dp(1.0).max(1), 0xff6a_6a6a);
    }
    // Donde lo espera `dialog_hit`.
    cy = dy + dp(if d.title.is_empty() { 16.0 } else { 50.0 });
    if !d.message.is_empty() {
        for line in wrap_text(&d.message, dw - dp(32.0), sp(15.0), false) {
            let h = line_height(sp(15.0));
            label(fb, (dx + dp(16.0), cy, dw - dp(32.0), h), &line, sp(15.0), false, false);
            cy += h;
        }
        cy += dp(10.0);
    }
    for item in d.items.iter().take(8) {
        label(fb, (dx + dp(16.0), cy, dw - dp(32.0), dp(43.0)), item, sp(18.0), false, false);
        cy += dp(44.0);
        fb.fill_rect(dx + dp(8.0), cy - 1, dw - dp(16.0), 1, 0xff4a_4a4a);
    }
    if d.indeterminate || d.progress >= 0 {
        let (bx, bw) = (dx + dp(16.0), dw - dp(32.0));
        fb.fill_rect(bx, cy + dp(8.0), bw, dp(12.0), 0xff44_4444);
        let (at, len) = if d.indeterminate { (bw / 3, bw / 3) } else { (0, bw * d.progress.clamp(0, d.progress_max) / d.progress_max.max(1)) };
        fb.fill_rect(bx + at, cy + dp(8.0), len, dp(12.0), 0xff3f_a9d8);
    }
    if !d.buttons.is_empty() {
        let by = dy + dh - dp(52.0);
        let bw = dw / d.buttons.len() as i32;
        for (i, b) in d.buttons.iter().enumerate() {
            let r = (dx + i as i32 * bw + dp(4.0), by + dp(5.0), bw - dp(8.0), dp(42.0));
            put(fb, "btn_default_normal.9", r, true);
            let t = truncate_text(&b.label, r.2 - dp(10.0), sp(16.0), false);
            draw_text(fb, r, r.0 + (r.2 - measure_text(&t, sp(16.0), false)) / 2, r.1 + (r.3 - line_height(sp(16.0))) / 2, &t, sp(16.0), false, 0xff00_0000);
        }
    }
}
