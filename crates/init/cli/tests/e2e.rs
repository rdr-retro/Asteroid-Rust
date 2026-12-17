use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "android2-init-e2e-{}-{}",
        tag,
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn init_binary_runs_boot_service_and_waits_for_it() {
    let dir = temp_dir("boot");
    let script = dir.join("hello.sh");
    fs::write(&script, "#!/bin/sh\necho hello-from-service\nexit 0\n").unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();

    let rc = dir.join("init.rc");
    fs::write(
        &rc,
        format!(
            "on boot\n    start hello\nservice hello {}\n",
            script.display()
        ),
    )
    .unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_android2-init"))
        .arg("--rc")
        .arg(&rc)
        .arg("--root")
        .arg("/")
        .arg("--timeout")
        .arg("10")
        .output()
        .unwrap();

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
    assert!(stdout.contains("init: done"), "missing completion line: {}", stdout);
    assert!(stdout.contains("service hello exited"), "missing exit report: {}", stdout);

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn init_binary_rejects_unknown_boot_trigger_with_failure() {
    let dir = temp_dir("missing-trigger");
    let rc = dir.join("init.rc");
    fs::write(&rc, "on other\n    export A B\n").unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_android2-init"))
        .arg("--rc")
        .arg(&rc)
        .arg("--root")
        .arg("/")
        .output()
        .unwrap();

    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("boot failed"),
        "unexpected stderr: {}",
        stderr
    );

    fs::remove_dir_all(&dir).ok();
}