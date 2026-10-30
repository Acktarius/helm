//! Folder intents: bounded off-lock work, captured publication and pick-only resolution.
use super::{history::HistoryMode, Tab, Workspace};
use crate::error::Result;
use crate::favorites::{
    favorite_local_path, favorite_local_target, invalid, limit, validate_target,
};
use crate::{CoreError, ListingSession};
use helm_api::{
    CapturedFolderPane, FavoriteTarget, FolderCompletionArgs, FolderCompletionRow,
    FolderCompletionWindow, FolderOpenArgs, FolderOpenMode, FolderOpenResult, FolderResolveArgs,
    FolderWorkStatus, ResolvedFolderDestination,
};
use helm_vfs::{ProviderKind, VPath, VfsName};
use std::collections::VecDeque;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, SyncSender},
    Arc,
};

const MAX_PENDING: usize = 8;
const MAX_RETAINED: usize = 32;
const MAX_SCAN: u32 = 4096;

/// Shared lexical normalization for typed folder/transfer paths. Provider
/// policy (favorites, mounts, native name geometry) is checked by the caller.
pub(super) fn normalize_folder_components(
    mut base: Vec<VfsName>,
    mut value: String,
) -> Result<VPath> {
    if cfg!(windows) {
        value = value.replace('\\', "/");
    }
    let floor = usize::from(
        cfg!(windows)
            && base.first().is_some_and(|name| {
                name.as_os_str()
                    .to_str()
                    .is_some_and(|name| name.len() == 1 && name.as_bytes()[0].is_ascii_alphabetic())
            }),
    );
    for part in value.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if base.len() <= floor {
                    return Err(invalid("path", "This path leaves the folder root").into());
                }
                base.pop();
            }
            part => base.push(VfsName::from(part)),
        }
    }
    Ok(VPath::from_segments(base))
}

pub(super) struct FolderWork {
    pub(super) connections: std::sync::Mutex<Vec<crate::SavedConnection>>,
    remote_options: super::AutoReconnectOptions,
    pending: Vec<Pending>,
    opens: VecDeque<(FolderOpenArgs, FolderOpenResult, Option<CoreError>)>,
    completions: VecDeque<FolderCompletionWindow>,
    tx: SyncSender<Finished>,
    rx: Receiver<Finished>,
}
struct Pending {
    intent: String,
    generation: u64,
    cancel: Arc<AtomicBool>,
    action: Action,
}
enum Action {
    Open {
        args: FolderOpenArgs,
        target: VPath,
        remote: Option<helm_api::RemoteRouteIdentity>,
        attempt: Option<u64>,
    },
    Remote {
        args: FolderOpenArgs,
        saved: crate::SavedConnection,
        relative: String,
        attempt: u64,
    },
    Complete(FolderCompletionArgs),
}
enum Finished {
    Open {
        intent: String,
        result: Result<ListingSession>,
    },
    Complete(FolderCompletionWindow),
}
impl Default for FolderWork {
    fn default() -> Self {
        let (tx, rx) = mpsc::sync_channel(MAX_PENDING);
        Self {
            connections: std::sync::Mutex::new(Vec::new()),
            remote_options: Default::default(),
            pending: Vec::new(),
            opens: VecDeque::new(),
            completions: VecDeque::new(),
            tx,
            rx,
        }
    }
}
impl Drop for FolderWork {
    fn drop(&mut self) {
        for work in &self.pending {
            work.cancel.store(true, Ordering::Release);
        }
    }
}
fn check_intent(intent: &str) -> Result<()> {
    if intent.is_empty() || intent.len() > 128 || intent.chars().any(char::is_control) {
        return Err(invalid(
            "intent",
            "Use a nonempty intent identity of at most 128 bytes",
        )
        .into());
    }
    Ok(())
}
fn target_capture(args: &FolderOpenArgs) -> &CapturedFolderPane {
    match args.mode {
        FolderOpenMode::Other | FolderOpenMode::OtherNewTab => &args.context.other,
        _ => &args.context.source,
    }
}
fn opened(
    args: &FolderOpenArgs,
    status: FolderWorkStatus,
    tab: Option<helm_api::TabId>,
    error: Option<CoreError>,
) -> FolderOpenResult {
    FolderOpenResult {
        intent: args.intent.clone(),
        status,
        tab,
        error: error.map(Into::into),
        connection_attempt: None,
    }
}

