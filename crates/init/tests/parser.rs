use asteroid_init::InitRc;

#[test]
#[ignore = "reads the real AOSP tree at ../../../android-2.0-aosp/system/core/rootdir/init.rc (not in repo); see HITO 1 / PORTING.md"]
fn parses_real_aosp_init_rc() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../android-2.0-aosp/system/core/rootdir/init.rc");
    let input = std::fs::read_to_string(path).expect("init.rc should exist");
    let rc = InitRc::parse(&input).expect("init.rc should parse");
    // Sanity: AOSP 2.0 init.rc has a meaningful number of actions/services.
    assert!(!rc.actions.is_empty());
    assert!(!rc.services.is_empty());
    // There should be an "on init" action.
    assert!(rc.actions.iter().any(|a| a.trigger == "init"));
    // There should be a "service" section.
    assert!(rc.services.iter().any(|s| !s.name.is_empty()));
}
