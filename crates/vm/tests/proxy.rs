use android2_vm::Vm;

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
