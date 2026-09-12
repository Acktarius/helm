//! Ordered directory hotlist: named shortcuts loaded from and written to an
//! attached [`crate::HotlistStore`].

use helm_vfs::VPath;

use crate::error::{CoreError, Result};

use super::history::HistoryMode;
use super::Workspace;

/// One named hotlist shortcut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotlistEntry {
    pub name: String,
    pub path: VPath,
}

/// In-memory, insertion-ordered set of [`HotlistEntry`]s, keyed by name.
///
/// `pub(super)`-constructed only — [`super::Workspace`] owns the one
/// instance a workspace has; nothing else builds one.
#[derive(Debug, Clone, Default)]
pub struct Hotlist {
    entries: Vec<HotlistEntry>,
}

impl Hotlist {
    pub(super) fn new() -> Self {
        Self::default()
    }

    /// Add (or, if `name` already exists, overwrite) a shortcut to `path`.
    pub fn add(&mut self, name: String, path: VPath) {
        if let Some(existing) = self.entries.iter_mut().find(|e| e.name == name) {
            existing.path = path;
        } else {
            self.entries.push(HotlistEntry { name, path });
        }
    }

    /// The path stored under `name`, if any.
    pub fn get(&self, name: &str) -> Option<&VPath> {
        self.entries
            .iter()
            .find(|entry| entry.name == name)
            .map(|entry| &entry.path)
    }

    /// Every entry, in the order added (later `add`s of an existing name
    /// keep that name's original position).
    pub fn entries(&self) -> &[HotlistEntry] {
        &self.entries
    }
}

/// Default label `hotlist.add` uses for the active tab's path: its last
/// path segment, or the display of the path itself when it has none (the
/// mount root).
pub(super) fn default_label(path: &VPath) -> String {
    match path.segments().last() {
        Some(name) => name.display(),
        None => path.display(),
    }
}

impl Workspace {
    /// Load and attach a durable hotlist store.
    ///
    /// Loading happens before either live field is replaced. A malformed or
    /// unreadable replacement therefore leaves both the current entries and
    /// the previously attached store untouched.
    pub fn attach_hotlist_store(&mut self, store: crate::HotlistStore) -> Result<()> {
        let loaded = store.load().map_err(CoreError::from)?;
        self.hotlist = loaded;
        self.hotlist_store = Some(store);
        Ok(())
    }

    /// The durable hotlist store currently attached to this workspace.
    pub fn hotlist_store(&self) -> Option<&crate::HotlistStore> {
        self.hotlist_store.as_ref()
    }

    /// `hotlist.add`: add the active side's active tab's path to the
    /// hotlist, labeled with its last path segment (see [`default_label`]
    /// — `hotlist.add` takes no arguments, so there is no explicit label to
    /// use instead). Adding under a name that's already present overwrites
    /// it (see [`Hotlist::add`]). The store reloads before applying the
    /// upsert, and live state changes only after the atomic write succeeds.
    ///
    /// # Errors
    /// A typed hotlist I/O error when no store is attached, or the attached
    /// store's typed load/save error. In every error case the live hotlist is
    /// unchanged.
    pub fn hotlist_add(&mut self) -> Result<()> {
        let side = self.active_side();
        let path = self.column(side).active().file()?.path().clone();
        let label = default_label(&path);
        let store = self.hotlist_store.as_ref().ok_or_else(|| {
            CoreError::from(crate::HotlistError::Io {
                path: "<hotlist store>".to_owned(),
                reason: "no hotlist store configured".to_owned(),
            })
        })?;
        let saved = store.upsert(label, path).map_err(CoreError::from)?;
        self.hotlist = saved;
        Ok(())
    }

