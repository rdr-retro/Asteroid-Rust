//! Velocidad del procesador: con la pantalla encendida, al máximo; apagada, la
//! decide el gobernador del núcleo según el trabajo.
//!
//! Medido en el M11: el cargador lo deja en `performance` a 1,8 GHz. Dibujar
//! es a ráfagas y uno que sube poco a poco llega tarde a cada imagen. El límite
//! por temperatura (`scaling_max_freq`) es del núcleo y no se toca.
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub struct Cpu { policies: Vec<PathBuf>, awake: Option<bool>, rush: Rush }

/// Cuánto dura el empujón tras lo último que lo pidió.
const HOLD: Duration = Duration::from_millis(1500);
/// Grados a los que se deja de empujar y a los que se vuelve.
const HOT: i64 = 78;
const COOL: i64 = 70;

/// Cuándo ir a tope: al tocar y mientras algo se mueve. Un gobernador que sube
/// según la carga llega tarde a dibujar, que son ráfagas cortas: el M7 se
/// quedaba a 384 MHz de 1728 (medido el 2027-01-01).
#[derive(Default)]
struct Rush { until: Option<Instant>, on: bool, hot: bool, looked: Option<Instant>, drawn: Option<Instant>, streak: u32 }

impl Rush {
    fn ask(&mut self, now: Instant) { self.until = Some(now + HOLD); }
    /// Un fotograma suelto (el reloj) no cuenta; varios seguidos, sí.
    fn drew(&mut self, now: Instant) {
        self.streak = if self.drawn.is_some_and(|t| now.duration_since(t) < Duration::from_millis(400)) { self.streak + 1 } else { 0 };
        self.drawn = Some(now);
        if self.streak >= 2 { self.ask(now); }
    }
    /// Qué toca ahora; `None` si sigue igual.
    fn step(&mut self, now: Instant, heat: impl Fn() -> Option<i64>) -> Option<bool> {
        if self.looked.is_none_or(|t| now.duration_since(t) > Duration::from_secs(2)) {
            self.looked = Some(now);
            if let Some(t) = heat() { self.hot = if self.hot { t > COOL } else { t >= HOT }; }
        }
        let want = !self.hot && self.until.is_some_and(|t| now < t);
        (want != self.on).then(|| { self.on = want; want })
    }
}

/// Lo más caliente del chip, en grados.
fn heat() -> Option<i64> {
    std::fs::read_dir("/sys/class/thermal").into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| read(p.join("type")).starts_with("tsens"))
        .filter_map(|p| read(p.join("temp")).parse::<i64>().ok()).map(|t| if t > 1000 { t / 1000 } else { t }).filter(|t| (1..130).contains(t)).max()
}

fn read(path: PathBuf) -> String { std::fs::read_to_string(path).map(|s| s.trim().to_string()).unwrap_or_default() }

/// El mejor gobernador que haya para la pantalla encendida o apagada.
fn pick_governor(available: &str, awake: bool) -> Option<&'static str> {
    let rising = ["schedutil", "interactive", "ondemand", "conservative"];
    // El M7 se queda sin el programa de HTC que vigila la temperatura: a tope
    // fijo se calentaría.
    let order = if cfg!(feature = "m7") { vec!["ondemand", "interactive", "conservative"] }
        else if awake { ["performance"].into_iter().chain(rising).collect::<Vec<_>>() } else { rising.to_vec() };
    order.into_iter().find(|g| available.split_whitespace().any(|a| a == *g))
}

