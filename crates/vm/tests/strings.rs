use android2_dex::{CodeItem, DexFile};
use android2_vm::{Outcome, Vm};

const BIG_DEX: &str = "../../../android-2.0-aosp/cts/tools/dex-tools/dex/classes.dex";

fn load() -> (DexFile, Vm) {
    let data = std::fs::read(BIG_DEX).expect("real classes.dex from the AOSP tree");
    let dex = DexFile::parse(&data).expect("parse classes.dex (handlers included)");
    let vm = Vm::new(dex.clone());
    (dex, vm)
}

fn code(registers: u16, ins: u16, insns: Vec<u16>) -> CodeItem {
    CodeItem {
        registers_size: registers,
        ins_size: ins,
        outs_size: 0,
        tries_size: 0,
        debug_info_off: 0,
        insns,
        tries: Vec::new(),
        handlers: Vec::new(),
        line_table: Vec::new(),
        debug_file: None,
    }
}

fn signature_of(dex: &DexFile, proto_index: usize) -> String {
    let p = &dex.protos[proto_index];
    format!("({}){}", p.parameters.join(""), p.return_type)
}

fn method_idx(dex: &DexFile, class: &str, name: &str, sig: &str) -> u16 {
    dex.methods
        .iter()
        .position(|m| {
            m.class_type == class && m.name == name && signature_of(dex, m.proto_index) == sig
        })
        .unwrap_or_else(|| panic!("no ref {class}->{name}{sig} in classes.dex")) as u16
}

fn type_idx(dex: &DexFile, desc: &str) -> u16 {
    dex.types
        .iter()
        .position(|t| t == desc)
        .unwrap_or_else(|| panic!("no type {desc}")) as u16
}

/// Encode an invoke-* (35c): count in bits 12-15, 5th arg reg in bits 8-11.
fn invoke35(opcode: u16, method: u16, regs: &[u16]) -> Vec<u16> {
    let count = regs.len() as u16;
    assert!(count <= 5);
    let mut unit0 = opcode | (count << 12);
    if count == 5 {
        unit0 |= regs[4] << 8;
    }
    let mut list = 0u16;
    for (i, r) in regs.iter().take(4).enumerate() {
        list |= r << (4 * i);
    }
    vec![unit0, method, list]
}

fn const_string(dest: u16, idx: u16) -> Vec<u16> {
    vec![0x001a | (dest << 8), idx]
}

fn const4(dest: u16, lit: u16) -> u16 {
    0x0012 | (dest << 8) | ((lit & 0xf) << 12)
}

/// regs=4, ins=2 -> incoming [arg, recv] in v2, v3; call op(arg) on recv.
fn call1(vm: &mut Vm, c: &CodeItem, recv: u32, arg: u32) -> Outcome {
    vm.execute_code(c, &[arg, recv]).unwrap()
}

#[test]
fn string_length_and_char_at() {
    let (dex, mut vm) = load();
    let s = vm.alloc_string("hola");

    let len_idx = method_idx(&dex, "Ljava/lang/String;", "length", "()I");
    // regs=3, ins=1 -> receiver in v2
    let mut insns = invoke35(0x6e, len_idx, &[2]);
    insns.push(0x000a); // move-result v0
    insns.push(0x000f); // return v0
    let c = code(3, 1, insns);
    assert_eq!(vm.execute_code(&c, &[s]).unwrap(), Outcome::ReturnInt(4));

    let char_idx = method_idx(&dex, "Ljava/lang/String;", "charAt", "(I)C");
    let mut insns = vec![const4(1, 1)]; // v1 = 1
    insns.extend(invoke35(0x6e, char_idx, &[2, 1]));
    insns.push(0x000a);
    insns.push(0x000f);
    let c = code(3, 1, insns);
    assert_eq!(vm.execute_code(&c, &[s]).unwrap(), Outcome::ReturnInt('o' as i32));
}

