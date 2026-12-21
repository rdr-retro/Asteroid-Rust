//! Android 17 SystemUI bars (status bar + 3-button navigation bar),
//! replacing the Android 2.0 ones.
//!
//! The glyphs are the original AOSP vector drawables from
//! `platform/frameworks/base` branch `android17-qpr2-release`
//! (Apache License 2.0, The Android Open Source Project):
//! - packages/SystemUI/res/drawable/ic_sysbar_back.xml / ic_sysbar_home.xml
//! - core/res/res/drawable/ic_menu_moreoverflow_material.xml (MENU key)
//! - core/res/res/drawable/ic_wifi_signal_0..4.xml
//! - packages/SettingsLib/res/drawable/ic_mobile_4_4_bar.xml
//! - packages/SystemUI/res/drawable/battery_unified_frame.xml
//!   (+ values battery_unified_frame_path_string)
//!
//! Sizes follow AOSP dimens: navigation_bar_height 48dp, status bar
//! icons 20dp viewport, clock on the left. Like edge-to-edge Android
//! 15+, the bars take the colour of the app content next to them and
//! pick dark or light icons for contrast.

use super::*;

// ---- AOSP path data (verbatim) ----

const SYSBAR_BACK: &str = "M15.5417 1.66669C15.1833 1.66669 14.8417 1.76669 14.5333 1.94169L3.21667 8.74169C2.775 9.00002 2.5 9.48335 2.5 10C2.5 10.5167 2.775 11 3.21667 11.2584L14.5333 18.05C14.8417 18.2334 15.1833 18.325 15.5417 18.325C16.625 18.325 17.5 17.45 17.5 16.3667V3.62502C17.5 2.54169 16.625 1.66669 15.5417 1.66669Z";
const SYSBAR_HOME: &str = "M10.0001 18.3334C5.40008 18.3334 1.66675 14.6 1.66675 10C1.66675 5.40002 5.40008 1.66669 10.0001 1.66669C14.6001 1.66669 18.3334 5.40002 18.3334 10C18.3334 14.6 14.6001 18.3334 10.0001 18.3334Z";
const MENU_OVERFLOW: &str = "M12,8c1.1,0 2,-0.9 2,-2s-0.9,-2 -2,-2c-1.1,0 -2,0.9 -2,2S10.9,8 12,8zM12,10c-1.1,0 -2,0.9 -2,2s0.9,2 2,2c1.1,0 2,-0.9 2,-2S13.1,10 12,10zM12,16c-1.1,0 -2,0.9 -2,2s0.9,2 2,2c1.1,0 2,-0.9 2,-2S13.1,16 12,16z";

/// ic_wifi_signal_N: (outline, filled level) in a 24x24 viewport.
const WIFI_OUTLINE: &str = "M12,2C7.25,2,2.97,4.08,0,7.39L12,22L24,7.39C21.03,4.08,16.75,2,12,2z M12,18.85L2.7,7.53C5.27,5.27,8.58,4,12,4 s6.73,1.27,9.3,3.53L12,18.85z";
const WIFI_LEVEL: [&str; 5] = [
    "",
    "M16.42,16.63L12,22l-4.42-5.37c0.15-0.74,0.48-1.43,0.95-1.99C9.35,13.64,10.6,13,12,13s2.65,0.64,3.47,1.64 C15.94,15.2,16.27,15.89,16.42,16.63z",
    "M18.61,13.95L12,22l-6.61-8.05c0.33-0.61,0.74-1.17,1.22-1.66c1.36-1.42,3.27-2.3,5.39-2.3s4.03,0.88,5.39,2.3 C17.87,12.78,18.28,13.34,18.61,13.95z",
    "M20.7,11.41L12,22L3.3,11.41c0.38-0.52,0.8-0.99,1.26-1.43C6.49,8.13,9.1,6.99,12,6.99s5.51,1.13,7.44,2.99 C19.9,10.41,20.33,10.89,20.7,11.41z",
    "M24,7.39L12,22L0,7.39C2.97,4.08,7.25,2,12,2S21.03,4.08,24,7.39z",
];

