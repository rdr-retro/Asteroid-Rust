use android2_vm::{Outcome, Vm, VmError};

#[test]
fn proxy_new_proxy_instance() {
    let mut vm = Vm::empty();
    let loader = 0u32;
    let interfaces = vm.alloc_array("[Ljava/lang/Class;", 0).unwrap();
    let handler = vm.alloc_object("Ljava/lang/Object;").unwrap();
    let result = vm.call_static_sig(
        "Ljava/lang/reflect/Proxy;",
        "newProxyInstance",
        "(Ljava/lang/ClassLoader;[Ljava/lang/Class;Ljava/lang/reflect/InvocationHandler;)Ljava/lang/Object;",
        &[loader, interfaces, handler],
    );
    assert!(result.is_ok(), "newProxyInstance should not fail: {:?}", result);
    match result.unwrap() {
        android2_vm::Outcome::ReturnObject(h) => assert_ne!(h, 0),
        other => panic!("expected object handle, got {:?}", other),
    }
}

#[test]
fn proxy_get_invocation_handler() {
    let mut vm = Vm::empty();
    let handler = vm.alloc_object("Ljava/lang/Object;").unwrap();
    let loader = 0u32;
    let interfaces = vm.alloc_array("[Ljava/lang/Class;", 0).unwrap();
    let result = vm.call_static_sig(
        "Ljava/lang/reflect/Proxy;",
        "newProxyInstance",
        "(Ljava/lang/ClassLoader;[Ljava/lang/Class;Ljava/lang/reflect/InvocationHandler;)Ljava/lang/Object;",
        &[loader, interfaces, handler],
    );
    let proxy = match result.unwrap() {
        android2_vm::Outcome::ReturnObject(h) => h,
        other => panic!("expected object handle, got {:?}", other),
    };
    let result = vm.call_static_sig(
        "Ljava/lang/reflect/Proxy;",
        "getInvocationHandler",
        "(Ljava/lang/Object;)Ljava/lang/reflect/InvocationHandler;",
        &[proxy],
    );
    assert!(result.is_ok(), "getInvocationHandler should not fail: {:?}", result);
    match result.unwrap() {
        android2_vm::Outcome::ReturnObject(h) => assert_eq!(h, handler),
        other => panic!("expected handler handle, got {:?}", other),
    }
}

#[test]
fn invocation_handler_invoke_returns_null() {
    let mut vm = Vm::empty();
    let proxy = vm.alloc_object("Ljava/lang/Object;").unwrap();
    let method = vm.alloc_object("Ljava/lang/reflect/Method;").unwrap();
    let args = vm.alloc_array("[Ljava/lang/Object;", 0).unwrap();
    let result = vm.call_static_sig(
        "Ljava/lang/reflect/InvocationHandler;",
        "invoke",
        "(Ljava/lang/Object;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;",
        &[proxy, method, args],
    );
    assert!(result.is_ok(), "invoke should not fail: {:?}", result);
    match result.unwrap() {
        android2_vm::Outcome::ReturnObject(0) => {}
        other => panic!("expected null, got {:?}", other),
    }
}

#[test]
fn package_get_name() {
    let mut vm = Vm::empty();
    let package = vm.alloc_object("Ljava/lang/Package;").unwrap();
    let result = vm.call_instance(
        package,
        "getName",
        "()Ljava/lang/String;",
        &[package],
    );
    assert!(result.is_ok(), "Package.getName should not fail: {:?}", result);
    match result.unwrap() {
        android2_vm::Outcome::ReturnObject(_) => {}
        other => panic!("expected object handle, got {:?}", other),
    }
}

#[test]
fn package_get_specification_version() {
    let mut vm = Vm::empty();
    let package = vm.alloc_object("Ljava/lang/Package;").unwrap();
    let result = vm.call_instance(
        package,
        "getSpecificationVersion",
        "()Ljava/lang/String;",
        &[package],
    );
    assert!(result.is_ok(), "Package.getSpecificationVersion should not fail: {:?}", result);
    match result.unwrap() {
        android2_vm::Outcome::ReturnObject(_) => {}
        other => panic!("expected object handle, got {:?}", other),
    }
}

#[test]
fn package_get_implementation_version() {
    let mut vm = Vm::empty();
    let package = vm.alloc_object("Ljava/lang/Package;").unwrap();
    let result = vm.call_instance(
        package,
        "getImplementationVersion",
        "()Ljava/lang/String;",
        &[package],
    );
    assert!(result.is_ok(), "Package.getImplementationVersion should not fail: {:?}", result);
    match result.unwrap() {
        android2_vm::Outcome::ReturnObject(_) => {}
        other => panic!("expected object handle, got {:?}", other),
    }
}

