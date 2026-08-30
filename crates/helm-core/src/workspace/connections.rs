//! Saved-connection store wiring on [`Workspace`] (Phase 5 connection manager).
//!
//! Inject a [`ConnectionStore`] via [`Workspace::set_connection_store`], then
//! list/save/delete/connect-by-nickname. [`Workspace::run_auto_reconnect`]
//! best-effort mounts entries flagged `auto_reconnect` (call explicitly —
//! construction does not hit the data dir).

use std::path::PathBuf;

use helm_vfs::SftpConnectOptions;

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

    /// Resolve `nickname` → saved params and mount with that nickname as the
    /// Location label. The empty password lets the keychain /
    /// FakeCredentialStore resolve the credential.
    ///
    /// # Errors
    /// [`CoreError::ConnectionsNotFound`] for unknown nicknames (or no store);
    /// same connect errors as [`Self::connect_sftp`].
    pub fn connect_saved(&mut self, nickname: &str, opts: &AutoReconnectOptions) -> Result<String> {
        let saved = match &self.connection_store {
            Some(store) => store.get(nickname)?,
            None => return Err(CoreError::ConnectionsNotFound(nickname.to_owned())),
        };
        match saved.kind {
            ConnectionKind::Sftp => {}
        }
        self.connect_sftp_labelled(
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
        )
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
            match self.connect_saved(&nickname, opts) {
                Ok(_) => report.connected_nicknames.push(nickname),
                Err(err) => report.failures.push((nickname, err.to_string())),
            }
        }
        report
    }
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

    fn temp_connection_store() -> (tempfile::TempDir, ConnectionStore) {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("connections.toml");
        (dir, ConnectionStore::at(path))
    }

    fn sample(nickname: &str, host: &str, auto_reconnect: bool) -> SavedConnection {
        SavedConnection {
            nickname: nickname.to_owned(),
            kind: ConnectionKind::Sftp,
            host: host.to_owned(),
            port: 22,
            username: "user".to_owned(),
            remote_root: Some("/".to_owned()),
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
                nickname: "fixture".to_owned(),
                kind: ConnectionKind::Sftp,
                host: host.clone(),
                port,
                username: FIXTURE_USER.to_owned(),
                remote_root: Some("/".to_owned()),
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
                nickname: "auto".to_owned(),
                kind: ConnectionKind::Sftp,
                host: host.clone(),
                port,
                username: FIXTURE_USER.to_owned(),
                remote_root: Some("/".to_owned()),
                auto_reconnect: true,
            })
            .expect("save auto");
        conn_store
            .save(SavedConnection {
                nickname: "manual".to_owned(),
                kind: ConnectionKind::Sftp,
                host: "127.0.0.1".to_owned(),
                port: 9,
                username: "nobody".to_owned(),
                remote_root: None,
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
                nickname: "dead".to_owned(),
                kind: ConnectionKind::Sftp,
                host: "127.0.0.1".to_owned(),
                port: 9,
                username: "nobody".to_owned(),
                remote_root: None,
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
}