/// ic_mobile_4_4_bar: four bars, 16x12 viewport (drawn 17x12dp).
const MOBILE_BARS: [&str; 4] = [
    "M1.249,7C1.939,7 2.499,7.56 2.499,8.25L2.499,10.75C2.499,11.44 1.939,12 1.249,12C0.559,12 -0.001,11.44 -0.001,10.75L-0.001,8.25C-0.001,7.56 0.559,7 1.249,7Z",
    "M5.749,4.5C6.439,4.5 6.999,5.06 6.999,5.75L6.999,10.75C6.999,11.44 6.439,12 5.749,12C5.059,12 4.499,11.44 4.499,10.75L4.499,5.75C4.499,5.06 5.059,4.5 5.749,4.5Z",
    "M10.249,2C10.939,2 11.499,2.56 11.499,3.25L11.499,10.75C11.499,11.44 10.939,12 10.249,12C9.559,12 8.999,11.44 8.999,10.75L8.999,3.25C8.999,2.56 9.559,2 10.249,2Z",
    "M14.749,0C15.439,0 15.999,0.56 15.999,1.25L15.999,10.75C15.999,11.44 15.439,12 14.749,12C14.059,12 13.499,11.44 13.499,10.75L13.499,1.25C13.499,0.56 14.059,0 14.749,0Z",
];

/// battery_unified_frame (24x14 viewport): body outline and cap. The
/// AOSP drawable keeps the cap at x=0 and SystemUI mirrors it; here it
/// is mirrored when drawn so the cap sits on the right.
const BATTERY_BODY: &str = "M2.75,3C2.75,1.757 3.757,0.75 5,0.75H20C21.795,0.75 23.25,2.205 23.25,4V10C23.25,11.795 21.795,13.25 20,13.25H5C3.757,13.25 2.75,12.243 2.75,11V3Z";
const BATTERY_CAP: &str = "M0,4C0,3.448 0.448,3 1,3H1.5V11H1C0.448,11 0,10.552 0,10V4Z";

/// AOSP status_bar_height on devices with a camera cutout like the
/// Galaxy M11 (the 24dp default plus the cutout inset).
pub const STATUS_BAR_17_DP: i32 = 28;
/// AOSP navigation_bar_height.
pub const NAV_BAR_17_DP: i32 = 48;

// ---- SVG path data -> PathData ----

