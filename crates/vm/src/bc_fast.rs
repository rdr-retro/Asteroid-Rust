//! BouncyCastle deprisa. Muchas apps de Android 2 a 4 llevan dentro su propia
//! copia, a veces con otro paquete, porque el TLS de aquellos teléfonos se
//! quedó viejo. Interpretado, descifrar un megabyte son millones de pasos; aquí
//! se hace de golpe con las mismas cuentas y los mismos campos. Lo que no
//! encaje exactamente lo hace su código, como siempre.
use super::*;
use aes::cipher::{generic_array::GenericArray, BlockEncrypt, KeyInit};
use ghash::{universal_hash::UniversalHash, GHash};

const KEPT: &str = "asteroid:";
const GCM: &str = "/crypto/modes/GCMBlockCipher;";
const AES: [&str; 2] = ["/crypto/engines/AESEngine;", "/crypto/engines/AESFastEngine;"];
const BYTES: &str = "([BII[BI)I";
const BLOCK: &str = "([BI[BI)I";

enum Key { K128(aes::Aes128), K192(aes::Aes192), K256(aes::Aes256) }
impl Key {
    fn new(k: &[u8]) -> Option<Key> {
        Some(match k.len() {
            16 => Key::K128(aes::Aes128::new_from_slice(k).ok()?),
            24 => Key::K192(aes::Aes192::new_from_slice(k).ok()?),
            32 => Key::K256(aes::Aes256::new_from_slice(k).ok()?),
            _ => return None,
        })
    }
    fn block(&self, b: &mut [u8; 16]) {
        let b = GenericArray::from_mut_slice(b);
        match self { Key::K128(c) => c.encrypt_block(b), Key::K192(c) => c.encrypt_block(b), Key::K256(c) => c.encrypt_block(b) }
    }
    /// Los contadores de varios bloques a la vez.
    fn blocks(&self, b: &mut [u8]) {
        // SAFETY: `GenericArray<u8, U16>` son 16 bytes seguidos sin más requisitos.
        let b = unsafe { std::slice::from_raw_parts_mut(b.as_mut_ptr().cast::<GenericArray<u8, aes::cipher::consts::U16>>(), b.len() / 16) };
        match self { Key::K128(c) => c.encrypt_blocks(b), Key::K192(c) => c.encrypt_blocks(b), Key::K256(c) => c.encrypt_blocks(b) }
    }
}

/// La última clave preparada.
#[derive(Default)]
pub(crate) struct Ready { key: Vec<u8>, made: Option<Key>, pub(crate) later: Vec<String> }

pub(crate) fn ours(class: &str) -> bool { class.ends_with(GCM) || AES.iter().any(|a| class.ends_with(a)) }

impl Vm {
    /// Una clase recién cargada: si es de las que se saben hacer, sus métodos
    /// pasan por aquí y los suyos quedan guardados.
    pub(crate) fn bc_patch(&mut self, class: &str) {
        let (name, sig, fields): (_, _, &[(&str, &str)]) = if class.ends_with(GCM) {
            ("processBytes", BYTES, &[("bufBlock", "[B"), ("bufOff", "I"), ("macSize", "I"), ("totalLength", "J"), ("counter", "[B"), ("S", "[B"), ("H", "[B"), ("blocksRemaining", "I"), ("forEncryption", "Z")])
        } else { ("processBlock", BLOCK, &[("WorkingKey", "[[I"), ("ROUNDS", "I"), ("forEncryption", "Z")]) };
        let Some(info) = self.classes.get_mut(class) else { return };
        // Otra versión con otros campos: se queda como está.
        if !fields.iter().all(|f| info.instance_fields.iter().any(|i| i.name == f.0 && i.type_desc == f.1)) { return; }
        let Some(m) = info.methods.iter_mut().find(|m| m.name == name && m.signature == sig) else { return };
        m.name = format!("{KEPT}{name}");
        self.mini_add(class, name, sig, 1);
        self.log_framework(format!("BouncyCastle: {class} en nativo"));
    }

    fn obj_long(&self, h: u32, class: &str, name: &str) -> u64 {
        u64::from(self.obj_field(h, class, name, "J")) | u64::from(self.obj_field(h, class, &format!("{name}#hi"), "J")) << 32
    }
    fn set_obj_long(&mut self, h: u32, class: &str, name: &str, v: u64) {
        self.set_obj_field(h, class, name, "J", v as u32);
        self.set_obj_field(h, class, &format!("{name}#hi"), "J", (v >> 32) as u32);
    }

    /// La clave de un `AESEngine` preparado para cifrar.
    fn bc_key(&mut self, engine: u32) -> Option<()> {
        let class = self.object_class(engine).filter(|c| AES.iter().any(|a| c.ends_with(a)))?.to_string();
        if self.obj_field(engine, &class, "forEncryption", "Z") == 0 { return None; }
        let table = self.obj_field(engine, &class, "WorkingKey", "[[I");
        let words = match self.obj_field(engine, &class, "ROUNDS", "I") { 10 => 4, 12 => 6, 14 => 8, _ => return None };
        let mut key = Vec::with_capacity(words * 4);
        for w in 0..words {
            let row = self.array_get_at(table, w / 4).ok()? as u32;
            key.extend((self.array_get_at(row, w % 4).ok()? as u32).to_le_bytes());
        }
        if self.bc.key != key || self.bc.made.is_none() { (self.bc.made, self.bc.key) = (Key::new(&key), key); }
        self.bc.made.is_some().then_some(())
    }