/// Search text has no filesystem meaning until an explicit path prefix is entered.
pub fn is_explicit_folder_path(text: &str) -> bool {
    text.starts_with(['/', '\\', '~'])
        || text.starts_with("./")
        || text.starts_with("../")
        || text.starts_with(".\\")
        || text.starts_with("..\\")
        || text.contains("://")
        || (text.as_bytes().get(1) == Some(&b':')
            && text.as_bytes().first().is_some_and(u8::is_ascii_alphabetic))
}

impl Workspace {
    /// Observe the current durable destination without recent accounting or I/O.
    pub fn resolve_transfer_destination(
        &self,
        args: helm_api::FolderDestinationArgs,
    ) -> Result<helm_api::FolderDestinationResolution> {
        use helm_api::FolderDestinationInput;
        if let Some(context) = &args.context {
            self.captured_folder_context_index(context)?;
        }
        let (target, favorite_id, result_id) = match args.input {
            FolderDestinationInput::Favorite { id, side } => {
                self.check_favorite_cache()?;
                let record = self
                    .hotlist
                    .get_id(&id)
                    .ok_or_else(|| crate::FavoriteError::NotFound { id: id.clone() })?;
                (
                    crate::favorites::pick_only_target(record, side)?,
                    Some(id),
                    None,
                )
            }
            FolderDestinationInput::SearchResult {
                id,
                query,
                revision,
            } => {
                super::folders::validate_search_args(&query)?;
                if query.generation != args.generation {
                    return Err(CoreError::FolderTargetStale);
                }
                let (window, row) = self.cached_folder_search_result(query, Some(&id)).map_err(
                    |error| match error {
                        CoreError::Favorite(crate::FavoriteError::Conflict) => {
                            CoreError::FolderTargetStale
                        }
                        other => other,
                    },
                )?;
                if window.revision != revision {
                    return Err(CoreError::FolderTargetStale);
                }
                let row = row.ok_or(CoreError::FolderTargetStale)?;
                (row.target, row.favorite_id, Some(id))
            }
            FolderDestinationInput::Target { target, .. } => (target, None, None),
            FolderDestinationInput::Path { text } => (
                self.parse_folder_path(&text, args.context.as_ref())?,
                None,
                None,
            ),
        };
        validate_target(&target)?;
        Ok(helm_api::FolderDestinationResolution {
            generation: args.generation,
            favorite_id,
            result_id,
            destination: self.cached_transfer_destination(&target),
        })
    }

    /// No provider I/O, recent observation or connection admission on this seam.
    pub fn resolve_folder_destination(
        &self,
        args: FolderResolveArgs,
    ) -> Result<ResolvedFolderDestination> {
        if let Some(context) = &args.context {
            self.captured_folder_context_index(context)?;
        }
        if [
            args.favorite_id.is_some(),
            args.target.is_some(),
            args.path.is_some(),
        ]
        .into_iter()
        .filter(|present| *present)
        .count()
            != 1
        {
            return Err(invalid(
                "destination",
                "Choose one favorite ID, typed target or explicit path",
            )
            .into());
        }
        if args.side.is_some() && args.favorite_id.is_none() {
            return Err(invalid("side", "A side applies only to a pair favorite").into());
        }
        let target = if let Some(id) = args.favorite_id {
            self.check_favorite_cache()?;
            let record = self
                .hotlist
                .get_id(&id)
                .ok_or(crate::FavoriteError::NotFound { id: id.clone() })?;
            crate::favorites::pick_only_target(record, args.side)?
        } else if let Some(target) = args.target {
            target
        } else {
            self.parse_folder_path(
                args.path.as_deref().unwrap_or_default(),
                args.context.as_ref(),
            )?
        };
        validate_target(&target)?;
        if let FavoriteTarget::SavedConnection { connection_id, .. } = &target {
            self.cached_saved_folder_connection(connection_id)?;
        }
        if matches!(&target, FavoriteTarget::Local { .. }) {
            let path = favorite_local_path(&target)?;
            if self
                .mounts
                .resolve(&path)
                .is_ok_and(|(provider, _)| provider.kind() != ProviderKind::Local)
            {
                return Err(invalid(
                    "target",
                    "This runtime route has no durable local-folder identity",
                )
                .into());
            }
        }
        if matches!(target, FavoriteTarget::UnresolvedLegacy { .. }) {
            return Err(invalid(
                "target",
                "Choose a durable folder or connection to repair this favorite",
            )
            .into());
        }
        Ok(ResolvedFolderDestination {
            path: self.folder_target_display(&target).into(),
            target,
            source: args.source,
        })
    }

