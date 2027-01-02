//! El acelerómetro: gira la pantalla como Android 2.2 y se lo da a las apps
//! (`SensorManager`, `OrientationEventListener`).
use super::*;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub(crate) const LISTENER: &str = "Landroid/view/OrientationEventListener;";
pub(crate) const MANAGER: &str = "Landroid/hardware/SensorManager;";
const SENSOR: &str = "Landroid/hardware/Sensor;";
const EVENT: &str = "Landroid/hardware/SensorEvent;";
const EDIT: &str = "Landroid/widget/EditText;";
pub(crate) const METHODS: [(&str, &str, &str, u32); 7] = [
    (LISTENER, "enable", "()V", 1), (LISTENER, "disable", "()V", 1), (LISTENER, "canDetectOrientation", "()Z", 1),
    (MANAGER, "registerListener", "(Landroid/hardware/SensorEventListener;Landroid/hardware/Sensor;ILandroid/os/Handler;)Z", 1),
    (MANAGER, "registerListener", "(Landroid/hardware/SensorEventListener;Landroid/hardware/Sensor;I)Z", 1),
    (MANAGER, "getDefaultSensor", "(I)Landroid/hardware/Sensor;", 1), (MANAGER, "getSensors", "()I", 1),
];
/// `ActivityInfo.CONFIG_ORIENTATION`.
const ORIENTATION: i32 = 0x80;
/// Lo que tiene que durar una postura para que gire.
const SETTLE: Duration = Duration::from_millis(350);

static FELT: Mutex<Option<[f32; 3]>> = Mutex::new(None);
/// `Surface.ROTATION_*` de ahora, para quien lleva el panel y el dedo.
static TURN: AtomicU8 = AtomicU8::new(0);

/// Lo que siente el teléfono, en m/s² y con los ejes de Android.
pub fn felt(a: [f32; 3]) { *FELT.lock().unwrap_or_else(|e| e.into_inner()) = Some(a); }
fn now() -> Option<[f32; 3]> { *FELT.lock().unwrap_or_else(|e| e.into_inner()) }
/// Cuartos de vuelta de la imagen: 0, 1 (el lado izquierdo abajo) o 3.
pub fn turn() -> u8 { TURN.load(Relaxed) }

/// Grados que está girado el teléfono, en el sentido del reloj; `None` si está tumbado.
fn degrees(a: [f32; 3]) -> Option<i32> {
    let [x, y, z] = a.map(|v| -v);
    if (x * x + y * y) * 4.0 < z * z { return None; }
    Some((90 - (-y).atan2(x).to_degrees().round() as i32).rem_euclid(360))
}

/// La postura que toca con esos grados. Cuesta más salir de una que quedarse.
fn posture(now: u8, d: i32) -> u8 {
    match d {
        240..=300 => 1,
        60..=120 => 3,
        0..=30 | 330..=359 => 0,
        _ => now,
    }
}

#[derive(Default)]
pub(crate) struct Sensors {
    /// Lo último que se dio por bueno, y lo que empieza a parecer.
    held: u8,
    seems: Option<(u8, Instant)>,
    /// Escuchan el acelerómetro: objeto, app y cada cuánto.
    listeners: Vec<(u32, String, Duration, Instant)>,
    /// `OrientationEventListener` activos: objeto, app y lo último dicho.
    watchers: Vec<(u32, String, i32)>,
}
impl Sensors { pub(crate) fn roots(&self) -> impl Iterator<Item = u32> + '_ { self.listeners.iter().map(|l| l.0).chain(self.watchers.iter().map(|w| w.0)) } }

impl Vm {
    /// Cuartos de vuelta que pide una actividad con esta orientación.
    pub(crate) fn mini_turn_for(&self, asked: i32) -> u8 {
        match asked {
            0 | 6 | 8 | 11 => 1,
            // Sin decir nada, o la que el usuario quiera: según el sensor.
            -1 | 2 if self.settings_get("system", "accelerometer_rotation").as_deref() == Some("1") => self.mini.sensors.held,
            4 | 10 => self.mini.sensors.held,
            _ => 0,
        }
    }

