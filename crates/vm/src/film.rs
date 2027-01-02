//! Vídeo: un MP4 con una JPEG por fotograma, que abre cualquier reproductor
//! del PC. Lo escribe a medida que llega y lo vuelve a leer para verlo.
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};

/// Instantes en milisegundos.
const SCALE: u32 = 1000;

/// Una caja de MP4: tamaño, nombre y contenido.
fn boxed(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut b = ((body.len() + 8) as u32).to_be_bytes().to_vec();
    b.extend(name);
    b.extend(body);
    b
}
fn nums(v: &[u32]) -> Vec<u8> { v.iter().flat_map(|n| n.to_be_bytes()).collect() }
fn join(parts: &[Vec<u8>]) -> Vec<u8> { parts.concat() }

pub(crate) struct Writer { out: File, size: (u32, u32), at: u64, frames: Vec<(u32, u32, u32)> }

const START: u64 = 32;

impl Writer {
    pub fn create(mut out: File, size: (u32, u32)) -> io::Result<Writer> {
        out.write_all(&boxed(b"ftyp", b"mp42\0\0\0\0mp42isom"))?;
        out.write_all(&nums(&[0]))?;
        out.write_all(b"mdat")?;
        Ok(Writer { out, size, at: START, frames: vec![] })
    }
    /// Una imagen, en el milisegundo en que se vio.
    pub fn frame(&mut self, jpeg: &[u8], ms: u32) -> io::Result<()> {
        // Las posiciones son de 32 bits.
        if self.at + jpeg.len() as u64 > u64::from(u32::MAX) - (1 << 20) { return Err(io::ErrorKind::FileTooLarge.into()); }
        self.out.write_all(jpeg)?;
        let ms = self.frames.last().map_or(ms, |f| ms.max(f.2 + 1));
        self.frames.push((self.at as u32, jpeg.len() as u32, ms));
        self.at += jpeg.len() as u64;
        Ok(())
    }
    pub fn bytes(&self) -> u64 { self.at }
    pub fn frames(&self) -> usize { self.frames.len() }

    /// El índice, al final, y el tamaño de lo grabado.
    pub fn finish(mut self) -> io::Result<u32> {
        let f = &self.frames;
        let n = f.len() as u32;
        let first = f.first().map_or(0, |f| f.2);
        let usual = if n > 1 { ((f[f.len() - 1].2 - first) / (n - 1)).max(1) } else { 40 };
        let gaps: Vec<u32> = (0..f.len()).map(|i| f.get(i + 1).map_or(usual, |x| x.2 - f[i].2)).collect();
        let length: u32 = gaps.iter().sum();
        let (w, h) = self.size;
        let matrix = nums(&[0x1_0000, 0, 0, 0, 0x1_0000, 0, 0, 0, 0x4000_0000]);
        let mvhd = boxed(b"mvhd", &join(&[nums(&[0, 0, 0, SCALE, length, 0x1_0000, 0x0100_0000, 0, 0]), matrix.clone(), nums(&[0; 6]), nums(&[2])]));
        let tkhd = boxed(b"tkhd", &join(&[nums(&[3, 0, 0, 1, 0, length, 0, 0, 0, 0]), matrix, nums(&[w << 16, h << 16])]));
        let mdhd = boxed(b"mdhd", &nums(&[0, 0, 0, SCALE, length, 0x55c4_0000]));
        let hdlr = boxed(b"hdlr", &join(&[nums(&[0, 0]), b"vide".to_vec(), nums(&[0; 3]), b"ASTEROID\0".to_vec()]));
        // `mp4v` de tipo 0x6C: cada muestra es una JPEG.
        let most = f.iter().map(|f| f.1).max().unwrap_or(0);
        let config = join(&[vec![0x6c, 0x11], most.to_be_bytes()[1..].to_vec(), nums(&[0, 0])]);
        let desc = join(&[vec![3, 3 + 2 + config.len() as u8 + 3, 0, 1, 0, 4, config.len() as u8], config, vec![6, 1, 2]]);
        let esds = boxed(b"esds", &join(&[nums(&[0]), desc]));
        let entry = boxed(b"mp4v", &join(&[vec![0, 0, 0, 0, 0, 0, 0, 1], nums(&[0; 4]), (w as u16).to_be_bytes().to_vec(), (h as u16).to_be_bytes().to_vec(),
            nums(&[0x48_0000, 0x48_0000, 0]), vec![0, 1], vec![0; 32], vec![0, 24, 0xff, 0xff], esds]));
        let list = |name: &[u8; 4], head: &[u32], v: Vec<u32>| boxed(name, &nums(&[head, &v].concat()));
        let stbl = boxed(b"stbl", &join(&[
            boxed(b"stsd", &join(&[nums(&[0, 1]), entry])),
            list(b"stts", &[0, n], gaps.iter().flat_map(|g| [1, *g]).collect()),
            boxed(b"stsc", &nums(&[0, 1, 1, 1, 1])),
            list(b"stsz", &[0, 0, n], f.iter().map(|f| f.1).collect()),
            list(b"stco", &[0, n], f.iter().map(|f| f.0).collect()),
        ]));
        let dinf = boxed(b"dinf", &boxed(b"dref", &join(&[nums(&[0, 1]), boxed(b"url ", &nums(&[1]))])));
        let minf = boxed(b"minf", &join(&[boxed(b"vmhd", &nums(&[1, 0, 0])), dinf, stbl]));
        let trak = boxed(b"trak", &join(&[tkhd, boxed(b"mdia", &join(&[mdhd, hdlr, minf]))]));
        self.out.write_all(&boxed(b"moov", &join(&[mvhd, trak])))?;
        self.out.seek(SeekFrom::Start(START - 8))?;
        self.out.write_all(&nums(&[(self.at - START + 8) as u32]))?;
        self.out.sync_all()?;
        Ok(length)
    }
}

