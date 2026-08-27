//! Portable external-editor launch port.
//!
//! `helm-platform` owns OS process spawn for opening a file in an external
//! editor. Callers (core `file.edit` in a later task) go through
//! [`EditorLauncher`] and never call `std::process` directly.
//!
//! # Backends
//!
//! | Type | Role |
//! | ---- | ---- |
//! | [`OsEditorLauncher`] | Production — detached `Command::spawn` of the editor program |
//! | [`FakeEditor`] | Tests — records complete editor invocations; can refuse |
//!
//! Editor command resolution lives in [`resolve_editor_command`] (configured
//! setting, then `VISUAL`, then `EDITOR`, then the supported-platform
//! default). Missing/empty everywhere on an unsupported platform →
//! [`EditorError::NotConfigured`].
//!
//! Inject either behind `dyn EditorLauncher` (or a generic bound). Prefer
//! `helm_platform::editor::…` imports — same module-path style as
//! [`crate::trash`].

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use thiserror::Error;

/// Failures from resolving or launching an external editor.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum EditorError {
    /// No configured/environment override is non-empty and this platform has
    /// no supported default editor command.
    #[error("external editor not configured: {hint}")]
    NotConfigured {
        /// Human-readable hint naming the available overrides.
        hint: String,
    },

    /// The OS refused to spawn the editor process (ENOENT, permission, …).
    #[error("cannot spawn editor `{editor}` for `{file}`: {reason}")]
    Spawn {
        /// Display form of the editor program path.
        editor: String,
        /// Display form of the file OS path.
        file: String,
        /// Human-readable reason (e.g. an `io::Error` message).
        reason: String,
    },

    /// The launcher refused to start (Fake refuse mode, policy, …).
    #[error("editor launch refused for `{file}`: {reason}")]
    Refused {
        /// Display form of the file that was refused.
        file: String,
        /// Human-readable reason for the refusal.
        reason: String,
    },
}

/// Editor executable plus arguments fixed by resolution.
///
/// The target file is deliberately absent. [`EditorLauncher::launch`] appends
/// it as the final process argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedEditorCommand {
    /// Executable name or path passed directly to [`Command::new`].
    pub program: PathBuf,
    /// Arguments placed between the executable and target file.
    pub fixed_args: Vec<OsString>,
}

impl ResolvedEditorCommand {
    fn program(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            fixed_args: Vec::new(),
        }
    }

    fn with_fixed_args(
        program: impl Into<PathBuf>,
        fixed_args: impl IntoIterator<Item = impl Into<OsString>>,
    ) -> Self {
        Self {
            program: program.into(),
            fixed_args: fixed_args.into_iter().map(Into::into).collect(),
        }
    }

    fn for_file(&self, file: &Path) -> EditorInvocation {
        let mut args = self.fixed_args.clone();
        args.push(file.as_os_str().to_owned());
        EditorInvocation {
            program: self.program.clone(),
            args,
        }
    }
}

/// Complete process invocation recorded by [`FakeEditor`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorInvocation {
    /// Executable name or path.
    pub program: PathBuf,
    /// Every process argument, including the target file as the last item.
    pub args: Vec<OsString>,
}

/// Injectable seam for launching an external editor on a local OS file path.
///
/// Production code uses [`OsEditorLauncher`]. Tests substitute [`FakeEditor`]
/// so launches can be asserted without spawning a real process.
pub trait EditorLauncher: Send + Sync {
    /// Start `editor` as a detached child with `file` as the final argument.
    ///
    /// Success means the process was started; implementations MUST NOT wait
    /// for the editor to exit.
    ///
    /// # Errors
    ///
    /// Typed [`EditorError`] variants for spawn failure or refusal.
    fn launch(&self, editor: &ResolvedEditorCommand, file: &Path) -> Result<(), EditorError>;
}

/// Production editor launcher: detached `std::process::Command` spawn.
///
/// Does not wait for the child to exit. Spawn failures map to
/// [`EditorError::Spawn`].
#[derive(Debug, Default, Clone, Copy)]
pub struct OsEditorLauncher;

impl OsEditorLauncher {
    /// Construct the native OS editor launcher.
    pub fn new() -> Self {
        Self
    }
}

