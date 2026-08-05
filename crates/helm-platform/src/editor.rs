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
//! | [`FakeEditor`] | Tests — records `(editor, file)` invocations; can refuse |
//!
//! Editor program resolution lives in [`resolve_editor_program`] (configured
//! setting, then `VISUAL`, then `EDITOR`). Missing/empty everywhere →
//! [`EditorError::NotConfigured`].
//!
//! Inject either behind `dyn EditorLauncher` (or a generic bound). Prefer
//! `helm_platform::editor::…` imports — same module-path style as
//! [`crate::trash`].

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use thiserror::Error;

/// Failures from resolving or launching an external editor.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum EditorError {
    /// Neither `VISUAL` nor `EDITOR` is set to a non-empty value.
    #[error("external editor not configured: {hint}")]
    NotConfigured {
        /// Human-readable hint naming both env vars and what to set.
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

/// Injectable seam for launching an external editor on a local OS file path.
///
/// Production code uses [`OsEditorLauncher`]. Tests substitute [`FakeEditor`]
/// so launches can be asserted without spawning a real process.
pub trait EditorLauncher: Send + Sync {
    /// Start `editor` as a detached child with `file` as an argument.
    ///
    /// Success means the process was started; implementations MUST NOT wait
    /// for the editor to exit.
    ///
    /// # Errors
    ///
    /// Typed [`EditorError`] variants for spawn failure or refusal.
    fn launch(&self, editor: &Path, file: &Path) -> Result<(), EditorError>;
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
    fn launch(&self, editor: &Path, file: &Path) -> Result<(), EditorError> {
        // Drop the Child on success — do not wait for editor exit.
        Command::new(editor)
            .arg(file)
            .spawn()
            .map(|_| ())
            .map_err(|err| EditorError::Spawn {
                editor: editor.display().to_string(),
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
    /// Successful `(editor, file)` launches, in call order.
    launched: Vec<(PathBuf, PathBuf)>,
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

    /// `(editor, file)` pairs from successful launches, in call order.
    pub fn launched(&self) -> Vec<(PathBuf, PathBuf)> {
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.launched.clone()
    }
}

impl EditorLauncher for FakeEditor {
    fn launch(&self, editor: &Path, file: &Path) -> Result<(), EditorError> {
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

        guard
            .launched
            .push((editor.to_path_buf(), file.to_path_buf()));
        Ok(())
    }
}

/// Resolve the external editor program, preferring `configured` (Helm's own
/// `tools.editor` setting) over the process environment.
///
/// `configured` wins when non-empty — a user who names an editor in Helm's
/// own settings has expressed a preference about Helm, while `VISUAL`/
/// `EDITOR` are machine-wide defaults. An empty `configured` (unset setting,
/// or no settings store attached) falls through to the environment: `VISUAL`
/// when set and non-empty, otherwise `EDITOR`. When none of the three yields
/// a non-empty value, returns [`EditorError::NotConfigured`] with a hint that
/// names the setting and both variables.
///
/// # Errors
///
/// [`EditorError::NotConfigured`] when `configured` is empty and both env
/// vars are missing or empty.
pub fn resolve_editor_program(configured: &str) -> Result<PathBuf, EditorError> {
    if !configured.is_empty() {
        return Ok(PathBuf::from(configured));
    }
    if let Ok(visual) = std::env::var("VISUAL") {
        if !visual.is_empty() {
            return Ok(PathBuf::from(visual));
        }
    }
    if let Ok(editor) = std::env::var("EDITOR") {
        if !editor.is_empty() {
            return Ok(PathBuf::from(editor));
        }
    }
    Err(EditorError::NotConfigured {
        hint:
            "set the editor setting (tools.editor), or VISUAL/EDITOR, to a non-empty program path"
                .to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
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

    /// Successful Fake launch must record the editor program and file path.
    #[test]
    fn fake_editor_records_launch_invocation() {
        let fake = FakeEditor::new();
        let editor = PathBuf::from("/usr/bin/nano");
        let file = PathBuf::from("/tmp/notes.txt");

        fake.launch(&editor, &file)
            .expect("unconfigured FakeEditor should accept launches");

        assert_eq!(
            fake.launched(),
            vec![(editor, file)],
            "FakeEditor must record the successful (editor, file) launch"
        );
    }

    /// Refused paths return a typed Refused error and are not recorded.
    #[test]
    fn fake_editor_refused_path_does_not_record_launch() {
        let fake = FakeEditor::new();
        let editor = PathBuf::from("/usr/bin/vim");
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
        let ed = PathBuf::from("ed");
        let a = PathBuf::from("/tmp/a.txt");
        let b = PathBuf::from("/tmp/b.txt");

        fake.launch(&ed, &a).expect("first launch");
        fake.launch(&ed, &b).expect("second launch");

        assert_eq!(
            fake.launched(),
            vec![(ed.clone(), a), (ed, b)],
            "launches must be recorded in call order"
        );
    }

    /// Compile-time + runtime proof that [`EditorLauncher`] is object-safe and
    /// `Send + Sync`, via a tiny refuse-all double.
    #[test]
    fn editor_launcher_trait_is_injectable_as_dyn_send_sync() {
        struct RefuseAll;

        impl EditorLauncher for RefuseAll {
            fn launch(&self, _editor: &Path, file: &Path) -> Result<(), EditorError> {
                Err(EditorError::Refused {
                    file: file.display().to_string(),
                    reason: "test double refuses all launches".to_string(),
                })
            }
        }

        let launcher: Box<dyn EditorLauncher> = Box::new(RefuseAll);
        let handle = std::thread::spawn(move || {
            launcher.launch(Path::new("vim"), Path::new("/tmp/fixture.txt"))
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

    /// VISUAL wins when both VISUAL and EDITOR are set to non-empty values
    /// and no setting is configured.
    #[test]
    fn resolve_prefers_visual_over_editor() {
        with_editor_env(Some("/bin/visual-ed"), Some("/bin/editor-ed"), || {
            let resolved = resolve_editor_program("").expect("VISUAL set");
            assert_eq!(
                resolved,
                PathBuf::from("/bin/visual-ed"),
                "VISUAL must win over EDITOR"
            );
        });
    }

    /// EDITOR is used when VISUAL is unset.
    #[test]
    fn resolve_uses_editor_when_visual_unset() {
        with_editor_env(None, Some("/bin/editor-only"), || {
            let resolved = resolve_editor_program("").expect("EDITOR set");
            assert_eq!(resolved, PathBuf::from("/bin/editor-only"));
        });
    }

    /// Empty VISUAL falls through to EDITOR.
    #[test]
    fn resolve_empty_visual_falls_through_to_editor() {
        with_editor_env(Some(""), Some("/bin/from-editor"), || {
            let resolved = resolve_editor_program("").expect("EDITOR set");
            assert_eq!(resolved, PathBuf::from("/bin/from-editor"));
        });
    }

    /// Missing/empty both vars → typed NotConfigured naming VISUAL and EDITOR.
    #[test]
    fn resolve_missing_both_returns_not_configured_naming_both_vars() {
        with_editor_env(None, None, || {
            let err = resolve_editor_program("").expect_err("must fail when unset");
            match err {
                EditorError::NotConfigured { hint } => {
                    let lower = hint.to_lowercase();
                    assert!(
                        hint.contains("VISUAL") || lower.contains("visual"),
                        "hint must name VISUAL, got: {hint}"
                    );
                    assert!(
                        hint.contains("EDITOR") || lower.contains("editor"),
                        "hint must name EDITOR, got: {hint}"
                    );
                }
                other => panic!("expected NotConfigured, got {other:?}"),
            }
        });
    }

    /// Empty VISUAL and empty EDITOR → same NotConfigured.
    #[test]
    fn resolve_empty_both_returns_not_configured() {
        with_editor_env(Some(""), Some(""), || {
            let err = resolve_editor_program("").expect_err("empty must fail");
            assert!(
                matches!(err, EditorError::NotConfigured { .. }),
                "expected NotConfigured, got {err:?}"
            );
            let msg = err.to_string();
            assert!(
                msg.to_lowercase().contains("not configured")
                    || msg.to_lowercase().contains("visual"),
                "display should signal not-configured, got: {msg}"
            );
        });
    }

    /// The configured setting wins over both env vars — fixture picks three
    /// distinct program paths so a passing test proves the *right* one won,
    /// not merely that resolution ran.
    #[test]
    fn resolve_configured_setting_wins_over_visual_and_editor() {
        with_editor_env(Some("/bin/visual-ed"), Some("/bin/editor-ed"), || {
            let resolved =
                resolve_editor_program("/opt/configured-ed").expect("configured setting present");
            assert_eq!(
                resolved,
                PathBuf::from("/opt/configured-ed"),
                "the configured setting must win over VISUAL and EDITOR"
            );
        });
    }

    /// An empty configured setting falls through to the environment rather
    /// than being treated as a configured (but blank) program.
    #[test]
    fn resolve_empty_configured_setting_falls_through_to_visual() {
        with_editor_env(Some("/bin/visual-ed"), Some("/bin/editor-ed"), || {
            let resolved = resolve_editor_program("").expect("VISUAL set");
            assert_eq!(
                resolved,
                PathBuf::from("/bin/visual-ed"),
                "empty configured setting must fall through to VISUAL, not fail"
            );
        });
    }

    /// Configured setting empty, VISUAL empty/unset, EDITOR unset → typed
    /// NotConfigured naming the setting and both env vars.
    ///
    /// Asserts the literal setting key `tools.editor`, not merely the
    /// substring "editor" — the hint already contains "editor" verbatim via
    /// the `EDITOR` env var name, so a weaker `contains("editor")` check
    /// would pass even if the setting's own name were dropped from the
    /// message.
    #[test]
    fn resolve_all_three_empty_returns_not_configured_naming_the_setting() {
        with_editor_env(None, None, || {
            let err = resolve_editor_program("").expect_err("nothing configured must fail");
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
        let missing_editor = PathBuf::from("/nonexistent/helm-editor-does-not-exist-xyz");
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
                assert_eq!(editor, missing_editor.display().to_string());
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
