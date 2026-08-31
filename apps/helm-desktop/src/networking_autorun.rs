//! Deterministic offline fixtures for `HELM_UI_AUTORUN=networking`.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use helm_platform::discovery::{
    DiscoveredService, DiscoveryError, DiscoveryProbe, DiscoverySnapshot, FakeDiscovery,
    SERVICE_TYPE_SFTP_SSH, SERVICE_TYPE_SMB,
};
use helm_platform::drives::{
    DriveAccess, DriveCache, DriveEntry, DriveProbe, DriveSnapshot, VolumeKind,
};
use helm_platform::PlatformError;

const REACHABLE_LABEL: &str = "Office-NAS-mounted";
const UNAVAILABLE_LABEL: &str = "Offline-NAS";
const SMB_HOST: &str = "office-nas.local.";
const SFTP_INSTANCE: &str = "Build-SFTP";
const SFTP_HOST: &str = "sftp-fixture.local.";
const PARTIAL_ERROR_SERVICE: &str = "_workstation._tcp.local.";
const NETWORKING_CONTINUOUS_DISCOVERY_OK: &str = "NETWORKING_CONTINUOUS_DISCOVERY_OK";

#[derive(Clone)]
struct FixedDriveProbe(DriveSnapshot);

impl DriveProbe for FixedDriveProbe {
    fn probe(&self) -> DriveSnapshot {
        self.0.clone()
    }
}

pub(crate) struct NetworkingInjection {
    pub drives: DriveCache,
    pub discovery: Arc<dyn DiscoveryProbe>,
    #[cfg(test)]
    pub release: Arc<AtomicBool>,
}

#[derive(Clone)]
struct ReleaseGatedDiscovery {
    released: Arc<AtomicBool>,
    after_release: FakeDiscovery,
}

impl DiscoveryProbe for ReleaseGatedDiscovery {
    fn browse(&self, timeout: Duration) -> DiscoverySnapshot {
        if !self.released.load(Ordering::Acquire) {
            return DiscoverySnapshot::default();
        }
        self.after_release.browse(timeout)
    }
}

#[derive(Clone)]
struct FixtureFacts {
    reachable_label: String,
    reachable_root: String,
    reachable_location_id: String,
    unavailable_label: String,
    smb_host: String,
    sftp_host: String,
    sftp_instance: String,
    partial_error_service: String,
    expected_discovery_count: usize,
    drive_error_kind: String,
    release: Arc<AtomicBool>,
}

static FIXTURE: Mutex<Option<FixtureFacts>> = Mutex::new(None);

