//! Open local paths and validated SMB URLs with the OS default handler.

use std::sync::Arc;

use helm_platform::opener::{OpenerError, OsSystemOpener, SystemOpener};
use helm_platform::smb_mount::plan_smb_mount;
use helm_vfs::{VPath, VfsError};

use crate::error::{CoreError, Result};

use super::Workspace;

impl Workspace {
    /// Replace the system opener (tests inject [`helm_platform::opener::FakeOpener`]).
    pub fn set_system_opener(&mut self, opener: Arc<dyn SystemOpener>) {
        self.system_opener = opener;
    }

    /// Borrow the workspace system opener.
    pub fn system_opener(&self) -> &dyn SystemOpener {
        self.system_opener.as_ref()
    }

    /// `file.open_system`: hand `path` (or the active cursor file) to the OS
    /// default handler, detached.
    ///
    /// Requires a local OS path via [`helm_vfs::VfsProvider::to_os_path`].
    /// Non-OS-mapped paths (remote/archive/`FakeVfs`) are refused without
    /// spawning. Does not wait for the opener process to exit.
    pub fn open_system(&mut self, path: Option<VPath>) -> Result<()> {
        let path = match path {
            Some(p) => p,
            None => self.cursor_path()?,
        };

        let provider = self.vfs_provider();
        // Confirm the target exists before spawning anything — the same
        // typed-error discipline `edit_file` uses (a nonexistent path fails
        // as a Vfs error, not a silent no-op opener launch).
        provider.metadata(&path)?;

        let os_path = match provider.to_os_path(&path) {
            Ok(p) => p,
            Err(VfsError::Unsupported { .. }) => {
                return Err(CoreError::SystemOpenPathUnsupported {
                    path: path.display(),
                });
            }
            Err(err) => return Err(err.into()),
        };

        self.system_opener
            .open(&os_path)
            .map_err(map_open_system_launch)
    }

    /// Validate an SMB endpoint and hand its canonical URL to the OS.
    ///
    /// The command accepts only `host` and `share`; the trusted platform
    /// planner constructs the URL here immediately before it is opened.
    pub fn open_smb_assist(&mut self, host: &str, share: &str) -> Result<()> {
        let plan = plan_smb_mount(host, share).map_err(|err| CoreError::InvalidArguments {
            id: "locations.open_smb_assist".to_owned(),
            message: err.to_string(),
        })?;
        self.system_opener
            .open_url(&plan.url)
            .map_err(map_open_system_launch)
    }
}

fn map_open_system_launch(err: OpenerError) -> CoreError {
    CoreError::SystemOpenLaunch {
        reason: err.to_string(),
    }
}

