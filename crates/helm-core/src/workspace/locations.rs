//! Locations registry backed by the workspace's [`DriveCache`].
//!
//! `locations.list` / `locations.open` are the product path for Alt+F1/F2
//! drive selection (frontends render the menu from the list). See
//! `commands` module docs for how that relates to `panel.drive_menu`.

use helm_platform::drives::DriveCache;
use helm_vfs::VPath;

use crate::command::PaneSide;
use crate::error::{CoreError, Result};
use crate::locations::{locations_from_snapshot, Location};

use super::history::HistoryMode;
use super::Workspace;

impl Workspace {
    /// List browsable locations from the drive cache.
    ///
    /// When `refresh` is true, re-probes the platform before mapping;
    /// otherwise reuses the cached snapshot (probing on first access).
    pub fn list_locations(&self, refresh: bool) -> Vec<Location> {
        let snapshot = if refresh {
            self.drives.refresh()
        } else {
            self.drives.read()
        };
        locations_from_snapshot(&snapshot)
    }

    /// Navigate `pane`'s active tab to the Location named by `id`.
    ///
    /// # Errors
    /// [`CoreError::UnknownLocation`] when `id` is not in the current
    /// registry (pane path unchanged). Whatever navigation returns if the
    /// root path itself cannot be opened.
    pub fn open_location(&mut self, id: &str, pane: PaneSide) -> Result<()> {
        let location = self
            .list_locations(false)
            .into_iter()
            .find(|loc| loc.id == id)
            .ok_or_else(|| CoreError::UnknownLocation(id.to_owned()))?;
        let target = VPath::from_os_path(&location.root).map_err(CoreError::Path)?;
        let index = self.column(pane).active_index();
        self.navigate_tab(pane, index, target, HistoryMode::Push)
    }

