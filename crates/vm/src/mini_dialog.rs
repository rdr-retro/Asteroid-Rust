//! Los diálogos del Galaxy Mini. `AlertDialog` y su `AlertController` son los
//! del teléfono, con sus dibujos; aquí está lo que hay debajo de ellos:
//! `Dialog` y su ventana, que se cuelga del árbol de la actividad
//! (`dialogs17::open_window`).
use super::*;

const DIALOG: &str = "Landroid/app/Dialog;";
const ACTIVITY: &str = "Landroid/app/Activity;";
const ALERT: &str = "Landroid/app/AlertDialog;";
const WINDOW: &str = "Landroid/view/Window;";
const VIEW: &str = "Landroid/view/View;";
const GROUP: &str = "Landroid/view/ViewGroup;";
const CONTEXT: &str = "Landroid/content/Context;";
const INFLATER: &str = "Landroid/view/LayoutInflater;";
const ON_SHOW: &str = "Landroid/content/DialogInterface$OnShowListener;";
const ON_CANCEL: &str = "Landroid/content/DialogInterface$OnCancelListener;";
/// `R.layout.dialog_title`, `R.drawable.panel_background` y las vistas del marco.
const FRAME_LAYOUT: u32 = 0x0109_0024;
const PANEL: u32 = 0x0108_0235;
const TITLE: u32 = 0x0102_0016;
const CONTENT: u32 = 0x0102_0002;
const NO_TITLE: u32 = 1;
const DIALOG_THEME: u32 = 0x0103_000b;
const ALERT_THEME: u32 = 0x0103_009f;

/// Diálogos del motor que dejan paso a los del teléfono.
pub(crate) fn real(class: &str) -> bool {
    ["Alert", "Progress", "DatePicker", "TimePicker"].iter().any(|k| class.strip_prefix("Landroid/app/")
        .and_then(|c| c.strip_prefix(k)).is_some_and(|c| c.starts_with("Dialog;") || c.starts_with("Dialog$")))
        // Las ruedas de la hora y la fecha, enteras: su constructor monta las casillas.
        || ["TimePicker", "DatePicker", "NumberPicker"].iter().any(|k| class.strip_prefix("Landroid/widget/").is_some_and(|c| c.starts_with(k)))
}

pub(crate) const METHODS: [(&str, &str, &str, u32); 26] = [
    (DIALOG, "<init>", "(Landroid/content/Context;I)V", 1), (DIALOG, "<init>", "(Landroid/content/Context;)V", 1),
    (DIALOG, "<init>", "(Landroid/content/Context;ZLandroid/content/DialogInterface$OnCancelListener;)V", 4),
    (DIALOG, "getWindow", "()Landroid/view/Window;", 1), (DIALOG, "getLayoutInflater", "()Landroid/view/LayoutInflater;", 1),
    (DIALOG, "onCreate", "(Landroid/os/Bundle;)V", 4), (DIALOG, "onStart", "()V", 4), (DIALOG, "onStop", "()V", 4),
    (DIALOG, "onKeyDown", "(ILandroid/view/KeyEvent;)Z", 1), (DIALOG, "onKeyUp", "(ILandroid/view/KeyEvent;)Z", 1),
    (DIALOG, "requestWindowFeature", "(I)Z", 1), (DIALOG, "findViewById", "(I)Landroid/view/View;", 1),
    (DIALOG, "setContentView", "(I)V", 1), (DIALOG, "setContentView", "(Landroid/view/View;)V", 1),
    (DIALOG, "setContentView", "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V", 1),
    (DIALOG, "show", "()V", 1), (DIALOG, "dismiss", "()V", 1), (DIALOG, "cancel", "()V", 1), (DIALOG, "isShowing", "()Z", 1),
    (DIALOG, "setOnShowListener", "(Landroid/content/DialogInterface$OnShowListener;)V", 1),
    (WINDOW, "setType", "(I)V", 1), (WINDOW, "requestFeature", "(I)Z", 1), (WINDOW, "findViewById", "(I)Landroid/view/View;", 1),
    (WINDOW, "setContentView", "(I)V", 1), (WINDOW, "setContentView", "(Landroid/view/View;)V", 1),
    (WINDOW, "setContentView", "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V", 1),
];