    fn parse_folder_path(
        &self,
        text: &str,
        context: Option<&helm_api::FolderOpenContext>,
    ) -> Result<FavoriteTarget> {
        if text.len() > 1024 {
            return Err(limit("query", 1024).into());
        }
        if text.chars().any(char::is_control) || !is_explicit_folder_path(text) {
            return Err(invalid(
                "path",
                "Enter an explicit folder path; ordinary words are search text",
            )
            .into());
        }
        if text.contains("://") || text.starts_with("\\\\") {
            return self.parse_saved_remote_folder(text);
        }
        if text.starts_with('\\') {
            return Err(invalid(
                "path",
                "Use a drive-rooted native path or a supported remote address",
            )
            .into());
        }
        let mut value = text.to_owned();
        let mut base = Vec::new();
        if value == "~" || value.starts_with("~/") || value.starts_with("~\\") {
            let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
                .ok_or_else(|| invalid("path", "The platform home directory is unavailable"))?;
            base = VPath::from_os_path(std::path::Path::new(&home))?
                .segments()
                .to_vec();
            value = value[1..].trim_start_matches(['/', '\\']).into();
        } else if value.as_bytes().get(1) == Some(&b':') {
            if !cfg!(windows)
                || !value
                    .get(2..)
                    .is_some_and(|rest| rest.starts_with(['/', '\\']))
            {
                return Err(
                    invalid("path", "Use an absolute path supported on this platform").into(),
                );
            }
            base.push(VfsName::from(value[..1].to_ascii_uppercase()));
            value = value[3..].into();
        } else if value.starts_with('/') {
            value = value.trim_start_matches('/').into();
        } else {
            let context =
                context.ok_or_else(|| invalid("path", "Relative paths need a captured folder"))?;
            let index = self.captured_folder_index(&context.source)?;
            let tab = self
                .column(context.source.pane)
                .tab(index)
                .ok_or(CoreError::FolderTargetStale)?;
            let file = tab
                .file()
                .map_err(|_| invalid("path", "This route has no current folder"))?;
            base = file.path().segments().to_vec();
            if !self
                .mounts
                .resolve(file.path())
                .is_ok_and(|(provider, _)| provider.kind() == ProviderKind::Local)
            {
                return Err(invalid(
                    "path",
                    "Use a saved connection-relative folder for remote paths",
                )
                .into());
            }
        }
        let target = favorite_local_target(&normalize_folder_components(base, value)?);
        validate_target(&target)?;
        Ok(target)
    }

    pub fn begin_folder_open(&mut self, args: FolderOpenArgs) -> Result<FolderOpenResult> {
        check_intent(&args.intent)?;
        self.poll_folder_work();
        if let Some(pending) = self
            .folder_work
            .pending
            .iter()
            .find(|pending| pending.intent == args.intent)
        {
            if let Action::Open { args: previous, .. } | Action::Remote { args: previous, .. } =
                &pending.action
            {
                if previous == &args {
                    if let Some(result) = pending_open(pending) {
                        return Ok(result);
                    }
                }
            }
            return Err(invalid("intent", "This intent already owns a different request").into());
        }
        if let Some((previous, result, _)) = self
            .folder_work
            .opens
            .iter()
            .find(|(_, result, _)| result.intent == args.intent)
        {
            if previous == &args {
                return Ok(result.clone());
            }
            return Err(invalid("intent", "Use a fresh identity for a different request").into());
        }
        if let Some(result) = self.folder_work.pending.iter().find_map(|pending| {
            let previous = match &pending.action {
                Action::Open { args, .. } | Action::Remote { args, .. } => args,
                Action::Complete(_) => return None,
            };
            let mut repeated = previous.clone();
            repeated.intent.clone_from(&args.intent);
            (repeated == args && !pending.cancel.load(Ordering::Acquire))
                .then(|| pending_open(pending))
                .flatten()
        }) {
            return Ok(result);
        }
        self.captured_folder_context_index(&args.context)?;
        let mut destination_args = args.destination.clone();
        destination_args.context = Some(args.context.clone());
        let destination = self.resolve_folder_destination(destination_args)?;
        if args.mode == FolderOpenMode::SwitchTab {
            let existing = args
                .existing_tab
                .as_ref()
                .ok_or_else(|| invalid("existing_tab", "Choose the exact tab to switch to"))?;
            let index = self.captured_folder_index(&CapturedFolderPane {
                pane: existing.pane,
                tab: existing.tab,
                route_generation: existing.route_generation,
            })?;
            let tab = self
                .column(existing.pane)
                .tab(index)
                .ok_or(CoreError::FolderTargetStale)?;
            if self.cached_folder_target(tab).as_ref() != Some(&destination.target) {
                return Err(CoreError::FolderTargetStale);
            }
            self.activate_tab_by_id(existing.tab)?;
            let result = opened(&args, FolderWorkStatus::Switched, Some(existing.tab), None);
            self.retain_folder_open(args, result.clone(), None);
            return Ok(result);
        }
        if args.existing_tab.is_some() {
            return Err(invalid("existing_tab", "Use switch_tab for an existing tab").into());
        }
        let capture = target_capture(&args).clone();
        let index = self.captured_folder_index(&capture)?;
        // The common activation context owns relative-path resolution, never active focus.
        if !matches!(
            args.mode,
            FolderOpenMode::NewTab | FolderOpenMode::OtherNewTab
        ) && self
            .column(capture.pane)
            .tab(index)
            .is_some_and(|tab| self.cached_folder_target(tab).as_ref() == Some(&destination.target))
        {
            self.focus_folder_target(&args, capture.tab)?;
            let result = opened(&args, FolderWorkStatus::Unchanged, Some(capture.tab), None);
            self.retain_folder_open(args, result.clone(), None);
            return Ok(result);
        }
        if let FavoriteTarget::SavedConnection {
            connection_id,
            relative_path,
        } = destination.target
        {
            return self.begin_saved_folder_open(args, &connection_id, relative_path);
        }
        let target = favorite_local_path(&destination.target)?;
        self.start_folder_listing(args, target, None, None)
    }

