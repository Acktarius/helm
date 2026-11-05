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
    /// Arrival view presets of pending favorite intents, applied to the
    /// session before it installs and dropped once the intent's result is
    /// retained; a remote place tab whose attempt failed keeps it (see
    /// [`Workspace::settle_place_placeholder`]).
    presets: std::collections::HashMap<String, helm_api::FavoriteViewPreset>,
    /// Place starts waiting for a permit, or for an earlier entry on the same
    /// saved connection (favorite-places Decision 4), in saved order.
    queued: VecDeque<Queued>,
    /// The tab each pending place intent owns from acceptance, in the shared
    /// recovery route at its deep folder; the session installs in place.
    placeholders: std::collections::HashMap<String, Placeholder>,
    /// Place intents whose session has installed in their tab but whose
    /// initial listing has not settled yet (args, connection attempt): they
    /// stay pending, with their placeholder (at the install generation) and
    /// preset, until it completes (Opened) or fails (Failed with the tab).
    settling: std::collections::HashMap<String, (FolderOpenArgs, Option<u64>)>,
    /// How each remote intent's connection attempt ended (newest first,
    /// bounded): connected, or the attempt and its failure. Place starts
    /// queued behind an intent of the same saved connection wait for this
    /// alone, never for that intent's own folder listing.
    connected: VecDeque<(String, ConnectionOutcome)>,
    tx: SyncSender<Finished>,
    rx: Receiver<Finished>,
}
/// How a remote intent's connection attempt ended: connected, or the attempt
/// and its failure.
type ConnectionOutcome = std::result::Result<(), (u64, CoreError)>;

/// A place start the feeder submits when it may (see [`PlaceStart`]).
struct Queued {
    args: FolderOpenArgs,
    after: Option<String>,
}

/// The tab a remote place side or group entry gets when it is accepted: an
/// Unavailable route at the saved deep folder, created (or navigated) by the
/// activation itself, at `generation`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Placeholder {
    pub(super) pane: helm_api::PaneSide,
    pub(super) tab: helm_api::TabId,
    pub(super) generation: u64,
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
            presets: std::collections::HashMap::new(),
            queued: VecDeque::new(),
            placeholders: std::collections::HashMap::new(),
            settling: std::collections::HashMap::new(),
            connected: VecDeque::new(),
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
        offer_forget: false,
    }
}

/// Search text has no filesystem meaning until an explicit path prefix is entered.
pub fn is_explicit_folder_path(text: &str) -> bool {
    text.starts_with(['@', '/', '\\', '~'])
        || text.starts_with("./")
        || text.starts_with("../")
        || text.starts_with(".\\")
        || text.starts_with("..\\")
        || text.contains("://")
        || (text.as_bytes().get(1) == Some(&b':')
            && text.as_bytes().first().is_some_and(u8::is_ascii_alphabetic))
}

impl Workspace {
    /// Recheck the displayed alias before a caller admits any work. The store
    /// revision is an observation token; an unchanged destination stays valid.
    pub fn check_alias_expectation(
        &self,
        text: &str,
        expectation: Option<&helm_api::AliasPathExpectation>,
        field: &str,
    ) -> Result<Option<helm_api::ResolvedAliasPath>> {
        self.check_alias_commit(text, expectation, field, false)
    }