impl Cpu {
    /// Enciende los núcleos, lo pone para la pantalla encendida y lo cuenta.
    pub fn start(root: &Path, log: &dyn Fn(&str)) -> Cpu {
        for i in 1..16 {
            let online = root.join(format!("cpu{i}/online"));
            if online.exists() && read(online.clone()) == "0" {
                let done = std::fs::write(&online, "1");
                log(&format!("cpu{i} estaba apagado: {}", if done.is_ok() { "encendido" } else { "no se deja encender" }));
            }
        }
        // `policyN` en núcleos nuevos; si no, la carpeta de cada procesador.
        let mut policies: Vec<PathBuf> = std::fs::read_dir(root.join("cpufreq")).into_iter().flatten().flatten()
            .map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("policy"))).collect();
        if policies.is_empty() { policies = (0..16).map(|i| root.join(format!("cpu{i}/cpufreq"))).filter(|p| p.exists()).collect(); }
        policies.sort();
        for dir in &policies {
            let get = |name: &str| read(dir.join(name));
            log(&format!(
                "{}: gobernador {} (hay: {}), {}-{} kHz de {}-{}, ahora {}",
                dir.display(), get("scaling_governor"), get("scaling_available_governors"), get("scaling_min_freq"),
                get("scaling_max_freq"), get("cpuinfo_min_freq"), get("cpuinfo_max_freq"), get("scaling_cur_freq"),
            ));
        }
        if policies.is_empty() { log("procesador: el núcleo no deja ver ni cambiar su velocidad"); }
        let mut cpu = Cpu { policies, awake: None, rush: Rush::default() };
        cpu.screen(true);
        cpu
    }

    /// Alguien toca la pantalla, o hay trabajo que se está esperando.
    pub fn hurry(&mut self) { self.rush.ask(Instant::now()); }
    /// Ha salido una imagen nueva.
    pub fn drew(&mut self) { self.rush.drew(Instant::now()); }
    /// En cada vuelta. Solo escribe cuando cambia.
    pub fn step(&mut self) {
        if !cfg!(feature = "m7") { return; }
        let on = self.awake == Some(true);
        if !on { self.rush.until = None; }
        let Some(rush) = self.rush.step(Instant::now(), heat) else { return };
        for dir in &self.policies { let _ = std::fs::write(dir.join("scaling_min_freq"), read(dir.join(if rush { "scaling_max_freq" } else { "cpuinfo_min_freq" }))); }
    }

    /// La pantalla se enciende o se apaga.
    pub fn screen(&mut self, on: bool) {
        if self.awake.replace(on) == Some(on) { return; }
        for dir in &self.policies {
            if let Some(best) = pick_governor(&read(dir.join("scaling_available_governors")), on) {
                let _ = std::fs::write(dir.join("scaling_governor"), best);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tope_al_tocar_y_mientras_se_mueve() {
        let (mut r, t) = (Rush::default(), Instant::now());
        let ms = |n| t + Duration::from_millis(n);
        let cold = || Some(40);
        assert_eq!(r.step(t, cold), None);
        r.ask(t);
        assert_eq!(r.step(ms(1), cold), Some(true));
        assert_eq!(r.step(ms(900), cold), None);
        assert_eq!(r.step(ms(1600), cold), Some(false));
        // El reloj, una imagen por segundo: no.
        for k in 2..6 { r.drew(ms(k * 1000)); assert_eq!(r.step(ms(k * 1000), cold), None); }
        for k in 0..4 { r.drew(ms(7000 + k * 30)); }
        assert_eq!(r.step(ms(7100), cold), Some(true));
        // Caliente, no; y no vuelve hasta enfriarse de verdad.
        r.ask(ms(9000));
        assert_eq!(r.step(ms(9500), || Some(80)), Some(false));
        r.ask(ms(12000));
        assert_eq!(r.step(ms(12000), || Some(74)), None);
        assert_eq!(r.step(ms(14500), || Some(60)), None);
        r.ask(ms(14600));
        assert_eq!(r.step(ms(14600), cold), Some(true));
    }

    #[cfg(not(feature = "m7"))]
    #[test]
    fn a_tope_encendida_y_tranquilo_apagada() {
        let root = std::env::temp_dir().join(format!("a2r-cpu-{}", std::process::id()));
        let policy = root.join("cpufreq/policy0");
        std::fs::create_dir_all(&policy).unwrap();
        std::fs::create_dir_all(root.join("cpu1")).unwrap();
        std::fs::write(root.join("cpu1/online"), "0\n").unwrap();
        for (name, value) in [("scaling_governor", "powersave"), ("scaling_available_governors", "powersave schedutil performance"), ("scaling_max_freq", "1804800")] {
            std::fs::write(policy.join(name), format!("{value}\n")).unwrap();
        }
        let mut cpu = Cpu::start(&root, &|_| {});
        assert_eq!(read(root.join("cpu1/online")), "1");
        assert_eq!(read(policy.join("scaling_governor")), "performance");
        cpu.screen(false);
        assert_eq!(read(policy.join("scaling_governor")), "schedutil");
        cpu.screen(true);
        assert_eq!(read(policy.join("scaling_governor")), "performance");
        assert_eq!(read(policy.join("scaling_max_freq")), "1804800", "el tope no se toca");
        std::fs::remove_dir_all(&root).unwrap();
        assert!(Cpu::start(&root, &|_| {}).policies.is_empty());
    }
}