#[test]
fn string_equals_indexof_tostring() {
    let (dex, mut vm) = load();
    let s = vm.alloc_string("hola mundo");

    // equals(arg) with arg passed as incoming v2, receiver v3
    let eq_idx = method_idx(&dex, "Ljava/lang/String;", "equals", "(Ljava/lang/Object;)Z");
    let mut insns = invoke35(0x6e, eq_idx, &[3, 2]);
    insns.push(0x000a);
    insns.push(0x000f);
    let c = code(4, 2, insns);
    let same = vm.alloc_string("hola mundo");
    let diff = vm.alloc_string("adios");
    assert_eq!(call1(&mut vm, &c, s, same), Outcome::ReturnInt(1));
    assert_eq!(call1(&mut vm, &c, s, diff), Outcome::ReturnInt(0));

    // indexOf("mundo") -> 5
    let idx_idx = method_idx(&dex, "Ljava/lang/String;", "indexOf", "(Ljava/lang/String;)I");
    let mut insns = invoke35(0x6e, idx_idx, &[3, 2]);
    insns.push(0x000a);
    insns.push(0x000f);
    let c = code(4, 2, insns);
    let needle = vm.alloc_string("mundo");
    assert_eq!(call1(&mut vm, &c, s, needle), Outcome::ReturnInt(5));

    // String.toString() returns the receiver itself
    let ts_idx = method_idx(&dex, "Ljava/lang/String;", "toString", "()Ljava/lang/String;");
    let mut insns = invoke35(0x6e, ts_idx, &[2]);
    insns.push(0x000c); // move-result-object v0
    insns.push(0x0011); // return-object v0
    let c = code(3, 1, insns);
    match vm.execute_code(&c, &[s]).unwrap() {
        Outcome::ReturnObject(h) => {
            assert_eq!(h, s);
            assert_eq!(vm.string_value(h), Some("hola mundo"));
        }
        other => panic!("expected object, got {other:?}"),
    }
}

#[test]
fn string_substring() {
    let (dex, mut vm) = load();
    let s = vm.alloc_string("hola");
    let sub_idx = method_idx(&dex, "Ljava/lang/String;", "substring", "(II)Ljava/lang/String;");
    // regs=3, ins=1 -> receiver v2; v0=1, v1=3, substring(1,3) -> "ol"
    let mut insns = vec![const4(0, 1), const4(1, 3)];
    insns.extend(invoke35(0x6e, sub_idx, &[2, 0, 1]));
    insns.push(0x000c);
    insns.push(0x0011);
    let c = code(3, 1, insns);
    match vm.execute_code(&c, &[s]).unwrap() {
        Outcome::ReturnObject(h) => assert_eq!(vm.string_value(h), Some("ol")),
        other => panic!("expected object, got {other:?}"),
    }
}

