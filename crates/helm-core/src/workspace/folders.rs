//! Cached folder search and session-only navigation history.
use std::collections::{HashMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::sync::{Mutex, MutexGuard, PoisonError};

use helm_api::{
    FavoriteQuickKey, FavoriteTarget, FolderExistingTab, FolderSearchArgs, FolderSearchRow,
    FolderSearchSource, FolderSearchWindow, PaneSide, TabId,
};

use super::{Tab, Workspace};
use crate::error::Result;
use crate::favorites::{favorite_local_target, favorite_target_display, limit};

const MAX_RECENT_FOLDERS: usize = 200;

pub(super) struct FolderState {
    visits: Mutex<FolderVisits>,
}

struct FolderVisits {
    enabled: bool,
    revision: u64,
    recent: VecDeque<FavoriteTarget>,
    pending: Vec<PendingVisit>,
}

struct PendingVisit {
    tab: TabId,
    generation: u64,
    target: FavoriteTarget,
}

impl Default for FolderState {
    fn default() -> Self {
        Self::new(true)
    }
}

impl FolderState {
    pub(super) fn new(enabled: bool) -> Self {
        Self {
            visits: Mutex::new(FolderVisits {
                enabled,
                revision: 0,
                recent: VecDeque::new(),
                pending: Vec::new(),
            }),
        }
    }
    fn visits(&self) -> MutexGuard<'_, FolderVisits> {
        self.visits.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

struct Candidate {
    row: FolderSearchRow,
    fields: Vec<String>,
    exact: Vec<String>,
    order: usize,
}

impl Candidate {
    fn new(id: String, name: String, target: FavoriteTarget, order: usize) -> Self {
        let path = favorite_target_display(&target);
        Self {
            exact: vec![name.to_lowercase()],
            fields: vec![name.to_lowercase(), path.to_lowercase()],
            order,
            row: FolderSearchRow {
                availability: helm_api::FolderAvailability::Ready,
                id,
                name,
                path: path.into(),
                target,
                favorite_id: None,
                group: None,
                quick_key: None,
                recent: false,
                existing_tabs: Vec::new(),
                switch_tab: None,
            },
        }
    }
}

impl Workspace {
    /// Reads only cached routes/provider identity. Remote saved-ID lookup is
    /// supplied by the connection cache, never by opening a connection here.
    pub(super) fn cached_folder_target(&self, tab: &Tab) -> Option<FavoriteTarget> {
        let file = tab.file().ok()?;
        if let Some(target) = self.saved_folder_target_at(file.path()) {
            return Some(target);
        }
        let (provider, _) = self.mounts.resolve(file.path()).ok()?;
        (matches!(provider.kind(), helm_vfs::ProviderKind::Local)
            && self.remote_identity_at(file.path()).is_none())
        .then(|| favorite_local_target(file.path()))
    }

    /// Observe terminal success, never listing batches, cancellation or failure.
    /// Callers also observe before replacing/closing a route so a completed
    /// generation cannot be lost when its tab moves on.
    pub fn record_successful_folder_visits(&self) {
        let mut visits = self.folder_state.visits();
        let tabs: Vec<_> = [PaneSide::Left, PaneSide::Right]
            .into_iter()
            .flat_map(|side| self.column(side).tabs())
            .collect();
        for pending in std::mem::take(&mut visits.pending) {
            let Some(tab) = tabs.iter().find(|tab| {
                tab.id() == pending.tab && tab.route_generation() == pending.generation
            }) else {
                continue;
            };
            let Ok(file) = tab.file() else {
                continue;
            };
            match file.session().enumeration_phase() {
                crate::EnumerationPhase::Complete if visits.enabled => {
                    visits.recent.retain(|saved| saved != &pending.target);
                    visits.recent.push_front(pending.target);
                    visits.recent.truncate(MAX_RECENT_FOLDERS);
                    visits.revision = visits.revision.wrapping_add(1);
                }
                crate::EnumerationPhase::Streaming
                | crate::EnumerationPhase::Slow
                | crate::EnumerationPhase::Stalled => visits.pending.push(pending),
                _ => {}
            }
        }
    }

    pub(super) fn note_folder_navigation(&self, side: PaneSide, index: usize) {
        let Some(tab) = self.column(side).tab(index) else {
            return;
        };
        let Some(target) = self.cached_folder_target(tab) else {
            return;
        };
        let mut visits = self.folder_state.visits();
        visits.pending.retain(|pending| pending.tab != tab.id());
        if visits.enabled {
            visits.pending.push(PendingVisit {
                tab: tab.id(),
                generation: tab.route_generation(),
                target,
            });
        }
    }

    pub fn clear_recent_folders(&self) {
        self.record_successful_folder_visits();
        let mut visits = self.folder_state.visits();
        visits.recent.clear();
        visits.revision = visits.revision.wrapping_add(1);
    }

    pub(super) fn set_record_recent_folders(&self, enabled: bool) {
        self.record_successful_folder_visits();
        let mut visits = self.folder_state.visits();
        visits.enabled = enabled;
        if !enabled {
            visits.recent.clear();
            visits.pending.clear();
        }
        visits.revision = visits.revision.wrapping_add(1);
    }

    pub fn folder_search(&self, query: FolderSearchArgs) -> Result<FolderSearchWindow> {
        if query.text.len() > 1024 {
            return Err(limit("query", 1024).into());
        }
        if query.len > 200 {
            return Err(limit("window", 200).into());
        }
        self.record_successful_folder_visits();
        let visits = self.folder_state.visits();
        let recent = visits.recent.clone();
        let recent_revision = visits.revision;
        drop(visits);
        let groups: HashMap<_, _> = self
            .hotlist
            .groups()
            .iter()
            .map(|group| (group.id.as_str(), group.name.as_str()))
            .collect();
        let mut candidates: Vec<Candidate> = Vec::new();
        let mut identities = HashMap::new();
        let mut quick_keys = Vec::new();
        for (order, record) in self.hotlist.entries().iter().enumerate() {
            let group = record
                .group_id
                .as_deref()
                .and_then(|id| groups.get(id))
                .copied();
            let index = *identities.entry(record.target.clone()).or_insert_with(|| {
                let index = candidates.len();
                let mut candidate = Candidate::new(
                    record.id.clone(),
                    record.name.clone(),
                    record.target.clone(),
                    order,
                );
                candidate.row.favorite_id = Some(record.id.clone());
                candidate.row.group = group.map(str::to_owned);
                candidate.row.quick_key = record.quick_key;
                candidates.push(candidate);
                index
            });
            let candidate = &mut candidates[index];
            candidate.fields.push(record.name.to_lowercase());
            candidate.exact.push(record.name.to_lowercase());
            if let Some(alias) = &record.alias {
                candidate.fields.push(alias.to_lowercase());
                candidate.exact.push(alias.to_lowercase());
            }
            if let Some(group) = group {
                candidate.fields.push(group.to_lowercase());
            }
            if let Some(slot) = record.quick_key {
                quick_keys.push(FavoriteQuickKey {
                    slot,
                    id: record.id.clone(),
                    name: record.name.clone(),
                });
            }
        }
        quick_keys.sort_by_key(|key| key.slot);
        for (order, target) in recent.iter().enumerate() {
            let index = *identities.entry(target.clone()).or_insert_with(|| {
                let index = candidates.len();
                let name = folder_label(target);
                candidates.push(Candidate::new(
                    target_id("recent", target),
                    name,
                    target.clone(),
                    order,
                ));
                index
            });
            candidates[index].row.recent = true;
        }
        let mut tabs = Vec::new();
        for side in [PaneSide::Left, PaneSide::Right] {
            for tab in self.column(side).tabs() {
                let Some(target) = self.cached_folder_target(tab) else {
                    continue;
                };
                let existing = FolderExistingTab {
                    pane: side,
                    tab: tab.id(),
                    route_generation: tab.route_generation(),
                };
                tabs.push((target.clone(), existing.clone()));
                let index = *identities.entry(target.clone()).or_insert_with(|| {
                    let index = candidates.len();
                    candidates.push(Candidate::new(
                        target_id("folder", &target),
                        folder_label(&target),
                        target,
                        index,
                    ));
                    index
                });
                candidates[index].row.existing_tabs.push(existing);
            }
        }
        let store_revision = self.hotlist.revision();
        for candidate in &mut candidates {
            let display = self.folder_target_display(&candidate.row.target);
            candidate.fields.push(display.to_lowercase());
            candidate.row.path = display.into();
            if let FavoriteTarget::SavedConnection { connection_id, .. } = &candidate.row.target {
                if let Ok(saved) = self.cached_saved_folder_connection(connection_id) {
                    candidate.fields.push(saved.nickname.to_lowercase());
                }
            }
        }
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        store_revision.hash(&mut hash);
        recent_revision.hash(&mut hash);
        query.text.hash(&mut hash);
        (query.source as u8).hash(&mut hash);
        for saved in self
            .folder_work
            .connections
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
        {
            saved.id.hash(&mut hash);
            saved.nickname.hash(&mut hash);
            saved.host.hash(&mut hash);
            saved.port.hash(&mut hash);
            saved.username.hash(&mut hash);
            saved.remote_root.hash(&mut hash);
            saved.share.hash(&mut hash);
        }
        let mut locations = self.cached_drive_locations();
        locations.extend(self.remote_locations.values().cloned());
        locations.sort_by(|a, b| a.id.cmp(&b.id));
        for location in locations {
            location.id.hash(&mut hash);
            location.root.hash(&mut hash);
            if let Ok(path) = helm_vfs::VPath::from_os_path(&location.root) {
                self.mounts.provider_kind_at(&path).ok().hash(&mut hash);
            }
        }
        for (target, existing) in &tabs {
            target.hash(&mut hash);
            existing.tab.hash(&mut hash);
            existing.route_generation.hash(&mut hash);
            (existing.pane as u8).hash(&mut hash);
        }
        let revision = format!("folders:{:016x}", hash.finish());
        if query
            .expected_revision
            .as_ref()
            .is_some_and(|expected| *expected != revision)
        {
            return Err(crate::FavoriteError::Conflict.into());
        }
        if query.source == FolderSearchSource::OpenTabs {
            candidates = tabs
                .into_iter()
                .filter_map(|(target, tab)| {
                    let index = *identities.get(&target)?;
                    let source = &candidates[index];
                    let mut candidate = Candidate::new(
                        format!("tab:{}", tab.tab.get()),
                        source.row.name.clone(),
                        target,
                        index,
                    );
                    candidate.fields = source.fields.clone();
                    candidate.exact = source.exact.clone();
                    candidate.row.path = source.row.path.clone();
                    candidate.row.favorite_id = source.row.favorite_id.clone();
                    candidate.row.group = source.row.group.clone();
                    candidate.row.recent = source.row.recent;
                    candidate.row.existing_tabs = vec![tab.clone()];
                    candidate.row.switch_tab = Some(tab);
                    Some(candidate)
                })
                .collect();
        } else {
            let mut extra_recent = 0;
            candidates.retain(|candidate| match query.source {
                FolderSearchSource::Favorites => candidate.row.favorite_id.is_some(),
                FolderSearchSource::Recent => candidate.row.recent,
                FolderSearchSource::All if query.text.trim().is_empty() => {
                    if candidate.row.favorite_id.is_some() {
                        true
                    } else if candidate.row.recent && extra_recent < 5 {
                        extra_recent += 1;
                        true
                    } else {
                        false
                    }
                }
                _ => true,
            });
        }
        let text = query.text.trim().to_lowercase();
        let words: Vec<_> = text.split_whitespace().collect();
        let direct_exists = words.is_empty()
            || candidates
                .iter()
                .any(|candidate| direct_rank(candidate, &text, &words).is_some());
        let mut ranked: Vec<_> = candidates
            .into_iter()
            .filter_map(|candidate| {
                let rank = if words.is_empty() {
                    Some(0)
                } else if direct_exists {
                    direct_rank(&candidate, &text, &words)
                } else {
                    words
                        .iter()
                        .all(|word| {
                            candidate
                                .fields
                                .iter()
                                .any(|field| subsequence(word, field))
                        })
                        .then_some(3)
                }?;
                let favorite = candidate.row.favorite_id.is_some()
                    && !(words.is_empty() && query.source == FolderSearchSource::Recent);
                let order = if query.source == FolderSearchSource::Recent {
                    recent
                        .iter()
                        .position(|target| *target == candidate.row.target)
                        .unwrap_or(usize::MAX)
                } else {
                    candidate.order
                };
                Some((rank, !favorite, order, candidate.row))
            })
            .collect();
        ranked.sort_by(|a, b| (a.0, a.1, a.2, &a.3.id).cmp(&(b.0, b.1, b.2, &b.3.id)));
        let total = ranked.len() as u64;
        let rows: Vec<_> = ranked
            .into_iter()
            .skip(usize::try_from(query.offset).unwrap_or(usize::MAX))
            .take(query.len as usize)
            .map(|ranked| {
                let mut row = ranked.3;
                row.availability = self.cached_folder_availability(&row.target);
                row
            })
            .collect();
        Ok(FolderSearchWindow {
            bindings: helm_api::FolderPickerBindings::default(),
            revision,
            store_revision,
            offset: query.offset,
            total,
            more: query.offset.saturating_add(rows.len() as u64) < total,
            rows,
            text: query.text,
            source: query.source,
            quick_keys,
            diagnostic: self.favorite_diagnostic(),
        })
    }
}

fn target_id(prefix: &str, target: &FavoriteTarget) -> String {
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    target.hash(&mut hash);
    format!("{prefix}:{:016x}", hash.finish())
}

fn folder_label(target: &FavoriteTarget) -> String {
    favorite_target_display(target)
        .rsplit('/')
        .find(|part| !part.is_empty())
        .unwrap_or("/")
        .to_owned()
}

fn direct_rank(candidate: &Candidate, text: &str, words: &[&str]) -> Option<u8> {
    if !words
        .iter()
        .all(|word| candidate.fields.iter().any(|field| field.contains(word)))
    {
        return None;
    }
    if candidate.exact.iter().any(|field| field == text) {
        return Some(0);
    }
    if words.iter().all(|word| {
        candidate.fields.iter().any(|field| {
            field.starts_with(word)
                || field
                    .split(['/', '\\', ' ', '-', '_'])
                    .any(|part| part.starts_with(word))
        })
    }) {
        Some(1)
    } else {
        Some(2)
    }
}

fn subsequence(needle: &str, haystack: &str) -> bool {
    let mut chars = haystack.chars();
    needle
        .chars()
        .all(|wanted| chars.by_ref().any(|found| found == wanted))
}
