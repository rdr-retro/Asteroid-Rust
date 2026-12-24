//! GPU del M11 (Adreno 506), primera parte: comprobar que los controladores
//! de 32 bits que trae el propio teléfono arrancan y dibujan fuera de la
//! pantalla. El programa está en `tools/galaxy-m11/gpu`.
use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

static PROGRAM: &[u8] = include_bytes!("../assets/gpu-prueba");
/// Está mientras dura el intento: si cuelga el teléfono, el siguiente se lo salta.
const TRYING: &str = "/data/android2rust/gpu-probando";
const LIMIT: Duration = Duration::from_secs(40);

fn say(msg: &str) { crate::log_sync(&format!("gpu: {msg}")); }

/// Con `/vendor` y `/system` montados y los nodos creados.
pub(super) fn start() {
    if Path::new(TRYING).exists() {
        say("el intento anterior no terminó: esta vez no se prueba");
        let _ = fs::remove_file(TRYING);
        return;
    }
    if fs::write(TRYING, "1").and_then(|_| fs::File::open(TRYING)?.sync_all()).is_err() {
        return say("sin sitio para la marca de seguridad: no se prueba");
    }
    if let Err(e) = attempt() { say(&format!("no arranca: {e}")); }
    let _ = fs::remove_file(TRYING);
}

fn attempt() -> std::io::Result<()> {
    let path = "/tmp/gpu-prueba";
    fs::write(path, PROGRAM)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    let mut child = crate::bench::android(Path::new(path)).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let mut readers = Vec::new();
    if let Some(out) = child.stdout.take() { readers.push(std::thread::spawn(move || tell(out))); }
    if let Some(out) = child.stderr.take() { readers.push(std::thread::spawn(move || tell(out))); }
    let end = crate::bench::wait(&mut child, LIMIT);
    // Si se queda atascado, los que leen siguen por su cuenta.
    if !end.starts_with("no responde") { for r in readers { let _ = r.join(); } }
    let _ = fs::remove_file(path);
    say(&format!("prueba: {end}"));
    Ok(())
}

/// Lee siempre hasta el final: un tubo lleno pararía el programa.
fn tell(out: impl std::io::Read) {
    for (n, line) in BufReader::new(out).split(b'\n').map_while(Result::ok).enumerate() {
        if n < 120 { say(&String::from_utf8_lossy(&line)); }
    }
}