#[test]
fn string_builder_via_bytecode() {
    let (dex, mut vm) = load();
    // Take two real string literals from this dex (deterministic first hits).
    let (i1, s1) = dex
        .strings
        .iter()
        .enumerate()
        .find(|(_, s)| s.len() == 2 && s.chars().all(|c| c.is_ascii_alphabetic()))
        .unwrap();
    let (i2, s2) = dex
        .strings
        .iter()
        .enumerate()
        .find(|(_, s)| s.len() == 3 && s.chars().all(|c| c.is_ascii_alphabetic()))
        .unwrap();
    let expected = format!("{s1}{s2}7");

    let sb_type = type_idx(&dex, "Ljava/lang/StringBuilder;");
    let init_idx = method_idx(&dex, "Ljava/lang/StringBuilder;", "<init>", "()V");
    let append_idx =
        method_idx(&dex, "Ljava/lang/StringBuilder;", "append", "(Ljava/lang/String;)Ljava/lang/StringBuilder;");
    let append_int_idx =
        method_idx(&dex, "Ljava/lang/StringBuilder;", "append", "(I)Ljava/lang/StringBuilder;");
    let tostring_idx = method_idx(&dex, "Ljava/lang/StringBuilder;", "toString", "()Ljava/lang/String;");

    let mut insns = vec![0x0022, sb_type]; // new-instance v0, @SB
    insns.extend(invoke35(0x70, init_idx, &[0])); // invoke-direct <init>
    insns.extend(const_string(1, i1 as u16));
    insns.extend(invoke35(0x6e, append_idx, &[0, 1]));
    insns.push(0x000c); // move-result-object v0 (this)
    insns.extend(const_string(1, i2 as u16));
    insns.extend(invoke35(0x6e, append_idx, &[0, 1]));
    insns.push(0x000c);
    insns.push(const4(1, 7)); // append(7)
    insns.extend(invoke35(0x6e, append_int_idx, &[0, 1]));
    insns.push(0x000c);
    insns.extend(invoke35(0x6e, tostring_idx, &[0]));
    insns.push(0x000c);
    insns.push(0x0011); // return-object v0
    let c = code(2, 0, insns);
    match vm.execute_code(&c, &[]).unwrap() {
        Outcome::ReturnObject(h) => assert_eq!(vm.string_value(h), Some(expected.as_str())),
        other => panic!("expected object, got {other:?}"),
    }
}

#[test]
fn invoke_interface_dispatches_to_receiver_class() {
    let (dex, mut vm) = load();
    // mref class is OutputStream (no methods registered there); the write
    // implementation lives on the receiver's class ByteArrayOutputStream.
    let write_idx = method_idx(&dex, "Ljava/io/OutputStream;", "write", "([BII)V");
    let tostring_idx =
        method_idx(&dex, "Ljava/io/ByteArrayOutputStream;", "toString", "()Ljava/lang/String;");

    let baos = vm.alloc_object("Ljava/io/ByteArrayOutputStream;").unwrap();
    let buf = vm.alloc_array("[B", 1).unwrap();
    vm.array_set_at(buf, 0, b'x' as u64).unwrap();

    // regs=5, ins=2 -> incoming [buf, baos] land in v3, v4
    let mut insns = vec![const4(0, 0), const4(1, 1)];
    insns.extend(invoke35(0x72, write_idx, &[4, 3, 0, 1])); // invoke-interface
    insns.extend(invoke35(0x6e, tostring_idx, &[4])); // invoke-virtual toString
    insns.push(0x000c); // move-result-object v0
    insns.push(0x0011); // return-object v0
    let c = code(5, 2, insns);
    match vm.execute_code(&c, &[buf, baos]).unwrap() {
        Outcome::ReturnObject(h) => assert_eq!(vm.string_value(h), Some("x")),
        other => panic!("expected object, got {other:?}"),
    }
}

fn field_ref(dex: &DexFile, class: &str, name: &str) -> android2_dex::FieldRef {
    dex.fields
        .iter()
        .find(|f| f.class_type == class && f.name == name)
        .unwrap_or_else(|| panic!("no field {class}->{name}")).clone()
}

#[test]
fn executes_real_point_tostring() {
    let (dex, mut vm) = load();
    let point = vm.alloc_object("Landroid/graphics/Point;").unwrap();
    let fx = field_ref(&dex, "Landroid/graphics/Point;", "x");
    let fy = field_ref(&dex, "Landroid/graphics/Point;", "y");
    vm.set_field(point, &fx, 3).unwrap();
    vm.set_field(point, &fy, (-7i32) as u32).unwrap();

    match vm
        .call_static("Landroid/graphics/Point;", "toString", &[point])
        .expect("Point.toString runs")
    {
        Outcome::ReturnObject(h) => assert_eq!(vm.string_value(h), Some("Point(3, -7)")),
        other => panic!("expected object, got {other:?}"),
    }
}