    pub(super) fn check_alias_commit(
        &self,
        text: &str,
        expectation: Option<&helm_api::AliasPathExpectation>,
        field: &str,
        typed_completion: bool,
    ) -> Result<Option<helm_api::ResolvedAliasPath>> {
        use helm_api::{AliasPathError, AliasPathOutcome};
        let fresh = self.resolve_alias_entry(text);
        let native_completion = typed_completion
            && expectation.is_some_and(|expected| {
                let native_tail = match &expected.target {
                    FavoriteTarget::Local { segments } => matches!(
                        segments.last(),
                        Some(helm_api::FavoritePathSegment::Native { .. })
                    ),
                    _ => false,
                };
                native_tail
                    && crate::parse_alias_path(std::ffi::OsStr::new(text)).is_some_and(|parsed| {
                        parsed.is_ok_and(|parsed| !parsed.segments.is_empty())
                    })
                    && !fresh.as_ref().is_ok_and(|current| {
                        current
                            .as_ref()
                            .is_some_and(|current| current.target == expected.target)
                    })
            });
        let fresh = if native_completion {
            let expected = expectation
                .ok_or_else(|| invalid(field, "Preview the alias destination before committing"))?;
            // Only a retained completion supplies trustworthy native child data.
            // Its display text is deliberately never parsed back into a name.
            // Retain the exact native child name across a parent repoint. The
            // newly resolved full target is still compared below; neither its
            // base nor the native name is reconstructed from display spelling.
            let matches_expected = |alias: &helm_api::ResolvedAliasPath| {
                let same_native_child = match (&alias.target, &expected.target) {
                    (
                        FavoriteTarget::Local { segments: retained },
                        FavoriteTarget::Local { segments: entered },
                    ) => retained.last() == entered.last(),
                    _ => false,
                };
                alias.text == expected.text
                    && same_native_child
                    && alias.directory_intent == expected.directory_intent
                    && alias.bare == expected.bare
            };
            let (page, row) = self.folder_work.completions.iter()
                .filter(|page| page.status == FolderWorkStatus::Complete)
                .find_map(|page| {
                    page.rows.iter().find(|row| row.destination.alias.as_ref().is_some_and(matches_expected))
                        .map(|row| (page, row))
                })
                .ok_or_else(|| invalid(field, "Preview this child completion again; its native identity is no longer retained"))?;
            let cut = page
                .text
                .rfind(if cfg!(windows) {
                    &['/', '\\'][..]
                } else {
                    &['/'][..]
                })
                .ok_or_else(|| invalid(field, "Preview this child completion again"))?;
            let target = favorite_local_path(&row.destination.target)?;
            let name = target
                .segments()
                .last()
                .ok_or_else(|| invalid(field, "Preview this child completion again"))?;
            let mut native_text = std::ffi::OsString::from(&page.text[..=cut]);
            native_text.push(name.as_os_str());
            native_text.push(&page.text[cut..=cut]);
            self.resolve_native_alias_entry(&native_text)
        } else {
            fresh
        };
        let Some(expected) = expectation else {
            return match fresh? {
                Some(_) => {
                    Err(invalid(field, "Preview the alias destination before committing").into())
                }
                None => Ok(None),
            };
        };
        let current = match fresh {
            Ok(Some(resolution)) => resolution,
            Err(CoreError::AliasPath(error)) => {
                return Err(CoreError::AliasPath(Box::new(
                    AliasPathError::StaleResolution {
                        text: text.into(),
                        expected_revision: expected.store_revision.clone(),
                        current_revision: Some(self.favorite_state.aliases.revision().into()),
                        current: Box::new(AliasPathOutcome::Error { error: *error }),
                    },
                )));
            }
            Ok(None) => {
                return Err(
                    invalid(field, "This expectation does not describe an alias entry").into(),
                )
            }
            Err(error) => return Err(error),
        };
        if expected.text != text
            || expected.target != current.target
            || expected.directory_intent != current.directory_intent
            || expected.bare != current.bare
        {
            return Err(CoreError::AliasPath(Box::new(
                AliasPathError::StaleResolution {
                    text: text.into(),
                    expected_revision: expected.store_revision.clone(),
                    current_revision: Some(current.store_revision.clone()),
                    current: Box::new(AliasPathOutcome::Resolved {
                        resolution: current,
                    }),
                },
            )));
        }
        Ok(Some(current))
    }

    pub(super) fn folder_entry_observation(
        &self,
        text: &str,
        alias_len: u32,
    ) -> Result<helm_api::FolderEntryObservation> {
        use helm_api::{AliasPathOutcome, FolderEntryObservation};
        let outcome = match self.resolve_alias_entry(text) {
            Ok(Some(resolution)) => AliasPathOutcome::Resolved { resolution },
            Ok(None) => {
                return Ok(if is_explicit_folder_path(text) {
                    FolderEntryObservation::Path
                } else {
                    FolderEntryObservation::Search
                })
            }
            Err(CoreError::AliasPath(error)) => AliasPathOutcome::Error { error: *error },
            Err(other) => return Err(other),
        };
        let mut completions = if self.alias_unavailable(text).is_none() {
            self.favorite_state.aliases.completions(text, alias_len)?
        } else {
            None
        };
        if let Some(window) = &mut completions {
            for row in &mut window.rows {
                if let Some(record) = self.favorite_state.aliases.record(&row.alias) {
                    row.display = match &record.place {
                        helm_api::FavoritePlace::Folder(folder) => {
                            self.folder_target_display(&folder.target)
                        }
                        helm_api::FavoritePlace::Pair { left, right } => format!(
                            "{} | {}",
                            self.folder_target_display(&left.target),
                            self.folder_target_display(&right.target)
                        ),
                    };
                }
            }
        }
        Ok(FolderEntryObservation::Alias {
            outcome: Box::new(outcome),
            completions,
        })
    }

