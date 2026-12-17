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
fn init_binary_starts_every_service_in_a_class() {
    let dir = temp_dir("class");
    let a = dir.join("a.sh");
    let b = dir.join("b.sh");
    fs::write(&a, "#!/bin/sh\necho hello-a\nexit 0\n").unwrap();
    fs::write(&b, "#!/bin/sh\necho hello-b\nexit 0\n").unwrap();
    fs::set_permissions(&a, fs::Permissions::from_mode(0o755)).unwrap();
    fs::set_permissions(&b, fs::Permissions::from_mode(0o755)).unwrap();

    let rc = dir.join("init.rc");
    fs::write(
        &rc,
        format!(
            "service a {}\nclass main\nservice b {}\nclass main\non boot\n    class_start main\n",
            a.display(),
            b.display()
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
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout.contains("hello-a"), "missing a output: {}", stdout);
    assert!(stdout.contains("hello-b"), "missing b output: {}", stdout);
    assert!(stdout.contains("init: done"), "missing completion: {}", stdout);

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn init_binary_reports_nonzero_service_exit() {
    let dir = temp_dir("exit");
    let script = dir.join("fail.sh");
    fs::write(&script, "#!/bin/sh\necho hello-before-failure\nexit 3\n").unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();

    let rc = dir.join("init.rc");
    fs::write(
        &rc,
        format!("on boot\n    start hello\nservice hello {}\n", script.display()),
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
    assert!(stdout.contains("init: done"), "missing completion: {}", stdout);

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn init_binary_runs_boot_triggers_in_order() {
    let dir = temp_dir("triggers");
    let make_script = |name: &str| {
        let path = dir.join(format!("{name}.sh"));
        fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    };
    let a = make_script("a");
    let b = make_script("b");
    let c = make_script("c");

    let rc = dir.join("init.rc");
    fs::write(
        &rc,
        format!(
            "on early-boot\n    start a\nservice a {}\non boot\n    start b\nservice b {}\non late-init\n    start c\nservice c {}\n",
            a.display(),
            b.display(),
            c.display()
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
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout.contains("init: done"), "missing completion: {}", stdout);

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
    let script = dir.join("t.sh");
    fs::write(&script, "#!/bin/sh\necho property-fired\nexit 0\n").unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();

    let rc = dir.join("init.rc");
    fs::write(
        &rc,
        format!(
            "on property:service.flag=yes\n    start triggered\nservice triggered {}\non boot\n    setprop service.flag yes\n",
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
    assert!(stdout.contains("init: done"), "missing completion: {}", stdout);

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
#[test]
fn init_binary_executes_chown_in_boot() {
    let dir = temp_dir("chown");
    let rc = dir.join("init.rc");
    fs::write(
        &rc,
        "on boot\n    mkdir data\n    write data/file hello\n    chown -1 -1 data/file\n",
    )
    .unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_android2-init"))
        .arg("--rc")
        .arg(&rc)
        .arg("--root")
        .arg(&dir)
        .arg("--timeout")
        .arg("10")
        .output()
        .unwrap();

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout.contains("init: done"), "missing completion: {}", stdout);
    assert!(dir.join("data/file").is_file(), "chown target missing");

    fs::remove_dir_all(&dir).ok();
}
