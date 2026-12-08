#![allow(clippy::expect_used, clippy::unwrap_used)]

use helm_platform::fresh_env::{
    parse_probe_output, FileFreshEnvProbe, FreshEnvProbe, OsFreshEnvProbe,
};
use helm_platform::user_env::{FileUserEnvStore, UserEnvStore, UserEnvValue};

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn sandbox_probe_reads_the_sandbox_user_environment() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("user-env.json");
    FileUserEnvStore::new(&file)
        .set("SCCACHE_DIR", &UserEnvValue::plain("S:/m/caches/sccache"))
        .unwrap();
    let report = FileFreshEnvProbe::new(&file)
        .probe(&names(&["SCCACHE_DIR", "HELM_UNSET_X"]))
        .unwrap();
    assert_eq!(
        report.values["SCCACHE_DIR"].as_deref(),
        Some("S:/m/caches/sccache")
    );
    assert_eq!(report.values["HELM_UNSET_X"], None);
}

#[test]
fn probe_output_parsing_treats_null_and_empty_as_unset() {
    let parsed = parse_probe_output(
        &names(&["A", "B", "C"]),
        "{\"A\":\"x\",\"B\":null,\"C\":\"\"}",
    )
    .unwrap();
    assert_eq!(parsed["A"].as_deref(), Some("x"));
    assert_eq!(parsed["B"], None);
    assert_eq!(parsed["C"], None);
    assert!(parse_probe_output(&names(&["A"]), "not json").is_err());
}

#[cfg(windows)]
#[test]
fn windows_probe_sees_the_fresh_user_environment() {
    let report = OsFreshEnvProbe
        .probe(&names(&["USERPROFILE", "HELM_SURELY_UNSET_VAR_123"]))
        .unwrap();
    let profile = report.values["USERPROFILE"]
        .clone()
        .expect("USERPROFILE set");
    assert!(std::path::Path::new(&profile).is_absolute());
    assert_eq!(report.values["HELM_SURELY_UNSET_VAR_123"], None);
    assert!(report.method.contains("-NoProfile"));
}

#[cfg(not(windows))]
#[test]
fn native_probe_is_unsupported_off_windows() {
    assert!(OsFreshEnvProbe.probe(&names(&["HOME"])).is_err());
}