#[test]
fn security_manager_check_permission() {
    let mut vm = Vm::empty();
    let sm = vm.alloc_object("Ljava/lang/SecurityManager;").unwrap();
    let perm = vm.alloc_object("Ljava/security/Permission;").unwrap();
    let result = vm.call_instance(
        sm,
        "checkPermission",
        "(Ljava/security/Permission;)V",
        &[sm, perm],
    );
    assert!(result.is_ok(), "SecurityManager.checkPermission should not fail: {:?}", result);
    match result.unwrap() {
        android2_vm::Outcome::ReturnVoid => {}
        other => panic!("expected void, got {:?}", other),
    }
}

#[test]
fn class_loader_load_class() {
    let mut vm = Vm::empty();
    let cl = vm.alloc_object("Ljava/lang/ClassLoader;").unwrap();
    let name = vm.alloc_string("java/lang/String");
    let result = vm.call_instance(
        cl,
        "loadClass",
        "(Ljava/lang/String;)Ljava/lang/Class;",
        &[cl, name],
    );
    assert!(result.is_ok(), "ClassLoader.loadClass should not fail: {:?}", result);
    match result.unwrap() {
        android2_vm::Outcome::ReturnObject(_) => {}
        other => panic!("expected object handle, got {:?}", other),
    }
}

#[test]
fn class_loader_get_parent() {
    let mut vm = Vm::empty();
    let cl = vm.alloc_object("Ljava/lang/ClassLoader;").unwrap();
    let result = vm.call_instance(
        cl,
        "getParent",
        "()Ljava/lang/ClassLoader;",
        &[cl],
    );
    assert!(result.is_ok(), "ClassLoader.getParent should not fail: {:?}", result);
    match result.unwrap() {
        android2_vm::Outcome::ReturnObject(_) => {}
        other => panic!("expected object handle, got {:?}", other),
    }
}

#[test]
fn process_builder_start() {
    let mut vm = Vm::empty();
    let pb = vm.alloc_object("Ljava/lang/ProcessBuilder;").unwrap();
    let result = vm.call_instance(
        pb,
        "start",
        "()Ljava/lang/Process;",
        &[pb],
    );
    assert!(result.is_ok(), "ProcessBuilder.start should not fail: {:?}", result);
    match result.unwrap() {
        android2_vm::Outcome::ReturnObject(_) => {}
        other => panic!("expected object handle, got {:?}", other),
    }
}

#[test]
fn runtime_permission_implies() {
    let mut vm = Vm::empty();
    let perm = vm.alloc_object("Ljava/lang/RuntimePermission;").unwrap();
    let other = vm.alloc_object("Ljava/security/Permission;").unwrap();
    let result = vm.call_instance(
        perm,
        "implies",
        "(Ljava/security/Permission;)Z",
        &[perm, other],
    );
    assert!(result.is_ok(), "RuntimePermission.implies should not fail: {:?}", result);
    match result.unwrap() {
        android2_vm::Outcome::ReturnInt(1) => {}
        other => panic!("expected 1 (true), got {:?}", other),
    }
}

#[test]
fn shutdown_run() {
    let mut vm = Vm::empty();
    let hook = vm.alloc_object("Ljava/lang/Shutdown;").unwrap();
    let result = vm.call_instance(
        hook,
        "run",
        "()V",
        &[hook],
    );
    assert!(result.is_ok(), "Shutdown.run should not fail: {:?}", result);
    match result.unwrap() {
        android2_vm::Outcome::ReturnVoid => {}
        other => panic!("expected void, got {:?}", other),
    }
}

#[test]
fn objects_require_non_null_returns_arg() {
    let mut vm = Vm::empty();
    let obj = vm.alloc_object("Ljava/lang/Object;").unwrap();
    let out = vm.call_static_sig(
        "Ljava/util/Objects;",
        "requireNonNull",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        &[obj],
    );
    assert!(out.is_ok(), "requireNonNull(non-null) should succeed: {:?}", out);
    assert_eq!(out.unwrap(), Outcome::ReturnObject(obj));
}

#[test]
fn objects_require_non_null_throws_on_null() {
    let mut vm = Vm::empty();
    let out = vm.call_static_sig(
        "Ljava/util/Objects;",
        "requireNonNull",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        &[0],
    );
    assert!(matches!(out, Err(VmError::NullPointer { .. })));
}

