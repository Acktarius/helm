#![allow(clippy::expect_used, clippy::panic)]

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use helm_api::{ApiErrorKind, Command, DiscoveredKind, Query, QueryResult};
use helm_core::{build_registry, default_keymap, handle_command, handle_query, Workspace};
use helm_platform::discovery::{
    DiscoveredService, DiscoveryError, DiscoveryProbe, DiscoverySnapshot, FakeDiscovery,
    SERVICE_TYPE_SFTP_SSH, SERVICE_TYPE_SMB,
};
use helm_testkit::FakeVfs;
use helm_vfs::{MountTable, VPath};
use serde_json::json;

#[derive(Debug)]
struct CountingDiscovery {
    snapshot: DiscoverySnapshot,
    calls: AtomicUsize,
}

impl DiscoveryProbe for CountingDiscovery {
    fn browse(&self, _timeout: Duration) -> DiscoverySnapshot {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.snapshot.clone()
    }
}

fn service(
    instance_name: String,
    service_type: &str,
    host: String,
    port: u16,
) -> DiscoveredService {
    DiscoveredService {
        instance_name,
        service_type: service_type.into(),
        host,
        port,
        txt: HashMap::new(),
    }
}

fn workspace() -> Workspace {
    let vfs = FakeVfs::builder().dir("/").build();
    let mut mounts = MountTable::new();
    mounts.mount(VPath::from_segments(Vec::new()), Arc::new(vfs));
    Workspace::new(
        mounts,
        VPath::parse("/").expect("left root"),
        VPath::parse("/").expect("right root"),
    )
    .expect("workspace")
}

#[test]
fn discover_command_replaces_a_bounded_observable_snapshot_and_query_only_reads() {
    let mut services = Vec::new();
    for index in 0..(helm_core::MAX_DISCOVERED_LOCATIONS + 3) {
        services.push(service(
            format!("node-{index:03}"),
            SERVICE_TYPE_SFTP_SSH,
            format!("node-{index:03}.local."),
            22,
        ));
    }
    // Same dedupe key after host normalization, but deliberately different raw
    // values. The deterministic full-record tie-break must retain one stable
    // winner rather than whichever duplicate the probe happened to return first.
    let duplicate_loser = service(
        "aaa-shared".into(),
        SERVICE_TYPE_SMB,
        "SHARED.LOCAL.".into(),
        445,
    );
    let duplicate_winner = service("aaa-shared".into(), "_smb._tcp", "shared.local".into(), 445);
    assert_ne!(
        duplicate_loser.host, duplicate_winner.host,
        "fixture must discriminate the retained duplicate"
    );
    services.extend([duplicate_loser, duplicate_winner.clone()]);

    let unique_fixture_count = helm_core::MAX_DISCOVERED_LOCATIONS + 4;
    let expected_count = unique_fixture_count.min(helm_core::MAX_DISCOVERED_LOCATIONS);
    let errors: Vec<_> = (0..(helm_core::MAX_DISCOVERY_ERRORS + 3))
        .map(|index| DiscoveryError::BrowseFailed {
            service_type: SERVICE_TYPE_SMB.into(),
            reason: format!("fixture browse failure-{index:03}"),
        })
        .collect();
    let expected_error_count = errors.len().min(helm_core::MAX_DISCOVERY_ERRORS);
    let probe = Arc::new(CountingDiscovery {
        snapshot: DiscoverySnapshot { services, errors },
        calls: AtomicUsize::new(0),
    });

    let mut ws = workspace();
    ws.set_discovery_probe(Arc::clone(&probe) as Arc<dyn DiscoveryProbe>);
    let locations_before = ws.list_locations(false);
    let registry = build_registry().expect("registry");
    let keymap = default_keymap().expect("keymap");

    handle_command(
        &mut ws,
        &registry,
        Command::Execute {
            id: "locations.discover".into(),
            args: json!({"timeout_ms": 17}),
        },
    )
    .expect("registered discovery command");
    assert_eq!(probe.calls.load(Ordering::SeqCst), 1);

    let first = handle_query(
        Some(&mut ws),
        &registry,
        &keymap,
        Query::DiscoveredLocations,
    )
    .expect("discovery query");
    let second = handle_query(
        Some(&mut ws),
        &registry,
        &keymap,
        Query::DiscoveredLocations,
    )
    .expect("repeated discovery query");
    assert_eq!(first, second, "reads must return the same cached snapshot");
    assert_eq!(
        probe.calls.load(Ordering::SeqCst),
        1,
        "queries must not browse again"
    );

    let QueryResult::DiscoveredLocations(snapshot) = first else {
        panic!("expected QueryResult::DiscoveredLocations");
    };
    assert_eq!(snapshot.candidates.len(), expected_count);
    assert!(snapshot
        .candidates
        .windows(2)
        .all(|pair| pair[0].instance_name <= pair[1].instance_name));
    let shared: Vec<_> = snapshot
        .candidates
        .iter()
        .filter(|candidate| candidate.instance_name == "aaa-shared")
        .collect();
    assert_eq!(shared.len(), 1, "normalized duplicates must collapse");
    assert_eq!(shared[0].kind, DiscoveredKind::Smb);
    assert_eq!(shared[0].host, duplicate_winner.host);
    assert_eq!(snapshot.errors.len(), expected_error_count);
    assert_eq!(snapshot.errors[0].service_type, SERVICE_TYPE_SMB);
    assert_eq!(snapshot.errors[0].reason, "fixture browse failure-000");
    assert_eq!(
        ws.list_locations(false),
        locations_before,
        "discover must not register Locations"
    );
}

#[test]
fn each_discover_command_replaces_the_previous_snapshot() {
    let mut ws = workspace();
    let registry = build_registry().expect("registry");
    let keymap = default_keymap().expect("keymap");

    ws.set_discovery_probe(Arc::new(FakeDiscovery::with_services(vec![service(
        "old-service".into(),
        SERVICE_TYPE_SFTP_SSH,
        "old.local.".into(),
        22,
    )])));
    registry
        .dispatch(&mut ws, "locations.discover", json!({"timeout_ms": 1}))
        .expect("first discovery");

    ws.set_discovery_probe(Arc::new(FakeDiscovery::with_services(vec![service(
        "new-service".into(),
        SERVICE_TYPE_SMB,
        "new.local.".into(),
        445,
    )])));
    registry
        .dispatch(&mut ws, "locations.discover", json!({"timeout_ms": 1}))
        .expect("replacement discovery");

    let result = handle_query(
        Some(&mut ws),
        &registry,
        &keymap,
        Query::DiscoveredLocations,
    )
    .expect("query replacement");
    let QueryResult::DiscoveredLocations(snapshot) = result else {
        panic!("expected QueryResult::DiscoveredLocations");
    };
    let names: Vec<_> = snapshot
        .candidates
        .iter()
        .map(|candidate| candidate.instance_name.as_str())
        .collect();
    assert_eq!(names, vec!["new-service"]);
}

#[test]
fn discovered_locations_query_without_a_workspace_is_typed_no_workspace() {
    let registry = build_registry().expect("registry");
    let keymap = default_keymap().expect("keymap");
    let error = handle_query(None, &registry, &keymap, Query::DiscoveredLocations)
        .expect_err("query without workspace must fail");
    assert_eq!(error.kind, ApiErrorKind::NoWorkspace);
}
