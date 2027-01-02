//! Actualizaciones de ASTEROID para el Galaxy M11. El diseño está en
//! `project-documentation/05-ota-updates.md`.
pub mod json;
pub mod release;
pub mod store;

use ring::digest;
use std::io::{self, Read};
use std::path::Path;

#[cfg(not(any(feature = "s3mini", feature = "m7")))]
pub const DEVICE: &str = "galaxy-m11";
#[cfg(feature = "s3mini")]
pub const DEVICE: &str = "galaxy-s3mini";
#[cfg(feature = "m7")]
pub const DEVICE: &str = "htc-m7";
/// Clave pública de las actualizaciones. La privada no está en el repositorio.
#[cfg(not(any(feature = "s3mini", feature = "m7")))]
pub static KEY: [u8; 32] = [
    0xa8, 0x28, 0xb3, 0xc5, 0x65, 0x57, 0x2d, 0x08, 0x79, 0x49, 0x9c, 0x9d, 0xb3, 0xfc, 0x92, 0xc5,
    0xd7, 0xdf, 0x37, 0x0b, 0xcf, 0xf5, 0x14, 0x15, 0x8b, 0x1d, 0xa9, 0x33, 0x0e, 0x12, 0xf4, 0x92
];
/// Clave independiente del S3 Mini. La privada permanece fuera de los repositorios.
#[cfg(feature = "s3mini")]
pub static KEY: [u8; 32] = [
    0x8b, 0x6b, 0xe3, 0x05, 0x98, 0x0f, 0xf8, 0xc3, 0x05, 0xdd, 0x78, 0x32, 0x3c, 0x4d, 0x87, 0x76,
    0x91, 0x36, 0xdb, 0x84, 0xa4, 0x62, 0xd3, 0x5b, 0xb6, 0xd5, 0x15, 0x05, 0xbc, 0x05, 0x9c, 0xc2,
];
#[cfg(not(any(feature = "s3mini", feature = "m7")))]
pub const PREFIX: &str = "asteroid-ota-galaxy-m11-v";
#[cfg(feature = "s3mini")]
pub const PREFIX: &str = "asteroid-ota-galaxy-s3mini-v";
#[cfg(feature = "m7")]
pub const PREFIX: &str = "asteroid-ota-htc-m7-v";
/// Clave independiente del HTC One M7. La privada permanece fuera de los repositorios.
#[cfg(feature = "m7")]
pub static KEY: [u8; 32] = [
    0x29, 0x6f, 0xc1, 0xdb, 0xf2, 0x44, 0xf4, 0x07, 0xe1, 0x1f, 0xd5, 0x29, 0x17, 0x7e, 0xde, 0xc4,
    0x19, 0xe0, 0xa5, 0xdf, 0x00, 0xab, 0xc9, 0x53, 0x5d, 0x88, 0xc3, 0xbc, 0x49, 0x66, 0x18, 0xad,
];

pub(crate) fn hex(bytes: &[u8]) -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() }

/// SHA-256 de un archivo, y lo que ocupa.
pub fn hash_file(path: &Path) -> io::Result<(String, u64)> {
    let mut f = std::fs::File::open(path)?;
    let (mut ctx, mut buf, mut size) = (digest::Context::new(&digest::SHA256), vec![0u8; 256 << 10], 0u64);
    loop {
        match f.read(&mut buf)? {
            0 => return Ok((hex(ctx.finish().as_ref()), size)),
            n => { ctx.update(&buf[..n]); size += n as u64; }
        }
    }
}
