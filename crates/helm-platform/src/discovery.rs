//! LAN service discovery behind a portable trait.
//!
//! `helm-platform` is the only crate allowed multicast / `#[cfg(target_os)]`
//! branching for DNS-SD. Callers go through [`DiscoveryProbe`] and never open
//! sockets themselves. Each browse is one-shot and bounded; core may repeat it
//! in a workspace-owned worker while `helm-cli discover` calls it once.
//!
//! # Backends
//!
//! | Type | Role |
//! | ---- | ---- |
//! | [`MdnsDiscoveryProbe`] | Production — one-shot browse via [`mdns_sd`] |
//! | [`FakeDiscovery`] | Tests / CI — fixture-backed; never opens network sockets |
//!
//! Inject either behind `dyn DiscoveryProbe`. Prefer
//! `helm_platform::discovery::…` imports — same module-path style as
//! [`crate::drives`] / [`crate::trash`].

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Deserialize;
use thiserror::Error;

/// DNS-SD type for SMB/CIFS share advertisements (mdns-sd requires `.local.`).
pub const SERVICE_TYPE_SMB: &str = "_smb._tcp.local.";

/// DNS-SD type for SFTP/SSH advertisements (mdns-sd requires `.local.`).
pub const SERVICE_TYPE_SFTP_SSH: &str = "_sftp-ssh._tcp.local.";

/// Failures from a discovery browse (per service type or daemon setup).
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DiscoveryError {
    /// Browsing one DNS-SD service type failed; other types may still succeed.
    #[error("discovery browse failed for `{service_type}`: {reason}")]
    BrowseFailed {
        /// DNS-SD service type that failed (e.g. [`SERVICE_TYPE_SMB`]).
        service_type: String,
        /// Human-readable reason (must not include secrets).
        reason: String,
    },
}

/// Result alias for discovery fallible helpers (e.g. JSON fixture load).
pub type Result<T> = std::result::Result<T, DiscoveryError>;

/// One resolved LAN service instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredService {
    /// Human-facing instance name (DNS-SD instance label).
    pub instance_name: String,
    /// Full DNS-SD type including domain (e.g. [`SERVICE_TYPE_SMB`]).
    pub service_type: String,
    /// Hostname or address usable for connect / mount hints.
    pub host: String,
    /// Service port.
    pub port: u16,
    /// Optional non-secret TXT key/value pairs (never treat as credentials).
    pub txt: HashMap<String, String>,
}

/// Result of one bounded browse.
///
/// A per-type browse failure is reported in `errors` and never discards
/// services that resolved successfully.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DiscoverySnapshot {
    /// Services that resolved successfully.
    pub services: Vec<DiscoveredService>,
    /// Typed failures for service types (or daemon setup) that could not browse.
    pub errors: Vec<DiscoveryError>,
}

/// Injectable seam for LAN DNS-SD discovery.
///
/// Production: [`MdnsDiscoveryProbe`]. Tests / CI: [`FakeDiscovery`].
pub trait DiscoveryProbe: Send + Sync {
    /// One-shot browse for the supported service types, bounded by `timeout`.
    ///
    /// Must not hang indefinitely when the network is silent. Partial failures
    /// appear in [`DiscoverySnapshot::errors`] without dropping successes.
    fn browse(&self, timeout: Duration) -> DiscoverySnapshot;
}

/// In-memory / JSON-loadable discovery probe for tests (no network I/O).
#[derive(Debug, Clone)]
pub struct FakeDiscovery {
    services: Vec<DiscoveredService>,
    errors: Vec<DiscoveryError>,
    script: Option<Arc<DiscoveryScript>>,
    browse_count: Arc<AtomicUsize>,
}

#[derive(Debug)]
struct DiscoveryScript {
    snapshots: Vec<DiscoverySnapshot>,
    next: Mutex<usize>,
}

impl Default for FakeDiscovery {
    fn default() -> Self {
        Self {
            services: Vec::new(),
            errors: Vec::new(),
            script: None,
            browse_count: Arc::new(AtomicUsize::new(0)),
        }
    }
}

impl FakeDiscovery {
    /// Empty probe — browse returns no services and no errors.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Probe that returns exactly `services` on every browse.
    #[must_use]
    pub fn with_services(services: Vec<DiscoveredService>) -> Self {
        Self {
            services,
            errors: Vec::new(),
            ..Self::default()
        }
    }

