//! Connections product-loop autorun harness (`HELM_UI_AUTORUN=connections`).
//!
//! Starts an embedded SFTP fixture, isolates connections.toml + known_hosts,
//! injects fake credentials via env (consumed by [`crate::state::ShellState`]),
//! and exposes fixture facts to the frontend for the full loop.

use std::path::PathBuf;
use std::sync::Mutex;

use helm_vfs::sftp_fixture::{FixtureNode, FixtureServer, FIXTURE_PASS, FIXTURE_USER};

use crate::acceptance::CONNECTIONS_UI_OK;

const MARKER: &str = "remote-marker.txt";
const NICKNAME: &str = "autorun-fixture";

struct ConnectionsFixture {
    _server: FixtureServer,
    /// Kept so the workdir is not deleted while the process runs.
    _workdir: PathBuf,
    host: String,
    port: u16,
    user: String,
    password: String,
    marker: String,
    nickname: String,
    known_hosts: PathBuf,
    mismatch_known_hosts: PathBuf,
    connections_file: PathBuf,
}

static FIXTURE: Mutex<Option<ConnectionsFixture>> = Mutex::new(None);

/// Prepare env + fixture **before** [`crate::ShellState::open`].
///
/// Sets `HELM_CONNECTIONS_FILE` and `HELM_FAKE_CREDENTIALS` so the workspace
/// attaches an isolated empty store and a fake keychain.
pub(crate) fn prepare_before_shell_open() -> Result<(), String> {
    let workdir =
        std::env::temp_dir().join(format!("helm-connections-autorun-{}", std::process::id()));
    std::fs::create_dir_all(&workdir).map_err(|e| format!("connections autorun workdir: {e}"))?;
    let connections_file = workdir.join("connections.toml");
    let known_hosts = workdir.join("known_hosts");
    let mismatch_known_hosts = workdir.join("known_hosts.mismatch");

    let server = FixtureServer::start(&[(MARKER, FixtureNode::File(b"e2e-ok"))]);
    let foreign = FixtureServer::start(&[("x.txt", FixtureNode::File(b"x"))]);

    // Empty known_hosts → first connect yields HostKeyUntrusted (TOFU).
    std::fs::write(&known_hosts, "").map_err(|e| format!("write known_hosts: {e}"))?;

    // Foreign key under this server's host:port → HostKeyMismatch on connect.
    let host = server.addr().ip().to_string();
    let port = server.addr().port();
    let foreign_key = foreign
        .host_public_key()
        .to_openssh()
        .map_err(|e| format!("encode foreign key: {e}"))?;
    std::fs::write(
        &mismatch_known_hosts,
        format!("[{host}]:{port} {foreign_key}\n"),
    )
    .map_err(|e| format!("write mismatch known_hosts: {e}"))?;
    drop(foreign);

    std::env::set_var(
        crate::connections_file::CONNECTIONS_FILE_ENV,
        &connections_file,
    );
    std::env::set_var("HELM_FAKE_CREDENTIALS", "1");

    let fixture = ConnectionsFixture {
        _server: server,
        _workdir: workdir,
        host,
        port,
        user: FIXTURE_USER.to_owned(),
        password: FIXTURE_PASS.to_owned(),
        marker: MARKER.to_owned(),
        nickname: NICKNAME.to_owned(),
        known_hosts,
        mismatch_known_hosts,
        connections_file,
    };

    let mut slot = FIXTURE
        .lock()
        .map_err(|_| "connections fixture lock poisoned".to_owned())?;
    *slot = Some(fixture);
    Ok(())
}

fn with_fixture<T>(f: impl FnOnce(&ConnectionsFixture) -> T) -> Result<T, String> {
    let slot = FIXTURE
        .lock()
        .map_err(|_| "connections fixture lock poisoned".to_owned())?;
    let fixture = slot
        .as_ref()
        .ok_or_else(|| "connections autorun fixture was not prepared".to_owned())?;
    Ok(f(fixture))
}

/// Fixture facts the frontend needs to drive save/connect/TOFU/mismatch.
#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConnectionsAutorunFixtureInfo {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: String,
    pub marker: String,
    pub nickname: String,
    pub known_hosts_path: String,
    pub mismatch_known_hosts_path: String,
    pub connections_file: String,
}

/// What the frontend observed while driving the connections product loop.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConnectionsAutorunResult {
    pub ok: bool,
    pub saved: bool,
    pub connected: bool,
    pub credential_present: bool,
    pub remote_listing_ok: bool,
    pub disconnected: bool,
    pub deleted: bool,
    pub mismatch_refused: bool,
    pub tofu_accepted: bool,
}

#[tauri::command]
pub(crate) fn connections_autorun_requested() -> bool {
    crate::acceptance::autorun_mode() == crate::acceptance::AutorunMode::Connections
}

#[tauri::command]
pub(crate) fn connections_autorun_fixture() -> Result<ConnectionsAutorunFixtureInfo, String> {
    with_fixture(|f| ConnectionsAutorunFixtureInfo {
        host: f.host.clone(),
        port: f.port,
        user: f.user.clone(),
        password: f.password.clone(),
        marker: f.marker.clone(),
        nickname: f.nickname.clone(),
        known_hosts_path: f.known_hosts.display().to_string(),
        mismatch_known_hosts_path: f.mismatch_known_hosts.display().to_string(),
        connections_file: f.connections_file.display().to_string(),
    })
}

/// Receive what the frontend observed and exit with CONNECTIONS_UI_OK or failure.
#[tauri::command]
pub(crate) fn report_connections_result(result: ConnectionsAutorunResult) {
    if result.ok {
        println!(
            "{CONNECTIONS_UI_OK} saved={} connected={} credential={} listing={} \
             disconnected={} deleted={} tofu={} mismatch_refused={}",
            result.saved,
            result.connected,
            result.credential_present,
            result.remote_listing_ok,
            result.disconnected,
            result.deleted,
            result.tofu_accepted,
            result.mismatch_refused
        );
    } else {
        eprintln!(
            "helm-desktop connections autorun: loop not proven \
             (saved={}, connected={}, credential={}, listing={}, disconnected={}, deleted={}, \
             tofu={}, mismatch_refused={})",
            result.saved,
            result.connected,
            result.credential_present,
            result.remote_listing_ok,
            result.disconnected,
            result.deleted,
            result.tofu_accepted,
            result.mismatch_refused
        );
    }
    use std::io::Write;
    let _ = std::io::stdout().flush();
    std::process::exit(i32::from(!result.ok));
}

#[cfg(test)]
mod tests {
    use super::ConnectionsAutorunResult;

    #[test]
    fn connections_result_deserializes_exact_camel_case_fields() {
        let result: ConnectionsAutorunResult = serde_json::from_value(serde_json::json!({
            "ok": true,
            "saved": false,
            "connected": true,
            "credentialPresent": false,
            "remoteListingOk": true,
            "disconnected": false,
            "deleted": true,
            "mismatchRefused": false,
            "tofuAccepted": true
        }))
        .expect("the frontend result payload should deserialize");

        assert!(result.ok);
        assert!(!result.saved);
        assert!(result.connected);
        assert!(!result.credential_present);
        assert!(result.remote_listing_ok);
        assert!(!result.disconnected);
        assert!(result.deleted);
        assert!(!result.mismatch_refused);
        assert!(result.tofu_accepted);
    }
}
