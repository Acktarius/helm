//! CLI ls against the committed FakeVfs fixture (tasks 7.1–7.2).

use std::path::PathBuf;

fn phase0_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/phase0-sample.toml")
}

#[test]
fn ls_fake_fixture_prints_docs_and_readme() {
    let out = helm_cli::run_ls_fake(&phase0_fixture(), 0, 50).expect("ls must succeed");
    assert!(
        out.contains("docs"),
        "stdout must include directory entry `docs`, got:\n{out}"
    );
    assert!(
        out.contains("readme.txt"),
        "stdout must include file entry `readme.txt`, got:\n{out}"
    );
}

#[test]
fn ls_fake_fixture_output_snapshot() {
    let out = helm_cli::run_ls_fake(&phase0_fixture(), 0, 50).expect("ls must succeed");
    insta::assert_snapshot!(out);
}

#[test]
fn cargo_toml_gates_helm_testkit_behind_dev_fixtures() {
    let manifest =
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).replace("\r\n", "\n");
    assert!(
        manifest.contains("default = [\"dev-fixtures\"]"),
        "dev-fixtures must be a default feature in Phase 0"
    );
    assert!(
        manifest.contains("dev-fixtures = [\"dep:helm-testkit\"]"),
        "dev-fixtures must enable the optional helm-testkit dep"
    );
    let helm_testkit_line = manifest
        .lines()
        .find(|l| l.trim_start().starts_with("helm-testkit"))
        .expect("helm-testkit dependency line");
    assert!(
        helm_testkit_line.contains("optional = true"),
        "helm-testkit must be optional, got: {helm_testkit_line}"
    );
}
