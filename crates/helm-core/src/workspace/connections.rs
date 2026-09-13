//! Saved-connection store wiring on [`Workspace`] (Phase 5 connection manager).
//!
//! Inject a [`ConnectionStore`] via [`Workspace::set_connection_store`], then
//! list/save/delete/connect-by-nickname — the legacy nickname key — or mutate
//! one record by its stable id (`create` / `update` / `rename` / `forget`).
//! [`Workspace::run_auto_reconnect`] best-effort mounts entries flagged
//! `auto_reconnect` (call explicitly — construction does not hit the data dir).

use std::path::PathBuf;

use helm_platform::opener::{SMB_INTERACTIVE_MOUNT_WAIT, SMB_URL_WAIT_BUDGET};
use helm_vfs::SftpConnectOptions;

use crate::command::PaneSide;
use crate::connections::{ConnectionKind, ConnectionStore, SavedConnection};
use crate::error::{CoreError, Result};

use super::Workspace;

/// Host-key / known_hosts options shared by connect-by-nickname and
/// auto-reconnect (fixture e2e needs `insecure_accept_any_host_key`).
#[derive(Debug, Clone, Default)]
pub struct AutoReconnectOptions {
    /// Accept any server host key (fixture / e2e only).
    pub insecure_accept_any_host_key: bool,
    /// Learn an unknown host key into known_hosts (OpenSSH accept-new).
    pub accept_new_host_key: bool,
    /// OpenSSH-format known_hosts path. `None` → `~/.ssh/known_hosts`.
    pub known_hosts_path: Option<PathBuf>,
}

/// Outcome of [`Workspace::run_auto_reconnect`]: successes and soft failures.
#[derive(Debug, Default, Clone)]
pub struct AutoReconnectReport {
    /// Nicknames that connected successfully (location ids registered).
    pub connected_nicknames: Vec<String>,
    /// Nicknames that failed, with Display of the error (workspace still usable).
    pub failures: Vec<(String, String)>,
}

impl Workspace {
    /// Inject a connections store (tests use a temp TOML path).
    pub fn set_connection_store(&mut self, store: ConnectionStore) {
        self.connection_store = Some(store);
    }

    /// Borrow the injected connections store, if any.
    pub fn connection_store(&self) -> Option<&ConnectionStore> {
        self.connection_store.as_ref()
    }

    /// List saved connections. No store → empty list (not an error).
    pub fn list_saved_connections(&self) -> Result<Vec<SavedConnection>> {
        match &self.connection_store {
            Some(store) => store.list(),
            None => Ok(Vec::new()),
        }
    }

    /// Upsert a saved connection. Requires an injected store.
    pub fn save_connection(&self, connection: SavedConnection) -> Result<()> {
        let store = self
            .connection_store
            .as_ref()
            .ok_or_else(|| CoreError::ConnectionsIo("no connection store configured".into()))?;
        store.save(connection)
    }

    /// Delete a saved connection by nickname. Requires an injected store.
    pub fn delete_connection(&self, nickname: &str) -> Result<()> {
        let store = self
            .connection_store
            .as_ref()
            .ok_or_else(|| CoreError::ConnectionsIo("no connection store configured".into()))?;
        store.delete(nickname)
    }

    /// Create a saved connection under an unclaimed nickname, assigning a
    /// fresh stable id. Requires an injected store.
    pub fn create_saved_connection(&self, connection: SavedConnection) -> Result<SavedConnection> {
        self.require_connection_store()?.create(connection)
    }

    /// Replace the record the stable id addresses. Requires an injected store.
    pub fn update_saved_connection(&self, id: &str, connection: SavedConnection) -> Result<()> {
        self.require_connection_store()?.update(id, connection)
    }

    /// Change only the addressed record's label. Requires an injected store.
    pub fn rename_saved_connection(&self, id: &str, name: &str) -> Result<()> {
        self.require_connection_store()?.rename(id, name)
    }

    /// Forget the addressed record (and its startup preference). Credentials
    /// and live mounts are untouched — see [`ConnectionStore::forget`].
    /// Requires an injected store.
    pub fn forget_saved_connection(&self, id: &str) -> Result<()> {
        self.require_connection_store()?.forget(id)
    }

    /// The injected store, or the same typed error every mutation reports when
    /// no store is configured.
    fn require_connection_store(&self) -> Result<&ConnectionStore> {
        self.connection_store
            .as_ref()
            .ok_or_else(|| CoreError::ConnectionsIo("no connection store configured".into()))
    }

    /// Resolve `nickname` → saved params and mount with that nickname as the
    /// Location label. The empty password lets the keychain /
    /// FakeCredentialStore resolve the credential.
    ///
    /// # Errors
    /// [`CoreError::ConnectionsNotFound`] for unknown nicknames (or no store);
    /// same connect errors as [`Self::connect_sftp`].
    pub fn connect_saved(&mut self, nickname: &str, opts: &AutoReconnectOptions) -> Result<String> {
        self.connect_saved_with_pane(nickname, opts, None)
    }

    /// Same as [`Self::connect_saved`], with an optional drive-menu pane.
    pub fn connect_saved_with_pane(
        &mut self,
        nickname: &str,
        opts: &AutoReconnectOptions,
        pane: Option<PaneSide>,
    ) -> Result<String> {
        let saved = match &self.connection_store {
            Some(store) => store.get(nickname)?,
            None => return Err(CoreError::ConnectionsNotFound(nickname.to_owned())),
        };
        match saved.kind {
            ConnectionKind::Sftp => {
                // Captured before the connect, so a route the user changes
                // during it is never replaced (this path stays synchronous).
                let intent = pane.map(|pane| self.capture_open_intent(pane));
                let id = self.connect_sftp_labelled(
                    SftpConnectOptions {
                        host: saved.host,
                        port: saved.port,
                        username: saved.username,
                        password: String::new(),
                        remote_root: saved.remote_root.unwrap_or_else(|| "/".to_owned()),
                        insecure_accept_any_host_key: opts.insecure_accept_any_host_key,
                        accept_new_host_key: opts.accept_new_host_key,
                        known_hosts_path: opts.known_hosts_path.clone(),
                    },
                    false,
                    Some(saved.nickname),
                )?;
                if let Some(intent) = intent {
                    self.navigate_captured_open(intent, &id)?;
                }
                Ok(id)
            }
            ConnectionKind::Smb => self.connect_saved_smb(
                saved,
                SMB_INTERACTIVE_MOUNT_WAIT,
                true,
                "connections.connect",
                pane,
            ),
        }
    }

