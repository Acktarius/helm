//! External editor open (`file.edit`) on [`Workspace`].

use std::sync::Arc;

use helm_platform::editor::{
    parse_editor_command, resolve_editor_command, EditorError, EditorLauncher, OsEditorLauncher,
};
use helm_vfs::{FileType, VPath, VfsError};

use crate::error::{CoreError, Result};

use super::Workspace;

impl Workspace {
    /// Replace the editor launcher (tests inject [`helm_platform::editor::FakeEditor`]).
    pub fn set_editor_launcher(&mut self, launcher: Arc<dyn EditorLauncher>) {
        self.editor_launcher = launcher;
    }

    /// Borrow the workspace editor launcher.
    pub fn editor_launcher(&self) -> &dyn EditorLauncher {
        self.editor_launcher.as_ref()
    }

    /// `file.edit`: open `path` (or the active cursor file) in the configured
    /// external editor.
    ///
    /// Requires a local OS path via [`helm_vfs::VfsProvider::to_os_path`].
    /// Directories and non-OS-mapped paths (remote/archive/`FakeVfs`) are
    /// refused without spawning.
    pub fn edit_file(&mut self, path: Option<VPath>) -> Result<()> {
        self.edit_file_with_editor(path, None)
    }

    /// `file.edit` with an optional explicit editor command override.
    ///
    /// Resolution order:
    /// 1. Explicit `editor_override` when non-empty.
    /// 2. First matching `tools.editor_rules` entry for the target file's extension.
    /// 3. Configured `tools.editor`, then `VISUAL`, then `EDITOR`, then platform default.
    pub fn edit_file_with_editor(
        &mut self,
        path: Option<VPath>,
        editor_override: Option<&str>,
    ) -> Result<()> {
        self.active_tab().file()?;
        let path = match path {
            Some(p) => p,
            None => self.cursor_path()?,
        };

        let provider = self.vfs_provider();
        let meta = provider.metadata(&path)?;
        if matches!(meta.file_type, FileType::Dir) {
            return Err(VfsError::IsADirectory {
                path: path.display(),
            }
            .into());
        }

        let os_path = match provider.to_os_path(&path) {
            Ok(p) => p,
            Err(VfsError::Unsupported { .. }) => {
                return Err(CoreError::EditorPathUnsupported {
                    path: path.display(),
                });
            }
            Err(err) => return Err(err.into()),
        };

        // Read from the workspace's ATTACHED store — never a global default
        // path (a corrupt/unreadable file soft-fails to "no configured
        // value", the same `.ok()` discipline `new_tab`'s `[panel]` read
        // uses, for the same reason: `file.edit` is not the surface that
        // exists to report a broken settings file, `Query::Settings` is).
        let has_settings_store = self.settings_store().is_some();
        let editor = if let Some(explicit) = editor_override.filter(|s| !s.trim().is_empty()) {
            parse_editor_command(explicit)
                .map_err(|err| map_editor_resolve(err, has_settings_store))?
        } else {
            let tools = self
                .settings_store()
                .and_then(|store| store.load().ok())
                .map(|settings| settings.tools)
                .unwrap_or_default();
            let file_ext = os_path
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.to_ascii_lowercase());
            let matched_rule = file_ext.as_deref().and_then(|ext| {
                tools
                    .editor_rules
                    .iter()
                    .find(|rule| rule.extensions.iter().any(|e| e.eq_ignore_ascii_case(ext)))
            });
            if let Some(rule) = matched_rule {
                parse_editor_command(&rule.editor)
                    .map_err(|err| map_editor_resolve(err, has_settings_store))?
            } else {
                resolve_editor_command(&tools.editor)
                    .map_err(|err| map_editor_resolve(err, has_settings_store))?
            }
        };
        self.editor_launcher
            .launch(&editor, &os_path)
            .map_err(map_editor_launch)
    }
}

