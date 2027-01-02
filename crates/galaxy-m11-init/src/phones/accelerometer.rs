//! Acelerómetros que el núcleo enseña en `/sys` con `enable`, `delay` y
//! `value` («x y z»). Lo que sienten se lo cuenta al motor, que gira la
//! pantalla. Con ella apagada descansan.
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

pub(super) struct Sysfs {
    pub dir: &'static str,
    /// Lo que marca con un g.
    pub per_g: f32,
    /// Para cada eje de Android (derecha, arriba, hacia fuera): cuál de los
    /// tres del sensor es, y su signo.
    pub axes: [(usize, f32); 3],
}

static LIT: AtomicBool = AtomicBool::new(true);

/// La pantalla está encendida.
pub(super) fn lit(on: bool) { LIT.store(on, Relaxed); }

/// `x y z` del sensor a los ejes de Android, en m/s².
fn axes(text: &str, s: &Sysfs) -> Option<[f32; 3]> {
    let mut n = text.split_whitespace().map_while(|v| v.parse::<f32>().ok());
    let raw = [n.next()?, n.next()?, n.next()?];
    Some(s.axes.map(|(i, sign)| raw[i] * sign / s.per_g * 9.806_65))
}

pub(super) fn start(s: &'static Sysfs) {
    let dir = s.dir;
    if fs::metadata(format!("{dir}/value")).is_err() { return crate::log_sync("sensor de giro: no está"); }
    std::thread::spawn(move || {
        let put = |f: &str, v: &str| { let _ = fs::write(format!("{dir}/{f}"), v); };
        let (mut on, mut first) = (false, true);
        loop {
            let want = LIT.load(Relaxed);
            if want != on { put("enable", if want { "1" } else { "0" }); if want { put("delay", "60"); } on = want; }
            if !on { std::thread::sleep(Duration::from_millis(300)); continue; }
            std::thread::sleep(Duration::from_millis(80));
            // Recién encendido da ceros.
            let Some(a) = fs::read_to_string(format!("{dir}/value")).ok().as_deref().and_then(|t| axes(t, s)).filter(|a| a.iter().any(|v| *v != 0.0)) else { continue };
            if std::mem::take(&mut first) { crate::log_sync(&format!("sensor de giro: {a:.1?} m/s²")); }
            asteroid_vm::mini_sensors::felt(a);
        }
    });
}

#[cfg(test)]
mod tests {
    const BOSCH: super::Sysfs = super::Sysfs { dir: "", per_g: 256.0, axes: [(0, 1.0), (1, -1.0), (2, -1.0)] };

    #[test]
    fn encima_de_la_mesa_la_gravedad_va_hacia_fuera() {
        let a = super::axes("-1 -6 -253\n", &BOSCH).unwrap();
        assert!(a[2] > 9.0 && a[0].abs() < 1.0 && a[1].abs() < 1.0);
        assert!(super::axes("x = 1", &BOSCH).is_none());
    }
}
