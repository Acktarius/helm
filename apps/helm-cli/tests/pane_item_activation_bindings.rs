//! `helm-cli commands list` reports the rebound Enter / Ctrl+PgDn split.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;
use std::process::Command;

fn list() -> Vec<(String, Vec<String>)> {
    let output = Command::new(env!("CARGO_BIN_EXE_helm-cli"))
        .args(["commands", "list"])
        .output()
        .expect("helm-cli must spawn");
    assert!(
        output.status.success(),
        "stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| {
            let mut parts = line.splitn(2, ' ');
            let id = parts.next().expect("id").to_owned();
            let rest = parts.next().unwrap_or("");
            (id, rest.split(' ').map(str::to_owned).collect())
        })
        .collect()
}

fn bindings<'a>(lines: &'a [(String, Vec<String>)], id: &str) -> BTreeSet<&'a str> {
    lines
        .iter()
        .find(|(candidate, _)| candidate == id)
        .unwrap_or_else(|| panic!("{id} must be listed"))
        .1
        .iter()
        .map(String::as_str)
        .collect()
}

#[test]
fn commands_list_binds_enter_to_file_activate_and_ctrl_pgdn_to_nav_enter() {
    let lines = list();
    let activate = bindings(&lines, "file.activate");
    let nav_enter = bindings(&lines, "nav.enter");
    assert!(
        activate.contains("Enter"),
        "file.activate must list Enter, got {activate:?}"
    );
    assert!(
        !nav_enter.contains("Enter"),
        "nav.enter must not list Enter, got {nav_enter:?}"
    );
    assert_eq!(nav_enter, BTreeSet::from(["Ctrl+PgDn"]));
}
