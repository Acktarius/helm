//! Open local paths with the OS default handler, and SMB shares via planner
//! mount argv (`gio mount` on Linux) so the OS can authenticate.

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use helm_platform::opener::{
    OpenerError, OsSystemOpener, SystemOpener, SMB_INTERACTIVE_MOUNT_WAIT,
};
use helm_platform::smb_mount::plan_smb_mount;
use helm_vfs::{VPath, VfsError};

use crate::command::PaneSide;
use crate::error::{CoreError, Result};
use crate::locations::matching_smb_network_locations;

use super::tab::TabId;
use super::Workspace;

/// Ceiling on any single [`Workspace::settle_pending_opens`] wait.
pub const MAX_OPEN_SETTLE: Duration = Duration::from_secs(60);

/// How many finished opens are retained for reporting before the oldest is
/// dropped. A frontend reads them on every locations invalidation; this bound
/// exists so a host that never reads cannot grow the workspace.
pub const MAX_REPORTED_OPENS: usize = 32;

/// Where an open was asked from, captured at request time.
///
/// An open that waits on the operating system can finish long after the user
/// has moved on. Navigating "the pane's active tab" at that point would
/// replace whatever route the user chose in the meantime, so the pane, the
/// exact tab and that tab's [`super::tab::Tab::route_generation`] are recorded
/// up front and re-checked before anything navigates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenIntent {
    /// Pane the open was requested from.
    pub pane: PaneSide,
    /// Tab that asked — not "whichever tab is active later".
    pub tab: TabId,
    /// That tab's route generation when the open was requested.
    pub route_generation: u64,
}

/// What one finished open did.
#[derive(Debug)]
pub struct OpenOutcome {
    /// The intent this open captured, when it was asked to navigate at all.
    pub intent: Option<OpenIntent>,
    /// The resolved location id, or why the endpoint never appeared.
    pub result: Result<String>,
    /// Whether the captured tab still matched and was navigated.
    pub navigated: bool,
}

/// One off-lock mount wait, reported back to the workspace.
pub(super) struct OpenCompletion {
    intent: Option<OpenIntent>,
    host: String,
    share: String,
    command_id: String,
    opener: std::result::Result<(), OpenerError>,
}

impl Workspace {
    /// Replace the system opener (tests inject [`helm_platform::opener::FakeOpener`]).
    pub fn set_system_opener(&mut self, opener: Arc<dyn SystemOpener>) {
        self.system_opener = opener;
    }

    /// Borrow the workspace system opener.
    pub fn system_opener(&self) -> &dyn SystemOpener {
        self.system_opener.as_ref()
    }

    /// `file.open_system`: hand `path` (or the active cursor file) to the OS
    /// default handler, detached.
    ///
    /// Requires a local OS path via [`helm_vfs::VfsProvider::to_os_path`].
    /// Non-OS-mapped paths (remote/archive/`FakeVfs`) are refused without
    /// spawning. Does not wait for the opener process to exit.
    pub fn open_system(&mut self, path: Option<VPath>) -> Result<()> {
        let path = match path {
            Some(p) => p,
            None => self.cursor_path()?,
        };

        let provider = self.vfs_provider();
        // Confirm the target exists before spawning anything — the same
        // typed-error discipline `edit_file` uses (a nonexistent path fails
        // as a Vfs error, not a silent no-op opener launch).
        provider.metadata(&path)?;

        let os_path = match provider.to_os_path(&path) {
            Ok(p) => p,
            Err(VfsError::Unsupported { .. }) => {
                return Err(CoreError::SystemOpenPathUnsupported {
                    path: path.display(),
                });
            }
            Err(err) => return Err(err.into()),
        };

        self.system_opener
            .open(&os_path)
            .map_err(map_open_system_launch)
    }

    /// Open sequence: rebuild the plan from host/share, skip the OS round trip
    /// when a matching network Location is already listed, otherwise invoke
    /// the planner mount argv with the interactive wait bound, refresh
    /// Locations, and open the requested pane. A matching Location after
    /// invoke wins even if the child failed. A typed opener error or a missing
    /// Location leaves the pane unchanged.
    ///
    /// With a `pane`, the OS wait runs on a worker **without** the workspace
    /// and the dispatch returns immediately: the pane, tab and route
    /// generation are captured here, and [`Self::take_open_completions`]
    /// navigates that exact tab later only if it still exists on the same
    /// route. Without a `pane` there is nothing that can go stale, so the
    /// wait and its typed result stay inline.
    ///
    /// # Errors
    /// [`CoreError::AmbiguousMount`] when the endpoint already has several
    /// mount instances; [`CoreError::InvalidArguments`] for an unplannable
    /// host/share; the inline no-pane form also returns the opener/miss
    /// errors described above.
    pub fn open_smb_assist(
        &mut self,
        host: &str,
        share: &str,
        pane: Option<PaneSide>,
    ) -> Result<()> {
        let command_id = "locations.open_smb_assist";
        let plan = plan_smb_mount(host, share).map_err(|err| CoreError::InvalidArguments {
            id: command_id.to_owned(),
            message: err.to_string(),
        })?;
        // An endpoint that is already mounted needs no OS round trip — and if
        // it is mounted more than once, the caller chooses which instance.
        if let Some(id) = self.resolve_listed_smb_location(host, share)? {
            let intent = pane.map(|pane| self.capture_open_intent(pane));
            let navigated = match intent {
                Some(intent) => self.navigate_captured_open(intent, &id)?,
                None => false,
            };
            // Reported even though it finished inline, so a frontend awaiting
            // this open always has exactly one attempt to read.
            let outcome = OpenOutcome {
                intent,
                result: Ok(id),
                navigated,
            };
            self.report_open_outcome(host, share, &outcome);
            return Ok(());
        }
        let Some(pane) = pane else {
            // Nothing to navigate and nothing that can go stale: the caller
            // asked only whether the endpoint mounts, so it gets the typed
            // answer directly — and the same reportable attempt.
            let outcome = OpenOutcome {
                intent: None,
                result: self.ensure_smb_network_location(
                    host,
                    share,
                    SMB_INTERACTIVE_MOUNT_WAIT,
                    command_id,
                ),
                navigated: false,
            };
            self.report_open_outcome(host, share, &outcome);
            outcome.result?;
            return Ok(());
        };
        let intent = self.capture_open_intent(pane);
        self.spawn_mount_wait(
            Some(intent),
            host,
            share,
            plan.invoke,
            SMB_INTERACTIVE_MOUNT_WAIT,
            command_id,
        )
    }