    /// Probe that returns both successful services and typed browse errors
    /// (for partial-failure tests).
    #[must_use]
    pub fn with_services_and_errors(
        services: Vec<DiscoveredService>,
        errors: Vec<DiscoveryError>,
    ) -> Self {
        Self {
            services,
            errors,
            ..Self::default()
        }
    }

    /// Probe that returns each full snapshot once, then repeats the last.
    ///
    /// An empty script returns an empty snapshot. Clones share both script
    /// position and browse count.
    #[must_use]
    pub fn scripted(snapshots: Vec<DiscoverySnapshot>) -> Self {
        Self {
            script: Some(Arc::new(DiscoveryScript {
                snapshots,
                next: Mutex::new(0),
            })),
            ..Self::default()
        }
    }

    /// Number of completed calls to [`DiscoveryProbe::browse`].
    #[must_use]
    pub fn browse_count(&self) -> usize {
        self.browse_count.load(Ordering::Acquire)
    }

    /// Load a fixture from JSON.
    ///
    /// Expected shape:
    /// ```json
    /// {
    ///   "services": [{ "instance_name", "service_type", "host", "port", "txt"? }],
    ///   "errors": [{ "service_type", "reason" }]
    /// }
    /// ```
    ///
    /// # Errors
    /// [`DiscoveryError::BrowseFailed`] with `service_type` `"fixture"` when JSON
    /// is malformed.
    pub fn from_json(json: &str) -> Result<Self> {
        let fixture: FixtureFile =
            serde_json::from_str(json).map_err(|err| DiscoveryError::BrowseFailed {
                service_type: "fixture".to_string(),
                reason: err.to_string(),
            })?;
        Ok(Self::from_fixture(fixture))
    }

    /// Load a fixture JSON file from `path`.
    ///
    /// # Errors
    /// [`DiscoveryError::BrowseFailed`] when the path cannot be read or JSON is
    /// malformed.
    pub fn from_json_path(path: &Path) -> Result<Self> {
        let json = std::fs::read_to_string(path).map_err(|err| DiscoveryError::BrowseFailed {
            service_type: "fixture".to_string(),
            reason: err.to_string(),
        })?;
        Self::from_json(&json)
    }

    fn from_fixture(fixture: FixtureFile) -> Self {
        let services = fixture
            .services
            .into_iter()
            .map(|s| DiscoveredService {
                instance_name: s.instance_name,
                service_type: s.service_type,
                host: s.host,
                port: s.port,
                txt: s.txt.unwrap_or_default(),
            })
            .collect();
        let errors = fixture
            .errors
            .unwrap_or_default()
            .into_iter()
            .map(|e| DiscoveryError::BrowseFailed {
                service_type: e.service_type,
                reason: e.reason,
            })
            .collect();
        Self {
            services,
            errors,
            ..Self::default()
        }
    }
}

impl DiscoveryProbe for FakeDiscovery {
    fn browse(&self, _timeout: Duration) -> DiscoverySnapshot {
        let snapshot = if let Some(script) = &self.script {
            let mut next = match script.next.lock() {
                Ok(next) => next,
                Err(poisoned) => poisoned.into_inner(),
            };
            let Some(last_index) = script.snapshots.len().checked_sub(1) else {
                self.browse_count.fetch_add(1, Ordering::Release);
                return DiscoverySnapshot::default();
            };
            let index = (*next).min(last_index);
            *next = next.saturating_add(1).min(last_index);
            script.snapshots[index].clone()
        } else {
            DiscoverySnapshot {
                services: self.services.clone(),
                errors: self.errors.clone(),
            }
        };
        self.browse_count.fetch_add(1, Ordering::Release);
        snapshot
    }
}

#[derive(Debug, Deserialize)]
struct FixtureFile {
    services: Vec<FixtureService>,
    #[serde(default)]
    errors: Option<Vec<FixtureError>>,
}

#[derive(Debug, Deserialize)]
struct FixtureService {
    instance_name: String,
    service_type: String,
    host: String,
    port: u16,
    #[serde(default)]
    txt: Option<HashMap<String, String>>,
}

#[derive(Debug, Deserialize)]
struct FixtureError {
    service_type: String,
    reason: String,
}

/// Native mDNS/DNS-SD one-shot browse via [`mdns_sd`].
///
/// Browses [`SERVICE_TYPE_SMB`] and [`SERVICE_TYPE_SFTP_SSH`] with an explicit
/// timeout. Daemon or per-type failures degrade into
/// [`DiscoverySnapshot::errors`] without panicking.
#[derive(Debug, Default, Clone, Copy)]
pub struct MdnsDiscoveryProbe;

