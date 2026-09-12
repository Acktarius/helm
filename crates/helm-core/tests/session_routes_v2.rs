use helm_api::{NetworkRouteView, PaneRoute, RemoteRouteIdentity};
use helm_core::{Session, SessionStore, TabSession};

#[test]
fn session_routes_v2_round_trip_and_legacy_reads() {
    let dir = tempfile::tempdir().unwrap();
    let store = SessionStore::at(dir.path().join("session.toml"));
    let mut session = Session {
        quick_view_enabled: true,
        ..Session::default()
    };
    session.left.tabs[0].route = PaneRoute::File {
        path: "/mnt/team/reports".into(),
        remote: Some(RemoteRouteIdentity::Smb {
            host: "nas.example".into(),
            share: "Team".into(),
            relative_path: "reports".into(),
        }),
    };
    session.left.tabs[0].cursor_name = Some("budget.csv".into());
    session.left.tabs[0].selected_names = vec!["budget.csv".into()];
    session.left.tabs[0].sort_key = helm_api::SortKey::Size;
    session.left.tabs[0].show_hidden = true;
    session.left.tabs[0].history_back = vec![PaneRoute::Network {
        view: NetworkRouteView::Nearby,
        filter: "nas".into(),
        cursor: Some("server:nas.example".into()),
    }];
    session.right.tabs.push(TabSession {
        route: PaneRoute::Server {
            host: "nas.example".into(),
            filter: "team".into(),
            cursor: Some("share:team".into()),
        },
        ..TabSession::default()
    });
    session.right.active_tab = 1;
    let encoded = store.encode_v2(&session).unwrap();
    assert!(encoded.contains("version = 2"));
    store.save(&session).unwrap();
    assert_eq!(store.load().unwrap(), session);
    store.save(&session).unwrap();
    assert_eq!(store.load().unwrap(), session);
    std::fs::write(store.path(), "version = 1\n[[left.tabs]]\npath = '/legacy'\nhistory_back = ['/older']\ncursor_name = 'x'\nshow_hidden = true\n").unwrap();
    let legacy = store.load().unwrap();
    assert_eq!(legacy.left.tabs[0].route, PaneRoute::file("/legacy"));
    assert_eq!(
        legacy.left.tabs[0].history_back,
        vec![PaneRoute::file("/older")]
    );
    assert!(legacy.left.tabs[0].show_hidden);
    assert_eq!(legacy.left.tabs[0].cursor_name.as_deref(), Some("x"));
}

#[test]
fn session_routes_v2_rejects_unknown_and_malformed_routes() {
    let dir = tempfile::tempdir().unwrap();
    let store = SessionStore::at(dir.path().join("session.toml"));
    for route in [
        "kind = 'unknown'",
        "kind = 'server'\nhost = 'user@nas'\nfilter = ''",
        "kind = 'file'\npath = '/a'\npassword = 'secret'",
    ] {
        std::fs::write(
            store.path(),
            format!("version = 2\n[[left.tabs]]\n[left.tabs.route]\n{route}\n"),
        )
        .unwrap();
        assert!(store.load().is_err(), "accepted {route}");
    }
}

#[test]
fn session_routes_v2_bounds_history_and_preserves_existing_store_on_refused_save() {
    let dir = tempfile::tempdir().unwrap();
    let store = SessionStore::at(dir.path().join("session.toml"));
    let history: Vec<_> = (0..137)
        .map(|i| PaneRoute::file(format!("/entry-{i}")))
        .collect();
    let mut session = Session::default();
    session.left.tabs[0].history_back = history.clone();
    session.left.tabs[0].history_forward = history.clone();
    let encoded = store.encode_v2(&session).unwrap();
    std::fs::write(store.path(), &encoded).unwrap();
    let loaded = store.load().unwrap();
    let expected = &history[history.len() - 100..];
    assert_eq!(loaded.left.tabs[0].history_back, expected);
    assert_eq!(loaded.left.tabs[0].history_forward, expected);
    store.save(&loaded).unwrap();
    assert_eq!(store.load().unwrap(), loaded);
    for source in ["version = 99\n", "version = ["] {
        std::fs::write(store.path(), source).unwrap();
        assert!(store.load().is_err());
        assert!(store.save(&Session::default()).is_err());
        assert_eq!(std::fs::read_to_string(store.path()).unwrap(), source);
    }
}

#[test]
fn session_routes_v2_route_without_version_two_is_not_a_legacy_path() {
    let dir = tempfile::tempdir().unwrap();
    let store = SessionStore::at(dir.path().join("session.toml"));
    for prefix in ["version = 1\n", ""] {
        let source = format!(
            "{prefix}[[left.tabs]]\n[left.tabs.route]\nkind = 'network'\nview = 'nearby'\n"
        );
        std::fs::write(store.path(), &source).unwrap();
        assert!(
            store.load().is_err(),
            "typed route without v2 must not become root"
        );
        assert_eq!(std::fs::read_to_string(store.path()).unwrap(), source);
    }
}

#[test]
fn session_routes_v2_review_unreadable_bytes_are_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let store = SessionStore::at(dir.path().join("session.toml"));
    let original = b"version = 1\n\xff\xfe";
    std::fs::write(store.path(), original).unwrap();
    let result = store.save(&Session::default());
    assert!(
        matches!(result, Err(helm_core::SessionError::Io { .. })),
        "unreadable store must fail with Io, got {result:?}"
    );
    assert_eq!(std::fs::read(store.path()).unwrap(), original);
}

