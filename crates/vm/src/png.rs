//! Minimal PNG decoder for APK drawables: 8-bit RGB/RGBA/gray/palette,
//! non-interlaced (what aapt of the Android 2 era shipped). Uses the
//! crate's own inflate for the zlib IDAT stream. Unsupported variants
//! are errors with the exact cause, never guessed pixels.

use crate::inflate;

#[derive(Debug, Clone, PartialEq)]
pub struct PngImage {
    pub width: usize,
    pub height: usize,
    /// ARGB pixels, row-major.
    pub pixels: Vec<u32>,
}

fn be32(d: &[u8], off: usize) -> Result<u32, String> {
    let b = d
        .get(off..off + 4)
        .ok_or_else(|| "PNG truncado".to_string())?;
    Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

pub fn decode_png(data: &[u8]) -> Result<PngImage, String> {
    if data.get(..8) != Some(&[137, 80, 78, 71, 13, 10, 26, 10][..]) {
        return Err("no es PNG (firma)".into());
    }
    let mut pos = 8usize;
    let (mut width, mut height) = (0usize, 0usize);
    let (mut bit_depth, mut color_type, mut interlace) = (0u8, 0u8, 0u8);
    let mut palette: Vec<[u8; 3]> = Vec::new();
    let mut transparency: Vec<u8> = Vec::new();
    let mut idat: Vec<u8> = Vec::new();
    while pos + 8 <= data.len() {
        let len = be32(data, pos)? as usize;
        let kind = data
            .get(pos + 4..pos + 8)
            .ok_or("PNG truncado en chunk")?;
        let body = data
            .get(pos + 8..pos + 8 + len)
            .ok_or("PNG truncado en cuerpo de chunk")?;
        match kind {
            b"IHDR" => {
                width = be32(body, 0)? as usize;
                height = be32(body, 4)? as usize;
                bit_depth = *body.get(8).ok_or("IHDR corto")?;
                color_type = *body.get(9).ok_or("IHDR corto")?;
                interlace = *body.get(12).ok_or("IHDR corto")?;
            }
            b"PLTE" => {
                for rgb in body.chunks_exact(3) {
                    palette.push([rgb[0], rgb[1], rgb[2]]);
                }
            }
            b"tRNS" => transparency = body.to_vec(),
            b"IDAT" => idat.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        pos += 8 + len + 4; // length + type + body + CRC
    }
    if width == 0 || height == 0 {
        return Err("PNG sin IHDR".into());
    }
    if bit_depth != 8 {
        return Err(format!("PNG bit_depth {bit_depth} no soportado (solo 8)"));
    }
    if interlace != 0 {
        return Err("PNG entrelazado no soportado".into());
    }
    let channels = match color_type {
        0 => 1, // gray
        2 => 3, // RGB
        3 => 1, // palette
        4 => 2, // gray+alpha
        6 => 4, // RGBA
        other => return Err(format!("PNG color_type {other} no soportado")),
    };
    // zlib stream: 2 header bytes, raw deflate, adler32 trailer.
    if idat.len() < 2 {
        return Err("PNG sin IDAT".into());
    }
    let stride = width * channels;
    let expected = (stride + 1) * height;
    let raw = inflate::inflate(&idat[2..], expected)
        .map_err(|e| format!("PNG IDAT inflate: {e}"))?;
    if raw.len() < expected {
        return Err(format!(
            "PNG datos cortos: {} de {expected} bytes",
            raw.len()
        ));
    }
    // Undo per-row filters (None/Sub/Up/Average/Paeth).
    let mut rows: Vec<u8> = Vec::with_capacity(stride * height);
    for y in 0..height {
        let filter = raw[y * (stride + 1)];
        let row = &raw[y * (stride + 1) + 1..y * (stride + 1) + 1 + stride];
        let prev_start = rows.len().saturating_sub(stride);
        for x in 0..stride {
            let left = if x >= channels { rows[rows.len() - channels] } else { 0 };
            let up = if y > 0 { rows[prev_start + x] } else { 0 };
            let up_left = if y > 0 && x >= channels {
                rows[prev_start + x - channels]
            } else {
                0
            };
            let value = match filter {
                0 => row[x],
                1 => row[x].wrapping_add(left),
                2 => row[x].wrapping_add(up),
                3 => row[x].wrapping_add(((left as u16 + up as u16) / 2) as u8),
                4 => row[x].wrapping_add(paeth(left, up, up_left)),
                other => return Err(format!("PNG filtro {other} desconocido")),
            };
            rows.push(value);
        }
    }
    let mut pixels = Vec::with_capacity(width * height);
    for i in 0..width * height {
        let px = &rows[i * channels..(i + 1) * channels];
        let argb = match color_type {
            0 => 0xff00_0000 | (px[0] as u32) << 16 | (px[0] as u32) << 8 | px[0] as u32,
            2 => 0xff00_0000 | (px[0] as u32) << 16 | (px[1] as u32) << 8 | px[2] as u32,
            3 => {
                let idx = px[0] as usize;
                let rgb = palette.get(idx).copied().unwrap_or([0, 0, 0]);
                let alpha = transparency.get(idx).copied().unwrap_or(255) as u32;
                (alpha << 24) | (rgb[0] as u32) << 16 | (rgb[1] as u32) << 8 | rgb[2] as u32
            }
            4 => (px[1] as u32) << 24 | (px[0] as u32) << 16 | (px[0] as u32) << 8 | px[0] as u32,
            _ => (px[3] as u32) << 24 | (px[0] as u32) << 16 | (px[1] as u32) << 8 | px[2] as u32,
        };
        pixels.push(argb);
    }
    Ok(PngImage {
        width,
        height,
        pixels,
    })
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let (a, b, c) = (a as i32, b as i32, c as i32);
    let p = a + b - c;
    let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}