    fn start_folder_listing(
        &mut self,
        args: FolderOpenArgs,
        target: VPath,
        remote: Option<helm_api::RemoteRouteIdentity>,
        attempt: Option<u64>,
    ) -> Result<FolderOpenResult> {
        if self.folder_work.pending.len() >= MAX_PENDING {
            return Err(crate::FavoriteError::Busy.into());
        }
        let (provider, relative) = self.mounts.resolve(&target)?;
        let local = remote.is_none();
        if local && provider.kind() != ProviderKind::Local {
            return Err(invalid(
                "target",
                "This runtime route has no durable local-folder identity",
            )
            .into());
        }
        let policy =
            super::resolve_listing_policy(provider.kind(), &target, &self.cached_drive_locations());
        let clock = self.clock.clone();
        let tx = self.folder_work.tx.clone();
        let new_tab_settings = matches!(
            args.mode,
            FolderOpenMode::NewTab | FolderOpenMode::OtherNewTab
        )
        .then(|| self.settings_store().cloned())
        .flatten();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let intent = args.intent.clone();
        std::thread::Builder::new()
            .name("helm-folder-open".into())
            .spawn(move || {
                let result = (|| {
                    if worker_cancel.load(Ordering::Acquire) {
                        return Err(CoreError::FolderTargetStale);
                    }
                    if local {
                        let meta = provider.metadata(&relative)?;
                        if !meta.is_dir() {
                            return Err(CoreError::Vfs(helm_vfs::VfsError::NotADirectory {
                                path: relative.display(),
                            }));
                        }
                    }
                    if worker_cancel.load(Ordering::Acquire) {
                        return Err(CoreError::FolderTargetStale);
                    }
                    let session = super::open_resolved_session(provider, relative, &clock, policy)?;
                    if let Some(settings) = new_tab_settings.and_then(|store| store.load().ok()) {
                        super::apply_configured_panel_defaults(&session, &settings);
                    }
                    Ok(session)
                })();
                let _ = tx.send(Finished::Open { intent, result });
            })
            .map_err(|error| invalid("open", error.to_string()))?;
        let mut result = opened(&args, FolderWorkStatus::Pending, None, None);
        result.connection_attempt = attempt;
        self.folder_work.pending.push(Pending {
            intent: args.intent.clone(),
            generation: 0,
            cancel,
            action: Action::Open {
                args,
                target,
                remote,
                attempt,
            },
        });
        Ok(result)
    }

    /// Host-supplied trust options are ephemeral, as on existing saved-connect.
    /// Addressed attempts inherit only the known-hosts path, never trust consent.
    pub fn set_folder_connection_options(&mut self, options: super::AutoReconnectOptions) {
        self.folder_work.remote_options = options;
    }

    /// Borrow the host-owned default trust file, without consulting the provider.
    /// Internal legacy overrides take precedence when an attempt is admitted.
    pub fn connection_known_hosts_path(&self) -> Option<&std::path::Path> {
        self.folder_work.remote_options.known_hosts_path.as_deref()
    }