    pub(crate) fn mini_turned(&mut self, turn: u8) { TURN.store(turn, Relaxed); }

    pub(crate) fn mini_sensor_call(&mut self, declaring: &str, args: &[u32], name: &str) -> Result<Outcome, VmError> {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let here = now().is_some();
        let package = self.package_name.clone().unwrap_or_default();
        Ok(match (declaring == LISTENER, name) {
            (true, "enable") => { if here && !self.mini.sensors.watchers.iter().any(|w| w.0 == a(0)) { self.mini.sensors.watchers.push((a(0), package, -2)); } Outcome::ReturnVoid }
            (true, "disable") => { self.mini.sensors.watchers.retain(|w| w.0 != a(0)); Outcome::ReturnVoid }
            (true, _) => Outcome::ReturnInt(here as i32),
            (_, "getSensors") => Outcome::ReturnInt(if here { 2 } else { 0 }),
            (_, "getDefaultSensor") => Outcome::ReturnObject(if here && a(1) == 1 { self.mini_sensor()? } else { 0 }),
            (_, "getSensorList") => {
                let list = self.alloc_object("Ljava/util/ArrayList;")?;
                if here && matches!(a(1) as i32, 1 | -1) { let s = self.mini_sensor()?; self.call_instance(list, "add", "(Ljava/lang/Object;)Z", &[list, s])?; }
                Outcome::ReturnObject(list)
            }
            (_, "registerListener") => {
                if !here || a(1) == 0 || a(2) == 0 { return Ok(Outcome::ReturnInt(0)); }
                // SENSOR_DELAY_FASTEST, GAME, UI y NORMAL.
                let every = Duration::from_millis(match a(3) { 0 | 1 => 20, 2 => 60, _ => 200 });
                self.mini.sensors.listeners.retain(|l| l.0 != a(1));
                self.mini.sensors.listeners.push((a(1), package, every, Instant::now()));
                Outcome::ReturnInt(1)
            }
            (_, "unregisterListener") => { self.mini.sensors.listeners.retain(|l| l.0 != a(1)); Outcome::ReturnVoid }
            _ => Outcome::ReturnVoid,
        })
    }

    fn mini_sensor(&mut self) -> Result<u32, VmError> {
        let s = self.alloc_object(SENSOR)?;
        let (name, vendor) = (self.alloc_string("Acelerómetro"), self.alloc_string("ASTEROID"));
        for (field, v) in [("mName", name), ("mVendor", vendor)] { self.set_obj_field(s, SENSOR, field, "Ljava/lang/String;", v); }
        for (field, v) in [("mType", 1), ("mVersion", 1), ("mHandle", 1)] { self.set_obj_field(s, SENSOR, field, "I", v); }
        for (field, v) in [("mMaxRange", 19.6f32), ("mResolution", 0.038), ("mPower", 0.2)] { self.set_obj_field(s, SENSOR, field, "F", v.to_bits()); }
        Ok(s)
    }

