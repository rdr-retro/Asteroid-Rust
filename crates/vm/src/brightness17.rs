//! Brillo de la pantalla: una sola verdad para la cortina, Ajustes y el
//! encendido del panel. El nivel (`Settings.System.screen_brightness`, 1..=255)
//! va a la luz del panel; donde no la hay (escritorio) se oscurece la imagen.

use crate::{gui, Vm};
use std::path::PathBuf;

/// Por debajo, algunos paneles se apagan y no se vería la barra para subirlo.
pub const LOWEST: u8 = 4;
const KEY: &str = "screen_brightness";

/// El panel es nuestro (somos el sistema del teléfono). En el escritorio no:
/// la luz de esa pantalla es de su dueño y solo se oscurece nuestra imagen.
static OURS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Luces de panel del núcleo: `backlight` o, como en el Galaxy M11, un `led`.
pub fn backlights() -> Vec<PathBuf> {
    ["/sys/class/backlight", "/sys/class/leds"].iter().flat_map(|base| {
        std::fs::read_dir(base).into_iter().flatten().flatten().filter(|e| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            base.ends_with("backlight") || name.contains("backlight") || name.contains("lcd")
        }).map(|e| e.path())
    }).filter(|p| p.join("brightness").exists()).collect()
}

fn number(p: PathBuf) -> Option<u32> {
    std::fs::read_to_string(p).ok()?.trim().parse().ok()
}

/// Pone la luz del panel al nivel elegido (al encender la pantalla). Solo lo
/// llama el sistema del teléfono; desde entonces el brillo mueve esa luz.
pub fn light_panel() {
    OURS.store(true, std::sync::atomic::Ordering::Relaxed);
    for p in backlights() { write(&p, gui::qs_state().brightness); }
}

fn write(p: &std::path::Path, level: u8) -> bool {
    let max = number(p.join("max_brightness")).unwrap_or(255);
    std::fs::write(p.join("brightness"), (level as u32 * max / 255).max(1).to_string()).is_ok()
}

/// El ojo distingue mucho mejor los niveles bajos: la barra va al cuadrado.
pub fn level_at(position: u8) -> u8 {
    let f = position as f32 / 255.0;
    (LOWEST as f32 + (255 - LOWEST) as f32 * f * f).round() as u8
}

/// Sitio de la barra (0..=1) para un nivel.
pub fn position_of(level: u8) -> f32 {
    (level.saturating_sub(LOWEST) as f32 / (255 - LOWEST) as f32).sqrt()
}

/// Lo que `BrightnessInfo` dice de un nivel: Android pasa esa luz por la curva
/// HLG (ITU-R BT.2100) para sacar el tanto por ciento; así sale el de la barra.
pub fn linear(level: u8) -> f32 {
    let p = position_of(level);
    (if p <= 0.5 { (p / 0.5).powi(2) } else { ((p - 0.559_910_7) / 0.178_832_77).exp() + 0.284_668_92 }) / 12.0
}

impl Vm {
    pub(crate) fn load_brightness(&mut self) {
        let level = self.settings_get("system", KEY).and_then(|v| v.trim().parse::<i32>().ok());
        if let Some(level) = level { self.show_brightness(level); }
    }

    /// Aplica un nivel sin guardarlo.
    pub(crate) fn show_brightness(&mut self, level: i32) {
        let mut qs = gui::qs_state();
        qs.brightness = level.clamp(LOWEST as i32, 255) as u8;
        // Con la pantalla apagada (luz a 0) no se toca: la pondrá `light_panel`.
        let lights = if OURS.load(std::sync::atomic::Ordering::Relaxed) { backlights() } else { Vec::new() };
        qs.hw_backlight = lights.iter().fold(false, |ok, p| {
            (number(p.join("brightness")) == Some(0) || write(p, qs.brightness)) || ok
        });
        if qs != gui::qs_state() {
            gui::set_qs_state(qs);
            self.force_render = true;
        }
    }