    fn begin_saved_folder_open(
        &mut self,
        args: FolderOpenArgs,
        id: &str,
        relative: String,
    ) -> Result<FolderOpenResult> {
        if self.folder_work.pending.len() >= MAX_PENDING {
            return Err(crate::FavoriteError::Busy.into());
        }
        let saved = self.cached_saved_folder_connection(id)?;
        let remote = super::folder_remotes::saved_identity(&saved, relative.clone());
        if let Some(target) = self.mounted_saved_folder(&saved, &relative)? {
            return self.start_folder_listing(args, target, Some(remote), None);
        }
        let attempt = self.next_routed_attempt();
        let options = &self.folder_work.remote_options;
        let request = super::ConnectionAttemptBeginArgs {
            attempt,
            action: None,
            kind: saved.kind.as_str().into(),
            host: saved.host.clone(),
            port: Some(saved.port),
            username: Some(saved.username.clone()),
            password: None,
            remote_root: saved.remote_root.clone(),
            share: saved.share.clone(),
            pane: None,
            store_secret: false,
            accept_new_host_key: options.accept_new_host_key,
            insecure_accept_any_host_key: options.insecure_accept_any_host_key,
            save: None,
            reuse_listed: true,
            command_id: Some("folders.open".into()),
            known_hosts_path: options.known_hosts_path.clone(),
            report_open: false,
            label: Some(saved.nickname.clone()),
        };
        self.begin_routed_attempt_unawaited(request, true, None)?;
        let mut result = opened(&args, FolderWorkStatus::Pending, None, None);
        result.connection_attempt = Some(attempt);
        self.folder_work.pending.push(Pending {
            intent: args.intent.clone(),
            generation: 0,
            cancel: Arc::new(AtomicBool::new(false)),
            action: Action::Remote {
                args,
                saved,
                relative,
                attempt,
            },
        });
        Ok(result)
    }

    fn focus_folder_target(
        &mut self,
        args: &FolderOpenArgs,
        destination_tab: helm_api::TabId,
    ) -> Result<()> {
        self.activate_tab_by_id(destination_tab)?;
        if matches!(
            args.mode,
            FolderOpenMode::Other | FolderOpenMode::OtherNewTab
        ) {
            let index = self.captured_folder_index(&args.context.source)?;
            self.column_mut(args.context.source.pane)
                .set_active(index)?;
            self.set_active_side(args.context.source.pane);
        }
        Ok(())
    }

    fn retain_folder_open(
        &mut self,
        args: FolderOpenArgs,
        result: FolderOpenResult,
        error: Option<CoreError>,
    ) {
        self.folder_work.opens.push_front((args, result, error));
        self.folder_work.opens.truncate(MAX_RETAINED);
    }

    pub fn folder_open_result(&mut self, intent: &str) -> Result<FolderOpenResult> {
        self.poll_folder_work();
        if let Some((_, result, _)) = self
            .folder_work
            .opens
            .iter()
            .find(|(_, result, _)| result.intent == intent)
        {
            return Ok(result.clone());
        }
        if let Some(result) = self.folder_work.pending.iter().find_map(|pending| {
            (pending.intent == intent)
                .then(|| pending_open(pending))
                .flatten()
        }) {
            return Ok(result);
        }
        Err(invalid(
            "intent",
            "This folder intent is unknown or no longer retained",
        )
        .into())
    }

    /// Headless scripts settle accepted work; event-loop hosts poll the receipt.
    pub fn wait_folder_open(
        &mut self,
        intent: &str,
        budget: std::time::Duration,
    ) -> Result<FolderOpenResult> {
        let until = std::time::Instant::now() + budget;
        loop {
            let result = self.folder_open_result(intent)?;
            match result.status {
                FolderWorkStatus::Pending if std::time::Instant::now() < until => {
                    std::thread::sleep(std::time::Duration::from_millis(1))
                }
                FolderWorkStatus::Opened
                | FolderWorkStatus::Unchanged
                | FolderWorkStatus::Switched => return Ok(result),
                FolderWorkStatus::Pending => {
                    self.cancel_folder_work(intent)?;
                    return Err(invalid(
                        "open",
                        "Folder validation did not finish within the headless wait budget",
                    )
                    .into());
                }
                _ => {
                    return Err(self
                        .folder_work
                        .opens
                        .iter()
                        .find(|(_, result, _)| result.intent == intent)
                        .and_then(|(_, _, error)| error.clone())
                        .unwrap_or(CoreError::FolderTargetStale))
                }
            }
        }
    }