/// Default production opener for new workspaces.
pub(super) fn default_system_opener() -> Arc<dyn SystemOpener> {
    Arc::new(OsSystemOpener::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::PaneSide;
    use crate::workspace::commands::build_registry;
    use helm_platform::opener::FakeOpener;
    use helm_testkit::FakeVfs;
    use helm_vfs::{LocalProvider, MountTable, VfsProvider};
    use serde_json::json;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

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

    /// FakeVfs has no `to_os_path` — `file.open_system` must refuse with an
    /// action hint and must not call the opener.
    #[test]
    fn open_system_refuses_unsupported_os_path_with_action_hint() {
        let vfs = FakeVfs::builder()
            .dir("/")
            .file_with_content("/report.pdf", "not-a-real-pdf")
            .build();
        let mut ws = workspace(vfs, "/", "/");
        let fake = Arc::new(FakeOpener::new());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);
        let registry = build_registry().expect("registry");

        let err = registry
            .dispatch(
                &mut ws,
                "file.open_system",
                json!({ "path": "/report.pdf" }),
            )
            .expect_err("FakeVfs cannot map OS paths");

        match &err {
            CoreError::SystemOpenPathUnsupported { path } => {
                assert_eq!(path, "/report.pdf");
            }
            other => panic!("expected SystemOpenPathUnsupported, got {other:?}"),
        }
        let api: helm_api::ApiError = err.into();
        let action = api.action.as_deref().unwrap_or("");
        assert!(
            action.to_lowercase().contains("local") || action.to_lowercase().contains("copy"),
            "action hint must suggest local path / copy out, got: {action:?}"
        );
        assert!(
            fake.opened().is_empty(),
            "unsupported path must not spawn the system opener"
        );
    }

    /// LocalProvider + FakeOpener: successful open records the OS path.
    #[test]
    fn open_system_opens_local_file_via_fake_opener() {
        let dir = tempfile::tempdir().expect("tempdir");
        let left_os = dir.path().join("left");
        let right_os = dir.path().join("right");
        std::fs::create_dir(&left_os).expect("left");
        std::fs::create_dir(&right_os).expect("right");
        std::fs::write(left_os.join("report.pdf"), b"%PDF-1.4").expect("seed");

        let provider = Arc::new(LocalProvider::new(dir.path().to_path_buf()));
        let provider_dyn = Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), provider_dyn);

        let mut ws = Workspace::new(table, vp("/left"), vp("/right")).expect("workspace");
        wait_listing(ws.column(PaneSide::Left).active().session());
        wait_listing(ws.column(PaneSide::Right).active().session());

        let fake = Arc::new(FakeOpener::new());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);
        let registry = build_registry().expect("registry");
        let expected_os = provider
            .to_os_path(&vp("/left/report.pdf"))
            .expect("local OS path");

        registry
            .dispatch(
                &mut ws,
                "file.open_system",
                json!({ "path": "/left/report.pdf" }),
            )
            .expect("file.open_system on local file");

        assert_eq!(
            fake.opened(),
            vec![expected_os],
            "FakeOpener must record the OS path"
        );
    }

    /// Omitted path uses the active cursor file.
    #[test]
    fn open_system_without_path_uses_cursor_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let left_os = dir.path().join("left");
        let right_os = dir.path().join("right");
        std::fs::create_dir(&left_os).expect("left");
        std::fs::create_dir(&right_os).expect("right");
        std::fs::write(left_os.join("cursor.pdf"), b"c").expect("seed");
        std::fs::write(left_os.join("other.pdf"), b"o").expect("seed");

        let provider = Arc::new(LocalProvider::new(dir.path().to_path_buf()));
        let provider_dyn = Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), provider_dyn);

        let mut ws = Workspace::new(table, vp("/left"), vp("/right")).expect("workspace");
        wait_listing(ws.column(PaneSide::Left).active().session());
        wait_listing(ws.column(PaneSide::Right).active().session());
        set_cursor_named(&mut ws, "cursor.pdf");

        let fake = Arc::new(FakeOpener::new());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);
        let registry = build_registry().expect("registry");
        let expected_os = provider
            .to_os_path(&vp("/left/cursor.pdf"))
            .expect("local OS path");

        registry
            .dispatch(&mut ws, "file.open_system", json!({}))
            .expect("file.open_system from cursor");

        assert_eq!(fake.opened(), vec![expected_os]);
    }

    /// A missing path fails as a typed Vfs error and spawns nothing.
    #[test]
    fn open_system_missing_path_is_typed_failure_without_spawn() {
        let dir = tempfile::tempdir().expect("tempdir");
        let left_os = dir.path().join("left");
        let right_os = dir.path().join("right");
        std::fs::create_dir(&left_os).expect("left");
        std::fs::create_dir(&right_os).expect("right");

        let provider = Arc::new(LocalProvider::new(dir.path().to_path_buf()));
        let provider_dyn = Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), provider_dyn);

        let mut ws = Workspace::new(table, vp("/left"), vp("/right")).expect("workspace");
        wait_listing(ws.column(PaneSide::Left).active().session());
        wait_listing(ws.column(PaneSide::Right).active().session());

        let fake = Arc::new(FakeOpener::new());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);
        let registry = build_registry().expect("registry");

        let err = registry
            .dispatch(
                &mut ws,
                "file.open_system",
                json!({ "path": "/left/does-not-exist.pdf" }),
            )
            .expect_err("missing path must fail");
        assert!(
            matches!(err, CoreError::Vfs(_)),
            "expected a typed Vfs error, got {err:?}"
        );
        assert!(fake.opened().is_empty());
    }

    /// The system-opener launch failure surfaces as a typed error, not a
    /// silent success.
    #[test]
    fn open_system_launch_failure_is_typed() {
        let dir = tempfile::tempdir().expect("tempdir");
        let left_os = dir.path().join("left");
        let right_os = dir.path().join("right");
        std::fs::create_dir(&left_os).expect("left");
        std::fs::create_dir(&right_os).expect("right");
        std::fs::write(left_os.join("report.pdf"), b"%PDF-1.4").expect("seed");

        let provider = Arc::new(LocalProvider::new(dir.path().to_path_buf()));
        let provider_dyn = Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), provider_dyn);

        let mut ws = Workspace::new(table, vp("/left"), vp("/right")).expect("workspace");
        wait_listing(ws.column(PaneSide::Left).active().session());
        wait_listing(ws.column(PaneSide::Right).active().session());

        let fake = Arc::new(FakeOpener::new());
        let expected_os = provider
            .to_os_path(&vp("/left/report.pdf"))
            .expect("local OS path");
        fake.refuse_path(expected_os.clone());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);
        let registry = build_registry().expect("registry");

        let err = registry
            .dispatch(
                &mut ws,
                "file.open_system",
                json!({ "path": "/left/report.pdf" }),
            )
            .expect_err("refused launch must fail");
        assert!(
            matches!(err, CoreError::SystemOpenLaunch { .. }),
            "expected SystemOpenLaunch, got {err:?}"
        );
    }

    /// Directories are not refused — the system opener is free to present
    /// them (a file manager window), unlike an external text editor.
    #[test]
    fn open_system_accepts_directory_target() {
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

        let fake = Arc::new(FakeOpener::new());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);
        let registry = build_registry().expect("registry");
        let expected_os = provider
            .to_os_path(&vp("/left/docs"))
            .expect("local OS path");

        registry
            .dispatch(&mut ws, "file.open_system", json!({ "path": "/left/docs" }))
            .expect("directories are a valid system-open target");

        assert_eq!(fake.opened(), vec![expected_os]);
    }

    /// A path with spaces reaches the opener as one exact OS path — the
    /// core-level half of the "paths with spaces survive quoting" scenario
    /// (the platform-level half lives in `helm-platform::opener`'s own
    /// tests).
    #[test]
    fn open_system_path_with_spaces_reaches_opener_intact() {
        let dir = tempfile::tempdir().expect("tempdir");
        let left_os = dir.path().join("left");
        let right_os = dir.path().join("right");
        std::fs::create_dir(&left_os).expect("left");
        std::fs::create_dir(&right_os).expect("right");
        std::fs::write(left_os.join("my report.pdf"), b"%PDF-1.4").expect("seed");

        let provider = Arc::new(LocalProvider::new(dir.path().to_path_buf()));
        let provider_dyn = Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), provider_dyn);

        let mut ws = Workspace::new(table, vp("/left"), vp("/right")).expect("workspace");
        wait_listing(ws.column(PaneSide::Left).active().session());
        wait_listing(ws.column(PaneSide::Right).active().session());

        let fake = Arc::new(FakeOpener::new());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);
        let registry = build_registry().expect("registry");
        let expected_os = provider
            .to_os_path(&vp("/left/my report.pdf"))
            .expect("local OS path");

        registry
            .dispatch(
                &mut ws,
                "file.open_system",
                json!({ "path": "/left/my report.pdf" }),
            )
            .expect("file.open_system with a spaced path");

        let opened = fake.opened();
        assert_eq!(opened.len(), 1);
        assert_eq!(
            opened[0], expected_os,
            "the spaced path must reach the opener exactly, not split or mangled"
        );
        assert_eq!(
            PathBuf::from(&opened[0]),
            expected_os,
            "sanity: still a single PathBuf equal to the expected OS path"
        );
    }
}