/// Parse SVG/VectorDrawable `pathData` (M L H V C S Q T A Z, absolute
/// and relative, implicit repeats, compact numbers like "1.5.5").
pub fn parse_path_data(d: &str) -> PathData {
    let b = d.as_bytes();
    let mut i = 0usize;
    let mut cmds = Vec::new();
    let (mut cx, mut cy, mut sx, mut sy) = (0f32, 0f32, 0f32, 0f32);
    // Last control point for S/T reflection.
    let mut last_c: Option<(f32, f32)> = None;
    let mut last_q: Option<(f32, f32)> = None;
    let mut cmd = b'M';
    let skip = |i: &mut usize| {
        while *i < b.len() && (b[*i] == b' ' || b[*i] == b',' || b[*i] == b'\n' || b[*i] == b'\t' || b[*i] == b'\r') {
            *i += 1;
        }
    };
    let num = |i: &mut usize| -> Option<f32> {
        skip(i);
        let start = *i;
        if *i < b.len() && (b[*i] == b'-' || b[*i] == b'+') {
            *i += 1;
        }
        let mut dot = false;
        while *i < b.len() && (b[*i].is_ascii_digit() || (b[*i] == b'.' && !dot)) {
            if b[*i] == b'.' {
                dot = true;
            }
            *i += 1;
        }
        if *i < b.len() && (b[*i] == b'e' || b[*i] == b'E') {
            *i += 1;
            if *i < b.len() && (b[*i] == b'-' || b[*i] == b'+') {
                *i += 1;
            }
            while *i < b.len() && b[*i].is_ascii_digit() {
                *i += 1;
            }
        }
        d.get(start..*i).and_then(|s| s.parse().ok())
    };
    let flag = |i: &mut usize| -> Option<bool> {
        skip(i);
        let v = *b.get(*i)?;
        *i += 1;
        Some(v == b'1')
    };
    loop {
        skip(&mut i);
        if i >= b.len() {
            break;
        }
        if b[i].is_ascii_alphabetic() {
            cmd = b[i];
            i += 1;
            if cmd == b'Z' || cmd == b'z' {
                cmds.push(PathCmd::Close);
                cx = sx;
                cy = sy;
                last_c = None;
                last_q = None;
                continue;
            }
        }
        let rel = cmd.is_ascii_lowercase();
        let (ox, oy) = if rel { (cx, cy) } else { (0.0, 0.0) };
        let before = i;
        match cmd.to_ascii_uppercase() {
            b'M' => {
                let (Some(x), Some(y)) = (num(&mut i), num(&mut i)) else { break };
                cx = ox + x;
                cy = oy + y;
                sx = cx;
                sy = cy;
                cmds.push(PathCmd::Move(cx, cy));
                // Further pairs are implicit line-tos.
                cmd = if rel { b'l' } else { b'L' };
                last_c = None;
                last_q = None;
            }
            b'L' => {
                let (Some(x), Some(y)) = (num(&mut i), num(&mut i)) else { break };
                cx = ox + x;
                cy = oy + y;
                cmds.push(PathCmd::Line(cx, cy));
                last_c = None;
                last_q = None;
            }
            b'H' => {
                let Some(x) = num(&mut i) else { break };
                cx = ox + x;
                cmds.push(PathCmd::Line(cx, cy));
                last_c = None;
                last_q = None;
            }
            b'V' => {
                let Some(y) = num(&mut i) else { break };
                cy = (if rel { cy } else { 0.0 }) + y;
                cmds.push(PathCmd::Line(cx, cy));
                last_c = None;
                last_q = None;
            }
            b'C' => {
                let v: Vec<f32> = (0..6).filter_map(|_| num(&mut i)).collect();
                if v.len() < 6 {
                    break;
                }
                let (x1, y1, x2, y2, x, y) = (ox + v[0], oy + v[1], ox + v[2], oy + v[3], ox + v[4], oy + v[5]);
                cmds.push(PathCmd::Cubic(x1, y1, x2, y2, x, y));
                last_c = Some((x2, y2));
                last_q = None;
                cx = x;
                cy = y;
            }
            b'S' => {
                let v: Vec<f32> = (0..4).filter_map(|_| num(&mut i)).collect();
                if v.len() < 4 {
                    break;
                }
                let (x1, y1) = match last_c {
                    Some((px, py)) => (2.0 * cx - px, 2.0 * cy - py),
                    None => (cx, cy),
                };
                let (x2, y2, x, y) = (ox + v[0], oy + v[1], ox + v[2], oy + v[3]);
                cmds.push(PathCmd::Cubic(x1, y1, x2, y2, x, y));
                last_c = Some((x2, y2));
                last_q = None;
                cx = x;
                cy = y;
            }
            b'Q' => {
                let v: Vec<f32> = (0..4).filter_map(|_| num(&mut i)).collect();
                if v.len() < 4 {
                    break;
                }
                let (x1, y1, x, y) = (ox + v[0], oy + v[1], ox + v[2], oy + v[3]);
                cmds.push(PathCmd::Quad(x1, y1, x, y));
                last_q = Some((x1, y1));
                last_c = None;
                cx = x;
                cy = y;
            }
            b'T' => {
                let (Some(x), Some(y)) = (num(&mut i), num(&mut i)) else { break };
                let (x1, y1) = match last_q {
                    Some((px, py)) => (2.0 * cx - px, 2.0 * cy - py),
                    None => (cx, cy),
                };
                let (x, y) = (ox + x, oy + y);
                cmds.push(PathCmd::Quad(x1, y1, x, y));
                last_q = Some((x1, y1));
                last_c = None;
                cx = x;
                cy = y;
            }
            b'A' => {
                let (Some(rx), Some(ry), Some(rot)) = (num(&mut i), num(&mut i), num(&mut i)) else { break };
                let (Some(large), Some(sweep)) = (flag(&mut i), flag(&mut i)) else { break };
                let (Some(x), Some(y)) = (num(&mut i), num(&mut i)) else { break };
                let (x, y) = (ox + x, oy + y);
                arc_to(&mut cmds, (cx, cy), (rx, ry), rot, large, sweep, (x, y));
                cx = x;
                cy = y;
                last_c = None;
                last_q = None;
            }
            _ => break,
        }
        if i == before {
            break;
        }
    }
    PathData { cmds, fill_type: FillType::Winding }
}