    pub fn begin_folder_completion(
        &mut self,
        args: FolderCompletionArgs,
    ) -> Result<FolderCompletionWindow> {
        check_intent(&args.intent)?;
        self.poll_folder_work();
        if args.len > 200 {
            return Err(limit("window", 200).into());
        }
        if args.text.len() > 1024 {
            return Err(limit("query", 1024).into());
        }
        self.captured_folder_index(&args.context.source)?;
        if self
            .folder_work
            .opens
            .iter()
            .any(|(_, result, _)| result.intent == args.intent)
            || self.folder_work.pending.iter().any(|pending| {
                pending.intent == args.intent && !matches!(pending.action, Action::Complete(_))
            })
        {
            return Err(invalid("intent", "This identity owns a folder open").into());
        }
        let latest = self
            .folder_work
            .pending
            .iter()
            .filter(|pending| pending.intent == args.intent)
            .map(|pending| pending.generation)
            .chain(
                self.folder_work
                    .completions
                    .iter()
                    .filter(|page| page.intent == args.intent)
                    .map(|page| page.generation),
            )
            .max();
        if latest.is_some_and(|generation| args.generation <= generation) {
            return Err(CoreError::FolderTargetStale);
        }
        if self.folder_work.pending.len() >= MAX_PENDING {
            return Err(crate::FavoriteError::Busy.into());
        }
        let cut = args
            .text
            .rfind(if cfg!(windows) {
                &['/', '\\'][..]
            } else {
                &['/'][..]
            })
            .ok_or_else(|| {
                invalid(
                    "path",
                    "Type an explicit parent folder followed by a separator",
                )
            })?;
        let parent_text = &args.text[..=cut];
        let prefix = args.text[cut + 1..].to_lowercase();
        let target = self.parse_folder_path(parent_text, Some(&args.context))?;
        let parent = favorite_local_path(&target)?;
        let (provider, relative) = self.mounts.resolve(&parent)?;
        if provider.kind() != ProviderKind::Local {
            return Err(invalid("path", "Completion enumerates local parents only").into());
        }
        for pending in &self.folder_work.pending {
            if pending.intent == args.intent {
                pending.cancel.store(true, Ordering::Release);
            }
        }
        self.folder_work
            .completions
            .retain(|page| page.intent != args.intent);
        let mut page = completion_page(&args);
        let max_rows = args.len as usize;
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let tx = self.folder_work.tx.clone();
        std::thread::Builder::new()
            .name("helm-folder-complete".into())
            .spawn(move || {
                let result = (|| -> Result<()> {
                    if worker_cancel.load(Ordering::Acquire) {
                        return Ok(());
                    }
                    let stream = provider.list(&relative, Default::default())?;
                    for entry in stream.take(MAX_SCAN as usize) {
                        if worker_cancel.load(Ordering::Acquire) {
                            return Ok(());
                        }
                        page.scanned += 1;
                        let entry = entry?;
                        if entry.metadata.is_dir()
                            && entry.name.display().to_lowercase().starts_with(&prefix)
                        {
                            if page.rows.len() >= max_rows {
                                page.incomplete = true;
                                continue;
                            }
                            let name = entry.name.display();
                            let mut child = parent.clone();
                            child.push(entry.name);
                            let target = favorite_local_target(&child);
                            page.rows.push(FolderCompletionRow {
                                name,
                                destination: ResolvedFolderDestination {
                                    path: child.display().into(),
                                    target,
                                    source: Default::default(),
                                },
                            });
                        }
                    }
                    if page.scanned == MAX_SCAN {
                        page.incomplete = true;
                    }
                    page.rows.sort_by(|a, b| a.name.cmp(&b.name));
                    Ok(())
                })();
                page.status = if worker_cancel.load(Ordering::Acquire) {
                    FolderWorkStatus::Cancelled
                } else if result.is_ok() {
                    FolderWorkStatus::Complete
                } else {
                    FolderWorkStatus::Failed
                };
                page.error = result.err().map(Into::into);
                let _ = tx.send(Finished::Complete(page));
            })
            .map_err(|error| invalid("completion", error.to_string()))?;
        self.folder_work.pending.push(Pending {
            intent: args.intent.clone(),
            generation: args.generation,
            cancel,
            action: Action::Complete(args.clone()),
        });
        Ok(completion_page(&args))
    }

