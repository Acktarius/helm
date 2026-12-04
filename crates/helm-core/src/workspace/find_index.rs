//! Workspace admission and status for the optional system name index.

use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant, UNIX_EPOCH},
};

use helm_api::{
    FindIndexAvailability, FindIndexBackend, FindIndexCoverage, FindIndexCoverageReason,
    FindIndexFallbackReason as Reason, FindIndexFreshness, FindIndexMode, FindIndexProbe,
    FindIndexRootStatus, FindIndexStatus, FindIndexUnavailableReason, FindNameMode, FindNameTarget,
    FindRoot, FindSource, RemoteRouteIdentity,
};
use helm_platform::name_index::{
    translate, Availability, BackendId, CoverageReason, Freshness, IndexProbe, NameIndex, NameMode,
    RootCoverage, UnavailableReason, PROBE_TIMEOUT,
};
use helm_vfs::{ProviderKind, VPath};

use super::Workspace;
use crate::{
    find::{IndexRoot, RootChoice},
    CoreError, FindCriteria, Result, UseSystemIndex,
};

const PROBE_CACHE_TTL: Duration = Duration::from_secs(30);

#[derive(Default)]
pub(super) struct FindIndex {
    backend: Option<Arc<dyn NameIndex>>,
    cached_probe: Option<(Instant, IndexProbe)>,
}

impl Workspace {
    /// Attach a name index without probing it. Existing Find workers retain their source.
    pub fn set_name_index(&mut self, backend: Arc<dyn NameIndex>) {
        self.find_index = FindIndex {
            backend: Some(backend),
            cached_probe: None,
        };
    }

    pub(super) fn resolve_find_index_mode(&self, explicit: Option<FindIndexMode>) -> FindIndexMode {
        explicit.unwrap_or_else(|| {
            let setting = self
                .favorite_health
                .settings_publications
                .latest()
                .map_or(UseSystemIndex::Off, |published| {
                    published.settings.find.use_system_index
                });
            match setting {
                UseSystemIndex::Off => FindIndexMode::Off,
                UseSystemIndex::Auto => FindIndexMode::Auto,
            }
        })
    }

    pub(super) fn resolve_find_index_roots(
        &self,
        mode: FindIndexMode,
        criteria: &FindCriteria,
        roots: &[(VPath, Option<RemoteRouteIdentity>)],
    ) -> Result<Vec<RootChoice>> {
        if mode == FindIndexMode::Off {
            return Ok(roots
                .iter()
                .map(|_| RootChoice::Walk(Reason::SettingOff))
                .collect());
        }
        let probe = self.probe_index();
        roots
            .iter()
            .map(
                |(root, remote)| match self.index_eligibility(root, &probe, criteria, mode) {
                    Ok(plan) => Ok(RootChoice::Index(plan)),
                    Err(reason) if mode == FindIndexMode::Require => {
                        Err(CoreError::FindIndexUnavailable {
                            root: Box::new(FindRoot {
                                path: root.display(),
                                remote: remote.clone(),
                            }),
                            reason,
                            detail: format!("{reason:?}"),
                        })
                    }
                    Err(reason) => Ok(RootChoice::Walk(reason)),
                },
            )
            .collect()
    }

    fn index_eligibility(
        &self,
        root: &VPath,
        probe: &IndexProbe,
        criteria: &FindCriteria,
        mode: FindIndexMode,
    ) -> std::result::Result<IndexRoot, Reason> {
        let backend = self.find_index.backend.as_ref().ok_or(Reason::NoBackend)?;
        let Availability::Available {
            freshness,
            omissions,
        } = &probe.availability
        else {
            return Err(match probe.availability {
                Availability::Unavailable {
                    reason: UnavailableReason::NoBackend,
                } => Reason::NoBackend,
                Availability::Unavailable {
                    reason: UnavailableReason::Timeout,
                } => Reason::ProbeTimeout,
                _ => Reason::BackendUnavailable,
            });
        };
        let id = probe.backend.ok_or(Reason::BackendUnavailable)?;
        let native = self.local_index_path(root).ok_or(Reason::RootNotLocal)?;
        match backend.coverage(&native, Instant::now() + PROBE_TIMEOUT) {
            RootCoverage::Covered => {}
            RootCoverage::Unknown => return Err(Reason::CoverageUnknown),
            RootCoverage::NotCovered {
                reason: CoverageReason::Timeout,
            } => return Err(Reason::ProbeTimeout),
            RootCoverage::NotCovered { .. } => return Err(Reason::RootNotCovered),
        }
        let name_mode = match criteria.name_mode {
            FindNameMode::Text => NameMode::Text,
            FindNameMode::Wildcard => NameMode::Wildcard,
            FindNameMode::Exact => NameMode::Exact,
            FindNameMode::Regex => return Err(Reason::CriteriaNotSupported),
        };
        if criteria.content.is_some()
            || criteria.search_archives
            || criteria.name_target != FindNameTarget::Name
        {
            return Err(Reason::CriteriaNotSupported);
        }
        let queries =
            translate(id, &criteria.name, name_mode).map_err(|_| Reason::CriteriaNotSupported)?;
        Ok(IndexRoot {
            backend: Arc::clone(backend),
            native,
            queries,
            source: FindSource::Index {
                backend: api_backend(id),
                freshness: api_freshness(*freshness),
                omissions: omissions.as_slice().to_vec(),
                stale_entries: 0,
                limited: false,
            },
            fallback_to_walk: mode == FindIndexMode::Auto,
        })
    }

