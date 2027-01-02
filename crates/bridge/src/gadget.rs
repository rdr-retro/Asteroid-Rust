//! USB gadget of the phone: the Galaxy M11 shows up on the PC as
//! a CDC-ACM serial port ("ASTEROID", /dev/ttyACM* on Ubuntu, no
//! driver to install), built through configfs because asteroid-rust
//! is PID 1 and no Android init/adbd configured the USB port.
//!
//! Every step is logged; a kernel without the ACM function or with
//! the controller busy leaves the system running without bridge.

use std::fs;
use std::path::{Path, PathBuf};

const CONFIGFS: &str = "/sys/kernel/config";
const GADGET: &str = "/sys/kernel/config/usb_gadget/asteroid";

/// USB ids: Linux Foundation "Multifunction Composite Gadget", the
/// id Linux gadgets use; the host tells ASTEROID apart by strings.
pub const VENDOR_ID: u16 = 0x1d6b;
pub const PRODUCT_ID: u16 = 0x0104;

fn write(path: impl AsRef<Path>, value: &str) -> Result<(), String> {
    let path = path.as_ref();
    fs::write(path, value).map_err(|e| format!("escribir {} = {value:?}: {e}", path.display()))
}

fn mkdir(path: impl AsRef<Path>) -> Result<(), String> {
    let path = path.as_ref();
    match fs::create_dir(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(format!("crear {}: {e}", path.display())),
    }
}

fn mount_configfs(log: &dyn Fn(&str)) {
    if Path::new(CONFIGFS).join("usb_gadget").is_dir() {
        return;
    }
    let _ = fs::create_dir_all(CONFIGFS);
    let src = std::ffi::CString::new("configfs").unwrap();
    let dst = std::ffi::CString::new(CONFIGFS).unwrap();
    let rc = unsafe {
        libc::mount(src.as_ptr(), dst.as_ptr(), src.as_ptr(), 0, std::ptr::null())
    };
    if rc != 0 {
        log(&format!("puente usb: mount configfs: {}", std::io::Error::last_os_error()));
    }
}

/// What the kernel offers, for the log when setup fails.
pub fn usb_inventory() -> String {
    let list = |p: &str| -> String {
        fs::read_dir(p)
            .map(|d| {
                let mut v: Vec<String> = d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
                v.sort();
                v.join(",")
            })
            .unwrap_or_else(|e| format!("({e})"))
    };
    let mut out = format!(
        "udc=[{}] gadgets=[{}]",
        list("/sys/class/udc"),
        list("/sys/kernel/config/usb_gadget")
    );
    if let Ok(modes) = fs::read_to_string("/proc/filesystems") {
        out += &format!(" configfs_en_kernel={}", modes.contains("configfs"));
    }
    out
}

/// Kernels older than configfs gadgets (Galaxy S3 mini, 3.0): Android's own
/// `android_usb` composite device, with its ACM serial function. The HTC One M7
/// (3.4) is alike; Qualcomm kernels also want to know where the port ends.
const ANDROID_USB: &str = "/sys/class/android_usb/android0";
const PHY_GATE: &str = "/sys/bus/platform/devices/ab8500-usb.0/boot_time_device";

/// HTC kernels (One M7, 3.4) have no `enable` nor `functions`: one number, a
/// bit per function, turns them all on at once. 1 is storage, 2 adb, 16 HTC's
/// own serial, 128 MTP and 1024 CDC-ACM (HTC's init scripts and kernel image).
const HTC_SWITCH: &str = "/sys/devices/platform/android_usb/usb_function_switch";
const HTC_ACM: &str = "1024";

fn setup_htc(serial: &str, log: &dyn Fn(&str)) -> Result<PathBuf, String> {
    let d = Path::new(ANDROID_USB);
    // Whatever of this the kernel lets change; the rest stays HTC's.
    let set: Vec<&str> = [("iManufacturer", "ASTEROID"), ("iProduct", "ASTEROID bridge"), ("iSerial", serial)]
        .into_iter().filter(|(name, value)| d.join(name).exists() && fs::write(d.join(name), value).is_ok()).map(|(name, _)| name).collect();
    write(HTC_SWITCH, HTC_ACM)?;
    let tty = PathBuf::from("/dev/ttyGS0");
    ensure_tty_node(&tty, 0);
    let names = |p: &str| {
        let mut v: Vec<String> = fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v.join(" ")
    };
    let now = fs::read_to_string(HTC_SWITCH).unwrap_or_default().trim().replace('\n', " ");
    log(&format!("puente usb: HTC, funciones {now:?}, textos {set:?}, android0=[{}], plataforma=[{}]",
        names(ANDROID_USB), names("/sys/devices/platform/android_usb")));
    if !tty.exists() { return Err("el núcleo de HTC no ha creado ttyGS0".into()); }
    log(&format!("puente usb: puerto {}", tty.display()));
    Ok(tty)
}

