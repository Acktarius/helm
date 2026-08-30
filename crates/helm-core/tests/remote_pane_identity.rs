#![allow(clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use helm_api::{ProviderKind, Query, QueryResult};
use helm_core::{
    build_registry, default_keymap, handle_query, sftp_location_id, AutoReconnectOptions,
    ConnectionKind, ConnectionStore, Location, LocationKind, PaneSide, SavedConnection, Workspace,
};
use helm_platform::credentials::{
    sftp_account, CredentialStore, FakeCredentialStore, SFTP_SERVICE,
};
use helm_vfs::sftp_fixture::{FixtureNode, FixtureServer, FIXTURE_PASS, FIXTURE_USER};
use helm_vfs::{LocalProvider, MountTable, SftpConnectOptions, VPath, VfsProvider};

fn local_workspace() -> (tempfile::TempDir, Workspace) {
    let local = tempfile::tempdir().expect("local tempdir");
    let provider = Arc::new(LocalProvider::new(local.path().to_path_buf()));
    let mut mounts = MountTable::new();
    mounts.mount(
        VPath::root(),
        provider as Arc<dyn VfsProvider + Send + Sync>,
    );
    let workspace = Workspace::new(mounts, VPath::root(), VPath::root()).expect("local workspace");
    (local, workspace)
}

fn saved_connection(
    nickname: &str,
    server: &FixtureServer,
    remote_root: &str,
    auto_reconnect: bool,
) -> SavedConnection {
    SavedConnection {
        nickname: nickname.to_owned(),
        kind: ConnectionKind::Sftp,
        host: server.addr().ip().to_string(),
        port: server.addr().port(),
        username: FIXTURE_USER.to_owned(),
        remote_root: Some(remote_root.to_owned()),
        auto_reconnect,
    }
}

fn seed_saved_connection(
    workspace: &mut Workspace,
    server: &FixtureServer,
    saved: SavedConnection,
) -> tempfile::TempDir {
    let directory = tempfile::tempdir().expect("connection store tempdir");
    let store = ConnectionStore::at(directory.path().join("connections.toml"));
    store.save(saved).expect("save connection");
    workspace.set_connection_store(store);

    let credentials = Arc::new(FakeCredentialStore::new());
    credentials
        .set(
            SFTP_SERVICE,
            &sftp_account(
                FIXTURE_USER,
                &server.addr().ip().to_string(),
                server.addr().port(),
            ),
            FIXTURE_PASS,
        )
        .expect("seed fixture credential");
    workspace.set_credential_store(credentials);
    directory
}

fn query_pane_chrome(
    workspace: &mut Workspace,
    tab: helm_api::TabId,
) -> helm_api::PaneChromeSnapshot {
    let result = handle_query(
        Some(workspace),
        &build_registry().expect("registry"),
        &default_keymap().expect("keymap"),
        Query::PaneChrome { tab },
    )
    .expect("pane chrome query");
    match result {
        QueryResult::PaneChrome(chrome) => chrome,
        other => panic!("expected PaneChrome, got {other:?}"),
    }
}

#[test]
fn direct_sftp_labels_omit_only_the_default_port() {
    let default = Location::sftp("alice", "files.test", 22, "/data");
    let alternate = Location::sftp("alice", "files.test", 2222, "/data");

    assert_eq!(default.label, "alice@files.test");
    assert_eq!(alternate.label, "alice@files.test:2222");
    assert_eq!(default.kind, LocationKind::Remote);
    assert_eq!(
        alternate.id,
        sftp_location_id("alice", "files.test", 2222, "/data")
    );
}

#[test]
fn saved_connect_and_auto_reconnect_keep_the_nickname_on_the_mounted_location() {
    let server = FixtureServer::start(&[("marker.txt", FixtureNode::File(b"saved"))]);
    let (_local, mut workspace) = local_workspace();
    let nickname = "Team Vault";
    let saved = saved_connection(nickname, &server, "/", true);
    let expected_id = sftp_location_id(
        &saved.username,
        &saved.host,
        saved.port,
        saved.remote_root.as_deref().expect("remote root"),
    );
    let _store_directory = seed_saved_connection(&mut workspace, &server, saved);
    let options = AutoReconnectOptions {
        insecure_accept_any_host_key: true,
        ..AutoReconnectOptions::default()
    };

    let connected_id = workspace
        .connect_saved(nickname, &options)
        .expect("connect saved");
    assert_eq!(connected_id, expected_id);
    let mounted = workspace
        .list_locations(false)
        .into_iter()
        .find(|location| location.id == expected_id)
        .expect("saved mounted location");
    assert_eq!(mounted.label, nickname);
    let mount_path = VPath::from_os_path(&mounted.root).expect("mount path");
    assert_eq!(
        workspace
            .mounted_provider()
            .provider_kind_at(&mount_path)
            .expect("mounted provider kind"),
        helm_vfs::ProviderKind::Sftp
    );

    workspace
        .disconnect_location(&expected_id)
        .expect("disconnect saved location");
    let report = workspace.run_auto_reconnect(&options);
    assert_eq!(report.connected_nicknames, vec![nickname.to_owned()]);
    assert!(report.failures.is_empty(), "failures={:?}", report.failures);
    assert_eq!(
        workspace
            .list_locations(false)
            .into_iter()
            .find(|location| location.id == expected_id)
            .expect("auto-reconnected location")
            .label,
        nickname
    );
}

#[test]
fn pane_chrome_query_uses_the_longest_mounted_sftp_location_below_its_root() {
    let server = FixtureServer::start(&[(
        "nested",
        FixtureNode::Dir(&[("child", FixtureNode::Dir(&[]))]),
    )]);
    let (_local, mut workspace) = local_workspace();
    let host = server.addr().ip().to_string();
    let port = server.addr().port();

    let direct_id = workspace
        .connect_sftp(SftpConnectOptions {
            host: host.clone(),
            port,
            username: FIXTURE_USER.to_owned(),
            password: FIXTURE_PASS.to_owned(),
            remote_root: "/".to_owned(),
            insecure_accept_any_host_key: true,
            accept_new_host_key: false,
            known_hosts_path: None,
        })
        .expect("connect direct root");
    let direct = workspace
        .list_locations(false)
        .into_iter()
        .find(|location| location.id == direct_id)
        .expect("direct location");

    let nickname = "Nested Vault";
    let saved = saved_connection(nickname, &server, "/nested", false);
    let _store_directory = seed_saved_connection(&mut workspace, &server, saved);
    let nested_id = workspace
        .connect_saved(
            nickname,
            &AutoReconnectOptions {
                insecure_accept_any_host_key: true,
                ..AutoReconnectOptions::default()
            },
        )
        .expect("connect nested saved location");
    let nested = workspace
        .list_locations(false)
        .into_iter()
        .find(|location| location.id == nested_id)
        .expect("nested location");
    assert!(nested.root.starts_with(&direct.root));
    assert_ne!(nested.label, direct.label);

    workspace
        .open_location(&nested_id, PaneSide::Right)
        .expect("open nested mount");
    let mut child_path = VPath::from_os_path(&nested.root).expect("nested mount path");
    child_path.push(helm_vfs::VfsName::from("child"));
    workspace
        .navigate(PaneSide::Right, child_path.clone())
        .expect("navigate below nested mount");
    let tab = workspace.column(PaneSide::Right).active().id();

    let chrome = query_pane_chrome(&mut workspace, tab);
    assert_eq!(chrome.path.as_str(), child_path.display());
    assert_eq!(chrome.provider_kind, ProviderKind::Sftp);
    assert_eq!(chrome.provider_label, nickname);
}
