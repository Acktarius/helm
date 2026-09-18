#![allow(clippy::expect_used, clippy::panic)]
use helm_api::{Command, PaneRoute, Query, QueryResult, UnavailableCause};
use helm_core::{PaneSide, Workspace};
use helm_platform::drives::{
    DriveAccess, DriveCache, DriveEntry, DriveProbe, DriveSnapshot, SmbIdentity, VolumeKind,
};
use helm_platform::smb_network::{FakeSmbNetwork, SmbBrowseResult, SmbNetworkError};
use helm_vfs::{MountTable, VPath};
use serde_json::json;
use std::sync::{Arc, Mutex};

struct Drives(Arc<Mutex<Vec<DriveEntry>>>);
impl DriveProbe for Drives {
    fn probe(&self) -> DriveSnapshot {
        DriveSnapshot {
            entries: self.0.lock().expect("drives").clone(),
            errors: vec![],
        }
    }
}
struct MountPublic {
    entries: Arc<Mutex<Vec<DriveEntry>>>,
    public: DriveEntry,
}
impl helm_platform::opener::SystemOpener for MountPublic {
    fn open(&self, _: &std::path::Path) -> Result<(), helm_platform::opener::OpenerError> {
        panic!("unexpected local open")
    }
    fn open_url(&self, _: &str) -> Result<(), helm_platform::opener::OpenerError> {
        panic!("unexpected URL open")
    }
    fn invoke_wait(
        &self,
        argv: &[String],
        _: std::time::Duration,
    ) -> Result<(), helm_platform::opener::OpenerError> {
        assert_eq!(
            argv,
            helm_platform::smb_mount::plan_smb_mount("atheneum.local", "Public")
                .expect("plan")
                .invoke
        );
        let mut entries = self.entries.lock().expect("drives");
        assert_eq!(
            entries
                .iter()
                .filter(|entry| entry.kind == VolumeKind::Network)
                .count(),
            1,
            "Storage remains mounted while Public connects"
        );
        entries.push(self.public.clone());
        Ok(())
    }
}
fn pane_names(ws: &mut Workspace, pane: PaneSide) -> Vec<String> {
    let tab = ws.column(pane).active();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !tab.file().expect("file fixture").session().is_complete()
        && std::time::Instant::now() < deadline
    {
        std::thread::yield_now();
    }
    assert!(
        tab.file().expect("file fixture").session().is_complete(),
        "listing completes"
    );
    let query = Query::ListWindow {
        tab: tab.id(),
        offset: 0,
        len: 32,
    };
    let QueryResult::Window(window) = helm_cli::query_workspace(ws, query).expect("listing query")
    else {
        panic!("window")
    };
    window.rows.into_iter().map(|r| r.name).collect()
}
fn send(ws: &mut Workspace, id: &str, args: serde_json::Value) {
    helm_cli::execute_workspace_command(
        ws,
        Command::Execute {
            id: id.into(),
            args,
        },
    )
    .expect("command");
}
#[test]
fn share_controls_browse_disconnect_and_keep_sibling_contents() {
    let dir = tempfile::tempdir().expect("tempdir");
    let storage = dir.path().join("Storage");
    let public = dir.path().join("Public");
    for (path, marker) in [(&storage, "storage-marker"), (&public, "public-marker")] {
        std::fs::create_dir(path).expect("mkdir");
        std::fs::write(path.join(marker), marker).expect("marker");
    }
    let entries = Arc::new(Mutex::new(
        vec![(&storage, "Storage"), (&public, "Public")]
            .into_iter()
            .map(|(root, share)| DriveEntry {
                root: root.clone(),
                label: "Atheneum".into(),
                kind: VolumeKind::Network,
                access: DriveAccess::Reachable,
                total_bytes: None,
                available_bytes: None,
                smb_identity: SmbIdentity::new("atheneum.local", share),
            })
            .collect::<Vec<_>>(),
    ));
    let public_entry = entries.lock().expect("drives").pop().expect("public entry");
    entries.lock().expect("drives").push(DriveEntry {
        root: dir.path().to_path_buf(),
        label: "Safe local root".into(),
        kind: VolumeKind::System,
        access: DriveAccess::Reachable,
        total_bytes: None,
        available_bytes: None,
        smb_identity: None,
    });
    let mounts = MountTable::platform_local();
    let local = VPath::from_os_path(dir.path()).expect("path");
    let mut ws = Workspace::new_with_drives(
        mounts,
        local.clone(),
        local.clone(),
        DriveCache::new(Box::new(Drives(entries.clone()))),
    )
    .expect("workspace");
    ws.set_system_opener(Arc::new(MountPublic {
        entries: entries.clone(),
        public: public_entry,
    }));
    ws.set_connection_store(helm_core::ConnectionStore::at(
        dir.path().join("connections.toml"),
    ));
    send(
        &mut ws,
        "connections.save",
        json!({"nickname":"Saved Storage","kind":"smb","host":"atheneum.local","port":445,"username":"retained-user","remote_root":"/retained","share":"Storage","auto_reconnect":true}),
    );
    let saved_before = ws.list_saved_connections().expect("saved");
    ws.list_locations(true);
    let service = Arc::new(FakeSmbNetwork::new());
    service.push_browse(Ok(SmbBrowseResult {
        shares: vec![SmbIdentity::new("atheneum.local", "Public").expect("identity")],
        truncated: false,
    }));
    service.push_browse(Err(SmbNetworkError::AuthenticationRequired));
    let changed = entries.clone();
    service.set_disconnect_handler(move |target| {
        changed
            .lock()
            .expect("drives")
            .retain(|e| e.root != target.root);
        Ok(())
    });
    ws.set_smb_network(service.clone());
    send(
        &mut ws,
        "locations.browse_shares",
        json!({"host":"ATHENEUM.local.","request_id":1}),
    );
    let QueryResult::NetworkShares(snapshot) =
        helm_cli::query_workspace(&mut ws, Query::NetworkShares).expect("query")
    else {
        panic!("network snapshot")
    };
    assert_eq!(snapshot.servers.len(), 1);
    assert_eq!(snapshot.servers[0].shares.len(), 2);
    assert_eq!(
        snapshot.servers[0]
            .shares
            .iter()
            .find(|s| s.share == "Storage")
            .expect("Storage row")
            .saved_nicknames,
        vec!["Saved Storage"]
    );
    send(
        &mut ws,
        "locations.browse_shares",
        json!({"host":"atheneum.local","request_id":2}),
    );
    let QueryResult::NetworkShares(snapshot) =
        helm_cli::query_workspace(&mut ws, Query::NetworkShares).expect("query")
    else {
        panic!("network snapshot")
    };
    assert!(snapshot.servers[0]
        .browse
        .as_ref()
        .expect("browse state")
        .error
        .is_some());
    assert_eq!(snapshot.servers[0].shares.len(), 2);
    let storage_id = ws
        .list_locations(false)
        .into_iter()
        .find(|l| l.root == storage)
        .expect("storage")
        .id;
    send(
        &mut ws,
        "locations.open_smb_assist",
        json!({"host":"atheneum.local","share":"Public","pane":"right"}),
    );
    assert_eq!(pane_names(&mut ws, PaneSide::Right), vec!["public-marker"]);
    let public_id = ws
        .list_locations(false)
        .into_iter()
        .find(|l| l.root == public)
        .expect("public")
        .id;
    send(
        &mut ws,
        "locations.open",
        json!({"id":storage_id,"pane":"left"}),
    );
    send(
        &mut ws,
        "locations.open",
        json!({"id":public_id,"pane":"right"}),
    );
    assert_eq!(pane_names(&mut ws, PaneSide::Left), vec!["storage-marker"]);
    send(
        &mut ws,
        "view.open",
        json!({"path":VPath::from_os_path(&storage.join("storage-marker")).expect("path").display()}),
    );
    assert!(ws.viewer_session().is_some());
    send(
        &mut ws,
        "find.start",
        json!({"name":"marker","root":VPath::from_os_path(&storage).expect("root").display()}),
    );
    assert!(ws.find_session().is_some());
    let destination = dir.path().join("copy-destination");
    std::fs::create_dir(&destination).expect("destination");
    std::fs::write(destination.join("storage-marker"), "existing").expect("conflict");
    let engine = Arc::new(helm_ops::Engine::new(
        helm_vfs::MountedProvider::platform_local().as_provider(),
        |_| {},
    ));
    let job =
        engine
            .submit(helm_ops::JobSpec::new(
                helm_ops::JobRequest::Copy {
                    sources: vec![
                        VPath::from_os_path(&storage.join("storage-marker")).expect("source")
                    ],
                    destination: VPath::from_os_path(&destination).expect("destination"),
                },
                helm_api::ConflictPolicy::Ask,
            ))
            .expect("copy");
    assert_eq!(engine.wait(job), Some(helm_api::JobState::AwaitingDecision));
    ws.attach_engine(engine.clone());
    let refusal = helm_cli::execute_workspace_command(
        &mut ws,
        Command::Execute {
            id: "locations.disconnect".into(),
            args: json!({"id":storage_id}),
        },
    )
    .expect_err("busy job blocks disconnect");
    assert!(refusal.to_string().contains("finish or cancel"));
    assert!(service.disconnects().is_empty());
    assert!(
        ws.viewer_session().is_some(),
        "busy guard runs before dropping readers"
    );
    engine.cancel(job).expect("cancel");
    engine.wait(job);
    let archive_root = VPath::from_os_path(&storage.join("held.zip")).expect("archive root");
    let archive_parent = Arc::new(helm_testkit::FakeVfs::builder().dir("/").build());
    ws.mounted_provider().mount(
        archive_root.clone(),
        Arc::new(helm_vfs::ZipArchiveProvider::new(
            archive_parent,
            VPath::parse("/held.zip").expect("archive"),
        )),
    );
    assert_eq!(
        ws.mounted_provider()
            .provider_kind_at(&archive_root)
            .expect("provider"),
        helm_vfs::ProviderKind::Archive
    );
    let sibling_archive = VPath::from_os_path(&public.join("sibling.zip")).expect("archive root");
    ws.mounted_provider().mount(
        sibling_archive.clone(),
        Arc::new(helm_vfs::ZipArchiveProvider::new(
            Arc::new(helm_testkit::FakeVfs::builder().dir("/").build()),
            VPath::parse("/sibling.zip").expect("archive"),
        )),
    );
    service.push_disconnect(Err(SmbNetworkError::PermissionDenied));
    let denied = helm_cli::execute_workspace_command(
        &mut ws,
        Command::Execute {
            id: "locations.disconnect".into(),
            args: json!({"id":storage_id}),
        },
    )
    .expect_err("OS denial remains an error");
    assert!(denied.to_string().contains("denied"));
    assert!(ws.list_locations(false).iter().any(|l| l.id == storage_id));
    assert!(ws.list_locations(false).iter().any(|l| l.id == public_id));
    assert_eq!(
        ws.list_saved_connections().expect("saved after refusal"),
        saved_before
    );
    send(&mut ws, "locations.disconnect", json!({"id":storage_id}));
    assert_ne!(
        ws.mounted_provider()
            .provider_kind_at(&archive_root)
            .expect("provider"),
        helm_vfs::ProviderKind::Archive,
        "disconnect drops nested archive providers retaining the remote parent"
    );
    assert_eq!(
        ws.mounted_provider()
            .provider_kind_at(&sibling_archive)
            .expect("sibling provider"),
        helm_vfs::ProviderKind::Archive
    );
    assert!(ws.viewer_session().is_none());
    assert!(
        ws.find_session().is_none(),
        "disconnect releases selected-mount find readers and stale results"
    );
    assert_eq!(
        ws.list_saved_connections().expect("saved after disconnect"),
        saved_before
    );
    assert_eq!(pane_names(&mut ws, PaneSide::Right), vec!["public-marker"]);
    assert_eq!(service.disconnects().len(), 2);
    let QueryResult::NetworkShares(after) =
        helm_cli::query_workspace(&mut ws, Query::NetworkShares).expect("query after disconnect")
    else {
        panic!("network snapshot")
    };
    let saved_row = after.servers[0]
        .shares
        .iter()
        .find(|s| s.share == "Storage")
        .expect("saved endpoint remains after unmount");
    assert!(saved_row.mounts.is_empty());
    assert_eq!(saved_row.saved_nicknames, vec!["Saved Storage"]);

    assert!(!ws.list_locations(false).iter().any(|l| l.id == storage_id));
    assert!(ws.list_locations(false).iter().any(|l| l.id == public_id));
    // Task 2.5 (deliberate disconnect stays Unavailable): the left tab does
    // NOT navigate away to a safe local location any more — it retains its
    // destination intent as an Unavailable route, cause DeliberateDisconnect,
    // and refuses file actions until an explicit reconnect.
    let PaneRoute::Unavailable { path, cause, .. } = ws.column(PaneSide::Left).active().route()
    else {
        panic!(
            "left pane must be Unavailable after deliberate disconnect, got {:?}",
            ws.column(PaneSide::Left).active().route()
        );
    };
    assert_eq!(cause, UnavailableCause::DeliberateDisconnect);
    assert!(
        path.as_str().contains("Storage"),
        "retains the Storage destination intent, got {path:?}"
    );
    let refused = helm_cli::execute_workspace_command(
        &mut ws,
        Command::Execute {
            id: "file.copy".into(),
            args: serde_json::Value::Null,
        },
    )
    .expect_err("an Unavailable route must refuse file access");
    assert!(
        refused.to_string().contains("DeliberateDisconnect"),
        "must refuse naming the retained cause, got {refused}"
    );
    assert_eq!(
        ws.column(PaneSide::Right)
            .active()
            .file()
            .expect("file fixture")
            .path(),
        &VPath::from_os_path(&public).expect("path")
    );
    assert_eq!(
        std::fs::read_to_string(public.join("public-marker")).expect("public untouched"),
        "public-marker"
    );
}

