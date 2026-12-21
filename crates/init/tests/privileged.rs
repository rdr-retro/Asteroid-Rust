use asteroid_init::{ExecError, Init, InitRc};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

fn temp_root(tag: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "asteroid-init-priv-{}-{}-{}",
        tag,
        std::process::id(),
        n
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root
}

fn run_boot(rc: &str, root: &Path) -> Result<(), ExecError> {
    let rc = InitRc::parse(rc).unwrap();
    let mut init = Init::new(rc, root);
    init.run_action("boot")
}

fn write_file(root: &Path, name: &str) -> PathBuf {
    let path = root.join(name);
    fs::write(&path, "x").unwrap();
    path
}

#[test]
fn chown_no_change_is_ok() {
    let root = temp_root("chown-noop");
    write_file(&root, "file.txt");

    let rc = "on boot\nchown -1 -1 file.txt\n";
    let mut init = Init::new(InitRc::parse(rc).unwrap(), &root);
    let result = init.run_action("boot");
    assert!(result.is_ok(), "chown failed: {:?}", result.err());
    assert!(init.log.iter().any(|l| l == "chown -1 -1 file.txt"));
}

#[test]
fn chown_unknown_user_errors() {
    let root = temp_root("chown-unk-user");
    write_file(&root, "file.txt");

    let rc = "on boot\nchown no-such-user 1 file.txt\n";
    assert!(matches!(run_boot(rc, &root), Err(ExecError::Io(_))));
}

#[test]
fn chown_unknown_group_errors() {
    let root = temp_root("chown-unk-group");
    write_file(&root, "file.txt");

    let rc = "on boot\nchown 0 no-such-group file.txt\n";
    assert!(matches!(run_boot(rc, &root), Err(ExecError::Io(_))));
}

#[test]
fn chown_missing_path_errors() {
    let root = temp_root("chown-missing");

    let rc = "on boot\nchown -1 -1 does-not-exist\n";
    assert!(matches!(run_boot(rc, &root), Err(ExecError::Io(_))));
}

#[test]
fn chown_numeric_current_ids_is_ok() {
    let root = temp_root("chown-numeric");
    let file = write_file(&root, "file.txt");

    let meta = fs::metadata(&file).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let rc = format!("on boot\nchown {} {} file.txt\n", meta.uid(), meta.gid());
        match run_boot(&rc, &root) {
            Ok(()) => {}
            Err(e) => panic!("numeric chown failed: {e:?}"),
        }
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
    }
}

#[cfg(target_os = "linux")]
#[test]
fn mount_failure_is_reported() {
    let root = temp_root("mount-fail");
    fs::create_dir_all(root.join("target")).unwrap();

    let rc = format!(
        "on boot\nmount tmpfs tmpfs {}\n",
        root.join("no-such-mount-point").display()
    );
    assert!(matches!(run_boot(&rc, &root), Err(ExecError::Io(_))));
}

#[cfg(target_os = "linux")]
#[test]
fn mount_bad_fs_is_reported() {
    let root = temp_root("mount-fail2");
    fs::create_dir_all(root.join("target")).unwrap();

    let rc = format!(
        "on boot\nmount no-such-fs tmpfs {}\n",
        root.join("target").display()
    );
    assert!(matches!(run_boot(&rc, &root), Err(ExecError::Io(_))));
}
