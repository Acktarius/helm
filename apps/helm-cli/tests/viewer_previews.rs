//! Product checks for Markdown and delimited table preview modes.
#![allow(clippy::expect_used)]

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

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

const PDF_PAGES: &[u8] = include_bytes!("../../../crates/helm-core/tests/fixtures/pdf/pages.pdf");
const PDF_ENCRYPTED: &[u8] =
    include_bytes!("../../../crates/helm-core/tests/fixtures/pdf/encrypted.pdf");

#[test]
fn viewer_pdf_renders_two_distinct_pages() {
    let dir = tempfile::tempdir().expect("fixture directory");
    let path = dir.path().join("pages.pdf");
    fs::write(&path, PDF_PAGES).expect("PDF fixture");
    let first: Value = serde_json::from_str(&view(&path, &["--mode", "pdf"])).expect("first page");
    let second: Value =
        serde_json::from_str(&view(&path, &["--mode", "pdf", "--page", "2"])).expect("second page");
    assert_eq!(first["page"], 1);
    assert_eq!(second["page"], 2);
    for page in [&first, &second] {
        assert_eq!(page["page_count"], 2);
        assert_eq!(page["width"], 200);
        assert_eq!(page["height"], 160);
        assert!(page["png_base64"]
            .as_str()
            .expect("PNG payload")
            .starts_with("iVBORw0KGgo"));
    }
    assert_ne!(first["png_base64"], second["png_base64"]);
}

#[test]
fn viewer_pdf_reports_corruption_and_preserves_raw_modes() {
    let dir = tempfile::tempdir().expect("fixture directory");
    let path = dir.path().join("truncated.pdf");
    fs::write(&path, b"%PDF-1.7\nbroken").expect("corrupt PDF fixture");
    assert!(view(&path, &["--mode", "pdf"]).contains("pdf_preview_fallback: corrupt"));
    assert!(view(&path, &["--mode", "text"]).contains("%PDF-1.7"));
    assert!(view(&path, &["--mode", "hex"]).contains("25 50 44 46"));
}

#[test]
fn viewer_pdf_refuses_encryption_invalid_pages_and_unsupported_input() {
    let dir = tempfile::tempdir().expect("fixture directory");
    let encrypted = dir.path().join("encrypted.pdf");
    fs::write(&encrypted, PDF_ENCRYPTED).expect("encrypted PDF fixture");
    assert!(view(&encrypted, &["--mode", "pdf"]).contains("pdf_preview_fallback: encrypted"));
    let unsupported = dir.path().join("unsupported.pdf");
    fs::write(&unsupported, b"not a PDF").expect("unsupported fixture");
    assert!(view(&unsupported, &["--mode", "pdf"]).contains("pdf_preview_fallback: unsupported"));
    let pages = dir.path().join("pages.pdf");
    fs::write(&pages, PDF_PAGES).expect("PDF fixture");
    assert!(view(&pages, &["--mode", "pdf", "--page", "3"])
        .contains("pdf_preview_fallback: page-out-of-range"));
}

#[test]
fn viewer_pdf_renders_an_archive_member_through_the_workspace() {
    let dir = tempfile::tempdir().expect("fixture directory");
    let session = tempfile::tempdir().expect("session directory");
    fs::write(
        dir.path().join("pages.zip"),
        include_bytes!("../../../crates/helm-core/tests/fixtures/pdf/pages.zip"),
    )
    .expect("ZIP containing the PDF fixture");
    let mut child = Command::new(env!("CARGO_BIN_EXE_helm-cli"))
        .arg("workspace")
        .arg("--root")
        .arg(dir.path())
        .arg("--session-store")
        .arg(session.path().join("session.toml"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("workspace CLI");
    let script = concat!(
        "exec cursor.to {\"index\":1}\n",
        "exec nav.enter\nwait\n",
        "exec cursor.to {\"index\":1}\n",
        "exec view.open {\"mode\":\"hex\"}\n",
        "exec view.pdf_page {\"action\":\"goto\",\"page\":2}\nwait\n",
        "query-api {\"ViewerDocumentPreview\":{\"kind\":\"pdf\"}}\n",
    );
    child
        .stdin
        .as_mut()
        .expect("stdin")
        .write_all(script.as_bytes())
        .expect("workspace script");
    let output = child.wait_with_output().expect("workspace result");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).expect("UTF-8 output");
    let response: Value = serde_json::from_str(
        text.lines()
            .find_map(|line| line.strip_prefix("result: "))
            .expect("preview result"),
    )
    .expect("JSON preview");
    let preview = &response["ViewerDocumentPreview"]["preview"];
    assert_eq!(preview["state"], "ready", "{text}");
    assert_eq!(preview["snapshot"]["page"], 2);
    assert_eq!(preview["snapshot"]["page_count"], 2);
    assert!(preview["snapshot"]["png_base64"]
        .as_str()
        .expect("PNG")
        .starts_with("iVBORw0KGgo"));
}
