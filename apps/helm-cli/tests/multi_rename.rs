//! Integration tests for `helm-cli multi-rename` and workspace apply/undo.
//!
//! Asserts domain side effects on the real filesystem (new basenames present,
//! originals gone / restored), not mere exit 0.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
// Linux/Windows-only tests use some imports; they idle elsewhere.
#![cfg_attr(not(any(target_os = "linux", windows)), allow(unused_imports))]

use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn helm_cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_helm-cli"))
}

fn names(dir: &Path) -> BTreeSet<String> {
    fs::read_dir(dir)
        .expect("read_dir")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[cfg(any(target_os = "linux", windows))]
fn run_workspace_script(root: &Path, script: &str) -> Output {
    // Unique non-existent store path per spawn so a later process on the same
    // --root does not restore tabs from an earlier flush, and so we take the
    // missing-file → --root open path (not open_from_session on an empty file).
    let session_dir = tempfile::tempdir().expect("session store dir");
    let session_path = session_dir.path().join("session.toml");
    let mut child = helm_cli()
        .arg("workspace")
        .arg("--root")
        .arg(root)
        .arg("--session-store")
        .arg(&session_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("helm-cli workspace must spawn");
    child
        .stdin
        .take()
        .expect("stdin must be piped")
        .write_all(script.as_bytes())
        .expect("write script to stdin");
    child
        .wait_with_output()
        .expect("helm-cli workspace must run to completion")
}

/// One-shot CLI: search `.txt` → `-[C].txt` renames alpha/beta on disk.
#[test]
fn multi_rename_cli_renames_two_files() {
    let dir = tempfile::tempdir().expect("tempdir");
    let alpha = dir.path().join("alpha.txt");
    let beta = dir.path().join("beta.txt");
    fs::write(&alpha, b"alpha-body").expect("write alpha");
    fs::write(&beta, b"beta-body").expect("write beta");

    let out = helm_cli()
        .arg("multi-rename")
        .arg("--search=.txt")
        .arg("--replace=-[C].txt")
        .arg("--counter-start=1")
        .arg("--counter-width=1")
        .arg(&alpha)
        .arg(&beta)
        .output()
        .expect("helm-cli multi-rename must spawn");
    assert!(
        out.status.success(),
        "multi-rename must exit 0; stderr:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );

    assert_eq!(
        names(dir.path()),
        set(&["alpha-1.txt", "beta-2.txt"]),
        "files must exist under new basenames"
    );
    assert_eq!(
        fs::read(dir.path().join("alpha-1.txt")).expect("read alpha-1"),
        b"alpha-body"
    );
    assert_eq!(
        fs::read(dir.path().join("beta-2.txt")).expect("read beta-2"),
        b"beta-body"
    );
}

/// UX-11: `--mask` builds names from `[N]`/`[E]`/`[C]`, then a `--regex`
/// search rewrites them with a capture group.
#[test]
fn multi_rename_cli_mask_and_regex_rename_on_disk() {
    let dir = tempfile::tempdir().expect("tempdir");
    let alpha = dir.path().join("alpha.txt");
    let beta = dir.path().join("beta.log");
    fs::write(&alpha, b"alpha-body").expect("write alpha");
    fs::write(&beta, b"beta-body").expect("write beta");

    let out = helm_cli()
        .arg("multi-rename")
        .arg("--mask=[N]_[C].[E]")
        .arg("--counter-width=2")
        .arg("--regex")
        .arg(r"--search=^([a-z]+)_(\d+)")
        .arg("--replace=$2-$1")
        .arg(&alpha)
        .arg(&beta)
        .output()
        .expect("helm-cli multi-rename must spawn");
    assert!(
        out.status.success(),
        "multi-rename must exit 0; stderr:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(names(dir.path()), set(&["01-alpha.txt", "02-beta.log"]));
    assert_eq!(
        fs::read(dir.path().join("01-alpha.txt")).expect("read"),
        b"alpha-body"
    );
}

/// UX-11: an invalid `--regex` pattern is refused and nothing is renamed.
#[test]
fn multi_rename_cli_refuses_an_invalid_regex() {
    let dir = tempfile::tempdir().expect("tempdir");
    let alpha = dir.path().join("alpha.txt");
    fs::write(&alpha, b"alpha-body").expect("write alpha");

    let out = helm_cli()
        .arg("multi-rename")
        .arg("--regex")
        .arg("--search=(")
        .arg(&alpha)
        .output()
        .expect("helm-cli multi-rename must spawn");
    assert!(!out.status.success(), "an invalid pattern must fail");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("regular expression"),
        "stderr names the problem: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(names(dir.path()), set(&["alpha.txt"]));
}

/// Workspace exec apply + undo: originals restored with content.
// Local undo (stash / mutation proofs) needs Linux or Windows NTFS identity; see
// `LocalProvider::strong_path_geometry`.
#[cfg(any(target_os = "linux", windows))]
#[test]
fn workspace_multi_rename_apply_and_undo_restores_originals() {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::write(dir.path().join("alpha.txt"), b"alpha-body").expect("write alpha");
    fs::write(dir.path().join("beta.txt"), b"beta-body").expect("write beta");

    let script = "exec select.pattern {\"pattern\":\"*.txt\"}\n\
                  exec file.multi_rename.apply {\"search\":\".txt\",\"replace\":\"-[C].txt\",\"counter_start\":1,\"counter_width\":1}\n\
                  exec file.multi_rename.undo\n";
    let out = run_workspace_script(dir.path(), script);
    assert!(
        out.status.success(),
        "workspace apply+undo must succeed; stderr:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );

    assert_eq!(
        names(dir.path()),
        set(&["alpha.txt", "beta.txt"]),
        "undo must restore original basenames"
    );
    assert_eq!(
        fs::read(dir.path().join("alpha.txt")).expect("read alpha"),
        b"alpha-body"
    );
    assert_eq!(
        fs::read(dir.path().join("beta.txt")).expect("read beta"),
        b"beta-body"
    );
}
