//! GPU de los teléfonos de Android 4 y 5: el motor de `tools/galaxy-m11/gpu`
//! compilado con VENTANA, que pinta en la pantalla con los controladores del
//! fabricante. El lienzo es el del Mini y la GPU lo agranda.
use super::factory::{self, inside, spare, ROOT};
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

static PROGRAM: &[u8] = include_bytes!("../../assets/gpu-motor-ventana");

pub(super) struct Driver {
    /// La partición `system` del fabricante.
    pub system: &'static str,
    /// `ro.board.platform`: con él se eligen sus bibliotecas.
    pub chip: &'static str,
}

pub(super) fn start(driver: &'static Driver) {
    let made = std::thread::Builder::new().name("gpu".into()).spawn(move || {
        // El arranque primero: la CPU pinta mientras tanto.
        std::thread::sleep(Duration::from_secs(2));
        crate::gpu::start_with(Box::new(move || launch(driver)));
    });
    if let Err(e) = made { crate::log_sync(&format!("gpu: sin hilo: {e}")); }
}

fn launch(driver: &Driver) -> io::Result<crate::gpu::Motor> {
    factory::root(driver.system)?;
    let path = format!("{ROOT}/gpu-motor");
    let _ = fs::remove_file(&path);
    // En el banco, uno recién compilado sin rehacer todo el sistema.
    fs::write(&path, fs::read(format!("{}/gpu-motor", crate::STATE_DIR)).as_deref().unwrap_or(PROGRAM))?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
    let mut c = inside("/gpu-motor");
    c.env("LD_LIBRARY_PATH", "/vendor/lib/egl:/vendor/lib:/system/lib").env("CHIP", driver.chip);
    if std::path::Path::new(crate::STATE_DIR).join("gpu-rastro").exists() { c.env("RASTRO", "1"); }
    let (w, h) = (crate::mini::WIDTH, crate::mini::HEIGHT);
    let motor = crate::gpu::Motor::launch(c, w, h, true)?;
    spare(motor.child(), 200);
    Ok(motor)
}
