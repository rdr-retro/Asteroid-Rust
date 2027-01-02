//! Dos ventanas del sistema del Galaxy Mini: el volumen (`VolumePanel`) y
//! «Opciones del teléfono» (`GlobalActions`), con sus dibujos y textos.
use super::mini::{art, ink_label, put};
use super::power_menu::{PowerAction, PowerMenuHit};
use super::*;

/// Lo que enseña cada fila de «Opciones del teléfono».
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PowerRows { pub silent: bool, pub vibrate: bool, pub airplane: bool }

const ROWS: [PowerMenuHit; 5] = [PowerMenuHit::Silent, PowerMenuHit::Airplane, PowerMenuHit::Item(PowerAction::PowerOff),
    PowerMenuHit::Item(PowerAction::Reboot), PowerMenuHit::Item(PowerAction::Recovery)];

/// Alto del título y de cada fila: menos si la pantalla está tumbada.
fn sizes(height: i32) -> (i32, i32) {
    let room = |head: i32| (height - status_bar_h() - head - dp(8.0)) / ROWS.len() as i32;
    if room(dp(56.0)) >= dp(64.0) { (dp(56.0), dp(64.0)) } else { (dp(40.0), room(dp(40.0)).min(dp(64.0))) }
}

/// El menú entero: x, y, ancho y alto.
fn frame(width: i32, height: i32) -> (i32, i32, i32, i32) {
    let (head, row) = sizes(height);
    let (w, h) = ((width * 88 / 100).min(dp(360.0)), head + row * ROWS.len() as i32 + dp(8.0));
    ((width - w) / 2, ((height - h) / 2).max(status_bar_h()), w, h)
}

pub(crate) fn power_hit(x: i32, y: i32, width: i32, height: i32) -> Option<PowerMenuHit> {
    let (fx, fy, fw, fh) = frame(width, height);
    if x < fx || x >= fx + fw || y < fy || y >= fy + fh { return Some(PowerMenuHit::Close); }
    let (head, row) = sizes(height);
    let at = y - fy - head;
    if at < 0 { return None; }
    ROWS.get((at / row) as usize).copied()
}

/// Sobre lo que hubiera en pantalla.
pub(crate) fn draw_power(fb: &mut Framebuffer, state: PowerRows) {
    let (width, height) = (fb.width as i32, fb.height as i32);
    fb.fill_rect(0, 0, width, height, 0x9900_0000);
    let (x, y, w, h) = frame(width, height);
    let (head, row) = sizes(height);
    let part = |v: f32| dp(v) * row / dp(64.0);
    let edge = dp(8.0);
    if !put(fb, "popup_top_dark.9", (x, y, w, head), true) { fb.fill_rect(x, y, w, head, 0xff2f_6090); }
    if !put(fb, "popup_bottom_bright.9", (x, y + head, w, h - head), true) { fb.fill_rect(x, y + head, w, h - head, 0xffff_ffff); }
    put(fb, "ic_dialog_menu_generic", (x + edge + dp(6.0), y + (head - dp(32.0)) / 2, dp(32.0), dp(32.0)), false);
    ink_label(fb, (x + dp(56.0), y, w - dp(64.0), head), "Opciones del teléfono", sp(20.0), false, false, 0xffff_ffff);
    let silent = state.silent || state.vibrate;
    for (i, what) in ROWS.iter().enumerate() {
        let top = y + head + row * i as i32;
        let (icon, big, small) = match what {
            PowerMenuHit::Silent => (if state.vibrate { "ic_lock_silent_mode_vibrate" } else if silent { "ic_lock_silent_mode" } else { "ic_lock_silent_mode_off" },
                "Modo Silencio", if silent { "El sonido está desactivado" } else { "El sonido está activado" }),
            PowerMenuHit::Airplane => (if state.airplane { "ic_lock_airplane_mode" } else { "ic_lock_airplane_mode_off" },
                "Modo avión", if state.airplane { "Modo avión activado" } else { "Modo avión desactivado" }),
            PowerMenuHit::Item(PowerAction::PowerOff) => ("ic_lock_power_off", "Apagar", ""),
            PowerMenuHit::Item(PowerAction::Reboot) => ("ic_lock_power_off", "Reiniciar", ""),
            _ => ("ic_lock_power_off", "Recovery", "Reinicia en TWRP"),
        };
        if i > 0 { fb.fill_rect(x + dp(12.0), top, w - dp(24.0), dp(1.0).max(1), 0xffb0_b0b0); }
        let side = dp(32.0);
        put(fb, icon, (x + dp(16.0), top + (row - side) / 2, side, side), false);
        let (left, room) = (x + dp(62.0), w - dp(72.0));
        if small.is_empty() {
            ink_label(fb, (left, top, room, row), big, sp(20.0), false, false, 0xff00_0000);
        } else {
            ink_label(fb, (left, top + part(6.0), room, part(30.0)), big, sp(20.0), false, false, 0xff00_0000);
            ink_label(fb, (left, top + part(34.0), room, part(22.0)), small, sp(14.0), false, false, 0xff50_5050);
        }
    }
}