#[test]
fn executes_real_measurespec_tostring() {
    let (_dex, mut vm) = load();
    // MeasureSpec.makeMeasureSpec(size=42, mode): mode bits in top 2 bits.
    let cases = [
        (42u32, "MeasureSpec: UNSPECIFIED 42"),
        ((1u32 << 30) | 42, "MeasureSpec: EXACTLY 42"),
        ((2u32 << 30) | 42, "MeasureSpec: AT_MOST 42"),
    ];
    for (spec, expected) in cases {
        match vm
            .call_static("Landroid/view/View$MeasureSpec;", "toString", &[spec])
            .expect("MeasureSpec.toString runs")
        {
            Outcome::ReturnObject(h) => assert_eq!(vm.string_value(h), Some(expected)),
            other => panic!("expected object, got {other:?}"),
        }
    }
}

fn code_of(dex: &DexFile, class: &str, method_index: u16) -> android2_dex::CodeItem {
    let cdef = dex
        .classes
        .iter()
        .find(|c| c.class_descriptor == class)
        .unwrap_or_else(|| panic!("no class {class}"));
    let cd = cdef.class_data.as_ref().expect("class data");
    cd.direct_methods
        .iter()
        .chain(cd.virtual_methods.iter())
        .find(|m| m.method_index == method_index as usize)
        .and_then(|m| m.code.clone())
        .unwrap_or_else(|| panic!("no code for method {method_index} in {class}"))
}

#[test]
fn executes_real_point_ctor_set_tostring_chain() {
    let (dex, mut vm) = load();
    let point_type = type_idx(&dex, "Landroid/graphics/Point;");
    let ctor_idx = method_idx(&dex, "Landroid/graphics/Point;", "<init>", "(II)V");

    // new-instance v0, Point; v1=5; v2=7; invoke-direct <init>(5,7); return v0
    let mut insns = vec![0x0022, point_type, const4(1, 5), const4(2, 7)];
    insns.extend(invoke35(0x70, ctor_idx, &[0, 1, 2]));
    insns.push(0x0011);
    let c = code(3, 0, insns);
    let point = match vm.execute_code(&c, &[]).unwrap() {
        Outcome::ReturnObject(h) => h,
        other => panic!("expected object, got {other:?}"),
    };
    let show = |vm: &mut Vm| match vm
        .call_static("Landroid/graphics/Point;", "toString", &[point])
        .unwrap()
    {
        Outcome::ReturnObject(h) => vm.string_value(h).unwrap().to_string(),
        other => panic!("expected object, got {other:?}"),
    };
    assert_eq!(show(&mut vm), "Point(5, 7)");

    // Point.set(1, 2) from the real dex, then toString again.
    let set_idx = method_idx(&dex, "Landroid/graphics/Point;", "set", "(II)V");
    let set_code = code_of(&dex, "Landroid/graphics/Point;", set_idx);
    assert_eq!(
        vm.execute_code(&set_code, &[point, 1, 2]).unwrap(),
        Outcome::ReturnVoid
    );
    assert_eq!(show(&mut vm), "Point(1, 2)");
}