fn setup_android_usb(serial: &str, log: &dyn Fn(&str)) -> Result<PathBuf, String> {
    let d = Path::new(ANDROID_USB);
    if !d.join("enable").exists() && Path::new(HTC_SWITCH).exists() { return setup_htc(serial, log); }
    // Its ids and functions only change while it is off.
    write(d.join("enable"), "0")?;
    std::thread::sleep(std::time::Duration::from_millis(300));
    write(d.join("idVendor"), &format!("{VENDOR_ID:04x}"))?;
    write(d.join("idProduct"), &format!("{PRODUCT_ID:04x}"))?;
    // Decimal here: 0xEF/2/1, misc device with an interface association.
    for (name, value) in [("bDeviceClass", "239"), ("bDeviceSubClass", "2"), ("bDeviceProtocol", "1"),
        ("iManufacturer", "ASTEROID"), ("iProduct", "ASTEROID bridge"), ("iSerial", serial), ("f_acm/instances", "1"), ("f_acm/acm_transports", "tty")] {
        let _ = fs::write(d.join(name), value);
    }
    write(d.join("functions"), "acm")?;
    write(d.join("enable"), "1")?;
    // The AB8505 USB transceiver ignores the cable until userspace says it
    // has booted; without this the phone never shows up on the host (v31).
    if Path::new(PHY_GATE).exists() { write(PHY_GATE, "0")?; }
    let tty = PathBuf::from("/dev/ttyGS0");
    ensure_tty_node(&tty, 0);
    let now = |name: &str| fs::read_to_string(d.join(name)).unwrap_or_default().trim().to_string();
    if !tty.exists() { return Err(format!("android_usb sin ttyGS0; funciones={:?}", now("functions"))); }
    let gate = fs::read_to_string(PHY_GATE).map_or("no existe".into(), |v| v.trim().to_string());
    log(&format!("puente usb: android_usb con {}, estado {}, puerto {}, espera del cable {gate}", now("functions"), now("state"), tty.display()));
    Ok(tty)
}

/// Create (or reuse) the ASTEROID gadget with one ACM function,
/// bind it to the first UDC and return the tty the phone serves.
pub fn setup_acm(serial: &str, log: &dyn Fn(&str)) -> Result<PathBuf, String> {
    mount_configfs(log);
    let root = Path::new(CONFIGFS).join("usb_gadget");
    if !root.is_dir() && Path::new(ANDROID_USB).is_dir() { return setup_android_usb(serial, log); }
    if !root.is_dir() {
        return Err(format!("sin usb_gadget en configfs (kernel sin CONFIG_USB_CONFIGFS); {}", usb_inventory()));
    }
    let udc = fs::read_dir("/sys/class/udc")
        .map_err(|e| format!("sin /sys/class/udc: {e}"))?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .min()
        .ok_or_else(|| format!("sin controlador USB de dispositivo (UDC); {}", usb_inventory()))?;
    let g = Path::new(GADGET);
    mkdir(g)?;
    // Unbind first: changing a bound gadget fails with EBUSY.
    let _ = fs::write(g.join("UDC"), "\n");
    // Another gadget holding the controller (none in our PID 1,
    // but a kernel may create one) would make the bind fail.
    if let Ok(dir) = fs::read_dir(&root) {
        for e in dir.flatten() {
            let path = e.path();
            if path != g && fs::read_to_string(path.join("UDC")).map(|s| !s.trim().is_empty()).unwrap_or(false) {
                log(&format!("puente usb: desvinculando gadget previo {}", path.display()));
                let _ = fs::write(path.join("UDC"), "\n");
            }
        }
    }
    write(g.join("idVendor"), &format!("0x{VENDOR_ID:04x}"))?;
    write(g.join("idProduct"), &format!("0x{PRODUCT_ID:04x}"))?;
    let _ = fs::write(g.join("bcdDevice"), "0x0100");
    let _ = fs::write(g.join("bcdUSB"), "0x0200");
    // ACM uses an interface association: misc/IAD device class.
    let _ = fs::write(g.join("bDeviceClass"), "0xEF");
    let _ = fs::write(g.join("bDeviceSubClass"), "0x02");
    let _ = fs::write(g.join("bDeviceProtocol"), "0x01");
    let strings = g.join("strings/0x409");
    mkdir(&strings)?;
    write(strings.join("manufacturer"), "ASTEROID")?;
    write(strings.join("product"), "ASTEROID Galaxy M11 bridge")?;
    write(strings.join("serialnumber"), serial)?;
    let function = g.join("functions/acm.gs0");
    mkdir(&function).map_err(|e| format!("{e} (kernel sin la función ACM: CONFIG_USB_CONFIGFS_ACM); {}", usb_inventory()))?;
    let config = g.join("configs/c.1");
    mkdir(&config)?;
    let _ = fs::write(config.join("MaxPower"), "500");
    let cstrings = config.join("strings/0x409");
    mkdir(&cstrings)?;
    let _ = fs::write(cstrings.join("configuration"), "ASTEROID bridge");
    let link = config.join("acm.gs0");
    if fs::symlink_metadata(&link).is_err() {
        std::os::unix::fs::symlink(&function, &link)
            .map_err(|e| format!("enlazar función ACM en la configuración: {e}"))?;
    }
    write(g.join("UDC"), &udc)?;
    let port = fs::read_to_string(function.join("port_num"))
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
        .unwrap_or(0);
    let tty = PathBuf::from(format!("/dev/ttyGS{port}"));
    ensure_tty_node(&tty, port);
    log(&format!("puente usb: gadget ACM vinculado a {udc}, puerto {}", tty.display()));
    Ok(tty)
}

/// devtmpfs creates /dev/ttyGS*; if /dev is not devtmpfs, make
/// the node from the major:minor sysfs reports.
fn ensure_tty_node(tty: &Path, port: u32) {
    for _ in 0..20 {
        if tty.exists() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let Ok(dev) = fs::read_to_string(format!("/sys/class/tty/ttyGS{port}/dev")) else { return };
    let Some((major, minor)) = dev.trim().split_once(':') else { return };
    let (Ok(major), Ok(minor)) = (major.parse::<u32>(), minor.parse::<u32>()) else { return };
    let path = std::ffi::CString::new(tty.to_string_lossy().as_bytes()).unwrap();
    unsafe {
        libc::mknod(path.as_ptr(), libc::S_IFCHR | 0o600, libc::makedev(major, minor));
    }
}
