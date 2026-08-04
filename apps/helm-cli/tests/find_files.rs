//! Integration tests for `helm-cli find` (Phase 6 find-files product loop).
//!
//! Drives the built binary against a real temp tree — name hits, content hits,
//! and domain paths (not exit 0 alone).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;
use std::io::Write;
use std::process::{Command, Output, Stdio};

fn helm_cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_helm-cli"))
}

fn run(args: &[&std::ffi::OsStr]) -> Output {
    helm_cli()
        .args(args)
        .output()
        .expect("helm-cli binary must spawn and run to completion")
}

fn run_workspace(root: &std::path::Path, script: &str) -> Output {
    // Path must not exist yet — an empty NamedTempFile would be treated as a
    // present store and open_from_session would fall back to VFS `/`.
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
        .as_mut()
        .expect("stdin")
        .write_all(script.as_bytes())
        .expect("write script");
    child
        .wait_with_output()
        .expect("helm-cli workspace must run to completion")
}

fn fixture_tree() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::create_dir_all(dir.path().join("nest")).expect("nest");
    fs::write(dir.path().join("nest/target.txt"), b"name-only").expect("target");
    fs::write(dir.path().join("nest/other.txt"), b"nope").expect("other");
    fs::create_dir_all(dir.path().join("docs")).expect("docs");
    fs::write(
        dir.path().join("docs/match.txt"),
        b"hello FIND_NEEDLE world",
    )
    .expect("match");
    fs::write(dir.path().join("docs/miss.txt"), b"no needle here").expect("miss");
    dir
}

#[test]
fn find_name_reports_nested_hit_path() {
    let dir = fixture_tree();
    let output = run(&[
        "find".as_ref(),
        "--root".as_ref(),
        dir.path().as_os_str(),
        "--name".as_ref(),
        "target.txt".as_ref(),
    ]);
    assert!(
        output.status.success(),
        "expected success, stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("nest/target.txt") || stdout.contains("nest\\target.txt"),
        "stdout must include nested hit path, got:\n{stdout}"
    );
    assert!(
        !stdout.contains("other.txt"),
        "unrelated file must not appear, got:\n{stdout}"
    );
}

#[test]
fn find_content_reports_file_with_needle() {
    let dir = fixture_tree();
    let output = run(&[
        "find".as_ref(),
        "--root".as_ref(),
        dir.path().as_os_str(),
        "--name".as_ref(),
        "".as_ref(),
        "--content".as_ref(),
        "FIND_NEEDLE".as_ref(),
    ]);
    assert!(
        output.status.success(),
        "expected success, stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("docs/match.txt") || stdout.contains("docs\\match.txt"),
        "content hit must appear, got:\n{stdout}"
    );
    assert!(
        !stdout.contains("miss.txt"),
        "non-matching content file must not appear, got:\n{stdout}"
    );
}

#[test]
fn workspace_find_start_and_query_find_surfaces_hits() {
    let dir = fixture_tree();
    let output = run_workspace(
        dir.path(),
        "exec find.start {\"name\":\"target.txt\"}\nquery find\n",
    );
    assert!(
        output.status.success(),
        "expected success, stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("nest/target.txt") || stdout.contains("nest\\target.txt"),
        "query find must print hit path, got:\n{stdout}"
    );
}

#[test]
fn workspace_find_jump_navigates_pane_to_hit_parent() {
    let dir = fixture_tree();
    let output = run_workspace(
        dir.path(),
        "exec find.start {\"name\":\"target.txt\"}\n\
         exec find.jump {\"index\":0}\n\
         query path left\n\
         query cursor left\n",
    );
    assert!(
        output.status.success(),
        "expected success, stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout
            .lines()
            .any(|l| l.starts_with("path:") && l.contains("nest")),
        "jump must set pane path to nest, got:\n{stdout}"
    );
    assert!(
        stdout.contains("cursor: target.txt"),
        "jump must place cursor on target.txt, got:\n{stdout}"
    );
}

#[test]
fn find_failed_root_list_exits_nonzero_with_error() {
    // Readable workspace parent + unreadable find root: FindSession ends
    // Failed (list error), not Complete-with-zero-hits. Must exit non-zero
    // with a clear stderr — not silent empty success.
    let dir = tempfile::tempdir().expect("tempdir");
    let locked = dir.path().join("locked");
    fs::create_dir(&locked).expect("mkdir locked");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        struct Restore<'a>(&'a std::path::Path);
        impl Drop for Restore<'_> {
            fn drop(&mut self) {
                let _ = fs::set_permissions(self.0, fs::Permissions::from_mode(0o755));
            }
        }
        let _restore = Restore(&locked);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).expect("chmod");

        let parent = fs::canonicalize(dir.path()).expect("canonicalize parent");
        let root = parent.join("locked");
        let script = format!(
            "exec find.start {{\"name\":\"x\",\"root\":\"{}\"}}\nquery find\n",
            root.display()
        );
        let output = run_workspace(dir.path(), &script);
        assert!(
            !output.status.success(),
            "failed find must exit non-zero; stdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("find failed")
                || stderr.contains("Failed")
                || stderr.contains("PermissionDenied")
                || stderr.contains("Permission denied")
                || stderr.contains("listing"),
            "stderr must surface find failure / listing_error, got:\n{stderr}"
        );
    }

    #[cfg(not(unix))]
    {
        let _ = (dir, locked);
        // Permission bits are Unix-specific; coverage lives on Linux CI.
    }
}