    pub fn folder_completion_window(
        &mut self,
        intent: &str,
        generation: u64,
    ) -> Result<FolderCompletionWindow> {
        self.poll_folder_work();
        let latest = self
            .folder_work
            .pending
            .iter()
            .filter(|pending| pending.intent == intent)
            .map(|pending| pending.generation)
            .chain(
                self.folder_work
                    .completions
                    .iter()
                    .filter(|page| page.intent == intent)
                    .map(|page| page.generation),
            )
            .max();
        if latest != Some(generation) {
            return Err(CoreError::FolderTargetStale);
        }
        if let Some(page) = self
            .folder_work
            .completions
            .iter()
            .find(|page| page.intent == intent && page.generation == generation)
        {
            return Ok(page.clone());
        }
        if let Some(Pending {
            action: Action::Complete(args),
            ..
        }) = self
            .folder_work
            .pending
            .iter()
            .find(|pending| pending.intent == intent && pending.generation == generation)
        {
            return Ok(completion_page(args));
        }
        Err(CoreError::FolderTargetStale)
    }

    /// Cancellation retains the worker's permit until it really exits.
    pub fn cancel_folder_work(&mut self, intent: &str) -> Result<()> {
        let mut found = false;
        let mut opens = Vec::new();
        let mut completions = Vec::new();
        let mut attempts = Vec::new();
        for pending in &self.folder_work.pending {
            if pending.intent == intent {
                found = true;
                pending.cancel.store(true, Ordering::Release);
                match &pending.action {
                    Action::Open { args, .. } => opens.push((
                        args.clone(),
                        opened(args, FolderWorkStatus::Cancelled, None, None),
                    )),
                    Action::Remote { args, attempt, .. } => {
                        let mut result = opened(args, FolderWorkStatus::Cancelled, None, None);
                        result.connection_attempt = Some(*attempt);
                        opens.push((args.clone(), result));
                        attempts.push(*attempt);
                    }
                    Action::Complete(args) => {
                        let mut page = completion_page(args);
                        page.status = FolderWorkStatus::Cancelled;
                        completions.push(page);
                    }
                }
            }
        }
        for attempt in attempts {
            self.cancel_connection_attempt(attempt)?;
        }
        for (args, result) in opens {
            self.retain_folder_open(args, result, None);
        }
        for page in completions {
            self.folder_work.completions.push_front(page);
        }
        self.folder_work.completions.truncate(MAX_RETAINED);
        if found
            || self
                .folder_work
                .opens
                .iter()
                .any(|(_, result, _)| result.intent == intent)
            || self
                .folder_work
                .completions
                .iter()
                .any(|page| page.intent == intent)
        {
            Ok(())
        } else {
            Err(invalid("intent", "This folder intent is unknown").into())
        }
    }

    pub fn poll_folder_work(&mut self) {
        self.poll_remote_folder_work();
        while let Ok(finished) = self.folder_work.rx.try_recv() {
            let (intent, generation) = match &finished {
                Finished::Open { intent, .. } => (intent.as_str(), 0),
                Finished::Complete(page) => (page.intent.as_str(), page.generation),
            };
            let Some(index) =
                self.folder_work.pending.iter().position(|pending| {
                    pending.intent == intent && pending.generation == generation
                })
            else {
                continue;
            };
            let pending = self.folder_work.pending.remove(index);
            if pending.cancel.load(Ordering::Acquire) {
                continue;
            }
            match (pending.action, finished) {
                (Action::Complete(args), Finished::Complete(mut page)) => {
                    if self.captured_folder_index(&args.context.source).is_err() {
                        page.status = FolderWorkStatus::Stale;
                        page.rows.clear();
                    }
                    self.folder_work.completions.push_front(page);
                    self.folder_work.completions.truncate(MAX_RETAINED);
                }
                (
                    Action::Open {
                        args,
                        target,
                        remote,
                        attempt,
                    },
                    Finished::Open { result, .. },
                ) => {
                    let capture = target_capture(&args).clone();
                    let applied = (|| -> Result<helm_api::TabId> {
                        self.captured_folder_index(&args.context.source)?;
                        let index = self.captured_folder_index(&capture)?;
                        let session = result?;
                        let tab_id = if matches!(
                            args.mode,
                            FolderOpenMode::NewTab | FolderOpenMode::OtherNewTab
                        ) {
                            let id = self.alloc_tab_id();
                            self.bus.spawn_pump(capture.pane, id, session.events());
                            let mut tab = Tab::new(id, target, session);
                            tab.set_remote_identity(remote);
                            self.column_mut(capture.pane).push_tab(tab);
                            self.mark_session_dirty();
                            let index = self.column(capture.pane).active_index();
                            self.note_folder_navigation(capture.pane, index);
                            id
                        } else {
                            self.install_folder_session(
                                capture.pane,
                                index,
                                target,
                                session,
                                HistoryMode::Push,
                                remote,
                            )?;
                            capture.tab
                        };
                        // Activate the addressed destination tab, including an inactive captured tab.
                        self.focus_folder_target(&args, tab_id)?;
                        Ok(tab_id)
                    })();
                    let error = applied.as_ref().err().cloned();
                    let mut response = match applied {
                        Ok(tab) => opened(&args, FolderWorkStatus::Opened, Some(tab), None),
                        Err(CoreError::FolderTargetStale) => opened(
                            &args,
                            FolderWorkStatus::Stale,
                            None,
                            Some(CoreError::FolderTargetStale),
                        ),
                        Err(error) => opened(&args, FolderWorkStatus::Failed, None, Some(error)),
                    };
                    response.connection_attempt = attempt;
                    self.retain_folder_open(args, response, error);
                }
                _ => {}
            }
        }
    }