/// Un vídeo de los de arriba, para verlo.
pub(crate) struct Reader { file: File, pub length: u32, frames: Vec<(u32, u32, u32)> }

/// El contenido de la caja `name` dentro de `d`.
fn inside<'a>(mut d: &'a [u8], name: &[u8; 4]) -> Option<&'a [u8]> {
    while d.len() >= 8 {
        let n = u32::from_be_bytes(d[..4].try_into().ok()?) as usize;
        if n < 8 || n > d.len() { return None; }
        if &d[4..8] == name { return Some(&d[8..n]); }
        d = &d[n..];
    }
    None
}

impl Reader {
    /// `None` si no es un vídeo que sepamos leer.
    pub fn open(path: &std::path::Path) -> Option<Reader> {
        let mut file = File::open(path).ok()?;
        let total = file.metadata().ok()?.len();
        let mut at = 0u64;
        let index = loop {
            let mut h = [0u8; 8];
            file.seek(SeekFrom::Start(at)).ok()?;
            file.read_exact(&mut h).ok()?;
            let n = u64::from(u32::from_be_bytes(h[..4].try_into().ok()?));
            if n < 8 || at + n > total { return None; }
            if &h[4..] == b"moov" {
                if n > 64 << 20 { return None; }
                let mut v = vec![0; n as usize - 8];
                file.read_exact(&mut v).ok()?;
                break v;
            }
            at += n;
        };
        let stbl = [b"trak", b"mdia", b"minf", b"stbl"].into_iter().try_fold(&index[..], |d, n| inside(d, n))?;
        let list = |name: &[u8; 4], skip: usize| -> Option<Vec<u32>> { Some(inside(stbl, name)?.get(skip..)?.chunks_exact(4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]])).collect()) };
        if inside(stbl, b"stsd")?.get(12..16)? != b"mp4v" { return None; }
        let (sizes, places, gaps) = (list(b"stsz", 12)?, list(b"stco", 8)?, list(b"stts", 8)?);
        if sizes.is_empty() || sizes.len() != places.len() { return None; }
        let (mut ms, mut frames) = (0u32, vec![]);
        let mut times = gaps.chunks_exact(2).flat_map(|g| std::iter::repeat_n(g[1], g[0].min(1 << 20) as usize));
        for (p, n) in places.into_iter().zip(sizes) {
            if u64::from(p) + u64::from(n) > total { return None; }
            frames.push((p, n, ms));
            ms = ms.saturating_add(times.next()?);
        }
        Some(Reader { file, length: ms, frames })
    }
    /// Qué fotograma toca en ese milisegundo.
    pub fn at(&self, ms: u32) -> usize { self.frames.partition_point(|f| f.2 <= ms).saturating_sub(1) }
    pub fn jpeg(&mut self, i: usize) -> Option<Vec<u8>> {
        let (at, n, _) = *self.frames.get(i)?;
        let mut v = vec![0; n as usize];
        self.file.seek(SeekFrom::Start(at.into())).ok()?;
        self.file.read_exact(&mut v).ok()?;
        Some(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lo_grabado_se_vuelve_a_leer() {
        let p = std::env::temp_dir().join(format!("asteroid-film-{}.mp4", std::process::id()));
        let mut w = Writer::create(File::create(&p).unwrap(), (64, 48)).unwrap();
        for (i, ms) in [0u32, 40, 75, 75, 200].into_iter().enumerate() { w.frame(&vec![i as u8; 10 + i], ms).unwrap(); }
        assert_eq!(w.frames(), 5);
        let length = w.finish().unwrap();
        let mut r = Reader::open(&p).unwrap();
        assert_eq!((r.length, length), (250, 250));
        assert_eq!([0, 39, 40, 75, 76, 199, 5000].map(|t| r.at(t)), [0, 0, 1, 2, 3, 3, 4]);
        assert_eq!(r.jpeg(3).unwrap(), vec![3; 13]);
        std::fs::write(&p, b"nada").unwrap();
        assert!(Reader::open(&p).is_none());
        let _ = std::fs::remove_file(&p);
    }
}
