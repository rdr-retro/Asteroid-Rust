//! Lector de Ogg Vorbis, hecho a partir de la especificación (Vorbis I): es
//! como guardan sus sonidos las apps de Android. Solo lo que usan: suelo de
//! tipo 1, los tres residuos, mono o estéreo. Nada de esto se fía del archivo.

/// Muestras entre -1 y 1 por canal, y su frecuencia.
pub struct Sound { pub rate: u32, pub channels: Vec<Vec<f32>> }

/// Más que esto no es un efecto: no se carga entero en memoria.
const LONGEST: usize = 48_000 * 60 * 10;

// ---- Ogg ----

/// Los paquetes del archivo y la posición final que dice su última página.
fn packets(d: &[u8]) -> Option<(Vec<Vec<u8>>, u64)> {
    let (mut out, mut open, mut at, mut end) = (Vec::new(), Vec::new(), 0, 0);
    while let Some(h) = d.get(at..at + 27) {
        if &h[..4] != b"OggS" { break; }
        let granule = u64::from_le_bytes(h[6..14].try_into().ok()?);
        if granule != u64::MAX { end = granule; }
        let sizes = d.get(at + 27..at + 27 + h[26] as usize)?;
        at += 27 + sizes.len();
        for s in sizes {
            open.extend_from_slice(d.get(at..at + *s as usize)?);
            at += *s as usize;
            if *s < 255 { out.push(std::mem::take(&mut open)); }
        }
    }
    (out.len() >= 3).then_some((out, end))
}

// ---- Bits, del menos significativo al más ----

struct Bits<'a> { d: &'a [u8], at: usize, over: bool }
impl Bits<'_> {
    fn get(&mut self, n: u32) -> u32 {
        let mut v = 0;
        for i in 0..n {
            let Some(b) = self.d.get(self.at >> 3) else { self.over = true; return 0 };
            v |= u32::from(b >> (self.at & 7) & 1) << i;
            self.at += 1;
        }
        v
    }
    fn flag(&mut self) -> bool { self.get(1) != 0 }
}
/// Bits que hacen falta para escribir `v`.
fn ilog(v: u32) -> u32 { 32 - v.leading_zeros() }

// ---- Libros de códigos ----

struct Book { dims: usize, tree: Vec<[i32; 2]>, full: Vec<bool>, values: Vec<f32> }
/// Aún sin nada en esa rama del árbol. Las hojas son números negativos.
const EMPTY: i32 = 0;

impl Book {
    fn read(b: &mut Bits) -> Option<Book> {
        if b.get(24) != 0x56_4342 { return None; }
        let (dims, entries) = (b.get(16) as usize, b.get(24) as usize);
        if dims == 0 || entries == 0 || entries > 1 << 16 { return None; }
        let mut long = vec![0u8; entries];
        if b.flag() {
            let (mut at, mut l) = (0, b.get(5) + 1);
            while at < entries {
                let n = b.get(ilog((entries - at) as u32)) as usize;
                if at + n > entries || l > 32 || b.over { return None; }
                long[at..at + n].fill(l as u8);
                (at, l) = (at + n, l + 1);
            }
        } else {
            let sparse = b.flag();
            for l in &mut long { if !sparse || b.flag() { *l = b.get(5) as u8 + 1; } }
        }
        let mut book = Book { dims, tree: vec![[EMPTY; 2]], full: vec![false], values: vec![] };
        for (i, l) in long.iter().enumerate().filter(|(_, l)| **l > 0) { if !book.hang(0, *l, i) { return None; } }
        let kind = b.get(4);
        if kind == 0 { return Some(book); }
        if kind > 2 { return None; }
        let unpack = |v: u32| { let m = (v & 0x1f_ffff) as f64 * if v >> 31 != 0 { -1.0 } else { 1.0 }; (m * 2f64.powi((v >> 21 & 0x3ff) as i32 - 788)) as f32 };
        let (low, step, bits, chained) = (unpack(b.get(32)), unpack(b.get(32)), b.get(4) + 1, b.flag());
        let n = if kind == 2 { entries * dims } else {
            let mut r = 1usize;
            while (r + 1).checked_pow(dims as u32).is_some_and(|p| p <= entries) { r += 1; }
            r
        };
        if entries * dims > 1 << 21 || n > 1 << 21 { return None; }
        let steps: Vec<f32> = (0..n).map(|_| b.get(bits) as f32).collect();
        if b.over { return None; }
        for e in 0..entries {
            let (mut last, mut div) = (0.0, 1);
            for i in 0..dims {
                let v = steps[if kind == 1 { e / div % n } else { e * dims + i }] * step + low + last;
                if chained { last = v; }
                book.values.push(v);
                if kind == 1 { div = div.saturating_mul(n); }
            }
        }
        Some(book)
    }