    /// Open sequence for a saved SMB row. Password is never read.
    ///
    /// `open_pane` opens a matching network Location. `pane` overrides the
    /// workspace active side when the drive menu named one. Auto-reconnect
    /// passes `open_pane = false` and the short wait bound.
    fn connect_saved_smb(
        &mut self,
        saved: SavedConnection,
        budget: std::time::Duration,
        open_pane: bool,
        command_id: &str,
        pane: Option<PaneSide>,
    ) -> Result<String> {
        let share = require_smb_share(&saved)?;
        // Captured before the OS wait even though this path stays
        // synchronous, so the guard is the same one the assist path uses.
        let intent = open_pane.then(|| {
            let pane = pane.unwrap_or_else(|| self.active_side());
            self.capture_open_intent(pane)
        });
        let id = self.ensure_smb_network_location(&saved.host, share, budget, command_id)?;
        if let Some(intent) = intent {
            self.navigate_captured_open(intent, &id)?;
        }
        Ok(id)
    }

    /// Best-effort connect for every saved entry with `auto_reconnect = true`.
    ///
    /// Failures are collected in the report; this never returns `Err` so
    /// workspace open can stay usable. No store → empty success report.
    pub fn run_auto_reconnect(&mut self, opts: &AutoReconnectOptions) -> AutoReconnectReport {
        let flagged: Vec<SavedConnection> = match &self.connection_store {
            Some(store) => match store.list() {
                Ok(entries) => entries.into_iter().filter(|c| c.auto_reconnect).collect(),
                Err(err) => {
                    return AutoReconnectReport {
                        connected_nicknames: Vec::new(),
                        failures: vec![("<store>".to_owned(), err.to_string())],
                    };
                }
            },
            None => return AutoReconnectReport::default(),
        };

        let mut report = AutoReconnectReport::default();
        for saved in flagged {
            let nickname = saved.nickname.clone();
            let result = match saved.kind {
                ConnectionKind::Sftp => self.connect_saved(&nickname, opts),
                ConnectionKind::Smb => self.connect_saved_smb(
                    saved,
                    SMB_URL_WAIT_BUDGET,
                    false,
                    "connections.connect",
                    None,
                ),
            };
            match result {
                Ok(_) => report.connected_nicknames.push(nickname),
                Err(err) => report.failures.push((nickname, err.to_string())),
            }
        }
        report
    }
}