#[test]
fn workspace_cli_exposes_the_cached_network_share_query() {
    use std::io::Write;
    use std::process::Stdio;
    let dir = tempfile::tempdir().expect("tempdir");
    let fixture = dir.path().join("drives.json");
    std::fs::write(&fixture,serde_json::to_vec(&json!([{"root":dir.path(),"label":"A readable NAS","kind":"network","smb_identity":{"host":"NAS.example.","share":"Storage"}}])).expect("json")).expect("fixture");
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_helm-cli"));
    command
        .args([
            "workspace",
            "--no-auto-reconnect",
            "--fake-credentials",
            "--root",
        ])
        .arg(dir.path())
        .arg("--drives-fixture")
        .arg(&fixture);
    for (flag, name) in [
        ("--connections-store", "connections.toml"),
        ("--settings-store", "settings.toml"),
        ("--session-store", "session.toml"),
        ("--hotlist-store", "hotlist.toml"),
    ] {
        command.arg(flag).arg(dir.path().join(name));
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("CLI");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(b"exec locations.list {\"refresh\":true}\nquery network-shares\n")
        .expect("script");
    let output = child.wait_with_output().expect("CLI output");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("stdout");
    let value = stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find(|value| value.get("NetworkShares").is_some())
        .expect("network query JSON");
    assert_eq!(value["NetworkShares"]["servers"][0]["host"], "nas.example");
    assert_eq!(
        value["NetworkShares"]["servers"][0]["shares"][0]["share"],
        "Storage"
    );
    assert_eq!(
        value["NetworkShares"]["servers"][0]["shares"][0]["mounts"]
            .as_array()
            .expect("mounts")
            .len(),
        1
    );
}

struct SnapshotProbe(Arc<Mutex<DriveSnapshot>>);
impl DriveProbe for SnapshotProbe {
    fn probe(&self) -> DriveSnapshot {
        self.0.lock().expect("snapshot").clone()
    }
}
struct NetworkFixture {
    ws: Workspace,
    vfs: Arc<helm_testkit::FakeVfs>,
    service: Arc<FakeSmbNetwork>,
    snapshot: Arc<Mutex<DriveSnapshot>>,
}
impl NetworkFixture {
    fn new() -> Self {
        let vfs = Arc::new(
            helm_testkit::FakeVfs::builder()
                .dir("/nas")
                .dir("/nas/Storage")
                .dir("/sibling")
                .dir("/sibling/Public")
                .dir("/other")
                .dir("/destination")
                .dir("/destination/nas")
                .file_with_content("/nas/Storage/marker", b"storage".to_vec())
                .file_with_content("/sibling/Public/marker", b"public".to_vec())
                .file_with_content("/blocker/source", b"blocker".to_vec())
                .dir("/blocker/dst")
                .dir("/destination/nas/Storage")
                .file_with_content("/other/source", b"other".to_vec())
                .dir("/other-destination")
                .build(),
        );
        let snapshot = Arc::new(Mutex::new(DriveSnapshot {
            entries: [
                ("/", None),
                ("/nas/Storage", Some("Storage")),
                ("/sibling/Public", Some("Public")),
                ("/destination/nas/Storage", Some("Destination")),
            ]
            .into_iter()
            .map(|(root, share)| DriveEntry {
                root: root.into(),
                label: root.into(),
                kind: if share.is_some() {
                    VolumeKind::Network
                } else {
                    VolumeKind::System
                },
                access: DriveAccess::Reachable,
                total_bytes: None,
                available_bytes: None,
                smb_identity: share.and_then(|share| SmbIdentity::new("nas.example", share)),
            })
            .collect(),
            errors: vec![],
        }));
        let mut mounts = MountTable::new();
        mounts.mount(VPath::root(), vfs.clone());
        let mut ws = Workspace::new_with_drives(
            mounts,
            VPath::root(),
            VPath::root(),
            DriveCache::new(Box::new(SnapshotProbe(snapshot.clone()))),
        )
        .expect("workspace");
        ws.list_locations(true);
        let service = Arc::new(FakeSmbNetwork::new());
        let changed = snapshot.clone();
        service.set_disconnect_handler(move |target| {
            changed
                .lock()
                .expect("snapshot")
                .entries
                .retain(|entry| entry.root != target.root);
            Ok(())
        });
        ws.set_smb_network(service.clone());
        Self {
            ws,
            vfs,
            service,
            snapshot,
        }
    }
    fn location(&self, share: &str) -> String {
        self.ws
            .list_locations(false)
            .into_iter()
            .find(|location| {
                location
                    .smb_identity
                    .as_ref()
                    .is_some_and(|identity| identity.share == share)
            })
            .expect("share")
            .id
    }
    fn disconnect(&mut self, id: &str) -> Result<Option<QueryResult>, helm_cli::CliError> {
        helm_cli::execute_workspace_command(
            &mut self.ws,
            Command::Execute {
                id: "locations.disconnect".into(),
                args: json!({"id":id}),
            },
        )
    }
}
struct ReleaseGate(helm_testkit::HangGate);
impl Drop for ReleaseGate {
    fn drop(&mut self) {
        self.0.release();
    }
}

#[test]
fn queued_parent_move_refuses_disconnect_before_reader_cleanup_and_allows_sibling() {
    use helm_api::{ConflictPolicy, JobState};
    use helm_ops::{Engine, JobRequest, JobSpec};
    let vp = |path: &str| VPath::parse(path).expect("path");
    let mut fixture = NetworkFixture::new();
    let storage = fixture.location("Storage");
    let public = fixture.location("Public");
    let destination = fixture.location("Destination");
    send(
        &mut fixture.ws,
        "locations.open",
        json!({"id":storage,"pane":"left"}),
    );
    send(
        &mut fixture.ws,
        "view.open",
        json!({"path":"/nas/Storage/marker"}),
    );
    let (rule, gate) = helm_testkit::FaultRule::hang(helm_testkit::OpKind::Read);
    // Keep the blocked provider separate: FakeVfs fault gates hold its fault
    // scheduler lock, while queue submission still needs to scan other paths.
    let blocker_vfs = Arc::new(
        helm_testkit::FakeVfs::builder()
            .file_with_content("/source", b"blocker".to_vec())
            .dir("/dst")
            .build(),
    );
    blocker_vfs.schedule(rule.on_path(&vp("/source")));
    let mut engine_mounts = MountTable::new();
    engine_mounts.mount(VPath::root(), fixture.vfs.clone());
    engine_mounts.mount(vp("/blocker"), blocker_vfs);
    let engine = Arc::new(Engine::new(
        helm_vfs::MountedProvider::new(engine_mounts).as_provider(),
        |_| {},
    ));
    fixture.ws.attach_engine(engine.clone());
    let release = ReleaseGate(gate);
    let blocker = engine
        .submit(JobSpec::new(
            JobRequest::Copy {
                sources: vec![vp("/blocker/source")],
                destination: vp("/blocker/dst"),
            },
            ConflictPolicy::Fail,
        ))
        .expect("blocker");
    assert!(
        release
            .0
            .wait_until_entered(std::time::Duration::from_secs(5)),
        "worker occupies the only queue slot"
    );
    let sibling = engine
        .submit(JobSpec::new(
            JobRequest::Move {
                sources: vec![vp("/other")],
                destination: vp("/other-destination"),
            },
            ConflictPolicy::Fail,
        ))
        .expect("sibling move");
    let parent = engine
        .submit(JobSpec::new(
            JobRequest::Move {
                sources: vec![vp("/nas")],
                destination: vp("/destination"),
            },
            ConflictPolicy::Fail,
        ))
        .expect("parent directory merge");
    assert_eq!(
        engine.job(parent).expect("parent job").state,
        JobState::Queued
    );
    assert_eq!(
        engine.job(parent).expect("parent job").progress.items_total,
        1,
        "move scan has not expanded the directory merge"
    );
    assert_eq!(
        engine.job(sibling).expect("sibling job").state,
        JobState::Queued
    );
    fixture
        .disconnect(&public)
        .expect("unrelated share remains eligible");
    let calls = fixture.service.disconnects();
    let error = fixture
        .disconnect(&storage)
        .expect_err("queued ancestor move needs Storage");
    assert!(error.to_string().contains("finish or cancel"));
    assert_eq!(
        fixture.service.disconnects(),
        calls,
        "busy guard precedes native invocation"
    );
    assert_eq!(
        fixture
            .ws
            .column(PaneSide::Left)
            .active()
            .file()
            .expect("file fixture")
            .path(),
        &vp("/nas/Storage")
    );
    assert!(
        fixture.ws.viewer_session().is_some(),
        "busy guard precedes reader cleanup"
    );
    fixture
        .disconnect(&destination)
        .expect_err("queued merge target ancestor also needs its mounted child");
    assert_eq!(fixture.service.disconnects(), calls);
    engine.cancel(parent).expect("cancel parent");
    engine.cancel(sibling).expect("cancel sibling");
    release.0.release();
    assert_eq!(engine.wait(blocker), Some(JobState::Completed));
}

#[test]
fn unrelated_offline_mount_does_not_hide_confirmed_selected_share_removal() {
    let mut fixture = NetworkFixture::new();
    let storage = fixture.location("Storage");
    fixture.snapshot.lock().expect("snapshot").errors.push(
        helm_platform::PlatformError::DriveUnavailable {
            root: "/offline-nas".into(),
            reason: "unrelated offline share".into(),
        },
    );
    fixture
        .disconnect(&storage)
        .expect("selected mount removal confirmed despite unrelated error");
    assert!(!fixture
        .ws
        .list_locations(false)
        .iter()
        .any(|location| location.id == storage));
    assert_eq!(fixture.service.disconnects().len(), 1);
}

#[test]
fn selected_mount_and_global_probe_errors_still_refuse_disconnect_confirmation() {
    use helm_platform::PlatformError;
    for error in [
        PlatformError::DriveUnavailable {
            root: "/nas/Storage".into(),
            reason: "selected root could not be inspected".into(),
        },
        PlatformError::DriveInspectionInconclusive {
            root: "/nas/Storage".into(),
            reason: "selected inspection uncertain".into(),
        },
        PlatformError::DriveSpaceUnavailable {
            root: "/nas/Storage".into(),
            reason: "selected root probe failed".into(),
        },
        PlatformError::DriveUnavailable {
            root: "unknown probe scope".into(),
            reason: "cannot identify failing root".into(),
        },
        PlatformError::Unimplemented,
    ] {
        let mut fixture = NetworkFixture::new();
        let storage = fixture.location("Storage");
        fixture
            .snapshot
            .lock()
            .expect("snapshot")
            .errors
            .push(error);
        let error = fixture
            .disconnect(&storage)
            .expect_err("selected or unknown probe error cannot confirm removal");
        assert!(error.to_string().contains("did not confirm removal"));
        assert_eq!(fixture.service.disconnects().len(), 1);
    }
}