impl MdnsDiscoveryProbe {
    /// Construct the production probe.
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

impl DiscoveryProbe for MdnsDiscoveryProbe {
    fn browse(&self, timeout: Duration) -> DiscoverySnapshot {
        browse_mdns(timeout)
    }
}

fn browse_mdns(timeout: Duration) -> DiscoverySnapshot {
    let daemon = match mdns_sd::ServiceDaemon::new() {
        Ok(d) => d,
        Err(err) => {
            return DiscoverySnapshot {
                services: Vec::new(),
                errors: vec![DiscoveryError::BrowseFailed {
                    service_type: "mdns".to_string(),
                    reason: err.to_string(),
                }],
            };
        }
    };

    let mut snapshot = DiscoverySnapshot::default();
    let mut channels = Vec::new();
    for service_type in [SERVICE_TYPE_SMB, SERVICE_TYPE_SFTP_SSH] {
        match daemon.browse(service_type) {
            Ok(receiver) => channels.push((service_type, receiver)),
            Err(err) => snapshot.errors.push(DiscoveryError::BrowseFailed {
                service_type: service_type.to_string(),
                reason: err.to_string(),
            }),
        }
    }

    // Shared deadline: both types browse concurrently within `timeout`.
    let deadline = std::time::Instant::now() + timeout;
    while !channels.is_empty() {
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        if remaining.is_zero() {
            break;
        }
        let n = match u32::try_from(channels.len()) {
            Ok(n) if n > 0 => n,
            _ => 1,
        };
        let slice = (remaining / n)
            .max(Duration::from_millis(1))
            .min(Duration::from_millis(50));

        for (_service_type, receiver) in &channels {
            if let Ok(mdns_sd::ServiceEvent::ServiceResolved(resolved)) =
                receiver.recv_timeout(slice)
            {
                if let Some(svc) = discovered_from_resolved(&resolved) {
                    snapshot.services.push(svc);
                }
            }
        }
    }

    for (service_type, _) in &channels {
        let _ = daemon.stop_browse(service_type);
    }

    // Best-effort shutdown; ignore Again/transient errors — browse already
    // finished and we must not panic on teardown.
    let _ = daemon.shutdown();

    snapshot
}

fn discovered_from_resolved(resolved: &mdns_sd::ResolvedService) -> Option<DiscoveredService> {
    if !resolved.is_valid() {
        return None;
    }
    let instance_name = instance_name_from_fullname(&resolved.fullname, &resolved.ty_domain);
    let host = if resolved.host.is_empty() {
        resolved
            .addresses
            .iter()
            .next()
            .map(|addr| addr.to_string())
            .unwrap_or_default()
    } else {
        resolved.host.clone()
    };
    if host.is_empty() {
        return None;
    }
    Some(DiscoveredService {
        instance_name,
        service_type: resolved.ty_domain.clone(),
        host,
        port: resolved.port,
        txt: resolved.txt_properties.clone().into_property_map_str(),
    })
}

fn instance_name_from_fullname(fullname: &str, ty_domain: &str) -> String {
    if let Some(prefix) = fullname.strip_suffix(ty_domain) {
        return prefix.trim_end_matches('.').to_string();
    }
    fullname.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Fixture values are computed from the fixture itself — never from a brief.
    fn smb_fixture() -> DiscoveredService {
        DiscoveredService {
            instance_name: "office-nas".to_string(),
            service_type: SERVICE_TYPE_SMB.to_string(),
            host: "nas.lan.local.".to_string(),
            port: 445,
            txt: HashMap::from([("path".to_string(), "share".to_string())]),
        }
    }

    fn sftp_fixture() -> DiscoveredService {
        DiscoveredService {
            instance_name: "dev-box".to_string(),
            service_type: SERVICE_TYPE_SFTP_SSH.to_string(),
            host: "dev.lan.local.".to_string(),
            port: 22,
            txt: HashMap::new(),
        }
    }

    #[test]
    fn fake_discovery_returns_fixture_smb_and_sftp_without_network() {
        let smb = smb_fixture();
        let sftp = sftp_fixture();
        let expected_smb_host = smb.host.clone();
        let expected_smb_port = smb.port;
        let expected_sftp_host = sftp.host.clone();
        let expected_sftp_port = sftp.port;

        let probe = FakeDiscovery::with_services(vec![smb, sftp]);
        let snapshot = probe.browse(Duration::from_millis(1));

        assert!(
            snapshot.errors.is_empty(),
            "fixture browse must not invent errors, got {:?}",
            snapshot.errors
        );
        assert_eq!(snapshot.services.len(), 2);

        let found_smb = snapshot
            .services
            .iter()
            .find(|s| s.service_type == SERVICE_TYPE_SMB)
            .expect("SMB fixture service");
        assert_eq!(found_smb.host, expected_smb_host);
        assert_eq!(found_smb.port, expected_smb_port);
        assert_eq!(found_smb.instance_name, "office-nas");
        assert_eq!(found_smb.txt.get("path").map(String::as_str), Some("share"));

        let found_sftp = snapshot
            .services
            .iter()
            .find(|s| s.service_type == SERVICE_TYPE_SFTP_SSH)
            .expect("SFTP fixture service");
        assert_eq!(found_sftp.host, expected_sftp_host);
        assert_eq!(found_sftp.port, expected_sftp_port);
        assert_eq!(found_sftp.instance_name, "dev-box");
    }

    #[test]
    fn fake_discovery_partial_browse_failure_keeps_successes() {
        let smb = smb_fixture();
        let expected_host = smb.host.clone();
        let expected_port = smb.port;
        // Discriminating fixture: success and failure use *different* service
        // types so we can prove successes were kept, not that an empty list
        // coincidentally matched.
        let fail_type = SERVICE_TYPE_SFTP_SSH;
        let probe = FakeDiscovery::with_services_and_errors(
            vec![smb],
            vec![DiscoveryError::BrowseFailed {
                service_type: fail_type.to_string(),
                reason: "simulated browse failure".to_string(),
            }],
        );

        let snapshot = probe.browse(Duration::from_millis(1));

        assert_eq!(snapshot.services.len(), 1);
        assert_eq!(snapshot.services[0].host, expected_host);
        assert_eq!(snapshot.services[0].port, expected_port);
        assert_eq!(snapshot.services[0].service_type, SERVICE_TYPE_SMB);

        assert_eq!(snapshot.errors.len(), 1);
        match &snapshot.errors[0] {
            DiscoveryError::BrowseFailed {
                service_type,
                reason,
            } => {
                assert_eq!(service_type, fail_type);
                assert!(
                    reason.contains("simulated"),
                    "reason should carry fixture text, got: {reason}"
                );
            }
        }
    }

    #[test]
    fn fake_discovery_loads_services_from_json() {
        let smb = smb_fixture();
        let sftp = sftp_fixture();
        let json = format!(
            r#"{{
                "services": [
                    {{
                        "instance_name": "{inst_smb}",
                        "service_type": "{ty_smb}",
                        "host": "{host_smb}",
                        "port": {port_smb},
                        "txt": {{"path": "share"}}
                    }},
                    {{
                        "instance_name": "{inst_sftp}",
                        "service_type": "{ty_sftp}",
                        "host": "{host_sftp}",
                        "port": {port_sftp}
                    }}
                ]
            }}"#,
            inst_smb = smb.instance_name,
            ty_smb = smb.service_type,
            host_smb = smb.host,
            port_smb = smb.port,
            inst_sftp = sftp.instance_name,
            ty_sftp = sftp.service_type,
            host_sftp = sftp.host,
            port_sftp = sftp.port,
        );