    pub(super) fn resolve_alias_entry(
        &self,
        text: &str,
    ) -> Result<Option<helm_api::ResolvedAliasPath>> {
        self.resolve_native_alias_entry(std::ffi::OsStr::new(text))
    }

    fn resolve_native_alias_entry(
        &self,
        text: &std::ffi::OsStr,
    ) -> Result<Option<helm_api::ResolvedAliasPath>> {
        let Some(parsed) = crate::parse_alias_path(text) else {
            return Ok(None);
        };
        let parsed = parsed.map_err(|error| CoreError::AliasPath(Box::new(error)))?;
        if let Some(error) = self.alias_unavailable(&text.to_string_lossy()) {
            return Err(CoreError::AliasPath(Box::new(error)));
        }
        let mut resolution = self
            .favorite_state
            .aliases
            .resolve(&parsed, |id| {
                self.cached_saved_folder_connection(id)
                    .ok()
                    .map(|saved| saved.nickname)
            })
            .map_err(|error| CoreError::AliasPath(Box::new(error)))?;
        resolution.display = self.folder_target_display(&resolution.target);
        resolution.existing_tabs = self.existing_folder_tabs(&resolution.target);
        Ok(Some(resolution))
    }

    pub(super) fn alias_unavailable(&self, text: &str) -> Option<helm_api::AliasPathError> {
        let cause = if self.hotlist_store.is_none() {
            helm_api::AliasUnavailableCause::NoStore
        } else if self.favorite_diagnostic().is_some() {
            helm_api::AliasUnavailableCause::LoadFailed
        } else {
            return None;
        };
        Some(helm_api::AliasPathError::AliasUnavailable {
            text: text.into(),
            cause,
            diagnostic: self.favorite_diagnostic(),
        })
    }