    /// Borrow the workspace drive cache (tests / injectors).
    pub fn drives(&self) -> &DriveCache {
        &self.drives
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::PaneSide;
    use crate::error::CoreError;
    use crate::locations::LocationKind;
    use crate::workspace::commands::build_registry;
    use helm_platform::drives::{DriveEntry, DriveProbe, DriveSnapshot, VolumeKind};
    use helm_testkit::FakeVfs;
    use helm_vfs::MountTable;
    use serde_json::json;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    fn vp(s: &str) -> VPath {
        VPath::parse(s).expect("valid test path")
    }

    fn mounts(vfs: FakeVfs) -> MountTable {
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), Arc::new(vfs));
        table
    }

    fn wait_complete(session: &crate::session::ListingSession) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !session.is_complete() && Instant::now() < deadline {
            std::thread::yield_now();
        }
        assert!(session.is_complete(), "enumeration never completed");
    }

    fn entry(root: &str, label: &str, kind: VolumeKind) -> DriveEntry {
        DriveEntry {
            root: PathBuf::from(root),
            label: label.to_owned(),
            kind,
        }
    }

    struct FixedProbe {
        snapshot: Mutex<DriveSnapshot>,
        calls: AtomicUsize,
    }

    impl DriveProbe for FixedProbe {
        fn probe(&self) -> DriveSnapshot {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.snapshot.lock().expect("probe lock").clone()
        }
    }

    fn workspace_with_drives(
        vfs: FakeVfs,
        left: &str,
        right: &str,
        drives: DriveCache,
    ) -> Workspace {
        let ws = Workspace::new_with_drives(mounts(vfs), vp(left), vp(right), drives)
            .expect("workspace must open");
        wait_complete(ws.column(PaneSide::Left).active().session());
        wait_complete(ws.column(PaneSide::Right).active().session());
        ws
    }

    #[test]
    fn list_includes_system_root_from_injected_probe() {
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![
                    entry("/", "/", VolumeKind::System),
                    entry("/mnt/nas", "nas", VolumeKind::Network),
                ],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder()
            .dir("/")
            .dir("/mnt")
            .dir("/mnt/nas")
            .build();
        let ws = workspace_with_drives(vfs, "/", "/", DriveCache::new(Box::new(probe)));

        let locs = ws.list_locations(false);
        assert!(
            locs.iter()
                .any(|l| l.root == Path::new("/") && l.kind == LocationKind::System),
            "expected a system location for /, got {locs:?}"
        );
        assert!(
            locs.iter()
                .any(|l| l.root == Path::new("/mnt/nas") && l.kind == LocationKind::Network),
            "expected a network location for /mnt/nas, got {locs:?}"
        );
    }

    #[test]
    fn refresh_picks_up_a_new_mount() {
        let shared = Arc::new(Mutex::new(DriveSnapshot {
            entries: vec![entry("/", "/", VolumeKind::System)],
            errors: Vec::new(),
        }));
        let call_count = Arc::new(AtomicUsize::new(0));

        struct SharedProbe {
            snapshot: Arc<Mutex<DriveSnapshot>>,
            calls: Arc<AtomicUsize>,
        }
        impl DriveProbe for SharedProbe {
            fn probe(&self) -> DriveSnapshot {
                self.calls.fetch_add(1, Ordering::SeqCst);
                self.snapshot.lock().expect("lock").clone()
            }
        }

        let vfs = FakeVfs::builder()
            .dir("/")
            .dir("/mnt")
            .dir("/mnt/usb")
            .build();
        let ws = workspace_with_drives(
            vfs,
            "/",
            "/",
            DriveCache::new(Box::new(SharedProbe {
                snapshot: Arc::clone(&shared),
                calls: Arc::clone(&call_count),
            })),
        );

        let first = ws.list_locations(false);
        assert_eq!(first.len(), 1);
        assert_eq!(call_count.load(Ordering::SeqCst), 1);

        shared
            .lock()
            .expect("lock")
            .entries
            .push(entry("/mnt/usb", "usb", VolumeKind::Local));

        let cached = ws.list_locations(false);
        assert_eq!(
            cached.len(),
            1,
            "without refresh the cache must not re-probe"
        );
        assert_eq!(call_count.load(Ordering::SeqCst), 1);

        let refreshed = ws.list_locations(true);
        assert!(
            refreshed.iter().any(|l| l.root == Path::new("/mnt/usb")),
            "refresh must surface the new mount, got {refreshed:?}"
        );
        assert_eq!(call_count.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn open_moves_pane_to_location_root() {
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![
                    entry("/", "/", VolumeKind::System),
                    entry("/mnt/nas", "nas", VolumeKind::Network),
                ],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder()
            .dir("/")
            .dir("/home")
            .dir("/mnt")
            .dir("/mnt/nas")
            .file("/mnt/nas/readme.txt", 4)
            .build();
        let mut ws = workspace_with_drives(vfs, "/home", "/home", DriveCache::new(Box::new(probe)));

        let id = ws
            .list_locations(false)
            .into_iter()
            .find(|l| l.root == Path::new("/mnt/nas"))
            .expect("nas location")
            .id;

        ws.open_location(&id, PaneSide::Left)
            .expect("open must succeed");
        assert_eq!(ws.column(PaneSide::Left).active().path(), &vp("/mnt/nas"));
        assert_eq!(
            ws.column(PaneSide::Right).active().path(),
            &vp("/home"),
            "other pane must stay put"
        );
    }

    #[test]
    fn unknown_id_refuses_without_changing_pane_path() {
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").dir("/home").build();
        let mut ws = workspace_with_drives(vfs, "/home", "/home", DriveCache::new(Box::new(probe)));

        let err = ws
            .open_location("loc:/no/such", PaneSide::Left)
            .expect_err("unknown id must refuse");
        assert!(
            matches!(&err, CoreError::UnknownLocation(id) if id == "loc:/no/such"),
            "expected UnknownLocation, got {err:?}"
        );
        assert_eq!(ws.column(PaneSide::Left).active().path(), &vp("/home"));
    }

    #[test]
    fn locations_list_is_discoverable_in_the_registry() {
        let registry = build_registry().expect("registry must build");
        assert!(
            registry
                .enumerate()
                .iter()
                .any(|m| m.id.as_str() == "locations.list"),
            "locations.list must be offered"
        );
        assert!(
            registry
                .enumerate()
                .iter()
                .any(|m| m.id.as_str() == "locations.open"),
            "locations.open must be offered"
        );
    }

    #[test]
    fn locations_open_without_id_is_rejected() {
        let registry = build_registry().expect("registry must build");
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").build();
        let mut ws = workspace_with_drives(vfs, "/", "/", DriveCache::new(Box::new(probe)));

        let err = registry
            .dispatch(&mut ws, "locations.open", json!({"pane": "left"}))
            .expect_err("missing id must fail validation");
        assert!(
            matches!(&err, CoreError::InvalidArguments { id, .. } if id == "locations.open"),
            "expected InvalidArguments, got {err:?}"
        );
        assert_eq!(ws.column(PaneSide::Left).active().path(), &vp("/"));
    }

    #[test]
    fn locations_open_is_wired_and_navigates() {
        let registry = build_registry().expect("registry must build");
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![
                    entry("/", "/", VolumeKind::System),
                    entry("/mnt/nas", "nas", VolumeKind::Network),
                ],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder()
            .dir("/")
            .dir("/home")
            .dir("/mnt")
            .dir("/mnt/nas")
            .build();
        let mut ws = workspace_with_drives(vfs, "/home", "/home", DriveCache::new(Box::new(probe)));
        let id = ws
            .list_locations(false)
            .into_iter()
            .find(|l| l.root == Path::new("/mnt/nas"))
            .expect("nas")
            .id;

        registry
            .dispatch(&mut ws, "locations.open", json!({"id": id, "pane": "left"}))
            .expect("locations.open must be wired");
        assert_eq!(ws.column(PaneSide::Left).active().path(), &vp("/mnt/nas"));
    }

    #[test]
    fn locations_list_refresh_through_registry_reprobes() {
        let registry = build_registry().expect("registry must build");
        let shared = Arc::new(Mutex::new(DriveSnapshot {
            entries: vec![entry("/", "/", VolumeKind::System)],
            errors: Vec::new(),
        }));
        let call_count = Arc::new(AtomicUsize::new(0));

        struct SharedProbe {
            snapshot: Arc<Mutex<DriveSnapshot>>,
            calls: Arc<AtomicUsize>,
        }
        impl DriveProbe for SharedProbe {
            fn probe(&self) -> DriveSnapshot {
                self.calls.fetch_add(1, Ordering::SeqCst);
                self.snapshot.lock().expect("lock").clone()
            }
        }

        let vfs = FakeVfs::builder()
            .dir("/")
            .dir("/mnt")
            .dir("/mnt/usb")
            .build();
        let mut ws = workspace_with_drives(
            vfs,
            "/",
            "/",
            DriveCache::new(Box::new(SharedProbe {
                snapshot: Arc::clone(&shared),
                calls: Arc::clone(&call_count),
            })),
        );
        let _ = ws.list_locations(false);
        assert_eq!(call_count.load(Ordering::SeqCst), 1);

        shared
            .lock()
            .expect("lock")
            .entries
            .push(entry("/mnt/usb", "usb", VolumeKind::Local));

        registry
            .dispatch(&mut ws, "locations.list", json!({"refresh": true}))
            .expect("locations.list must be wired");

        let locs = ws.list_locations(false);
        assert!(
            locs.iter().any(|l| l.root == Path::new("/mnt/usb")),
            "list with refresh must have updated the cache, got {locs:?}"
        );
        assert_eq!(call_count.load(Ordering::SeqCst), 2);
    }
}