#[test]
fn objects_require_non_null_msg_throws_on_null() {
    let mut vm = Vm::empty();
    let out = vm.call_static_sig(
        "Ljava/util/Objects;",
        "requireNonNull",
        "(Ljava/lang/Object;Ljava/lang/String;)Ljava/lang/Object;",
        &[0, 0],
    );
    assert!(matches!(out, Err(VmError::NullPointer { .. })));
}

#[test]
fn objects_is_null_non_null() {
    let mut vm = Vm::empty();
    let obj = vm.alloc_object("Ljava/lang/Object;").unwrap();
    let is_null_nonnull = vm.call_static_sig("Ljava/util/Objects;", "isNull", "(Ljava/lang/Object;)Z", &[obj]).unwrap();
    assert_eq!(is_null_nonnull, Outcome::ReturnInt(0));
    let is_null_null = vm.call_static_sig("Ljava/util/Objects;", "isNull", "(Ljava/lang/Object;)Z", &[0]).unwrap();
    assert_eq!(is_null_null, Outcome::ReturnInt(1));
    let non_null_res = vm.call_static_sig("Ljava/util/Objects;", "nonNull", "(Ljava/lang/Object;)Z", &[obj]).unwrap();
    assert_eq!(non_null_res, Outcome::ReturnInt(1));
    let non_null_null = vm.call_static_sig("Ljava/util/Objects;", "nonNull", "(Ljava/lang/Object;)Z", &[0]).unwrap();
    assert_eq!(non_null_null, Outcome::ReturnInt(0));
}

#[test]
fn objects_equals_null_safe() {
    let mut vm = Vm::empty();
    let a = vm.alloc_object("Ljava/lang/Object;").unwrap();
    let b = vm.alloc_object("Ljava/lang/Object;").unwrap();
    let eq = |vm: &mut Vm, x: u32, y: u32| {
        vm.call_static_sig("Ljava/util/Objects;", "equals", "(Ljava/lang/Object;Ljava/lang/Object;)Z", &[x, y])
            .unwrap()
    };
    assert_eq!(eq(&mut vm, 0, 0), Outcome::ReturnInt(1));
    assert_eq!(eq(&mut vm, 0, a), Outcome::ReturnInt(0));
    assert_eq!(eq(&mut vm, a, a), Outcome::ReturnInt(1));
    assert_eq!(eq(&mut vm, a, b), Outcome::ReturnInt(0));
}

#[test]
fn objects_hash_code() {
    let mut vm = Vm::empty();
    let a = vm.alloc_object("Ljava/lang/Object;").unwrap();
    assert_eq!(
        vm.call_static_sig("Ljava/util/Objects;", "hashCode", "(Ljava/lang/Object;)I", &[0]).unwrap(),
        Outcome::ReturnInt(0)
    );
    assert_eq!(
        vm.call_static_sig("Ljava/util/Objects;", "hashCode", "(Ljava/lang/Object;)I", &[a]).unwrap(),
        Outcome::ReturnInt(a as i32)
    );
}

#[test]
fn objects_to_string() {
    let mut vm = Vm::empty();
    let a = vm.alloc_object("Ljava/lang/Object;").unwrap();
    let def = vm.alloc_string("default");
    let as_str = |vm: &mut Vm, out: Outcome| -> String {
        match out {
            Outcome::ReturnObject(h) => vm.string_value(h).unwrap().to_string(),
            other => panic!("expected string, got {other:?}"),
        }
    };
    let o1 = vm.call_static_sig("Ljava/util/Objects;", "toString", "(Ljava/lang/Object;)Ljava/lang/String;", &[0]).unwrap();
    assert_eq!(as_str(&mut vm, o1), "null");
    let o2 = vm.call_static_sig("Ljava/util/Objects;", "toString", "(Ljava/lang/Object;Ljava/lang/String;)Ljava/lang/String;", &[0, def]).unwrap();
    assert_eq!(as_str(&mut vm, o2), "default");
    let o3 = vm.call_static_sig("Ljava/util/Objects;", "toString", "(Ljava/lang/Object;Ljava/lang/String;)Ljava/lang/String;", &[a, def]).unwrap();
    assert_ne!(as_str(&mut vm, o3), "default");
}

fn ret_str(vm: &mut Vm, out: Outcome) -> String {
    match out {
        Outcome::ReturnObject(h) => vm.string_value(h).unwrap().to_string(),
        other => panic!("expected string, got {other:?}"),
    }
}