    /// En cada vuelta: reparte lo que siente el teléfono y gira si toca.
    pub(crate) fn mini_sensor_tick(&mut self) {
        let Some(a) = now() else { return };
        let way = degrees(a);
        if let Some(d) = way {
            let s = &mut self.mini.sensors;
            let p = posture(s.held, d);
            if p == s.held { s.seems = None; }
            else if let Some((_, since)) = s.seems.filter(|x| x.0 == p) { if since.elapsed() >= SETTLE { (s.held, s.seems) = (p, None); } }
            else { s.seems = Some((p, Instant::now())); }
        }
        let degrees = way.unwrap_or(-1);
        let told: Vec<(u32, String)> = self.mini.sensors.watchers.iter_mut().filter(|w| w.2 != degrees).map(|w| { w.2 = degrees; (w.0, w.1.clone()) }).collect();
        for (h, package) in told {
            let r = self.as_package(&package, |vm| vm.call_instance(h, "onOrientationChanged", "(I)V", &[h, degrees as u32]));
            if let Err(e) = r { let why = self.describe_error(&e); self.log_framework(format!("onOrientationChanged: {why}")); }
        }
        let t = Instant::now();
        let due: Vec<(u32, String)> = self.mini.sensors.listeners.iter_mut().filter(|l| t >= l.3).map(|l| { l.3 = t + l.2; (l.0, l.1.clone()) }).collect();
        for (h, package) in due {
            let roots = self.local_roots.len();
            let r = self.as_package(&package, |vm| -> Result<(), VmError> {
                let e = vm.alloc_object(EVENT)?;
                vm.local_roots.push(e);
                let values = vm.alloc_array("[F", 3)?;
                for (i, v) in a.iter().enumerate() { vm.array_set_at(values, i, u64::from(v.to_bits()))?; }
                vm.set_obj_field(e, EVENT, "values", "[F", values);
                vm.set_obj_field(e, EVENT, "accuracy", "I", 3);
                let s = vm.mini_sensor()?;
                vm.set_obj_field(e, EVENT, "sensor", SENSOR, s);
                vm.call_instance(h, "onSensorChanged", "(Landroid/hardware/SensorEvent;)V", &[h, e]).map(|_| ())
            });
            self.local_roots.truncate(roots);
            if let Err(e) = r { let why = self.describe_error(&e); self.log_framework(format!("onSensorChanged: {why}")); self.mini.sensors.listeners.retain(|l| l.0 != h); }
        }
    }

    /// La pantalla ha girado con una actividad ya en marcha: si sabe llevarlo,
    /// se le dice; si no, se rehace con los recursos de la otra forma.
    pub(crate) fn mini_activity_turned(&mut self) {
        let Some((act, changes)) = self.activity_stack.last().map(|r| (r.handle, self.activity_changes(&r.package, &r.descriptor))) else { return };
        if changes & ORIENTATION != 0 {
            let told = self.call_instance(act, "getResources", "()Landroid/content/res/Resources;", &[act]).and_then(|r| {
                let Outcome::ReturnObject(r) = r else { return Ok(Outcome::ReturnVoid) };
                let Outcome::ReturnObject(c) = self.call_instance(r, "getConfiguration", "()Landroid/content/res/Configuration;", &[r])? else { return Ok(Outcome::ReturnVoid) };
                self.call_instance(act, "onConfigurationChanged", "(Landroid/content/res/Configuration;)V", &[act, c])
            });
            if let Err(e) = told { let why = self.describe_error(&e); self.log_framework(format!("onConfigurationChanged: {why}")); }
            return;
        }
        // Lo escrito vuelve a su sitio, como hace Android con cada vista.
        fn fields(vm: &Vm, n: &gui::ViewNode, out: &mut Vec<(u32, String)>) {
            if n.id != 0 && vm.class_is(&n.class, EDIT) { out.push((n.id as u32, n.text.clone())); }
            for c in &n.children { fields(vm, c, out); }
        }
        let mut kept = Vec::new();
        if let Some(root) = self.content_view.as_ref() { fields(self, root, &mut kept); }
        self.recreate_top();
        let Some(act) = self.activity_stack.last().map(|r| r.handle) else { return };
        for (id, text) in kept.into_iter().filter(|k| !k.1.is_empty()) {
            let text = self.alloc_string(&text);
            if let Ok(Outcome::ReturnObject(v)) = self.call_instance(act, "findViewById", "(I)Landroid/view/View;", &[act, id]) {
                if v != 0 { let _ = self.call_instance(v, "setText", "(Ljava/lang/CharSequence;)V", &[v, text]); }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_grados_son_los_de_android() {
        assert_eq!(degrees([0.0, 9.8, 0.0]), Some(0));
        assert_eq!(degrees([9.8, 0.0, 0.0]), Some(270), "el lado izquierdo arriba o abajo");
        assert_eq!(degrees([-9.8, 0.0, 0.0]), Some(90));
        assert_eq!(degrees([0.1, 0.2, 9.8]), None, "encima de la mesa no dice nada");
    }

    #[test]
    fn gira_con_holgura() {
        assert_eq!((posture(0, 270), posture(0, 90), posture(1, 315), posture(1, 340), posture(0, 45), posture(0, 180)), (1, 3, 1, 0, 0, 0));
    }
}