impl Vm {
    pub(crate) fn mini_dialog_call(&mut self, declaring: &str, args: &[u32], sig: &str, name: &str, pc: usize) -> Result<Outcome, VmError> {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let me = a(0);
        let void = Ok(Outcome::ReturnVoid);
        if declaring == WINDOW {
            // La ventana de un diálogo habla por él; las demás, como siempre.
            let dialog = self.obj_field(me, WINDOW, "mini:dialog", DIALOG);
            if name == "setType" { if dialog != 0 { self.set_obj_field(dialog, DIALOG, "mini:type", "I", a(1)); } return void; }
            if dialog == 0 { return self.native_android_framework_fn(declaring, args, sig, name, pc); }
            let mut full = args.to_vec();
            full[0] = dialog;
            return self.mini_dialog_call(DIALOG, &full, sig, if name == "requestFeature" { "requestWindowFeature" } else { name }, pc);
        }
        if crate::env_set!("MINI_DIALOGOS") { eprintln!("diálogo #{me} {name}{sig} abierto={} hilo={}", self.window_open(me), self.on_worker()); }
        match name {
            "<init>" => {
                self.native_android_framework_fn(DIALOG, &[me, a(1)], "(Landroid/content/Context;)V", name, pc)?;
                self.set_obj_field(me, DIALOG, "mContext", CONTEXT, a(1));
                if sig.contains(";I)") { self.set_obj_field(me, DIALOG, "a2:theme", "I", a(2)); }
                if sig.contains(";ZL") {
                    self.call_instance(me, "setCancelable", "(Z)V", &[me, a(2)])?;
                    self.call_instance(me, "setOnCancelListener", &format!("({ON_CANCEL})V"), &[me, a(3)])?;
                }
                void
            }
            "getWindow" => {
                let mut w = self.obj_field(me, DIALOG, "mini:window", WINDOW);
                if w == 0 {
                    w = self.alloc_object(WINDOW)?;
                    self.set_obj_field(me, DIALOG, "mini:window", WINDOW, w);
                    self.set_obj_field(w, WINDOW, "mini:dialog", DIALOG, me);
                    let context = self.obj_field(me, DIALOG, "mContext", CONTEXT);
                    self.set_obj_field(w, WINDOW, "mContext", CONTEXT, context);
                }
                Ok(Outcome::ReturnObject(w))
            }
            "getLayoutInflater" => {
                let context = self.obj_field(me, DIALOG, "mContext", CONTEXT);
                self.call_static_sig(INFLATER, "from", &format!("({CONTEXT}){INFLATER}"), &[context])
            }
            "onKeyDown" | "onKeyUp" => Ok(Outcome::ReturnInt(0)),
            "requestWindowFeature" => {
                if a(1) == NO_TITLE { self.set_obj_field(me, DIALOG, "mini:noTitle", "Z", 1); }
                Ok(Outcome::ReturnInt(1))
            }
            "findViewById" => {
                let view = self.mini_dialog_view(me);
                if view == 0 { return Ok(Outcome::ReturnObject(0)); }
                self.call_instance(view, "findViewById", sig, &[view, a(1)])
            }
            "setContentView" => {
                let view = if sig.starts_with("(I)") { self.mini_dialog_inflate(me, a(1))? } else { a(1) };
                let class = self.object_class(me).unwrap_or(DIALOG).to_string();
                self.set_obj_field(me, &class, "dialog:contentView", VIEW, view);
                void
            }
            "setOnShowListener" => { self.set_obj_field(me, DIALOG, "mini:onShow", ON_SHOW, a(1)); void }
            "isShowing" => {
                let open = self.mini_dialog_open(me) || self.active_dialog.iter().chain(&self.hidden_dialogs).any(|d| d.handle == me);
                Ok(Outcome::ReturnInt(open as i32))
            }
            "show" => {
                // TYPE_APPLICATION_MEDIA va por detrás de la ventana: es el «Cargando…»
                // de la vista previa de un fondo, que lo tapa en cuanto dibuja.
                if self.obj_field(me, DIALOG, "mini:type", "I") == 1001 || self.mini_dialog_open(me) { return void; }
                if self.obj_field(me, DIALOG, "mini:created", "Z") == 0 {
                    self.set_obj_field(me, DIALOG, "mini:created", "Z", 1);
                    self.call_instance(me, "onCreate", "(Landroid/os/Bundle;)V", &[me, 0])?;
                }
                self.call_instance(me, "onStart", "()V", &[me])?;
                let view = self.mini_dialog_decor(me)?;
                if view == 0 { return self.native_android_framework_fn(DIALOG, args, sig, name, pc); }
                self.mini_opening.push((me, view));
                self.mini_open_dialogs();
                let l = self.obj_field(me, DIALOG, "mini:onShow", ON_SHOW);
                if l != 0 { self.call_instance(l, "onShow", "(Landroid/content/DialogInterface;)V", &[l, me])?; }
                void
            }
            // Desde otro hilo se deja dicho, como `Dialog.mDismissAction`.
            "dismiss" | "cancel" if self.on_worker() => { self.mini_closing.push((me, name == "cancel")); void }
            "dismiss" | "cancel" => {
                self.mini_opening.retain(|d| d.0 != me);
                if !self.window_open(me) { return self.native_android_framework_fn(DIALOG, args, sig, name, pc); }
                self.close_window(me, name == "cancel")?;
                void
            }
            _ => void,
        }
    }

