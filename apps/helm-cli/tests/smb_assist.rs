#![allow(clippy::expect_used)]

use std::process::Command;

use helm_platform::opener::FakeOpener;
use helm_platform::smb_mount::plan_smb_mount;

fn helm_cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_helm-cli"))
}

#[test]
fn preview_uses_the_shared_plan_and_never_opens_a_handler() {
    let opener = FakeOpener::new();
    let expected = plan_smb_mount("nas.local", "Team Files").expect("shared plan");

    let rendered = helm_cli::run_smb_assist("nas.local", "Team Files", false, &opener)
        .expect("preview succeeds");

    assert_eq!(
        rendered,
        format!(
            "os: {}\nurl: {}\ncommand: {}\n",
            expected.os, expected.url, expected.command
        )
    );
    assert!(opener.opened_urls().is_empty(), "preview must be inert");
}

#[test]
fn explicit_open_uses_the_planned_url_and_reports_only_handler_launch() {
    let opener = FakeOpener::new();
    let expected = plan_smb_mount("nas.local", "Public").expect("shared plan");

    let rendered =
        helm_cli::run_smb_assist("nas.local", "Public", true, &opener).expect("open succeeds");

    assert_eq!(opener.opened_urls(), vec![expected.url]);
    assert!(rendered.contains("handler: opened system file manager\n"));
    assert!(!rendered.to_ascii_lowercase().contains("mounted"));
}

#[test]
fn binary_preview_prints_the_stable_plan_without_opening_anything() {
    let expected = plan_smb_mount("nas.local", "Team Files").expect("shared plan");
    let output = helm_cli()
        .args(["smb-assist", "nas.local", "Team Files"])
        .output()
        .expect("helm-cli runs");

    assert!(
        output.status.success(),
        "stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).expect("utf8 stdout"),
        format!(
            "os: {}\nurl: {}\ncommand: {}\n",
            expected.os, expected.url, expected.command
        )
    );
}
