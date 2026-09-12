//! Shared cached server/share state and explicit bounded OS operations.
use super::{history::HistoryMode, Workspace};
use crate::{ConnectionKind, CoreError, LocationKind, PaneSide, Result};
use helm_api::{NetworkServer, NetworkShare, NetworkShareMount, NetworkShares, ShareBrowseState};
use helm_platform::{
    drives::SmbIdentity,
    smb_network::{SmbMountTarget, SmbRequest},
};
use helm_vfs::VPath;
use std::{collections::BTreeMap, time::Duration};

const MAX_SERVERS: usize = 128;
pub(super) struct CachedBrowse {
    state: ShareBrowseState,
    shares: Vec<SmbIdentity>,
}
fn error(message: impl Into<String>) -> CoreError {
    CoreError::InvalidArguments {
        id: "locations.browse_shares".into(),
        message: message.into(),
    }
}
fn server(host: &str) -> NetworkServer {
    NetworkServer {
        host: host.into(),
        label: host.into(),
        address: if host.parse::<std::net::Ipv6Addr>().is_ok() {
            format!("smb://[{host}]")
        } else {
            format!("smb://{host}")
        },
        shares: vec![],
        browse: None,
        truncated: false,
    }
}
fn share<'a>(
    server: &'a mut NetworkServer,
    identity: &SmbIdentity,
) -> Result<&'a mut NetworkShare> {
    let address = helm_platform::smb_mount::plan_smb_mount_for(
        helm_platform::smb_mount::SmbMountOs::Linux,
        &identity.host,
        &identity.share,
    )
    .map_err(|e| error(e.to_string()))?
    .url;
    let index = server
        .shares
        .iter()
        .position(|s| s.share.eq_ignore_ascii_case(&identity.share))
        .unwrap_or_else(|| {
            server.shares.push(NetworkShare {
                host: identity.host.clone(),
                share: identity.share.clone(),
                address,
                mounts: vec![],
                saved_nicknames: vec![],
            });
            server.shares.len() - 1
        });
    Ok(&mut server.shares[index])
}
impl Workspace {
    /// Explicit request. Completion is keyed by canonical host and monotonic request id.
    pub fn browse_network_shares(
        &mut self,
        args: crate::command::LocationsBrowseSharesArgs,
    ) -> Result<()> {
        let identity = SmbIdentity::new(&args.host, "validation")
            .ok_or_else(|| error("Invalid SMB server"))?;
        let host = identity.host;
        if self
            .share_browses
            .get(&host)
            .is_some_and(|old| old.state.request_id >= args.request_id)
        {
            return Err(error("Stale share request; use a newer request id"));
        }
        if !self.share_browses.contains_key(&host) && self.share_browses.len() >= MAX_SERVERS {
            return Err(error(
                "Share browse server limit reached; reopen the workspace",
            ));
        }
        let request = SmbRequest::new(
            Duration::from_millis(args.timeout_ms.unwrap_or(15_000)),
            args.max_results.unwrap_or(256),
        );
        let result = self.smb_network.browse(&host, &request);
        let old = self.share_browses.remove(&host);
        let old_truncated = old.as_ref().is_some_and(|b| b.state.truncated);
        let old_shares = old.map(|b| b.shares).unwrap_or_default();
        let (shares, truncated, error) = match result {
            Ok(result) => (result.shares, result.truncated, None),
            Err(err) => (old_shares, old_truncated, Some(err.to_string())),
        };
        self.share_browses.insert(
            host,
            CachedBrowse {
                shares,
                state: ShareBrowseState {
                    request_id: args.request_id,
                    error,
                    truncated,
                },
            },
        );
        Ok(())
    }
    /// Merge known mounts, local saved shortcuts and cached discovery; no OS probes.
    pub fn network_shares(&self) -> Result<NetworkShares> {
        let mut servers = BTreeMap::new();
        for location in self.cached_drive_locations() {
            let Some(identity) = location.smb_identity else {
                continue;
            };
            let Some(identity) = SmbIdentity::new(&identity.host, &identity.share) else {
                continue;
            };
            let capability = self.smb_network.disconnect_capability(&SmbMountTarget {
                root: location.root,
                identity: identity.clone(),
            });
            let row = servers
                .entry(identity.host.clone())
                .or_insert_with(|| server(&identity.host));
            share(row, &identity)?.mounts.push(NetworkShareMount {
                location_id: location.id,
                disconnect_supported: capability.supported,
                disconnect_reason: capability.reason,
            });
        }
        for saved in self.list_saved_connections()? {
            if saved.kind != ConnectionKind::Smb {
                continue;
            }
            let Some(identity) = saved
                .share
                .as_deref()
                .and_then(|s| SmbIdentity::new(&saved.host, s))
            else {
                continue;
            };
            let row = servers
                .entry(identity.host.clone())
                .or_insert_with(|| server(&identity.host));
            share(row, &identity)?.saved_nicknames.push(saved.nickname);
        }
        for candidate in self.discovered_locations().candidates {
            if candidate.kind != crate::locations::DiscoveredKind::Smb {
                continue;
            }
            let Some(identity) = SmbIdentity::new(&candidate.host, "validation") else {
                continue;
            };
            let row = servers
                .entry(identity.host.clone())
                .or_insert_with(|| server(&identity.host));
            row.label = candidate.instance_name;
        }
        for (host, cached) in &self.share_browses {
            let row = servers.entry(host.clone()).or_insert_with(|| server(host));
            row.browse = Some(cached.state.clone());
            for identity in &cached.shares {
                share(row, identity)?;
            }
        }
        let mut truncated = servers.len() > MAX_SERVERS;
        let mut servers: Vec<_> = servers.into_values().collect();
        servers.sort_by_key(|row| {
            (
                !row.shares
                    .iter()
                    .any(|s| !s.mounts.is_empty() || !s.saved_nicknames.is_empty()),
                row.host.clone(),
            )
        });
        servers.truncate(MAX_SERVERS);
        for row in &mut servers {
            row.shares.sort_by_key(|s| {
                (
                    !(!s.mounts.is_empty() || !s.saved_nicknames.is_empty()),
                    s.share.to_ascii_lowercase(),
                )
            });
            row.truncated =
                row.shares.len() > 256 || row.browse.as_ref().is_some_and(|b| b.truncated);
            truncated |= row.truncated;
            row.shares.truncate(256);
        }
        let capability = self.smb_network.capabilities();
        Ok(NetworkShares {
            servers,
            browse_supported: capability.browse,
            browse_reason: capability.reason,
            truncated,
        })
    }
    /// Guard queue use, release selected mount readers, then unmount exactly one location.
    pub(super) fn disconnect_network_or_remote(&mut self, id: &str) -> Result<()> {
        let location = self
            .list_locations(false)
            .into_iter()
            .find(|l| l.id == id)
            .ok_or_else(|| CoreError::UnknownLocation(id.into()))?;
        let root = VPath::from_os_path(&location.root).map_err(CoreError::Path)?;
        let target = if location.kind == LocationKind::Remote {
            None
        } else {
            let identity = location.smb_identity.clone().ok_or_else(|| {
                CoreError::Ops(
                    "This location has no exact SMB identity and cannot be disconnected".into(),
                )
            })?;
            let target = SmbMountTarget {
                root: location.root.clone(),
                identity,
            };
            let capability = self.smb_network.disconnect_capability(&target);
            if !capability.supported {
                return Err(CoreError::Ops(capability.reason.unwrap_or_else(|| {
                    "OS disconnect is unavailable for this mount".into()
                })));
            }
            Some(target)
        };
        if let Some(job) = self.engine.as_ref().and_then(|e| e.job_using_path(&root)) {
            return Err(CoreError::Ops(format!(
                "Job {job} uses this share; finish or cancel it before disconnecting"
            )));
        }
        let uses = |path: &VPath| path.segments().starts_with(root.segments());
        if self
            .find_session
            .as_ref()
            .and_then(|f| VPath::parse(&f.summary().root).ok())
            .is_some_and(|path| uses(&path) || root.segments().starts_with(path.segments()))
        {
            if let Some(find) = self.find_session.take() {
                find.cancel();
            }
            for side in [PaneSide::Left, PaneSide::Right] {
                let count = self.column(side).tabs().len();
                for index in 0..count {
                    if let Some(tab) = self.column_mut(side).tab_mut(index) {
                        if let Ok(file) = tab.file_mut() {
                            file.exit_find_view();
                        }
                    }
                }
            }
        }

        if self.viewer_session.as_ref().is_some_and(|v| uses(v.path())) {
            self.viewer_session = None;
            self.viewer_offset = 0;
        }
        if self
            .quick_view_session
            .as_ref()
            .is_some_and(|v| uses(v.path()))
        {
            self.quick_view_session = None;
        }
        let affected: Vec<_> = [PaneSide::Left, PaneSide::Right]
            .into_iter()
            .flat_map(|side| {
                self.column(side)
                    .tabs()
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| t.file().is_ok_and(|file| uses(file.path())))
                    .map(move |(i, _)| (side, i))
            })
            .collect();
        let safe = self
            .cached_drive_locations()
            .into_iter()
            .filter(|l| l.kind == LocationKind::System)
            .filter_map(|l| VPath::from_os_path(&l.root).ok())
            .find(|p| !uses(p))
            .unwrap_or_else(VPath::root);
        for (side, index) in affected {
            self.navigate_tab(side, index, safe.clone(), HistoryMode::Push)?;
        }
        self.mounts.unmount_archives_under(&root);
        if let Some(target) = target {
            let outcome = self.smb_network.disconnect(&target, &SmbRequest::default());
            // Even a failed OS request can race an external mount change.
            let snapshot = self.drives.refresh();
            outcome.map_err(|e| CoreError::Ops(e.to_string()))?;
            let unconfirmed = snapshot.errors.iter().any(|error| match error {
                helm_platform::PlatformError::DriveUnavailable { root, .. }
                | helm_platform::PlatformError::DriveInspectionInconclusive { root, .. }
                | helm_platform::PlatformError::DriveSpaceUnavailable { root, .. } => {
                    let failed_root = std::path::Path::new(root);
                    // Per-candidate errors outside this mount do not make its
                    // removal uncertain. Unknown scopes remain conservative.
                    !failed_root.has_root()
                        || target.root.starts_with(failed_root)
                        || failed_root.starts_with(&target.root)
                }
                _ => true,
            });
            if unconfirmed
                || snapshot
                    .entries
                    .iter()
                    .any(|entry| entry.root == target.root)
            {
                return Err(CoreError::Ops(
                    "The OS did not confirm removal of the selected mount; refresh and retry"
                        .into(),
                ));
            }
        } else {
            self.remote_locations.remove(id);
            self.remote_route_identities.remove(id);
            self.mounts.unmount(&root);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use helm_platform::smb_network::{FakeSmbNetwork, SmbBrowseResult, SmbNetworkError};
    use std::sync::Arc;
    fn workspace() -> Workspace {
        let mut mounts = helm_vfs::MountTable::new();
        mounts.mount(
            VPath::root(),
            Arc::new(helm_testkit::FakeVfs::builder().dir("/").build()),
        );
        Workspace::new(mounts, VPath::root(), VPath::root()).expect("workspace")
    }
    fn browse(ws: &mut Workspace, host: &str, id: u64, max: usize) -> Result<()> {
        ws.browse_network_shares(crate::command::LocationsBrowseSharesArgs {
            host: host.into(),
            request_id: id,
            timeout_ms: None,
            max_results: Some(max),
        })
    }
    #[test]
    fn share_browse_cache_rejects_stale_ids_and_preserves_truncation_on_failure() {
        let mut ws = workspace();
        let service = Arc::new(FakeSmbNetwork::new());
        service.push_browse(Ok(SmbBrowseResult {
            shares: vec![
                SmbIdentity::new("nas.example", "A").expect("identity"),
                SmbIdentity::new("nas.example", "B").expect("identity"),
            ],
            truncated: false,
        }));
        service.push_browse(Err(SmbNetworkError::TimedOut));
        ws.set_smb_network(service);
        browse(&mut ws, "NAS.example.", 2, 1).expect("first");
        let first = ws.network_shares().expect("query");
        assert_eq!(first.servers[0].host, "nas.example");
        assert_eq!(first.servers[0].shares.len(), 1);
        assert!(first.servers[0].truncated);
        assert!(browse(&mut ws, "nas.example", 1, 1).is_err());
        assert_eq!(ws.network_shares().expect("query is inert"), first);
        browse(&mut ws, "nas.example", 3, 1).expect("error cached");
        let last = ws.network_shares().expect("query");
        assert_eq!(last.servers[0].shares, first.servers[0].shares);
        assert!(last.servers[0]
            .browse
            .as_ref()
            .expect("browse")
            .error
            .as_ref()
            .expect("timeout")
            .contains("timed out"));
        assert!(last.servers[0].truncated);
    }
    #[test]
    fn full_hosts_remain_distinct_and_addresses_encode_share_names_and_ipv6() {
        let mut ws = workspace();
        let service = Arc::new(FakeSmbNetwork::new());
        for host in ["nas.one.example", "nas.two.example", "2001:db8::1"] {
            service.push_browse(Ok(SmbBrowseResult {
                shares: vec![SmbIdentity::new(host, "Team #100%").expect("identity")],
                truncated: false,
            }));
        }
        ws.set_smb_network(service);
        for host in ["nas.one.example", "nas.two.example", "2001:db8::1"] {
            browse(&mut ws, host, 1, 20).expect("browse");
        }
        let snapshot = ws.network_shares().expect("query");
        assert_eq!(snapshot.servers.len(), 3);
        let ipv6 = snapshot
            .servers
            .iter()
            .find(|s| s.host == "2001:db8::1")
            .expect("ipv6 server");
        assert_eq!(ipv6.address, "smb://[2001:db8::1]");
        assert_eq!(
            ipv6.shares[0].address,
            "smb://[2001:db8::1]/Team%20%23100%25"
        );
    }
}
