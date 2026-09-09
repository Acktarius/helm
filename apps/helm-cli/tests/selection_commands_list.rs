//! Command-inventory consumer for the pane-selection-contract commands.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::process::{Command, Output};

fn helm_cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_helm-cli"))
}

fn run(args: &[&str]) -> Output {
    helm_cli()
        .args(args)
        .output()
        .expect("helm-cli binary must spawn and run to completion")
}

fn parse_lines(stdout: &str) -> Vec<(String, Vec<String>)> {
    stdout
        .lines()
        .map(|line| {
            let mut parts = line.splitn(2, ' ');
            let id = parts.next().expect("line must have an id").to_owned();
            let rest = parts.next().unwrap_or("");
            (id, rest.split(' ').map(str::to_owned).collect())
        })
        .collect()
}

#[test]
fn keyboard_range_and_context_prepare_are_in_the_live_registry() {
    let output = run(&["commands", "list"]);
    assert!(
        output.status.success(),
        "stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let lines = parse_lines(&stdout);

    let (_, down) = lines
        .iter()
        .find(|(id, _)| id == "select.range_down")
        .expect("select.range_down must be listed");
    let down_set: BTreeSet<&str> = down.iter().map(String::as_str).collect();
    assert!(
        down_set.contains("Shift+Down"),
        "select.range_down must report Shift+Down, got {down:?}"
    );
    assert!(
        down_set.contains("Ctrl+Shift+Down"),
        "select.range_down must report Ctrl+Shift+Down, got {down:?}"
    );

    let (_, prepare) = lines
        .iter()
        .find(|(id, _)| id == "select.context_prepare")
        .expect("select.context_prepare must be listed");
    assert_eq!(
        prepare.as_slice(),
        ["(unbound)"],
        "context prepare is pointer/menu-driven, not a default chord"
    );
}