    /// Cuelga una hoja a esa profundidad, lo más a la izquierda que quepa.
    fn hang(&mut self, node: usize, depth: u8, entry: usize) -> bool {
        if self.full[node] { return false; }
        for side in 0..2 {
            let next = self.tree[node][side];
            let done = if depth == 1 {
                if next == EMPTY { self.tree[node][side] = -(entry as i32) - 1; true } else { false }
            } else if next < 0 { false } else {
                let next = if next == EMPTY { self.tree.push([EMPTY; 2]); self.full.push(false); let n = self.tree.len() - 1; self.tree[node][side] = n as i32; n } else { next as usize };
                self.hang(next, depth - 1, entry)
            };
            if done {
                self.full[node] = self.tree[node].iter().all(|n| *n < 0 || *n > 0 && self.full[*n as usize]);
                return true;
            }
        }
        false
    }

    fn entry(&self, b: &mut Bits) -> Option<usize> {
        let mut node = 0;
        loop {
            let side = b.get(1) as usize;
            if b.over { return None; }
            match self.tree[node][side] {
                EMPTY if self.tree.len() == 1 => return Some((-self.tree[0][0] - 1).max(0) as usize),
                EMPTY => return None,
                n if n < 0 => return Some((-n - 1) as usize),
                n => node = n as usize,
            }
        }
    }
    fn vector(&self, b: &mut Bits) -> Option<&[f32]> { let e = self.entry(b)?; self.values.get(e * self.dims..(e + 1) * self.dims) }
}

// ---- Suelo: la forma del espectro ----

struct Class { dims: usize, bits: u32, master: usize, books: Vec<Option<usize>> }
struct Floor { parts: Vec<usize>, classes: Vec<Class>, mult: i32, xs: Vec<i32>, order: Vec<usize> }

impl Floor {
    fn read(b: &mut Bits, books: usize) -> Option<Floor> {
        if b.get(16) != 1 { return None; }
        let parts: Vec<usize> = (0..b.get(5)).map(|_| b.get(4) as usize).collect();
        let mut classes = vec![];
        for _ in 0..parts.iter().max().map_or(0, |m| m + 1) {
            let (dims, bits) = (b.get(3) as usize + 1, b.get(2));
            let master = if bits > 0 { b.get(8) as usize } else { 0 };
            let sub: Vec<Option<usize>> = (0..1 << bits).map(|_| (b.get(8) as usize).checked_sub(1)).collect();
            if master >= books || sub.iter().flatten().any(|s| *s >= books) { return None; }
            classes.push(Class { dims, bits, master, books: sub });
        }
        let (mult, range) = (b.get(2) as i32 + 1, b.get(4));
        let mut xs = vec![0, 1 << range];
        for p in &parts { for _ in 0..classes[*p].dims { xs.push(b.get(range) as i32); } }
        let mut order: Vec<usize> = (0..xs.len()).collect();
        order.sort_by_key(|i| xs[*i]);
        if b.over || order.windows(2).any(|w| xs[w[0]] == xs[w[1]]) { return None; }
        Some(Floor { parts, classes, mult, xs, order })
    }

