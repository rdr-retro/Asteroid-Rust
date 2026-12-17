//! DEFLATE (RFC 1951) decoder (shared copy of the apk crate's,
//! needed by PNG decoding in the VM for BitmapFactory).
//! No external crates: the workspace only depends on `libc` today.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InflateError {
    Truncated,
    BadBlockType(u32),
    BadCode,
    BadDistance(u32),
    BadStoredLength,
}

impl std::fmt::Display for InflateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InflateError::Truncated => write!(f, "deflate stream truncated"),
            InflateError::BadBlockType(t) => write!(f, "bad deflate block type {t}"),
            InflateError::BadCode => write!(f, "invalid huffman code in deflate stream"),
            InflateError::BadDistance(d) => write!(f, "deflate distance {d} beyond output"),
            InflateError::BadStoredLength => write!(f, "stored deflate block length mismatch"),
        }
    }
}
impl std::error::Error for InflateError {}

struct Bits<'a> {
    data: &'a [u8],
    pos: usize, // bit position
}

impl<'a> Bits<'a> {
    fn get(&mut self, n: u32) -> Result<u32, InflateError> {
        let mut v = 0u32;
        for i in 0..n {
            let byte = *self.data.get(self.pos / 8).ok_or(InflateError::Truncated)?;
            let bit = (byte >> (self.pos % 8)) & 1;
            v |= (bit as u32) << i;
            self.pos += 1;
        }
        Ok(v)
    }
    fn align_byte(&mut self) {
        self.pos = self.pos.div_ceil(8) * 8;
    }
}

/// Canonical Huffman decoder built from code lengths.
struct Huffman {
    // (code, len, symbol) sorted by (len, code); linear scan is fine for APK sizes.
    entries: Vec<(u32, u32, u16)>,
    max_len: u32,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Result<Huffman, InflateError> {
        let max_len = *lengths.iter().max().unwrap_or(&0) as u32;
        if max_len == 0 {
            return Err(InflateError::BadCode);
        }
        let mut bl_count = vec![0u32; max_len as usize + 1];
        for &l in lengths {
            if l > 0 {
                bl_count[l as usize] += 1;
            }
        }
        let mut next_code = vec![0u32; max_len as usize + 1];
        let mut code = 0u32;
        for bits in 1..=max_len as usize {
            code = (code + bl_count[bits - 1]) << 1;
            next_code[bits] = code;
        }
        let mut entries = Vec::new();
        for (sym, &l) in lengths.iter().enumerate() {
            if l > 0 {
                entries.push((next_code[l as usize], l as u32, sym as u16));
                next_code[l as usize] += 1;
            }
        }
        Ok(Huffman { entries, max_len })
    }

    fn decode(&self, bits: &mut Bits) -> Result<u16, InflateError> {
        let mut code = 0u32;
        for len in 1..=self.max_len {
            code = (code << 1) | bits.get(1)?;
            for &(c, l, sym) in &self.entries {
                if l == len && c == code {
                    return Ok(sym);
                }
            }
        }
        Err(InflateError::BadCode)
    }
}

const LENGTH_BASE: [u32; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u32; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u32; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u32; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
const CLEN_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

fn inflate_block(
    bits: &mut Bits,
    lit: &Huffman,
    dist: &Huffman,
    out: &mut Vec<u8>,
) -> Result<(), InflateError> {
    loop {
        let sym = lit.decode(bits)?;
        match sym {
            0..=255 => out.push(sym as u8),
            256 => return Ok(()),
            257..=285 => {
                let i = (sym - 257) as usize;
                if i >= LENGTH_BASE.len() {
                    return Err(InflateError::BadCode);
                }
                let len = LENGTH_BASE[i] + bits.get(LENGTH_EXTRA[i])?;
                let dsym = dist.decode(bits)? as usize;
                if dsym >= DIST_BASE.len() {
                    return Err(InflateError::BadCode);
                }
                let distance = DIST_BASE[dsym] + bits.get(DIST_EXTRA[dsym])?;
                if distance as usize > out.len() {
                    return Err(InflateError::BadDistance(distance));
                }
                let start = out.len() - distance as usize;
                for k in 0..len as usize {
                    let b = out[start + k];
                    out.push(b);
                }
            }
            _ => return Err(InflateError::BadCode),
        }
    }
}

/// Inflate a raw DEFLATE stream (ZIP method 8). `expected` is only a capacity hint.
pub fn inflate(data: &[u8], expected: usize) -> Result<Vec<u8>, InflateError> {
    let mut bits = Bits { data, pos: 0 };
    let mut out = Vec::with_capacity(expected);
    loop {
        let bfinal = bits.get(1)?;
        let btype = bits.get(2)?;
        match btype {
            0 => {
                bits.align_byte();
                let start = bits.pos / 8;
                let len_bytes = data.get(start..start + 4).ok_or(InflateError::Truncated)?;
                let len = u16::from_le_bytes([len_bytes[0], len_bytes[1]]);
                let nlen = u16::from_le_bytes([len_bytes[2], len_bytes[3]]);
                if len != !nlen {
                    return Err(InflateError::BadStoredLength);
                }
                let body = data
                    .get(start + 4..start + 4 + len as usize)
                    .ok_or(InflateError::Truncated)?;
                out.extend_from_slice(body);
                bits.pos = (start + 4 + len as usize) * 8;
            }
            1 => {
                let mut lit_lengths = [8u8; 288];
                lit_lengths[144..256].fill(9);
                lit_lengths[256..280].fill(7);
                let lit = Huffman::new(&lit_lengths)?;
                let dist = Huffman::new(&[5u8; 30])?;
                inflate_block(&mut bits, &lit, &dist, &mut out)?;
            }
            2 => {
                let hlit = bits.get(5)? as usize + 257;
                let hdist = bits.get(5)? as usize + 1;
                let hclen = bits.get(4)? as usize + 4;
                let mut clen = [0u8; 19];
                for &idx in CLEN_ORDER.iter().take(hclen) {
                    clen[idx] = bits.get(3)? as u8;
                }
                let clen_huff = Huffman::new(&clen)?;
                let mut lengths = vec![0u8; hlit + hdist];
                let mut i = 0;
                while i < lengths.len() {
                    let sym = clen_huff.decode(&mut bits)?;
                    match sym {
                        0..=15 => {
                            lengths[i] = sym as u8;
                            i += 1;
                        }
                        16 => {
                            if i == 0 {
                                return Err(InflateError::BadCode);
                            }
                            let prev = lengths[i - 1];
                            let repeat = 3 + bits.get(2)? as usize;
                            for _ in 0..repeat {
                                if i >= lengths.len() {
                                    return Err(InflateError::BadCode);
                                }
                                lengths[i] = prev;
                                i += 1;
                            }
                        }
                        17 => {
                            let repeat = 3 + bits.get(3)? as usize;
                            i += repeat;
                            if i > lengths.len() {
                                return Err(InflateError::BadCode);
                            }
                        }
                        18 => {
                            let repeat = 11 + bits.get(7)? as usize;
                            i += repeat;
                            if i > lengths.len() {
                                return Err(InflateError::BadCode);
                            }
                        }
                        _ => return Err(InflateError::BadCode),
                    }
                }
                let lit = Huffman::new(&lengths[..hlit])?;
                let dist = Huffman::new(&lengths[hlit..])?;
                inflate_block(&mut bits, &lit, &dist, &mut out)?;
            }
            other => return Err(InflateError::BadBlockType(other)),
        }
        if bfinal == 1 {
            return Ok(out);
        }
    }
}