#[test]
fn string_repeat() {
    let mut vm = Vm::empty();
    let ab = vm.alloc_string("ab");
    let r3 = vm.call_instance(ab, "repeat", "(I)Ljava/lang/String;", &[ab, 3]).unwrap();
    assert_eq!(ret_str(&mut vm, r3), "ababab");
    let r0 = vm.call_instance(ab, "repeat", "(I)Ljava/lang/String;", &[ab, 0]).unwrap();
    assert_eq!(ret_str(&mut vm, r0), "");
    let neg = vm.call_instance(ab, "repeat", "(I)Ljava/lang/String;", &[ab, u32::MAX]);
    assert!(matches!(neg, Err(VmError::IllegalArgument(_))));
}

#[test]
fn string_is_blank() {
    let mut vm = Vm::empty();
    for (s, expected) in [("", 1), ("   ", 1), ("\t\n", 1), (" a ", 0), ("x", 0)] {
        let h = vm.alloc_string(s);
        let out = vm.call_instance(h, "isBlank", "()Z", &[h]).unwrap();
        assert_eq!(out, Outcome::ReturnInt(expected), "isBlank({s:?})");
    }
}

#[test]
fn string_strip() {
    let mut vm = Vm::empty();
    let s = vm.alloc_string("  hi  ");
    let strip = vm.call_instance(s, "strip", "()Ljava/lang/String;", &[s]).unwrap();
    assert_eq!(ret_str(&mut vm, strip), "hi");
    let lead = vm.call_instance(s, "stripLeading", "()Ljava/lang/String;", &[s]).unwrap();
    assert_eq!(ret_str(&mut vm, lead), "hi  ");
    let trail = vm.call_instance(s, "stripTrailing", "()Ljava/lang/String;", &[s]).unwrap();
    assert_eq!(ret_str(&mut vm, trail), "  hi");
    // Non-breaking space is not stripped (Java Character.isWhitespace excludes it).
    let nbsp = vm.alloc_string("\u{00A0}hi\u{00A0}");
    let nb = vm.call_instance(nbsp, "strip", "()Ljava/lang/String;", &[nbsp]).unwrap();
    assert_eq!(ret_str(&mut vm, nb), "\u{00A0}hi\u{00A0}");
}

fn translate_escapes(vm: &mut Vm, input: &str, expected: &str) {
    let h = vm.alloc_string(input);
    let out = vm.call_instance(h, "translateEscapes", "()Ljava/lang/String;", &[h]).unwrap();
    assert_eq!(ret_str(vm, out), expected, "translateEscapes({input:?})");
}

#[test]
fn string_translate_escapes() {
    let mut vm = Vm::empty();
    translate_escapes(&mut vm, "a\\nb", "a\nb");
    translate_escapes(&mut vm, "\\t\\r\\b\\f", "\t\r\u{0008}\u{000C}");
    translate_escapes(&mut vm, "a\\\"b", "a\"b");
    translate_escapes(&mut vm, "back\\\\slash", "back\\slash");
    translate_escapes(&mut vm, "\\u0041\\u0042", "AB");
    translate_escapes(&mut vm, "\\101", "A");
    translate_escapes(&mut vm, "plain", "plain");
}

fn lw(v: i64) -> [u32; 2] {
    [v as u32, ((v as u64) >> 32) as u32]
}

fn lw64(a: i64, b: i64) -> Vec<u32> {
    let la = lw(a);
    let lb = lw(b);
    vec![la[0], la[1], lb[0], lb[1]]
}

fn lw1(a: i64) -> Vec<u32> {
    let la = lw(a);
    vec![la[0], la[1]]
}

#[test]
fn math_exact_int() {
    let mut vm = Vm::empty();
    let m = "Ljava/lang/Math;";
    let call = |vm: &mut Vm, name: &str, sig: &str, a: i32, b: i32| -> i32 {
        match vm.call_static_sig(m, name, sig, &[a as u32, b as u32]).unwrap() {
            Outcome::ReturnInt(v) => v,
            other => panic!("{name}: {other:?}"),
        }
    };
    assert_eq!(call(&mut vm, "addExact", "(II)I", 2, 3), 5);
    assert_eq!(call(&mut vm, "subtractExact", "(II)I", 2, 3), -1);
    assert_eq!(call(&mut vm, "multiplyExact", "(II)I", 6, 7), 42);
    assert_eq!(call(&mut vm, "incrementExact", "(I)I", 41, 0), 42);
    assert_eq!(call(&mut vm, "decrementExact", "(I)I", 42, 0), 41);
    assert_eq!(call(&mut vm, "negateExact", "(I)I", 42, 0), -42);
    assert_eq!(call(&mut vm, "absExact", "(I)I", 42, 0), 42);
    assert!(matches!(
        vm.call_static_sig(m, "addExact", "(II)I", &[i32::MAX as u32, 1]),
        Err(VmError::Arithmetic(_))
    ));
    assert!(matches!(
        vm.call_static_sig(m, "multiplyExact", "(II)I", &[i32::MAX as u32, 2]),
        Err(VmError::Arithmetic(_))
    ));
    assert!(matches!(
        vm.call_static_sig(m, "negateExact", "(I)I", &[i32::MIN as u32, 0]),
        Err(VmError::Arithmetic(_))
    ));
    assert!(matches!(
        vm.call_static_sig(m, "absExact", "(I)I", &[i32::MIN as u32, 0]),
        Err(VmError::Arithmetic(_))
    ));
    assert!(matches!(
        vm.call_static_sig(m, "incrementExact", "(I)I", &[i32::MAX as u32, 0]),
        Err(VmError::Arithmetic(_))
    ));
}

