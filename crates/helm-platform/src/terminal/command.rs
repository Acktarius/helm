use std::path::Path;
use std::process::Command;

#[cfg(any(windows, target_os = "linux", target_os = "macos", test))]
use crate::shell::ShellGrammar;

use super::TerminalCommand;

#[cfg(windows)]
pub(super) fn invocation(program: &Path, cwd: &Path, request: &TerminalCommand) -> Option<Command> {
    use crate::shell::resolve::set_cmd_literal_env;
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::System::Threading::CREATE_NEW_CONSOLE;

    let shell = &request.shell;
    let name = program.file_stem()?.to_str()?;
    if name.eq_ignore_ascii_case("wt") {
        let mut command = Command::new(program);
        command
            .args(["new-tab", "-d", &escape_wt(cwd.to_str()?), "--"])
            .arg(escape_wt(shell.program.to_str()?));
        match shell.grammar {
            ShellGrammar::PowerShell => {
                // WT splits semicolons and rebuilds the child command line
                // without escaping inner quotes. EncodedCommand preserves
                // the entire PowerShell script through both parsers.
                let bytes: Vec<_> = request
                    .line
                    .encode_utf16()
                    .flat_map(u16::to_le_bytes)
                    .collect();
                command
                    .args(["-NoExit", "-NoProfile", "-EncodedCommand"])
                    .arg(STANDARD.encode(bytes));
            }
            ShellGrammar::Cmd => {
                set_cmd_literal_env(&mut command, &request.line);
                // WT wraps arguments containing spaces in double quotes.
                // The leading space ensures that it always wraps the line,
                // and /S removes just those outer quotes.
                command
                    .args(["/D", "/V:OFF", "/S", "/K"])
                    .arg(format!(" {}", escape_wt(&request.line)));
            }
            ShellGrammar::Posix => return None,
        }
        Some(command)
    } else if name.eq_ignore_ascii_case("cmd") {
        let mut command = Command::new(&shell.program);
        command.creation_flags(CREATE_NEW_CONSOLE);
        match shell.grammar {
            ShellGrammar::Cmd => {
                set_cmd_literal_env(&mut command, &request.line);
                command.raw_arg(format!("/D /V:OFF /S /K \"{}\"", request.line));
            }
            ShellGrammar::PowerShell => {
                command
                    .args(["-NoExit", "-NoProfile", "-Command"])
                    .arg(&request.line);
            }
            ShellGrammar::Posix => return None,
        }
        Some(command)
    } else {
        None
    }
}

#[cfg(windows)]
fn escape_wt(arg: &str) -> String {
    arg.replace(';', r"\;")
}

#[cfg(target_os = "linux")]
pub(super) fn invocation(program: &Path, _: &Path, request: &TerminalCommand) -> Option<Command> {
    let flag = match program.file_name()?.to_str()? {
        "x-terminal-emulator" | "xterm" | "konsole" | "alacritty" => "-e",
        "gnome-terminal" => "--",
        "xfce4-terminal" => "-x",
        _ => return None,
    };
    let shell = posix_shell(request)?;
    let mut command = Command::new(program);
    command
        .arg(flag)
        .arg(shell.get_program())
        .args(shell.get_args());
    Some(command)
}

#[cfg(target_os = "macos")]
pub(super) fn invocation(program: &Path, cwd: &Path, request: &TerminalCommand) -> Option<Command> {
    if program.file_name()?.to_str()? != "Terminal" {
        return None;
    }
    let shell = posix_shell(request)?;
    let mut command = Command::new("/usr/bin/osascript");
    // Pass each value separately. Terminal parses a shell command string;
    // AppleScript quotes each argv item before building that string.
    command
        .args([
            "-e",
            r#"
        on run argv
            set scriptText to "cd " & quoted form of (item 1 of argv) & " && exec"
            repeat with argument in (rest of argv)
                set scriptText to scriptText & " " & quoted form of (contents of argument)
            end repeat
            tell application id "com.apple.Terminal"
                do script scriptText
                activate
            end tell
        end run
    "#,
            "--",
        ])
        .arg(cwd)
        .arg(shell.get_program())
        .args(shell.get_args());
    Some(command)
}

#[cfg(any(target_os = "linux", target_os = "macos", test))]
pub(super) fn posix_shell(request: &TerminalCommand) -> Option<Command> {
    let program = &request.shell.program;
    let line = &request.line;
    match request.shell.grammar {
        ShellGrammar::Posix => {
            let mut command = Command::new("/bin/sh");
            // Keep the wrapper alive even if the submitted line calls exit.
            command
                .args(["-c", r#""$1" -c "$2"; exec "$1""#, "helm"])
                .arg(program)
                .arg(line);
            Some(command)
        }
        ShellGrammar::PowerShell => {
            let mut command = Command::new(program);
            command
                .args(["-NoExit", "-NoProfile", "-Command"])
                .arg(line);
            Some(command)
        }
        ShellGrammar::Cmd => None,
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub(super) fn invocation(_: &Path, _: &Path, _: &TerminalCommand) -> Option<Command> {
    None
}
