//! El volumen del Galaxy Mini: niveles por tipo de sonido, como el
//! `AudioService` de Android 2.2, las teclas del teléfono y su panel.
use super::*;
use std::time::{Duration, Instant};

const VOICE: i32 = 0;
const SYSTEM: i32 = 1;
const RING: i32 = 2;
const MUSIC: i32 = 3;
const NOTICE: i32 = 5;
/// Máximo, nivel de serie y ajuste donde se guarda cada tipo.
const STREAMS: [(i32, i32, &str); 6] = [(5, 4, "volume_voice"), (7, 5, "volume_system"), (7, 5, "volume_ring"), (15, 11, "volume_music"), (7, 6, "volume_alarm"), (7, 5, "volume_notification")];
/// Lo que se ve el panel tras la última pulsación.
const SHOWN: Duration = Duration::from_millis(2000);
/// `AudioManager.FLAG_SHOW_UI`.
const SHOW_UI: u32 = 1;

#[derive(Default)]
pub(crate) struct Panel {
    /// Qué tipo enseña y hasta cuándo.
    shown: Option<(i32, Instant)>,
    drawn: Option<gui::VolumeView>,
    /// Lo de debajo, para no tener que dibujarlo otra vez.
    base: Option<Arc<gui::Framebuffer>>,
}

fn known(stream: i32) -> i32 { if (0..STREAMS.len() as i32).contains(&stream) { stream } else if stream == 8 || stream == 7 { SYSTEM } else { MUSIC } }
/// Los avisos y los sonidos del sistema van con el timbre.
fn family(stream: i32) -> i32 { if matches!(known(stream), SYSTEM | NOTICE) { RING } else { known(stream) } }

/// Cuánto suena un nivel: cada paso son unos decibelios, y cero es silencio.
fn gain(level: i32, max: i32) -> f32 {
    if level <= 0 { return 0.0; }
    10f32.powf(-((max - level).max(0) as f32 * 21.0 / max.max(1) as f32) / 20.0)
}

impl Vm {
    pub(crate) fn volume_max(stream: i32) -> i32 { STREAMS[known(stream) as usize].0 }

    /// El nivel guardado, aunque esté en silencio.
    fn volume_kept(&self, stream: i32) -> i32 {
        let (max, first, key) = STREAMS[family(stream) as usize];
        self.settings_get("system", key).and_then(|v| v.trim().parse().ok()).unwrap_or(first).clamp(0, max)
    }

    pub(crate) fn volume_now(&self, stream: i32) -> i32 {
        if family(stream) == RING && self.services.ringer_mode != 2 { 0 } else { self.volume_kept(stream) }
    }

    pub(crate) fn set_volume(&mut self, stream: i32, level: i32, show: bool) {
        let kind = family(stream);
        let (max, _, key) = STREAMS[kind as usize];
        let level = level.clamp(0, max);
        if kind == RING {
            // Sin volumen de timbre, el teléfono queda en vibración.
            if level == 0 { if self.services.ringer_mode == 2 { self.services.ringer_mode = 1; } } else { self.services.ringer_mode = 2; }
        }
        if kind == RING { self.mini_sync_tiles(); }
        if level > 0 || kind != RING { self.settings_put("system", key, &level.to_string()); }
        self.volume_apply();
        if show { self.volume_show(kind); }
        self.force_render |= show;
    }

    /// Lo que suena de verdad: los toques y avisos van con el timbre.
    pub(crate) fn volume_apply(&mut self) { sound::set_gain(gain(self.volume_now(RING), Self::volume_max(RING))); }

    fn volume_show(&mut self, stream: i32) {
        if self.volume_panel.shown.is_none() { self.force_render = true; }
        self.volume_panel.shown = Some((stream, Instant::now() + SHOWN));
    }