/// Build drive and discovery fixtures before the workspace opens.
pub(crate) fn prepare_before_shell_open(root: &Path) -> Result<NetworkingInjection, String> {
    let reachable_root = root.join("office-nas");
    let unavailable_root = root.join("offline-nas");
    std::fs::create_dir_all(&reachable_root)
        .map_err(|error| format!("create networking reachable fixture: {error}"))?;

    let entries = vec![
        DriveEntry {
            root: root.to_path_buf(),
            label: "Launch-root".to_owned(),
            kind: VolumeKind::System,
            access: DriveAccess::Reachable,
            total_bytes: None,
            available_bytes: None,
        },
        DriveEntry {
            root: reachable_root.clone(),
            label: REACHABLE_LABEL.to_owned(),
            kind: VolumeKind::Network,
            access: DriveAccess::Reachable,
            total_bytes: None,
            available_bytes: None,
        },
        DriveEntry {
            root: unavailable_root.clone(),
            label: UNAVAILABLE_LABEL.to_owned(),
            kind: VolumeKind::Network,
            access: DriveAccess::Unavailable,
            total_bytes: None,
            available_bytes: None,
        },
    ];
    let errors = vec![PlatformError::DriveUnavailable {
        root: unavailable_root.display().to_string(),
        reason: "deterministic acceptance fixture: network share unavailable".to_owned(),
    }];
    let snapshot = DriveSnapshot { entries, errors };
    let unavailable_display = unavailable_root.display().to_string();
    let drive_error_kind = match snapshot.errors.as_slice() {
        [PlatformError::DriveUnavailable { root, .. }] if root == &unavailable_display => {
            "DriveUnavailable"
        }
        _ => "missing",
    };

    let services = vec![
        DiscoveredService {
            instance_name: "Office-NAS".to_owned(),
            service_type: SERVICE_TYPE_SMB.to_owned(),
            host: SMB_HOST.to_owned(),
            port: 445,
            txt: HashMap::new(),
        },
        DiscoveredService {
            instance_name: SFTP_INSTANCE.to_owned(),
            service_type: SERVICE_TYPE_SFTP_SSH.to_owned(),
            host: SFTP_HOST.to_owned(),
            port: 22,
            txt: HashMap::new(),
        },
    ];
    let expected_discovery_count = services.len();
    let published = DiscoverySnapshot {
        services,
        errors: vec![DiscoveryError::BrowseFailed {
            service_type: PARTIAL_ERROR_SERVICE.to_owned(),
            reason: "deterministic partial browse failure".to_owned(),
        }],
    };
    let release = Arc::new(AtomicBool::new(false));
    let discovery = ReleaseGatedDiscovery {
        released: Arc::clone(&release),
        after_release: FakeDiscovery::scripted(vec![DiscoverySnapshot::default(), published]),
    };

    let facts = FixtureFacts {
        reachable_label: REACHABLE_LABEL.to_owned(),
        reachable_root: reachable_root.display().to_string(),
        reachable_location_id: helm_core::location_id(&reachable_root),
        unavailable_label: UNAVAILABLE_LABEL.to_owned(),
        smb_host: SMB_HOST.to_owned(),
        sftp_host: SFTP_HOST.to_owned(),
        sftp_instance: SFTP_INSTANCE.to_owned(),
        partial_error_service: PARTIAL_ERROR_SERVICE.to_owned(),
        expected_discovery_count,
        drive_error_kind: drive_error_kind.to_owned(),
        release: Arc::clone(&release),
    };
    let mut slot = FIXTURE
        .lock()
        .map_err(|_| "networking fixture lock poisoned".to_owned())?;
    *slot = Some(facts);

    Ok(NetworkingInjection {
        drives: DriveCache::new(Box::new(FixedDriveProbe(snapshot))),
        discovery: Arc::new(discovery),
        #[cfg(test)]
        release,
    })
}