#[test]
fn integer_long_math_natives_against_real_refs() {
    let (dex, mut vm) = load();

    // Integer.toString(-42)
    let idx = method_idx(&dex, "Ljava/lang/Integer;", "toString", "(I)Ljava/lang/String;");
    let mut insns = invoke35(0x71, idx, &[1]);
    insns.extend([0x000c, 0x0011]);
    let c = code(2, 1, insns);
    match vm.execute_code(&c, &[(-42i32) as u32]).unwrap() {
        Outcome::ReturnObject(h) => assert_eq!(vm.string_value(h), Some("-42")),
        other => panic!("expected object, got {other:?}"),
    }

    // Integer.valueOf(7).intValue()
    let value_of = method_idx(&dex, "Ljava/lang/Integer;", "valueOf", "(I)Ljava/lang/Integer;");
    let int_value = method_idx(&dex, "Ljava/lang/Integer;", "intValue", "()I");
    let mut insns = invoke35(0x71, value_of, &[2]);
    insns.push(0x010c); // move-result-object v1
    insns.extend(invoke35(0x6e, int_value, &[1]));
    insns.extend([0x000a, 0x000f]);
    let c = code(3, 1, insns);
    assert_eq!(vm.execute_code(&c, &[7]).unwrap(), Outcome::ReturnInt(7));

    // Long.toString(-9) (wide arg pair in v2/v3)
    let idx = method_idx(&dex, "Ljava/lang/Long;", "toString", "(J)Ljava/lang/String;");
    let mut insns = invoke35(0x71, idx, &[2, 3]);
    insns.extend([0x000c, 0x0011]);
    let c = code(4, 2, insns);
    let neg9 = (-9i64) as u64;
    match vm.execute_code(&c, &[neg9 as u32, (neg9 >> 32) as u32]).unwrap() {
        Outcome::ReturnObject(h) => assert_eq!(vm.string_value(h), Some("-9")),
        other => panic!("expected object, got {other:?}"),
    }

    // Math.abs(-5) and Math.abs(Integer.MIN_VALUE) (wrapping)
    let idx = method_idx(&dex, "Ljava/lang/Math;", "abs", "(I)I");
    let mut insns = invoke35(0x71, idx, &[1]);
    insns.extend([0x000a, 0x000f]);
    let c = code(2, 1, insns);
    assert_eq!(vm.execute_code(&c, &[(-5i32) as u32]).unwrap(), Outcome::ReturnInt(5));
    assert_eq!(
        vm.execute_code(&c, &[i32::MIN as u32]).unwrap(),
        Outcome::ReturnInt(i32::MIN)
    );

    // Math.min(3, 7) = 3 ; Math.max(3, 7) = 7
    for (name, expected) in [("min", 3), ("max", 7)] {
        let idx = method_idx(&dex, "Ljava/lang/Math;", name, "(II)I");
        let mut insns = vec![const4(0, 3), const4(1, 7)];
        insns.extend(invoke35(0x71, idx, &[0, 1]));
        insns.extend([0x000a, 0x000f]);
        let c = code(2, 0, insns);
        assert_eq!(vm.execute_code(&c, &[]).unwrap(), Outcome::ReturnInt(expected));
    }

    // Math.floor(-1.5) = -2.0 ; Math.sqrt(2.25) = 1.5 (wide in v2/v3)
    for (name, input, expected) in [("floor", -1.5f64, -2.0f64), ("sqrt", 2.25f64, 1.5f64)] {
        let idx = method_idx(&dex, "Ljava/lang/Math;", name, "(D)D");
        let mut insns = invoke35(0x71, idx, &[2, 3]);
        insns.extend([0x000b, 0x0010]); // move-result-wide v0; return-wide v0
        let c = code(4, 2, insns);
        let bits = input.to_bits();
        assert_eq!(
            vm.execute_code(&c, &[bits as u32, (bits >> 32) as u32]).unwrap(),
            Outcome::ReturnWide(expected.to_bits() as i64)
        );
    }
}

#[test]
fn executes_real_rect_set_tostring() {
    let (dex, mut vm) = load();
    let rect = vm.alloc_object("Landroid/graphics/Rect;").unwrap();
    let set_idx = method_idx(&dex, "Landroid/graphics/Rect;", "set", "(IIII)V");
    let set_code = code_of(&dex, "Landroid/graphics/Rect;", set_idx);
    assert_eq!(
        vm.execute_code(&set_code, &[rect, 1, 2, 3, 4]).unwrap(),
        Outcome::ReturnVoid
    );
    match vm
        .call_static("Landroid/graphics/Rect;", "toString", &[rect])
        .unwrap()
    {
        Outcome::ReturnObject(h) => {
            assert_eq!(vm.string_value(h), Some("Rect(1, 2, 3, 4)"))
        }
        other => panic!("expected object, got {other:?}"),
    }
}