    fn mini_dialog_open(&self, me: u32) -> bool { self.window_open(me) || self.mini_opening.iter().any(|d| d.0 == me) }

    /// Abre los que esperan, si la pantalla de delante ya está montada. La de
    /// una pestaña se monta aparte y luego se mete en la suya.
    pub(crate) fn mini_open_dialogs(&mut self) {
        let Some(top) = self.activity_stack.last().map(|r| r.handle) else { return };
        if self.mini_opening.is_empty() || self.content_view.is_none() || self.obj_field(top, ACTIVITY, "mini:parent", ACTIVITY) != 0 { return; }
        for (dialog, view) in std::mem::take(&mut self.mini_opening) {
            if !self.open_window(dialog, view) { self.log_framework("Dialog.show: sin sitio para la ventana".into()); }
        }
    }

    fn dialog_method_is_app(&self, class: &str, name: &str, sig: &str) -> bool {
        self.find_method_declaring(class, name, sig).is_some_and(|(_, m)| matches!(m.kind, crate::object::MethodKind::Code { .. }))
    }

    /// Cierra los diálogos que pidieron cerrar otros hilos.
    pub(crate) fn mini_close_dialogs(&mut self) {
        for (dialog, cancel) in std::mem::take(&mut self.mini_closing) {
            let name = if cancel { "cancel" } else { "dismiss" };
            if let Err(e) = self.call_instance(dialog, name, "()V", &[dialog]) {
                let why = self.describe_error(&e);
                self.log_framework(format!("Dialog.{name}: {why}"));
            }
        }
    }

    /// `Activity.showDialog(id)` y compañía: cada diálogo se crea una vez.
    pub(crate) fn mini_managed_dialog(&mut self, activity: u32, args: &[u32], name: &str) -> Result<Outcome, VmError> {
        let id = args.get(1).copied().unwrap_or(0);
        let class = self.object_class(activity).unwrap_or("Landroid/app/Activity;").to_string();
        let key = format!("mini:dialog:{}", id as i32);
        let mut dialog = self.obj_field(activity, &class, &key, DIALOG);
        if name == "showDialog" {
            if dialog == 0 {
                // Desde Android 2.2 la app puede usar la variante con argumentos.
                let bundled = format!("(ILandroid/os/Bundle;){DIALOG}");
                let made = if self.dialog_method_is_app(&class, "onCreateDialog", &bundled) {
                    self.call_instance(activity, "onCreateDialog", &bundled, &[activity, id, args.get(2).copied().unwrap_or(0)])?
                } else { self.call_instance(activity, "onCreateDialog", &format!("(I){DIALOG}"), &[activity, id])? };
                let Outcome::ReturnObject(h @ 1..) = made else { return Ok(Outcome::ReturnVoid) };
                dialog = h;
                self.set_obj_field(activity, &class, &key, DIALOG, dialog);
            }
            let bundled = format!("(I{DIALOG}Landroid/os/Bundle;)V");
            if self.dialog_method_is_app(&class, "onPrepareDialog", &bundled) {
                self.call_instance(activity, "onPrepareDialog", &bundled, &[activity, id, dialog, args.get(2).copied().unwrap_or(0)])?;
            } else { self.call_instance(activity, "onPrepareDialog", &format!("(I{DIALOG})V"), &[activity, id, dialog])?; }
            self.call_instance(dialog, "show", "()V", &[dialog])?;
            // `showDialog(int, Bundle)` contesta si se ha mostrado.
            return Ok(if args.len() > 2 { Outcome::ReturnInt(1) } else { Outcome::ReturnVoid });
        }
        if name == "removeDialog" { self.set_obj_field(activity, &class, &key, DIALOG, 0); }
        if dialog != 0 { self.call_instance(dialog, "dismiss", "()V", &[dialog])?; }
        Ok(Outcome::ReturnVoid)
    }

