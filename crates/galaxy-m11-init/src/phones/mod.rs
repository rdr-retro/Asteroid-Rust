//! Los teléfonos que sabe llevar la versión Mini: una ficha por modelo y, al
//! lado, los controladores que se pueden repetir en otros.
//!
//! Las apps no saben qué teléfono hay debajo: hablan con el motor
//! (`asteroid_vm::mini_camera`, `mini_sensors`…) y aquí se le da de comer.
//!
//! Para añadir un teléfono:
//! 1. `htc_m7.rs` copiado con otro nombre y sus datos;
//! 2. su ficha en `PHONES`.
//! Si trae otra clase de cámara u otro sensor, un controlador nuevo en esta
//! carpeta y una variante más en `Camera` o `Accelerometer`.
mod accelerometer;
mod camera_hal1;
mod factory;
mod gpu_window;
mod htc_m7;

/// Lo que cambia de un teléfono a otro.
pub(super) struct Phone {
    pub name: &'static str,
    /// Textos que solo salen en su núcleo (`/proc/cmdline` o `/proc/cpuinfo`).
    pub marks: &'static [&'static str],
    pub camera: Camera,
    pub accelerometer: Accelerometer,
    pub gpu: Gpu,
}

#[allow(dead_code)]
pub(super) enum Camera { None, Hal1(camera_hal1::Driver) }

#[allow(dead_code)]
pub(super) enum Accelerometer { None, Sysfs(accelerometer::Sysfs) }

/// Sin ella pinta la CPU.
#[allow(dead_code)]
pub(super) enum Gpu { None, Window(gpu_window::Driver) }

const PHONES: [&Phone; 1] = [&htc_m7::PHONE];

fn matching(kernel: &str) -> Option<&'static Phone> { PHONES.into_iter().find(|p| p.marks.iter().any(|m| kernel.contains(m))) }

/// Pone en marcha lo que tenga este teléfono.
pub(super) fn start() {
    // El Wi-Fi no depende de la ficha: cada uno se reconoce solo en `wifi.rs`.
    let radio = std::thread::Builder::new().name("wifi".into()).spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(5));
        crate::wifi::start();
    });
    if let Err(e) = radio { crate::log_sync(&format!("Wi-Fi sin hilo: {e}")); }
    let kernel = ["/proc/cmdline", "/proc/cpuinfo"].map(|f| std::fs::read_to_string(f).unwrap_or_default()).concat();
    let Some(phone) = matching(&kernel) else {
        return crate::log_sync("teléfono sin ficha: sin cámara ni giro (ver src/phones)");
    };
    crate::log_sync(&format!("teléfono: {}", phone.name));
    if let Gpu::Window(driver) = &phone.gpu { gpu_window::start(driver); }
    if let Camera::Hal1(driver) = &phone.camera { camera_hal1::start(driver); }
    if let Accelerometer::Sysfs(sensor) = &phone.accelerometer { accelerometer::start(sensor); }
}

/// La pantalla se enciende o se apaga.
pub(super) fn screen(on: bool) { accelerometer::lit(on); }

#[cfg(test)]
mod tests {
    #[test]
    fn cada_ficha_se_reconoce_y_no_se_repite() {
        for (i, p) in super::PHONES.iter().enumerate() {
            for m in p.marks {
                assert!(std::ptr::eq(super::matching(&format!("console=null {m}x=1\n")).unwrap(), *p), "{m}");
                assert!(super::PHONES[i + 1..].iter().all(|o| !o.marks.contains(m)), "{m} en dos fichas");
            }
        }
        assert!(super::matching("Hardware\t: otro\n").is_none());
    }
}
