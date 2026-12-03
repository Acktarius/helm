use std::path::Path;
use std::process::Command;

use crate::shell::ShellGrammar;

use super::TerminalCommand;

#[cfg(windows)]
pub(super) fn invocation(program: &Path, cwd: &Path, request: &TerminalCommand) -> Option<Command> {
    use crate::shell::resolve::set_cmd_literal_env;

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
                command.arg("-NoExit");
                append_encoded_powershell(&mut command, &request.line);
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
    } else if (name.eq_ignore_ascii_case("powershell") || name.eq_ignore_ascii_case("pwsh"))
        && shell.grammar == ShellGrammar::PowerShell
    {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::System::Threading::CREATE_NEW_CONSOLE;
        let mut command = Command::new(program);
        command.creation_flags(CREATE_NEW_CONSOLE).arg("-NoExit");
        append_encoded_powershell(&mut command, &request.line);
        Some(command)
    } else if is_command_prompt(program) {
        match shell.grammar {
            ShellGrammar::Cmd => Some(new_command_prompt(program, cwd, Some(&request.line))),
            ShellGrammar::PowerShell => {
                let line = format!(
                    r#""%HELM_DOCK_SHELL%" -NoProfile -EncodedCommand {}"#,
                    encoded_powershell(&request.line)
                );
                let mut command = new_command_prompt(program, cwd, Some(&line));
                command.env("HELM_DOCK_SHELL", &shell.program);
                Some(command)
            }
            ShellGrammar::Posix => None,
        }
    } else {
        None
    }
}

#[cfg(windows)]
pub(super) fn folder_invocation(program: &Path, cwd: &Path) -> Command {
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::System::Threading::CREATE_NEW_CONSOLE;

    if is_command_prompt(program) {
        return new_command_prompt(program, cwd, None);
    }
    let mut command = Command::new(program);
    if program
        .file_stem()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("wt"))
    {
        command
            .args(["new-tab", "-d"])
            .arg(escape_wt(&cwd.to_string_lossy()));
    } else {
        command.creation_flags(CREATE_NEW_CONSOLE);
    }
    command
}

#[cfg(windows)]
fn is_command_prompt(program: &Path) -> bool {
    program
        .file_name()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("cmd") || s.eq_ignore_ascii_case("cmd.exe"))
}

#[cfg(windows)]
fn new_command_prompt(program: &Path, cwd: &Path, line: Option<&str>) -> Command {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

    // A CLI caller may have pipes, and a GUI caller may have no console handles.
    // Let START allocate the interactive child's console and standard handles.
    // Delayed expansion inserts the submitted line after the outer cmd parses its
    // redirects and operators. The interactive cmd parses the line exactly once.
    let mut command = Command::new(program);
    command
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .env_remove("__APPDIR__");
    let mut launch = String::from(r#"start "" /wait "!__APPDIR__!cmd.exe" /D /V:OFF"#);
    if let Some(line) = line {
        crate::shell::resolve::set_cmd_literal_env(&mut command, line);
        command.env("HELM_DOCK_LINE", line);
        launch.push_str(r#" /S /K "!HELM_DOCK_LINE!""#);
    }
    // cmd cannot inherit a UNC current directory. PUSHD creates a temporary
    // drive for the share, which stays available until the prompt closes.
    if let Some(share) = cmd_network_folder(cwd) {
        command.env("HELM_DOCK_CWD", share);
        launch = format!(r#"pushd "!HELM_DOCK_CWD!" && ({launch} & popd)"#);
    }
    command.raw_arg(format!(r#"/D /E:ON /V:ON /S /C "{launch}""#));
    command
}

#[cfg(windows)]
fn cmd_network_folder(cwd: &Path) -> Option<std::ffi::OsString> {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::{Component, Prefix};
    let Component::Prefix(prefix) = cwd.components().next()? else {
        return None;
    };
    match prefix.kind() {
        Prefix::UNC(..) => Some(cwd.as_os_str().to_owned()),
        Prefix::VerbatimUNC(..) => {
            // PUSHD accepts a regular UNC path. Replace only the eight UTF-16
            // units of the verbatim UNC prefix, keeping every filename intact.
            let wide: Vec<_> = [92, 92]
                .into_iter()
                .chain(cwd.as_os_str().encode_wide().skip(8))
                .collect();
            Some(OsString::from_wide(&wide))
        }
        _ => None,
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

#[cfg(windows)]
fn append_encoded_powershell(command: &mut Command, line: &str) {
    command
        .args(["-NoProfile", "-EncodedCommand"])
        .arg(encoded_powershell(line));
}

#[cfg(windows)]
fn encoded_powershell(line: &str) -> String {
    use base64::{engine::general_purpose::STANDARD, Engine as _};

    let bytes: Vec<_> = line.encode_utf16().flat_map(u16::to_le_bytes).collect();
    STANDARD.encode(bytes)
}

#[cfg(windows)]
fn append_cmd(command: &mut Command, switch: &str, line: &str) {
    use crate::shell::resolve::set_cmd_literal_env;
    use std::os::windows::process::CommandExt;

    set_cmd_literal_env(command, line);
    command.raw_arg(format!("/D /V:OFF /S {switch} \"{line}\""));
}

pub(super) fn attached_invocation(request: &TerminalCommand) -> std::io::Result<Command> {
    let mut command = Command::new(&request.shell.program);
    match request.shell.grammar {
        ShellGrammar::PowerShell => {
            #[cfg(windows)]
            append_encoded_powershell(&mut command, &request.line);
            #[cfg(not(windows))]
            command.args(["-NoProfile", "-Command", &request.line]);
        }
        ShellGrammar::Cmd => {
            #[cfg(windows)]
            append_cmd(&mut command, "/C", &request.line);
            #[cfg(not(windows))]
            return Err(std::io::Error::other("cmd requires Windows"));
        }
        ShellGrammar::Posix => {
            command.args(["-c", &request.line]);
        }
    }
    Ok(command)
}

#[cfg(test)]
mod attached_tests {
    use super::*;
    use crate::shell::ResolvedShell;

    #[test]
    fn attached_shell_executes_the_line_without_a_persistent_shell() {
        let request = TerminalCommand {
            shell: ResolvedShell {
                program: "/example/sh".into(),
                grammar: ShellGrammar::Posix,
            },
            line: "printf '%s' 'a b & c'".to_string(),
        };
        let command = attached_invocation(&request).unwrap();
        assert_eq!(command.get_program(), request.shell.program.as_os_str());
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            ["-c", request.line.as_str()].map(std::ffi::OsStr::new)
        );
    }

    #[cfg(windows)]
    #[test]
    fn attached_powershell_accepts_input_and_preserves_a_quoted_script() {
        use base64::{engine::general_purpose::STANDARD, Engine as _};

        let request = TerminalCommand {
            shell: ResolvedShell {
                program: "powershell.exe".into(),
                grammar: ShellGrammar::PowerShell,
            },
            line: r#"Write-Output 'a & b'; Read-Host "What now?""#.to_string(),
        };
        let command = attached_invocation(&request).unwrap();
        let args: Vec<_> = command
            .get_args()
            .map(|arg| arg.to_str().unwrap())
            .collect();
        assert_eq!(args.len(), 3);
        assert_eq!(args[..2], ["-NoProfile", "-EncodedCommand"]);
        let decoded = STANDARD.decode(args[2]).unwrap();
        let units: Vec<_> = decoded
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        assert_eq!(String::from_utf16(&units).unwrap(), request.line);
    }
}