    pub(crate) fn find_index_status(
        &mut self,
        roots: Vec<FindRoot>,
        refresh: bool,
    ) -> Result<FindIndexStatus> {
        if roots.len() > helm_api::FIND_MAX_ROOTS {
            return Err(CoreError::InvalidArguments {
                id: "FindIndexStatus".into(),
                message: format!("select at most {} folders", helm_api::FIND_MAX_ROOTS),
            });
        }
        let probe = match self.find_index.cached_probe.as_ref() {
            Some((time, probe))
                if !refresh
                    && self.clock.now().saturating_duration_since(*time) < PROBE_CACHE_TTL =>
            {
                probe.clone()
            }
            _ => {
                let probe = self.probe_index();
                self.find_index.cached_probe = Some((self.clock.now(), probe.clone()));
                probe
            }
        };
        let roots = roots
            .into_iter()
            .map(|root| {
                let path = VPath::parse(&root.path)?;
                let coverage = match self.local_index_path(&path) {
                    None => FindIndexCoverage::NotCovered {
                        reason: FindIndexCoverageReason::RootNotLocal,
                    },
                    Some(native) => match &self.find_index.backend {
                        Some(backend)
                            if matches!(probe.availability, Availability::Available { .. }) =>
                        {
                            api_coverage(backend.coverage(&native, Instant::now() + PROBE_TIMEOUT))
                        }
                        _ => FindIndexCoverage::Unknown,
                    },
                };
                Ok(FindIndexRootStatus { root, coverage })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(FindIndexStatus {
            probe: api_probe(probe),
            roots,
        })
    }

    fn probe_index(&self) -> IndexProbe {
        self.find_index.backend.as_ref().map_or_else(
            || IndexProbe {
                backend: None,
                version: None,
                availability: Availability::Unavailable {
                    reason: UnavailableReason::NoBackend,
                },
            },
            |backend| backend.probe(Instant::now() + PROBE_TIMEOUT),
        )
    }

    fn local_index_path(&self, path: &VPath) -> Option<PathBuf> {
        let (provider, relative) = self.mounts.resolve(path).ok()?;
        if provider.kind() != ProviderKind::Local {
            return None;
        }
        let native = provider.to_os_path(&relative).ok()?;
        native.is_absolute().then_some(native)
    }
}

fn api_backend(backend: BackendId) -> FindIndexBackend {
    match backend {
        BackendId::Everything => FindIndexBackend::Everything,
        BackendId::Spotlight => FindIndexBackend::Spotlight,
        BackendId::Plocate => FindIndexBackend::Plocate,
        BackendId::Mlocate => FindIndexBackend::Mlocate,
    }
}

fn api_freshness(freshness: Freshness) -> FindIndexFreshness {
    match freshness {
        Freshness::Live => FindIndexFreshness::Live,
        Freshness::AsOf(time) => {
            let unix_ms = match time.duration_since(UNIX_EPOCH) {
                Ok(age) => i64::try_from(age.as_millis()).unwrap_or(i64::MAX),
                Err(before) => i64::try_from(before.duration().as_millis())
                    .unwrap_or(i64::MAX)
                    .saturating_neg(),
            };
            FindIndexFreshness::AsOf { unix_ms }
        }
    }
}

fn api_probe(probe: IndexProbe) -> FindIndexProbe {
    let availability = match probe.availability {
        Availability::Available {
            freshness,
            omissions,
        } => FindIndexAvailability::Available {
            freshness: api_freshness(freshness),
            omissions: omissions.as_slice().to_vec(),
        },
        Availability::Unavailable { reason } => FindIndexAvailability::Unavailable {
            fix: reason.fix().into(),
            reason: match reason {
                UnavailableReason::NoBackend => FindIndexUnavailableReason::NoBackend,
                UnavailableReason::NotInstalled => FindIndexUnavailableReason::NotInstalled,
                UnavailableReason::NotRunning => FindIndexUnavailableReason::NotRunning,
                UnavailableReason::DatabaseMissing => FindIndexUnavailableReason::DatabaseMissing,
                UnavailableReason::DatabaseUnreadable => {
                    FindIndexUnavailableReason::DatabaseUnreadable
                }
                UnavailableReason::IpcRefused => FindIndexUnavailableReason::IpcRefused,
                UnavailableReason::UnsupportedVersion => {
                    FindIndexUnavailableReason::UnsupportedVersion
                }
                UnavailableReason::Timeout => FindIndexUnavailableReason::Timeout,
            },
        },
    };
    FindIndexProbe {
        backend: probe.backend.map(api_backend),
        version: probe.version,
        availability,
    }
}

fn api_coverage(coverage: RootCoverage) -> FindIndexCoverage {
    match coverage {
        RootCoverage::Covered => FindIndexCoverage::Covered,
        RootCoverage::Unknown => FindIndexCoverage::Unknown,
        RootCoverage::NotCovered { reason } => FindIndexCoverage::NotCovered {
            reason: match reason {
                CoverageReason::PrunedPath(path) => FindIndexCoverageReason::PrunedPath {
                    path: path.display().to_string(),
                },
                CoverageReason::PrunedName(name) => FindIndexCoverageReason::PrunedName { name },
                CoverageReason::PrunedFilesystem(filesystem) => {
                    FindIndexCoverageReason::PrunedFilesystem { filesystem }
                }
                CoverageReason::IndexingDisabled => FindIndexCoverageReason::IndexingDisabled,
                CoverageReason::VolumeNotIndexed => FindIndexCoverageReason::VolumeNotIndexed,
                CoverageReason::Timeout => FindIndexCoverageReason::Timeout,
            },
        },
    }
}
