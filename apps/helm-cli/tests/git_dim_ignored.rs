#![allow(clippy::expect_used)]

use std::path::Path;
use std::process::{Command, Output};

const FIELD: &str = "vcs.git_dim_ignored";

fn settings(store: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_helm-cli"))
        .args(["settings", "--store"])
        .arg(store)
        .args(args)
        .output()
        .expect("run settings")
}

fn success(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("settings output")
}

fn setting_token(enabled: bool) -> String {
    format!("{FIELD}={enabled}")
}

#[test]
fn legacy_settings_default_to_no_dimming_and_round_trip_cli_writes() {
    let temp = tempfile::tempdir().expect("settings directory");
    let store = temp.path().join("settings.toml");
    std::fs::write(&store, "[vcs]\ngit = true\n").expect("legacy settings");
    let default = setting_token(false);
    assert!(success(settings(&store, &[]))
        .split_whitespace()
        .any(|token| token == default));

    for enabled in [true, false] {
        let value = enabled.to_string();
        let preference = setting_token(enabled);
        let output = success(settings(&store, &["set", FIELD, &value]));
        assert_eq!(output.trim(), format!("set: {preference}"));
        assert!(success(settings(&store, &[]))
            .split_whitespace()
            .any(|token| token == preference));
    }
}

#[test]
fn git_off_refuses_the_setting_and_preserves_the_file() {
    let temp = tempfile::tempdir().expect("settings directory");
    let store = temp.path().join("settings.toml");
    let legacy = "[vcs]\ngit = false\n";
    std::fs::write(&store, legacy).expect("legacy settings");
    let output = settings(&store, &["set", FIELD, "true"]);
    assert!(!output.status.success());
    let reason = String::from_utf8_lossy(&output.stderr);
    assert!(reason.contains("Needs Git integration"), "{reason}");
    assert_eq!(
        std::fs::read_to_string(&store).expect("saved settings"),
        legacy
    );
}
