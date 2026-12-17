use android2_vm::{Outcome, Vm};

const BIG_DEX: &str = "../../../android-2.0-aosp/cts/tools/dex-tools/dex/classes.dex";

fn load() -> Vm {
    let data = std::fs::read(BIG_DEX).expect("real classes.dex from the AOSP tree");
    let dex = android2_dex::DexFile::parse(&data).expect("parse classes.dex");
    Vm::new(dex)
}

#[ignore = "requires the real AOSP tree at ../../../android-2.0-aosp/... (not in repo); see HITO 1 / PORTING.md"]
#[test]
fn thread_start_and_join() {
    let mut vm = load();

    // Create a ThreadGroup: new ThreadGroup(null, "system")
    let group = vm
        .alloc_object("Ljava/lang/ThreadGroup;")
        .expect("alloc ThreadGroup");
    let group_name = vm.alloc_string("system");
    vm.call_instance(
        group,
        "<init>",
        "(Ljava/lang/ThreadGroup;Ljava/lang/String;)V",
        &[group, 0, group_name],
    )
    .expect("ThreadGroup.<init>");

    // Create a Thread: new Thread(group, "test-thread")
    let thread = vm.alloc_object("Ljava/lang/Thread;").expect("alloc Thread");
    let thread_name = vm.alloc_string("test-thread");
    vm.call_instance(
        thread,
        "<init>",
        "(Ljava/lang/ThreadGroup;Ljava/lang/String;)V",
        &[thread, group, thread_name],
    )
    .expect("Thread.<init>");

    // Thread.start() should spawn a real Rust thread running run()
    vm.call_instance(thread, "start", "()V", &[thread])
        .expect("Thread.start");

    // Thread should be alive after start
    let alive = vm
        .call_instance(thread, "isAlive", "()Z", &[thread])
        .expect("Thread.isAlive");
    match alive {
        Outcome::ReturnInt(v) => assert_ne!(v, 0, "thread should be alive after start"),
        other => panic!("isAlive must return Z, got {other:?}"),
    }

    // Thread.join() should wait for the thread to complete
    let join_result = vm
        .call_instance(thread, "join", "()V", &[thread])
        .expect("Thread.join");
    match join_result {
        Outcome::ReturnVoid => {}
        other => panic!("join must return V, got {other:?}"),
    }

    // Thread should not be alive after join
    let alive = vm
        .call_instance(thread, "isAlive", "()Z", &[thread])
        .expect("Thread.isAlive after join");
    match alive {
        Outcome::ReturnInt(v) => assert_eq!(v, 0, "thread should not be alive after join"),
        other => panic!("isAlive must return Z, got {other:?}"),
    }
}