    /// Observe the current durable destination without recent accounting or I/O.
    pub fn resolve_transfer_destination(
        &self,
        args: helm_api::FolderDestinationArgs,
    ) -> Result<helm_api::FolderDestinationResolution> {
        use helm_api::FolderDestinationInput;
        if let Some(context) = &args.context {
            self.captured_folder_context_index(context)?;
        }
        let mut alias = None;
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
            FolderDestinationInput::Path { text } => {
                alias = self.resolve_alias_entry(&text)?;
                let target = match &alias {
                    Some(alias) => alias.target.clone(),
                    None => self.parse_folder_path(&text, args.context.as_ref())?,
                };
                (
                    target,
                    alias.as_ref().map(|alias| alias.favorite_id.clone()),
                    None,
                )
            }
        };
        validate_target(&target)?;
        Ok(helm_api::FolderDestinationResolution {
            alias,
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
        let mut alias = None;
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
            let text = args.path.as_deref().unwrap_or_default();
            alias = self.resolve_alias_entry(text)?;
            match &alias {
                Some(alias) => alias.target.clone(),
                None => self.parse_folder_path(text, args.context.as_ref())?,
            }
        };
        validate_target(&target)?;
        if matches!(
            target,
            FavoriteTarget::Template { .. } | FavoriteTarget::RemoteTemplate { .. }
        ) {
            return Err(CoreError::CommandNotWired(
                "dynamic favorite resolution".into(),
            ));
        }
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
            alias,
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
        if let Some(alias) = self.resolve_alias_entry(text)? {
            return Ok(alias.target);
        }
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
        if args.alias_expectation.is_some() && args.destination.favorite_id.is_some() {
            return Err(invalid(
                "alias_expectation",
                "Commit an alias as an explicit path or typed destination",
            )
            .into());
        }
        let alias_text = args.destination.path.as_deref().or_else(|| {
            args.alias_expectation
                .as_ref()
                .map(|expected| expected.text.as_str())
        });
        if let Some(text) = alias_text {
            let alias = self.check_alias_commit(
                text,
                args.alias_expectation.as_ref(),
                "alias_expectation",
                args.destination.path.is_none(),
            )?;
            if let (Some(alias), Some(target)) = (&alias, &args.destination.target) {
                if &alias.target != target {
                    return Err(invalid(
                        "alias_expectation",
                        "The typed destination must equal the displayed alias destination",
                    )
                    .into());
                }
            }
        }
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
        // A folder favorite's activation carries its arrival preset.
        let preset = self.folder_favorite_preset(args.destination.favorite_id.as_deref());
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
            self.reapply_arrival_preset(existing.tab, preset.as_ref());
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
            self.reapply_arrival_preset(capture.tab, preset.as_ref());
            let result = opened(&args, FolderWorkStatus::Unchanged, Some(capture.tab), None);
            self.retain_folder_open(args, result.clone(), None);
            return Ok(result);
        }
        let intent = args.intent.clone();
        let started = if let FavoriteTarget::SavedConnection {
            connection_id,
            relative_path,
        } = destination.target
        {
            self.begin_saved_folder_open(args, &connection_id, relative_path)
        } else {
            let target = favorite_local_path(&destination.target)?;
            self.start_folder_listing(args, target, None, None)
        };
        // The preset rides on the pending intent until its session installs.
        if let (Ok(_), Some(preset)) = (&started, preset) {
            self.folder_work.presets.insert(intent, preset);
        }
        started
    }

    /// Admit a remote place side or group entry whose tab (`placeholder`)
    /// already exists in the shared recovery route at its deep folder. The
    /// intent carries the arrival preset (applied before install) and owns the
    /// tab until its result is retained: on success the session installs in
    /// that tab, on failure the tab stays with the classified cause. A start
    /// that has no folder-work permit yet, or that waits for `after`, is
    /// queued and submitted by [`Self::poll_folder_work`] (never refused as
    /// `Busy`). Start-up failures are retained like any other outcome, so the
    /// answer is always this intent's receipt.
    pub(super) fn begin_place_folder_open(
        &mut self,
        args: FolderOpenArgs,
        preset: Option<helm_api::FavoriteViewPreset>,
        after: Option<String>,
        placeholder: Placeholder,
    ) -> Result<FolderOpenResult> {
        let intent = args.intent.clone();
        check_intent(&intent)?;
        if let Some(preset) = preset {
            self.folder_work.presets.insert(intent.clone(), preset);
        }
        self.folder_work
            .placeholders
            .insert(intent.clone(), placeholder);
        // No poll here: unrelated finished work must not move the tabs the
        // activation has just captured.
        let started = if after.is_none()
            && self.folder_work.queued.is_empty()
            && self.folder_work.pending.len() < MAX_PENDING
        {
            self.start_place_folder_open(args.clone())
        } else if self.folder_work.queued.len() >= MAX_RETAINED {
            Err(crate::FavoriteError::Busy.into())
        } else {
            self.folder_work.queued.push_back(Queued {
                args: args.clone(),
                after,
            });
            Ok(opened(&args, FolderWorkStatus::Pending, None, None))
        };
        match started {
            Ok(mut result) => {
                result.tab = Some(placeholder.tab);
                Ok(result)
            }
            Err(error) => {
                let result = opened(&args, FolderWorkStatus::Failed, None, Some(error.clone()));
                self.retain_folder_open(args, result, Some(error));
                self.folder_work
                    .opens
                    .front()
                    .map(|(_, result, _)| result.clone())
                    .ok_or_else(|| {
                        invalid("intent", "The refused place start was not retained").into()
                    })
            }
        }
    }

    /// Start a place intent whose target is a saved connection.
    fn start_place_folder_open(&mut self, args: FolderOpenArgs) -> Result<FolderOpenResult> {
        let Some(FavoriteTarget::SavedConnection {
            connection_id,
            relative_path,
        }) = args.destination.target.clone()
        else {
            return Err(invalid("target", "A place placeholder needs a saved connection").into());
        };
        self.begin_saved_folder_open(args, &connection_id, relative_path)
    }

    /// Whether `tab` is owned by a pending place intent; the reconnect sweep
    /// leaves it to that intent, which installs its session in place.
    pub(super) fn owns_place_placeholder(&self, tab: helm_api::TabId) -> bool {
        self.folder_work
            .placeholders
            .values()
            .any(|placeholder| placeholder.tab == tab)
    }

    /// The tab a still-unsettled place intent owns, if any.
    pub(super) fn place_intent_tab(&self, intent: &str) -> Option<helm_api::TabId> {
        self.folder_work
            .placeholders
            .get(intent)
            .map(|placeholder| placeholder.tab)
    }

    /// The unsettled place intent that owns `tab`, with its connection
    /// attempt, if any: a repeated activation reaching that tab answers it.
    pub(super) fn pending_place_intent(
        &self,
        tab: helm_api::TabId,
    ) -> Option<(String, Option<u64>)> {
        let (intent, _) = self
            .folder_work
            .placeholders
            .iter()
            .find(|(_, placeholder)| placeholder.tab == tab)?;
        let attempt = self
            .folder_work
            .pending
            .iter()
            .filter(|pending| &pending.intent == intent)
            .find_map(pending_open)
            .and_then(|result| result.connection_attempt)
            .or_else(|| {
                self.folder_work
                    .settling
                    .get(intent)
                    .and_then(|(_, attempt)| *attempt)
            });
        Some((intent.clone(), attempt))
    }

    /// A repeated activation reaching `tab`, owned by the unsettled place
    /// intent `intent`, carries `view`: the intent arrives with it (its
    /// session has not installed yet), or the installed session still
    /// settling has it reapplied in place, selection kept. Either way a later
    /// failure keeps this preset on the recovery tab.
    pub(super) fn replace_place_preset(
        &mut self,
        intent: &str,
        tab: helm_api::TabId,
        view: Option<&helm_api::FavoriteViewPreset>,
    ) {
        match view {
            Some(view) => {
                self.folder_work
                    .presets
                    .insert(intent.to_owned(), view.clone());
            }
            None => {
                self.folder_work.presets.remove(intent);
            }
        }
        if self.folder_work.settling.contains_key(intent) {
            self.reapply_arrival_preset(tab, view);
        }
    }

    /// The column index of a placeholder that is still exactly as the
    /// activation left it; anything else is stale.
    fn placeholder_index(&self, placeholder: &Placeholder) -> Result<usize> {
        self.column(placeholder.pane)
            .tabs()
            .iter()
            .position(|tab| {
                tab.id() == placeholder.tab && tab.route_generation() == placeholder.generation
            })
            .ok_or(CoreError::FolderTargetStale)
    }

    /// Submit queued place starts in saved order while permits allow. A start
    /// queued behind an earlier intent of its saved connection waits for that
    /// intent's connection only: once connected it lists its own folder (the
    /// earlier folder's listing outcome is not its own), and when that
    /// connection attempt failed it settles with that failure instead of
    /// starting a second attempt. An earlier intent that ended without a
    /// connection outcome (cancelled, its tab closed, already mounted) no
    /// longer holds it back.
    fn feed_queued_folder_opens(&mut self) {
        let mut index = 0;
        while let Some(queued) = self.folder_work.queued.get(index) {
            let mut leader_outcome = None;
            if let Some(after) = &queued.after {
                let connection = self
                    .folder_work
                    .connected
                    .iter()
                    .find(|(intent, _)| intent == after)
                    .map(|(_, outcome)| outcome.clone());
                match connection {
                    Some(Ok(())) => {}
                    Some(Err((attempt, error))) => {
                        leader_outcome =
                            Some((FolderWorkStatus::Failed, Some(attempt), Some(error)));
                    }
                    None if self
                        .folder_work
                        .pending
                        .iter()
                        .any(|pending| &pending.intent == after)
                        || self
                            .folder_work
                            .queued
                            .iter()
                            .any(|queued| &queued.args.intent == after) =>
                    {
                        index += 1;
                        continue;
                    }
                    None => {}
                }
            }
            if leader_outcome.is_none() && self.folder_work.pending.len() >= MAX_PENDING {
                break;
            }
            let Some(queued) = self.folder_work.queued.remove(index) else {
                break;
            };
            if let Some((status, attempt, error)) = leader_outcome {
                let mut result = opened(&queued.args, status, None, error.clone());
                result.connection_attempt = attempt;
                self.retain_folder_open(queued.args, result, error);
                continue;
            }
            if let Err(error) = self.start_place_folder_open(queued.args.clone()) {
                let status = if error == CoreError::FolderTargetStale {
                    FolderWorkStatus::Stale
                } else {
                    FolderWorkStatus::Failed
                };
                let result = opened(&queued.args, status, None, Some(error.clone()));
                self.retain_folder_open(queued.args, result, Some(error));
            }
        }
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
        // A folder open installs a new listing, including when it reuses the
        // current tab. Configured `[panel]` defaults apply first, the same
        // way `navigate_file_tab` and a new tab do. An unreadable store
        // leaves the engine defaults (soft-fail, as on those paths).
        let panel_settings = self.settings_store().cloned();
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
                    if let Some(settings) = panel_settings.and_then(|store| store.load().ok()) {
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
        mut result: FolderOpenResult,
        error: Option<CoreError>,
    ) {
        let preset = self.folder_work.presets.remove(&args.intent);
        if let Some(placeholder) = self.folder_work.placeholders.remove(&args.intent) {
            self.settle_place_placeholder(&placeholder, &mut result, error.as_ref(), preset);
        }
        self.folder_work.opens.push_front((args, result, error));
        self.folder_work.opens.truncate(MAX_RETAINED);
    }

    /// A place intent's result names the tab it owns; a failure leaves that
    /// tab in the shared recovery route with the classified cause and the
    /// intent's arrival preset, which the shared retry applies when it first
    /// installs a session there. A tab the user has since moved is left
    /// exactly as it is, and a cancelled or stale intent's preset is dropped.
    fn settle_place_placeholder(
        &mut self,
        placeholder: &Placeholder,
        result: &mut FolderOpenResult,
        error: Option<&CoreError>,
        preset: Option<helm_api::FavoriteViewPreset>,
    ) {
        let exists = self
            .column(placeholder.pane)
            .tabs()
            .iter()
            .any(|tab| tab.id() == placeholder.tab);
        if !exists {
            return;
        }
        result.tab = result.tab.or(Some(placeholder.tab));
        let (FolderWorkStatus::Failed, Some(error)) = (result.status, error) else {
            return;
        };
        let Ok(index) = self.placeholder_index(placeholder) else {
            return;
        };
        let cause = super::session_persist::classify_unavailable_cause(error);
        if let Some(tab) = self.column_mut(placeholder.pane).tab_mut(index) {
            tab.reclassify_unavailable(cause);
            tab.keep_arrival_preset(preset);
        }
        self.mark_session_dirty();
        self.bump_recovery_generation();
        self.publish_recovery_changed();
    }

    pub fn folder_open_result(&mut self, intent: &str) -> Result<FolderOpenResult> {
        self.poll_folder_work();
        let placeholder = self
            .folder_work
            .placeholders
            .get(intent)
            .map(|placeholder| placeholder.tab);
        if let Some((_, result, _)) = self
            .folder_work
            .opens
            .iter()
            .find(|(_, result, _)| result.intent == intent)
        {
            return Ok(result.clone());
        }
        if let Some(mut result) = self.folder_work.pending.iter().find_map(|pending| {
            (pending.intent == intent)
                .then(|| pending_open(pending))
                .flatten()
        }) {
            result.tab = result.tab.or(placeholder);
            return Ok(result);
        }
        if let Some(queued) = self
            .folder_work
            .queued
            .iter()
            .find(|queued| queued.args.intent == intent)
        {
            return Ok(opened(
                &queued.args,
                FolderWorkStatus::Pending,
                placeholder,
                None,
            ));
        }
        if let Some((args, attempt)) = self.folder_work.settling.get(intent) {
            let mut result = opened(args, FolderWorkStatus::Pending, placeholder, None);
            result.connection_attempt = *attempt;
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
        let alias_parent = self.resolve_alias_entry(parent_text)?;
        if alias_parent
            .as_ref()
            .is_some_and(|alias| matches!(alias.target, FavoriteTarget::SavedConnection { .. }))
        {
            for pending in &self.folder_work.pending {
                if pending.intent == args.intent {
                    pending.cancel.store(true, Ordering::Release);
                }
            }
            self.folder_work
                .completions
                .retain(|page| page.intent != args.intent);
            let mut page = completion_page(&args);
            page.status = FolderWorkStatus::Complete;
            self.folder_work.completions.push_back(page.clone());
            while self.folder_work.completions.len() > MAX_RETAINED {
                self.folder_work.completions.pop_front();
            }
            return Ok(page);
        }
        let target = match &alias_parent {
            Some(alias) => alias.target.clone(),
            None => self.parse_folder_path(parent_text, Some(&args.context))?,
        };
        let alias_prefix = parent_text.to_owned();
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
                            let alias = alias_parent.as_ref().map(|parent| {
                                let mut alias = parent.clone();
                                let separator = alias_prefix.chars().last().unwrap_or('/');
                                alias.text = format!("{alias_prefix}{name}{separator}");
                                alias.rest = format!("{}{name}{separator}", parent.rest);
                                alias.target = target.clone();
                                alias.display = child.display();
                                alias.directory_intent = true;
                                alias.bare = false;
                                alias.existing_tabs.clear();
                                alias
                            });
                            page.rows.push(FolderCompletionRow {
                                name,
                                destination: ResolvedFolderDestination {
                                    alias,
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
        if let Some(index) = self
            .folder_work
            .queued
            .iter()
            .position(|queued| queued.args.intent == intent)
        {
            if let Some(queued) = self.folder_work.queued.remove(index) {
                found = true;
                let result = opened(&queued.args, FolderWorkStatus::Cancelled, None, None);
                opens.push((queued.args, result));
            }
        }
        if let Some((args, attempt)) = self.folder_work.settling.remove(intent) {
            found = true;
            // The arrival's own session, while the intent still owns its
            // tab; a session the user has since navigated to is theirs.
            if let Some(placeholder) = self.folder_work.placeholders.get(intent).copied() {
                if let Some(file) = self
                    .placeholder_index(&placeholder)
                    .ok()
                    .and_then(|index| self.column_mut(placeholder.pane).tab_mut(index))
                    .and_then(|tab| tab.file_mut().ok())
                {
                    file.cancel_arrival();
                }
            }
            let mut result = opened(&args, FolderWorkStatus::Cancelled, None, None);
            result.connection_attempt = attempt;
            opens.push((args, result));
        }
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
                    for row in &mut page.rows {
                        if let Some(alias) = &mut row.destination.alias {
                            alias.existing_tabs = self.existing_folder_tabs(&alias.target);
                        }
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
                    let opened_target = favorite_local_target(&target);
                    let placeholder = self.folder_work.placeholders.get(&args.intent).copied();
                    let preset = self.folder_work.presets.get(&args.intent).cloned();
                    // After the worker's configured defaults, before install.
                    let result = result.inspect(|session| {
                        if let Some(preset) = &preset {
                            super::arrival::apply_arrival_view(session, preset);
                        }
                    });
                    let applied = (|| -> Result<helm_api::TabId> {
                        if let Some(placeholder) = placeholder {
                            return self.install_place_arrival(
                                &args.intent,
                                &placeholder,
                                target,
                                result?,
                                remote,
                            );
                        }
                        self.captured_folder_index(&args.context.source)?;
                        let index = self.captured_folder_index(&capture)?;
                        let session = result?;
                        let tab_id = if matches!(
                            args.mode,
                            FolderOpenMode::NewTab | FolderOpenMode::OtherNewTab
                        ) {
                            let id = self.alloc_tab_id();
                            self.bus.spawn_pump(capture.pane, id, session.events());
                            let has_parent =
                                super::navigation::parent_target_of(&self.mounts, &target)
                                    .is_some();
                            let mut tab = Tab::new(id, target, session);
                            tab.set_has_parent(has_parent);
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
                    if let Ok(tab) = &applied {
                        self.queue_arrival_landing(*tab, preset.as_ref());
                        // A place arrival stays pending, owning its tab and
                        // preset, until its initial listing settles.
                        if placeholder.is_some() {
                            self.folder_work
                                .settling
                                .insert(args.intent.clone(), (args, attempt));
                            continue;
                        }
                    }
                    let error = applied.as_ref().err().cloned();
                    let mut response = match applied {
                        Ok(tab) => opened(&args, FolderWorkStatus::Opened, Some(tab), None),
                        Err(CoreError::FolderTargetStale) => opened(
                            &args,
                            FolderWorkStatus::Stale,
                            None,
                            Some(CoreError::FolderTargetStale),
                        ),
                        Err(error) => {
                            let offer_forget = matches!(
                                error,
                                CoreError::Vfs(helm_vfs::VfsError::NotFound { .. })
                            ) && self.suggestion_offers_forget(&opened_target);
                            let mut response =
                                opened(&args, FolderWorkStatus::Failed, None, Some(error));
                            response.offer_forget = offer_forget;
                            response
                        }
                    };
                    response.connection_attempt = attempt;
                    self.retain_folder_open(args, response, error);
                }
                _ => {}
            }
        }
        self.settle_place_listings();
        self.feed_queued_folder_opens();
        self.poll_suggestions();
    }

    /// Settle each installed place arrival whose initial listing has an
    /// outcome: only a completed listing is Opened, a cancelled one is
    /// Cancelled; a failed one turns the tab into the shared recovery state
    /// through the same hook a pane's window poll uses, which reports it
    /// ([`Self::place_listing_failed`]). A tab the user has since closed,
    /// navigated or otherwise replaced is theirs: Stale, naming the tab while
    /// it still exists.
    fn settle_place_listings(&mut self) {
        let intents: Vec<String> = self.folder_work.settling.keys().cloned().collect();
        for intent in intents {
            let Some(placeholder) = self.folder_work.placeholders.get(&intent).copied() else {
                continue;
            };
            let owned = |ws: &Self| {
                ws.column(placeholder.pane)
                    .tabs()
                    .iter()
                    .find(|tab| {
                        tab.id() == placeholder.tab
                            && tab.route_generation() == placeholder.generation
                    })
                    .and_then(|tab| tab.file().ok())
                    .map(|file| file.session().enumeration_phase())
            };
            // A provider that already reported its connection lost fails the
            // arrival, whatever the listing's phase (a stream that loses its
            // provider after landing rows can still run out as Complete);
            // the shared conversion reports it (`place_listing_failed`).
            if owned(self).is_some() {
                self.settle_lost_provider_tab(placeholder.tab);
                if !self.folder_work.settling.contains_key(&intent) {
                    continue;
                }
            }
            let phase = owned(self);
            let status = match phase {
                Some(
                    crate::EnumerationPhase::Streaming
                    | crate::EnumerationPhase::Slow
                    | crate::EnumerationPhase::Stalled,
                ) => continue,
                Some(crate::EnumerationPhase::Complete) => FolderWorkStatus::Opened,
                Some(crate::EnumerationPhase::Cancelled) => FolderWorkStatus::Cancelled,
                Some(crate::EnumerationPhase::Failed) => {
                    self.settle_failed_remote_listing(placeholder.tab);
                    FolderWorkStatus::Stale
                }
                // Closed, navigated or otherwise replaced by the user.
                None => FolderWorkStatus::Stale,
            };
            if let Some((args, attempt)) = self.folder_work.settling.remove(&intent) {
                let mut result = opened(&args, status, None, None);
                result.connection_attempt = attempt;
                self.retain_folder_open(args, result, None);
            }
        }
    }

    /// A window-poll hook turned `tab`, at route generation `before`, into
    /// the shared recovery state because its listing failed, or its
    /// connection was lost, with `error`. If that was a place arrival still
    /// settling, the activation reports the failure with the tab, the tab
    /// keeps the preset for the shared retry, and the Undo-open receipt
    /// follows this automatic effect's generation. `error` is `None` when the
    /// user had already cancelled that listing: the arrival stays Cancelled
    /// and its preset is dropped, though the tab is in recovery for the lost
    /// endpoint.
    pub(super) fn place_listing_failed(
        &mut self,
        tab: helm_api::TabId,
        before: u64,
        error: Option<CoreError>,
    ) {
        let Some(intent) = self
            .folder_work
            .settling
            .keys()
            .find(|intent| {
                self.folder_work
                    .placeholders
                    .get(*intent)
                    .is_some_and(|placeholder| {
                        placeholder.tab == tab && placeholder.generation == before
                    })
            })
            .cloned()
        else {
            return;
        };
        let Some((args, attempt)) = self.folder_work.settling.remove(&intent) else {
            return;
        };
        self.folder_work.placeholders.remove(&intent);
        let preset = self.folder_work.presets.remove(&intent);
        if let Some(found) = self.find_tab_mut(tab) {
            found.keep_arrival_preset(preset.filter(|_| error.is_some()));
            let after = found.route_generation();
            self.advance_place_receipt(tab, before, after);
        }
        let status = match error {
            Some(_) => FolderWorkStatus::Failed,
            None => FolderWorkStatus::Cancelled,
        };
        let mut result = opened(&args, status, Some(tab), error.clone());
        result.connection_attempt = attempt;
        self.retain_folder_open(args, result, error);
    }

    /// A place intent's session installs in the tab it owns, which stays where
    /// the activation put it: no new tab, no reorder, no history entry, and no
    /// focus or active-tab change. The receipt's generation for that tab moves
    /// with it, because the arrival is the activation's own effect.
    fn install_place_arrival(
        &mut self,
        intent: &str,
        placeholder: &Placeholder,
        target: VPath,
        session: ListingSession,
        remote: Option<helm_api::RemoteRouteIdentity>,
    ) -> Result<helm_api::TabId> {
        let index = self.placeholder_index(placeholder)?;
        self.install_folder_session(
            placeholder.pane,
            index,
            target,
            session,
            HistoryMode::Refresh,
            remote,
        )?;
        self.note_folder_navigation(placeholder.pane, index);
        self.bump_recovery_generation();
        self.publish_recovery_changed();
        let generation = self
            .column(placeholder.pane)
            .tab(index)
            .map_or(placeholder.generation, Tab::route_generation);
        self.advance_place_receipt(placeholder.tab, placeholder.generation, generation);
        // The intent owns the tab at its install generation from now on.
        if let Some(owned) = self.folder_work.placeholders.get_mut(intent) {
            owned.generation = generation;
        }
        Ok(placeholder.tab)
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
            let connection =
                terminal.connection.as_ref().map(|_| ()).map_err(|failure| {
                    super::connection_attempts::attempt_failure_core_error(failure)
                });
            self.folder_work.connected.push_front((
                args.intent.clone(),
                connection.clone().map_err(|error| (attempt, error)),
            ));
            self.folder_work.connected.truncate(MAX_RETAINED);
            let placeholder = self.folder_work.placeholders.get(&args.intent).copied();
            let planned = (|| -> Result<VPath> {
                if let Some(placeholder) = &placeholder {
                    // A place intent answers to the tab it owns, not to the
                    // tabs captured when it was accepted.
                    self.placeholder_index(placeholder)?;
                } else {
                    self.captured_folder_index(&args.context.source)?;
                    self.captured_folder_index(target_capture(&args))?;
                }
                connection?;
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