fn require_smb_share(saved: &SavedConnection) -> Result<&str> {
    saved
        .share
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| CoreError::InvalidArguments {
            id: "connections.connect".to_owned(),
            message: format!(
                "SMB connection `{}` is missing required field `share`",
                saved.nickname
            ),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::PaneSide;
    use crate::connections::{ConnectionKind, ConnectionStore, SavedConnection};
    use crate::error::CoreError;
    use crate::locations::LocationKind;
    use crate::workspace::commands::build_registry;
    use helm_platform::credentials::{
        sftp_account, CredentialStore, FakeCredentialStore, SFTP_SERVICE,
    };
    use helm_platform::drives::{
        DriveAccess, DriveCache, DriveEntry, DriveProbe, DriveSnapshot, VolumeKind,
    };
    use helm_platform::opener::{FakeOpener, SystemOpener};
    use helm_platform::smb_mount::plan_smb_mount;
    use helm_testkit::FakeVfs;
    use helm_vfs::sftp_fixture::{FixtureNode, FixtureServer, FIXTURE_PASS, FIXTURE_USER};
    use helm_vfs::{MountTable, VPath};
    use serde_json::json;
    use std::path::PathBuf;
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
            access: DriveAccess::Unknown,
            total_bytes: None,
            available_bytes: None,
            smb_identity: helm_platform::drives::SmbIdentity::from_gvfs_root(std::path::Path::new(
                root,
            ))
            .or_else(|| {
                root.strip_prefix("/mnt/").and_then(|source| {
                    helm_platform::drives::SmbIdentity::from_unc(&format!("//{source}"))
                })
            }),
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

    fn temp_connection_store() -> (tempfile::TempDir, ConnectionStore) {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("connections.toml");
        (dir, ConnectionStore::at(path))
    }

    fn sample(nickname: &str, host: &str, auto_reconnect: bool) -> SavedConnection {
        SavedConnection {
            id: String::new(),
            nickname: nickname.to_owned(),
            kind: ConnectionKind::Sftp,
            host: host.to_owned(),
            port: 22,
            username: "user".to_owned(),
            remote_root: Some("/".to_owned()),
            share: None,
            auto_reconnect,
        }
    }

    #[test]
    fn list_without_store_is_empty() {
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").build();
        let ws = workspace_with_drives(vfs, "/", "/", DriveCache::new(Box::new(probe)));
        assert!(ws.connection_store().is_none());
        assert!(ws.list_saved_connections().expect("list").is_empty());
    }

    #[test]
    fn save_without_store_errors() {
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").build();
        let ws = workspace_with_drives(vfs, "/", "/", DriveCache::new(Box::new(probe)));
        let err = ws
            .save_connection(sample("nas", "nas.local", false))
            .expect_err("save needs a store");
        assert!(
            matches!(err, CoreError::ConnectionsIo(_)),
            "expected ConnectionsIo, got {err:?}"
        );
    }

    #[test]
    fn save_list_delete_via_workspace_methods() {
        let (_dir, store) = temp_connection_store();
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").build();
        let mut ws = workspace_with_drives(vfs, "/", "/", DriveCache::new(Box::new(probe)));
        ws.set_connection_store(store);

        ws.save_connection(sample("nas", "nas.local", true))
            .expect("save");
        let listed = ws.list_saved_connections().expect("list");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].nickname, "nas");
        assert!(listed[0].auto_reconnect);

        ws.delete_connection("nas").expect("delete");
        assert!(ws.list_saved_connections().expect("list").is_empty());
    }

    #[test]
    fn connections_list_save_delete_are_wired() {
        let registry = build_registry().expect("registry must build");
        let (_dir, store) = temp_connection_store();
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").build();
        let mut ws = workspace_with_drives(vfs, "/", "/", DriveCache::new(Box::new(probe)));
        ws.set_connection_store(store);

        registry
            .dispatch(
                &mut ws,
                "connections.save",
                json!({
                    "nickname": "lab",
                    "host": "127.0.0.1",
                    "username": "helm",
                    "port": 2222,
                    "auto_reconnect": true,
                }),
            )
            .expect("connections.save");

        registry
            .dispatch(&mut ws, "connections.list", json!(null))
            .expect("connections.list");
        let listed = ws.list_saved_connections().expect("list after save");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].nickname, "lab");
        assert_eq!(listed[0].host, "127.0.0.1");
        assert_eq!(listed[0].port, 2222);
        assert!(listed[0].auto_reconnect);

        registry
            .dispatch(&mut ws, "connections.delete", json!({ "nickname": "lab" }))
            .expect("connections.delete");
        assert!(ws.list_saved_connections().expect("list").is_empty());
    }

    #[test]
    fn connect_unknown_nickname_is_not_found() {
        let (_dir, store) = temp_connection_store();
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").build();
        let mut ws = workspace_with_drives(vfs, "/", "/", DriveCache::new(Box::new(probe)));
        ws.set_connection_store(store);

        let err = ws
            .connect_saved("missing", &AutoReconnectOptions::default())
            .expect_err("unknown nickname");
        match err {
            CoreError::ConnectionsNotFound(name) => assert_eq!(name, "missing"),
            other => panic!("expected ConnectionsNotFound, got {other:?}"),
        }
        assert!(ws
            .list_locations(false)
            .iter()
            .all(|l| l.kind != LocationKind::Remote));
    }

    #[test]
    fn saved_sftp_connect_opens_the_explicit_invoking_pane() {
        let server = FixtureServer::start(&[("conn-marker.txt", FixtureNode::File(b"ok"))]);
        let (_dir, conn_store) = temp_connection_store();
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").dir("/home").build();
        let mut ws = workspace_with_drives(vfs, "/home", "/home", DriveCache::new(Box::new(probe)));

        let host = server.addr().ip().to_string();
        let port = server.addr().port();
        conn_store
            .save(SavedConnection {
                id: String::new(),
                nickname: "fixture".to_owned(),
                kind: ConnectionKind::Sftp,
                host: host.clone(),
                port,
                username: FIXTURE_USER.to_owned(),
                remote_root: Some("/".to_owned()),
                share: None,
                auto_reconnect: false,
            })
            .expect("seed connections.toml");
        ws.set_connection_store(conn_store);

        let creds = Arc::new(FakeCredentialStore::new());
        let account = sftp_account(FIXTURE_USER, &host, port);
        creds
            .set(SFTP_SERVICE, &account, FIXTURE_PASS)
            .expect("seed keychain");
        ws.set_credential_store(creds);

        let registry = build_registry().expect("registry");
        registry
            .dispatch(
                &mut ws,
                "connections.connect",
                json!({
                    "nickname": "fixture",
                    "pane": "right",
                    "insecure_accept_any_host_key": true,
                }),
            )
            .expect("connections.connect");

        let remote = ws
            .list_locations(false)
            .into_iter()
            .find(|l| l.kind == LocationKind::Remote)
            .expect("remote after connect-by-nickname");
        assert_eq!(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &VPath::from_os_path(&remote.root).expect("path")
        );
        assert_eq!(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp("/home")
        );
        wait_complete(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        assert!(ws
            .column(PaneSide::Right)
            .active()
            .file()
            .expect("file fixture")
            .query_window(0, 16)
            .rows
            .iter()
            .any(|r| r.name == "conn-marker.txt"));
    }

    #[test]
    fn connect_by_nickname_uses_keychain_and_fixture() {
        let server = FixtureServer::start(&[("conn-marker.txt", FixtureNode::File(b"ok"))]);
        let (_dir, conn_store) = temp_connection_store();
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").dir("/home").build();
        let mut ws = workspace_with_drives(vfs, "/home", "/home", DriveCache::new(Box::new(probe)));

        let host = server.addr().ip().to_string();
        let port = server.addr().port();
        conn_store
            .save(SavedConnection {
                id: String::new(),
                nickname: "fixture".to_owned(),
                kind: ConnectionKind::Sftp,
                host: host.clone(),
                port,
                username: FIXTURE_USER.to_owned(),
                remote_root: Some("/".to_owned()),
                share: None,
                auto_reconnect: false,
            })
            .expect("seed connections.toml");
        ws.set_connection_store(conn_store);

        let creds = Arc::new(FakeCredentialStore::new());
        let account = sftp_account(FIXTURE_USER, &host, port);
        creds
            .set(SFTP_SERVICE, &account, FIXTURE_PASS)
            .expect("seed keychain");
        ws.set_credential_store(creds);

        let registry = build_registry().expect("registry");
        registry
            .dispatch(
                &mut ws,
                "connections.connect",
                json!({
                    "nickname": "fixture",
                    "insecure_accept_any_host_key": true,
                }),
            )
            .expect("connections.connect");

        let remote = ws
            .list_locations(false)
            .into_iter()
            .find(|l| l.kind == LocationKind::Remote)
            .expect("remote after connect-by-nickname");
        assert!(
            remote.id.contains(&host),
            "remote id should mention host, got {}",
            remote.id
        );

        ws.open_location(&remote.id, PaneSide::Left).expect("open");
        wait_complete(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        let names: Vec<_> = ws
            .column(PaneSide::Left)
            .active()
            .file()
            .expect("file fixture")
            .session()
            .view_ids()
            .into_iter()
            .filter_map(|id| {
                ws.column(PaneSide::Left)
                    .active()
                    .file()
                    .expect("file fixture")
                    .session()
                    .entry(id)
                    .map(|row| row.name)
            })
            .collect();
        assert!(
            names.iter().any(|n| n == "conn-marker.txt"),
            "SFTP listing must surface fixture marker, got {names:?}"
        );
    }

    #[test]
    fn run_auto_reconnect_connects_flagged_entries() {
        let server = FixtureServer::start(&[("auto.txt", FixtureNode::File(b"a"))]);
        let (_dir, conn_store) = temp_connection_store();
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").build();
        let mut ws = workspace_with_drives(vfs, "/", "/", DriveCache::new(Box::new(probe)));

        let host = server.addr().ip().to_string();
        let port = server.addr().port();
        conn_store
            .save(SavedConnection {
                id: String::new(),
                nickname: "auto".to_owned(),
                kind: ConnectionKind::Sftp,
                host: host.clone(),
                port,
                username: FIXTURE_USER.to_owned(),
                remote_root: Some("/".to_owned()),
                share: None,
                auto_reconnect: true,
            })
            .expect("save auto");
        conn_store
            .save(SavedConnection {
                id: String::new(),
                nickname: "manual".to_owned(),
                kind: ConnectionKind::Sftp,
                host: "127.0.0.1".to_owned(),
                port: 9,
                username: "nobody".to_owned(),
                remote_root: None,
                share: None,
                auto_reconnect: false,
            })
            .expect("save manual");
        ws.set_connection_store(conn_store);

        let creds = Arc::new(FakeCredentialStore::new());
        creds
            .set(
                SFTP_SERVICE,
                &sftp_account(FIXTURE_USER, &host, port),
                FIXTURE_PASS,
            )
            .expect("seed");
        ws.set_credential_store(creds);

        let report = ws.run_auto_reconnect(&AutoReconnectOptions {
            insecure_accept_any_host_key: true,
            ..AutoReconnectOptions::default()
        });
        assert_eq!(report.connected_nicknames, vec!["auto".to_owned()]);
        assert!(
            report.failures.is_empty(),
            "auto connect should succeed, failures={:?}",
            report.failures
        );
        assert!(ws
            .list_locations(false)
            .iter()
            .any(|l| l.kind == LocationKind::Remote));
        // Manual entry must not have been attempted (would fail / not appear).
        assert!(!report.connected_nicknames.iter().any(|n| n == "manual"));
    }

    #[test]
    fn opt_out_skips_auto_reconnect() {
        let (_dir, conn_store) = temp_connection_store();
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").build();
        let mut ws = workspace_with_drives(vfs, "/", "/", DriveCache::new(Box::new(probe)));
        conn_store
            .save(sample("flagged", "127.0.0.1", true))
            .expect("save");
        ws.set_connection_store(conn_store);
        // Opt-out = do not call run_auto_reconnect.
        assert!(ws
            .list_locations(false)
            .iter()
            .all(|l| l.kind != LocationKind::Remote));
    }

    #[test]
    fn auto_reconnect_collects_failures_without_aborting() {
        let (_dir, conn_store) = temp_connection_store();
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").build();
        let mut ws = workspace_with_drives(vfs, "/", "/", DriveCache::new(Box::new(probe)));
        conn_store
            .save(SavedConnection {
                id: String::new(),
                nickname: "dead".to_owned(),
                kind: ConnectionKind::Sftp,
                host: "127.0.0.1".to_owned(),
                port: 9,
                username: "nobody".to_owned(),
                remote_root: None,
                share: None,
                auto_reconnect: true,
            })
            .expect("save");
        ws.set_connection_store(conn_store);
        ws.set_credential_store(Arc::new(FakeCredentialStore::new()));

        let report = ws.run_auto_reconnect(&AutoReconnectOptions {
            insecure_accept_any_host_key: true,
            ..AutoReconnectOptions::default()
        });
        assert!(report.connected_nicknames.is_empty());
        assert_eq!(report.failures.len(), 1);
        assert_eq!(report.failures[0].0, "dead");
        // Workspace remains usable.
        assert!(!ws.list_locations(false).is_empty());
    }

    fn sample_smb(
        nickname: &str,
        host: &str,
        share: &str,
        auto_reconnect: bool,
    ) -> SavedConnection {
        SavedConnection {
            id: String::new(),
            nickname: nickname.to_owned(),
            kind: ConnectionKind::Smb,
            host: host.to_owned(),
            port: 0,
            username: String::new(),
            remote_root: None,
            share: Some(share.to_owned()),
            auto_reconnect,
        }
    }

    /// Discriminating pair: two Network roots, only `matching` contains `host`.
    fn smb_network_roots(host: &str, share: &str) -> (String, String) {
        let matching = format!("/mnt/{host}/{share}");
        let other = "/mnt/fileserver.lan/docs".to_owned();
        assert!(
            !other
                .to_ascii_lowercase()
                .contains(&host.to_ascii_lowercase()),
            "other root must not contain host `{host}`"
        );
        (matching, other)
    }

    fn assert_secret_free(text: &str) {
        let lower = text.to_ascii_lowercase();
        assert!(
            !lower.contains("password") && !lower.contains("passwd") && !text.contains('@'),
            "SMB failure must stay secret-free, got: {text}"
        );
    }

    struct AppearOnRefreshProbe {
        matching: DriveEntry,
        base: DriveSnapshot,
        calls: AtomicUsize,
    }

    impl DriveProbe for AppearOnRefreshProbe {
        fn probe(&self) -> DriveSnapshot {
            let n = self.calls.fetch_add(1, Ordering::SeqCst);
            let mut snapshot = self.base.clone();
            if n >= 1 {
                snapshot.entries.push(self.matching.clone());
            }
            snapshot
        }
    }

    #[test]
    fn connect_saved_smb_opens_matching_network_location_without_password() {
        let host = "atheneum";
        let share = "multimedia";
        let plan = plan_smb_mount(host, share).expect("fixture plan");
        let (matching_root, other_root) = smb_network_roots(host, share);

        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![
                    entry("/", "/", VolumeKind::System),
                    entry(&other_root, "fileserver.lan", VolumeKind::Network),
                    entry(&matching_root, host, VolumeKind::Network),
                ],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder()
            .dir("/")
            .dir("/home")
            .dir("/mnt")
            .dir("/mnt/fileserver.lan")
            .dir(&other_root)
            .dir("/mnt/atheneum")
            .dir(&matching_root)
            .build();
        let mut ws = workspace_with_drives(vfs, "/home", "/home", DriveCache::new(Box::new(probe)));
        let fake = Arc::new(FakeOpener::new());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);

        let (_dir, store) = temp_connection_store();
        store
            .save(sample_smb("media", host, share, false))
            .expect("save smb");
        ws.set_connection_store(store);

        let id = ws
            .connect_saved("media", &AutoReconnectOptions::default())
            .expect("smb connect");

        assert!(
            fake.opened_urls().is_empty() && fake.mounted_invokes().is_empty(),
            "already-listed matching Location must not spawn, opened={:?} invokes={:?}",
            fake.opened_urls(),
            fake.mounted_invokes()
        );
        assert!(
            !plan.url.contains('@'),
            "planner URL must stay credential-free, got {}",
            plan.url
        );

        let matching = ws
            .list_locations(false)
            .into_iter()
            .find(|location| {
                location.kind == LocationKind::Network
                    && location.root == std::path::Path::new(&matching_root)
            })
            .expect("matching network Location after Open sequence");
        let other = ws
            .list_locations(false)
            .into_iter()
            .find(|location| location.root == std::path::Path::new(&other_root))
            .expect("non-matching network Location stays listed");
        assert_eq!(id, matching.id, "connect must return the matching Location");
        assert_ne!(id, other.id, "must not pick the first Network Location");

        assert_eq!(
            ws.column(ws.active_side())
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp(&matching_root),
            "CLI connect opens the matching Location in the active pane"
        );
        assert_eq!(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp("/home"),
            "inactive pane must stay put"
        );
    }

    #[test]
    fn connect_saved_smb_opener_failure_is_typed_without_matching_drive() {
        let host = "offline.example";
        let share = "Missing";
        let plan = plan_smb_mount(host, share).expect("fixture plan");
        let reason = "Error mounting location: volume doesn't exist";

        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").dir("/home").build();
        let mut ws = workspace_with_drives(vfs, "/home", "/home", DriveCache::new(Box::new(probe)));
        let fake = Arc::new(FakeOpener::new());
        fake.fail_url_with(&plan.url, reason);
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);

        let (_dir, store) = temp_connection_store();
        store
            .save(sample_smb("dead-smb", host, share, false))
            .expect("save smb");
        ws.set_connection_store(store);

        let err = ws
            .connect_saved("dead-smb", &AutoReconnectOptions::default())
            .expect_err("opener failure must fail connect");
        let rendered = err.to_string();
        assert!(
            rendered.contains(reason),
            "typed error must carry the opener reason, got {rendered}"
        );
        assert_secret_free(&rendered);
        assert!(
            fake.opened_urls().is_empty() && fake.mounted_urls().is_empty(),
            "failed wait must not record a successful invoke"
        );
        assert_eq!(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp("/home")
        );
        assert!(ws
            .list_locations(false)
            .iter()
            .all(|location| location.kind != LocationKind::Network));
    }

    #[test]
    fn auto_reconnect_smb_skips_spawn_when_matching_location_already_listed() {
        let host = "atheneum";
        let share = "multimedia";
        let (matching_root, other_root) = smb_network_roots(host, share);

        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![
                    entry("/", "/", VolumeKind::System),
                    entry(&other_root, "fileserver.lan", VolumeKind::Network),
                    entry(&matching_root, host, VolumeKind::Network),
                ],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder()
            .dir("/")
            .dir("/mnt")
            .dir("/mnt/fileserver.lan")
            .dir(&other_root)
            .dir("/mnt/atheneum")
            .dir(&matching_root)
            .build();
        let mut ws = workspace_with_drives(vfs, "/", "/", DriveCache::new(Box::new(probe)));
        let fake = Arc::new(FakeOpener::new());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);

        let (_dir, store) = temp_connection_store();
        store
            .save(sample_smb("media", host, share, true))
            .expect("save flagged smb");
        store
            .save(sample_smb("manual-smb", host, share, false))
            .expect("save unflagged smb");
        ws.set_connection_store(store);

        let report = ws.run_auto_reconnect(&AutoReconnectOptions::default());
        assert_eq!(report.connected_nicknames, vec!["media".to_owned()]);
        assert!(
            report.failures.is_empty(),
            "flagged SMB remount should succeed, failures={:?}",
            report.failures
        );
        assert!(
            fake.mounted_invokes().is_empty() && fake.opened_urls().is_empty(),
            "already-listed matching Location must not spawn on auto-reconnect, invokes={:?} opened={:?}",
            fake.mounted_invokes(),
            fake.opened_urls()
        );
        assert!(
            ws.list_locations(false).iter().any(|location| {
                location.kind == LocationKind::Network
                    && location.root == std::path::Path::new(&matching_root)
            }),
            "matching network Location must remain listed after remount"
        );
        assert_eq!(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp("/"),
            "auto-reconnect must not navigate a pane"
        );
        assert_eq!(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp("/")
        );
        assert!(!report
            .connected_nicknames
            .iter()
            .any(|name| name == "manual-smb"));
    }

    #[test]
    fn auto_reconnect_smb_invokes_mount_argv_when_location_appears_after_wait() {
        let host = "nas.local";
        let share = "Public";
        let plan = plan_smb_mount(host, share).expect("fixture plan");
        let (matching_root, other_root) = smb_network_roots(host, share);

        let probe = AppearOnRefreshProbe {
            matching: entry(&matching_root, host, VolumeKind::Network),
            base: DriveSnapshot {
                entries: vec![
                    entry("/", "/", VolumeKind::System),
                    entry(&other_root, "fileserver.lan", VolumeKind::Network),
                ],
                errors: Vec::new(),
            },
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder()
            .dir("/")
            .dir("/mnt")
            .dir("/mnt/fileserver.lan")
            .dir(&other_root)
            .dir("/mnt/nas.local")
            .dir(&matching_root)
            .build();
        let mut ws = workspace_with_drives(vfs, "/", "/", DriveCache::new(Box::new(probe)));
        let fake = Arc::new(FakeOpener::new());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);

        let (_dir, store) = temp_connection_store();
        store
            .save(sample_smb("media", host, share, true))
            .expect("save flagged smb");
        ws.set_connection_store(store);

        let report = ws.run_auto_reconnect(&AutoReconnectOptions::default());
        assert_eq!(report.connected_nicknames, vec!["media".to_owned()]);
        assert!(report.failures.is_empty(), "failures={:?}", report.failures);
        assert_eq!(fake.mounted_invokes(), vec![plan.invoke.clone()]);
        assert!(fake.opened_urls().is_empty());
        assert_eq!(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp("/")
        );
    }

    #[test]
    fn connect_saved_smb_invokes_mount_argv_when_location_appears_after_wait() {
        let host = "nas.local";
        let share = "Public";
        let plan = plan_smb_mount(host, share).expect("fixture plan");
        let (matching_root, other_root) = smb_network_roots(host, share);

        let probe = AppearOnRefreshProbe {
            matching: entry(&matching_root, host, VolumeKind::Network),
            base: DriveSnapshot {
                entries: vec![
                    entry("/", "/", VolumeKind::System),
                    entry(&other_root, "fileserver.lan", VolumeKind::Network),
                ],
                errors: Vec::new(),
            },
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder()
            .dir("/")
            .dir("/home")
            .dir("/mnt")
            .dir("/mnt/fileserver.lan")
            .dir(&other_root)
            .dir("/mnt/nas.local")
            .dir(&matching_root)
            .build();
        let mut ws = workspace_with_drives(vfs, "/home", "/home", DriveCache::new(Box::new(probe)));
        let fake = Arc::new(FakeOpener::new());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);

        let (_dir, store) = temp_connection_store();
        store
            .save(sample_smb("media", host, share, false))
            .expect("save smb");
        ws.set_connection_store(store);

        let id = ws
            .connect_saved("media", &AutoReconnectOptions::default())
            .expect("smb connect");
        assert_eq!(fake.mounted_invokes(), vec![plan.invoke.clone()]);
        assert!(fake.opened_urls().is_empty());
        assert_eq!(
            ws.column(ws.active_side())
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp(&matching_root)
        );
        assert!(id.starts_with("loc:"));
    }

    #[test]
    fn connect_saved_smb_failed_child_with_matching_location_still_succeeds() {
        let host = "nas.local";
        let share = "Public";
        let plan = plan_smb_mount(host, share).expect("fixture plan");
        let (matching_root, other_root) = smb_network_roots(host, share);

        let probe = AppearOnRefreshProbe {
            matching: entry(&matching_root, host, VolumeKind::Network),
            base: DriveSnapshot {
                entries: vec![
                    entry("/", "/", VolumeKind::System),
                    entry(&other_root, "fileserver.lan", VolumeKind::Network),
                ],
                errors: Vec::new(),
            },
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder()
            .dir("/")
            .dir("/home")
            .dir("/mnt")
            .dir("/mnt/fileserver.lan")
            .dir(&other_root)
            .dir("/mnt/nas.local")
            .dir(&matching_root)
            .build();
        let mut ws = workspace_with_drives(vfs, "/home", "/home", DriveCache::new(Box::new(probe)));
        let fake = Arc::new(FakeOpener::new());
        fake.fail_url_with(&plan.url, "already mounted");
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);

        let (_dir, store) = temp_connection_store();
        store
            .save(sample_smb("media", host, share, false))
            .expect("save smb");
        ws.set_connection_store(store);

        let id = ws
            .connect_saved("media", &AutoReconnectOptions::default())
            .expect("matching Location after a failed child must still succeed");
        assert_eq!(fake.failed_invokes(), vec![plan.invoke.clone()]);
        assert!(fake.mounted_invokes().is_empty());
        assert_eq!(
            ws.column(ws.active_side())
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp(&matching_root)
        );
        assert!(id.starts_with("loc:"));
    }

    #[test]
    fn connect_saved_smb_missing_location_after_wait_is_typed_failure() {
        let host = "ghost.example";
        let share = "Public";
        let plan = plan_smb_mount(host, share).expect("fixture plan");

        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").dir("/home").build();
        let mut ws = workspace_with_drives(vfs, "/home", "/home", DriveCache::new(Box::new(probe)));
        let fake = Arc::new(FakeOpener::new());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);

        let (_dir, store) = temp_connection_store();
        store
            .save(sample_smb("ghost", host, share, false))
            .expect("save smb");
        ws.set_connection_store(store);

        let err = ws
            .connect_saved("ghost", &AutoReconnectOptions::default())
            .expect_err("missing Location after wait must fail");
        let rendered = err.to_string();
        assert!(
            rendered.to_ascii_lowercase().contains("did not appear")
                || rendered.to_ascii_lowercase().contains("network location"),
            "typed miss must name the missing Location, got {rendered}"
        );
        assert_secret_free(&rendered);
        assert_eq!(fake.mounted_invokes(), vec![plan.invoke.clone()]);
        assert!(fake.opened_urls().is_empty());
        assert_eq!(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp("/home")
        );
    }

    #[test]
    fn auto_reconnect_smb_failure_is_collected_secret_free() {
        let host = "offline.example";
        let share = "Missing";
        let plan = plan_smb_mount(host, share).expect("fixture plan");
        let reason = "Error mounting location: volume doesn't exist";

        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder().dir("/").build();
        let mut ws = workspace_with_drives(vfs, "/", "/", DriveCache::new(Box::new(probe)));
        let fake = Arc::new(FakeOpener::new());
        fake.fail_url_with(&plan.url, reason);
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);

        let (_dir, store) = temp_connection_store();
        store
            .save(sample_smb("dead-smb", host, share, true))
            .expect("save flagged smb");
        ws.set_connection_store(store);

        let report = ws.run_auto_reconnect(&AutoReconnectOptions::default());
        assert!(report.connected_nicknames.is_empty());
        assert_eq!(report.failures.len(), 1);
        assert_eq!(report.failures[0].0, "dead-smb");
        assert!(
            report.failures[0].1.contains(reason),
            "failure report must carry the opener reason, got {:?}",
            report.failures[0].1
        );
        assert_secret_free(&report.failures[0].1);
        assert!(fake.opened_urls().is_empty());
        assert!(fake.mounted_urls().is_empty());
        assert!(fake.mounted_invokes().is_empty());
        assert!(!ws.list_locations(false).is_empty());
        assert_eq!(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp("/")
        );
    }

    // --- Stable-ID mutation API and its registry wiring (task 2.2) ---------

    fn system_only_workspace() -> Workspace {
        system_only_workspace_with(FakeVfs::builder().dir("/").build())
    }

    fn system_only_workspace_with(vfs: FakeVfs) -> Workspace {
        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        workspace_with_drives(vfs, "/", "/", DriveCache::new(Box::new(probe)))
    }

    /// The stable id of a nickname the fixture already seeded.
    fn record_id_at(store: &ConnectionStore, nickname: &str) -> String {
        store.get(nickname).expect("seeded record").id
    }

    fn reloaded_record(store: &ConnectionStore, id: &str) -> SavedConnection {
        ConnectionStore::at(store.path())
            .list()
            .expect("re-read the persisted store")
            .into_iter()
            .find(|record| record.id == id)
            .unwrap_or_else(|| panic!("record `{id}` missing from the persisted store"))
    }

    #[test]
    fn explicit_mutation_methods_require_a_store() {
        let ws = system_only_workspace();
        assert!(
            ws.connection_store().is_none(),
            "fixture: no store injected yet"
        );

        let create = ws
            .create_saved_connection(sample("nas", "nas.local", false))
            .expect_err("create needs a store");
        assert!(
            matches!(create, CoreError::ConnectionsIo(_)),
            "got {create:?}"
        );

        let update = ws
            .update_saved_connection("c1", sample("nas", "nas.local", false))
            .expect_err("update needs a store");
        assert!(
            matches!(update, CoreError::ConnectionsIo(_)),
            "got {update:?}"
        );

        let rename = ws
            .rename_saved_connection("c1", "renamed")
            .expect_err("rename needs a store");
        assert!(
            matches!(rename, CoreError::ConnectionsIo(_)),
            "got {rename:?}"
        );

        let forget = ws
            .forget_saved_connection("c1")
            .expect_err("forget needs a store");
        assert!(
            matches!(forget, CoreError::ConnectionsIo(_)),
            "got {forget:?}"
        );
    }

    /// `forget` removes exactly the addressed record and its startup
    /// preference; the keychain entry and the live mount survive. Two SFTP
    /// aliases name the same endpoint, so the credential account is the one
    /// the fixture actually connects with.
    #[test]
    fn forget_keeps_credentials_and_live_mounts() {
        let server = FixtureServer::start(&[("forget-marker.txt", FixtureNode::File(b"ok"))]);
        let host = server.addr().ip().to_string();
        let port = server.addr().port();
        let vfs = FakeVfs::builder().dir("/").dir("/home").build();
        let mut ws = system_only_workspace_with(vfs);

        let (_dir, store) = temp_connection_store();
        let mut alias_a = sample("alias-a", &host, true);
        alias_a.port = port;
        alias_a.username = FIXTURE_USER.to_owned();
        let mut alias_b = sample("alias-b", &host, true);
        alias_b.port = port;
        alias_b.username = FIXTURE_USER.to_owned();
        store.save(alias_a).expect("seed alias a");
        store.save(alias_b).expect("seed alias b");
        let a_id = record_id_at(&store, "alias-a");
        let b_id = record_id_at(&store, "alias-b");
        ws.set_connection_store(store);

        let creds = Arc::new(FakeCredentialStore::new());
        let account = sftp_account(FIXTURE_USER, &host, port);
        creds
            .set(SFTP_SERVICE, &account, FIXTURE_PASS)
            .expect("seed keychain entry");
        ws.set_credential_store(Arc::clone(&creds) as Arc<dyn CredentialStore>);

        let mounted_id = ws
            .connect_saved(
                "alias-a",
                &AutoReconnectOptions {
                    insecure_accept_any_host_key: true,
                    ..AutoReconnectOptions::default()
                },
            )
            .expect("mount the alias");
        let mounts_before: Vec<_> = ws
            .list_locations(false)
            .into_iter()
            .map(|location| (location.id, location.root))
            .collect();
        assert!(
            mounts_before.iter().any(|(id, _)| id == &mounted_id),
            "fixture: the alias's mount must be live before forget"
        );

        ws.forget_saved_connection(&a_id).expect("forget alias a");

        // Credentials and mounts first: they must hold no matter what the
        // record list looks like, so a broken `forget` cannot hide behind
        // the record assertions below.
        assert!(
            creds.has(SFTP_SERVICE, &account).expect("has"),
            "forget must not delete the keychain credential"
        );
        assert_eq!(
            ws.list_locations(false)
                .into_iter()
                .map(|location| (location.id, location.root))
                .collect::<Vec<_>>(),
            mounts_before,
            "forget must not unmount or re-list anything"
        );

        let remaining: Vec<_> = ws
            .list_saved_connections()
            .expect("list")
            .into_iter()
            .map(|record| record.nickname)
            .collect();
        assert_eq!(remaining, vec!["alias-b".to_owned()]);
        assert_eq!(
            record_id_at(ws.connection_store().expect("store"), "alias-b"),
            b_id,
            "the surviving alias must keep its own id"
        );
    }

    #[test]
    fn explicit_connection_commands_are_wired_through_the_registry() {
        let mut ws = system_only_workspace();
        let (_dir, store) = temp_connection_store();
        ws.set_connection_store(store);
        let registry = build_registry().expect("registry");

        registry
            .dispatch(
                &mut ws,
                "connections.create",
                json!({
                    "nickname": "lab",
                    "kind": "sftp",
                    "host": "127.0.0.1",
                    "port": 2222,
                    "username": "helm",
                    "auto_reconnect": false,
                }),
            )
            .expect("connections.create");

        let listed = ws.list_saved_connections().expect("list after create");
        assert_eq!(listed.len(), 1);
        let id = listed[0].id.clone();
        assert!(!id.is_empty(), "create must persist a stable id");

        registry
            .dispatch(
                &mut ws,
                "connections.update",
                json!({ "id": id, "host": "lab.example", "port": 2022, "auto_reconnect": true }),
            )
            .expect("connections.update");
        let updated = reloaded_record(ws.connection_store().expect("store"), &id);
        assert_eq!(updated.host, "lab.example");
        assert_eq!(updated.port, 2022);
        assert!(updated.auto_reconnect);
        assert_eq!(
            updated.username, "helm",
            "an omitted update field must keep its stored value"
        );
        assert_eq!(updated.id, id, "update must not churn the id");

        registry
            .dispatch(
                &mut ws,
                "connections.rename",
                json!({ "id": id, "name": "renamed-lab" }),
            )
            .expect("connections.rename");
        let renamed = reloaded_record(ws.connection_store().expect("store"), &id);
        assert_eq!(renamed.nickname, "renamed-lab");
        assert_eq!(renamed.id, id, "rename must retain the stable id");
        assert_eq!(renamed.host, "lab.example");

        registry
            .dispatch(&mut ws, "connections.forget", json!({ "id": id }))
            .expect("connections.forget");
        assert!(
            ws.list_saved_connections().expect("list").is_empty(),
            "forget must remove the addressed record"
        );
    }

    #[test]
    fn update_by_id_refuses_a_collision_and_keeps_omitted_fields() {
        let mut ws = system_only_workspace();
        let (_dir, store) = temp_connection_store();
        store
            .save(sample("one", "one.example", false))
            .expect("seed one");
        store
            .save(sample("two", "two.example", false))
            .expect("seed two");
        let one_id = record_id_at(&store, "one");
        let two_id = record_id_at(&store, "two");
        let before = reloaded_record(&store, &one_id);
        ws.set_connection_store(store);
        let registry = build_registry().expect("registry");

        registry
            .dispatch(
                &mut ws,
                "connections.update",
                json!({ "id": one_id, "host": "moved.example" }),
            )
            .expect("connections.update patching one field");
        let patched = reloaded_record(ws.connection_store().expect("store"), &one_id);
        assert_eq!(patched.host, "moved.example");
        assert_eq!(
            patched,
            SavedConnection {
                host: "moved.example".to_owned(),
                ..before
            },
            "an omitted field must keep its stored value"
        );

        let collision = registry
            .dispatch(
                &mut ws,
                "connections.update",
                json!({ "id": one_id, "nickname": "two" }),
            )
            .expect_err("taking another record's nickname must be refused");
        assert!(
            matches!(collision, CoreError::ConnectionsNicknameTaken(ref nickname) if nickname == "two"),
            "expected ConnectionsNicknameTaken(two), got {collision:?}"
        );
        assert_eq!(
            reloaded_record(ws.connection_store().expect("store"), &one_id).nickname,
            "one",
            "a refused update must not rewrite the addressed record"
        );
        assert_eq!(
            reloaded_record(ws.connection_store().expect("store"), &two_id).nickname,
            "two"
        );
    }

    #[test]
    fn create_refuses_a_collision_and_leaves_the_store_alone() {
        let mut ws = system_only_workspace();
        let (_dir, store) = temp_connection_store();
        store
            .save(sample("taken", "old.example", false))
            .expect("seed");
        let taken_id = record_id_at(&store, "taken");
        ws.set_connection_store(store);
        let registry = build_registry().expect("registry");

        let err = registry
            .dispatch(
                &mut ws,
                "connections.create",
                json!({
                    "nickname": "taken",
                    "kind": "sftp",
                    "host": "new.example",
                    "port": 22,
                    "username": "user",
                }),
            )
            .expect_err("a nickname collision must be refused, not upserted");
        assert!(
            matches!(err, CoreError::ConnectionsNicknameTaken(ref nickname) if nickname == "taken"),
            "expected ConnectionsNicknameTaken, got {err:?}"
        );

        let listed = ws.list_saved_connections().expect("list");
        assert_eq!(listed.len(), 1);
        assert_eq!(
            reloaded_record(ws.connection_store().expect("store"), &taken_id).host,
            "old.example",
            "a refused create must not rewrite the existing record"
        );
    }

    #[test]
    fn rename_collision_and_unknown_ids_are_typed_refusals() {
        let mut ws = system_only_workspace();
        let (_dir, store) = temp_connection_store();
        store
            .save(sample("one", "one.example", false))
            .expect("seed one");
        store
            .save(sample("two", "two.example", false))
            .expect("seed two");
        let one_id = record_id_at(&store, "one");
        let two_id = record_id_at(&store, "two");
        ws.set_connection_store(store);
        let registry = build_registry().expect("registry");

        let collision = registry
            .dispatch(
                &mut ws,
                "connections.rename",
                json!({ "id": one_id, "name": "two" }),
            )
            .expect_err("renaming onto another record's nickname must be refused");
        assert!(
            matches!(collision, CoreError::ConnectionsNicknameTaken(ref nickname) if nickname == "two"),
            "expected ConnectionsNicknameTaken(two), got {collision:?}"
        );
        assert_eq!(
            reloaded_record(ws.connection_store().expect("store"), &one_id).nickname,
            "one"
        );
        assert_eq!(
            reloaded_record(ws.connection_store().expect("store"), &two_id).nickname,
            "two"
        );

        for (command, args) in [
            (
                "connections.update",
                json!({ "id": "c-missing", "host": "h.example" }),
            ),
            (
                "connections.rename",
                json!({ "id": "c-missing", "name": "renamed" }),
            ),
            ("connections.forget", json!({ "id": "c-missing" })),
        ] {
            let err = registry
                .dispatch(&mut ws, command, args)
                .expect_err("an unknown id must be a typed not-found");
            assert!(
                matches!(err, CoreError::ConnectionsIdNotFound(ref id) if id == "c-missing"),
                "{command} on an unknown id: expected ConnectionsIdNotFound, got {err:?}"
            );
        }
    }
}