        let probe = FakeDiscovery::from_json(&json).expect("valid fixture JSON");
        let snapshot = probe.browse(Duration::from_millis(1));

        assert_eq!(snapshot.services.len(), 2);
        let by_type: HashMap<&str, &DiscoveredService> = snapshot
            .services
            .iter()
            .map(|s| (s.service_type.as_str(), s))
            .collect();
        assert_eq!(by_type[SERVICE_TYPE_SMB].host, smb.host);
        assert_eq!(by_type[SERVICE_TYPE_SMB].port, smb.port);
        assert_eq!(by_type[SERVICE_TYPE_SFTP_SSH].host, sftp.host);
        assert_eq!(by_type[SERVICE_TYPE_SFTP_SSH].port, sftp.port);
    }

    #[test]
    fn scripted_fake_advances_then_repeats_the_last_snapshot() {
        let first = DiscoverySnapshot {
            services: Vec::new(),
            errors: vec![DiscoveryError::BrowseFailed {
                service_type: SERVICE_TYPE_SMB.to_string(),
                reason: "first browse failed".to_string(),
            }],
        };
        let second = DiscoverySnapshot {
            services: vec![sftp_fixture()],
            errors: Vec::new(),
        };
        let probe = FakeDiscovery::scripted(vec![first.clone(), second.clone()]);

        assert_eq!(probe.browse(Duration::ZERO), first);
        assert_eq!(probe.browse(Duration::ZERO), second);
        assert_eq!(probe.browse(Duration::ZERO), second);
        assert_eq!(probe.browse_count(), 3);
    }

    #[test]
    fn scripted_fake_clones_share_position_and_empty_scripts_stay_empty() {
        let first = DiscoverySnapshot {
            services: vec![smb_fixture()],
            errors: Vec::new(),
        };
        let second = DiscoverySnapshot {
            services: vec![sftp_fixture()],
            errors: vec![DiscoveryError::BrowseFailed {
                service_type: SERVICE_TYPE_SMB.to_string(),
                reason: "second browse failed".to_string(),
            }],
        };
        let probe = FakeDiscovery::scripted(vec![first.clone(), second.clone()]);
        let clone = probe.clone();

        assert_eq!(probe.browse(Duration::ZERO), first);
        assert_eq!(clone.browse(Duration::ZERO), second);
        assert_eq!(probe.browse_count(), 2);
        assert_eq!(clone.browse_count(), 2);

        let empty = FakeDiscovery::scripted(Vec::new());
        assert_eq!(empty.browse(Duration::ZERO), DiscoverySnapshot::default());
        assert_eq!(empty.browse_count(), 1);
    }

    #[test]
    fn scripted_fake_counts_a_browse_only_after_its_snapshot_is_ready() {
        use std::sync::atomic::AtomicBool;

        let probe = FakeDiscovery::scripted(vec![DiscoverySnapshot {
            services: vec![sftp_fixture()],
            errors: Vec::new(),
        }]);
        let script = Arc::clone(probe.script.as_ref().expect("scripted fake state"));
        let gate = script.next.lock().expect("script position lock");
        let entered = Arc::new(AtomicBool::new(false));
        let worker_entered = Arc::clone(&entered);
        let worker_probe = probe.clone();
        let worker = std::thread::spawn(move || {
            worker_entered.store(true, Ordering::Release);
            worker_probe.browse(Duration::ZERO)
        });

        while !entered.load(Ordering::Acquire) {
            std::thread::yield_now();
        }
        for _ in 0..100 {
            std::thread::yield_now();
        }
        assert_eq!(
            probe.browse_count(),
            0,
            "a browse blocked before producing its snapshot is not complete"
        );

        drop(gate);
        let snapshot = worker.join().expect("browse thread must finish");
        assert_eq!(snapshot.services.len(), 1);
        assert_eq!(probe.browse_count(), 1);
    }

    #[test]
    fn discovery_error_display_names_service_type_and_reason() {
        let err = DiscoveryError::BrowseFailed {
            service_type: SERVICE_TYPE_SMB.to_string(),
            reason: "permission denied".to_string(),
        };
        let msg = err.to_string();
        assert!(
            msg.contains(SERVICE_TYPE_SMB),
            "message should name the service type, got: {msg}"
        );
        assert!(
            msg.contains("permission denied"),
            "message should carry the reason, got: {msg}"
        );
    }

    #[test]
    fn service_type_constants_end_with_tcp_local() {
        assert!(
            SERVICE_TYPE_SMB.ends_with("._tcp.local."),
            "mdns-sd requires ._tcp.local. suffix, got {SERVICE_TYPE_SMB}"
        );
        assert!(
            SERVICE_TYPE_SFTP_SSH.ends_with("._tcp.local."),
            "mdns-sd requires ._tcp.local. suffix, got {SERVICE_TYPE_SFTP_SSH}"
        );
        assert!(SERVICE_TYPE_SMB.contains("_smb"));
        assert!(SERVICE_TYPE_SFTP_SSH.contains("_sftp-ssh"));
    }

    #[test]
    fn instance_name_strips_service_type_suffix() {
        let name = instance_name_from_fullname("office-nas._smb._tcp.local.", SERVICE_TYPE_SMB);
        assert_eq!(name, "office-nas");
    }

    /// Spec: short timeout + silent LAN returns without panic (empty or partial).
    #[test]
    fn mdns_discovery_probe_short_timeout_does_not_panic() {
        let probe = MdnsDiscoveryProbe::new();
        let snapshot = probe.browse(Duration::from_millis(50));
        // Silent / blocked multicast is fine — we only require a non-panicking
        // return. Services may be empty; errors may list daemon/browse issues.
        let _ = snapshot;
    }
}