    /// Una tecla de volumen del teléfono. En llamada mueve la voz; con música,
    /// la música; si no, el timbre, que por abajo pasa a vibrar y a callar.
    pub fn volume_key(&mut self, up: bool) -> String {
        let music = self.services.media_players.values().any(|p| p.playing);
        let stream = if self.services.audio_mode == 2 { VOICE } else if music { MUSIC } else { RING };
        if stream == RING {
            match (self.services.ringer_mode, up) {
                (2, false) if self.volume_kept(RING) <= 1 => self.set_ringer(1),
                (1, false) => self.set_ringer(0),
                (0, false) => {}
                (0, true) => self.set_ringer(1),
                (1, true) => { self.services.ringer_mode = 2; self.set_volume(RING, 1, true); }
                _ => { let v = self.volume_now(RING); self.set_volume(RING, if up { v + 1 } else { v - 1 }, true); }
            }
            self.volume_show(RING);
            // El nivel nuevo, para oírlo.
            if self.services.ringer_mode == 2 { self.touch_sound(); }
        } else {
            let v = self.volume_now(stream);
            self.set_volume(stream, if up { v + 1 } else { v - 1 }, true);
        }
        self.force_render = true;
        format!("volumen {stream}: {} de {} (modo {})", self.volume_now(stream), Self::volume_max(stream), self.services.ringer_mode)
    }

    /// 0 silencio, 1 vibración, 2 normal; lo saben también las apps.
    pub(crate) fn set_ringer(&mut self, mode: i32) {
        self.services.ringer_mode = mode.clamp(0, 2);
        if self.services.ringer_mode == 2 && self.volume_kept(RING) == 0 { self.settings_put("system", STREAMS[RING as usize].2, "1"); }
        self.volume_apply();
        self.mini_sync_tiles();
        self.force_render = true;
    }

    /// Un botón de la cortina: cambia el ajuste de verdad, el mismo que Ajustes.
    pub(crate) fn mini_tile(&mut self, tile: usize) -> String {
        const PLACES: &str = "location_providers_allowed";
        let what = match tile {
            1 => {
                // Sin controlador no se puede encender, y decir que sí sería mentir.
                self.toast_text = Some("El Bluetooth de este teléfono todavía no funciona en ASTEROID".into());
                self.toast_until = Some((0, Instant::now() + Duration::from_millis(3500)));
                "Bluetooth no disponible"
            }
            3 if self.services.ringer_mode != 2 => { self.set_ringer(2); "sonido" }
            3 => {
                let buzz = self.settings_get("system", "vibrate_in_silent").as_deref() != Some("0");
                self.set_ringer(buzz as i32);
                if buzz { "vibrar" } else { "silencio" }
            }
            4 => {
                let on = self.settings_get("system", "accelerometer_rotation").as_deref() != Some("1");
                self.settings_put("system", "accelerometer_rotation", if on { "1" } else { "0" });
                if on { "gira sola" } else { "no gira" }
            }
            _ => {
                let mut list: Vec<String> = self.settings_get("secure", PLACES).unwrap_or_else(|| "network".into()).split(',').filter(|p| !p.is_empty()).map(str::to_string).collect();
                let on = !list.iter().any(|p| p == "gps");
                if on { list.push("gps".into()) } else { list.retain(|p| p != "gps") }
                self.settings_put("secure", PLACES, &list.join(","));
                if on { "GPS activado" } else { "GPS desactivado" }
            }
        };
        self.mini_sync_tiles();
        self.force_render = true;
        self.log_framework(format!("cortina: {what}"));
        what.into()
    }

    /// Los botones de la cortina enseñan lo que dicen los ajustes.
    pub(crate) fn mini_sync_tiles(&mut self) {
        let mut qs = gui::qs_state();
        qs.auto_rotate = self.settings_get("system", "accelerometer_rotation").as_deref() == Some("1");
        qs.location = self.settings_get("secure", "location_providers_allowed").is_some_and(|l| l.split(',').any(|p| p == "gps"));
        qs.bluetooth = false;
        (qs.dnd, qs.vibrate) = (self.services.ringer_mode != 2, self.services.ringer_mode == 1);
        gui::set_qs_state(qs);
    }

