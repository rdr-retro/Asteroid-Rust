//! Depuración USB: la casilla de Ajustes → Aplicaciones → Desarrollo manda, y
//! mientras hay un ordenador al otro lado del cable lo dice la barra.
use super::*;

const SETTINGS: &str = "com.android.settings";
const TAG: &str = "asteroid:adb";
/// `adb_active_notification_title`.
const ID: i32 = 0x0104_00d3;

impl Vm {
    /// ¿La ha activado el usuario? De fábrica, no.
    pub fn usb_debugging(&self) -> bool { self.settings_get("secure", "adb_enabled").as_deref() == Some("1") }

    /// Un ordenador ve el teléfono por el cable, o deja de verlo.
    pub fn usb_host(&mut self, connected: bool) { self.mini.usb_host = connected; }

    pub(crate) fn mini_usb_tick(&mut self) {
        let want = self.mini.usb_host && self.usb_debugging();
        let shown = self.notifications.iter().any(|n| n.tag == TAG);
        if want == shown { return; }
        self.notifications.retain(|n| n.tag != TAG);
        if want {
            let open = self.as_package(SETTINGS, |vm| vm.mini_usb_settings()).unwrap_or(0);
            let text = |s: &str| s.to_string();
            self.notifications.push(PostedNotification {
                tag: text(TAG), id: ID, package: text(SETTINGS), content_intent: open, delete_intent: 0,
                // FLAG_ONGOING_EVENT: no se quita con «Borrar».
                flags: 2,
                item: gui::NotificationItem { icon: gui::mini::art("stat_sys_adb"), app_label: text("Ajustes"), title: text("Depuración USB conectada"), text: text("Seleccione para desactivar la depuración USB"),
                    ticker: text("Depuración USB conectada"), when_label: String::new(), ongoing: true },
            });
        }
        self.force_render = true;
        self.log_framework(format!("depuración USB: {}", if want { "conectada" } else { "sin aviso" }));
    }

    /// Un toque en el aviso lleva a la casilla.
    fn mini_usb_settings(&mut self) -> Result<u32, VmError> {
        const INTENT: &str = "Landroid/content/Intent;";
        let roots = self.local_roots.len();
        let intent = self.alloc_object(INTENT)?;
        self.local_roots.push(intent);
        let made = (|| {
            let action = self.alloc_string("android.settings.APPLICATION_DEVELOPMENT_SETTINGS");
            self.call_instance(intent, "<init>", "(Ljava/lang/String;)V", &[intent, action])?;
            let context = self.ensure_application(SETTINGS)?;
            self.call_static_sig("Landroid/app/PendingIntent;", "getActivity", "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;", &[context, 0, intent, 0])
        })();
        self.local_roots.truncate(roots);
        Ok(if let Outcome::ReturnObject(h) = made? { h } else { 0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_avisa_con_cable_y_activada() {
        let mut vm = Vm::empty();
        let n = |vm: &Vm| vm.notifications.iter().filter(|n| n.tag == TAG).count();
        vm.usb_host(true);
        vm.mini_usb_tick();
        assert_eq!(n(&vm), 0, "de fábrica va apagada");
        assert!(!vm.usb_debugging());
    }
}