impl EditorLauncher for OsEditorLauncher {
    fn launch(&self, editor: &ResolvedEditorCommand, file: &Path) -> Result<(), EditorError> {
        let invocation = editor.for_file(file);
        // Drop the Child on success — do not wait for editor exit.
        Command::new(&invocation.program)
            .args(&invocation.args)
            .spawn()
            .map(|_| ())
            .map_err(|err| EditorError::Spawn {
                editor: editor.program.display().to_string(),
                file: file.display().to_string(),
                reason: err.to_string(),
            })
    }
}

/// In-memory editor double for tests: records launch invocations and can
/// refuse configured paths without spawning.
#[derive(Debug, Default)]
pub struct FakeEditor {
    inner: Mutex<FakeEditorState>,
}

#[derive(Debug, Default)]
struct FakeEditorState {
    /// Successful complete process invocations, in call order.
    launched: Vec<EditorInvocation>,
    /// File paths that return [`EditorError::Refused`] without recording.
    refuse: Vec<PathBuf>,
}

impl FakeEditor {
    /// Empty fake with no refused paths and no recorded launches.
    pub fn new() -> Self {
        Self::default()
    }

    /// Configure `file` to be refused on the next [`EditorLauncher::launch`].
    ///
    /// Refusal does not record a successful launch.
    pub fn refuse_path(&self, file: impl Into<PathBuf>) {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.refuse.push(file.into());
    }

    /// Complete successful invocations, in call order.
    pub fn launched(&self) -> Vec<EditorInvocation> {
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.launched.clone()
    }
}

impl EditorLauncher for FakeEditor {
    fn launch(&self, editor: &ResolvedEditorCommand, file: &Path) -> Result<(), EditorError> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if guard.refuse.iter().any(|p| p == file) {
            return Err(EditorError::Refused {
                file: file.display().to_string(),
                reason: "FakeEditor configured to refuse this path".to_string(),
            });
        }

        guard.launched.push(editor.for_file(file));
        Ok(())
    }
}

/// Resolve the external editor command, preferring `configured` (Helm's own
/// `tools.editor` setting) over the process environment and platform default.
///
/// `configured` wins when non-empty — a user who names an editor in Helm's
/// own settings has expressed a preference about Helm, while `VISUAL`/
/// `EDITOR` are machine-wide defaults. An empty `configured` (unset setting,
/// or no settings store attached) falls through to the environment: `VISUAL`
/// when set and non-empty, otherwise `EDITOR`. When none of the three yields a
/// non-empty value, Windows uses `notepad.exe`, macOS uses `open -e`,
/// and Linux uses `xdg-open`. Other platforms return
/// [`EditorError::NotConfigured`] with a hint that names all overrides.
///
/// # Errors
///
/// [`EditorError::NotConfigured`] when all overrides are empty and the current
/// platform has no default.
pub fn resolve_editor_command(configured: &str) -> Result<ResolvedEditorCommand, EditorError> {
    resolve_editor_command_for_platform(configured, std::env::consts::OS)
}