    /// Dedo sobre la barra de brillo (0 baja, 1 se mueve, 2 se levanta).
    /// `true` si el gesto es suyo; una vez cogida sigue al dedo aunque se salga.
    pub fn brightness_touch(&mut self, phase: u8, x: i32, y: i32) -> bool {
        gui::set_density(self.density);
        let count = self.notifications.len();
        if phase == 0 {
            self.brightness_held = self.status_bar && self.shade_open && !self.is_locked()
                && matches!(gui::shade_hit(x, y, self.last_render_width, count), Some(gui::ShadeHit::Brightness(_)));
        }
        if !self.brightness_held { return false; }
        // El levantar puede venir sin sitio: vale el último.
        if phase < 2 {
            let b = gui::shade_layout(self.last_render_width, count).brightness;
            self.show_brightness(level_at(gui::brightness_position(b, x)) as i32);
        } else {
            self.brightness_held = false;
            let level = gui::qs_state().brightness.to_string();
            self.settings_put("system", KEY, &level);
            self.brightness_changed();
        }
        true
    }

    /// Avisa a quien enseña el brillo (la página de Ajustes que hay debajo).
    pub(crate) fn brightness_changed(&mut self) {
        for l in self.display_listeners.clone() {
            let told = self.run_as_owner(&[l], |vm| vm.call_instance(l, "onDisplayChanged", "(I)V", &[l, 0]));
            if let Err(e) = told {
                let e = self.describe_vm_error(&e);
                self.log_framework(format!("onDisplayChanged falló: {e}"));
            }
        }
    }

    /// «Brillo» en Ajustes pide la barra del sistema: es la de la cortina.
    pub(crate) fn brightness_dialog(&mut self, intent: u32) -> bool {
        let action = self.obj_field(intent, "Landroid/content/Intent;", "mAction", "Ljava/lang/String;");
        let asked = self.string_value(action) == Some("com.android.intent.action.SHOW_BRIGHTNESS_DIALOG");
        if asked && self.status_bar { self.set_shade_open(true); }
        asked && self.status_bar
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_covers_every_level_and_comes_back_to_the_same_place() {
        assert_eq!((level_at(0), level_at(255)), (LOWEST, 255));
        for p in 0..255u8 {
            assert!(level_at(p) <= level_at(p + 1));
            // El tirador se dibuja donde está el dedo (los niveles son enteros).
            assert!((position_of(level_at(p)) - p as f32 / 255.0).abs() < 0.05, "{p}");
        }
    }

    #[test]
    fn settings_reads_the_same_percentage_as_the_bar() {
        // La cuenta de Ajustes: HLG de la luz normalizada.
        let gamma = |v: f32| { let v = v * 12.0; if v <= 1.0 { v.sqrt() * 0.5 } else { 0.178_832_77 * (v - 0.284_668_92).ln() + 0.559_910_7 } };
        for level in LOWEST..=255 { assert!((gamma(linear(level)) - position_of(level)).abs() < 0.01, "{level}"); }
    }

    #[test]
    fn the_finger_drags_the_bar_and_the_level_is_saved() {
        let dir = std::env::temp_dir().join(format!("a2r-brillo-{}", std::process::id()));
        let mut vm = Vm::empty();
        vm.set_data_dir(dir.clone());
        vm.set_status_bar(true);
        vm.last_render_width = 720;
        gui::set_density(vm.density);
        let b = gui::shade_layout(720, 0).brightness;
        let y = b.1 + b.3 / 2;
        assert!(!vm.brightness_touch(0, b.0 + 5, y), "cortina cerrada");
        vm.set_shade_open(true);
        assert!(vm.brightness_touch(0, b.0 + b.2 / 2, y));
        // Se sale de la barra por abajo y por la izquierda: sigue siendo suya.
        assert!(vm.brightness_touch(1, b.0 - 40, y + 300));
        assert!(vm.brightness_touch(2, 0, 0));
        assert_eq!(vm.settings_get("system", KEY), Some(LOWEST.to_string()));
        assert!(!vm.brightness_touch(1, b.0 + 5, y), "ya soltada");
        assert!(vm.settings_put("system", KEY, "200"));
        assert_eq!(gui::qs_state().brightness, 200, "lo que escribe Ajustes se aplica");
        vm.show_brightness(255);
        let _ = std::fs::remove_dir_all(dir);
    }
}
