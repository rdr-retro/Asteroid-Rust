//! Operaciones de alto nivel de Parcel. Los datos se guardan en el mismo
//! búfer que consumen los primitivos y marshall(), nunca como handles de la VM.
use super::{MethodInfo, MethodKind, NativeFn, ObjectKind, Outcome, Vm, VmError};

const PARCEL: &str = "Landroid/os/Parcel;";
const ARRAYS: &[(&str, &str, usize)] = &[
    ("Byte", "[B", 1),
    ("Boolean", "[Z", 4),
    ("Char", "[C", 4),
    ("Int", "[I", 4),
    ("Long", "[J", 8),
    ("Float", "[F", 4),
    ("Double", "[D", 8),
];

fn invalid(message: impl Into<String>) -> VmError {
    VmError::Throw("Landroid/os/BadParcelableException;".into(), message.into())
}

fn object(result: Outcome) -> Result<u32, VmError> {
    match result {
        Outcome::ReturnObject(h) => Ok(h),
        _ => Err(invalid("Expected object in Parcel")),
    }
}

impl Vm {
    // Solo en el perfil moderno. Los perfiles del teléfono conservan sus
    // propias implementaciones DEX, que comparten los primitivos nativos.
    pub(crate) fn register_parcel17(&mut self) {
        let Some(info) = self.classes.get_mut(PARCEL) else {
            return;
        };
        let mut add = |name: &str, sig: &str| {
            if !info
                .methods
                .iter()
                .any(|m| m.name == name && m.signature == sig)
            {
                info.methods.push(MethodInfo {
                    name: name.into(),
                    signature: sig.into(),
                    access_flags: 1,
                    kind: MethodKind::Native(NativeFn::ParcelFn),
                });
            }
        };
        for &(name, desc, _) in ARRAYS {
            add(&format!("write{name}Array"), &format!("({desc})V"));
            add(&format!("read{name}Array"), &format!("({desc})V"));
            add(&format!("create{name}Array"), &format!("(){desc}"));
        }
        for (name, sig) in [
            ("writeByteArray", "([BII)V"),
            ("writeBoolean", "(Z)V"),
            ("readBoolean", "()Z"),
            ("writeNoException", "()V"),
            ("readException", "()V"),
            ("writeParcelable", "(Landroid/os/Parcelable;I)V"),
            (
                "readParcelable",
                "(Ljava/lang/ClassLoader;)Landroid/os/Parcelable;",
            ),
            (
                "readParcelable",
                "(Ljava/lang/ClassLoader;Ljava/lang/Class;)Ljava/lang/Object;",
            ),
            (
                "readParcelableCreator",
                "(Ljava/lang/ClassLoader;)Landroid/os/Parcelable$Creator;",
            ),
            (
                "readParcelableCreator",
                "(Ljava/lang/ClassLoader;Ljava/lang/Class;)Landroid/os/Parcelable$Creator;",
            ),
            ("writeTypedObject", "(Landroid/os/Parcelable;I)V"),
            (
                "readTypedObject",
                "(Landroid/os/Parcelable$Creator;)Ljava/lang/Object;",
            ),
            ("writeTypedList", "(Ljava/util/List;)V"),
            ("writeTypedList", "(Ljava/util/List;I)V"),
            (
                "createTypedArrayList",
                "(Landroid/os/Parcelable$Creator;)Ljava/util/ArrayList;",
            ),
            ("writeTypedArray", "([Landroid/os/Parcelable;I)V"),
            (
                "createTypedArray",
                "(Landroid/os/Parcelable$Creator;)[Ljava/lang/Object;",
            ),
            (
                "readTypedArray",
                "([Ljava/lang/Object;Landroid/os/Parcelable$Creator;)V",
            ),
            ("writeStringArray", "([Ljava/lang/String;)V"),
            ("createStringArray", "()[Ljava/lang/String;"),
            ("readStringArray", "([Ljava/lang/String;)V"),
            ("writeStringList", "(Ljava/util/List;)V"),
            ("createStringArrayList", "()Ljava/util/ArrayList;"),
        ] {
            add(name, sig);
        }
    }

