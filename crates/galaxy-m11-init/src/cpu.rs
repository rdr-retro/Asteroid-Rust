//! Velocidad del procesador. En un Android normal la ajustan sus guiones de
//! arranque; aquí nadie lo hacía y el núcleo se quedaba con sus valores.
//!
//! En reposo manda el gobernador del núcleo; al tocar la pantalla se le pide
//! la velocidad máxima un momento. El límite por temperatura sigue siendo del
//! núcleo: `scaling_max_freq` no se toca.
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Lo que dura el acelerón tras el último toque.
const HOLD: Duration = Duration::from_millis(1500);

struct Policy { dir: PathBuf, low: String, high: String }

pub struct Cpu { policies: Vec<Policy>, until: Option<Instant> }

fn read(path: PathBuf) -> String { std::fs::read_to_string(path).map(|s| s.trim().to_string()).unwrap_or_default() }

/// Gobernador que sube solo cuando hay trabajo, el mejor que haya.
fn pick_governor(available: &str, current: &str) -> Option<&'static str> {
    let best = ["schedutil", "interactive", "ondemand", "conservative", "performance"].into_iter().find(|g| available.split_whitespace().any(|a| a == *g))?;
    (best != current).then_some(best)
}

impl Cpu {
    /// Enciende los núcleos, elige gobernador y lo cuenta en el registro.
    pub fn start(root: &Path, log: &dyn Fn(&str)) -> Cpu {
        let mut policies = Vec::new();
        for i in 1..16 {
            let online = root.join(format!("cpu{i}/online"));
            if online.exists() && read(online.clone()) == "0" {
                let done = std::fs::write(&online, "1");
                log(&format!("cpu{i} estaba apagado: {}", if done.is_ok() { "encendido" } else { "no se deja encender" }));
            }
        }
        // `policyN` en núcleos nuevos; si no, la carpeta de cada procesador.
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(root.join("cpufreq")).into_iter().flatten().flatten()
            .map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("policy"))).collect();
        if dirs.is_empty() { dirs = (0..16).map(|i| root.join(format!("cpu{i}/cpufreq"))).filter(|p| p.exists()).collect(); }
        dirs.sort();
        for dir in dirs {
            let get = |name: &str| read(dir.join(name));
            let (governor, available) = (get("scaling_governor"), get("scaling_available_governors"));
            log(&format!(
                "{}: gobernador {governor} (hay: {available}), {}-{} kHz de {}-{}, ahora {}",
                dir.display(), get("scaling_min_freq"), get("scaling_max_freq"), get("cpuinfo_min_freq"), get("cpuinfo_max_freq"), get("scaling_cur_freq"),
            ));
            if let Some(best) = pick_governor(&available, &governor) {
                let done = std::fs::write(dir.join("scaling_governor"), best);
                log(&format!("{}: gobernador -> {best}: {}", dir.display(), done.map_or_else(|e| e.to_string(), |_| "hecho".into())));
            }
            let (low, high) = (get("cpuinfo_min_freq"), get("cpuinfo_max_freq"));
            if !low.is_empty() && !high.is_empty() { policies.push(Policy { dir, low, high }); }
        }
        if policies.is_empty() { log("procesador: el núcleo no deja ver ni cambiar su velocidad"); }
        Cpu { policies, until: None }
    }

    /// Hay un dedo o se abre algo: a tope un momento.
    pub fn boost(&mut self) {
        if self.until.replace(Instant::now() + HOLD).is_none() { self.floor(true); }
    }

    /// En cada vuelta: devuelve la velocidad al gobernador cuando toca.
    pub fn tick(&mut self) {
        if self.until.is_some_and(|t| Instant::now() >= t) { self.release(); }
    }

    pub fn release(&mut self) {
        if self.until.take().is_some() { self.floor(false); }
    }

    fn floor(&self, high: bool) {
        for p in &self.policies { let _ = std::fs::write(p.dir.join("scaling_min_freq"), if high { &p.high } else { &p.low }); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acelera_al_tocar_y_lo_devuelve() {
        let root = std::env::temp_dir().join(format!("a2r-cpu-{}", std::process::id()));
        let policy = root.join("cpufreq/policy0");
        std::fs::create_dir_all(&policy).unwrap();
        std::fs::create_dir_all(root.join("cpu1")).unwrap();
        std::fs::write(root.join("cpu1/online"), "0\n").unwrap();
        for (name, value) in [("scaling_governor", "powersave"), ("scaling_available_governors", "powersave interactive performance"),
            ("cpuinfo_min_freq", "614400"), ("cpuinfo_max_freq", "1804800"), ("scaling_min_freq", "614400"), ("scaling_max_freq", "1804800")] {
            std::fs::write(policy.join(name), format!("{value}\n")).unwrap();
        }
        let mut cpu = Cpu::start(&root, &|_| {});
        assert_eq!(read(root.join("cpu1/online")), "1");
        assert_eq!(read(policy.join("scaling_governor")), "interactive");
        cpu.boost();
        assert_eq!(read(policy.join("scaling_min_freq")), "1804800");
        cpu.tick();
        assert_eq!(read(policy.join("scaling_min_freq")), "1804800", "aún no");
        cpu.release();
        assert_eq!(read(policy.join("scaling_min_freq")), "614400");
        assert_eq!(read(policy.join("scaling_max_freq")), "1804800", "el tope no se toca");
        std::fs::remove_dir_all(&root).unwrap();
        assert!(Cpu::start(&root, &|_| {}).policies.is_empty());
    }
}
