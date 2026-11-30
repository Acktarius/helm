//! Product checks for Markdown and delimited table preview modes.
#![allow(clippy::expect_used)]

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Command;

use serde_json::{json, Value};

fn view(path: &Path, args: &[&str]) -> String {
    let result = Command::new(env!("CARGO_BIN_EXE_helm-cli"))
        .arg("view")
        .arg(path)
        .args(args)
        .output()
        .expect("run CLI viewer");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout).expect("viewer output is UTF-8")
}

#[test]
fn viewer_preview_markdown_returns_safe_typed_content() {
    let dir = tempfile::tempdir().expect("fixture directory");
    let path = dir.path().join("release.md");
    fs::write(
        &path,
        "# Release\n\n<script>alert(1)</script>\n\n\
         [Opened manually](https://example.invalid/help) [Blocked](javascript:alert%281%29)\n\n\
         ![Diagram text](https://example.invalid/image.png)\n\n\
         ```rust\nlet release = 42;\n```\n\n\
         - Review\n- Publish\n\n| Phase | Units |\n| :--- | ---: |\n| Verify | 42 |\n",
    )
    .expect("Markdown fixture");
    let output = view(&path, &["--mode", "markdown"]);
    let preview: Value = serde_json::from_str(&output).expect("structured Markdown preview");
    assert_eq!(preview["blocks"][0]["kind"], "heading");
    assert_eq!(preview["blocks"][0]["level"], 1);
    assert_eq!(preview["blocks"][0]["children"][0]["text"], "Release");
    assert!(output.contains("https://example.invalid/help"));
    assert!(output.contains("Diagram text"));
    assert!(output.contains("let release = 42;"));
    let blocks = preview["blocks"].as_array().expect("Markdown blocks");
    assert!(blocks.iter().any(|block| block["kind"] == "list"));
    let table = blocks
        .iter()
        .find(|block| block["kind"] == "table")
        .expect("typed Markdown table");
    assert_eq!(table["alignments"], json!(["left", "right"]));
    assert_eq!(
        table["children"][1]["children"][1]["children"][0]["text"],
        "42"
    );
    for excluded in ["<script", "alert(1)", "javascript:", "/image.png"] {
        assert!(!output.contains(excluded), "{excluded} in {output}");
    }
}

#[test]
fn viewer_preview_oversized_markdown_falls_back_to_the_raw_window() {
    let dir = tempfile::tempdir().expect("fixture directory");
    let path = dir.path().join("large.md");
    let mut file = fs::File::create(&path).expect("create Markdown fixture");
    file.write_all(b"# Raw fallback\n").expect("write heading");
    file.set_len(4 * 1024 * 1024 + 1)
        .expect("exceed preview limit");
    drop(file);
    let output = view(&path, &["--mode", "markdown", "--len", "1"]);
    assert!(
        output.contains("preview_fallback: markdown-too-large"),
        "{output}"
    );
    assert!(output.contains("# Raw fallback"), "{output}");
}

#[test]
fn viewer_preview_table_sniffs_and_returns_the_requested_cells() {
    let dir = tempfile::tempdir().expect("fixture directory");
    let path = dir.path().join("inventory.csv");
    fs::write(
        &path,
        "id;note;units\r\n1;ordinary;2\r\n2;\"First; level\nSecond \"\"level\"\"\";5\r\n3;unused;9\n",
    )
    .expect("table fixture");
    let output = view(
        &path,
        &[
            "--mode",
            "table",
            "--offset",
            "1",
            "--len",
            "1",
            "--column-offset",
            "1",
            "--columns",
            "2",
        ],
    );
    let window: Value = serde_json::from_str(&output).expect("structured CSV window");
    assert_eq!(window["delimiter"], ";");
    assert_eq!(window["header"], json!(["note", "units"]));
    assert_eq!(
        window["rows"],
        json!([["First; level\nSecond \"level\"", "5"]])
    );
    assert_eq!(window["row_offset"], 1);
    assert_eq!(window["column_offset"], 1);
}