    /// `AudioManager` de las apps.
    pub(crate) fn volume_call(&mut self, name: &str, args: &[u32]) -> Option<Outcome> {
        if !self.mini() { return None; }
        let a = |i: usize| args.get(i).copied().unwrap_or(0) as i32;
        let show = |flags: i32| flags as u32 & SHOW_UI != 0;
        Some(match name {
            "getStreamVolume" => Outcome::ReturnInt(self.volume_now(a(1))),
            "getStreamMaxVolume" => Outcome::ReturnInt(Self::volume_max(a(1))),
            "setStreamVolume" => { self.set_volume(a(1), a(2), show(a(3))); Outcome::ReturnVoid }
            "adjustStreamVolume" => { let v = self.volume_now(a(1)); self.set_volume(a(1), v + a(2).signum(), show(a(3))); Outcome::ReturnVoid }
            "adjustVolume" | "adjustSuggestedStreamVolume" => { if a(1) != 0 { self.volume_key(a(1) > 0); } Outcome::ReturnVoid }
            "setRingerMode" => { self.set_ringer(a(1)); Outcome::ReturnVoid }
            _ => return None,
        })
    }

    /// Pone el panel encima de lo que se acaba de dibujar.
    pub(crate) fn overlay_volume(&mut self, out: FrameState) -> FrameState {
        let Some((stream, until)) = self.volume_panel.shown else { return out };
        if let FrameState::Drawn(fb) = &out { self.volume_panel.base = Some(fb.clone()); self.volume_panel.drawn = None; }
        if Instant::now() >= until {
            let base = std::mem::take(&mut self.volume_panel).base;
            return match out { FrameState::Unchanged => base.map_or(FrameState::Unchanged, FrameState::Drawn), other => other };
        }
        let view = gui::VolumeView { stream, level: self.volume_now(stream), max: Self::volume_max(stream), vibrate: stream == RING && self.services.ringer_mode == 1 };
        let Some(base) = self.volume_panel.base.clone().filter(|_| self.volume_panel.drawn != Some(view)) else { return FrameState::Unchanged };
        self.volume_panel.drawn = Some(view);
        let mut fb = gui::Framebuffer::over(&base);
        gui::mini_panels::draw_volume(&mut fb, view);
        fb.seal();
        FrameState::Drawn(Arc::new(fb))
    }

    /// Lo que enseña «Opciones del teléfono».
    pub(crate) fn power_rows(&self) -> gui::PowerRows {
        gui::PowerRows { silent: self.services.ringer_mode == 0, vibrate: self.services.ringer_mode == 1,
            airplane: self.settings_get("system", "airplane_mode_on").as_deref() == Some("1") }
    }

    /// Modo avión: aquí la única radio es el Wi-Fi, que vuelve como estaba.
    pub(crate) fn toggle_airplane(&mut self) {
        let on = !self.power_rows().airplane;
        let radio = crate::wifi::state().link != crate::wifi::Link::Off;
        self.settings_put("system", "airplane_mode_on", if on { "1" } else { "0" });
        if on {
            self.settings_put("system", "wifi_antes", if radio { "1" } else { "0" });
            crate::wifi::send(crate::wifi::Command::Enable(false));
        } else if self.settings_get("system", "wifi_antes").as_deref() != Some("0") {
            crate::wifi::send(crate::wifi::Command::Enable(true));
        }
        self.force_render = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_nivel_suena_mas_que_el_anterior() {
        assert_eq!((gain(0, 7), gain(7, 7)), (0.0, 1.0));
        assert!((1..7).all(|l| gain(l, 7) > 0.0 && gain(l, 7) < gain(l + 1, 7)));
        assert!(gain(1, 7) < 0.2, "el más bajo es bajo de verdad");
    }

    #[test]
    fn los_avisos_van_con_el_timbre() {
        assert_eq!((family(NOTICE), family(SYSTEM), family(MUSIC), family(99)), (RING, RING, MUSIC, MUSIC));
    }
}
