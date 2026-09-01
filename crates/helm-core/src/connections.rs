//! Saved remote connections store (TOML under the platform data dir).
//!
//! Persists non-secret connection fields — nickname, kind, host, optional
//! port, optional username, optional remote root, optional share, optional
//! auto-reconnect. Passwords MUST NOT appear in this file; credentials stay
//! in the OS keychain (ADR-0037). Kind is `sftp` or `smb`. SMB entries
//! require `share` and omit unused SFTP fields.
//!
//! # Schema
//! ```toml
//! [[connection]]
//! nickname = "nas-media"
//! kind = "sftp"
//! host = "nas.local"
//! port = 22
//! username = "user"
//! remote_root = "/media"
//! auto_reconnect = true
//!
//! [[connection]]
//! nickname = "media"
//! kind = "smb"
//! host = "atheneum"
//! share = "multimedia"
//! auto_reconnect = true
//! ```
//!
//! Default path: [`default_path`] (`data_dir()/connections.toml`). Tests and
//! callers may inject any path via [`ConnectionStore::at`]. Example file:
//! `examples/connections.example.toml` (crate root).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};

/// Saved connection kinds. Unknown values fail at parse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConnectionKind {
    /// SFTP remote.
    Sftp,
    /// SMB share (OS-mounted; Helm does not store an SMB password).
    Smb,
}

impl ConnectionKind {
    /// Wire / TOML form of this kind.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sftp => "sftp",
            Self::Smb => "smb",
        }
    }

    /// Parse a kind string. Unknown values are rejected.
    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "sftp" => Ok(Self::Sftp),
            "smb" => Ok(Self::Smb),
            other => Err(CoreError::ConnectionsKind {
                kind: other.to_owned(),
            }),
        }
    }
}

/// One saved remote connection (non-secret fields only).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedConnection {
    /// Unique nickname within the store.
    pub nickname: String,
    /// Connection kind (`sftp` or `smb`).
    pub kind: ConnectionKind,
    /// Hostname or IP.
    pub host: String,
    /// TCP port. Unused for SMB (stored as `0`, omitted from TOML).
    pub port: u16,
    /// Login username. Unused for SMB (stored empty, omitted from TOML).
    pub username: String,
    /// Optional remote start path after connect (SFTP).
    pub remote_root: Option<String>,
    /// SMB share name. Required for `kind=smb`; omitted for SFTP.
    pub share: Option<String>,
    /// When true, workspace open may attempt a best-effort reconnect.
    pub auto_reconnect: bool,
}

/// Durable TOML store for [`SavedConnection`] entries.
#[derive(Debug, Clone)]
pub struct ConnectionStore {
    path: PathBuf,
}

/// Default on-disk path: `<data_dir>/connections.toml`.
pub fn default_path() -> Result<PathBuf> {
    let dir =
        helm_platform::paths::data_dir().map_err(|e| CoreError::ConnectionsIo(e.to_string()))?;
    Ok(dir.join("connections.toml"))
}

impl ConnectionStore {
    /// Store backed by an injectable path (tests, custom locations).
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Store at [`default_path`].
    pub fn open_default() -> Result<Self> {
        Ok(Self::at(default_path()?))
    }

    /// Path this store reads and writes.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// List all saved connections. A missing file yields an empty list.
    pub fn list(&self) -> Result<Vec<SavedConnection>> {
        let Some(raw) = read_store_file(&self.path)? else {
            return Ok(Vec::new());
        };
        parse_connections_toml(&raw)
    }

    /// Look up one connection by nickname.
    pub fn get(&self, nickname: &str) -> Result<SavedConnection> {
        self.list()?
            .into_iter()
            .find(|c| c.nickname == nickname)
            .ok_or_else(|| CoreError::ConnectionsNotFound(nickname.to_owned()))
    }

    /// Insert or replace by nickname, then persist.
    pub fn save(&self, connection: SavedConnection) -> Result<()> {
        validate_kind_fields(&connection)?;
        let mut entries = self.list()?;
        if let Some(existing) = entries
            .iter_mut()
            .find(|c| c.nickname == connection.nickname)
        {
            *existing = connection;
        } else {
            entries.push(connection);
        }
        write_connections_toml(&self.path, &entries)
    }