#[test]
fn math_floor_div_mod_int() {
    let mut vm = Vm::empty();
    let m = "Ljava/lang/Math;";
    let fd = |vm: &mut Vm, a: i32, b: i32| -> i32 {
        match vm.call_static_sig(m, "floorDiv", "(II)I", &[a as u32, b as u32]).unwrap() {
            Outcome::ReturnInt(v) => v,
            other => panic!("floorDiv: {other:?}"),
        }
    };
    let fm = |vm: &mut Vm, a: i32, b: i32| -> i32 {
        match vm.call_static_sig(m, "floorMod", "(II)I", &[a as u32, b as u32]).unwrap() {
            Outcome::ReturnInt(v) => v,
            other => panic!("floorMod: {other:?}"),
        }
    };
    assert_eq!(fd(&mut vm, 7, 2), 3);
    assert_eq!(fd(&mut vm, -7, 2), -4);
    assert_eq!(fd(&mut vm, 7, -2), -4);
    assert_eq!(fd(&mut vm, -7, -2), 3);
    assert_eq!(fm(&mut vm, 7, 2), 1);
    assert_eq!(fm(&mut vm, -7, 2), 1);
    assert_eq!(fm(&mut vm, 7, -2), -1);
    assert_eq!(fm(&mut vm, -7, -2), -1);
    assert_eq!(fm(&mut vm, i32::MIN, -1), 0);
    assert!(matches!(
        vm.call_static_sig(m, "floorDiv", "(II)I", &[1, 0]),
        Err(VmError::Arithmetic(_))
    ));
    assert!(matches!(
        vm.call_static_sig(m, "floorMod", "(II)I", &[1, 0]),
        Err(VmError::Arithmetic(_))
    ));
    assert!(matches!(
        vm.call_static_sig(m, "floorDiv", "(II)I", &[i32::MIN as u32, (-1i32) as u32]),
        Err(VmError::Arithmetic(_))
    ));
}

#[test]
fn math_exact_long() {
    let mut vm = Vm::empty();
    let m = "Ljava/lang/Math;";
    let wide = |out: Outcome| -> i64 {
        match out {
            Outcome::ReturnWide(v) => v,
            other => panic!("expected wide, got {other:?}"),
        }
    };
    let int = |out: Outcome| -> i32 {
        match out {
            Outcome::ReturnInt(v) => v,
            other => panic!("expected int, got {other:?}"),
        }
    };
    assert_eq!(wide(vm.call_static_sig(m, "addExact", "(JJ)J", &lw64(2, 3)).unwrap()), 5);
    assert_eq!(
        wide(vm.call_static_sig(m, "multiplyExact", "(JJ)J", &lw64(1000, 1000)).unwrap()),
        1_000_000
    );
    assert_eq!(wide(vm.call_static_sig(m, "floorDiv", "(JJ)J", &lw64(-7, 2)).unwrap()), -4);
    assert_eq!(wide(vm.call_static_sig(m, "floorMod", "(JJ)J", &lw64(-7, 2)).unwrap()), 1);
    assert_eq!(
        wide(vm.call_static_sig(m, "multiplyHigh", "(JJ)J", &lw64(1 << 32, 1 << 32)).unwrap()),
        1
    );
    assert_eq!(int(vm.call_static_sig(m, "toIntExact", "(J)I", &lw1(42)).unwrap()), 42);
    assert!(matches!(
        vm.call_static_sig(m, "toIntExact", "(J)I", &lw1(70_000_000_000)),
        Err(VmError::Arithmetic(_))
    ));
    assert!(matches!(
        vm.call_static_sig(m, "addExact", "(JJ)J", &lw64(i64::MAX, 1)),
        Err(VmError::Arithmetic(_))
    ));
    assert!(matches!(
        vm.call_static_sig(m, "floorDiv", "(JJ)J", &lw64(i64::MIN, -1)),
        Err(VmError::Arithmetic(_))
    ));
}