    pub(super) fn parcel_available(&self, h: u32) -> usize {
        match self.object(h).map(|o| &o.kind) {
            Some(ObjectKind::RustParcel { pos, size, .. }) => size.saturating_sub((*pos + 3) & !3),
            _ => 0,
        }
    }

    // Antes de reservar, acotar el recuento por los bytes que aún se pueden
    // leer. Tanto las cadenas como los objetos llevan al menos una palabra.
    fn parcel_count(&mut self, h: u32, width: usize, pc: usize) -> Result<Option<usize>, VmError> {
        if self.parcel_available(h) < 4 {
            return Err(invalid("Missing array length"));
        }
        let n = self.parcel_get_u32(h, pc)? as i32;
        if n < 0 {
            return Ok(None);
        }
        let n = n as usize;
        if n > self.parcel_available(h) / width {
            return Err(invalid("Array length exceeds available data"));
        }
        Ok(Some(n))
    }

    fn parcel_write_array(&mut self, args: &[u32], width: usize, pc: usize) -> Result<(), VmError> {
        let h = args[0];
        let array = args.get(1).copied().unwrap_or(0);
        if array == 0 {
            return self.parcel_put_u32(h, u32::MAX, pc);
        }
        let Some(ObjectKind::Array { elems, .. }) = self.object(array).map(|o| &o.kind) else {
            return Err(VmError::BadHandle { handle: array, pc });
        };
        let len = elems.len();
        let start = args.get(2).copied().unwrap_or(0) as usize;
        let n = args.get(3).map_or(len, |&v| v as usize);
        if start > len || n > len - start {
            return Err(VmError::ArrayIndexOutOfBounds {
                index: if start > len { start as i32 } else { n as i32 },
                len,
                pc,
            });
        }
        let bytes = elems.read_le(start, n, width);
        self.parcel_put_u32(h, n as u32, pc)?;
        self.parcel_put(h, &bytes, pc)
    }

    fn parcel_read_array(
        &mut self,
        h: u32,
        desc: &str,
        width: usize,
        target: Option<u32>,
        pc: usize,
    ) -> Result<Outcome, VmError> {
        let count = self.parcel_count(h, width, pc)?;
        let (array, n) = match (target, count) {
            (None, None) => return Ok(Outcome::ReturnObject(0)),
            (None, Some(n)) => (self.alloc_array(desc, n)?, n),
            (Some(0), _) => return Err(VmError::NullPointer { pc }),
            (Some(a), Some(n)) if self.array_len(a) == Some(n) => (a, n),
            _ => return Err(VmError::Runtime("bad array lengths".into())),
        };
        let bytes = self.parcel_get(h, n * width, pc)?;
        if width == 1 {
            self.write_byte_array(array, 0, &bytes);
        } else {
            for (i, word) in bytes.chunks_exact(width).enumerate() {
                let mut raw = [0; 8];
                raw[..width].copy_from_slice(word);
                let mut v = u64::from_le_bytes(raw);
                if desc == "[Z" {
                    v = u64::from(v != 0);
                }
                self.array_set_at(array, i, v)?;
            }
        }
        Ok(if target.is_some() {
            Outcome::ReturnVoid
        } else {
            Outcome::ReturnObject(array)
        })
    }

    fn write_parcel_object(
        &mut self,
        h: u32,
        value: u32,
        flags: u32,
        typed: bool,
        pc: usize,
    ) -> Result<(), VmError> {
        if typed {
            self.parcel_put_u32(h, u32::from(value != 0), pc)?;
        } else if value == 0 {
            return self.parcel_put_u32(h, u32::MAX, pc);
        } else {
            let desc = self
                .object_class(value)
                .ok_or(VmError::BadHandle { handle: value, pc })?;
            let class = self.alloc_string(&crate::spaces::java_name(desc));
            self.parcel_write_string(h, class, pc)?;
        }
        if value != 0 {
            self.call_instance(
                value,
                "writeToParcel",
                "(Landroid/os/Parcel;I)V",
                &[value, h, flags],
            )?;
        }
        Ok(())
    }