    /// Remove a connection by nickname. Unknown nicknames are a typed error.
    pub fn delete(&self, nickname: &str) -> Result<()> {
        let mut entries = self.list()?;
        let before = entries.len();
        entries.retain(|c| c.nickname != nickname);
        if entries.len() == before {
            return Err(CoreError::ConnectionsNotFound(nickname.to_owned()));
        }
        write_connections_toml(&self.path, &entries)
    }
}

#[derive(Debug, Deserialize, Serialize)]
struct RawConnectionsDoc {
    #[serde(default)]
    connection: Vec<RawConnection>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct RawConnection {
    nickname: String,
    kind: String,
    host: String,
    #[serde(default, skip_serializing_if = "is_zero_u16")]
    port: u16,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    username: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    remote_root: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    share: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    auto_reconnect: bool,
}

fn is_false(v: &bool) -> bool {
    !*v
}

fn is_zero_u16(v: &u16) -> bool {
    *v == 0
}

fn nonempty_share(share: Option<String>) -> Option<String> {
    share.filter(|value| !value.trim().is_empty())
}

fn validate_kind_fields(connection: &SavedConnection) -> Result<()> {
    match connection.kind {
        ConnectionKind::Sftp => Ok(()),
        ConnectionKind::Smb => {
            if connection
                .share
                .as_deref()
                .map(str::trim)
                .is_some_and(|share| !share.is_empty())
            {
                Ok(())
            } else {
                Err(CoreError::ConnectionsSyntax(format!(
                    "SMB connection `{}` is missing required field `share`",
                    connection.nickname
                )))
            }
        }
    }
}

fn read_store_file(path: &Path) -> Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(raw) => Ok(Some(raw)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(CoreError::ConnectionsIo(e.to_string())),
    }
}

fn parse_connections_toml(source: &str) -> Result<Vec<SavedConnection>> {
    let doc: RawConnectionsDoc = toml::from_str(source)
        .map_err(|error| CoreError::ConnectionsSyntax(safe_parse_error(source, &error)))?;

    let mut seen = HashSet::with_capacity(doc.connection.len());
    let mut out = Vec::with_capacity(doc.connection.len());

    for raw in doc.connection {
        let kind = ConnectionKind::parse(&raw.kind)?;
        if !seen.insert(raw.nickname.clone()) {
            return Err(CoreError::ConnectionsSyntax(format!(
                "duplicate connection nickname `{}`",
                raw.nickname
            )));
        }
        let saved = SavedConnection {
            nickname: raw.nickname,
            kind,
            host: raw.host,
            port: raw.port,
            username: raw.username,
            remote_root: raw.remote_root,
            share: nonempty_share(raw.share),
            auto_reconnect: raw.auto_reconnect,
        };
        validate_kind_fields(&saved)?;
        out.push(saved);
    }

    Ok(out)
}

/// Keep parser diagnostics useful without echoing the source line. TOML's
/// default Display includes the full offending line, which can expose a
/// hand-written forbidden `password = "..."` value through startup reports.
fn safe_parse_error(source: &str, error: &toml::de::Error) -> String {
    let Some(span) = error.span() else {
        return "invalid connections document".to_owned();
    };
    let prefix = &source[..span.start.min(source.len())];
    let line = prefix.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let column = prefix
        .rsplit_once('\n')
        .map_or(prefix.len(), |(_, tail)| tail.len())
        + 1;
    let field = source
        .lines()
        .nth(line.saturating_sub(1))
        .and_then(|line| line.split_once('=').map(|(key, _)| key.trim()))
        .filter(|key| {
            !key.is_empty()
                && key
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
        });
    match field {
        Some(field) => format!("invalid field `{field}` at line {line}, column {column}"),
        None => format!("invalid connections document at line {line}, column {column}"),
    }
}

