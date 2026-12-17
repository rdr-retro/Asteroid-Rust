use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "android2-init-e2e-{}-{}-{}",
        tag,
        std::process::id(),
        n
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn script_in(dir: &Path, name: &str, body: &str) -> PathBuf {
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let script = bin.join(name);
    fs::write(&script, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&script, PermissionsExt::from_mode(0o755)).unwrap();
    script
}

fn run_init(dir: &Path, rc: &str, timeout: &str) -> std::process::Output {
    let rc_path = dir.join("init.rc");
    fs::write(&rc_path, rc).unwrap();
    Command::new(env!("CARGO_BIN_EXE_android2-init"))
        .arg("--rc")
        .arg(&rc_path)
        .arg("--root")
        .arg(dir)
        .arg("--once")
        .arg("--timeout")
        .arg(timeout)
        .output()
        .expect("failed to spawn android2-init")
}

#[test]
fn init_binary_runs_boot_service_and_waits_for_it() {
    let dir = temp_dir("boot");
    script_in(&dir, "hello.sh", "echo hello-from-service\nexit 0");

    let rc = "on boot\n    start hello\nservice hello /bin/hello.sh\n";
    let out = run_init(&dir, rc, "10");

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "exit {:?}, stderr: {}",
        out.status,
        stderr
    );
    assert!(
        stdout.contains("hello-from-service"),
        "service output missing in: {}",
        stdout
    );
    assert!(
        stdout.contains("init: done"),
        "missing completion line: {}",
        stdout
    );
    assert!(
        stdout.contains("service hello exited"),
        "missing exit report: {}",
        stdout
    );

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn init_binary_starts_every_service_in_a_class() {
    let dir = temp_dir("class");
    script_in(&dir, "a.sh", "echo hello-a\nexit 0");
    script_in(&dir, "b.sh", "echo hello-b\nexit 0");

    let rc =
        "service a /bin/a.sh\n    class main\nservice b /bin/b.sh\n    class main\non boot\n    class_start main\n";
    let out = run_init(&dir, rc, "10");

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout.contains("hello-a"), "missing a output: {}", stdout);
    assert!(stdout.contains("hello-b"), "missing b output: {}", stdout);
    assert!(
        stdout.contains("init: done"),
        "missing completion: {}",
        stdout
    );

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn init_binary_reports_nonzero_service_exit() {
    let dir = temp_dir("exit");
    script_in(&dir, "fail.sh", "echo hello-before-failure\nexit 3");

    let rc = "on boot\n    start hello\nservice hello /bin/fail.sh\n";
    let out = run_init(&dir, rc, "10");

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "init should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        stdout.contains("hello-before-failure"),
        "missing service output: {}",
        stdout
    );
    assert!(
        stdout.contains("exit status: 3"),
        "missing exit code: {}",
        stdout
    );
    assert!(
        stdout.contains("init: done"),
        "missing completion: {}",
        stdout
    );

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn init_binary_runs_boot_triggers_in_order() {
    let dir = temp_dir("triggers");
    script_in(&dir, "a.sh", "exit 0");
    script_in(&dir, "b.sh", "exit 0");
    script_in(&dir, "c.sh", "exit 0");

    let rc = "on early-boot\n    start a\nservice a /bin/a.sh\non boot\n    start b\nservice b /bin/b.sh\non late-init\n    start c\nservice c /bin/c.sh\n";
    let out = run_init(&dir, rc, "10");

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        stdout.contains("init: done"),
        "missing completion: {}",
        stdout
    );

    let positions = ["early-boot", "boot", "late-init"]
        .iter()
        .map(|trigger| stdout.find(&format!("init: trigger {trigger}")).unwrap())
        .collect::<Vec<_>>();
    assert!(
        positions.windows(2).all(|w| w[0] < w[1]),
        "triggers out of order: {positions:?}"
    );
    for name in ["a", "b", "c"] {
        assert!(
            stdout.contains(&format!("service {name} exited")),
            "missing {name} exit: {}",
            stdout
        );
    }

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn init_binary_fires_property_trigger_from_boot() {
    let dir = temp_dir("property");
    script_in(&dir, "t.sh", "echo property-fired\nexit 0");

    let rc = "on property:service.flag=yes\n    start triggered\nservice triggered /bin/t.sh\non boot\n    setprop service.flag yes\n";
    let out = run_init(&dir, rc, "10");

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        stdout.contains("property-fired"),
        "missing property trigger output: {}",
        stdout
    );
    assert!(
        stdout.contains("service triggered exited"),
        "missing service exit: {}",
        stdout
    );
    assert!(
        stdout.contains("init: done"),
        "missing completion: {}",
        stdout
    );

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn init_binary_rejects_unknown_boot_trigger_with_failure() {
    let dir = temp_dir("missing-trigger");
    let rc = "on other\n    export A B\n";
    let out = run_init(&dir, rc, "10");

    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("boot failed"),
        "unexpected stderr: {}",
        stderr
    );

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn init_binary_executes_chown_in_boot() {
    let dir = temp_dir("chown");
    let rc = "on boot\n    mkdir data\n    write data/file hello\n    chown -1 -1 data/file\n";
    let out = run_init(&dir, rc, "10");

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        stdout.contains("init: done"),
        "missing completion: {}",
        stdout
    );
    assert!(dir.join("data/file").is_file(), "chown target missing");

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn init_property_service_socket_getprop_and_setprop() {
    let dir = temp_dir("propsvc");
    fs::write(dir.join("init.rc"), "on boot\nexport PATH /sbin\n").unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_android2-init"))
        .arg("--rc")
        .arg(dir.join("init.rc"))
        .arg("--root")
        .arg(&dir)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("failed to spawn android2-init");

    std::thread::sleep(Duration::from_secs(1));

    // Check the child is still running
    match child.try_wait() {
        Ok(Some(status)) => panic!("android2-init exited early with status: {status}"),
        Ok(None) => {} // still running
        Err(e) => panic!("failed to wait on child: {e}"),
    }

    let socket_path = dir.join("property_service");
    let mut socket_exists = socket_path.exists();
    for _ in 0..30 {
        if socket_exists {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
        socket_exists = socket_path.exists();
    }
    assert!(socket_exists, "property service socket not created");

    fn prop_req(dir: &Path, req: &[u8]) -> String {
        let mut stream =
            UnixStream::connect(dir.join("property_service")).expect("connect to property service");
        stream.write_all(req).expect("write request");
        let mut resp = [0u8; 256];
        let n = stream.read(&mut resp).expect("read response");
        String::from_utf8_lossy(&resp[..n]).trim().to_string()
    }

    assert_eq!(
        prop_req(&dir, b"getprop ro.build.version\n"),
        "",
        "getprop unset should return empty"
    );
    assert_eq!(
        prop_req(&dir, b"setprop ro.build.version 2.0\n"),
        "OK",
        "setprop should return OK"
    );
    assert_eq!(
        prop_req(&dir, b"getprop ro.build.version\n"),
        "2.0",
        "getprop should return 2.0"
    );

    let _ = child.kill();
    let _ = child.wait();
    fs::remove_dir_all(&dir).ok();
}