    /// Las alturas de un bloque; `None`, canal en silencio.
    fn heights(&self, b: &mut Bits, books: &[Book]) -> Option<Vec<i32>> {
        if !b.flag() { return None; }
        let bits = ilog([256, 128, 86, 64][self.mult as usize - 1] - 1);
        let mut y = vec![b.get(bits) as i32, b.get(bits) as i32];
        for p in &self.parts {
            let c = &self.classes[*p];
            let mut v = if c.bits > 0 { books[c.master].entry(b)? } else { 0 };
            for _ in 0..c.dims {
                let book = c.books[v & ((1 << c.bits) - 1)];
                v >>= c.bits;
                y.push(match book { Some(k) => books[k].entry(b)? as i32, None => 0 });
            }
        }
        (!b.over).then_some(y)
    }

    /// Multiplica `out` por la curva.
    fn shape(&self, y: &[i32], out: &mut [f32]) {
        let range = [256, 128, 86, 64][self.mult as usize - 1];
        let (mut fin, mut used) = (y.to_vec(), vec![true; y.len()]);
        for i in 2..y.len() {
            let x = self.xs[i];
            let near = |below: bool| (0..i).filter(|k| (self.xs[*k] < x) == below).min_by_key(|k| (self.xs[*k] - x).abs()).unwrap_or(0);
            let (l, h) = (near(true), near(false));
            let (dy, adx) = (fin[h] - fin[l], (self.xs[h] - self.xs[l]).max(1));
            let guess = fin[l] + dy.signum() * (dy.abs() * (x - self.xs[l]) / adx);
            let (above, below) = (range - guess, guess);
            let v = y[i];
            used[i] = v != 0;
            fin[i] = if v == 0 { guess } else {
                (used[l], used[h]) = (true, true);
                if v >= above.min(below) * 2 { if above > below { v - below + guess } else { guess - v + above - 1 } }
                else if v & 1 != 0 { guess - (v + 1) / 2 } else { guess + v / 2 }
            };
        }
        let n = out.len() as i32;
        // 256 alturas: 7/256 de década cada una.
        let gain = |y: i32| 10f32.powf((y.clamp(0, 255) - 255) as f32 * 7.0 / 256.0);
        let mut from = (0, fin[self.order[0]] * self.mult);
        let mut line = |(x0, y0): (i32, i32), (x1, y1): (i32, i32)| {
            let (dx, dy) = ((x1 - x0).max(1), y1 - y0);
            let (base, step) = (dy / dx, if dy < 0 { -1 } else { 1 });
            let (rest, mut err, mut y) = (dy.abs() - base.abs() * dx, 0, y0);
            for x in x0..x1.min(n) {
                out[x as usize] *= gain(y);
                err += rest;
                y += base;
                if err >= dx { err -= dx; y += step; }
            }
        };
        for i in self.order[1..].iter().filter(|i| used[**i]) {
            let to = (self.xs[*i], fin[*i] * self.mult);
            line(from, to);
            from = to;
        }
        if from.0 < n { line(from, (n, from.1)); }
    }
}

// ---- Residuo: el detalle ----

struct Residue { kind: u32, begin: usize, end: usize, part: usize, classes: usize, book: usize, books: Vec<[Option<usize>; 8]> }

impl Residue {
    fn read(b: &mut Bits, books: &[Book]) -> Option<Residue> {
        let kind = b.get(16);
        let (begin, end, part, classes, book) = (b.get(24) as usize, b.get(24) as usize, b.get(24) as usize + 1, b.get(6) as usize + 1, b.get(8) as usize);
        let cascade: Vec<u32> = (0..classes).map(|_| { let low = b.get(3); low | if b.flag() { b.get(5) << 3 } else { 0 } }).collect();
        let list: Vec<[Option<usize>; 8]> = cascade.iter().map(|c| std::array::from_fn(|i| (c >> i & 1 != 0).then(|| b.get(8) as usize))).collect();
        let good = kind <= 2 && begin <= end && book < books.len() && !b.over && list.iter().flatten().flatten().all(|k| books.get(*k).is_some_and(|b| !b.values.is_empty()));
        good.then_some(Residue { kind, begin, end, part, classes, book, books: list })
    }

