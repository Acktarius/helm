//! External editor open (`file.edit`) on [`Workspace`].

use std::sync::Arc;

use helm_platform::editor::{
    resolve_editor_program, EditorError, EditorLauncher, OsEditorLauncher,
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
        let configured_editor = self
            .settings_store()
            .and_then(|store| store.load().ok())
            .map(|settings| settings.tools.editor)
            .unwrap_or_default();
        let editor =
            resolve_editor_program(&configured_editor).map_err(map_editor_resolve)?;
        self.editor_launcher
            .launch(&editor, &os_path)
            .map_err(map_editor_launch)
    }
}

fn map_editor_resolve(err: EditorError) -> CoreError {
    match err {
        EditorError::NotConfigured { hint } => CoreError::EditorNotConfigured { hint },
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
    use helm_platform::editor::FakeEditor;
    use helm_testkit::FakeVfs;
    use helm_vfs::{LocalProvider, MountTable, VfsProvider};
    use serde_json::json;
    use std::path::PathBuf;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    /// Env mutations are process-global; serialize tests that touch them.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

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
        wait_listing(ws.column(PaneSide::Left).active().session());
        wait_listing(ws.column(PaneSide::Right).active().session());
        ws
    }

    fn set_cursor_named(ws: &mut Workspace, name: &str) {
        let side = ws.active_side();
        let tab = ws.column(side).active();
        let total = tab.session().query_window(0, u32::MAX).total;
        let mut found = None;
        for i in 0..total {
            if let Some(id) = tab.session().id_at(i) {
                if tab.session().entry(id).map(|r| r.name).as_deref() == Some(name) {
                    found = Some(id);
                    break;
                }
            }
        }
        let id = found.unwrap_or_else(|| panic!("entry `{name}` not in listing"));
        ws.column_mut(side).active_mut().set_cursor(Some(id));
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
        wait_listing(ws.column(PaneSide::Left).active().session());
        wait_listing(ws.column(PaneSide::Right).active().session());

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
            vec![(PathBuf::from("/usr/bin/visual-ed"), expected_os)],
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
        wait_listing(ws.column(PaneSide::Left).active().session());
        wait_listing(ws.column(PaneSide::Right).active().session());

        let settings_dir = tempfile::tempdir().expect("settings dir");
        let settings_store =
            crate::SettingsStore::at(settings_dir.path().join("settings.toml"));
        let settings = crate::Settings {
            tools: crate::ToolsSettings {
                editor: "/opt/configured-ed".to_owned(),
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
            vec![(PathBuf::from("/opt/configured-ed"), expected_os)],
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
        wait_listing(ws.column(PaneSide::Left).active().session());
        wait_listing(ws.column(PaneSide::Right).active().session());

        let settings_dir = tempfile::tempdir().expect("settings dir");
        let settings_store =
            crate::SettingsStore::at(settings_dir.path().join("settings.toml"));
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
            vec![(PathBuf::from("/usr/bin/visual-ed"), expected_os)],
            "an empty configured setting must fall through to VISUAL"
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
        wait_listing(ws.column(PaneSide::Left).active().session());
        wait_listing(ws.column(PaneSide::Right).active().session());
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
            vec![(PathBuf::from("/bin/ed"), expected_os)]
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
        wait_listing(ws.column(PaneSide::Left).active().session());
        wait_listing(ws.column(PaneSide::Right).active().session());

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

    /// Missing VISUAL/EDITOR → typed not-configured, no spawn.
    #[test]
    fn file_edit_missing_editor_is_typed_failure() {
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
        wait_listing(ws.column(PaneSide::Left).active().session());
        wait_listing(ws.column(PaneSide::Right).active().session());

        let fake = Arc::new(FakeEditor::new());
        ws.set_editor_launcher(Arc::clone(&fake) as Arc<dyn EditorLauncher>);
        let registry = build_registry().expect("registry");

        let err = with_editor_env(None, None, || {
            registry
                .dispatch(&mut ws, "file.edit", json!({ "path": "/left/notes.txt" }))
                .expect_err("must fail when editor unset")
        });
        match err {
            CoreError::EditorNotConfigured { hint } => {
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
            other => panic!("expected EditorNotConfigured, got {other:?}"),
        }
        assert!(fake.launched().is_empty());
    }
}