    fn parcel_creator(
        &mut self,
        h: u32,
        loader: u32,
        expected: u32,
        pc: usize,
    ) -> Result<u32, VmError> {
        if self.parcel_available(h) < 4 {
            return Err(invalid("Missing Parcelable class name"));
        }
        let Some(name) = self.parcel_read_string(h, pc)? else {
            return Ok(0);
        };
        let desc = self.class_from(loader, &format!("L{};", name.replace('.', "/")))?;
        if expected != 0 {
            let base = self
                .class_descriptor_of(expected)
                .ok_or_else(|| invalid("Invalid target class"))?;
            if !self.class_assignable(&desc, &base) {
                return Err(invalid(format!("{name} is not a {base}")));
            }
        }
        let field = self
            .classes
            .get(&desc)
            .and_then(|c| {
                c.static_fields
                    .iter()
                    .find(|f| f.name == "CREATOR")
                    .map(|f| f.type_desc.clone())
            })
            .ok_or_else(|| invalid(format!("Missing {name}.CREATOR")))?;
        self.ensure_initialized(&desc)?;
        let creator = self.get_static(&desc, "CREATOR", &field);
        if creator == 0 {
            return Err(invalid(format!("Null {name}.CREATOR")));
        }
        Ok(creator)
    }

    fn parcel_create(&mut self, h: u32, creator: u32, loader: Option<u32>) -> Result<u32, VmError> {
        if creator == 0 {
            return Err(invalid("Missing Parcelable.Creator"));
        }
        let out = if let Some(loader) = loader
            .filter(|_| self.is_instance(creator, "Landroid/os/Parcelable$ClassLoaderCreator;"))
        {
            self.call_instance(
                creator,
                "createFromParcel",
                "(Landroid/os/Parcel;Ljava/lang/ClassLoader;)Ljava/lang/Object;",
                &[creator, h, loader],
            )?
        } else {
            self.call_instance(
                creator,
                "createFromParcel",
                "(Landroid/os/Parcel;)Ljava/lang/Object;",
                &[creator, h],
            )?
        };
        object(out)
    }

    fn parcel_read_typed(&mut self, h: u32, creator: u32, pc: usize) -> Result<u32, VmError> {
        if self.parcel_available(h) < 4 {
            return Err(invalid("Missing object marker"));
        }
        if self.parcel_get_u32(h, pc)? == 0 {
            Ok(0)
        } else {
            self.parcel_create(h, creator, None)
        }
    }

    fn parcel_write_sequence(
        &mut self,
        h: u32,
        source: u32,
        flags: u32,
        name: &str,
        pc: usize,
    ) -> Result<(), VmError> {
        if source == 0 {
            return self.parcel_put_u32(h, u32::MAX, pc);
        }
        let array = name.ends_with("Array");
        let n = if array {
            self.array_len_checked(source, pc)?
        } else {
            match self.call_instance(source, "size", "()I", &[source])? {
                Outcome::ReturnInt(n) if n >= 0 => n as usize,
                _ => return Err(invalid("Invalid list size")),
            }
        };
        self.parcel_put_u32(h, n as u32, pc)?;
        for i in 0..n {
            let item = if array {
                self.array_get_at(source, i)? as u32
            } else {
                object(self.call_instance(
                    source,
                    "get",
                    "(I)Ljava/lang/Object;",
                    &[source, i as u32],
                )?)?
            };
            if name.starts_with("writeString") {
                self.parcel_write_string(h, item, pc)?;
            } else {
                self.write_parcel_object(h, item, flags, true, pc)?;
            }
        }
        Ok(())
    }