fn with_fixture<T>(f: impl FnOnce(&FixtureFacts) -> T) -> Result<T, String> {
    let slot = FIXTURE
        .lock()
        .map_err(|_| "networking fixture lock poisoned".to_owned())?;
    let fixture = slot
        .as_ref()
        .ok_or_else(|| "networking autorun fixture was not prepared".to_owned())?;
    Ok(f(fixture))
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NetworkingAutorunFixtureInfo {
    reachable_label: String,
    reachable_root: String,
    reachable_location_id: String,
    unavailable_label: String,
    smb_host: String,
    sftp_host: String,
    sftp_nickname: String,
    partial_error_service: String,
    expected_discovery_count: usize,
}

#[derive(Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NetworkingAutorunResult {
    ok: bool,
    late_arrival: bool,
    event_query: bool,
    menu_live: bool,
    sftp_prefill: bool,
    discovery_count: usize,
    smb_host: Option<String>,
    smb_location_id: Option<String>,
    sftp_host: Option<String>,
    partial_error_service: Option<String>,
    reachable_availability: Option<String>,
    unavailable_availability: Option<String>,
    prefill_nickname: Option<String>,
    prefill_host: Option<String>,
    prefill_port: Option<u16>,
    prefill_username: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
struct NetworkingVerdict {
    passed: bool,
    smb_correlated: bool,
    sftp_present: bool,
    partial_error: bool,
    sftp_prefill: bool,
}

fn judge(result: &NetworkingAutorunResult, fixture: &FixtureFacts) -> NetworkingVerdict {
    let smb_correlated = result.smb_host.as_deref() == Some(fixture.smb_host.as_str())
        && result.smb_location_id.as_deref() == Some(fixture.reachable_location_id.as_str());
    let sftp_present = result.sftp_host.as_deref() == Some(fixture.sftp_host.as_str());
    let partial_error =
        result.partial_error_service.as_deref() == Some(fixture.partial_error_service.as_str());
    let sftp_prefill = result.sftp_prefill
        && result.prefill_nickname.as_deref() == Some(fixture.sftp_instance.as_str())
        && result.prefill_host.as_deref() == Some(fixture.sftp_host.as_str())
        && result.prefill_port == Some(22)
        && result.prefill_username.as_deref() == Some("");
    let passed = result.ok
        && result.late_arrival
        && result.event_query
        && result.menu_live
        && result.discovery_count == fixture.expected_discovery_count
        && smb_correlated
        && sftp_present
        && partial_error
        && result.reachable_availability.as_deref() == Some("Available")
        && result.unavailable_availability.as_deref() == Some("Unavailable")
        && fixture.drive_error_kind == "DriveUnavailable"
        && sftp_prefill;
    NetworkingVerdict {
        passed,
        smb_correlated,
        sftp_present,
        partial_error,
        sftp_prefill,
    }
}

#[tauri::command]
pub(crate) fn networking_autorun_requested() -> bool {
    crate::acceptance::autorun_mode() == crate::acceptance::AutorunMode::Networking
}

#[tauri::command]
pub(crate) fn networking_autorun_fixture() -> Result<NetworkingAutorunFixtureInfo, String> {
    with_fixture(|fixture| NetworkingAutorunFixtureInfo {
        reachable_label: fixture.reachable_label.clone(),
        reachable_root: fixture.reachable_root.clone(),
        reachable_location_id: fixture.reachable_location_id.clone(),
        unavailable_label: fixture.unavailable_label.clone(),
        smb_host: fixture.smb_host.clone(),
        sftp_host: fixture.sftp_host.clone(),
        sftp_nickname: fixture.sftp_instance.clone(),
        partial_error_service: fixture.partial_error_service.clone(),
        expected_discovery_count: fixture.expected_discovery_count,
    })
}

/// Acceptance-only gate: production networking never exposes a release command.
#[tauri::command]
pub(crate) fn release_networking_discovery() -> Result<(), String> {
    with_fixture(|fixture| fixture.release.store(true, Ordering::Release))
}

#[tauri::command]
pub(crate) fn report_networking_result(result: NetworkingAutorunResult) {
    let evaluated = with_fixture(|fixture| (judge(&result, fixture), fixture.clone()));
    let passed = evaluated.as_ref().is_ok_and(|(verdict, _)| verdict.passed);
    match evaluated {
        Ok((verdict, fixture)) if verdict.passed => println!(
            "{NETWORKING_CONTINUOUS_DISCOVERY_OK} late_arrival={} event_query={} \
             menu_live={} sftp_prefill={} discovery_count={} smb_correlated={} \
             sftp_present={} partial_error={} reachable={} unavailable={} drive_error={}",
            result.late_arrival,
            result.event_query,
            result.menu_live,
            verdict.sftp_prefill,
            result.discovery_count,
            verdict.smb_correlated,
            verdict.sftp_present,
            verdict.partial_error,
            result
                .reachable_availability
                .as_deref()
                .unwrap_or("missing"),
            result
                .unavailable_availability
                .as_deref()
                .unwrap_or("missing"),
            fixture.drive_error_kind,
        ),
        Ok((verdict, _)) => eprintln!(
            "helm-desktop networking autorun: loop not proven \
             (late_arrival={}, event_query={}, menu_live={}, sftp_prefill={}, count={}, \
             smb_correlated={}, sftp_present={}, partial_error={}, reachable={}, unavailable={})",
            result.late_arrival,
            result.event_query,
            result.menu_live,
            verdict.sftp_prefill,
            result.discovery_count,
            verdict.smb_correlated,
            verdict.sftp_present,
            verdict.partial_error,
            result
                .reachable_availability
                .as_deref()
                .unwrap_or("missing"),
            result
                .unavailable_availability
                .as_deref()
                .unwrap_or("missing"),
        ),
        Err(reason) => eprintln!("helm-desktop networking autorun: {reason}"),
    }
    use std::io::Write;
    let _ = std::io::stdout().flush();
    std::process::exit(i32::from(!passed));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_keeps_reachable_and_unavailable_network_siblings() {
        let root = tempfile::tempdir().expect("temp root");
        let injection = prepare_before_shell_open(root.path()).expect("fixture");
        let snapshot = injection.drives.read();
        let network: Vec<_> = snapshot
            .entries
            .iter()
            .filter(|entry| entry.kind == VolumeKind::Network)
            .collect();
        assert_eq!(network.len(), 2);
        assert!(network
            .iter()
            .any(|entry| entry.access == DriveAccess::Reachable));
        assert!(network
            .iter()
            .any(|entry| entry.access == DriveAccess::Unavailable));
        assert!(matches!(
            snapshot.errors.as_slice(),
            [PlatformError::DriveUnavailable { .. }]
        ));
    }

    fn passing_result(fixture: &FixtureFacts) -> NetworkingAutorunResult {
        NetworkingAutorunResult {
            ok: true,
            late_arrival: true,
            event_query: true,
            menu_live: true,
            sftp_prefill: true,
            discovery_count: 2,
            smb_host: Some(SMB_HOST.to_owned()),
            smb_location_id: Some(fixture.reachable_location_id.clone()),
            sftp_host: Some(SFTP_HOST.to_owned()),
            partial_error_service: Some(PARTIAL_ERROR_SERVICE.to_owned()),
            reachable_availability: Some("Available".to_owned()),
            unavailable_availability: Some("Unavailable".to_owned()),
            prefill_nickname: Some(SFTP_INSTANCE.to_owned()),
            prefill_host: Some(SFTP_HOST.to_owned()),
            prefill_port: Some(22),
            prefill_username: Some(String::new()),
        }
    }

    fn fixture_facts() -> FixtureFacts {
        FixtureFacts {
            reachable_label: REACHABLE_LABEL.to_owned(),
            reachable_root: "/root/office-nas".to_owned(),
            reachable_location_id: "loc:/root/office-nas".to_owned(),
            unavailable_label: UNAVAILABLE_LABEL.to_owned(),
            smb_host: SMB_HOST.to_owned(),
            sftp_host: SFTP_HOST.to_owned(),
            sftp_instance: SFTP_INSTANCE.to_owned(),
            partial_error_service: PARTIAL_ERROR_SERVICE.to_owned(),
            expected_discovery_count: 2,
            drive_error_kind: "DriveUnavailable".to_owned(),
            release: Arc::new(AtomicBool::new(false)),
        }
    }

    #[test]
    fn judge_requires_each_continuous_path_boolean() {
        let fixture = fixture_facts();
        assert!(judge(&passing_result(&fixture), &fixture).passed);
        for break_fact in [
            |result: &mut NetworkingAutorunResult| result.late_arrival = false,
            |result: &mut NetworkingAutorunResult| result.event_query = false,
            |result: &mut NetworkingAutorunResult| result.menu_live = false,
            |result: &mut NetworkingAutorunResult| result.sftp_prefill = false,
        ] {
            let mut result = passing_result(&fixture);
            break_fact(&mut result);
            assert!(!judge(&result, &fixture).passed);
        }
    }

    #[test]
    fn fixture_stays_empty_until_release_then_publishes_on_a_later_browse() {
        let root = tempfile::tempdir().expect("temp root");
        let injection = prepare_before_shell_open(root.path()).expect("fixture");
        assert_eq!(
            injection.discovery.browse(Duration::ZERO),
            DiscoverySnapshot::default()
        );
        injection.release.store(true, Ordering::Release);
        assert_eq!(
            injection.discovery.browse(Duration::ZERO),
            DiscoverySnapshot::default()
        );
        let published = injection.discovery.browse(Duration::ZERO);
        assert_eq!(published.services.len(), 2);
        assert_eq!(published.errors.len(), 1);
    }

    #[test]
    fn continuous_autorun_requires_gated_late_arrival_and_sftp_prefill_facts() {
        let production = include_str!("networking_autorun.rs")
            .split("\n#[cfg(test)]\nmod tests")
            .next()
            .expect("production section");
        for required in [
            "late_arrival",
            "event_query",
            "menu_live",
            "sftp_prefill",
            "release_networking_discovery",
            "FakeDiscovery::scripted",
            "NETWORKING_CONTINUOUS_DISCOVERY_OK",
        ] {
            assert!(
                production.contains(required),
                "continuous networking acceptance must require `{required}`"
            );
        }
    }
}