    /// Record where an open was asked from, so a late answer can prove it is
    /// still talking about the same route.
    #[must_use]
    pub fn capture_open_intent(&self, pane: PaneSide) -> OpenIntent {
        let tab = self.column(pane).active();
        OpenIntent {
            pane,
            tab: tab.id(),
            route_generation: tab.route_generation(),
        }
    }

    /// Navigate the captured tab to `id`, but only if that exact tab is still
    /// open in its pane on the route it was captured on.
    ///
    /// Returns whether it navigated. A closed or moved-on tab is not an
    /// error: the location is still known, and no other tab is touched.
    ///
    /// # Errors
    /// [`CoreError::UnknownLocation`] when `id` is no longer listed, or a path
    /// error for a root that cannot map into the VFS.
    pub fn navigate_captured_open(&mut self, intent: OpenIntent, id: &str) -> Result<bool> {
        let location = self
            .list_locations(false)
            .into_iter()
            .find(|candidate| candidate.id == id)
            .ok_or_else(|| CoreError::UnknownLocation(id.to_owned()))?;
        let Some(index) = self
            .column(intent.pane)
            .tabs()
            .iter()
            .position(|tab| tab.id() == intent.tab)
        else {
            return Ok(false);
        };
        let current = self
            .column(intent.pane)
            .tab(index)
            .map(super::tab::Tab::route_generation);
        if current != Some(intent.route_generation) {
            return Ok(false);
        }
        let target = VPath::from_os_path(&location.root).map_err(CoreError::Path)?;
        self.navigate_tab(
            intent.pane,
            index,
            target,
            super::history::HistoryMode::Push,
        )?;
        Ok(true)
    }

    /// Run the bounded OS mount helper on a worker, without the workspace.
    fn spawn_mount_wait(
        &mut self,
        intent: Option<OpenIntent>,
        host: &str,
        share: &str,
        invoke: Vec<String>,
        budget: Duration,
        command_id: &str,
    ) -> Result<()> {
        let opener = Arc::clone(&self.system_opener);
        let completions = self.open_tx.clone();
        let events = self.global_event_sender();
        let state = self.discovered_locations.clone();
        let completion_host = host.to_owned();
        let completion_share = share.to_owned();
        let completion_command = command_id.to_owned();
        let abandoned = Arc::clone(&self.open_abandoned);
        let spawned = thread::Builder::new()
            .name("helm-smb-mount".to_owned())
            .spawn(move || {
                // A workspace dropped before this worker reached the OS must
                // not leave an interactive mount dialog behind it.
                if abandoned.load(std::sync::atomic::Ordering::Acquire) {
                    return;
                }
                let opener_result = opener.invoke_wait(&invoke, budget);
                // Queue before publishing, so a consumer reacting to the
                // invalidation finds the completion already waiting.
                let _ = completions.send(OpenCompletion {
                    intent,
                    host: completion_host,
                    share: completion_share,
                    command_id: completion_command,
                    opener: opener_result,
                });
                state.publish_invalidation(&events);
            });
        match spawned {
            Ok(_join) => {
                self.open_outstanding = self.open_outstanding.saturating_add(1);
                Ok(())
            }
            Err(err) => Err(CoreError::Ops(format!(
                "could not start the OS mount helper: {err}"
            ))),
        }
    }

    /// Apply every finished mount wait that has arrived, without blocking.
    ///
    /// The under-the-lock half of an off-lock open: the drive cache is
    /// refreshed here, the mount becomes a known location here, and only a
    /// still-matching captured tab is navigated here.
    pub fn take_open_completions(&mut self) -> Vec<OpenOutcome> {
        let mut outcomes = Vec::new();
        while let Ok(completion) = self.open_rx.try_recv() {
            self.open_outstanding = self.open_outstanding.saturating_sub(1);
            outcomes.push(self.apply_open_completion(completion));
        }
        outcomes
    }

    /// Wait up to `budget` for outstanding mount waits, applying each.
    ///
    /// For hosts that run scripts rather than an event loop. Returns as soon
    /// as nothing is outstanding, and never waits past [`MAX_OPEN_SETTLE`].
    pub fn settle_pending_opens(&mut self, budget: Duration) -> Vec<OpenOutcome> {
        let deadline = Instant::now() + budget.min(MAX_OPEN_SETTLE);
        let mut outcomes = self.take_open_completions();
        while self.open_outstanding > 0 {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            let Ok(completion) = self.open_rx.recv_timeout(remaining) else {
                break;
            };
            self.open_outstanding = self.open_outstanding.saturating_sub(1);
            outcomes.push(self.apply_open_completion(completion));
        }
        outcomes
    }