    fn parcel_read_sequence(
        &mut self,
        h: u32,
        name: &str,
        first: u32,
        second: u32,
        pc: usize,
    ) -> Result<Outcome, VmError> {
        let into = name.starts_with("read");
        let typed = name.contains("Typed");
        let list = name.ends_with("List");
        let creator = if into { second } else { first };
        let Some(n) = self.parcel_count(h, 4, pc)? else {
            if into {
                return Err(VmError::Runtime("bad array lengths".into()));
            }
            return Ok(Outcome::ReturnObject(0));
        };
        let result = if into {
            first
        } else if list {
            self.new_list(&[])?
        } else if typed {
            object(self.call_instance(
                creator,
                "newArray",
                "(I)[Ljava/lang/Object;",
                &[creator, n as u32],
            )?)?
        } else {
            self.alloc_array("[Ljava/lang/String;", n)?
        };
        if !list && self.array_len(result) != Some(n) {
            return Err(VmError::Runtime("bad array lengths".into()));
        }
        // exec_method libera las raíces del método nativo incluso al fallar.
        self.local_roots.push(result);
        for i in 0..n {
            let value = if typed {
                self.parcel_read_typed(h, creator, pc)?
            } else {
                match self.parcel_read_string(h, pc)? {
                    Some(s) => self.alloc_string(&s),
                    None => 0,
                }
            };
            if list {
                self.call_instance(result, "add", "(Ljava/lang/Object;)Z", &[result, value])?;
            } else {
                self.array_set_at(result, i, value as u64)?;
            }
        }
        Ok(if into {
            Outcome::ReturnVoid
        } else {
            Outcome::ReturnObject(result)
        })
    }

    pub(super) fn parcel_extended(
        &mut self,
        args: &[u32],
        name: &str,
        pc: usize,
    ) -> Result<Outcome, VmError> {
        let h = args[0];
        let first = args.get(1).copied().unwrap_or(0);
        let second = args.get(2).copied().unwrap_or(0);
        match name {
            "writeBoolean" => self.parcel_put_u32(h, u32::from(first != 0), pc)?,
            "readBoolean" => {
                return Ok(Outcome::ReturnInt(i32::from(
                    self.parcel_get_u32(h, pc)? != 0,
                )))
            }
            "writeNoException" => self.parcel_put_u32(h, 0, pc)?,
            "readException" => {
                let code = self.parcel_get_u32(h, pc)? as i32;
                if code != 0 {
                    let msg = self.parcel_read_string(h, pc)?.unwrap_or_default();
                    return Err(match code {
                        -1 => VmError::Security(msg),
                        -3 => VmError::IllegalArgument(msg),
                        -4 => VmError::Throw("Ljava/lang/NullPointerException;".into(), msg),
                        -5 => VmError::IllegalState(msg),
                        -7 => VmError::UnsupportedOperation,
                        _ => VmError::Runtime(format!("Parcel exception {code}: {msg}")),
                    });
                }
            }
            "writeParcelable" | "writeTypedObject" => {
                self.write_parcel_object(h, first, second, name == "writeTypedObject", pc)?
            }
            "readParcelable" | "readParcelableCreator" => {
                let creator = self.parcel_creator(h, first, second, pc)?;
                if creator == 0 || name == "readParcelableCreator" {
                    return Ok(Outcome::ReturnObject(creator));
                }
                let value = self.parcel_create(h, creator, Some(first))?;
                if second != 0
                    && value != 0
                    && !self.is_instance(
                        value,
                        &self
                            .class_descriptor_of(second)
                            .ok_or_else(|| invalid("Invalid class"))?,
                    )
                {
                    return Err(invalid("Unexpected Parcelable type"));
                }
                return Ok(Outcome::ReturnObject(value));
            }
            "readTypedObject" => {
                return self
                    .parcel_read_typed(h, first, pc)
                    .map(Outcome::ReturnObject)
            }
            "writeTypedArray" | "writeStringArray" | "writeTypedList" | "writeStringList" => {
                self.parcel_write_sequence(h, first, second, name, pc)?
            }
            "createStringArray"
            | "readStringArray"
            | "createStringArrayList"
            | "createTypedArray"
            | "readTypedArray"
            | "createTypedArrayList" => {
                return self.parcel_read_sequence(h, name, first, second, pc)
            }
            _ => {
                let (op, kind) = name
                    .strip_suffix("Array")
                    .and_then(|base| {
                        ["create", "write", "read"]
                            .into_iter()
                            .find_map(|op| base.strip_prefix(op).map(|kind| (op, kind)))
                    })
                    .ok_or_else(|| VmError::NoSuchMethod(format!("Parcel.{name}")))?;
                let &(_, desc, width) = ARRAYS
                    .iter()
                    .find(|(k, _, _)| *k == kind)
                    .ok_or_else(|| VmError::NoSuchMethod(format!("Parcel.{name}")))?;
                if op == "write" {
                    self.parcel_write_array(args, width, pc)?;
                } else {
                    return self.parcel_read_array(
                        h,
                        desc,
                        width,
                        (op == "read").then_some(first),
                        pc,
                    );
                }
            }
        }
        Ok(Outcome::ReturnVoid)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ApiProfile, DexFile};