    pub(crate) fn bc_call(&mut self, declaring: &str, args: &[u32], sig: &str, name: &str) -> Result<Outcome, VmError> {
        let done = if name == "processBlock" { self.bc_block(args) } else { self.bc_gcm(declaring, args)? };
        match done { Some(n) => Ok(Outcome::ReturnInt(n as i32)), None => self.call_instance(args[0], &format!("{KEPT}{name}"), sig, args) }
    }

    fn bc_block(&mut self, a: &[u32]) -> Option<usize> {
        self.bc_key(a[0])?;
        let mut b: [u8; 16] = self.bytes_of(a[1], a[2] as usize, 16).ok()?.try_into().ok()?;
        if (a[4] as usize).checked_add(16)? > self.array_len(a[3])? { return None; }
        self.bc.made.as_ref()?.block(&mut b);
        self.write_byte_array(a[3], a[4] as usize, &b);
        Some(16)
    }

    /// `processBytes`: los bloques enteros de una vez. `None`: que lo haga todo
    /// su código.
    fn bc_gcm(&mut self, class: &str, a: &[u32]) -> Result<Option<usize>, VmError> {
        let (me, input, output) = (a[0], a[1], a[4]);
        let (mut at, mut left, to) = (a[2] as usize, a[3] as usize, a[5] as usize);
        if left < 64 || at.checked_add(left).is_none_or(|e| self.array_len(input).is_none_or(|n| e > n)) { return Ok(None); }
        let mut out = 0;
        let long = |vm: &Vm| vm.obj_long(me, class, "totalLength");
        // El primer bloque prepara el resto de campos: ese lo hace el suyo.
        while long(self) == 0 && left > 0 {
            let room = self.array_len(self.obj_field(me, class, "bufBlock", "[B")).unwrap_or(0).saturating_sub(self.obj_field(me, class, "bufOff", "I") as usize).max(1).min(left);
            match self.call_instance(me, &format!("{KEPT}processBytes"), BYTES, &[me, input, at as u32, room as u32, output, (to + out) as u32])? {
                Outcome::ReturnInt(n) => out += n as usize,
                _ => return Ok(Some(out)),
            }
            at += room;
            left -= room;
        }
        if left > 0 {
            let n = match self.bc_gcm_rest(class, me, (input, at, left), (output, to + out)) {
                Some(n) => n,
                None => match self.call_instance(me, &format!("{KEPT}processBytes"), BYTES, &[me, input, at as u32, left as u32, output, (to + out) as u32])? { Outcome::ReturnInt(n) => n as usize, _ => 0 },
            };
            out += n;
        }
        Ok(Some(out))
    }

    fn bc_gcm_rest(&mut self, class: &str, me: u32, (input, at, left): (u32, usize, usize), (output, to): (u32, usize)) -> Option<usize> {
        let get = |vm: &Vm, n: &str, t: &str| vm.obj_field(me, class, n, t);
        let engine = class.strip_suffix("modes/GCMBlockCipher;").map(|p| self.obj_field(me, class, "cipher", &format!("{p}BlockCipher;")))?;
        self.bc_key(engine)?;
        let sealing = get(self, "forEncryption", "Z") != 0;
        let (buf, have, mac) = (get(self, "bufBlock", "[B"), get(self, "bufOff", "I") as usize, get(self, "macSize", "I") as usize);
        let size = self.array_len(buf)?;
        if have >= size || size != if sealing { 16 } else { 16 + mac } { return None; }
        let mut data = self.bytes_of(buf, 0, have).ok()?;
        data.extend(self.bytes_of(input, at, left).ok()?);
        // Un bloque sale cuando el búfer se llena; al abrir, lo último puede ser el sello.
        let keep = size - 16;
        let n = if data.len() < size { 0 } else { (data.len() - keep) / 16 };
        let spare = get(self, "blocksRemaining", "I") as usize;
        if n > spare || to.checked_add(n * 16)? > self.array_len(output)? { return None; }
        let (counter, seal, h) = (get(self, "counter", "[B"), get(self, "S", "[B"), get(self, "H", "[B"));
        let mut count: [u8; 16] = self.bytes_of(counter, 0, 16).ok()?.try_into().ok()?;
        let s: [u8; 16] = self.bytes_of(seal, 0, 16).ok()?.try_into().ok()?;
        let h: [u8; 16] = self.bytes_of(h, 0, 16).ok()?.try_into().ok()?;
        let total = self.obj_long(me, class, "totalLength");
        let mut done = vec![0u8; n * 16];
        let mut low = u32::from_be_bytes([count[12], count[13], count[14], count[15]]);
        for b in done.chunks_exact_mut(16) {
            low = low.wrapping_add(1);
            count[12..].copy_from_slice(&low.to_be_bytes());
            b.copy_from_slice(&count);
        }
        self.bc.made.as_ref()?.blocks(&mut done);
        for (d, s) in done.iter_mut().zip(&data) { *d ^= s; }
        let mut g = GHash::new(GenericArray::from_slice(&h));
        // Lo sumado hasta ahora entra con el primer bloque.
        let cipher = if sealing { &done[..] } else { &data[..n * 16] };
        if n > 0 {
            let first: [u8; 16] = std::array::from_fn(|i| cipher[i] ^ s[i]);
            g.update(&[*GenericArray::from_slice(&first)]);
            g.update_padded(&cipher[16..]);
            let s = g.finalize();
            self.write_byte_array(seal, 0, s.as_slice());
            self.write_byte_array(counter, 0, &count);
            self.write_byte_array(output, to, &done);
        }
        self.write_byte_array(buf, 0, &data[n * 16..]);
        self.set_obj_field(me, class, "bufOff", "I", (data.len() - n * 16) as u32);
        self.set_obj_field(me, class, "blocksRemaining", "I", (spare - n) as u32);
        self.set_obj_long(me, class, "totalLength", total + n as u64 * 16);
        Some(n * 16)
    }
}
