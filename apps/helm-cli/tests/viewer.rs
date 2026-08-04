//! Integration tests for `helm-cli view` (Phase 6 internal-viewer product loop).
//!
//! Drives the built binary against real temp files — text / hex / image meta
//! domain output (not exit 0 alone), plus workspace `exec view.*` / `query view`.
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

/// Minimal valid 2×3 PNG (IHDR + IEND) — mirrors helm-core viewer fixture.
fn minimal_png_2x3() -> Vec<u8> {
    fn chunk(tag: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(tag);
        out.extend_from_slice(data);
        let mut crc_input = Vec::with_capacity(4 + data.len());
        crc_input.extend_from_slice(tag);
        crc_input.extend_from_slice(data);
        out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
        out
    }

    let mut png = Vec::new();
    png.extend_from_slice(&[0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n']);
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&2u32.to_be_bytes());
    ihdr.extend_from_slice(&3u32.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    png.extend(chunk(b"IHDR", &ihdr));
    png.extend(chunk(b"IEND", &[]));
    png
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = if crc & 1 != 0 { 0xEDB8_8320 } else { 0 };
            crc = (crc >> 1) ^ mask;
        }
    }
    !crc
}

fn fixture_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::write(dir.path().join("notes.txt"), b"alpha\nbeta\ngamma\n").expect("notes");
    fs::write(dir.path().join("bin.dat"), b"ABC").expect("bin");
    fs::write(dir.path().join("tiny.png"), minimal_png_2x3()).expect("png");
    dir
}

#[test]
fn view_text_prints_line_content() {
    let dir = fixture_dir();
    let path = dir.path().join("notes.txt");
    let output = run(&[
        "view".as_ref(),
        path.as_os_str(),
        "--mode".as_ref(),
        "text".as_ref(),
        "--offset".as_ref(),
        "0".as_ref(),
        "--len".as_ref(),
        "10".as_ref(),
    ]);
    assert!(
        output.status.success(),
        "expected success, stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("alpha") && stdout.contains("beta") && stdout.contains("gamma"),
        "text view must include domain line content, got:\n{stdout}"
    );
}

#[test]
fn viewer_alias_also_works() {
    let dir = fixture_dir();
    let path = dir.path().join("notes.txt");
    let output = run(&[
        "viewer".as_ref(),
        path.as_os_str(),
        "--mode".as_ref(),
        "text".as_ref(),
        "--len".as_ref(),
        "2".as_ref(),
    ]);
    assert!(
        output.status.success(),
        "viewer alias must succeed, stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("alpha"),
        "viewer alias must print text content, got:\n{stdout}"
    );
}

