#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

fn helm_cli(config: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_helm-cli"))
        .arg("managed")
        .arg("--config-dir")
        .arg(config)
        .args(args)
        .output()
        .expect("run helm-cli")
}

fn helm_cli_json(config: &Path, args: &[&str]) -> Value {
    let mut full = vec!["--json"];
    full.extend_from_slice(args);
    let output = helm_cli(config, &full);
    assert!(
        output.status.success(),
        "helm-cli managed {:?} failed:\nstdout: {}\nstderr: {}",
        args,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    serde_json::from_slice(&output.stdout).expect("valid json output")
}

#[test]
fn cli_unified_root_auto_tools_and_shell_hook_round_trip() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let cfg = tmp.path().join("cfg");
    let unified = tmp.path().join("unified");
    let repo = tmp.path().join("sample-repo");
    fs::create_dir_all(&cfg).unwrap();
    fs::create_dir_all(&unified).unwrap();
    fs::create_dir_all(&repo).unwrap();
    fs::write(repo.join("Cargo.toml"), "[package]\nname = \"sample\"\n").unwrap();

    // 1. Add unified root with --all-kinds and --auto-configure-tools
    let added = helm_cli_json(
        &cfg,
        &[
            "config",
            "add-location",
            "main",
            "--path",
            &unified.display().to_string(),
            "--mode",
            "allocate",
            "--all-kinds",
            "--auto-configure-tools",
        ],
    );
    assert_eq!(added["dryRun"], false);

    // 2. Immediately emit env for the Rust repo
    let env_out = helm_cli_json(
        &cfg,
        &[
            "env",
            "--shell",
            "json",
            "--repo",
            &repo.display().to_string(),
        ],
    );
    let cargo_dir = env_out["env"]["CARGO_TARGET_DIR"]
        .as_str()
        .expect("CARGO_TARGET_DIR present");
    assert!(cargo_dir.contains("cache"), "got {cargo_dir}");

    // 3. Preview, install, and remove shell-hook on a temp PowerShell profile
    let profile = tmp.path().join("Microsoft.PowerShell_profile.ps1");
    let original = b"# user prompt\r\nfunction prompt { 'PS> ' }\r\n";
    fs::write(&profile, original).unwrap();

    let dry = helm_cli_json(
        &cfg,
        &[
            "shell-hook",
            "install",
            "--shell",
            "pwsh",
            "--profile",
            &profile.display().to_string(),
            "--dry-run",
        ],
    );
    assert_eq!(dry["dryRun"], true);
    assert!(dry["snippet"]
        .as_str()
        .unwrap()
        .contains("# >>> helm managed folders >>>"));
    assert_eq!(fs::read(&profile).unwrap(), original);

    let installed = helm_cli_json(
        &cfg,
        &[
            "shell-hook",
            "install",
            "--shell",
            "pwsh",
            "--profile",
            &profile.display().to_string(),
        ],
    );
    assert_eq!(installed["installed"], true);
    assert_eq!(installed["changed"], true);

    let removed = helm_cli_json(
        &cfg,
        &[
            "shell-hook",
            "remove",
            "--shell",
            "pwsh",
            "--profile",
            &profile.display().to_string(),
        ],
    );
    assert_eq!(removed["installed"], false);
    assert_eq!(removed["changed"], true);
    assert_eq!(fs::read(&profile).unwrap(), original);
}
