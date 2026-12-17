use android2_binder::Binder;
use android2_vm::Vm;

struct EchoService;
impl Binder for EchoService {
    fn on_transact(
        &mut self,
        _code: u32,
        data: &[u8],
        reply: &mut Vec<u8>,
    ) -> Result<(), android2_binder::BinderError> {
        reply.extend_from_slice(data);
        Ok(())
    }
}

fn empty_dex() -> android2_dex::DexFile {
    use android2_dex::Header;
    android2_dex::DexFile {
        header: Header {
            file_size: 0,
            header_size: 0,
            endian_tag: 0,
            string_ids_size: 0,
            string_ids_off: 0,
            type_ids_size: 0,
            type_ids_off: 0,
            proto_ids_size: 0,
            proto_ids_off: 0,
            field_ids_size: 0,
            field_ids_off: 0,
            method_ids_size: 0,
            method_ids_off: 0,
            class_defs_size: 0,
            class_defs_off: 0,
            data_size: 0,
            data_off: 0,
        },
        strings: Vec::new(),
        types: Vec::new(),
        protos: Vec::new(),
        fields: Vec::new(),
        methods: Vec::new(),
        classes: Vec::new(),
    }
}

#[test]
fn binder_transact_routes_to_local_object() {
    let dex = empty_dex();
    let mut vm = Vm::new(dex);
    let handle = vm.binder_driver_mut().register_local(Box::new(EchoService));

    let mut reply = Vec::new();
    vm.binder_driver_mut()
        .transact(handle, 42, b"hello binder", &mut reply)
        .unwrap();
    assert_eq!(reply, b"hello binder");
}

#[test]
fn binder_bad_handle_errors() {
    let dex = empty_dex();
    let mut vm = Vm::new(dex);
    let mut reply = Vec::new();
    let err = vm
        .binder_driver_mut()
        .transact(9999, 0, b"", &mut reply)
        .unwrap_err();
    assert!(matches!(
        err,
        android2_binder::BinderError::BadHandle
    ));
}