    /// Lo que la app puso en el diálogo.
    fn mini_dialog_view(&mut self, me: u32) -> u32 {
        let class = self.object_class(me).unwrap_or(DIALOG).to_string();
        self.obj_field(me, &class, "dialog:contentView", VIEW)
    }

    fn mini_dialog_inflate(&mut self, me: u32, layout: u32) -> Result<u32, VmError> {
        let Outcome::ReturnObject(inflater) = self.mini_dialog_call(DIALOG, &[me], "", "getLayoutInflater", 0)? else { return Ok(0) };
        // El marco lleva el tema del diálogo, no el de la app que lo abre.
        let own = self.obj_field(me, DIALOG, "a2:theme", "I");
        let class = self.object_class(me).unwrap_or(DIALOG).to_string();
        let theme = if own != 0 { own } else if self.class_is(&class, ALERT) { ALERT_THEME } else { DIALOG_THEME };
        if let Some(p) = self.own_resources() { p.set_theme_chain(&[theme]); }
        let made = self.call_instance(inflater, "inflate", &format!("(I{GROUP}){VIEW}"), &[inflater, layout, 0]);
        let top = self.top_activity();
        let screen = self.object_class(top).unwrap_or("").to_string();
        if let Some(p) = self.own_resources() { let back = p.activity_theme(&screen); p.set_theme_chain(back.as_slice()); }
        Ok(match made? { Outcome::ReturnObject(h) => h, _ => 0 })
    }

    /// El contenido con el marco y el título de `Theme.Dialog`. Las alertas y
    /// los diálogos de tema propio traen los suyos.
    fn mini_dialog_decor(&mut self, me: u32) -> Result<u32, VmError> {
        let class = self.object_class(me).unwrap_or(DIALOG).to_string();
        let view = self.mini_dialog_view(me);
        if view == 0 || self.class_is(&class, ALERT) { return Ok(view); }
        let ready = self.obj_field(me, DIALOG, "mini:frame", VIEW);
        if ready != 0 { return Ok(ready); }
        let theme = self.obj_field(me, DIALOG, "a2:theme", "I");
        if theme != 0 && theme != DIALOG_THEME { return Ok(view); }
        let frame = self.mini_dialog_inflate(me, FRAME_LAYOUT)?;
        if frame == 0 { return Ok(view); }
        self.set_obj_field(me, DIALOG, "mini:frame", VIEW, frame);
        self.call_instance(frame, "setBackgroundResource", "(I)V", &[frame, PANEL])?;
        let part = |vm: &mut Vm, id: u32| match vm.call_instance(frame, "findViewById", &format!("(I){VIEW}"), &[frame, id])? {
            Outcome::ReturnObject(h) => Ok::<u32, VmError>(h),
            _ => Ok(0),
        };
        let (title, content) = (part(self, TITLE)?, part(self, CONTENT)?);
        if title != 0 {
            let text = self.obj_field(me, &class, "dialog:title", "Ljava/lang/String;");
            if text == 0 || self.obj_field(me, DIALOG, "mini:noTitle", "Z") != 0 {
                self.call_instance(title, "setVisibility", "(I)V", &[title, 8])?;
            } else {
                self.call_instance(title, "setText", "(Ljava/lang/CharSequence;)V", &[title, text])?;
            }
        }
        if content != 0 { self.call_instance(content, "addView", &format!("({VIEW})V"), &[content, view])?; }
        Ok(frame)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn solo_las_alertas_son_del_telefono() {
        for c in ["Landroid/app/AlertDialog;", "Landroid/app/AlertDialog$Builder;", "Landroid/app/DatePickerDialog$OnDateSetListener;", "Landroid/app/ProgressDialog;"] {
            assert!(super::real(c), "{c}");
        }
        for c in ["Landroid/app/Dialog;", "Landroid/app/AlarmManager;", "Lapp/AlertDialog;"] { assert!(!super::real(c), "{c}"); }
    }
}
