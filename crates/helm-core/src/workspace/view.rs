//! Active [`ViewerSession`] on [`Workspace`]: open / close / mode /
//! goto / window queries (Phase 6 internal viewer).

use helm_vfs::VPath;

use crate::error::{CoreError, Result};
use crate::viewer::{
    HexWindow, ImageInfo, TextWindow, ViewerMode, ViewerOpenOptions, ViewerSession,
};

use super::Workspace;

impl Workspace {
    /// Borrow the active viewer session, if any.
    pub fn viewer_session(&self) -> Option<&ViewerSession> {
        self.viewer_session.as_ref()
    }

    /// Window offset last set by [`Self::goto_view`] (defaults to 0 on open).
    pub fn viewer_offset(&self) -> u64 {
        self.viewer_offset
    }

    /// `view.open`: replace any prior session with a new one for `path`.
    ///
    /// `path` omitted → active pane cursor file ([`Self::cursor_path`]).
    /// Directories are refused by [`ViewerSession::open`].
    pub fn open_view(&mut self, path: Option<VPath>, mode: ViewerMode) -> Result<()> {
        let path = match path {
            Some(p) => p,
            None => self.cursor_path()?,
        };
        let session = ViewerSession::open(
            self.vfs_provider(),
            path,
            ViewerOpenOptions {
                mode,
                ..ViewerOpenOptions::default()
            },
        )?;
        self.viewer_session = Some(session);
        self.viewer_offset = 0;
        Ok(())
    }

    /// `view.close`: drop the active session. Error when none.
    pub fn close_view(&mut self) -> Result<()> {
        if self.viewer_session.take().is_none() {
            return Err(CoreError::NoViewerSession);
        }
        self.viewer_offset = 0;
        Ok(())
    }

    /// `view.set_mode`: switch display mode on the open session.
    pub fn set_view_mode(&mut self, mode: ViewerMode) -> Result<()> {
        let session = self
            .viewer_session
            .as_mut()
            .ok_or(CoreError::NoViewerSession)?;
        session.set_mode(mode)
    }

    /// `view.goto`: set the scripting window offset (text line / hex row index).
    pub fn goto_view(&mut self, offset: u64) -> Result<()> {
        if self.viewer_session.is_none() {
            return Err(CoreError::NoViewerSession);
        }
        self.viewer_offset = offset;
        Ok(())
    }

    /// Bounded text window over the active viewer (CLI / e2e surface).
    pub fn query_view_text_window(&mut self, offset: u64, len: u32) -> Result<TextWindow> {
        let session = self
            .viewer_session
            .as_mut()
            .ok_or(CoreError::NoViewerSession)?;
        session.query_text_window(offset, len)
    }

    /// Bounded hex window over the active viewer.
    pub fn query_view_hex_window(&mut self, offset: u64, len: u32) -> Result<HexWindow> {
        let session = self
            .viewer_session
            .as_mut()
            .ok_or(CoreError::NoViewerSession)?;
        session.query_hex_window(offset, len)
    }

