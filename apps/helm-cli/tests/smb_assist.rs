#![allow(clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use helm_platform::opener::FakeOpener;
use helm_platform::smb_mount::plan_smb_mount;

fn helm_cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_helm-cli"))
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn write_platform_recorder(dir: &Path, argv_log: &Path) {
    use std::os::unix::fs::PermissionsExt;

    #[cfg(target_os = "linux")]
    let recorder = dir.join("xdg-open");
    #[cfg(target_os = "macos")]
    let recorder = dir.join("open");

    fs::write(
        &recorder,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" >>'{}'\n",
            argv_log.display()
        ),
    )
    .expect("write platform URL recorder");
    let mut permissions = fs::metadata(&recorder)
        .expect("platform URL recorder metadata")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(recorder, permissions).expect("chmod platform URL recorder");
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn wait_for_argv(log: &Path, timeout: Duration) -> String {
    let started = Instant::now();
    loop {
        if let Ok(contents) = fs::read_to_string(log) {
            if !contents.trim().is_empty() {
                return contents;
            }
        }
        if started.elapsed() > timeout {
            panic!("timed out waiting for URL opener argv at {}", log.display());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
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

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn binary_open_passes_the_canonical_url_as_the_only_handler_argument() {
    let dir = tempfile::tempdir().expect("tempdir");
    let argv_log = dir.path().join("url-opener-argv.txt");
    write_platform_recorder(dir.path(), &argv_log);
    let expected = plan_smb_mount("nas.local", "Team Files").expect("shared plan");

    let output = helm_cli()
        .args(["smb-assist", "nas.local", "Team Files", "--open"])
        .env("PATH", dir.path())
        .output()
        .expect("helm-cli runs");

    assert!(
        output.status.success(),
        "stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let argv = wait_for_argv(&argv_log, Duration::from_secs(2));
    assert_eq!(argv.lines().collect::<Vec<_>>(), vec![expected.url]);
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    assert!(stdout.contains("handler: opened system file manager\n"));
    assert!(!stdout.to_ascii_lowercase().contains("mounted"));
}

#[test]
fn binary_validation_error_escapes_control_characters_on_one_stderr_line() {
    for (host, share) in [
        ("nas.local\nforged\u{1b}[31m", "Public"),
        ("nas.local", "Public\nforged\u{1b}[31m"),
    ] {
        let output = helm_cli()
            .args(["smb-assist", host, share])
            .output()
            .expect("helm-cli runs");

        assert!(!output.status.success());
        assert!(
            !output.stderr.contains(&0x1b),
            "stderr must not contain raw ESC"
        );
        let stderr = String::from_utf8(output.stderr).expect("utf8 stderr");
        assert_eq!(
            stderr.lines().count(),
            1,
            "stderr must be one record: {stderr:?}"
        );
        assert!(
            stderr.contains("\\n"),
            "newline must be escaped: {stderr:?}"
        );
        assert!(
            stderr.contains("\\u{1b}"),
            "escape byte must be rendered visibly: {stderr:?}"
        );
    }
}