/// Qué se está moviendo: `AudioManager.STREAM_*`, nivel y máximo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VolumeView { pub stream: i32, pub level: i32, pub max: i32, pub vibrate: bool }

/// `volume_adjust`: el nombre, el dibujo y la barra, en el centro.
pub(crate) fn draw_volume(fb: &mut Framebuffer, v: VolumeView) {
    // Borde 15 dp; dentro: 14 + nombre + 14 + dibujo + 14 + barra de 20 + 14.
    let edge = art("panel_background.9").and_then(|i| i.nine_patch_padding()).unwrap_or([dp(15.0); 4]);
    let (line, icon_w, icon_h) = (line_height(sp(18.0)), dp(50.7), dp(48.0));
    let (w, h) = (dp(250.0) + edge[0] + edge[2], dp(76.0) + line + icon_h + edge[1] + edge[3]);
    let (x, y) = ((fb.width as i32 - w) / 2, (fb.height as i32 - h) / 2);
    if !put(fb, "panel_background.9", (x, y, w, h), true) { fb.fill_rect(x, y, w, h, 0xe030_3030); }
    let (name, icon) = match v.stream {
        0 => ("Volumen de llamadas entrantes", "ic_volume"),
        3 => ("Volumen multimedia", "ic_volume"),
        4 => ("Volumen de la alarma", "ic_volume"),
        5 => ("Volumen de notificación", "ic_volume"),
        2 => ("Volumen de timbre", "ic_volume"),
        _ => ("Volumen", "ic_volume"),
    };
    let icon = if v.vibrate { "ic_vibrate" } else if v.level == 0 { "ic_volume_off" } else { icon };
    let mut top = y + edge[1] + dp(14.0);
    ink_label(fb, (x + edge[0], top, w - edge[0] - edge[2], line), name, sp(18.0), false, true, 0xffff_ffff);
    top += line + dp(14.0);
    put(fb, icon, (x + (w - icon_w) / 2, top, icon_w, icon_h), false);
    top += icon_h + dp(14.0);
    super::mini::Rail::system().draw(fb, (x + (w - dp(200.0)) / 2, top, dp(200.0), dp(20.0)), v.level.clamp(0, v.max) as f32 / v.max.max(1) as f32, 0.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_fila_contesta_donde_se_pinta() {
        set_density(1.6875);
        let (x, y, w, h) = frame(540, 960);
        assert!(x >= 0 && x + w <= 540 && y + h <= 960);
        let (head, row) = sizes(960);
        for (i, what) in ROWS.iter().enumerate() {
            assert_eq!(power_hit(270, y + head + row * i as i32 + row / 2, 540, 960), Some(*what));
        }
        assert_eq!(power_hit(270, y + 4, 540, 960), None, "el título no hace nada");
        assert_eq!(power_hit(2, 2, 540, 960), Some(PowerMenuHit::Close));
        let (_, y, _, h) = frame(960, 540);
        assert!(y + h <= 540, "tumbada también cabe entero");
        let (_, row) = sizes(540);
        assert_eq!(power_hit(480, y + h - dp(8.0) - row / 2, 960, 540), Some(ROWS[4]));
    }
}