    fn modern() -> Vm {
        let mut vm = Vm::new(DexFile::empty());
        vm.switch_api_profile(ApiProfile::Android17);
        vm
    }
    fn obtain(vm: &mut Vm) -> u32 {
        object(
            vm.call_static_sig(PARCEL, "obtain", "()Landroid/os/Parcel;", &[])
                .unwrap(),
        )
        .unwrap()
    }
    fn rewind(vm: &mut Vm, p: u32) {
        vm.call_instance(p, "setDataPosition", "(I)V", &[p, 0])
            .unwrap();
    }
    fn position(vm: &mut Vm, p: u32) -> i32 {
        let Outcome::ReturnInt(pos) = vm.call_instance(p, "dataPosition", "()I", &[p]).unwrap()
        else {
            panic!()
        };
        pos
    }
    fn account(vm: &mut Vm) -> u32 {
        let h = vm.alloc_object("Landroid/accounts/Account;").unwrap();
        for (key, value) in [("name", "prueba 🪐"), ("type", "local")] {
            let text = vm.alloc_string(value);
            vm.set_obj_field(
                h,
                "Landroid/accounts/Account;",
                key,
                "Ljava/lang/String;",
                text,
            );
        }
        h
    }
    fn assert_copy(vm: &mut Vm, old: u32, new: u32) {
        assert_ne!(old, new);
        assert_eq!(vm.object_class(new), Some("Landroid/accounts/Account;"));
        assert_eq!(
            vm.call_instance(old, "equals", "(Ljava/lang/Object;)Z", &[old, new])
                .unwrap(),
            Outcome::ReturnInt(1)
        );
    }

    #[test]
    fn parcelable_rebuilds_an_object_from_marshaled_bytes() {
        let _turn = crate::profile_turn();
        let mut vm = modern();
        let p = obtain(&mut vm);
        let a = account(&mut vm);
        vm.call_instance(
            p,
            "writeParcelable",
            "(Landroid/os/Parcelable;I)V",
            &[p, a, 1],
        )
        .unwrap();
        let bytes = object(vm.call_instance(p, "marshall", "()[B", &[p]).unwrap()).unwrap();
        let len = vm.array_len(bytes).unwrap();
        assert_eq!(len % 4, 0);
        let q = obtain(&mut vm);
        vm.call_instance(q, "unmarshall", "([BII)V", &[q, bytes, 0, len as u32])
            .unwrap();
        let read = object(
            vm.call_instance(
                q,
                "readParcelable",
                "(Ljava/lang/ClassLoader;)Landroid/os/Parcelable;",
                &[q, 0],
            )
            .unwrap(),
        )
        .unwrap();
        assert_copy(&mut vm, a, read);
        assert_eq!(position(&mut vm, q), len as i32);
        rewind(&mut vm, q);
        let class = vm.alloc_class_object("Ljava/lang/String;").unwrap();
        let typed = "(Ljava/lang/ClassLoader;Ljava/lang/Class;)Ljava/lang/Object;";
        assert!(matches!(
            vm.call_instance(q, "readParcelable", typed, &[q, 0, class]),
            Err(VmError::Throw(..))
        ));
        rewind(&mut vm, q);
        let class = vm.alloc_class_object("Landroid/accounts/Account;").unwrap();
        let read = object(
            vm.call_instance(q, "readParcelable", typed, &[q, 0, class])
                .unwrap(),
        )
        .unwrap();
        assert_copy(&mut vm, a, read);
    }

