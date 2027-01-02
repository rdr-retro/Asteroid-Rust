//! Batería y cargador como en el Galaxy Mini: al enchufar, su sonido (o un
//! toque de vibración sin él) y, al quedar poca, el diálogo de Android 2.2
//! con sus propias piezas (`StatusBarPolicy.showLowBatteryWarning`).
use super::*;

/// `config_lowBatteryWarningLevel`.
const LOW: u8 = 15;
const BUILDER: &str = "Landroid/app/AlertDialog$Builder;";
const LAYOUT: u32 = 0x0109_001c; // layout/battery_low
const PERCENT: u32 = 0x0102_017d;
const ICON: u32 = 0x0108_0027; // ic_dialog_alert

#[derive(Default)]
pub(crate) struct Battery {
    /// Falta por salir el aviso, y el que está puesto.
    due: bool,
    dialog: u32,
    buzz: bool,
}

/// ¿Toca avisar? Al bajar del límite, o si se desenchufa ya por debajo.
fn warns(old: gui::StatusBarState, new: gui::StatusBarState, known: bool) -> bool {
    !new.battery_unknown && !new.charging && new.battery_percent <= LOW && (!known || old.charging || old.battery_percent > LOW)
}

impl Vm {
    /// Cambia la batería o el cargador. `known`: ya se sabía cómo estaba.
    pub(crate) fn mini_power(&mut self, old: gui::StatusBarState, known: bool) {
        let new = self.status_state;
        if known && new.charging && !new.battery_unknown && !old.charging {
            self.mini.battery.buzz = self.services.ringer_mode == 1;
            // No es un toque: suena aunque esos estén quitados en Ajustes.
            if let Some(pcm) = self.mini.charger.clone().filter(|_| self.services.ringer_mode == 2) { sound::effect(&pcm); self.log_framework("sonido: Charger_Connection".into()); }
        }
        if warns(old, new, known) { self.mini.battery.due = true; }
        if new.charging { self.mini.battery.due = false; }
    }

    /// El equipo tiene que dar un toque de vibración.
    pub fn take_buzz(&mut self) -> bool { std::mem::take(&mut self.mini.battery.buzz) }

    pub(crate) fn mini_battery_root(&self) -> u32 { self.mini.battery.dialog }

    pub(crate) fn mini_battery_tick(&mut self) {
        if self.status_state.charging && self.mini.battery.dialog != 0 {
            let d = std::mem::take(&mut self.mini.battery.dialog);
            let _ = self.call_instance(d, "dismiss", "()V", &[d]);
        }
        // Con el bloqueo puesto, Android no lo enseña: espera.
        if !self.mini.battery.due || self.is_locked() { return; }
        let Some((act, package)) = self.activity_stack.last().map(|r| (r.handle, r.package.clone())) else { return };
        self.mini.battery.due = false;
        match self.as_package(&package, |vm| vm.mini_low_battery(act)) {
            Ok(d) => self.mini.battery.dialog = d,
            Err(e) => { let why = self.describe_error(&e); self.log_framework(format!("aviso de batería: {why}")); }
        }
    }

    fn mini_low_battery(&mut self, context: u32) -> Result<u32, VmError> {
        let object = |r: Outcome| if let Outcome::ReturnObject(h) = r { h } else { 0 };
        let view = object(self.call_static_sig("Landroid/view/View;", "inflate", "(Landroid/content/Context;ILandroid/view/ViewGroup;)Landroid/view/View;", &[context, LAYOUT, 0])?);
        let roots = self.local_roots.len();
        self.local_roots.push(view);
        let made = (|| {
            let text = self.alloc_string(&format!("queda {}% o menos.", self.status_state.battery_percent));
            let line = object(self.call_instance(view, "findViewById", "(I)Landroid/view/View;", &[view, PERCENT])?);
            if line != 0 { self.call_instance(line, "setText", "(Ljava/lang/CharSequence;)V", &[line, text])?; }
            let b = self.alloc_object(BUILDER)?;
            self.local_roots.push(b);
            self.call_instance(b, "<init>", "(Landroid/content/Context;)V", &[b, context])?;
            let same = |args: &str| format!("({args}){BUILDER}");
            let (title, ok) = (self.alloc_string("Conecte el cargador"), self.alloc_string("Aceptar"));
            self.call_instance(b, "setTitle", &same("Ljava/lang/CharSequence;"), &[b, title])?;
            self.call_instance(b, "setIcon", &same("I"), &[b, ICON])?;
            self.call_instance(b, "setView", &same("Landroid/view/View;"), &[b, view])?;
            self.call_instance(b, "setPositiveButton", &same("Ljava/lang/CharSequence;Landroid/content/DialogInterface$OnClickListener;"), &[b, ok, 0])?;
            self.call_instance(b, "show", "()Landroid/app/AlertDialog;", &[b]).map(object)
        })();
        self.local_roots.truncate(roots);
        made
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avisa_una_vez_al_bajar_y_no_enchufado() {
        let s = |battery_percent, charging| gui::StatusBarState { battery_percent, charging, battery_unknown: false, ..Default::default() };
        assert!(warns(s(16, false), s(15, false), true));
        assert!(!warns(s(15, false), s(14, false), true));
        assert!(!warns(s(16, true), s(15, true), true));
        assert!(warns(s(10, true), s(10, false), true), "desenchufar con poca avisa");
        assert!(warns(s(0, false), s(9, false), false), "encender con poca avisa");
    }
}
