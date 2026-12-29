//! Wi-Fi del HTC One M7: un Broadcom BCM4335 con el controlador dentro del
//! propio núcleo. Al encender `wlan0` él mismo lee el firmware de
//! `/system/etc/firmware` y la calibración de `/etc`; los dos son los que trae
//! el teléfono, y su `/system` se monta de solo lectura.
//!
//! Probado a mano en el teléfono (2026-12-29): sin `/etc/calibration_EMEA` el
//! chip arranca y se apaga solo; con ella queda encendido.
use super::say;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

const CARD: &str = "/sys/class/net/wlan0";
const SYSTEM: &str = "mmcblk0p35";

/// `/etc` es de la memoria: enlaza ahí lo que haya de calibración en `from`.
fn link_calibration(from: &Path, etc: &Path) -> u32 {
    if fs::create_dir_all(etc).is_err() { return 0; }
    let mut linked = 0;
    for e in fs::read_dir(from).into_iter().flatten().flatten() {
        let name = e.file_name();
        if !name.to_string_lossy().starts_with("calibration") { continue; }
        let to = etc.join(&name);
        linked += (to.exists() || std::os::unix::fs::symlink(e.path(), &to).is_ok()) as u32;
    }
    linked
}

/// Cierto si aparece la tarjeta. La enciende después `wpa_supplicant`.
pub(super) fn bring_up() -> bool {
    // El núcleo de HTC puede no decir los nombres; el sitio es siempre el mismo.
    let blocks = Path::new("/sys/class/block");
    let system = super::partition(blocks, "system").unwrap_or_else(|| blocks.join(SYSTEM));
    let mounted = if crate::is_mounted("/system") { Ok(()) } else { super::mount_block_ro(&system, "system", "/system", "ext4", "noload") };
    match mounted {
        Ok(()) => say("/system montado, solo lectura"),
        Err(e) => return super::no(&format!("/system: {e}")),
    }
    if link_calibration(Path::new("/system/etc"), Path::new("/etc")) == 0 {
        return super::no("no encuentro la calibración del chip en /system/etc");
    }
    if !Path::new("/system/etc/firmware/fw_bcm4335_b0.bin").is_file() {
        return super::no("no encuentro el firmware del chip en /system/etc/firmware");
    }
    let started = Instant::now();
    while !Path::new(CARD).exists() {
        if started.elapsed() > Duration::from_secs(20) { return super::no("wlan0 no aparece tras 20 s"); }
        std::thread::sleep(Duration::from_millis(200));
    }
    say(&format!("wlan0 listo en {} ms", started.elapsed().as_millis()));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enlaza_solo_la_calibracion() {
        let root = std::env::temp_dir().join(format!("a2r-wifi-m7-{}", std::process::id()));
        let (from, etc) = (root.join("system"), root.join("etc"));
        fs::create_dir_all(&from).unwrap();
        assert_eq!(link_calibration(&from, &etc), 0);
        for n in ["calibration", "calibration_EMEA", "hosts"] { fs::write(from.join(n), n).unwrap(); }
        assert_eq!(link_calibration(&from, &etc), 2);
        assert_eq!(link_calibration(&from, &etc), 2, "repetir no estorba");
        assert_eq!(fs::read_to_string(etc.join("calibration_EMEA")).unwrap(), "calibration_EMEA");
        assert!(!etc.join("hosts").exists());
        fs::remove_dir_all(&root).unwrap();
    }
}