#[test]
fn view_hex_prints_offset_and_hex_bytes() {
    let dir = fixture_dir();
    let path = dir.path().join("bin.dat");
    let output = run(&[
        "view".as_ref(),
        path.as_os_str(),
        "--mode".as_ref(),
        "hex".as_ref(),
        "--len".as_ref(),
        "1".as_ref(),
    ]);
    assert!(
        output.status.success(),
        "expected success, stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    // 'A' 'B' 'C' → 41 42 43
    assert!(
        stdout.contains("41") && stdout.contains("42") && stdout.contains("43"),
        "hex view must show byte values, got:\n{stdout}"
    );
    assert!(
        stdout.contains('A') || stdout.contains("00000000") || stdout.contains("0x"),
        "hex view should expose offset and/or ASCII gutter, got:\n{stdout}"
    );
}

#[test]
fn view_image_prints_format_and_dimensions() {
    let dir = fixture_dir();
    let path = dir.path().join("tiny.png");
    let output = run(&[
        "view".as_ref(),
        path.as_os_str(),
        "--mode".as_ref(),
        "image".as_ref(),
    ]);
    assert!(
        output.status.success(),
        "expected success, stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout).to_ascii_lowercase();
    assert!(
        stdout.contains("png"),
        "image view must report format, got:\n{stdout}"
    );
    assert!(
        stdout.contains('2') && stdout.contains('3'),
        "image view must report 2×3 dimensions, got:\n{stdout}"
    );
}

#[test]
fn workspace_view_open_and_query_view_surfaces_text() {
    let dir = fixture_dir();
    let file = fs::canonicalize(dir.path().join("notes.txt")).expect("canonicalize");
    let path_json = file.display().to_string().replace('\\', "/");
    let script =
        format!("exec view.open {{\"path\":\"{path_json}\",\"mode\":\"text\"}}\nquery view\n");
    let output = run_workspace(dir.path(), &script);
    assert!(
        output.status.success(),
        "expected success, stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("alpha") && stdout.contains("beta"),
        "query view must print text window content, got:\n{stdout}"
    );
}

#[test]
fn workspace_view_set_mode_hex_then_query() {
    let dir = fixture_dir();
    let file = fs::canonicalize(dir.path().join("bin.dat")).expect("canonicalize");
    let path_json = file.display().to_string().replace('\\', "/");
    let script = format!(
        "exec view.open {{\"path\":\"{path_json}\"}}\n\
         exec view.set_mode {{\"mode\":\"hex\"}}\n\
         query view\n"
    );
    let output = run_workspace(dir.path(), &script);
    assert!(
        output.status.success(),
        "expected success, stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("41") && stdout.contains("42") && stdout.contains("43"),
        "query view after set_mode hex must show hex bytes, got:\n{stdout}"
    );
}

#[test]
fn workspace_quick_toggle_and_query_quick_view_surfaces_text() {
    let dir = tempfile::tempdir().expect("tempdir");
    let unique = "qv-preview-unique-line\nsecond\n";
    fs::write(dir.path().join("solo.txt"), unique.as_bytes()).expect("solo.txt");
    // Single file → cursor index 0 is solo.txt (no sibling to confuse selection).
    let script = "exec cursor.to {\"index\":0}\n\
                  exec view.quick_toggle\n\
                  query quick-view\n";
    let output = run_workspace(dir.path(), script);
    assert!(
        output.status.success(),
        "expected success, stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("qv-preview-unique-line"),
        "query quick-view must print quick-view session content, got:\n{stdout}"
    );
}

/// Product-loop: live cursor sync while QV is on, then restore listings after
/// toggle off. Fixture contents differ so a stuck-on-A or always-B failure
/// cannot pass; listing names come from the fixture, not a brief claim.
#[test]
fn workspace_quick_view_live_sync_then_restore_listings() {
    let dir = tempfile::tempdir().expect("tempdir");
    let marker_a = "qv-live-sync-file-A-body";
    let marker_b = "qv-live-sync-file-B-body";
    fs::write(dir.path().join("a.txt"), format!("{marker_a}\n").as_bytes()).expect("a.txt");
    fs::write(dir.path().join("b.txt"), format!("{marker_b}\n").as_bytes()).expect("b.txt");
    // Name-ascending view order → index 0 = a.txt, cursor.down → b.txt.

    let script = "exec cursor.to {\"index\":0}\n\
                  exec view.quick_toggle\n\
                  query quick-view\n\
                  exec cursor.down\n\
                  query quick-view\n\
                  exec view.quick_toggle\n\
                  query window left\n\
                  query window right\n";
    let output = run_workspace(dir.path(), script);
    assert!(
        output.status.success(),
        "expected success, stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);

    let pos_a = stdout
        .find(marker_a)
        .expect("first query quick-view must show file A content");
    let pos_b = stdout
        .find(marker_b)
        .expect("query quick-view after cursor.down must show file B content");
    assert!(
        pos_a < pos_b,
        "A preview must appear before B (toggle on → down → sync), got:\n{stdout}"
    );
    assert_eq!(
        stdout.matches(marker_a).count(),
        1,
        "file A must appear exactly once (first QV query only), got:\n{stdout}"
    );
    assert_eq!(
        stdout.matches(marker_b).count(),
        1,
        "file B must appear exactly once (second QV query only), got:\n{stdout}"
    );

    // After toggle off, both pane listings remain queryable (overlay restore).
    let after_toggle_off = &stdout[pos_b + marker_b.len()..];
    for name in ["a.txt", "b.txt"] {
        let left_and_right = after_toggle_off.matches(name).count();
        assert_eq!(
            left_and_right, 2,
            "after QV off, both panes must still list `{name}` \
             (left + right window queries), remainder:\n{after_toggle_off}"
        );
    }
}