fn resolve_editor_command_for_platform(
    configured: &str,
    platform: &str,
) -> Result<ResolvedEditorCommand, EditorError> {
    if !configured.is_empty() {
        return Ok(ResolvedEditorCommand::program(configured));
    }
    if let Ok(visual) = std::env::var("VISUAL") {
        if !visual.is_empty() {
            return Ok(ResolvedEditorCommand::program(visual));
        }
    }
    if let Ok(editor) = std::env::var("EDITOR") {
        if !editor.is_empty() {
            return Ok(ResolvedEditorCommand::program(editor));
        }
    }

    match platform {
        "windows" => Ok(ResolvedEditorCommand::program("notepad.exe")),
        "macos" => Ok(ResolvedEditorCommand::with_fixed_args("open", ["-e"])),
        "linux" => Ok(ResolvedEditorCommand::program("xdg-open")),
        _ => Err(EditorError::NotConfigured {
            hint: "set the editor setting (tools.editor), or VISUAL/EDITOR, to a non-empty program path"
                .to_string(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::path::PathBuf;
    use std::sync::Mutex;

    /// Env mutations are process-global; serialize tests that touch them.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn with_editor_env<F, R>(visual: Option<&str>, editor: Option<&str>, f: F) -> R
    where
        F: FnOnce() -> R,
    {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let prev_visual = std::env::var_os("VISUAL");
        let prev_editor = std::env::var_os("EDITOR");

        match visual {
            Some(v) => std::env::set_var("VISUAL", v),
            None => std::env::remove_var("VISUAL"),
        }
        match editor {
            Some(v) => std::env::set_var("EDITOR", v),
            None => std::env::remove_var("EDITOR"),
        }

        let result = f();

        match prev_visual {
            Some(value) => std::env::set_var("VISUAL", value),
            None => std::env::remove_var("VISUAL"),
        }
        match prev_editor {
            Some(value) => std::env::set_var("EDITOR", value),
            None => std::env::remove_var("EDITOR"),
        }
        result
    }

    fn resolved(program: &str, fixed_args: &[&str]) -> ResolvedEditorCommand {
        ResolvedEditorCommand {
            program: PathBuf::from(program),
            fixed_args: fixed_args.iter().map(OsString::from).collect(),
        }
    }

    fn invocation(program: &str, args: &[&str]) -> EditorInvocation {
        EditorInvocation {
            program: PathBuf::from(program),
            args: args.iter().map(OsString::from).collect(),
        }
    }

    /// Successful Fake launch must record the editor program and file path.
    #[test]
    fn fake_editor_records_launch_invocation() {
        let fake = FakeEditor::new();
        let editor = resolved("/usr/bin/nano", &["--wait"]);
        let file = PathBuf::from("/tmp/notes.txt");

        fake.launch(&editor, &file)
            .expect("unconfigured FakeEditor should accept launches");

        assert_eq!(
            fake.launched(),
            vec![invocation("/usr/bin/nano", &["--wait", "/tmp/notes.txt"])],
            "FakeEditor must record fixed arguments and append the file last"
        );
    }

    /// Refused paths return a typed Refused error and are not recorded.
    #[test]
    fn fake_editor_refused_path_does_not_record_launch() {
        let fake = FakeEditor::new();
        let editor = resolved("/usr/bin/vim", &[]);
        let file = PathBuf::from("/tmp/secret.key");
        fake.refuse_path(&file);

        let err = fake
            .launch(&editor, &file)
            .expect_err("configured refuse must fail");
        match err {
            EditorError::Refused {
                file: err_file,
                reason,
            } => {
                assert_eq!(err_file, file.display().to_string());
                assert!(
                    reason.to_lowercase().contains("refuse"),
                    "reason should name the refusal, got: {reason}"
                );
            }
            other => panic!("expected EditorError::Refused, got {other:?}"),
        }

        assert!(
            fake.launched().is_empty(),
            "refused path must not be recorded as a successful launch"
        );
    }

    /// Multiple successful launches preserve call order.
    #[test]
    fn fake_editor_records_launches_in_call_order() {
        let fake = FakeEditor::new();
        let ed = resolved("ed", &[]);
        let a = PathBuf::from("/tmp/a.txt");
        let b = PathBuf::from("/tmp/b.txt");

        fake.launch(&ed, &a).expect("first launch");
        fake.launch(&ed, &b).expect("second launch");

        assert_eq!(
            fake.launched(),
            vec![
                EditorInvocation {
                    program: ed.program.clone(),
                    args: vec![a.into_os_string()],
                },
                EditorInvocation {
                    program: ed.program,
                    args: vec![b.into_os_string()],
                },
            ],
            "launches must be recorded in call order"
        );
    }

    /// Compile-time + runtime proof that [`EditorLauncher`] is object-safe and
    /// `Send + Sync`, via a tiny refuse-all double.
    #[test]
    fn editor_launcher_trait_is_injectable_as_dyn_send_sync() {
        struct RefuseAll;

        impl EditorLauncher for RefuseAll {
            fn launch(
                &self,
                _editor: &ResolvedEditorCommand,
                file: &Path,
            ) -> Result<(), EditorError> {
                Err(EditorError::Refused {
                    file: file.display().to_string(),
                    reason: "test double refuses all launches".to_string(),
                })
            }
        }

        let launcher: Box<dyn EditorLauncher> = Box::new(RefuseAll);
        let handle = std::thread::spawn(move || {
            launcher.launch(&resolved("vim", &[]), Path::new("/tmp/fixture.txt"))
        });
        let result = handle.join().expect("thread should not panic");
        let err = result.expect_err("RefuseAll must refuse");
        match err {
            EditorError::Refused { file, reason } => {
                assert_eq!(file, "/tmp/fixture.txt");
                assert!(
                    reason.contains("refuses"),
                    "reason should come from the double, got: {reason}"
                );
            }
            other => panic!("expected Refused from test double, got {other:?}"),
        }
    }

    /// The configured setting wins over distinct VISUAL, EDITOR, and platform
    /// choices and carries no fixed arguments.
    #[test]
    fn resolve_configured_setting_wins_over_visual_editor_and_platform() {
        with_editor_env(Some("/bin/visual-ed"), Some("/bin/editor-ed"), || {
            let command = resolve_editor_command_for_platform("/opt/configured-ed", "linux")
                .expect("configured setting present");
            assert_eq!(
                command,
                resolved("/opt/configured-ed", &[]),
                "the configured setting must win and remain one executable name"
            );
        });
    }

    /// VISUAL wins over distinct EDITOR and platform choices and carries no
    /// fixed arguments.
    #[test]
    fn resolve_visual_wins_over_editor_and_platform() {
        with_editor_env(Some("/bin/visual-ed"), Some("/bin/editor-ed"), || {
            let command = resolve_editor_command_for_platform("", "linux").expect("VISUAL set");
            assert_eq!(command, resolved("/bin/visual-ed", &[]));
        });
    }

    /// EDITOR wins over the distinct platform choice when VISUAL is empty and
    /// carries no fixed arguments.
    #[test]
    fn resolve_editor_wins_over_platform_when_visual_is_empty() {
        with_editor_env(Some(""), Some("/bin/editor-ed"), || {
            let command = resolve_editor_command_for_platform("", "linux").expect("EDITOR set");
            assert_eq!(command, resolved("/bin/editor-ed", &[]));
        });
    }

    /// Each supported platform has the exact shell-free command shape. The
    /// macOS fixed argument is separate from the executable.
    #[test]
    fn resolve_supported_platform_default_command_shapes() {
        with_editor_env(None, None, || {
            assert_eq!(
                resolve_editor_command_for_platform("", "windows").expect("Windows default"),
                resolved("notepad.exe", &[])
            );
            assert_eq!(
                resolve_editor_command_for_platform("", "macos").expect("macOS default"),
                resolved("open", &["-e"])
            );
            assert_eq!(
                resolve_editor_command_for_platform("", "linux").expect("Linux default"),
                resolved("xdg-open", &[])
            );
        });
    }

    /// The public resolver uses the host platform after all overrides are
    /// exhausted.
    #[test]
    fn resolve_uses_current_platform_default() {
        with_editor_env(Some(""), Some(""), || {
            assert_eq!(
                resolve_editor_command(""),
                resolve_editor_command_for_platform("", std::env::consts::OS)
            );
        });
    }

    /// Unsupported targets retain the typed error and name all available
    /// overrides in its hint.
    #[test]
    fn resolve_unsupported_platform_returns_not_configured() {
        with_editor_env(None, None, || {
            let err = resolve_editor_command_for_platform("", "unsupported-test-target")
                .expect_err("unsupported platform must fail");
            match err {
                EditorError::NotConfigured { hint } => {
                    assert!(
                        hint.contains("tools.editor"),
                        "hint must name the configured setting key `tools.editor`, got: {hint}"
                    );
                    assert!(
                        hint.contains("VISUAL"),
                        "hint must name VISUAL, got: {hint}"
                    );
                    assert!(
                        hint.contains("EDITOR"),
                        "hint must name EDITOR, got: {hint}"
                    );
                }
                other => panic!("expected NotConfigured, got {other:?}"),
            }
        });
    }

    /// NotConfigured display carries the hint (actionable).
    #[test]
    fn not_configured_display_includes_hint() {
        let hint = "set VISUAL or EDITOR to a non-empty program path";
        let err = EditorError::NotConfigured {
            hint: hint.to_string(),
        };
        let msg = err.to_string();
        assert!(
            msg.contains(hint),
            "NotConfigured display should carry the hint, got: {msg}"
        );
    }

    /// Spawn failure for a missing editor binary returns typed Spawn.
    #[test]
    fn os_launcher_missing_editor_returns_spawn_error() {
        let launcher = OsEditorLauncher::new();
        let missing_editor = resolved("/nonexistent/helm-editor-does-not-exist-xyz", &["--wait"]);
        let file = PathBuf::from("/tmp/helm-editor-fixture.txt");

        let err = launcher
            .launch(&missing_editor, &file)
            .expect_err("missing editor must not succeed");

        match err {
            EditorError::Spawn {
                editor,
                file: err_file,
                reason,
            } => {
                assert_eq!(editor, missing_editor.program.display().to_string());
                assert_eq!(err_file, file.display().to_string());
                assert!(
                    !reason.is_empty(),
                    "spawn reason must be actionable, got empty"
                );
            }
            other => panic!("expected EditorError::Spawn, got {other:?}"),
        }
    }
}
