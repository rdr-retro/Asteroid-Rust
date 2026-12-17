use android2_vm::{Outcome, Vm, VmError};

const BIG_DEX: &str = "../../../android-2.0-aosp/cts/tools/dex-tools/dex/classes.dex";

fn load() -> Vm {
    let data = std::fs::read(BIG_DEX).expect("real classes.dex from the AOSP tree");
    let dex = android2_dex::DexFile::parse(&data).expect("parse classes.dex");
    Vm::new(dex)
}

#[test]
fn objects_require_non_null_else_and_check_index() {
    let mut vm = load();
    let a = vm.alloc_string("a");
    let b = vm.alloc_string("b");

    assert_eq!(
        vm.call_static("Ljava/util/Objects;", "requireNonNullElse", &[a, 0])
            .unwrap(),
        Outcome::ReturnObject(a)
    );
    assert_eq!(
        vm.call_static("Ljava/util/Objects;", "requireNonNullElse", &[0, b])
            .unwrap(),
        Outcome::ReturnObject(b)
    );
    assert!(matches!(
        vm.call_static("Ljava/util/Objects;", "requireNonNullElse", &[0, 0]),
        Err(VmError::NullPointer { .. })
    ));

    assert_eq!(
        vm.call_static("Ljava/util/Objects;", "checkIndex", &[2, 5])
            .unwrap(),
        Outcome::ReturnInt(2)
    );
    assert!(matches!(
        vm.call_static("Ljava/util/Objects;", "checkIndex", &[5, 5]),
        Err(VmError::IndexOutOfBounds(_))
    ));
    assert!(matches!(
        vm.call_static("Ljava/util/Objects;", "checkIndex", &[u32::MAX, 5]),
        Err(VmError::IndexOutOfBounds(_))
    ));

    assert_eq!(
        vm.call_static("Ljava/util/Objects;", "checkFromIndexSize", &[0, 5, 10])
            .unwrap(),
        Outcome::ReturnInt(0)
    );
    assert!(matches!(
        vm.call_static("Ljava/util/Objects;", "checkFromIndexSize", &[6, 5, 10]),
        Err(VmError::IndexOutOfBounds(_))
    ));
    assert!(matches!(
        vm.call_static("Ljava/util/Objects;", "checkFromIndexSize", &[0, 11, 10]),
        Err(VmError::IndexOutOfBounds(_))
    ));

    assert_eq!(
        vm.call_static("Ljava/util/Objects;", "checkFromToIndex", &[2, 5, 10])
            .unwrap(),
        Outcome::ReturnInt(2)
    );
    assert!(matches!(
        vm.call_static("Ljava/util/Objects;", "checkFromToIndex", &[5, 2, 10]),
        Err(VmError::IndexOutOfBounds(_))
    ));
}