    /// Image metadata (+ optional preview) for the active viewer.
    pub fn query_view_image_info(&mut self) -> Result<Option<ImageInfo>> {
        let session = self
            .viewer_session
            .as_mut()
            .ok_or(CoreError::NoViewerSession)?;
        session.image_info()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::PaneSide;
    use crate::viewer::ResolvedMode;
    use crate::workspace::commands::build_registry;
    use helm_testkit::FakeVfs;
    use helm_vfs::MountTable;
    use serde_json::json;
    use std::sync::Arc;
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

    #[test]
    fn open_with_path_activates_viewer_and_text_window() {
        let vfs = FakeVfs::builder()
            .dir("/")
            .file_with_content("/notes.txt", "hello\nworld\n")
            .build();
        let mut ws = workspace(vfs, "/", "/");
        let registry = build_registry().expect("registry");

        registry
            .dispatch(&mut ws, "view.open", json!({ "path": "/notes.txt" }))
            .expect("view.open");

        assert!(ws.viewer_session().is_some());
        assert_eq!(
            ws.viewer_session().expect("session").mode(),
            ResolvedMode::Text
        );
        let window = ws.query_view_text_window(0, 10).expect("text");
        assert_eq!(window.lines.len(), 2);
        assert_eq!(window.lines[0].text, "hello");
        assert_eq!(window.lines[1].text, "world");
    }

    #[test]
    fn open_without_path_uses_active_cursor_file() {
        let vfs = FakeVfs::builder()
            .dir("/")
            .file_with_content("/cursor.txt", "from-cursor\n")
            .file_with_content("/other.txt", "other\n")
            .build();
        let mut ws = workspace(vfs, "/", "/");
        set_cursor_named(&mut ws, "cursor.txt");
        let registry = build_registry().expect("registry");

        registry
            .dispatch(&mut ws, "view.open", json!({}))
            .expect("view.open from cursor");

        assert_eq!(
            ws.viewer_session().expect("session").path(),
            &vp("/cursor.txt")
        );
        let window = ws.query_view_text_window(0, 5).expect("text");
        assert_eq!(window.lines[0].text, "from-cursor");
    }

    #[test]
    fn open_with_null_args_matches_f3_keymap_chord() {
        let vfs = FakeVfs::builder()
            .dir("/")
            .file_with_content("/notes.txt", "f3\n")
            .build();
        let mut ws = workspace(vfs, "/", "/");
        set_cursor_named(&mut ws, "notes.txt");
        let registry = build_registry().expect("registry");

        registry
            .dispatch(&mut ws, "view.open", serde_json::Value::Null)
            .expect("F3-style null args");

        assert_eq!(
            ws.viewer_session().expect("session").path(),
            &vp("/notes.txt")
        );
    }

    #[test]
    fn open_directory_is_refused() {
        let vfs = FakeVfs::builder().dir("/").dir("/docs").build();
        let mut ws = workspace(vfs, "/", "/");
        let registry = build_registry().expect("registry");

        let err = registry
            .dispatch(&mut ws, "view.open", json!({ "path": "/docs" }))
            .expect_err("directory");
        assert!(
            matches!(err, CoreError::Vfs(helm_vfs::VfsError::IsADirectory { .. })),
            "got {err:?}"
        );
        assert!(ws.viewer_session().is_none());
    }

    #[test]
    fn close_clears_session_and_queries_fail() {
        let vfs = FakeVfs::builder()
            .dir("/")
            .file_with_content("/a.txt", "x\n")
            .build();
        let mut ws = workspace(vfs, "/", "/");
        let registry = build_registry().expect("registry");

        registry
            .dispatch(&mut ws, "view.open", json!({ "path": "/a.txt" }))
            .expect("open");
        registry
            .dispatch(&mut ws, "view.close", json!(null))
            .expect("close");

        assert!(ws.viewer_session().is_none());
        let err = ws.query_view_text_window(0, 1).expect_err("no session");
        assert!(matches!(err, CoreError::NoViewerSession));
    }

    #[test]
    fn set_mode_to_hex_then_hex_window() {
        let vfs = FakeVfs::builder()
            .dir("/")
            .file_with_content("/bin.dat", b"ABC".as_slice())
            .build();
        let mut ws = workspace(vfs, "/", "/");
        let registry = build_registry().expect("registry");

        registry
            .dispatch(&mut ws, "view.open", json!({ "path": "/bin.dat" }))
            .expect("open");
        registry
            .dispatch(&mut ws, "view.set_mode", json!({ "mode": "hex" }))
            .expect("set_mode");

        assert_eq!(
            ws.viewer_session().expect("session").mode(),
            ResolvedMode::Hex
        );
        let window = ws.query_view_hex_window(0, 1).expect("hex");
        assert_eq!(window.rows.len(), 1);
        assert!(window.rows[0].ascii.contains('A'));
    }

    #[test]
    fn goto_and_window_paging() {
        let body = (0..20)
            .map(|i| format!("line{i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let vfs = FakeVfs::builder()
            .dir("/")
            .file_with_content("/many.txt", body)
            .build();
        let mut ws = workspace(vfs, "/", "/");
        let registry = build_registry().expect("registry");

        registry
            .dispatch(&mut ws, "view.open", json!({ "path": "/many.txt" }))
            .expect("open");

        let page0 = ws.query_view_text_window(0, 5).expect("page0");
        assert_eq!(page0.lines.len(), 5);
        assert_eq!(page0.lines[0].text, "line0");
        assert_eq!(page0.lines[4].text, "line4");

        registry
            .dispatch(&mut ws, "view.goto", json!({ "offset": 5 }))
            .expect("goto");
        assert_eq!(ws.viewer_offset(), 5);

        let page1 = ws
            .query_view_text_window(ws.viewer_offset(), 5)
            .expect("page1");
        assert_eq!(page1.lines.len(), 5);
        assert_eq!(page1.lines[0].text, "line5");
        assert_eq!(page1.lines[4].text, "line9");
    }

    #[test]
    fn close_set_mode_goto_without_session_are_typed_errors() {
        let vfs = FakeVfs::builder().dir("/").build();
        let mut ws = workspace(vfs, "/", "/");
        let registry = build_registry().expect("registry");

        for (id, args) in [
            ("view.close", json!(null)),
            ("view.set_mode", json!({ "mode": "text" })),
            ("view.goto", json!({ "offset": 0 })),
        ] {
            let err = registry
                .dispatch(&mut ws, id, args)
                .expect_err("no session");
            assert!(
                matches!(err, CoreError::NoViewerSession),
                "{id}: got {err:?}"
            );
        }
    }

    #[test]
    fn open_with_explicit_hex_mode() {
        let vfs = FakeVfs::builder()
            .dir("/")
            .file_with_content("/x.bin", b"Hi".as_slice())
            .build();
        let mut ws = workspace(vfs, "/", "/");
        let registry = build_registry().expect("registry");

        registry
            .dispatch(
                &mut ws,
                "view.open",
                json!({ "path": "/x.bin", "mode": "hex" }),
            )
            .expect("open hex");
        assert_eq!(
            ws.viewer_session().expect("session").mode(),
            ResolvedMode::Hex
        );
    }
}