    fn poll_remote_folder_work(&mut self) {
        if !self
            .folder_work
            .pending
            .iter()
            .any(|pending| matches!(pending.action, Action::Remote { .. }))
        {
            return;
        }
        let _ = self.take_attempt_completions();
        let finished: Vec<_> = self
            .folder_work
            .pending
            .iter()
            .enumerate()
            .filter_map(|(index, pending)| {
                if let Action::Remote { attempt, .. } = pending.action {
                    self.connection_attempts
                        .terminal_attempt(attempt)
                        .map(|terminal| (index, terminal))
                } else {
                    None
                }
            })
            .collect();
        for (index, terminal) in finished.into_iter().rev() {
            let pending = self.folder_work.pending.remove(index);
            if pending.cancel.load(Ordering::Acquire) {
                continue;
            }
            let Action::Remote {
                args,
                saved,
                relative,
                attempt,
            } = pending.action
            else {
                continue;
            };
            let planned = (|| -> Result<VPath> {
                self.captured_folder_index(&args.context.source)?;
                self.captured_folder_index(target_capture(&args))?;
                terminal.connection.map_err(|failure| {
                    super::connection_attempts::attempt_failure_core_error(&failure)
                })?;
                // A connection edited/forgotten during authentication is stale,
                // even if its old transport successfully completed.
                if super::folder_remotes::saved_identity(
                    &self.cached_saved_folder_connection(&saved.id)?,
                    relative.clone(),
                ) != super::folder_remotes::saved_identity(&saved, relative.clone())
                {
                    return Err(CoreError::FolderTargetStale);
                }
                self.mounted_saved_folder(&saved, &relative)?
                    .ok_or_else(|| {
                        invalid(
                            "connection",
                            "The connected endpoint has no matching mounted folder",
                        )
                        .into()
                    })
            })();
            let started = planned.and_then(|target| {
                self.start_folder_listing(
                    args.clone(),
                    target,
                    Some(super::folder_remotes::saved_identity(&saved, relative)),
                    Some(attempt),
                )
            });
            if let Err(error) = started {
                let status = if error == CoreError::FolderTargetStale {
                    FolderWorkStatus::Stale
                } else {
                    FolderWorkStatus::Failed
                };
                let mut response = opened(&args, status, None, Some(error.clone()));
                response.connection_attempt = Some(attempt);
                self.retain_folder_open(args, response, Some(error));
            }
        }
    }
}

fn pending_open(pending: &Pending) -> Option<FolderOpenResult> {
    let (args, attempt) = match &pending.action {
        Action::Open { args, attempt, .. } => (args, *attempt),
        Action::Remote { args, attempt, .. } => (args, Some(*attempt)),
        Action::Complete(_) => return None,
    };
    let mut result = opened(args, FolderWorkStatus::Pending, None, None);
    result.connection_attempt = attempt;
    Some(result)
}

fn completion_page(args: &FolderCompletionArgs) -> FolderCompletionWindow {
    FolderCompletionWindow {
        intent: args.intent.clone(),
        generation: args.generation,
        text: args.text.clone(),
        status: FolderWorkStatus::Pending,
        rows: Vec::with_capacity(args.len as usize),
        scanned: 0,
        incomplete: false,
        error: None,
    }
}