fn map_editor_resolve(err: EditorError, has_settings_store: bool) -> CoreError {
    match err {
        EditorError::NotConfigured { hint } => CoreError::EditorNotConfigured {
            hint: if has_settings_store {
                hint
            } else {
                "set VISUAL or EDITOR to a non-empty program path".to_owned()
            },
            has_settings_store,
        },
        other => CoreError::EditorLaunch {
            reason: other.to_string(),
        },
    }
}

fn map_editor_launch(err: EditorError) -> CoreError {
    CoreError::EditorLaunch {
        reason: err.to_string(),
    }
}

/// Default production launcher for new workspaces.
pub(super) fn default_editor_launcher() -> Arc<dyn EditorLauncher> {
    Arc::new(OsEditorLauncher::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::PaneSide;
    use crate::workspace::commands::build_registry;
    use helm_platform::editor::{EditorInvocation, FakeEditor, ResolvedEditorCommand};
    use helm_testkit::FakeVfs;
    use helm_vfs::{LocalProvider, MountTable, VfsProvider};
    use serde_json::json;
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    /// Env mutations are process-global; serialize tests that touch them.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[derive(Debug, Default)]
    struct RefusingEditor {
        attempts: Mutex<Vec<EditorInvocation>>,
    }

    impl RefusingEditor {
        fn attempts(&self) -> Vec<EditorInvocation> {
            self.attempts
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone()
        }
    }

    impl EditorLauncher for RefusingEditor {
        fn launch(
            &self,
            editor: &ResolvedEditorCommand,
            file: &Path,
        ) -> std::result::Result<(), EditorError> {
            let mut args = editor.fixed_args.clone();
            args.push(file.as_os_str().to_owned());
            self.attempts
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(EditorInvocation {
                    program: editor.program.clone(),
                    args,
                });
            Err(EditorError::Refused {
                file: file.display().to_string(),
                reason: "test launcher refusal".to_owned(),
            })
        }
    }

    fn invocation(program: impl Into<PathBuf>, args: Vec<OsString>) -> EditorInvocation {
        EditorInvocation {
            program: program.into(),
            args,
        }
    }

    #[cfg(target_os = "windows")]
    fn host_fallback_invocation(file: &Path) -> EditorInvocation {
        invocation("notepad.exe", vec![file.as_os_str().to_owned()])
    }

    #[cfg(target_os = "macos")]
    fn host_fallback_invocation(file: &Path) -> EditorInvocation {
        invocation(
            "open",
            vec![OsString::from("-e"), file.as_os_str().to_owned()],
        )
    }

    #[cfg(target_os = "linux")]
    fn host_fallback_invocation(file: &Path) -> EditorInvocation {
        invocation("xdg-open", vec![file.as_os_str().to_owned()])
    }

    fn vp(s: &str) -> VPath {
        VPath::parse(s).expect("valid test path")
    }

    fn mounts(vfs: FakeVfs) -> MountTable {
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), Arc::new(vfs));
        table
    }

    fn wait_listing(session: &crate::session::ListingSession) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !session.is_complete() && Instant::now() < deadline {
            std::thread::yield_now();
        }
        assert!(session.is_complete(), "listing never completed");
    }

    fn workspace(vfs: FakeVfs, left: &str, right: &str) -> Workspace {
        let ws = Workspace::new(mounts(vfs), vp(left), vp(right)).expect("workspace");
        wait_listing(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        wait_listing(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        ws
    }

    fn unsupported_platform_editor_error() -> EditorError {
        EditorError::NotConfigured {
            hint: "set the editor setting (tools.editor), or VISUAL/EDITOR, to a non-empty program path"
                .to_owned(),
        }
    }

    #[test]
    fn editor_not_configured_hint_with_settings_store_names_all_overrides() {
        let err = map_editor_resolve(unsupported_platform_editor_error(), true);

        assert_eq!(
            err.to_string(),
            "external editor not configured: set the editor setting (tools.editor), or VISUAL/EDITOR, to a non-empty program path"
        );
        let wire = helm_api::ApiError::from(err);
        assert_eq!(
            wire.action.as_deref(),
            Some("set tools.editor, VISUAL, or EDITOR to a non-empty executable path or name")
        );
    }

    #[test]
    fn editor_not_configured_hint_without_settings_store_names_only_environment() {
        let err = map_editor_resolve(unsupported_platform_editor_error(), false);

        let reason = err.to_string();
        assert_eq!(
            reason,
            "external editor not configured: set VISUAL or EDITOR to a non-empty program path"
        );
        assert!(
            !reason.contains("tools.editor"),
            "a workspace without a settings store must not recommend tools.editor: {reason}"
        );

        let wire = helm_api::ApiError::from(err);
        assert_eq!(
            wire.action.as_deref(),
            Some("set VISUAL or EDITOR to a non-empty executable path or name")
        );
        assert!(
            !wire
                .action
                .as_deref()
                .is_some_and(|action| action.contains("tools.editor")),
            "a workspace without a settings store must not expose tools.editor in its wire action"
        );
    }

    fn set_cursor_named(ws: &mut Workspace, name: &str) {
        let side = ws.active_side();
        let tab = ws.column(side).active();
        let total = tab
            .file()
            .expect("file fixture")
            .session()
            .query_window(0, u32::MAX)
            .total;
        let mut found = None;
        for i in 0..total {
            if let Some(id) = tab.file().expect("file fixture").session().id_at(i) {
                if tab
                    .file()
                    .expect("file fixture")
                    .session()
                    .entry(id)
                    .map(|r| r.name)
                    .as_deref()
                    == Some(name)
                {
                    found = Some(id);
                    break;
                }
            }
        }
        let id = found.unwrap_or_else(|| panic!("entry `{name}` not in listing"));
        ws.column_mut(side)
            .active_mut()
            .file_mut()
            .expect("file fixture")
            .set_cursor(Some(id));
    }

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

    /// FakeVfs has no `to_os_path` — `file.edit` must refuse with an action hint
    /// and must not call the launcher.
    #[test]
    fn file_edit_refuses_unsupported_os_path_with_action_hint() {
        let vfs = FakeVfs::builder()
            .dir("/")
            .file_with_content("/notes.txt", "hi\n")
            .build();
        let mut ws = workspace(vfs, "/", "/");
        let fake = Arc::new(FakeEditor::new());
        ws.set_editor_launcher(Arc::clone(&fake) as Arc<dyn EditorLauncher>);
        let registry = build_registry().expect("registry");

        let err = with_editor_env(None, Some("/bin/ed"), || {
            registry
                .dispatch(&mut ws, "file.edit", json!({ "path": "/notes.txt" }))
                .expect_err("FakeVfs cannot map OS paths")
        });

        match &err {
            CoreError::EditorPathUnsupported { path } => {
                assert_eq!(path, "/notes.txt");
            }
            other => panic!("expected EditorPathUnsupported, got {other:?}"),
        }
        let api: helm_api::ApiError = err.into();
        let action = api.action.as_deref().unwrap_or("");
        assert!(
            action.to_lowercase().contains("local") || action.to_lowercase().contains("copy"),
            "action hint must suggest local path / copy out, got: {action:?}"
        );
        assert!(
            fake.launched().is_empty(),
            "unsupported path must not spawn an editor"
        );
    }

    /// LocalProvider + FakeEditor: successful launch records editor + OS path.
    #[test]
    fn file_edit_launches_on_local_file_via_fake_editor() {
        let dir = tempfile::tempdir().expect("tempdir");
        let left_os = dir.path().join("left");
        let right_os = dir.path().join("right");
        std::fs::create_dir(&left_os).expect("left");
        std::fs::create_dir(&right_os).expect("right");
        std::fs::write(left_os.join("notes.txt"), b"edit-me").expect("seed");

        let provider = Arc::new(LocalProvider::new(dir.path().to_path_buf()));
        let provider_dyn = Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), provider_dyn);

        let mut ws = Workspace::new(table, vp("/left"), vp("/right")).expect("workspace");
        wait_listing(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        wait_listing(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );

        let fake = Arc::new(FakeEditor::new());
        ws.set_editor_launcher(Arc::clone(&fake) as Arc<dyn EditorLauncher>);
        let registry = build_registry().expect("registry");
        let expected_os = provider
            .to_os_path(&vp("/left/notes.txt"))
            .expect("local OS path");

        with_editor_env(
            Some("/usr/bin/visual-ed"),
            Some("/usr/bin/editor-ed"),
            || {
                registry
                    .dispatch(&mut ws, "file.edit", json!({ "path": "/left/notes.txt" }))
                    .expect("file.edit on local file");
            },
        );

        assert_eq!(
            fake.launched(),
            vec![invocation(
                "/usr/bin/visual-ed",
                vec![expected_os.into_os_string()],
            )],
            "VISUAL must win and FakeEditor must record the OS path"
        );
    }

    /// The configured `tools.editor` setting wins over `VISUAL`/`EDITOR` —
    /// fixture picks three distinct program paths so a passing assertion
    /// proves the *configured* one won, not merely that resolution ran.
    #[test]
    fn file_edit_configured_setting_wins_over_environment() {
        let dir = tempfile::tempdir().expect("tempdir");
        let left_os = dir.path().join("left");
        let right_os = dir.path().join("right");
        std::fs::create_dir(&left_os).expect("left");
        std::fs::create_dir(&right_os).expect("right");
        std::fs::write(left_os.join("notes.txt"), b"edit-me").expect("seed");

        let provider = Arc::new(LocalProvider::new(dir.path().to_path_buf()));
        let provider_dyn = Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), provider_dyn);

        let mut ws = Workspace::new(table, vp("/left"), vp("/right")).expect("workspace");
        wait_listing(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        wait_listing(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );

        let settings_dir = tempfile::tempdir().expect("settings dir");
        let settings_store = crate::SettingsStore::at(settings_dir.path().join("settings.toml"));
        let settings = crate::Settings {
            tools: crate::ToolsSettings {
                editor: "/opt/configured-ed".to_owned(),
                editor_rules: Vec::new(),
            },
            ..Default::default()
        };
        settings_store.save(&settings).expect("seed settings");
        ws.set_settings_store(settings_store);

        let fake = Arc::new(FakeEditor::new());
        ws.set_editor_launcher(Arc::clone(&fake) as Arc<dyn EditorLauncher>);
        let registry = build_registry().expect("registry");
        let expected_os = provider
            .to_os_path(&vp("/left/notes.txt"))
            .expect("local OS path");

        with_editor_env(
            Some("/usr/bin/visual-ed"),
            Some("/usr/bin/editor-ed"),
            || {
                registry
                    .dispatch(&mut ws, "file.edit", json!({ "path": "/left/notes.txt" }))
                    .expect("file.edit on local file");
            },
        );

        assert_eq!(
            fake.launched(),
            vec![invocation(
                "/opt/configured-ed",
                vec![expected_os.into_os_string()],
            )],
            "the configured tools.editor setting must win over VISUAL and EDITOR"
        );
    }

    /// An empty configured setting (attached store, `tools.editor` at its
    /// default) falls through to the environment rather than failing or
    /// being treated as a configured-but-blank program.
    #[test]
    fn file_edit_empty_configured_setting_falls_through_to_environment() {
        let dir = tempfile::tempdir().expect("tempdir");
        let left_os = dir.path().join("left");
        let right_os = dir.path().join("right");
        std::fs::create_dir(&left_os).expect("left");
        std::fs::create_dir(&right_os).expect("right");
        std::fs::write(left_os.join("notes.txt"), b"edit-me").expect("seed");

        let provider = Arc::new(LocalProvider::new(dir.path().to_path_buf()));
        let provider_dyn = Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), provider_dyn);

        let mut ws = Workspace::new(table, vp("/left"), vp("/right")).expect("workspace");
        wait_listing(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        wait_listing(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );

        let settings_dir = tempfile::tempdir().expect("settings dir");
        let settings_store = crate::SettingsStore::at(settings_dir.path().join("settings.toml"));
        // Default settings: tools.editor == "" — an attached store with
        // nothing configured, not the absence of a store.
        settings_store
            .save(&crate::Settings::default())
            .expect("seed settings");
        ws.set_settings_store(settings_store);

        let fake = Arc::new(FakeEditor::new());
        ws.set_editor_launcher(Arc::clone(&fake) as Arc<dyn EditorLauncher>);
        let registry = build_registry().expect("registry");
        let expected_os = provider
            .to_os_path(&vp("/left/notes.txt"))
            .expect("local OS path");

        with_editor_env(
            Some("/usr/bin/visual-ed"),
            Some("/usr/bin/editor-ed"),
            || {
                registry
                    .dispatch(&mut ws, "file.edit", json!({ "path": "/left/notes.txt" }))
                    .expect("file.edit on local file");
            },
        );

        assert_eq!(
            fake.launched(),
            vec![invocation(
                "/usr/bin/visual-ed",
                vec![expected_os.into_os_string()],
            )],
            "an empty configured setting must fall through to VISUAL"
        );
    }

    /// Empty VISUAL falls through to EDITOR before the host fallback.
    #[test]
    fn file_edit_editor_is_used_when_visual_is_empty() {
        let dir = tempfile::tempdir().expect("tempdir");
        let left_os = dir.path().join("left");
        let right_os = dir.path().join("right");
        std::fs::create_dir(&left_os).expect("left");
        std::fs::create_dir(&right_os).expect("right");
        std::fs::write(left_os.join("notes.txt"), b"edit-me").expect("seed");

        let provider = Arc::new(LocalProvider::new(dir.path().to_path_buf()));
        let provider_dyn = Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), provider_dyn);

        let mut ws = Workspace::new(table, vp("/left"), vp("/right")).expect("workspace");
        wait_listing(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        wait_listing(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );

        let fake = Arc::new(FakeEditor::new());
        ws.set_editor_launcher(Arc::clone(&fake) as Arc<dyn EditorLauncher>);
        let registry = build_registry().expect("registry");
        let expected_os = provider
            .to_os_path(&vp("/left/notes.txt"))
            .expect("local OS path");

        with_editor_env(Some(""), Some("/usr/bin/editor-ed"), || {
            registry
                .dispatch(&mut ws, "file.edit", json!({ "path": "/left/notes.txt" }))
                .expect("file.edit on local file");
        });

        assert_eq!(
            fake.launched(),
            vec![invocation(
                "/usr/bin/editor-ed",
                vec![expected_os.into_os_string()],
            )],
            "empty VISUAL must fall through to EDITOR"
        );
    }

    /// Omitted path uses the active cursor file.
    #[test]
    fn file_edit_without_path_uses_cursor_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let left_os = dir.path().join("left");
        let right_os = dir.path().join("right");
        std::fs::create_dir(&left_os).expect("left");
        std::fs::create_dir(&right_os).expect("right");
        std::fs::write(left_os.join("cursor.txt"), b"c").expect("seed");
        std::fs::write(left_os.join("other.txt"), b"o").expect("seed");

        let provider = Arc::new(LocalProvider::new(dir.path().to_path_buf()));
        let provider_dyn = Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), provider_dyn);

        let mut ws = Workspace::new(table, vp("/left"), vp("/right")).expect("workspace");
        wait_listing(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        wait_listing(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        set_cursor_named(&mut ws, "cursor.txt");

        let fake = Arc::new(FakeEditor::new());
        ws.set_editor_launcher(Arc::clone(&fake) as Arc<dyn EditorLauncher>);
        let registry = build_registry().expect("registry");
        let expected_os = provider
            .to_os_path(&vp("/left/cursor.txt"))
            .expect("local OS path");

        with_editor_env(None, Some("/bin/ed"), || {
            registry
                .dispatch(&mut ws, "file.edit", json!({}))
                .expect("file.edit from cursor");
        });

        assert_eq!(
            fake.launched(),
            vec![invocation("/bin/ed", vec![expected_os.into_os_string()],)]
        );
    }

    /// Directories are refused without spawning.
    #[test]
    fn file_edit_refuses_directory() {
        let dir = tempfile::tempdir().expect("tempdir");
        let left_os = dir.path().join("left");
        let right_os = dir.path().join("right");
        std::fs::create_dir(&left_os).expect("left");
        std::fs::create_dir(&right_os).expect("right");
        std::fs::create_dir(left_os.join("docs")).expect("docs");

        let provider = Arc::new(LocalProvider::new(dir.path().to_path_buf()));
        let provider_dyn = Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), provider_dyn);

        let mut ws = Workspace::new(table, vp("/left"), vp("/right")).expect("workspace");
        wait_listing(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        wait_listing(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );

        let fake = Arc::new(FakeEditor::new());
        ws.set_editor_launcher(Arc::clone(&fake) as Arc<dyn EditorLauncher>);
        let registry = build_registry().expect("registry");

        let err = with_editor_env(None, Some("/bin/ed"), || {
            registry
                .dispatch(&mut ws, "file.edit", json!({ "path": "/left/docs" }))
                .expect_err("directory must be refused")
        });
        assert!(
            matches!(err, CoreError::Vfs(VfsError::IsADirectory { .. })),
            "got {err:?}"
        );
        assert!(fake.launched().is_empty());
    }

    /// Empty overrides use the supported host platform's typed command.
    #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
    #[test]
    fn file_edit_empty_overrides_use_host_platform_fallback() {
        let dir = tempfile::tempdir().expect("tempdir");
        let left_os = dir.path().join("left");
        let right_os = dir.path().join("right");
        std::fs::create_dir(&left_os).expect("left");
        std::fs::create_dir(&right_os).expect("right");
        std::fs::write(left_os.join("notes.txt"), b"x").expect("seed");

        let provider = Arc::new(LocalProvider::new(dir.path().to_path_buf()));
        let provider_dyn = Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), provider_dyn);

        let mut ws = Workspace::new(table, vp("/left"), vp("/right")).expect("workspace");
        wait_listing(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        wait_listing(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );

        let settings_dir = tempfile::tempdir().expect("settings dir");
        let settings_store = crate::SettingsStore::at(settings_dir.path().join("settings.toml"));
        settings_store
            .save(&crate::Settings::default())
            .expect("seed empty editor setting");
        ws.set_settings_store(settings_store);

        let fake = Arc::new(FakeEditor::new());
        ws.set_editor_launcher(Arc::clone(&fake) as Arc<dyn EditorLauncher>);
        let registry = build_registry().expect("registry");

        with_editor_env(Some(""), Some(""), || {
            registry
                .dispatch(&mut ws, "file.edit", json!({ "path": "/left/notes.txt" }))
                .expect("supported host must resolve its platform editor")
        });

        let expected_os = provider
            .to_os_path(&vp("/left/notes.txt"))
            .expect("local OS path");
        assert_eq!(
            fake.launched(),
            vec![host_fallback_invocation(&expected_os)],
            "the host fallback must preserve fixed arguments and append the file last"
        );
    }

    /// A selected configured program's typed refusal is final: no fallback retry.
    #[test]
    fn file_edit_configured_launch_refusal_is_final() {
        let dir = tempfile::tempdir().expect("tempdir");
        let left_os = dir.path().join("left");
        let right_os = dir.path().join("right");
        std::fs::create_dir(&left_os).expect("left");
        std::fs::create_dir(&right_os).expect("right");
        std::fs::write(left_os.join("notes.txt"), b"edit-me").expect("seed");

        let provider = Arc::new(LocalProvider::new(dir.path().to_path_buf()));
        let provider_dyn = Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), provider_dyn);

        let mut ws = Workspace::new(table, vp("/left"), vp("/right")).expect("workspace");
        wait_listing(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        wait_listing(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );

        let settings_dir = tempfile::tempdir().expect("settings dir");
        let settings_store = crate::SettingsStore::at(settings_dir.path().join("settings.toml"));
        let settings = crate::Settings {
            tools: crate::ToolsSettings {
                editor: "/opt/refused-configured-ed".to_owned(),
                editor_rules: Vec::new(),
            },
            ..Default::default()
        };
        settings_store.save(&settings).expect("seed settings");
        ws.set_settings_store(settings_store);

        let refusing = Arc::new(RefusingEditor::default());
        ws.set_editor_launcher(Arc::clone(&refusing) as Arc<dyn EditorLauncher>);
        let registry = build_registry().expect("registry");
        let expected_os = provider
            .to_os_path(&vp("/left/notes.txt"))
            .expect("local OS path");

        let err = with_editor_env(
            Some("/usr/bin/unused-visual-ed"),
            Some("/usr/bin/unused-editor-ed"),
            || {
                registry
                    .dispatch(&mut ws, "file.edit", json!({ "path": "/left/notes.txt" }))
                    .expect_err("configured launcher refusal must remain final")
            },
        );

        assert!(
            matches!(err, CoreError::EditorLaunch { .. }),
            "launcher refusal must remain a typed core launch error, got {err:?}"
        );
        assert_eq!(
            refusing.attempts(),
            vec![invocation(
                "/opt/refused-configured-ed",
                vec![expected_os.into_os_string()],
            )],
            "the selected configured editor must be attempted exactly once"
        );
    }

    /// A selected environment program's typed refusal is final: no fallback retry.
    #[test]
    fn file_edit_environment_launch_refusal_is_final() {
        let dir = tempfile::tempdir().expect("tempdir");
        let left_os = dir.path().join("left");
        let right_os = dir.path().join("right");
        std::fs::create_dir(&left_os).expect("left");
        std::fs::create_dir(&right_os).expect("right");
        std::fs::write(left_os.join("notes.txt"), b"edit-me").expect("seed");

        let provider = Arc::new(LocalProvider::new(dir.path().to_path_buf()));
        let provider_dyn = Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), provider_dyn);

        let mut ws = Workspace::new(table, vp("/left"), vp("/right")).expect("workspace");
        wait_listing(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        wait_listing(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );

        let refusing = Arc::new(RefusingEditor::default());
        ws.set_editor_launcher(Arc::clone(&refusing) as Arc<dyn EditorLauncher>);
        let registry = build_registry().expect("registry");
        let expected_os = provider
            .to_os_path(&vp("/left/notes.txt"))
            .expect("local OS path");

        let err = with_editor_env(Some("/usr/bin/refused-visual-ed"), None, || {
            registry
                .dispatch(&mut ws, "file.edit", json!({ "path": "/left/notes.txt" }))
                .expect_err("environment launcher refusal must remain final")
        });

        assert!(
            matches!(err, CoreError::EditorLaunch { .. }),
            "launcher refusal must remain a typed core launch error, got {err:?}"
        );
        assert_eq!(
            refusing.attempts(),
            vec![invocation(
                "/usr/bin/refused-visual-ed",
                vec![expected_os.into_os_string()],
            )],
            "the selected environment editor must be attempted exactly once"
        );
    }

    #[test]
    fn file_edit_matches_extension_rule_before_default_and_explicit_override_wins() {
        let dir = tempfile::tempdir().expect("tempdir");
        let left_os = dir.path().join("left");
        let right_os = dir.path().join("right");
        std::fs::create_dir(&left_os).expect("left");
        std::fs::create_dir(&right_os).expect("right");
        std::fs::write(left_os.join("main.RS"), b"fn main() {}").expect("seed rs");
        std::fs::write(left_os.join("notes.txt"), b"hi").expect("seed txt");

        let provider = Arc::new(LocalProvider::new(dir.path().to_path_buf()));
        let provider_dyn = Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), provider_dyn);

        let mut ws = Workspace::new(table, vp("/left"), vp("/right")).expect("workspace");
        wait_listing(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        wait_listing(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );

        let settings_dir = tempfile::tempdir().expect("settings dir");
        let settings_store = crate::SettingsStore::at(settings_dir.path().join("settings.toml"));
        let settings = crate::Settings {
            tools: crate::ToolsSettings {
                editor: "/opt/default-ed".to_owned(),
                editor_rules: vec![crate::EditorRule {
                    extensions: vec!["rs".to_owned(), "toml".to_owned()],
                    editor: "/opt/rust-ed --reuse-window".to_owned(),
                }],
            },
            ..Default::default()
        };
        settings_store.save(&settings).expect("seed settings");
        ws.set_settings_store(settings_store);

        let fake = Arc::new(FakeEditor::new());
        ws.set_editor_launcher(Arc::clone(&fake) as Arc<dyn EditorLauncher>);
        let registry = build_registry().expect("registry");

        let rs_os = provider
            .to_os_path(&vp("/left/main.RS"))
            .expect("rs OS path");
        let txt_os = provider
            .to_os_path(&vp("/left/notes.txt"))
            .expect("txt OS path");

        // Case-insensitive rule match with fixed flags
        registry
            .dispatch(&mut ws, "file.edit", json!({ "path": "/left/main.RS" }))
            .expect("rule match");
        // Unmatched extension falls back to tools.editor
        registry
            .dispatch(&mut ws, "file.edit", json!({ "path": "/left/notes.txt" }))
            .expect("default fallback");
        // Explicit editor override wins over matching extension rule
        registry
            .dispatch(
                &mut ws,
                "file.edit",
                json!({ "path": "/left/main.RS", "editor": "/opt/explicit-ed --goto" }),
            )
            .expect("explicit override");

        assert_eq!(
            fake.launched(),
            vec![
                invocation(
                    "/opt/rust-ed",
                    vec![
                        OsString::from("--reuse-window"),
                        rs_os.clone().into_os_string()
                    ],
                ),
                invocation("/opt/default-ed", vec![txt_os.into_os_string()]),
                invocation(
                    "/opt/explicit-ed",
                    vec![OsString::from("--goto"), rs_os.into_os_string()],
                ),
            ]
        );
    }

    #[test]
    fn settings_editor_rules_normalize_and_validate() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = crate::SettingsStore::at(dir.path().join("settings.toml"));
        let validated = crate::settings::validate_editor_rules(&[helm_api::EditorRuleSnapshot {
            extensions: vec!["*.RS".into(), ".Md".into(), "rs".into()],
            editor: "code --reuse-window".into(),
        }])
        .expect("rules must normalize");
        assert_eq!(validated.len(), 1);
        assert_eq!(validated[0].extensions, vec!["rs", "md"]);

        let settings = crate::Settings {
            tools: crate::ToolsSettings {
                editor: "notepad.exe".into(),
                editor_rules: validated,
            },
            ..Default::default()
        };
        store.save(&settings).expect("save");
        let reloaded = store.load().expect("reload");
        assert_eq!(reloaded.tools, settings.tools);

        // Reject shell operators in rules and default editor
        assert!(crate::settings::validate_editor_setting("vim;rm").is_err());
        assert!(
            crate::settings::validate_editor_rules(&[helm_api::EditorRuleSnapshot {
                extensions: vec!["rs".into()],
                editor: "code | sh".into(),
            }])
            .is_err()
        );
        assert!(
            crate::settings::validate_editor_rules(&[helm_api::EditorRuleSnapshot {
                extensions: vec![],
                editor: "code".into(),
            }])
            .is_err()
        );
    }
}