    fn apply_open_completion(&mut self, completion: OpenCompletion) -> OpenOutcome {
        let resolved = self
            .matching_smb_locations_after_refresh(&completion.host, &completion.share)
            .and_then(|ids| choose_single_mount(&completion.host, &completion.share, ids, self));
        let result = match resolved {
            Ok(Some(id)) => Ok(id),
            Ok(None) => Err(completion.opener.map_or_else(map_open_system_launch, |()| {
                smb_share_did_not_appear(
                    &completion.command_id,
                    &completion.host,
                    &completion.share,
                )
            })),
            Err(err) => Err(err),
        };
        let mut navigated = false;
        let result = match (result, completion.intent) {
            (Ok(id), Some(intent)) => match self.navigate_captured_open(intent, &id) {
                Ok(moved) => {
                    navigated = moved;
                    Ok(id)
                }
                Err(err) => Err(err),
            },
            (result, _) => result,
        };
        let outcome = OpenOutcome {
            intent: completion.intent,
            result,
            navigated,
        };
        self.report_open_outcome(&completion.host, &completion.share, &outcome);
        outcome
    }

    /// Retain one finished open so any host can read it through
    /// [`helm_api::Query::OpenOutcomes`], not only the caller that happens to
    /// hold the returned [`OpenOutcome`].
    fn report_open_outcome(&mut self, host: &str, share: &str, outcome: &OpenOutcome) {
        if self.reported_opens.len() >= MAX_REPORTED_OPENS {
            self.reported_opens.remove(0);
        }
        self.reported_opens.push(helm_api::OpenAttempt {
            host: host.to_owned(),
            share: share.to_owned(),
            pane: outcome.intent.map(|intent| intent.pane),
            tab: outcome.intent.map(|intent| intent.tab),
            location_id: outcome.result.as_ref().ok().cloned(),
            navigated: outcome.navigated,
            error: outcome.result.as_ref().err().map(ToString::to_string),
        });
    }

    /// Drain finished off-lock opens and take everything not reported yet.
    ///
    /// Report-once, like [`Workspace::take_discovery_completion`]: a frontend
    /// reads this after a `LocationsChanged` invalidation and surfaces any
    /// `error` exactly where the synchronous open used to raise it.
    pub fn take_open_attempts(&mut self) -> Vec<helm_api::OpenAttempt> {
        self.take_open_completions();
        std::mem::take(&mut self.reported_opens)
    }

    /// Shared Open sequence for interactive assist, saved connect, and
    /// auto-reconnect. `budget` is the child wait (interactive vs startup).
    /// `command_id` labels plan and miss errors for the caller.
    pub(super) fn ensure_smb_network_location(
        &mut self,
        host: &str,
        share: &str,
        budget: Duration,
        command_id: &str,
    ) -> Result<String> {
        let plan = plan_smb_mount(host, share).map_err(|err| CoreError::InvalidArguments {
            id: command_id.to_owned(),
            message: err.to_string(),
        })?;
        if let Some(id) = self.resolve_listed_smb_location(host, share)? {
            return Ok(id);
        }
        let opener_result = self.system_opener.invoke_wait(&plan.invoke, budget);
        let refreshed = self.matching_smb_locations_after_refresh(host, share)?;
        if let Some(id) = choose_single_mount(host, share, refreshed, self)? {
            return Ok(id);
        }
        opener_result.map_err(map_open_system_launch)?;
        Err(smb_share_did_not_appear(command_id, host, share))
    }

    /// The one listed mount of this endpoint, if there is exactly one.
    ///
    /// # Errors
    /// [`CoreError::AmbiguousMount`] when the endpoint has several mount
    /// instances — core never picks one for the caller.
    pub(super) fn resolve_listed_smb_location(
        &self,
        host: &str,
        share: &str,
    ) -> Result<Option<String>> {
        let ids = matching_smb_among(&self.list_locations(false), host, share);
        choose_single_mount(host, share, ids, self)
    }

    fn matching_smb_locations_after_refresh(&self, host: &str, share: &str) -> Result<Vec<String>> {
        Ok(matching_smb_among(&self.list_locations(true), host, share))
    }

    /// Mount instances of `ids`, with the details a chooser needs.
    pub(super) fn mount_choices(&self, ids: &[String]) -> Vec<helm_api::CatalogueMount> {
        self.list_locations(false)
            .into_iter()
            .filter(|location| ids.contains(&location.id))
            .map(|location| {
                let capability = location.smb_identity.clone().map(|identity| {
                    self.smb_network.disconnect_capability(
                        &helm_platform::smb_network::SmbMountTarget {
                            root: location.root.clone(),
                            identity,
                        },
                    )
                });
                helm_api::CatalogueMount {
                    location_id: location.id,
                    root: location.root.to_string_lossy().into_owned(),
                    label: location.label,
                    disconnect_supported: capability
                        .as_ref()
                        .is_some_and(|capability| capability.supported),
                    disconnect_reason: capability.and_then(|capability| capability.reason),
                }
            })
            .collect()
    }
}