    /// Suma el residuo a cada canal de `out`. Un paquete corto deja lo que haya.
    fn add(&self, b: &mut Bits, books: &[Book], out: &mut [&mut Vec<f32>], quiet: &[bool]) {
        if self.kind == 2 {
            if quiet.iter().all(|q| *q) { return; }
            let n = out.len();
            let mut all = vec![0.0; out.iter().map(|v| v.len()).sum()];
            self.run(b, books, &mut [&mut all], &[false]);
            for (c, v) in out.iter_mut().enumerate() { for (i, s) in v.iter_mut().enumerate() { *s += all[i * n + c]; } }
        } else { self.run(b, books, out, quiet); }
    }

    fn run(&self, b: &mut Bits, books: &[Book], out: &mut [&mut Vec<f32>], quiet: &[bool]) -> Option<()> {
        let size = out.first()?.len();
        let (begin, end) = (self.begin.min(size), self.end.min(size));
        let parts = (end - begin) / self.part;
        let words = books[self.book].dims;
        let mut class = vec![vec![0usize; parts + words]; out.len()];
        for pass in 0..8 {
            let mut at = 0;
            while at < parts {
                if pass == 0 {
                    for c in (0..out.len()).filter(|c| !quiet[*c]) {
                        let mut v = books[self.book].entry(b)?;
                        for i in (0..words).rev() { class[c][at + i] = v % self.classes; v /= self.classes; }
                    }
                }
                for p in at..(at + words).min(parts) {
                    for c in (0..out.len()).filter(|c| !quiet[*c]) {
                        let Some(k) = self.books[class[c][p]][pass] else { continue };
                        let (book, v) = (&books[k], &mut out[c][begin + p * self.part..][..self.part]);
                        let step = self.part / book.dims;
                        if self.kind == 0 { for i in 0..step { for (d, s) in book.vector(b)?.iter().enumerate() { v[i + d * step] += s; } } }
                        else { for group in v.chunks_mut(book.dims) { for (o, s) in group.iter_mut().zip(book.vector(b)?) { *o += s; } } }
                    }
                }
                at += words;
            }
        }
        Some(())
    }
}

// ---- Del espectro al sonido ----

/// Transformada rápida, en su sitio. El tamaño es potencia de dos.
fn fft(v: &mut [(f32, f32)]) {
    let n = v.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 { j ^= bit; bit >>= 1; }
        j |= bit;
        if i < j { v.swap(i, j); }
    }
    let mut len = 2;
    while len <= n {
        let turn: Vec<(f32, f32)> = (0..len / 2).map(|k| { let (s, c) = (-std::f64::consts::TAU * k as f64 / len as f64).sin_cos(); (c as f32, s as f32) }).collect();
        for block in v.chunks_mut(len) {
            let (a, b) = block.split_at_mut(len / 2);
            for ((x, y), (c, s)) in a.iter_mut().zip(b).zip(&turn) {
                let t = (y.0 * c - y.1 * s, y.0 * s + y.1 * c);
                (*x, *y) = ((x.0 + t.0, x.1 + t.1), (x.0 - t.0, x.1 - t.1));
            }
        }
        len *= 2;
    }
}

/// MDCT inversa: `m` valores del espectro, `2m` muestras.
fn imdct(x: &[f32]) -> Vec<f32> {
    let m = x.len();
    let twist = |k: usize| { let (s, c) = (-std::f64::consts::PI * (8 * k + 1) as f64 / (8 * m) as f64).sin_cos(); (c as f32, s as f32) };
    let by = |a: (f32, f32), b: (f32, f32)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
    let mut t: Vec<(f32, f32)> = (0..m / 2).map(|k| by((x[2 * k], x[m - 1 - 2 * k]), twist(k))).collect();
    fft(&mut t);
    let mut u = vec![0.0; m];
    for (k, v) in t.into_iter().enumerate() { let y = by(v, twist(k)); u[2 * k] = y.0; u[m - 1 - 2 * k] = -y.1; }
    (0..2 * m).map(|i| if i < m / 2 { u[i + m / 2] } else if i < 3 * m / 2 { -u[3 * m / 2 - 1 - i] } else { -u[i - 3 * m / 2] }).collect()
}

