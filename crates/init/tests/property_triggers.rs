use android2_init::{Init, InitRc};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "android2-init-property-{}-{}-{}",
        tag,
        std::process::id(),
        n
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn setprop_fires_matching_property_triggers() {
    let dir = temp_dir("exact");

    let rc = InitRc::parse(
        "on property:service.test=1
            export fired exact
        on property:service.test
            export fired_any yes
        on property:other=1
            export wrong yes
        on boot
            setprop service.test 1
",
    )
    .unwrap();

    let mut init = Init::new(rc, &dir);
    init.run_action("boot").unwrap();

    assert_eq!(
        init.props.get("service.test").map(String::as_str),
        Some("1")
    );
    assert_eq!(init.env.get("fired").map(String::as_str), Some("exact"));
    assert_eq!(init.env.get("fired_any").map(String::as_str), Some("yes"));
    assert!(!init.env.contains_key("wrong"));

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn property_trigger_feedback_is_depth_capped() {
    let dir = temp_dir("feedback");
    let rc = InitRc::parse(
        "on property:service.loop=1
            setprop service.loop 1
        on boot
            setprop service.loop 1
",
    )
    .unwrap();

    let mut init = Init::new(rc, &dir);
    init.run_action("boot").unwrap();

    assert_eq!(
        init.props.get("service.loop").map(String::as_str),
        Some("1")
    );
    let iterations = init
        .log
        .iter()
        .filter(|line| line.starts_with("setprop service.loop"))
        .count();
    assert!(
        iterations <= 40,
        "property trigger feedback not capped: {iterations} iterations"
    );

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn property_trigger_rejects_different_value() {
    let dir = temp_dir("value");

    let rc = InitRc::parse(
        "on property:service.test=1
            export fired yes
        on boot
            setprop service.test 2
",
    )
    .unwrap();

    let mut init = Init::new(rc, &dir);
    init.run_action("boot").unwrap();

    assert!(!init.env.contains_key("fired"));

    fs::remove_dir_all(&dir).ok();
}