    #[test]
    fn typed_lists_and_arrays_use_creator_and_preserve_nulls() {
        let _turn = crate::profile_turn();
        let mut vm = modern();
        let p = obtain(&mut vm);
        let account = account(&mut vm);
        let creator = vm.get_static(
            "Landroid/accounts/Account;",
            "CREATOR",
            "Landroid/os/Parcelable$Creator;",
        );
        let list = vm.new_list(&[account, 0]).unwrap();
        let array = vm.alloc_array("[Landroid/accounts/Account;", 2).unwrap();
        vm.array_set_at(array, 1, account as u64).unwrap();
        vm.call_instance(p, "writeTypedList", "(Ljava/util/List;)V", &[p, list])
            .unwrap();
        vm.call_instance(
            p,
            "writeTypedArray",
            "([Landroid/os/Parcelable;I)V",
            &[p, array, 0],
        )
        .unwrap();
        let end = position(&mut vm, p);
        rewind(&mut vm, p);
        let copy = object(
            vm.call_instance(
                p,
                "createTypedArrayList",
                "(Landroid/os/Parcelable$Creator;)Ljava/util/ArrayList;",
                &[p, creator],
            )
            .unwrap(),
        )
        .unwrap();
        let first = object(
            vm.call_instance(copy, "get", "(I)Ljava/lang/Object;", &[copy, 0])
                .unwrap(),
        )
        .unwrap();
        assert_copy(&mut vm, account, first);
        assert_eq!(
            vm.call_instance(copy, "get", "(I)Ljava/lang/Object;", &[copy, 1])
                .unwrap(),
            Outcome::ReturnObject(0)
        );
        let out = object(
            vm.call_instance(
                p,
                "createTypedArray",
                "(Landroid/os/Parcelable$Creator;)[Ljava/lang/Object;",
                &[p, creator],
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(vm.object_class(out), Some("[Landroid/accounts/Account;"));
        assert_eq!(vm.array_get_at(out, 0), Ok(0));
        let second = vm.array_get_at(out, 1).unwrap() as u32;
        assert_copy(&mut vm, account, second);
        assert_eq!(position(&mut vm, p), end);
    }

    #[test]
    fn primitive_arrays_roundtrip_all_widths_and_float_bits() {
        let _turn = crate::profile_turn();
        let mut vm = modern();
        for &(name, desc, width) in ARRAYS {
            let p = obtain(&mut vm);
            let input = vm.alloc_array(desc, 3).unwrap();
            let bits = if desc == "[Z" {
                1
            } else {
                0xfff8_0000_ffff_ff81
            };
            vm.array_set_at(input, 1, bits).unwrap();
            vm.call_instance(
                p,
                &format!("write{name}Array"),
                &format!("({desc})V"),
                &[p, input],
            )
            .unwrap();
            assert_eq!(position(&mut vm, p), 4 + ((3 * width + 3) & !3) as i32);
            rewind(&mut vm, p);
            let out = object(
                vm.call_instance(p, &format!("create{name}Array"), &format!("(){desc}"), &[p])
                    .unwrap(),
            )
            .unwrap();
            assert_eq!(vm.object_class(out), Some(desc));
            assert_eq!(vm.array_len(out), Some(3));
            assert_eq!(vm.array_get_at(input, 1), vm.array_get_at(out, 1));
            rewind(&mut vm, p);
            let target = vm.alloc_array(desc, 3).unwrap();
            vm.call_instance(
                p,
                &format!("read{name}Array"),
                &format!("({desc})V"),
                &[p, target],
            )
            .unwrap();
            assert_eq!(vm.array_get_at(input, 1), vm.array_get_at(target, 1));
        }
    }

    #[test]
    fn byte_ranges_are_checked_before_writing_and_padding_is_zeroed() {
        let _turn = crate::profile_turn();
        let mut vm = modern();
        let p = obtain(&mut vm);
        let src = vm.alloc_byte_array(&[1, 2, 3, 4]);
        for (start, count) in [(2, 3), (5, 0), (u32::MAX, 1), (1, u32::MAX)] {
            assert!(matches!(
                vm.call_instance(p, "writeByteArray", "([BII)V", &[p, src, start, count]),
                Err(VmError::ArrayIndexOutOfBounds { .. })
            ));
            assert_eq!(position(&mut vm, p), 0);
        }
        vm.call_instance(p, "writeByteArray", "([B)V", &[p, src])
            .unwrap();
        rewind(&mut vm, p);
        vm.call_instance(p, "writeByteArray", "([BII)V", &[p, src, 1, 2])
            .unwrap();
        let raw = object(vm.call_instance(p, "marshall", "()[B", &[p]).unwrap()).unwrap();
        assert_eq!(vm.read_byte_array(raw), [2, 0, 0, 0, 2, 3, 0, 0]);
        rewind(&mut vm, p);
        assert!(vm
            .call_instance(p, "readByteArray", "([B)V", &[p, src])
            .is_err());
        assert_eq!(vm.read_byte_array(src), [1, 2, 3, 4]);
        rewind(&mut vm, p);
        vm.call_instance(p, "writeInt", "(I)V", &[p, i32::MAX as u32])
            .unwrap();
        rewind(&mut vm, p);
        assert!(vm
            .call_instance(p, "createLongArray", "()[J", &[p])
            .is_err());
    }

    #[test]
    fn strings_keep_empty_and_null_separate_across_lists() {
        let _turn = crate::profile_turn();
        let mut vm = modern();
        let p = obtain(&mut vm);
        let hello = vm.alloc_string("á🪐");
        let blank = vm.alloc_string("");
        let list = vm.new_list(&[blank, 0, hello]).unwrap();
        vm.call_instance(p, "writeStringList", "(Ljava/util/List;)V", &[p, list])
            .unwrap();
        vm.call_instance(p, "writeStringArray", "([Ljava/lang/String;)V", &[p, 0])
            .unwrap();
        vm.call_instance(p, "writeNoException", "()V", &[p])
            .unwrap();
        vm.call_instance(p, "writeBoolean", "(Z)V", &[p, 1])
            .unwrap();
        rewind(&mut vm, p);
        let out = object(
            vm.call_instance(p, "createStringArrayList", "()Ljava/util/ArrayList;", &[p])
                .unwrap(),
        )
        .unwrap();
        for (i, s) in [Some(""), None, Some("á🪐")].into_iter().enumerate() {
            let val = object(
                vm.call_instance(out, "get", "(I)Ljava/lang/Object;", &[out, i as u32])
                    .unwrap(),
            )
            .unwrap();
            assert_eq!(vm.string_value(val), s);
        }
        assert_eq!(
            vm.call_instance(p, "createStringArray", "()[Ljava/lang/String;", &[p])
                .unwrap(),
            Outcome::ReturnObject(0)
        );
        vm.call_instance(p, "readException", "()V", &[p]).unwrap();
        assert_eq!(
            vm.call_instance(p, "readBoolean", "()Z", &[p]).unwrap(),
            Outcome::ReturnInt(1)
        );
        assert_eq!(
            vm.call_instance(p, "dataAvail", "()I", &[p]).unwrap(),
            Outcome::ReturnInt(0)
        );
    }
}
