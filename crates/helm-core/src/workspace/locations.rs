//! Locations registry: OS drives plus connected remotes on the MountTable.
//!
//! `locations.list` / `locations.open` are the product path for Alt+F1/F2
//! drive selection (frontends render the menu from the list).
//! `locations.connect` / `locations.disconnect` mount and unmount remote
//! providers (SFTP). See `commands` module docs for how that relates to
//! `panel.drive_menu`.

use std::sync::Arc;

use helm_platform::drives::DriveCache;
use helm_vfs::{SftpConnectOptions, SftpProvider, VPath, VfsProvider};

use crate::command::PaneSide;
use crate::error::{CoreError, Result};
use crate::locations::{locations_from_snapshot, Location, LocationKind};

use super::history::HistoryMode;
use super::Workspace;

impl Workspace {
    /// List browsable locations from the drive cache plus connected remotes.
    ///
    /// When `refresh` is true, re-probes the platform before mapping;
    /// otherwise reuses the cached snapshot (probing on first access).
    /// Connected remotes are always included (they are not OS-probed).
    pub fn list_locations(&self, refresh: bool) -> Vec<Location> {
        let snapshot = if refresh {
            self.drives.refresh()
        } else {
            self.drives.read()
        };
        let mut locs = locations_from_snapshot(&snapshot);
        let mut remotes: Vec<Location> = self.remote_locations.values().cloned().collect();
        remotes.sort_by(|a, b| a.id.cmp(&b.id));
        locs.extend(remotes);
        locs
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

    /// Register a remote Location and mount `provider` at its root.
    ///
    /// Re-registering the same Location id replaces the previous mount.
    ///
    /// # Errors
    /// [`CoreError::InvalidArguments`] when `location.kind` is not
    /// [`LocationKind::Remote`]. Path errors if the root cannot map to a
    /// [`VPath`].
    pub fn register_remote(
        &mut self,
        location: Location,
        provider: Arc<dyn VfsProvider + Send + Sync>,
    ) -> Result<()> {
        if location.kind != LocationKind::Remote {
            return Err(CoreError::InvalidArguments {
                id: "locations.connect".to_owned(),
                message: "register_remote requires LocationKind::Remote".to_owned(),
            });
        }
        let mount_at = VPath::from_os_path(&location.root).map_err(CoreError::Path)?;
        if self.remote_locations.contains_key(&location.id) {
            self.mounts.unmount(&mount_at);
        }
        self.mounts.mount(mount_at, provider);
        self.remote_locations.insert(location.id.clone(), location);
        Ok(())
    }

    /// Connect over SFTP, mount an [`SftpProvider`], and register a remote
    /// Location. Returns the Location id.
    ///
    /// Password resolution: non-empty `opts.password` wins; otherwise the
    /// workspace credential store is consulted for `helm.sftp` /
    /// `user@host:port`. When `store_password` is requested via
    /// [`Self::connect_sftp_with`], the password is written after success.
    ///
    /// # Errors
    /// Connection / auth failures as [`CoreError::Vfs`], credential miss as
    /// [`CoreError::CredentialMissing`], or register errors.
    pub fn connect_sftp(&mut self, opts: SftpConnectOptions) -> Result<String> {
        self.connect_sftp_with(opts, false)
    }

    /// Like [`Self::connect_sftp`], with optional store-on-success into the
    /// credential store.
    ///
    /// # Errors
    /// Same as [`Self::connect_sftp`].
    pub fn connect_sftp_with(
        &mut self,
        mut opts: SftpConnectOptions,
        store_password: bool,
    ) -> Result<String> {
        use helm_platform::credentials::{sftp_account, SFTP_SERVICE};

        let account = sftp_account(&opts.username, &opts.host, opts.port);
        if opts.password.is_empty() {
            match self.credentials.get(SFTP_SERVICE, &account) {
                Ok(secret) => opts.password = secret,
                Err(helm_platform::credentials::CredentialError::NotFound { .. }) => {
                    return Err(CoreError::CredentialMissing(account));
                }
                Err(err) => {
                    return Err(CoreError::Vfs(helm_vfs::VfsError::Other {
                        message: format!("credential store error: {err}"),
                    }));
                }
            }
        }

        let password_to_store = if store_password {
            Some(opts.password.clone())
        } else {
            None
        };

        let location = Location::sftp(&opts.username, &opts.host, opts.port, &opts.remote_root);
        let id = location.id.clone();
        let provider = SftpProvider::connect(opts).map_err(CoreError::Vfs)?;
        self.register_remote(location, Arc::new(provider))?;

        if let Some(secret) = password_to_store {
            if let Err(err) = self.credentials.set(SFTP_SERVICE, &account, &secret) {
                return Err(CoreError::Vfs(helm_vfs::VfsError::Other {
                    message: format!("failed to store credential: {err}"),
                }));
            }
        }

        Ok(id)
    }

    /// Unmount and remove a connected remote Location.
    ///
    /// # Errors
    /// [`CoreError::UnknownLocation`] when `id` is not a connected remote
    /// (OS drive Locations cannot be disconnected this way).
    pub fn disconnect_location(&mut self, id: &str) -> Result<()> {
        let location = self
            .remote_locations
            .remove(id)
            .ok_or_else(|| CoreError::UnknownLocation(id.to_owned()))?;
        let mount_at = VPath::from_os_path(&location.root).map_err(CoreError::Path)?;
        self.mounts.unmount(&mount_at);
        Ok(())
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
    use helm_vfs::sftp_fixture::{FixtureNode, FixtureServer, FIXTURE_PASS, FIXTURE_USER};
    use helm_vfs::{MountTable, SftpConnectOptions, VPath};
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
        assert!(
            registry
                .enumerate()
                .iter()
                .any(|m| m.id.as_str() == "locations.connect"),
            "locations.connect must be offered"
        );
        assert!(
            registry
                .enumerate()
                .iter()
                .any(|m| m.id.as_str() == "locations.disconnect"),
            "locations.disconnect must be offered"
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

    #[test]
    fn register_remote_appears_in_list_as_remote_kind() {
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").build();
        let mut ws = workspace_with_drives(vfs, "/", "/", DriveCache::new(Box::new(probe)));

        let remote = Location::sftp("u", "h", 22, "/");
        let remote_vfs = FakeVfs::builder().dir("/").file("/marker.txt", 1).build();
        ws.register_remote(remote.clone(), Arc::new(remote_vfs))
            .expect("register");

        let locs = ws.list_locations(false);
        assert!(
            locs.iter()
                .any(|l| l.id == remote.id && l.kind == LocationKind::Remote),
            "expected remote Location in list, got {locs:?}"
        );
        assert!(
            locs.iter().any(|l| l.kind == LocationKind::System),
            "OS locations must still be present"
        );
    }

    #[test]
    fn open_remote_uses_registered_mount() {
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").dir("/home").build();
        let mut ws = workspace_with_drives(vfs, "/home", "/home", DriveCache::new(Box::new(probe)));

        let remote = Location::sftp("u", "h", 22, "/");
        let mount = VPath::from_os_path(&remote.root).expect("mount vpath");
        let remote_vfs = FakeVfs::builder().dir("/").file("/marker.txt", 3).build();
        ws.register_remote(remote.clone(), Arc::new(remote_vfs))
            .expect("register");

        ws.open_location(&remote.id, PaneSide::Left)
            .expect("open remote");
        assert_eq!(ws.column(PaneSide::Left).active().path(), &mount);

        wait_complete(ws.column(PaneSide::Left).active().session());
        let names: Vec<_> = ws
            .column(PaneSide::Left)
            .active()
            .session()
            .view_ids()
            .into_iter()
            .filter_map(|id| {
                ws.column(PaneSide::Left)
                    .active()
                    .session()
                    .entry(id)
                    .map(|row| row.name)
            })
            .collect();
        assert!(
            names.iter().any(|n| n == "marker.txt"),
            "listing must come from the remote mount, got {names:?}"
        );
    }

    #[test]
    fn disconnect_removes_remote_mount() {
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").build();
        let mut ws = workspace_with_drives(vfs, "/", "/", DriveCache::new(Box::new(probe)));

        let remote = Location::sftp("u", "h", 22, "/");
        let mount = VPath::from_os_path(&remote.root).expect("mount vpath");
        let remote_vfs = FakeVfs::builder()
            .dir("/")
            .file("/only-remote.txt", 1)
            .build();
        let remote_arc: Arc<dyn helm_vfs::VfsProvider + Send + Sync> = Arc::new(remote_vfs);
        ws.register_remote(remote.clone(), Arc::clone(&remote_arc))
            .expect("register");
        let (before, _) = ws.mounts.resolve(&mount).expect("mounted");
        assert!(
            Arc::ptr_eq(&before, &remote_arc),
            "pre-disconnect resolve must hit the remote provider"
        );

        ws.disconnect_location(&remote.id).expect("disconnect");
        assert!(
            ws.list_locations(false).iter().all(|l| l.id != remote.id),
            "remote must leave locations.list"
        );
        let (after, _) = ws
            .mounts
            .resolve(&mount)
            .expect("root mount still covers path");
        assert!(
            !Arc::ptr_eq(&after, &remote_arc),
            "post-disconnect resolve must not use the SFTP/remote provider"
        );
        let err = ws
            .open_location(&remote.id, PaneSide::Left)
            .expect_err("open after disconnect");
        assert!(matches!(err, CoreError::UnknownLocation(_)));
    }

    #[test]
    fn connect_sftp_fixture_then_list_open_and_disconnect() {
        let server = FixtureServer::start(&[("remote-marker.txt", FixtureNode::File(b"ok"))]);
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").dir("/home").build();
        let mut ws = workspace_with_drives(vfs, "/home", "/home", DriveCache::new(Box::new(probe)));

        let id = ws
            .connect_sftp(SftpConnectOptions {
                host: server.addr().ip().to_string(),
                port: server.addr().port(),
                username: FIXTURE_USER.to_owned(),
                password: FIXTURE_PASS.to_owned(),
                remote_root: "/".to_owned(),
                insecure_accept_any_host_key: true,
                accept_new_host_key: false,
                known_hosts_path: None,
            })
            .expect("connect_sftp");

        let remote = ws
            .list_locations(false)
            .into_iter()
            .find(|l| l.id == id)
            .expect("remote in list");
        assert_eq!(remote.kind, LocationKind::Remote);

        ws.open_location(&id, PaneSide::Left).expect("open");
        wait_complete(ws.column(PaneSide::Left).active().session());
        let names: Vec<_> = ws
            .column(PaneSide::Left)
            .active()
            .session()
            .view_ids()
            .into_iter()
            .filter_map(|id| {
                ws.column(PaneSide::Left)
                    .active()
                    .session()
                    .entry(id)
                    .map(|row| row.name)
            })
            .collect();
        assert!(
            names.iter().any(|n| n == "remote-marker.txt"),
            "SFTP listing must surface fixture marker, got {names:?}"
        );

        ws.disconnect_location(&id).expect("disconnect");
        let err = ws
            .open_location(&id, PaneSide::Right)
            .expect_err("open after disconnect");
        assert!(matches!(err, CoreError::UnknownLocation(_)));
    }

    #[test]
    fn locations_connect_and_disconnect_are_wired() {
        let registry = build_registry().expect("registry must build");
        let server = FixtureServer::start(&[("wired.txt", FixtureNode::File(b"x"))]);
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").build();
        let mut ws = workspace_with_drives(vfs, "/", "/", DriveCache::new(Box::new(probe)));

        registry
            .dispatch(
                &mut ws,
                "locations.connect",
                json!({
                    "host": server.addr().ip().to_string(),
                    "port": server.addr().port(),
                    "username": FIXTURE_USER,
                    "password": FIXTURE_PASS,
                    "remote_root": "/",
                    "insecure_accept_any_host_key": true,
                }),
            )
            .expect("locations.connect");

        let id = ws
            .list_locations(false)
            .into_iter()
            .find(|l| l.kind == LocationKind::Remote)
            .expect("remote after connect")
            .id;

        registry
            .dispatch(&mut ws, "locations.disconnect", json!({ "id": id }))
            .expect("locations.disconnect");

        assert!(ws
            .list_locations(false)
            .iter()
            .all(|l| l.kind != LocationKind::Remote));
    }

    #[test]
    fn connect_uses_keychain_when_password_omitted() {
        use helm_platform::credentials::{
            sftp_account, CredentialStore, FakeCredentialStore, SFTP_SERVICE,
        };

        let server = FixtureServer::start(&[("marker.txt", FixtureNode::File(b"m"))]);
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").build();
        let mut ws = workspace_with_drives(vfs, "/", "/", DriveCache::new(Box::new(probe)));
        let store = Arc::new(FakeCredentialStore::new());
        let account = sftp_account(
            FIXTURE_USER,
            &server.addr().ip().to_string(),
            server.addr().port(),
        );
        store
            .set(SFTP_SERVICE, &account, FIXTURE_PASS)
            .expect("seed keychain");
        ws.set_credential_store(store);

        let id = ws
            .connect_sftp(SftpConnectOptions {
                host: server.addr().ip().to_string(),
                port: server.addr().port(),
                username: FIXTURE_USER.to_owned(),
                password: String::new(),
                remote_root: "/".to_owned(),
                insecure_accept_any_host_key: true,
                accept_new_host_key: false,
                known_hosts_path: None,
            })
            .expect("connect via keychain");
        assert!(
            ws.list_locations(false)
                .iter()
                .any(|l| l.id == id && l.kind == LocationKind::Remote)
        );
    }

    #[test]
    fn connect_missing_keychain_password_is_typed() {
        use helm_platform::credentials::FakeCredentialStore;

        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").build();
        let mut ws = workspace_with_drives(vfs, "/", "/", DriveCache::new(Box::new(probe)));
        ws.set_credential_store(Arc::new(FakeCredentialStore::new()));

        let err = ws
            .connect_sftp(SftpConnectOptions {
                host: "127.0.0.1".to_owned(),
                port: 9,
                username: "nobody".to_owned(),
                password: String::new(),
                remote_root: "/".to_owned(),
                insecure_accept_any_host_key: true,
                accept_new_host_key: false,
                known_hosts_path: None,
            })
            .expect_err("must miss credential");
        assert!(matches!(err, CoreError::CredentialMissing(_)));
    }

    #[test]
    fn connect_store_password_writes_keychain_on_success_only() {
        use helm_platform::credentials::{
            sftp_account, CredentialStore, FakeCredentialStore, SFTP_SERVICE,
        };

        let server = FixtureServer::start(&[("ok.txt", FixtureNode::File(b"y"))]);
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").build();
        let mut ws = workspace_with_drives(vfs, "/", "/", DriveCache::new(Box::new(probe)));
        let store = Arc::new(FakeCredentialStore::new());
        ws.set_credential_store(Arc::clone(&store) as Arc<dyn CredentialStore>);

        let account = sftp_account(
            FIXTURE_USER,
            &server.addr().ip().to_string(),
            server.addr().port(),
        );
        ws.connect_sftp_with(
            SftpConnectOptions {
                host: server.addr().ip().to_string(),
                port: server.addr().port(),
                username: FIXTURE_USER.to_owned(),
                password: FIXTURE_PASS.to_owned(),
                remote_root: "/".to_owned(),
                insecure_accept_any_host_key: true,
                accept_new_host_key: false,
                known_hosts_path: None,
            },
            true,
        )
        .expect("store on success");
        assert_eq!(
            store.get(SFTP_SERVICE, &account).expect("stored"),
            FIXTURE_PASS
        );

        // Auth failure must not store.
        let store2 = Arc::new(FakeCredentialStore::new());
        ws.set_credential_store(Arc::clone(&store2) as Arc<dyn CredentialStore>);
        let _ = ws.connect_sftp_with(
            SftpConnectOptions {
                host: server.addr().ip().to_string(),
                port: server.addr().port(),
                username: FIXTURE_USER.to_owned(),
                password: "wrong-password".to_owned(),
                remote_root: "/".to_owned(),
                insecure_accept_any_host_key: true,
                accept_new_host_key: false,
                known_hosts_path: None,
            },
            true,
        );
        assert!(
            store2.get(SFTP_SERVICE, &account).is_err(),
            "failed auth must not write keychain"
        );
    }
}
