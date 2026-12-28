//! Bootanimation de Raúl: los PNG numerados de
//! assets/bootanimation/ se embeben si están (son binarios que
//! GitHub no lleva). Sin ellos el init compila igual y arranca
//! con pantalla negra en lugar del logo, en vez de no compilar.
//! v45 «Wake up» final con texto: 139 fotogramas (86 de intro + ciclo del aura).

use std::path::Path;

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/bootanimation");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut frames: Vec<String> = std::fs::read_dir(&dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.extension().map(|e| e == "png").unwrap_or(false)
                        && p.metadata().map(|m| m.len() > 0).unwrap_or(false)
                })
                .map(|p| p.display().to_string())
                .collect()
        })
        .unwrap_or_default();
    frames.sort();
    for f in &frames {
        println!("cargo:rerun-if-changed={f}");
    }
    let output_dir = Path::new(&std::env::var("OUT_DIR").unwrap()).to_path_buf();
    // S3 mini: prefiltrar a la medida real del logo con Lanczos. El teléfono
    // decodifica 432² píxeles por fotograma y evita escalar 648² a 24 fps.
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("arm") {
        let small = output_dir.join("boot_s3mini");
        std::fs::create_dir_all(&small).unwrap();
        frames = frames.iter().map(|src| {
            println!("cargo:rerun-if-changed={src}");
            let dst = small.join(Path::new(src).file_name().unwrap());
            let img = image::open(src).unwrap_or_else(|e| panic!("{src}: {e}"));
            let scaled = img.resize_exact(432, 432, image::imageops::FilterType::Lanczos3);
            scaled.save(&dst).unwrap_or_else(|e| panic!("{}: {e}", dst.display()));
            dst.to_string_lossy().into_owned()
        }).collect();
    }
    let out = output_dir.join("boot_frames.rs");
    let body = if frames.len() >= 2 {
        frames.iter().map(|f| format!("    include_bytes!({f:?}),\n")).collect::<String>()
    } else {
        println!("cargo:warning=sin fotogramas en assets/bootanimation/: se arranca sin logo (pantalla negra)");
        String::new()
    };
    std::fs::write(out, format!("&[\n{body}]")).unwrap();
}