fn matching_smb_among(
    locations: &[crate::locations::Location],
    host: &str,
    share: &str,
) -> Vec<String> {
    matching_smb_network_locations(host, Some(share), locations)
        .into_iter()
        .map(|location| location.id.clone())
        .collect()
}

/// Exactly one mount is an answer; several are a question for the caller.
fn choose_single_mount(
    host: &str,
    share: &str,
    ids: Vec<String>,
    workspace: &Workspace,
) -> Result<Option<String>> {
    match ids.len() {
        0 => Ok(None),
        1 => Ok(ids.into_iter().next()),
        _ => Err(CoreError::AmbiguousMount {
            host: host.to_owned(),
            share: share.to_owned(),
            candidates: workspace.mount_choices(&ids),
        }),
    }
}

fn smb_share_did_not_appear(command_id: &str, host: &str, share: &str) -> CoreError {
    CoreError::InvalidArguments {
        id: command_id.to_owned(),
        message: format!("SMB share `{share}` on `{host}` did not appear as a network Location"),
    }
}

fn map_open_system_launch(err: OpenerError) -> CoreError {
    CoreError::SystemOpenLaunch {
        reason: err.to_string(),
    }
}

/// Default production opener for new workspaces.
pub(super) fn default_system_opener() -> Arc<dyn SystemOpener> {
    Arc::new(OsSystemOpener::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::PaneSide;
    use crate::locations::LocationKind;
    use crate::workspace::commands::build_registry;
    use helm_platform::drives::{
        DriveAccess, DriveCache, DriveEntry, DriveProbe, DriveSnapshot, VolumeKind,
    };
    use helm_platform::opener::FakeOpener;
    use helm_platform::smb_mount::plan_smb_mount;
    use helm_testkit::FakeVfs;
    use helm_vfs::{LocalProvider, MountTable, VfsProvider};
    use serde_json::json;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    fn vp(s: &str) -> VPath {
        VPath::parse(s).expect("valid test path")
    }

    fn mounts(vfs: FakeVfs) -> MountTable {
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), Arc::new(vfs));
        table
    }

    fn wait_listing(session: &crate::session::ListingSession) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !session.is_complete() && Instant::now() < deadline {
            std::thread::yield_now();
        }
        assert!(session.is_complete(), "listing never completed");
    }

    fn workspace(vfs: FakeVfs, left: &str, right: &str) -> Workspace {
        let ws = Workspace::new(mounts(vfs), vp(left), vp(right)).expect("workspace");
        wait_listing(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        wait_listing(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        ws
    }

    fn drive_entry(root: &str, label: &str, kind: VolumeKind) -> DriveEntry {
        DriveEntry {
            root: PathBuf::from(root),
            label: label.to_owned(),
            kind,
            access: DriveAccess::Unknown,
            total_bytes: None,
            available_bytes: None,
            smb_identity: helm_platform::drives::SmbIdentity::from_gvfs_root(std::path::Path::new(
                root,
            ))
            .or_else(|| {
                root.strip_prefix("/mnt/").and_then(|source| {
                    helm_platform::drives::SmbIdentity::from_unc(&format!("//{source}"))
                })
            }),
        }
    }

    struct FixedProbe {
        snapshot: Mutex<DriveSnapshot>,
        calls: AtomicUsize,
    }

    impl DriveProbe for FixedProbe {
        fn probe(&self) -> DriveSnapshot {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.snapshot.lock().expect("probe lock").clone()
        }
    }

    /// Dispatch `locations.open_smb_assist` and settle the off-lock OS mount
    /// wait it may have started, so these tests keep asserting one assist's
    /// typed outcome rather than the acceptance of the request.
    fn assist(
        ws: &mut Workspace,
        registry: &crate::Registry<Workspace>,
        host: &str,
        share: &str,
    ) -> Result<()> {
        registry.dispatch(
            ws,
            "locations.open_smb_assist",
            json!({"host": host, "share": share, "pane": "left"}),
        )?;
        match ws.settle_pending_opens(Duration::from_secs(10)).pop() {
            Some(outcome) => outcome.result.map(|_| ()),
            None => Ok(()),
        }
    }

    fn workspace_with_drives(
        vfs: FakeVfs,
        left: &str,
        right: &str,
        drives: DriveCache,
    ) -> Workspace {
        let ws = Workspace::new_with_drives(mounts(vfs), vp(left), vp(right), drives)
            .expect("workspace must open");
        wait_listing(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        wait_listing(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        ws
    }

    /// Discriminating pair: two Network roots, only `matching` contains `host`.
    fn smb_network_roots(host: &str, share: &str) -> (String, String) {
        let matching = format!("/mnt/{host}/{share}");
        let other = "/mnt/fileserver.lan/docs".to_owned();
        assert!(
            !other
                .to_ascii_lowercase()
                .contains(&host.to_ascii_lowercase()),
            "other root must not contain host `{host}`"
        );
        (matching, other)
    }

    fn set_cursor_named(ws: &mut Workspace, name: &str) {
        let side = ws.active_side();
        let tab = ws.column(side).active();
        let total = tab
            .file()
            .expect("file fixture")
            .session()
            .query_window(0, u32::MAX)
            .total;
        let mut found = None;
        for i in 0..total {
            if let Some(id) = tab.file().expect("file fixture").session().id_at(i) {
                if tab
                    .file()
                    .expect("file fixture")
                    .session()
                    .entry(id)
                    .map(|r| r.name)
                    .as_deref()
                    == Some(name)
                {
                    found = Some(id);
                    break;
                }
            }
        }
        let id = found.unwrap_or_else(|| panic!("entry `{name}` not in listing"));
        ws.column_mut(side)
            .active_mut()
            .file_mut()
            .expect("file fixture")
            .set_cursor(Some(id));
    }

    /// FakeVfs has no `to_os_path` — `file.open_system` must refuse with an
    /// action hint and must not call the opener.
    #[test]
    fn open_system_refuses_unsupported_os_path_with_action_hint() {
        let vfs = FakeVfs::builder()
            .dir("/")
            .file_with_content("/report.pdf", "not-a-real-pdf")
            .build();
        let mut ws = workspace(vfs, "/", "/");
        let fake = Arc::new(FakeOpener::new());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);
        let registry = build_registry().expect("registry");

        let err = registry
            .dispatch(
                &mut ws,
                "file.open_system",
                json!({ "path": "/report.pdf" }),
            )
            .expect_err("FakeVfs cannot map OS paths");

        match &err {
            CoreError::SystemOpenPathUnsupported { path } => {
                assert_eq!(path, "/report.pdf");
            }
            other => panic!("expected SystemOpenPathUnsupported, got {other:?}"),
        }
        let api: helm_api::ApiError = err.into();
        let action = api.action.as_deref().unwrap_or("");
        assert!(
            action.to_lowercase().contains("local") || action.to_lowercase().contains("copy"),
            "action hint must suggest local path / copy out, got: {action:?}"
        );
        assert!(
            fake.opened().is_empty(),
            "unsupported path must not spawn the system opener"
        );
    }

    /// LocalProvider + FakeOpener: successful open records the OS path.
    #[test]
    fn open_system_opens_local_file_via_fake_opener() {
        let dir = tempfile::tempdir().expect("tempdir");
        let left_os = dir.path().join("left");
        let right_os = dir.path().join("right");
        std::fs::create_dir(&left_os).expect("left");
        std::fs::create_dir(&right_os).expect("right");
        std::fs::write(left_os.join("report.pdf"), b"%PDF-1.4").expect("seed");

        let provider = Arc::new(LocalProvider::new(dir.path().to_path_buf()));
        let provider_dyn = Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), provider_dyn);

        let mut ws = Workspace::new(table, vp("/left"), vp("/right")).expect("workspace");
        wait_listing(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        wait_listing(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );

        let fake = Arc::new(FakeOpener::new());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);
        let registry = build_registry().expect("registry");
        let expected_os = provider
            .to_os_path(&vp("/left/report.pdf"))
            .expect("local OS path");

        registry
            .dispatch(
                &mut ws,
                "file.open_system",
                json!({ "path": "/left/report.pdf" }),
            )
            .expect("file.open_system on local file");

        assert_eq!(
            fake.opened(),
            vec![expected_os],
            "FakeOpener must record the OS path"
        );
    }

    /// Omitted path uses the active cursor file.
    #[test]
    fn open_system_without_path_uses_cursor_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let left_os = dir.path().join("left");
        let right_os = dir.path().join("right");
        std::fs::create_dir(&left_os).expect("left");
        std::fs::create_dir(&right_os).expect("right");
        std::fs::write(left_os.join("cursor.pdf"), b"c").expect("seed");
        std::fs::write(left_os.join("other.pdf"), b"o").expect("seed");

        let provider = Arc::new(LocalProvider::new(dir.path().to_path_buf()));
        let provider_dyn = Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), provider_dyn);

        let mut ws = Workspace::new(table, vp("/left"), vp("/right")).expect("workspace");
        wait_listing(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        wait_listing(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        set_cursor_named(&mut ws, "cursor.pdf");

        let fake = Arc::new(FakeOpener::new());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);
        let registry = build_registry().expect("registry");
        let expected_os = provider
            .to_os_path(&vp("/left/cursor.pdf"))
            .expect("local OS path");

        registry
            .dispatch(&mut ws, "file.open_system", json!({}))
            .expect("file.open_system from cursor");

        assert_eq!(fake.opened(), vec![expected_os]);
    }

    /// A missing path fails as a typed Vfs error and spawns nothing.
    #[test]
    fn open_system_missing_path_is_typed_failure_without_spawn() {
        let dir = tempfile::tempdir().expect("tempdir");
        let left_os = dir.path().join("left");
        let right_os = dir.path().join("right");
        std::fs::create_dir(&left_os).expect("left");
        std::fs::create_dir(&right_os).expect("right");

        let provider = Arc::new(LocalProvider::new(dir.path().to_path_buf()));
        let provider_dyn = Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), provider_dyn);

        let mut ws = Workspace::new(table, vp("/left"), vp("/right")).expect("workspace");
        wait_listing(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        wait_listing(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );

        let fake = Arc::new(FakeOpener::new());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);
        let registry = build_registry().expect("registry");

        let err = registry
            .dispatch(
                &mut ws,
                "file.open_system",
                json!({ "path": "/left/does-not-exist.pdf" }),
            )
            .expect_err("missing path must fail");
        assert!(
            matches!(err, CoreError::Vfs(_)),
            "expected a typed Vfs error, got {err:?}"
        );
        assert!(fake.opened().is_empty());
    }

    /// The system-opener launch failure surfaces as a typed error, not a
    /// silent success.
    #[test]
    fn open_system_launch_failure_is_typed() {
        let dir = tempfile::tempdir().expect("tempdir");
        let left_os = dir.path().join("left");
        let right_os = dir.path().join("right");
        std::fs::create_dir(&left_os).expect("left");
        std::fs::create_dir(&right_os).expect("right");
        std::fs::write(left_os.join("report.pdf"), b"%PDF-1.4").expect("seed");

        let provider = Arc::new(LocalProvider::new(dir.path().to_path_buf()));
        let provider_dyn = Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), provider_dyn);

        let mut ws = Workspace::new(table, vp("/left"), vp("/right")).expect("workspace");
        wait_listing(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        wait_listing(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );

        let fake = Arc::new(FakeOpener::new());
        let expected_os = provider
            .to_os_path(&vp("/left/report.pdf"))
            .expect("local OS path");
        fake.refuse_path(expected_os.clone());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);
        let registry = build_registry().expect("registry");

        let err = registry
            .dispatch(
                &mut ws,
                "file.open_system",
                json!({ "path": "/left/report.pdf" }),
            )
            .expect_err("refused launch must fail");
        assert!(
            matches!(err, CoreError::SystemOpenLaunch { .. }),
            "expected SystemOpenLaunch, got {err:?}"
        );
    }

    /// Directories are not refused — the system opener is free to present
    /// them (a file manager window), unlike an external text editor.
    #[test]
    fn open_system_accepts_directory_target() {
        let dir = tempfile::tempdir().expect("tempdir");
        let left_os = dir.path().join("left");
        let right_os = dir.path().join("right");
        std::fs::create_dir(&left_os).expect("left");
        std::fs::create_dir(&right_os).expect("right");
        std::fs::create_dir(left_os.join("docs")).expect("docs");

        let provider = Arc::new(LocalProvider::new(dir.path().to_path_buf()));
        let provider_dyn = Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), provider_dyn);

        let mut ws = Workspace::new(table, vp("/left"), vp("/right")).expect("workspace");
        wait_listing(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        wait_listing(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );

        let fake = Arc::new(FakeOpener::new());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);
        let registry = build_registry().expect("registry");
        let expected_os = provider
            .to_os_path(&vp("/left/docs"))
            .expect("local OS path");

        registry
            .dispatch(&mut ws, "file.open_system", json!({ "path": "/left/docs" }))
            .expect("directories are a valid system-open target");

        assert_eq!(fake.opened(), vec![expected_os]);
    }

    /// A path with spaces reaches the opener as one exact OS path — the
    /// core-level half of the "paths with spaces survive quoting" scenario
    /// (the platform-level half lives in `helm-platform::opener`'s own
    /// tests).
    #[test]
    fn open_system_path_with_spaces_reaches_opener_intact() {
        let dir = tempfile::tempdir().expect("tempdir");
        let left_os = dir.path().join("left");
        let right_os = dir.path().join("right");
        std::fs::create_dir(&left_os).expect("left");
        std::fs::create_dir(&right_os).expect("right");
        std::fs::write(left_os.join("my report.pdf"), b"%PDF-1.4").expect("seed");

        let provider = Arc::new(LocalProvider::new(dir.path().to_path_buf()));
        let provider_dyn = Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), provider_dyn);

        let mut ws = Workspace::new(table, vp("/left"), vp("/right")).expect("workspace");
        wait_listing(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        wait_listing(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );

        let fake = Arc::new(FakeOpener::new());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);
        let registry = build_registry().expect("registry");
        let expected_os = provider
            .to_os_path(&vp("/left/my report.pdf"))
            .expect("local OS path");

        registry
            .dispatch(
                &mut ws,
                "file.open_system",
                json!({ "path": "/left/my report.pdf" }),
            )
            .expect("file.open_system with a spaced path");

        let opened = fake.opened();
        assert_eq!(opened.len(), 1);
        assert_eq!(
            opened[0], expected_os,
            "the spaced path must reach the opener exactly, not split or mangled"
        );
        assert_eq!(
            PathBuf::from(&opened[0]),
            expected_os,
            "sanity: still a single PathBuf equal to the expected OS path"
        );
    }

    /// Already-listed network Location + pane: open that Location, do not spawn.
    #[test]
    fn open_smb_assist_already_mounted_opens_pane_without_spawn() {
        let host = "atheneum";
        let share = "multimedia";
        let plan = plan_smb_mount(host, share).expect("fixture plan");
        let (matching_root, other_root) = smb_network_roots(host, share);
        let left_start = "/home";
        let right_start = "/tmp";

        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![
                    drive_entry("/", "/", VolumeKind::System),
                    drive_entry(&other_root, "fileserver.lan", VolumeKind::Network),
                    drive_entry(&matching_root, host, VolumeKind::Network),
                ],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder()
            .dir("/")
            .dir(left_start)
            .dir(right_start)
            .dir("/mnt")
            .dir("/mnt/fileserver.lan")
            .dir(&other_root)
            .dir("/mnt/atheneum")
            .dir(&matching_root)
            .build();
        let mut ws = workspace_with_drives(
            vfs,
            left_start,
            right_start,
            DriveCache::new(Box::new(probe)),
        );
        let fake = Arc::new(FakeOpener::new());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);
        let registry = build_registry().expect("registry");

        assist(&mut ws, &registry, host, share).expect("already-mounted assist must succeed");

        let matching = ws
            .list_locations(false)
            .into_iter()
            .find(|location| {
                location.kind == LocationKind::Network
                    && location.root == std::path::Path::new(&matching_root)
            })
            .expect("matching network Location must stay listed");
        let other = ws
            .list_locations(false)
            .into_iter()
            .find(|location| location.root == std::path::Path::new(&other_root))
            .expect("non-matching network Location must stay listed");
        assert_ne!(
            matching.id, other.id,
            "fixture must keep matching and loser Locations distinct"
        );
        assert_eq!(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp(&matching_root),
            "supplied pane must open the matching Location, not {other_root}"
        );
        assert_eq!(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp(right_start),
            "inactive pane must stay put"
        );
        assert!(
            fake.opened_urls().is_empty(),
            "already-mounted assist must not spawn the URL handler, opened={:?} plan={}",
            fake.opened_urls(),
            plan.url
        );
        assert!(
            fake.mounted_urls().is_empty() && fake.mounted_invokes().is_empty(),
            "already-mounted assist must not invoke mount argv"
        );
        assert!(fake.opened().is_empty(), "must not use the path opener");
    }

    /// Linux GVfs lists the share as `smb-share:server=…,share=…`, not a cifs mount.
    #[test]
    fn open_smb_assist_gvfs_smb_share_location_opens_without_spawn() {
        let host = "atheneum.local.";
        let share = "storage";
        let matching_root = "/run/user/1000/gvfs/smb-share:server=atheneum.local.,share=storage";
        let other_root = "/mnt/fileserver.lan/docs";
        let left_start = "/home";
        let right_start = "/tmp";

        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![
                    drive_entry("/", "/", VolumeKind::System),
                    drive_entry(other_root, "fileserver.lan", VolumeKind::Network),
                    drive_entry(
                        matching_root,
                        "smb-share:server=atheneum.local.,share=storage",
                        VolumeKind::Network,
                    ),
                ],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder()
            .dir("/")
            .dir(left_start)
            .dir(right_start)
            .dir("/mnt")
            .dir("/mnt/fileserver.lan")
            .dir(other_root)
            .dir("/run")
            .dir("/run/user")
            .dir("/run/user/1000")
            .dir("/run/user/1000/gvfs")
            .dir(matching_root)
            .build();
        let mut ws = workspace_with_drives(
            vfs,
            left_start,
            right_start,
            DriveCache::new(Box::new(probe)),
        );
        let fake = Arc::new(FakeOpener::new());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);
        let registry = build_registry().expect("registry");

        assist(&mut ws, &registry, host, share)
            .expect("already-mounted GVfs share must open without remounting");

        assert_eq!(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp(matching_root),
            "supplied pane must open the GVfs smb-share Location"
        );
        assert_eq!(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp(right_start),
            "inactive pane must stay put"
        );
        assert!(
            fake.mounted_urls().is_empty() && fake.mounted_invokes().is_empty(),
            "listed GVfs share must skip mount argv"
        );
    }

    #[test]
    fn open_smb_assist_missing_location_after_wait_is_typed_failure() {
        let host = "ghost.example";
        let share = "Public";
        let plan = plan_smb_mount(host, share).expect("fixture plan");
        let left_start = "/home";
        let right_start = "/tmp";

        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![drive_entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder()
            .dir("/")
            .dir(left_start)
            .dir(right_start)
            .build();
        let mut ws = workspace_with_drives(
            vfs,
            left_start,
            right_start,
            DriveCache::new(Box::new(probe)),
        );
        let fake = Arc::new(FakeOpener::new());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);
        let registry = build_registry().expect("registry");

        let err = assist(&mut ws, &registry, host, share)
            .expect_err("missing Location after wait must fail");
        let rendered = err.to_string();
        assert!(
            rendered.to_ascii_lowercase().contains("did not appear")
                || rendered.to_ascii_lowercase().contains("network location"),
            "typed miss must name the missing Location, got {rendered}"
        );
        match &err {
            CoreError::InvalidArguments { id, .. } => {
                assert_eq!(id, "locations.open_smb_assist");
            }
            other => panic!("expected InvalidArguments for a miss, got {other:?}"),
        }
        assert_eq!(
            fake.mounted_invokes(),
            vec![plan.invoke.clone()],
            "miss after wait must still have invoked mount argv"
        );
        assert!(
            fake.opened_urls().is_empty(),
            "assist must not use the URL handler, opened={:?}",
            fake.opened_urls()
        );
        assert_eq!(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp(left_start),
            "left pane path must stay unchanged on a miss"
        );
        assert_eq!(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp(right_start),
            "right pane path must stay unchanged on a miss"
        );
    }

    #[test]
    fn open_smb_assist_opener_failure_is_typed_without_changing_pane() {
        let host = "offline.example";
        let share = "Missing";
        let plan = plan_smb_mount(host, share).expect("fixture plan");
        let reason = "Error mounting location: volume doesn't exist";
        let left_start = "/home";
        let right_start = "/tmp";

        let probe = FixedProbe {
            snapshot: Mutex::new(DriveSnapshot {
                entries: vec![drive_entry("/", "/", VolumeKind::System)],
                errors: Vec::new(),
            }),
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder()
            .dir("/")
            .dir(left_start)
            .dir(right_start)
            .build();
        let mut ws = workspace_with_drives(
            vfs,
            left_start,
            right_start,
            DriveCache::new(Box::new(probe)),
        );
        let fake = Arc::new(FakeOpener::new());
        fake.fail_url_with(&plan.url, reason);
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);
        let registry = build_registry().expect("registry");

        let err =
            assist(&mut ws, &registry, host, share).expect_err("opener failure must fail assist");
        let rendered = err.to_string();
        assert!(
            matches!(err, CoreError::SystemOpenLaunch { .. }),
            "expected SystemOpenLaunch, got {err:?}"
        );
        assert!(
            rendered.contains(reason),
            "typed error must carry the opener reason, got {rendered}"
        );
        assert!(
            fake.opened_urls().is_empty() && fake.mounted_urls().is_empty(),
            "failed wait must not record a successful invoke"
        );
        assert_eq!(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp(left_start)
        );
        assert_eq!(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp(right_start)
        );
    }

    /// Matching Location is absent on the first probe (already-mounted check)
    /// and appears only on refresh after the mount argv returns.
    struct AppearOnRefreshProbe {
        matching: DriveEntry,
        base: DriveSnapshot,
        calls: AtomicUsize,
    }

    impl DriveProbe for AppearOnRefreshProbe {
        fn probe(&self) -> DriveSnapshot {
            let n = self.calls.fetch_add(1, Ordering::SeqCst);
            let mut snapshot = self.base.clone();
            if n >= 1 {
                snapshot.entries.push(self.matching.clone());
            }
            snapshot
        }
    }

    #[test]
    fn open_smb_assist_successful_handoff_opens_pane() {
        let host = "nas.local";
        let share = "Public";
        let plan = plan_smb_mount(host, share).expect("fixture plan");
        let (matching_root, other_root) = smb_network_roots(host, share);
        let left_start = "/home";
        let right_start = "/tmp";

        let probe = AppearOnRefreshProbe {
            matching: drive_entry(&matching_root, host, VolumeKind::Network),
            base: DriveSnapshot {
                entries: vec![
                    drive_entry("/", "/", VolumeKind::System),
                    drive_entry(&other_root, "fileserver.lan", VolumeKind::Network),
                ],
                errors: Vec::new(),
            },
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder()
            .dir("/")
            .dir(left_start)
            .dir(right_start)
            .dir("/mnt")
            .dir("/mnt/fileserver.lan")
            .dir(&other_root)
            .dir("/mnt/nas.local")
            .dir(&matching_root)
            .build();
        let mut ws = workspace_with_drives(
            vfs,
            left_start,
            right_start,
            DriveCache::new(Box::new(probe)),
        );
        let fake = Arc::new(FakeOpener::new());
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);
        let registry = build_registry().expect("registry");

        assist(&mut ws, &registry, host, share)
            .expect("successful handoff must open the matching Location");

        let matching = ws
            .list_locations(false)
            .into_iter()
            .find(|location| {
                location.kind == LocationKind::Network
                    && location.root == std::path::Path::new(&matching_root)
            })
            .expect("matching network Location after Open sequence");
        let other = ws
            .list_locations(false)
            .into_iter()
            .find(|location| location.root == std::path::Path::new(&other_root))
            .expect("non-matching network Location stays listed");
        assert_ne!(matching.id, other.id, "must not pick the loser Location");
        assert_eq!(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp(&matching_root),
            "supplied pane must open the matching Location that appeared after refresh"
        );
        assert_eq!(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp(right_start),
            "inactive pane must stay put"
        );
        assert_eq!(
            fake.mounted_invokes(),
            vec![plan.invoke.clone()],
            "handoff must invoke mount argv"
        );
        assert!(
            fake.opened_urls().is_empty(),
            "assist must not use the URL handler, opened={:?}",
            fake.opened_urls()
        );
    }

    #[test]
    fn open_smb_assist_failed_child_with_matching_location_still_opens_pane() {
        let host = "nas.local";
        let share = "Public";
        let plan = plan_smb_mount(host, share).expect("fixture plan");
        let reason = "already mounted";
        let (matching_root, other_root) = smb_network_roots(host, share);
        let left_start = "/home";
        let right_start = "/tmp";

        let probe = AppearOnRefreshProbe {
            matching: drive_entry(&matching_root, host, VolumeKind::Network),
            base: DriveSnapshot {
                entries: vec![
                    drive_entry("/", "/", VolumeKind::System),
                    drive_entry(&other_root, "fileserver.lan", VolumeKind::Network),
                ],
                errors: Vec::new(),
            },
            calls: AtomicUsize::new(0),
        };
        let vfs = FakeVfs::builder()
            .dir("/")
            .dir(left_start)
            .dir(right_start)
            .dir("/mnt")
            .dir("/mnt/fileserver.lan")
            .dir(&other_root)
            .dir("/mnt/nas.local")
            .dir(&matching_root)
            .build();
        let mut ws = workspace_with_drives(
            vfs,
            left_start,
            right_start,
            DriveCache::new(Box::new(probe)),
        );
        let fake = Arc::new(FakeOpener::new());
        fake.fail_url_with(&plan.url, reason);
        ws.set_system_opener(Arc::clone(&fake) as Arc<dyn SystemOpener>);
        let registry = build_registry().expect("registry");

        assist(&mut ws, &registry, host, share)
            .expect("matching Location after a failed child must still succeed");

        assert_eq!(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp(&matching_root)
        );
        assert_eq!(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp(right_start)
        );
        assert_eq!(
            fake.failed_invokes(),
            vec![plan.invoke.clone()],
            "Location-wins must still have invoked mount argv even when the child failed"
        );
        assert!(
            fake.mounted_invokes().is_empty(),
            "failed child must not record a successful invoke"
        );
    }
}