    /// `hotlist.go`: navigate the active side's active tab to the hotlist
    /// entry named `name`.
    ///
    /// # Errors
    /// [`CoreError::UnknownHotlistEntry`] if no entry is stored under
    /// `name`. Whatever [`Self::navigate`] (via [`super::navigation`])
    /// returns if the stored path itself no longer resolves.
    pub fn hotlist_go(&mut self, name: &str) -> Result<()> {
        let target = self
            .hotlist
            .get(name)
            .cloned()
            .ok_or_else(|| CoreError::UnknownHotlistEntry(name.to_owned()))?;
        let side = self.active_side();
        let index = self.column(side).active_index();
        self.navigate_tab(side, index, target, HistoryMode::Push)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::PaneSide;

    fn vp(s: &str) -> VPath {
        VPath::parse(s).expect("valid test path")
    }

    #[test]
    fn a_fresh_hotlist_is_empty() {
        let hotlist = Hotlist::new();
        assert!(hotlist.entries().is_empty());
        assert_eq!(hotlist.get("anything"), None);
    }

    #[test]
    fn add_then_get_round_trips() {
        let mut hotlist = Hotlist::new();
        hotlist.add("projects".to_owned(), vp("/home/me/projects"));
        assert_eq!(hotlist.get("projects"), Some(&vp("/home/me/projects")));
        assert_eq!(hotlist.entries().len(), 1);
    }

    #[test]
    fn adding_the_same_name_again_overwrites_in_place() {
        let mut hotlist = Hotlist::new();
        hotlist.add("work".to_owned(), vp("/a"));
        hotlist.add("other".to_owned(), vp("/b"));
        hotlist.add("work".to_owned(), vp("/c"));

        assert_eq!(hotlist.get("work"), Some(&vp("/c")));
        assert_eq!(
            hotlist.entries().len(),
            2,
            "overwriting an existing name must not append a duplicate entry"
        );
        assert_eq!(
            hotlist.entries()[0].name,
            "work",
            "overwriting must keep the entry's original position"
        );
    }

    #[test]
    fn default_label_uses_the_last_segment_or_the_root_display() {
        assert_eq!(default_label(&vp("/home/me/projects")), "projects");
        assert_eq!(default_label(&VPath::from_segments(Vec::new())), "/");
    }

    fn test_mounts(vfs: helm_testkit::FakeVfs) -> helm_vfs::MountTable {
        let mut table = helm_vfs::MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), std::sync::Arc::new(vfs));
        table
    }

    fn wait_complete(session: &crate::session::ListingSession) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !session.is_complete() && std::time::Instant::now() < deadline {
            std::thread::yield_now();
        }
        assert!(session.is_complete(), "enumeration never completed");
    }

    fn workspace(vfs: helm_testkit::FakeVfs, left: &str, right: &str) -> Workspace {
        let ws =
            Workspace::new(test_mounts(vfs), vp(left), vp(right)).expect("workspace must open");
        wait_complete(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        wait_complete(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        ws
    }

    fn attach_temp_store(ws: &mut Workspace) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("temp hotlist dir");
        ws.attach_hotlist_store(crate::HotlistStore::at(dir.path().join("hotlist.toml")))
            .expect("attach empty hotlist store");
        dir
    }

    /// workspace-session spec scenario: activating a hotlist entry pointing
    /// at `/a/b` navigates the active tab there.
    #[test]
    fn hotlist_add_then_go_navigates_the_active_tab() {
        let vfs = helm_testkit::FakeVfs::builder()
            .dir("/a")
            .dir("/a/b")
            .build();
        let mut ws = workspace(vfs, "/a/b", "/a");
        let _hotlist_dir = attach_temp_store(&mut ws);

        ws.hotlist_add().expect("hotlist add must succeed");
        assert_eq!(
            ws.hotlist()
                .entries()
                .iter()
                .map(|e| e.name.as_str())
                .collect::<Vec<_>>(),
            vec!["b"]
        );

        // Move the active tab elsewhere, then use the hotlist to return.
        ws.navigate(PaneSide::Left, vp("/a"))
            .expect("navigate away");
        assert_eq!(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp("/a")
        );

        ws.hotlist_go("b").expect("hotlist go must succeed");
        assert_eq!(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp("/a/b")
        );
    }

    #[test]
    fn hotlist_go_on_an_unknown_name_is_a_typed_error() {
        let vfs = helm_testkit::FakeVfs::builder().dir("/a").build();
        let mut ws = workspace(vfs, "/a", "/a");

        let err = ws
            .hotlist_go("nope")
            .expect_err("unknown entry must be rejected");
        assert!(matches!(err, CoreError::UnknownHotlistEntry(name) if name == "nope"));
        assert_eq!(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp("/a")
        );
    }
}
