//! Wi-Fi del Galaxy S3 mini: un Broadcom BCM4334 con el controlador `dhd` de
//! Samsung. El controlador, el firmware y su calibración son los que trae el
//! propio teléfono en su partición de sistema; aquí solo se cargan.
//!
//! La dirección de la tarjeta está en EFS, la partición del IMEI. Se monta de
//! solo lectura, se copia ese archivo y se suelta: el controlador abre
//! `/efs/wifi/.mac.info` para escribir y así escribe en la copia.
use super::say;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const SYSTEM: &str = "mmcblk0p22";
const EFS: &str = "mmcblk0p11";
const CARD: &str = "/sys/class/net/wlan0";

/// Monta de solo lectura, sin tocar ni el diario de la partición.
fn mount_ro(block: &str, target: &str) -> io::Result<()> {
    if crate::is_mounted(target) { return Ok(()); }
    let device = format!("/dev/block-{block}");
    super::node(&device, libc::S_IFBLK, &Path::new("/sys/class/block").join(block).join("dev"))?;
    fs::create_dir_all(target)?;
    let flags = libc::MS_RDONLY | libc::MS_NOSUID | libc::MS_NODEV | libc::MS_NOATIME;
    let mut last = io::Error::other("sin formato conocido");
    for (kind, options) in [("ext4", "noload"), ("f2fs", "")] {
        let [device, target, kind, options] = [device.as_str(), target, kind, options].map(crate::cstr);
        if unsafe { libc::mount(device.as_ptr(), target.as_ptr(), kind.as_ptr(), flags, options.as_ptr().cast()) } == 0 { return Ok(()); }
        // ENODEV: el núcleo no conoce ese formato; vale más el otro error.
        let e = io::Error::last_os_error();
        if e.raw_os_error() != Some(libc::ENODEV) { last = e; }
    }
    Err(last)
}

/// Lo que el controlador lee y escribe por su cuenta, fuera de EFS.
fn prepare_address() {
    for dir in ["/efs/wifi", "/data/misc/wifi"] {
        if let Err(e) = fs::create_dir_all(dir) { say(&format!("{dir}: {e}")); }
    }
    if Path::new("/efs/wifi/.mac.info").exists() { return; }
    const ASIDE: &str = "/mnt/efs-lectura";
    match mount_ro(EFS, ASIDE) {
        Ok(()) => {
            let mut copied = 0;
            for name in [".mac.info", ".nvmac.info"] {
                copied += fs::copy(format!("{ASIDE}/wifi/{name}"), format!("/efs/wifi/{name}")).is_ok() as u32;
            }
            unsafe { libc::umount(crate::cstr(ASIDE).as_ptr()) };
            // La dirección identifica al teléfono: no se escribe en el registro.
            say(if copied > 0 { "dirección de fábrica leída" } else { "sin dirección guardada: la pone el chip" });
        }
        Err(e) => say(&format!("dirección de fábrica: {e}")),
    }
}

/// El primero que exista de esos nombres en esas carpetas.
fn first(dirs: &[&str], names: &[&str]) -> Option<PathBuf> {
    dirs.iter().flat_map(|d| names.iter().map(move |n| Path::new(d).join(n))).find(|p| p.is_file())
}

/// El núcleo 3.0 no tiene `finit_module`: se le pasa el archivo ya leído.
fn load(driver: &Path, options: &str) -> io::Result<()> {
    let code = fs::read(driver)?;
    let options = crate::cstr(options);
    if unsafe { libc::syscall(libc::SYS_init_module, code.as_ptr(), code.len(), options.as_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Lo que hay, para saber qué falta si no arranca.
fn list(dir: &str) {
    let names: Vec<String> = fs::read_dir(dir).into_iter().flatten().flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned()).take(40).collect();
    say(&format!("{dir}: {}", if names.is_empty() { "vacía o no existe".into() } else { names.join(" ") }));
}

fn wait_card(limit: Duration) -> bool {
    let started = Instant::now();
    while !Path::new(CARD).exists() {
        if started.elapsed() > limit { return false; }
        std::thread::sleep(Duration::from_millis(200));
    }
    say(&format!("wlan0 listo en {} ms", started.elapsed().as_millis()));
    true
}

/// Cierto si aparece la tarjeta.
pub(super) fn bring_up() -> bool {
    match mount_ro(SYSTEM, "/system") {
        Ok(()) => say("/system montado, solo lectura"),
        Err(e) => say(&format!("/system ({SYSTEM}): {e}")),
    }
    prepare_address();
    if Path::new(CARD).exists() { say("wlan0 ya estaba"); return true; }
    // Los dos últimos son por si la partición de sistema está vacía.
    const FIRMWARE: [&str; 5] = ["/system/etc/wifi", "/system/etc/firmware", "/system/vendor/firmware", "/android2rust/firmware", "/external_sd/asteroid-wifi"];
    // Primero el que va en el arranque, junto al núcleo con el que se hizo; el
    // de la partición puede ser de otra ROM.
    const MODULES: [&str; 2] = ["/lib/modules", "/system/lib/modules"];
    let drivers: Vec<PathBuf> = MODULES.into_iter().filter_map(|d| first(&[d], &["dhd.ko", "bcmdhd.ko"])).collect();
    if drivers.is_empty() {
        say("no encuentro el controlador dhd.ko");
        MODULES.into_iter().for_each(list);
        return false;
    }
    let firmware = first(&FIRMWARE, &["bcmdhd_sta.bin", "bcmdhd_sta.bin_b2", "fw_bcmdhd.bin"]);
    let settings = first(&FIRMWARE, &["nvram_net.txt", "bcmdhd.cal", "nvram_net.txt_murata"]);
    let (Some(firmware), Some(settings)) = (firmware, settings) else {
        say("falta el firmware del chip o su calibración");
        FIRMWARE.into_iter().for_each(list);
        return false;
    };
    let options = format!("firmware_path={} nvram_path={}", firmware.display(), settings.display());
    let loaded = drivers.iter().any(|driver| {
        say(&format!("{} {options}", driver.display()));
        match load(driver, &options) {
            Ok(()) => { say("controlador cargado"); true }
            Err(e) if e.raw_os_error() == Some(libc::EEXIST) => { say("el controlador ya estaba"); true }
            Err(e) => {
                // ENOEXEC: es de otro núcleo que el que ha arrancado.
                let why = if e.raw_os_error() == Some(libc::ENOEXEC) { "no es del núcleo instalado" } else { "no carga" };
                say(&format!("el controlador {why}: {e}"));
                false
            }
        }
    });
    if !loaded {
        say(&fs::read_to_string("/proc/version").unwrap_or_default());
        return false;
    }
    let ready = wait_card(Duration::from_secs(20));
    if !ready { say("wlan0 no aparece tras 20 s"); }
    ready
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elige_el_primer_archivo_que_existe() {
        let root = std::env::temp_dir().join(format!("a2r-wifi-s3-{}", std::process::id()));
        let (a, b) = (root.join("a"), root.join("b"));
        for d in [&a, &b] { fs::create_dir_all(d).unwrap(); }
        fs::write(b.join("dhd.ko"), "x").unwrap();
        let dirs = [a.to_str().unwrap(), b.to_str().unwrap()];
        assert_eq!(first(&dirs, &["bcmdhd.ko", "dhd.ko"]), Some(b.join("dhd.ko")));
        assert_eq!(first(&dirs, &["otro.ko"]), None);
        fs::remove_dir_all(&root).unwrap();
    }
}