fn write_connections_toml(path: &Path, entries: &[SavedConnection]) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| CoreError::ConnectionsIo(e.to_string()))?;
        }
    }

    let doc = RawConnectionsDoc {
        connection: entries
            .iter()
            .map(|c| RawConnection {
                nickname: c.nickname.clone(),
                kind: c.kind.as_str().to_owned(),
                host: c.host.clone(),
                port: c.port,
                username: c.username.clone(),
                remote_root: c.remote_root.clone(),
                share: c.share.clone(),
                auto_reconnect: c.auto_reconnect,
            })
            .collect(),
    };

    let body =
        toml::to_string_pretty(&doc).map_err(|e| CoreError::ConnectionsSyntax(e.to_string()))?;
    std::fs::write(path, body).map_err(|e| CoreError::ConnectionsIo(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn sample(nickname: &str, host: &str) -> SavedConnection {
        SavedConnection {
            nickname: nickname.to_owned(),
            kind: ConnectionKind::Sftp,
            host: host.to_owned(),
            port: 22,
            username: "user".to_owned(),
            remote_root: Some("/media".to_owned()),
            share: None,
            auto_reconnect: true,
        }
    }

    fn temp_store() -> (tempfile::TempDir, ConnectionStore) {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("connections.toml");
        (dir, ConnectionStore::at(path))
    }

    #[test]
    fn round_trip_save_and_list_preserves_non_secret_fields() {
        let (_dir, store) = temp_store();
        let saved = sample("nas-media", "nas.local");
        store.save(saved.clone()).expect("save");

        let listed = store.list().expect("list");
        assert_eq!(listed, vec![saved]);

        let on_disk = fs::read_to_string(store.path()).expect("read toml");
        assert!(
            !on_disk.to_lowercase().contains("password"),
            "on-disk TOML must not contain a password field, got:\n{on_disk}"
        );
    }

    #[test]
    fn smb_round_trip_save_and_list_preserves_share_without_password() {
        let (_dir, store) = temp_store();
        let saved = SavedConnection {
            nickname: "media".to_owned(),
            kind: ConnectionKind::Smb,
            host: "atheneum".to_owned(),
            port: 0,
            username: String::new(),
            remote_root: None,
            share: Some("multimedia".to_owned()),
            auto_reconnect: true,
        };
        store.save(saved.clone()).expect("save");

        let listed = store.list().expect("list");
        assert_eq!(listed, vec![saved.clone()]);
        assert_eq!(listed[0].kind, ConnectionKind::Smb);
        assert_eq!(listed[0].share.as_deref(), Some("multimedia"));
        assert!(listed[0].auto_reconnect);

        let on_disk = fs::read_to_string(store.path()).expect("read toml");
        assert!(
            on_disk.contains("kind = \"smb\""),
            "TOML kind must be smb, got:\n{on_disk}"
        );
        assert!(
            on_disk.contains("share = \"multimedia\""),
            "TOML must persist share, got:\n{on_disk}"
        );
        assert!(
            !on_disk.to_lowercase().contains("password"),
            "on-disk TOML must not contain a password field, got:\n{on_disk}"
        );
        assert!(
            !on_disk.contains("port"),
            "SMB TOML must omit unused SFTP port, got:\n{on_disk}"
        );
        assert!(
            !on_disk.contains("username"),
            "SMB TOML must omit unused SFTP username, got:\n{on_disk}"
        );
        assert!(
            !on_disk.contains("remote_root"),
            "SMB TOML must omit unused SFTP remote_root, got:\n{on_disk}"
        );
    }

    #[test]
    fn smb_without_share_fails_loud() {
        let (_dir, store) = temp_store();
        fs::write(
            store.path(),
            r#"
[[connection]]
nickname = "media"
kind = "smb"
host = "atheneum"
auto_reconnect = true
"#,
        )
        .expect("write");
        let err = store.list().expect_err("SMB without share must fail");
        assert!(
            matches!(err, CoreError::ConnectionsSyntax(_)),
            "expected ConnectionsSyntax for missing share, got {err:?}"
        );
        let rendered = err.to_string();
        assert!(
            rendered.contains("share"),
            "error should name the missing field, got {rendered}"
        );
    }

    #[test]
    fn missing_store_lists_empty_without_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = ConnectionStore::at(dir.path().join("does-not-exist.toml"));
        let listed = store.list().expect("missing file is empty, not an error");
        assert!(listed.is_empty());
    }

    #[test]
    fn empty_existing_file_lists_empty() {
        let (_dir, store) = temp_store();
        fs::write(store.path(), "").expect("write empty");
        let listed = store.list().expect("empty document is valid");
        assert!(listed.is_empty());
    }

    #[test]
    fn malformed_toml_returns_typed_syntax_error() {
        let (_dir, store) = temp_store();
        fs::write(store.path(), "this is not [ valid toml").expect("write");
        let err = store.list().expect_err("malformed TOML must fail loud");
        assert!(
            matches!(err, CoreError::ConnectionsSyntax(_)),
            "expected ConnectionsSyntax, got {err:?}"
        );
    }

    #[test]
    fn password_field_in_toml_is_rejected() {
        let (_dir, store) = temp_store();
        fs::write(
            store.path(),
            r#"
[[connection]]
nickname = "leak"
kind = "sftp"
host = "h"
port = 22
username = "u"
password = "secret"
"#,
        )
        .expect("write");
        let err = store.list().expect_err("password field must be rejected");
        assert!(
            matches!(err, CoreError::ConnectionsSyntax(_)),
            "expected ConnectionsSyntax for unknown password field, got {err:?}"
        );
        let rendered = format!("{err:?} {err}");
        assert!(
            rendered.contains("password"),
            "reason should name the field"
        );
        assert!(
            !rendered.contains("secret"),
            "parser diagnostics must not echo forbidden credential values: {rendered}"
        );
    }

    #[test]
    fn upsert_by_nickname_keeps_single_entry_with_latest_host() {
        let (_dir, store) = temp_store();
        store
            .save(sample("nas", "old.example"))
            .expect("first save");
        store
            .save(sample("nas", "new.example"))
            .expect("upsert save");

        let listed = store.list().expect("list");
        assert_eq!(listed.len(), 1, "upsert must not duplicate nicknames");
        assert_eq!(
            listed[0].host, "new.example",
            "upsert must keep the latest host (discriminating fixture)"
        );
        assert_eq!(listed[0].nickname, "nas");
    }

    #[test]
    fn delete_removes_existing_entry() {
        let (_dir, store) = temp_store();
        store.save(sample("keep", "a.example")).expect("save keep");
        store.save(sample("drop", "b.example")).expect("save drop");
        store.delete("drop").expect("delete");

        let nicknames: Vec<_> = store
            .list()
            .expect("list")
            .into_iter()
            .map(|c| c.nickname)
            .collect();
        assert_eq!(nicknames, vec!["keep".to_owned()]);
    }

    #[test]
    fn delete_unknown_nickname_returns_not_found() {
        let (_dir, store) = temp_store();
        store.save(sample("only", "h.example")).expect("save");
        let err = store
            .delete("missing")
            .expect_err("unknown nickname must fail");
        match err {
            CoreError::ConnectionsNotFound(name) => assert_eq!(name, "missing"),
            other => panic!("expected ConnectionsNotFound, got {other:?}"),
        }
    }

    #[test]
    fn unknown_kind_on_load_returns_typed_kind_error() {
        let (_dir, store) = temp_store();
        fs::write(
            store.path(),
            r#"
[[connection]]
nickname = "nfs-share"
kind = "nfs"
host = "nas.local"
port = 2049
username = "user"
"#,
        )
        .expect("write");
        let err = store.list().expect_err("unknown kind must fail");
        match err {
            CoreError::ConnectionsKind { kind } => assert_eq!(kind, "nfs"),
            other => panic!("expected ConnectionsKind, got {other:?}"),
        }
    }

    #[test]
    fn duplicate_nicknames_in_file_fail_loud() {
        let (_dir, store) = temp_store();
        fs::write(
            store.path(),
            r#"
[[connection]]
nickname = "dup"
kind = "sftp"
host = "a.example"
port = 22
username = "u"

[[connection]]
nickname = "dup"
kind = "sftp"
host = "b.example"
port = 22
username = "u"
"#,
        )
        .expect("write");
        let err = store.list().expect_err("duplicate nicknames must fail");
        assert!(
            matches!(err, CoreError::ConnectionsSyntax(_)),
            "expected ConnectionsSyntax for duplicates, got {err:?}"
        );
    }

    #[test]
    fn default_path_ends_with_connections_toml() {
        let path = default_path().expect("data_dir resolves on CI/dev hosts");
        assert_eq!(
            path.file_name().and_then(|s| s.to_str()),
            Some("connections.toml")
        );
    }

    #[test]
    fn get_returns_saved_connection_by_nickname() {
        let (_dir, store) = temp_store();
        let saved = sample("nas", "nas.local");
        store.save(saved.clone()).expect("save");
        assert_eq!(store.get("nas").expect("get"), saved);
    }
}