/// SVG elliptical arc (endpoint form) as cubic Béziers.
fn arc_to(cmds: &mut Vec<PathCmd>, p0: (f32, f32), r: (f32, f32), rot_deg: f32, large: bool, sweep: bool, p1: (f32, f32)) {
    let (mut rx, mut ry) = (r.0.abs(), r.1.abs());
    if rx == 0.0 || ry == 0.0 || p0 == p1 {
        cmds.push(PathCmd::Line(p1.0, p1.1));
        return;
    }
    let phi = rot_deg.to_radians();
    let (cphi, sphi) = (phi.cos(), phi.sin());
    let dx = (p0.0 - p1.0) / 2.0;
    let dy = (p0.1 - p1.1) / 2.0;
    let x1p = cphi * dx + sphi * dy;
    let y1p = -sphi * dx + cphi * dy;
    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 {
        rx *= lambda.sqrt();
        ry *= lambda.sqrt();
    }
    let num = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p;
    let den = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let mut coef = (num / den).max(0.0).sqrt();
    if large == sweep {
        coef = -coef;
    }
    let cxp = coef * rx * y1p / ry;
    let cyp = -coef * ry * x1p / rx;
    let cx = cphi * cxp - sphi * cyp + (p0.0 + p1.0) / 2.0;
    let cy = sphi * cxp + cphi * cyp + (p0.1 + p1.1) / 2.0;
    let ang = |ux: f32, uy: f32, vx: f32, vy: f32| {
        let a = (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
        a
    };
    let t1 = ang(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut dt = ang((x1p - cxp) / rx, (y1p - cyp) / ry, (-x1p - cxp) / rx, (-y1p - cyp) / ry);
    if !sweep && dt > 0.0 {
        dt -= std::f32::consts::TAU;
    } else if sweep && dt < 0.0 {
        dt += std::f32::consts::TAU;
    }
    let segs = (dt.abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let step = dt / segs as f32;
    let k = 4.0 / 3.0 * (step / 4.0).tan();
    let pt = |t: f32| {
        let (ct, st) = (t.cos(), t.sin());
        (cx + rx * ct * cphi - ry * st * sphi, cy + rx * ct * sphi + ry * st * cphi)
    };
    let dpt = |t: f32| {
        let (ct, st) = (t.cos(), t.sin());
        (-rx * st * cphi - ry * ct * sphi, -rx * st * sphi + ry * ct * cphi)
    };
    let mut t = t1;
    for _ in 0..segs {
        let (a, b) = (pt(t), pt(t + step));
        let (da, db) = (dpt(t), dpt(t + step));
        cmds.push(PathCmd::Cubic(a.0 + k * da.0, a.1 + k * da.1, b.0 - k * db.0, b.1 - k * db.1, b.0, b.1));
        t += step;
    }
}

/// Fill AOSP vector paths (viewport `vw`x`vh`) into `fb` at
/// (x, y, w, h); `mirror` flips horizontally (autoMirrored drawables).
pub fn draw_vector(fb: &mut Framebuffer, paths: &[(&str, u32)], vw: f32, vh: f32, rect: (f32, f32, f32, f32), mirror: bool) {
    let (x, y, w, h) = rect;
    let mut img = GuiImage {
        width: fb.width,
        height: fb.height,
        pixels: std::mem::take(&mut fb.pixels),
        nine_patch: false,
        shape: None,
    };
    let mut canvas = Canvas2D::new();
    if mirror {
        canvas.translate(x + w, y);
        canvas.scale(-w / vw, h / vh);
    } else {
        canvas.translate(x, y);
        canvas.scale(w / vw, h / vh);
    }
    for (d, color) in paths {
        if d.is_empty() || color >> 24 == 0 {
            continue;
        }
        let path = parse_path_data(d);
        let paint = PaintData { color: *color, anti_alias: true, ..Default::default() };
        canvas.draw_path(&mut img, &path, &paint);
    }
    fb.pixels = img.pixels;
}

/// Average colour of row `y` (the app content next to a bar) and
/// whether it is light (then the bar uses dark icons).
fn content_tone(fb: &Framebuffer, y: i32) -> (u32, bool) {
    let w = fb.width;
    if w == 0 || y < 0 || y as usize >= fb.height {
        return (0xff00_0000, false);
    }
    let row = &fb.pixels[y as usize * w..(y as usize + 1) * w];
    let (mut r, mut g, mut b) = (0u64, 0u64, 0u64);
    let n = row.len().min(64);
    for k in 0..n {
        let p = row[k * row.len() / n];
        r += ((p >> 16) & 0xff) as u64;
        g += ((p >> 8) & 0xff) as u64;
        b += (p & 0xff) as u64;
    }
    let (r, g, b) = ((r / n as u64) as u32, (g / n as u64) as u32, (b / n as u64) as u32);
    let luma = (r * 299 + g * 587 + b * 114) / 1000;
    (0xff00_0000 | (r << 16) | (g << 8) | b, luma > 150)
}

fn with_alpha(color: u32, a: u32) -> u32 {
    (color & 0x00ff_ffff) | (a.min(255) << 24)
}

/// Android 17 status bar: clock (and notification icons) on the left,
/// wifi, mobile signal and the unified battery on the right.
pub fn draw_status_bar_17(fb: &mut Framebuffer, width: i32, notifications: &[NotificationItem], state: &StatusBarState) {
    let bar_h = status_bar_h();
    let (bg, light) = content_tone(fb, bar_h);
    fb.fill_rect(0, 0, width, bar_h, bg);
    let ink = if light { 0xff1f_1f1f } else { 0xffff_ffff };
    let dim = with_alpha(ink, 0x4d); // AOSP 30% for empty levels
    // Clock, left (status_bar_padding_start + rounded-corner inset).
    let (clock, _) = host_clock();
    let size = sp(14.0);
    let x0 = dp(18.0);
    let ty = (bar_h - line_height(size)) / 2;
    draw_text(fb, (0, 0, width, bar_h), x0, ty, &clock, size, true, ink);
    let mut x = x0 + measure_text(&clock, size, true) + dp(8.0);
    for n in notifications.iter().take(4) {
        draw_notification_icon(fb, x, (bar_h - dp(16.0)) / 2, dp(16.0), &n.app_label);
        x += dp(20.0);
    }
    // Right cluster, laid out right to left.
    let cy = bar_h as f32 / 2.0;
    let mut right = width as f32 - dp(18.0) as f32;
    // Unified battery 24x14dp scaled to 22x12.8dp.
    let (bw, bh) = (dp(22.0) as f32, dp(12.8) as f32);
    let bx = right - bw;
    let by = cy - bh / 2.0;
    draw_vector(fb, &[(BATTERY_BODY, ink), (BATTERY_CAP, ink)], 24.0, 14.0, (bx, by, bw, bh), true);
    // Hollow the body, then fill to the level (AOSP unified battery).
    let sxf = bw / 24.0;
    let syf = bh / 14.0;
    let inner = (bx + (24.0 - 21.75) * sxf, by + 2.25 * syf, 18.5 * sxf, 9.5 * syf);
    fb.fill_rect(inner.0 as i32, inner.1 as i32, inner.2.ceil() as i32, inner.3.ceil() as i32, bg);
    if !state.battery_unknown {
        let level = state.battery_percent.min(100) as f32 / 100.0;
        let fw = (inner.2 * level).round() as i32;
        let fill = if state.battery_percent <= 15 && !state.charging { 0xffd9_3025 } else if state.charging { 0xff1e_8e3e } else { ink };
        fb.fill_rect(inner.0 as i32, inner.1 as i32, fw, inner.3.ceil() as i32, fill);
    }
    right = bx - dp(6.0) as f32;
    // Mobile signal 17x12dp, levels 0..4 (unused bars at 30%).
    let (mw, mh) = (dp(15.0) as f32, dp(10.6) as f32);
    let mx = right - mw;
    let bars: Vec<(&str, u32)> = MOBILE_BARS
        .iter()
        .enumerate()
        .map(|(k, d)| (*d, if (k as u8) < state.signal_level.min(4) { ink } else { dim }))
        .collect();
    draw_vector(fb, &bars, 16.0, 12.0, (mx, cy - mh / 2.0, mw, mh), false);
    right = mx - dp(6.0) as f32;
    // Wifi (hidden when off, as SystemUI does).
    if let Some(level) = state.wifi_level {
        let s = dp(15.0) as f32;
        let wx = right - s;
        draw_vector(fb, &[(WIFI_OUTLINE, dim), (WIFI_LEVEL[level.min(4) as usize], ink)], 24.0, 24.0, (wx, cy - s / 2.0 + dp(0.5) as f32, s, s), false);
    }
}

/// Android 17 three-button navigation bar: Back, Home and the
/// classic MENU key (overflow glyph); recents stay on long-press Home.
pub fn draw_nav_bar_17(fb: &mut Framebuffer, pressed: Option<NavButton>) {
    let width = fb.width as i32;
    let height = fb.height as i32;
    let bar_h = nav_bar_h();
    let top = height - bar_h;
    let (bg, light) = content_tone(fb, top - 1);
    fb.fill_rect(0, top, width, bar_h, bg);
    let ink = if light { 0xe61f_1f1f } else { 0xffff_ffff };
    let cy = top as f32 + bar_h as f32 / 2.0;
    let centre = |idx: i32| width as f32 * (2 * idx + 1) as f32 / 6.0;
    if let Some(btn) = pressed {
        let idx = match btn {
            NavButton::Back => 0,
            NavButton::Home => 1,
            NavButton::Menu => 2,
        };
        // Ripple (AOSP: light/dark 20% circle behind the key).
        fill_disc(fb, centre(idx), cy, dp(22.0) as f32, with_alpha(ink, 0x33));
    }
    let s = dp(20.0) as f32;
    draw_vector(fb, &[(SYSBAR_BACK, ink)], 20.0, 20.0, (centre(0) - s / 2.0, cy - s / 2.0, s, s), false);
    draw_vector(fb, &[(SYSBAR_HOME, ink)], 20.0, 20.0, (centre(1) - s / 2.0, cy - s / 2.0, s, s), false);
    let m = dp(24.0) as f32;
    draw_vector(fb, &[(MENU_OVERFLOW, ink)], 24.0, 24.0, (centre(2) - m / 2.0, cy - m / 2.0, m, m), false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_aosp_path_commands() {
        let p = parse_path_data(SYSBAR_HOME);
        assert!(matches!(p.cmds[0], PathCmd::Move(_, _)));
        assert!(p.cmds.iter().filter(|c| matches!(c, PathCmd::Cubic(..))).count() == 4);
        assert!(matches!(p.cmds.last(), Some(PathCmd::Close)));
        // Relative + smooth cubic + compact numbers.
        let o = parse_path_data(MENU_OVERFLOW);
        assert_eq!(o.cmds.iter().filter(|c| matches!(c, PathCmd::Close)).count(), 3);
        let h = parse_path_data(BATTERY_BODY);
        assert!(h.cmds.iter().any(|c| matches!(c, PathCmd::Line(x, _) if (*x - 20.0).abs() < 1e-3)));
        let a = parse_path_data("M0,0 A5,5 0 0 1 10,0");
        assert!(a.cmds.iter().any(|c| matches!(c, PathCmd::Cubic(..))));
    }

    #[test]
    fn bars_paint_glyphs_with_contrast() {
        let mut fb = Framebuffer::new(360, 200, 0xfff4_f5f1);
        draw_nav_bar_17(&mut fb, None);
        let top = 200 - nav_bar_h();
        let dark = fb.pixels[(top as usize)..].iter().filter(|p| (**p & 0xff) < 0x80).count();
        assert!(dark > 50, "dark glyphs on a light app: {dark}");
        let mut fb = Framebuffer::new(360, 200, 0xff00_0000);
        draw_status_bar_17(&mut fb, 360, &[], &StatusBarState::default());
        let bar = status_bar_h() as usize * 360;
        let light = fb.pixels[..bar].iter().filter(|p| (**p & 0xff) > 0xc0).count();
        assert!(light > 50, "light clock/icons on a dark app: {light}");
    }
}