fn assert_typed_remote_decoy_refused(position: &str) -> Result<(), Box<dyn std::error::Error>> {
    use helm_core::Workspace;
    use helm_vfs::{MountTable, VPath};
    use std::sync::Arc;
    let dir = tempfile::tempdir()?;
    let store = SessionStore::at(dir.path().join("session.toml"));
    let remote = PaneRoute::File {
        path: "/mnt/team".into(),
        remote: Some(RemoteRouteIdentity::Smb {
            host: "nas.example".into(),
            share: "Team".into(),
            relative_path: "".into(),
        }),
    };
    let mut session = Session::default();
    session.left.tabs[0].cursor_name = Some("budget.csv".into());
    session.left.tabs[0].selected_names = vec!["budget.csv".into()];
    match position {
        "current" => session.left.tabs[0].route = remote,
        "back" => session.left.tabs[0].history_back.push(remote),
        "forward" => session.left.tabs[0].history_forward.push(remote),
        _ => unreachable!("fixture position"),
    }
    let encoded = store.encode_v2(&session)?;
    std::fs::write(store.path(), &encoded)?;
    let local_decoy = helm_testkit::FakeVfs::builder()
        .dir("/")
        .dir("/mnt")
        .dir("/mnt/team")
        .file_with_content("/mnt/team/budget.csv", b"unrelated local document".to_vec())
        .file_with_content("/budget.csv", b"unrelated root document".to_vec())
        .build();
    let mut mounts = MountTable::new();
    mounts.mount(VPath::root(), Arc::new(local_decoy));
    let result = Workspace::open_from_session(mounts, store.clone(), VPath::root());
    assert!(
        matches!(result, Err(helm_core::CoreError::InvalidArguments { ref id, ref message }) if id == "session.restore" && message.contains("remote")),
        "typed remote {position} must be refused before local restoration"
    );
    assert_eq!(std::fs::read_to_string(store.path())?, encoded);
    Ok(())
}

#[test]
fn session_routes_v2_review_remote_current_cannot_open_local_decoy() {
    assert_typed_remote_decoy_refused("current").unwrap();
}
#[test]
fn session_routes_v2_review_remote_back_cannot_become_local_history() {
    assert_typed_remote_decoy_refused("back").unwrap();
}
#[test]
fn session_routes_v2_review_remote_forward_cannot_become_local_history() {
    assert_typed_remote_decoy_refused("forward").unwrap();
}

#[test]
fn session_routes_v2_migration_backup_and_interrupted_retry() {
    let dir = tempfile::tempdir().unwrap();
    let store = SessionStore::at(dir.path().join("session.toml"));
    let backup = dir.path().join("session.toml.v1.bak");
    let original = "# retain original comments\n[[left.tabs]]\npath = '/legacy'\n";
    std::fs::write(store.path(), original).unwrap();
    let session = store.load().unwrap();
    // An interrupted temporary write must leave the legacy store readable.
    let tmp = dir.path().join("session.toml.tmp");
    std::fs::create_dir(&tmp).unwrap();
    assert!(store.save(&session).is_err());
    assert_eq!(std::fs::read_to_string(store.path()).unwrap(), original);
    std::fs::remove_dir(&tmp).unwrap();
    // A partial backup temp is replaceable; an unrelated published backup is not.
    std::fs::write(dir.path().join("session.toml.v1.bak.tmp"), "partial").unwrap();
    std::fs::write(&backup, "unrelated").unwrap();
    assert!(store.save(&session).is_err());
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), "unrelated");
    assert_eq!(std::fs::read_to_string(store.path()).unwrap(), original);
    std::fs::remove_file(&backup).unwrap();
    let backup_tmp = dir.path().join("session.toml.v1.bak.tmp");
    std::fs::remove_file(&backup_tmp).unwrap();
    std::fs::create_dir(&backup_tmp).unwrap();
    assert!(store.save(&session).is_err());
    assert_eq!(std::fs::read_to_string(store.path()).unwrap(), original);
    assert!(!backup.exists());
    std::fs::remove_dir(&backup_tmp).unwrap();
    store.save(&session).unwrap();
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), original);
    assert!(
        std::fs::read_to_string(store.path())
            .unwrap()
            .contains("version = 2")
    );
    assert_eq!(SessionStore::at(store.path()).load().unwrap(), session);
    // Retry after the backup was published but before session replacement.
    std::fs::write(store.path(), original).unwrap();
    store.save(&session).unwrap();
    store.save(&Session::default()).unwrap();
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), original);
}

#[test]
fn session_routes_v2_invalid_route_save_cannot_persist_credentials() {
    let dir = tempfile::tempdir().unwrap();
    let store = SessionStore::at(dir.path().join("session.toml"));
    store.save(&Session::default()).unwrap();
    let original = std::fs::read(store.path()).unwrap();
    let mut session = Session::default();
    session.left.tabs[0].route = PaneRoute::Server {
        host: "user:password@nas.example".into(),
        filter: String::new(),
        cursor: None,
    };
    assert!(store.save(&session).is_err());
    assert_eq!(std::fs::read(store.path()).unwrap(), original);
    assert!(!dir.path().join("session.toml.tmp").exists());
}
