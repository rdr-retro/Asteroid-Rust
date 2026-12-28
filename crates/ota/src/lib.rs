//! Actualizaciones de ASTEROID para el Galaxy M11. El diseño está en
//! `project-documentation/05-ota-updates.md`.
pub mod json;
pub mod release;
pub mod store;

use ring::digest;
use std::io::{self, Read};
use std::path::Path;

#[cfg(not(feature = "s3mini"))]
pub const DEVICE: &str = "galaxy-m11";
#[cfg(feature = "s3mini")]
pub const DEVICE: &str = "galaxy-s3mini";
/// Clave pública de las actualizaciones. La privada no está en el repositorio.
#[cfg(not(feature = "s3mini"))]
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
#[cfg(not(feature = "s3mini"))]
pub const PREFIX: &str = "asteroid-ota-galaxy-m11-v";
#[cfg(feature = "s3mini")]
pub const PREFIX: &str = "asteroid-ota-galaxy-s3mini-v";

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
