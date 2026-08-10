//! Integration tests for `helm-cli edit` (Phase 6 external-editor product loop).
//!
//! Drives the built binary against a real local file with `EDITOR` pointing at
//! a stub script that records argv. Missing-editor and directory-refuse cases
//! assert non-zero exit + actionable stderr. FakeEditor inject coverage lives
//! in `helm_cli` unit tests (`file_edit_with_fake_editor_records_os_path`);
//! this file covers the OsEditorLauncher path via stub EDITOR (same as e2e).
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

fn helm_cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_helm-cli"))
}

#[cfg(unix)]
fn write_stub_editor(dir: &Path, argv_log: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let stub = dir.join("fake-editor.sh");
    let log = argv_log.display();
    fs::write(
        &stub,
        format!("#!/bin/sh\nprintf '%s\\n' \"$@\" >>'{log}'\n"),
    )
    .expect("write stub editor");
    let mut perms = fs::metadata(&stub).expect("stub meta").permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&stub, perms).expect("chmod stub");
    stub
}

#[cfg(windows)]
fn write_stub_editor(dir: &Path, argv_log: &Path) -> PathBuf {
    let stub = dir.join("fake-editor.bat");
    let log = argv_log.display();
    fs::write(&stub, format!("@echo off\r\n>>\"{log}\" echo %1\r\n")).expect("write stub editor");
    stub
}

fn wait_for_argv(log: &Path, timeout: Duration) -> String {
    let start = Instant::now();
    loop {
        if let Ok(contents) = fs::read_to_string(log) {
            if !contents.trim().is_empty() {
                return contents;
            }
        }
        if start.elapsed() > timeout {
            panic!(
                "timed out waiting for stub editor argv at {}",
                log.display()
            );
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn run_edit(path: &Path, editor: Option<&Path>) -> Output {
    let mut cmd = helm_cli();
    cmd.arg("edit").arg(path);
    cmd.env_remove("VISUAL");
    match editor {
        Some(e) => {
            cmd.env("EDITOR", e);
        }
        None => {
            cmd.env_remove("EDITOR");
        }
    }
    cmd.output()
        .expect("helm-cli edit must spawn and run to completion")
}

fn run_workspace(root: &Path, script: &str, editor: &Path) -> Output {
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
        .env_remove("VISUAL")
        .env("EDITOR", editor)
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

#[test]
fn edit_launches_stub_editor_with_file_os_path() {
    let dir = tempfile::tempdir().expect("tempdir");
    let notes = dir.path().join("notes.txt");
    fs::write(&notes, b"alpha\n").expect("notes");
    let argv_log = dir.path().join("editor-argv.txt");
    let stub = write_stub_editor(dir.path(), &argv_log);

    let out = run_edit(&notes, Some(&stub));
    assert!(
        out.status.success(),
        "edit must exit 0, stderr:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let argv = wait_for_argv(&argv_log, Duration::from_secs(2));
    let expected = notes.canonicalize().expect("canonicalize notes");
    assert!(
        argv.contains(expected.to_str().expect("utf-8 path")),
        "stub argv must contain OS path {expected:?}, got:\n{argv}"
    );
}

#[test]
fn edit_refuses_missing_editor() {
    let dir = tempfile::tempdir().expect("tempdir");
    let notes = dir.path().join("notes.txt");
    fs::write(&notes, b"alpha\n").expect("notes");

    let out = run_edit(&notes, None);
    assert!(
        !out.status.success(),
        "missing EDITOR/VISUAL must exit non-zero"
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("EditorNotConfigured")
            || stderr.contains("VISUAL")
            || stderr.contains("EDITOR"),
        "stderr must be actionable, got:\n{stderr}"
    );
}

#[test]
fn edit_refuses_directory() {
    let dir = tempfile::tempdir().expect("tempdir");
    let sub = dir.path().join("subdir");
    fs::create_dir(&sub).expect("subdir");
    fs::write(sub.join("x.txt"), b"x").expect("seed");
    let argv_log = dir.path().join("editor-argv.txt");
    let stub = write_stub_editor(dir.path(), &argv_log);

    let out = run_edit(&sub, Some(&stub));
    assert!(!out.status.success(), "directory edit must exit non-zero");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.to_lowercase().contains("dir") || stderr.contains("IsADirectory"),
        "directory refuse must be actionable, got:\n{stderr}"
    );
    assert!(
        !argv_log.exists() || fs::read_to_string(&argv_log).unwrap_or_default().is_empty(),
        "directory refuse must not spawn the stub editor"
    );
}

#[test]
fn workspace_exec_file_edit_launches_stub() {
    let dir = tempfile::tempdir().expect("tempdir");
    let notes = dir.path().join("notes.txt");
    fs::write(&notes, b"alpha\n").expect("notes");
    let argv_log = dir.path().join("editor-argv.txt");
    let stub = write_stub_editor(dir.path(), &argv_log);

    let canonical = notes.canonicalize().expect("canonicalize");
    let path_json = canonical.display().to_string().replace('\\', "\\\\");
    let script = format!("exec file.edit {{\"path\":\"{path_json}\"}}\n");
    let out = run_workspace(dir.path(), &script, &stub);
    assert!(
        out.status.success(),
        "workspace exec file.edit must succeed, stderr:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let argv = wait_for_argv(&argv_log, Duration::from_secs(2));
    assert!(
        argv.contains(canonical.to_str().expect("utf-8 path")),
        "workspace file.edit stub argv must contain OS path, got:\n{argv}"
    );
}
