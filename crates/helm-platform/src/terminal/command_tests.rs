use super::*;
use crate::shell::{ResolvedShell, ShellGrammar};

fn request(program: &str, grammar: ShellGrammar, line: &str) -> TerminalCommand {
    TerminalCommand {
        shell: ResolvedShell {
            program: program.into(),
            grammar,
        },
        line: line.into(),
    }
}

#[test]
fn fake_records_shell_command_and_cwd_and_does_not_record_refusals() {
    let fake = FakeTerminal::new();
    let terminal = Path::new("test-terminal");
    let cwd = Path::new("pane folder");
    let command = request("/usr/bin/sh", ShellGrammar::Posix, "vi 'my file'");
    assert_eq!(
        fake.launch_with_command(terminal, cwd, &command).unwrap(),
        TerminalLaunchOutcome::CommandPassed
    );
    fake.refuse_path(cwd);
    assert!(matches!(
        fake.launch_with_command(terminal, cwd, &command),
        Err(TerminalError::Refused { .. })
    ));
    assert_eq!(fake.launched(), [(terminal.into(), cwd.into())]);
    assert_eq!(
        fake.launched_commands(),
        [(terminal.into(), cwd.into(), command)]
    );
}

#[test]
fn posix_wrapper_receives_the_line_as_one_argument_then_opens_the_shell() {
    let submitted = request(
        "/opt/bin/zsh",
        ShellGrammar::Posix,
        r#"printf "%s" "a & b"; exit 4"#,
    );
    let command = command::posix_shell(&submitted).unwrap();
    assert_eq!(command.get_program(), "/bin/sh");
    assert_eq!(
        command.get_args().collect::<Vec<_>>(),
        [
            "-c",
            r#""$1" -c "$2"; exec "$1""#,
            "helm",
            "/opt/bin/zsh",
            &submitted.line
        ]
    );
}

#[cfg(windows)]
#[test]
fn windows_terminal_preserves_powershell_text_and_requests_no_exit() {
    let cwd = Path::new(r"C:\pane;folder");
    let submitted = request(
        r"C:\Program Files\PowerShell\pwsh.exe",
        ShellGrammar::PowerShell,
        r#"[Console]::OutputEncoding=[Text.Encoding]::UTF8; [Console]::WriteLine("a ; ' č")"#,
    );
    let terminal = command::invocation(Path::new("WT.EXE"), cwd, &submitted).unwrap();
    assert_eq!(terminal.get_program(), "WT.EXE");
    let args: Vec<_> = terminal
        .get_args()
        .map(|arg| arg.to_str().unwrap())
        .collect();
    assert_eq!(
        &args[..8],
        [
            "new-tab",
            "-d",
            r"C:\pane\;folder",
            "--",
            r"C:\Program Files\PowerShell\pwsh.exe",
            "-NoExit",
            "-NoProfile",
            "-EncodedCommand"
        ]
    );
    let result = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-EncodedCommand", args[8]])
        .output()
        .unwrap();
    assert!(result.status.success());
    assert_eq!(String::from_utf8(result.stdout).unwrap().trim(), "a ; ' č");
}

#[cfg(windows)]
#[test]
fn direct_cmd_handoff_preserves_inserted_directory_ending_in_backslash() {
    use std::io::Write;
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

    let root = tempfile::tempdir().unwrap();
    let target = root.path().join("a b");
    std::fs::create_dir(&target).unwrap();
    std::fs::write(target.join("dock.marker"), []).unwrap();
    // quote_literal places the trailing backslash outside the quoted argument.
    let submitted = request("cmd.exe", ShellGrammar::Cmd, r#"cd /d "a b"\"#);
    let mut command = command::invocation(Path::new("cmd.exe"), root.path(), &submitted).unwrap();
    let mut child = command
        .creation_flags(CREATE_NO_WINDOW)
        .current_dir(root.path())
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"@if exist dock.marker (exit /b 0) else (exit /b 4)\r\n")
        .unwrap();
    assert!(child.wait().unwrap().success());
}

#[cfg(windows)]
#[test]
fn windows_terminal_cmd_uses_keep_open_and_escapes_only_terminal_delimiters() {
    let cwd = Path::new(r"C:\pane");
    let submitted = request("cmd.exe", ShellGrammar::Cmd, r#"echo "a;b ^! %CD%""#);
    let terminal = command::invocation(Path::new("wt.exe"), cwd, &submitted).unwrap();
    assert_eq!(
        terminal.get_args().collect::<Vec<_>>(),
        [
            "new-tab",
            "-d",
            r"C:\pane",
            "--",
            "cmd.exe",
            "/D",
            "/V:OFF",
            "/S",
            "/K",
            r#" echo "a\;b ^! %CD%""#
        ]
    );
    let direct = command::invocation(Path::new("cmd.exe"), cwd, &submitted).unwrap();
    assert_eq!(direct.get_program(), "cmd.exe");
    assert_eq!(
        direct.get_args().collect::<Vec<_>>(),
        [r#"/D /V:OFF /S /K "echo "a;b ^! %CD%"""#]
    );
}

#[cfg(target_os = "linux")]
#[test]
fn linux_default_passes_shell_and_argv_with_exec_flag() {
    let terminal = command::invocation(
        Path::new("x-terminal-emulator"),
        Path::new("/pane"),
        &request("sh", ShellGrammar::Posix, "vim notes"),
    )
    .unwrap();
    assert_eq!(
        terminal.get_args().collect::<Vec<_>>(),
        [
            "-e",
            "/bin/sh",
            "-c",
            r#""$1" -c "$2"; exec "$1""#,
            "helm",
            "sh",
            "vim notes"
        ]
    );
}

#[cfg(any(windows, unix))]
#[test]
fn unknown_terminal_starts_in_cwd_and_reports_partial_outcome() {
    let root = tempfile::tempdir().unwrap();
    let cwd = root.path().join("pane");
    std::fs::create_dir(&cwd).unwrap();
    #[cfg(windows)]
    let program = root.path().join("custom-terminal.cmd");
    #[cfg(unix)]
    let program = root.path().join("custom-terminal");
    #[cfg(windows)]
    std::fs::write(&program, "@echo off\r\necho opened>terminal.marker\r\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::write(&program, "#!/bin/sh\nprintf opened > terminal.marker\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let submitted = request("never-start-this-shell", ShellGrammar::Posix, "test line");
    let outcome = OsTerminalLauncher::new()
        .launch_with_command(&program, &cwd, &submitted)
        .unwrap();
    assert_eq!(outcome, TerminalLaunchOutcome::OpenedWithoutCommand);
    let marker = cwd.join("terminal.marker");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while std::time::Instant::now() < deadline {
        if std::fs::read_to_string(&marker).is_ok_and(|text| text.trim() == "opened") {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("terminal did not open in {cwd:?}");
}