/// La subida de una ventana de `n` pasos.
fn slope(i: usize, n: usize) -> f32 { let s = ((i as f32 + 0.5) / n as f32 * std::f32::consts::FRAC_PI_2).sin(); (s * s * std::f32::consts::FRAC_PI_2).sin() }

// ---- Todo junto ----

struct Mapping { steps: Vec<(usize, usize)>, mux: Vec<usize>, subs: Vec<(usize, usize)> }

pub fn decode(file: &[u8]) -> Option<Sound> {
    let (all, end) = packets(file)?;
    let id = &all[0];
    if id.len() < 30 || &id[..7] != b"\x01vorbis" || !all[2].starts_with(b"\x05vorbis") { return None; }
    let (channels, rate) = (id[11] as usize, u32::from_le_bytes(id[12..16].try_into().ok()?));
    let sizes = [1usize << (id[28] & 15), 1 << (id[28] >> 4)];
    if !(1..=2).contains(&channels) || !(4_000..=192_000).contains(&rate) || sizes[0] < 64 || sizes[0] > sizes[1] || sizes[1] > 8192 { return None; }

    let mut b = Bits { d: &all[2][7..], at: 0, over: false };
    let books = (0..b.get(8) + 1).map(|_| Book::read(&mut b)).collect::<Option<Vec<_>>>()?;
    for _ in 0..b.get(6) + 1 { b.get(16); }
    let floors = (0..b.get(6) + 1).map(|_| Floor::read(&mut b, books.len())).collect::<Option<Vec<_>>>()?;
    let residues = (0..b.get(6) + 1).map(|_| Residue::read(&mut b, &books)).collect::<Option<Vec<_>>>()?;
    let mut maps = vec![];
    for _ in 0..b.get(6) + 1 {
        if b.get(16) != 0 { return None; }
        let subs = if b.flag() { b.get(4) as usize + 1 } else { 1 };
        let bits = ilog(channels as u32 - 1);
        let steps: Vec<(usize, usize)> = if b.flag() { (0..b.get(8) + 1).map(|_| (b.get(bits) as usize, b.get(bits) as usize)).collect() } else { vec![] };
        b.get(2);
        let mux: Vec<usize> = (0..channels).map(|_| if subs > 1 { b.get(4) as usize } else { 0 }).collect();
        let subs: Vec<(usize, usize)> = (0..subs).map(|_| { b.get(8); (b.get(8) as usize, b.get(8) as usize) }).collect();
        let good = steps.iter().all(|s| s.0 < channels && s.1 < channels && s.0 != s.1) && mux.iter().all(|m| *m < subs.len()) && subs.iter().all(|s| s.0 < floors.len() && s.1 < residues.len());
        if !good || b.over { return None; }
        maps.push(Mapping { steps, mux, subs });
    }
    let modes: Vec<(bool, usize)> = (0..b.get(6) + 1).map(|_| { let long = b.flag(); b.get(32); (long, b.get(8) as usize) }).collect();
    if b.over || modes.iter().any(|m| m.1 >= maps.len()) { return None; }

    let mut out = vec![Vec::new(); channels];
    let mut before: Option<Vec<Vec<f32>>> = None;
    for p in &all[3..] {
        let mut b = Bits { d: p, at: 0, over: false };
        if b.flag() || p.is_empty() { continue; }
        let Some(&(long, map)) = modes.get(b.get(ilog(modes.len() as u32 - 1)) as usize) else { continue };
        let (n, map) = (sizes[long as usize], &maps[map]);
        let (wide_before, wide_after) = if long { (b.flag(), b.flag()) } else { (true, true) };
        let shapes: Vec<Option<Vec<i32>>> = (0..channels).map(|c| floors[map.subs[map.mux[c]].0].heights(&mut b, &books)).collect();
        let mut quiet: Vec<bool> = shapes.iter().map(Option::is_none).collect();
        for (m, a) in &map.steps { if !quiet[*m] || !quiet[*a] { (quiet[*m], quiet[*a]) = (false, false); } }
        let mut spectra = vec![vec![0.0f32; n / 2]; channels];
        for (s, sub) in map.subs.iter().enumerate() {
            let hush: Vec<bool> = (0..channels).filter(|c| map.mux[*c] == s).map(|c| quiet[c]).collect();
            let mut own: Vec<&mut Vec<f32>> = spectra.iter_mut().enumerate().filter(|(c, _)| map.mux[*c] == s).map(|(_, v)| v).collect();
            residues[sub.1].add(&mut b, &books, &mut own, &hush);
        }
        for (m, a) in map.steps.iter().rev() {
            for i in 0..n / 2 {
                let (x, y) = (spectra[*m][i], spectra[*a][i]);
                (spectra[*m][i], spectra[*a][i]) = match (x > 0.0, y > 0.0) { (true, true) => (x, x - y), (true, false) => (x + y, x), (false, true) => (x, x + y), (false, false) => (x - y, x) };
            }
        }
        // La ventana: los lados que tocan con un bloque corto son más bruscos.
        let side = |wide: bool| if long && !wide { (n / 4 - sizes[0] / 4, sizes[0] / 2) } else { (0, n / 2) };
        let ((l, ln), (r, rn)) = (side(wide_before), side(wide_after));
        let window = |i: usize| -> f32 {
            if i < n / 2 { if i < l { 0.0 } else if i - l < ln { slope(i - l, ln) } else { 1.0 } }
            else { let k = n - 1 - i; if k < r { 0.0 } else if k - r < rn { slope(k - r, rn) } else { 1.0 } }
        };
        let window: Vec<f32> = (0..n).map(window).collect();
        let blocks: Vec<Vec<f32>> = spectra.into_iter().enumerate().map(|(c, mut s)| {
            match &shapes[c] { Some(y) => floors[map.subs[map.mux[c]].0].shape(y, &mut s), None => s.fill(0.0) }
            imdct(&s).into_iter().zip(&window).map(|(v, w)| v * w).collect()
        }).collect();
        if let Some(old) = &before {
            let was = old[0].len() * 2;
            let len = was / 4 + n / 4;
            for c in 0..channels {
                for i in 0..len {
                    let (a, k) = (old[c].get(i).copied().unwrap_or(0.0), (i + n / 2).checked_sub(len));
                    out[c].push(a + k.map_or(0.0, |k| blocks[c][k]));
                }
            }
        }
        before = Some(blocks.into_iter().map(|b| b[n / 2..].to_vec()).collect());
        if out[0].len() > LONGEST { return None; }
    }
    if end > 0 { for c in &mut out { c.truncate(end as usize); } }
    Some(Sound { rate, channels: out })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_imdct_rapida_es_la_de_la_formula() {
        let m = 32;
        let x: Vec<f32> = (0..m).map(|i| ((i * 37 % 11) as f32 - 5.0) / 5.0).collect();
        let fast = imdct(&x);
        for (n, v) in fast.iter().enumerate() {
            let slow: f64 = x.iter().enumerate().map(|(k, c)| *c as f64 * (std::f64::consts::PI / m as f64 * (n as f64 + 0.5 + m as f64 / 2.0) * (k as f64 + 0.5)).cos()).sum();
            assert!((slow as f32 - v).abs() < 1e-3, "{n}: {slow} {v}");
        }
    }

    #[test]
    fn la_basura_no_lo_tumba() {
        assert!(decode(b"").is_none() && decode(&[0x4f; 400]).is_none());
        let mut page = b"OggS\0\x02\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\x03\x07\x07\x07".to_vec();
        page.extend(b"\x01vorbis\x03vorbis\x05vorbis");
        assert!(decode(&page).is_none());
    }
}
