//! Favorites and folders presentation. Core owns identity, ranking, and the store.

use std::collections::HashMap;

use helm_api::{
    FavoriteGroup, FavoriteRecord, FavoriteTarget, FolderAvailability, FolderCompletionWindow,
    FolderExistingTab, FolderOpenContext, FolderOpenMode, FolderResolveArgs, FolderSearchArgs,
    FolderSearchRow, FolderSearchSource, FolderSearchWindow, HotlistEntry, HotlistWindow,
};

pub(crate) const FAVORITES_CHROME_ROWS: u16 = 4;

#[cfg(test)]
mod scoped_binding_tests {
    use super::*;

    #[test]
    fn picker_hints_use_supplied_transfer_and_navigation_bindings() {
        let context = serde_json::from_value(serde_json::json!({
            "source":{"pane":"left","tab":1,"route_generation":0},
            "other":{"pane":"right","tab":2,"route_generation":0}
        }))
        .expect("context");
        let mut picker = FavoritesPicker::new(context, 5);
        let bindings = helm_api::FolderPickerBindings {
            copy_here: Some("Ctrl+K, Ctrl+C".into()),
            move_here: None,
            new_tab: "Ctrl+T".into(),
            ..Default::default()
        };
        picker.apply_search(FolderSearchWindow {
            mode: helm_api::FolderSearchMode::Browse,
            generation: 0,
            path_input: false,
            bindings,
            revision: "test".into(),
            store_revision: "test".into(),
            offset: 0,
            total: 0,
            rows: vec![],
            diagnostic: None,
            more: false,
            text: String::new(),
            source: FolderSearchSource::All,
            quick_keys: vec![],
            pairs: vec![],
            pairs_total: 0,
            groups: vec![],
        });
        let hint = picker.lines(10).pop().expect("hints");
        assert!(hint.contains("Ctrl+K, Ctrl+C Copy here"), "{hint}");
        assert!(hint.contains("Ctrl+T New"), "{hint}");
        assert!(!hint.contains("F6"), "{hint}");
    }
}

pub(crate) fn favorites_query_len(height: u16) -> u32 {
    if height < 6 {
        return 0;
    }
    u32::from(height.saturating_sub(FAVORITES_CHROME_ROWS)).clamp(1, 200)
}

pub(crate) fn source_label(source: FolderSearchSource) -> &'static str {
    match source {
        FolderSearchSource::All => "All",
        FolderSearchSource::Favorites => "Favorites",
        FolderSearchSource::Recent => "Recent",
        FolderSearchSource::OpenTabs => "Open",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FolderActivation {
    pub(crate) mode: FolderOpenMode,
    pub(crate) favorite_id: Option<String>,
    pub(crate) target: Option<FavoriteTarget>,
    pub(crate) existing_tab: Option<FolderExistingTab>,
    pub(crate) source: FolderSearchSource,
}

#[derive(Debug, Clone)]
pub(crate) struct FavoritesPicker {
    pub(crate) open_mode: FolderOpenMode,
    pub(crate) pending_chords: Vec<String>,
    query: String,
    source: FolderSearchSource,
    selected_id: Option<String>,
    context: FolderOpenContext,
    window: Option<FolderSearchWindow>,
    completion: Option<FolderCompletionWindow>,
    requested_len: u32,
    completion_text: Option<String>,
    completion_generation: u64,
    want_completion: bool,
}

impl FavoritesPicker {
    pub(crate) fn new(context: FolderOpenContext, requested_len: u32) -> Self {
        Self {
            open_mode: FolderOpenMode::Current,
            pending_chords: Vec::new(),
            query: String::new(),
            source: FolderSearchSource::All,
            selected_id: None,
            context,
            window: None,
            completion: None,
            requested_len,
            completion_text: None,
            completion_generation: 0,
            want_completion: false,
        }
    }

    pub(crate) fn destination_args(&self) -> Option<helm_api::FolderDestinationArgs> {
        let window = self.window.as_ref()?;
        Some(helm_api::FolderDestinationArgs {
            input: helm_api::FolderDestinationInput::SearchResult {
                id: self.selected_id.clone()?,
                query: self.search_args(),
                revision: window.revision.clone(),
            },
            context: Some(self.context.clone()),
            generation: 0,
        })
    }

    pub(crate) fn selected_id(&self) -> Option<&str> {
        self.selected_id.as_deref()
    }

    pub(crate) fn context(&self) -> &FolderOpenContext {
        &self.context
    }

    pub(crate) fn requested_len(&self) -> u32 {
        self.requested_len
    }

    pub(crate) fn bindings(&self) -> Option<&helm_api::FolderPickerBindings> {
        self.window.as_ref().map(|window| &window.bindings)
    }

    pub(crate) fn search_args(&self) -> FolderSearchArgs {
        FolderSearchArgs {
            text: self.query.clone(),
            source: self.source,
            offset: 0,
            len: self.requested_len.max(1),
            expected_revision: None,
            mode: helm_api::FolderSearchMode::Browse,
            generation: 0,
        }
    }

    pub(crate) fn set_len(&mut self, len: u32) -> bool {
        if self.requested_len == len {
            return false;
        }
        self.requested_len = len;
        true
    }

    pub(crate) fn apply_search(&mut self, window: FolderSearchWindow) {
        let kept = self
            .selected_id
            .as_ref()
            .is_some_and(|id| window.rows.iter().any(|row| &row.id == id));
        if !kept {
            self.selected_id = window.rows.first().map(|row| row.id.clone());
        }
        self.window = Some(window);
    }

    pub(crate) fn apply_completion(&mut self, window: FolderCompletionWindow) {
        self.completion = Some(window);
    }

    pub(crate) fn clear_plain_completion(&mut self) {
        if !self.query.contains('/') && !self.query.contains('\\') {
            self.completion = None;
            self.completion_text = None;
        }
    }

    pub(crate) fn request_completion(&mut self) {
        self.want_completion = true;
        self.completion_text = None;
    }

    pub(crate) fn completion_request(&self) -> Option<(u64, String)> {
        if !self.want_completion {
            return None;
        }
        let text = self.query.clone();
        if !text.contains('/') && !text.contains('\\') {
            return None;
        }
        if self.completion_text.as_deref() == Some(text.as_str()) {
            return None;
        }
        Some((self.completion_generation.saturating_add(1), text))
    }

    pub(crate) fn note_completion_request(&mut self, generation: u64, text: String) {
        self.want_completion = false;
        self.completion_generation = generation;
        self.completion_text = Some(text);
        self.completion = None;
    }

    pub(crate) fn completion_poll(&self) -> Option<(u64, &str)> {
        self.completion_text
            .as_deref()
            .map(|text| (self.completion_generation, text))
    }

    pub(crate) fn push_char(&mut self, ch: char) {
        if self.query.len() + ch.len_utf8() > 1024 {
            return;
        }
        self.query.push(ch);
    }

    pub(crate) fn pop_char(&mut self) {
        self.query.pop();
    }

    pub(crate) fn move_selection(&mut self, delta: isize) {
        let Some(window) = &self.window else {
            return;
        };
        if window.rows.is_empty() {
            return;
        }
        let current = self
            .selected_id
            .as_ref()
            .and_then(|id| window.rows.iter().position(|row| &row.id == id))
            .unwrap_or(0);
        let next = if delta < 0 {
            current.saturating_sub(delta.unsigned_abs())
        } else {
            current
                .saturating_add(delta as usize)
                .min(window.rows.len() - 1)
        };
        self.selected_id = Some(window.rows[next].id.clone());
    }

    pub(crate) fn cycle_source(&mut self) {
        self.source = match self.source {
            FolderSearchSource::All => FolderSearchSource::Favorites,
            FolderSearchSource::Favorites => FolderSearchSource::Recent,
            FolderSearchSource::Recent => FolderSearchSource::OpenTabs,
            FolderSearchSource::OpenTabs => FolderSearchSource::All,
        };
    }

    pub(crate) fn quick_favorite_id(&self, slot: u8) -> Option<String> {
        self.window.as_ref().and_then(|window| {
            window
                .quick_keys
                .iter()
                .find(|key| key.slot == slot)
                .map(|key| key.id.clone())
        })
    }

    pub(crate) fn selected_activation(&self, mode: FolderOpenMode) -> Option<FolderActivation> {
        let row = self.selected_row()?;
        let existing_tab = if mode == FolderOpenMode::SwitchTab {
            row.switch_tab
                .clone()
                .or_else(|| row.existing_tabs.first().cloned())
        } else {
            None
        };
        if mode == FolderOpenMode::SwitchTab && existing_tab.is_none() {
            return None;
        }
        Some(self.activation(
            mode,
            row.favorite_id.clone(),
            Some(row.target.clone()),
            existing_tab,
        ))
    }

    pub(crate) fn quick_activation(&self, slot: u8) -> Option<FolderActivation> {
        let id = self.quick_favorite_id(slot)?;
        Some(self.activation(FolderOpenMode::Current, Some(id), None, None))
    }

    fn activation(
        &self,
        mode: FolderOpenMode,
        favorite_id: Option<String>,
        target: Option<FavoriteTarget>,
        existing_tab: Option<FolderExistingTab>,
    ) -> FolderActivation {
        let target = if favorite_id.is_some() { None } else { target };
        FolderActivation {
            mode,
            favorite_id,
            target,
            existing_tab,
            source: self.source,
        }
    }

    fn selected_row(&self) -> Option<&FolderSearchRow> {
        let window = self.window.as_ref()?;
        self.selected_id
            .as_ref()
            .and_then(|id| window.rows.iter().find(|row| &row.id == id))
            .or_else(|| window.rows.first())
    }

    pub(crate) fn to_resolve(&self, activation: &FolderActivation) -> FolderResolveArgs {
        FolderResolveArgs {
            favorite_id: activation.favorite_id.clone(),
            target: activation.target.clone(),
            path: None,
            source: activation.source,
            context: None,
            side: None,
        }
    }

    pub(crate) fn lines(&self, height: u16) -> Vec<String> {
        let body = usize::from(height.saturating_sub(FAVORITES_CHROME_ROWS));
        let mut lines = vec![
            format!("Favorites  Source: {}", source_label(self.source)),
            format!("Search: {}_", self.query),
            format!("Rows:{}", self.requested_len),
        ];
        let mut body_lines = Vec::new();
        if let Some(window) = &self.window {
            for row in window.rows.iter().take(body) {
                let selected = self.selected_id.as_deref() == Some(row.id.as_str());
                let path = if selected {
                    format!(" {}", row.path.as_str())
                } else {
                    String::new()
                };
                body_lines.push(format!("Id:{} {}{path}", row.id, row.name));
            }
        }
        if let Some(completion) = &self.completion {
            for row in &completion.rows {
                if body_lines.len() >= body {
                    break;
                }
                body_lines.push(format!("Complete:{}", row.name));
            }
        }
        lines.extend(body_lines);
        while lines.len() + 1 < usize::from(height) {
            lines.push(String::new());
        }
        let hint = self
            .bindings()
            .map(|keys| {
                let mut hints = Vec::new();
                if let Some(key) = &keys.copy_here {
                    hints.push(format!("{key} Copy here"));
                }
                if let Some(key) = &keys.move_here {
                    hints.push(format!("{key} Move here"));
                }
                hints.push(format!(
                    "{} New  {} Other  {}+1 Quick  {} Open",
                    keys.new_tab, keys.other, keys.quick_key_modifier, keys.open
                ));
                hints.push("Ctrl+E Tab  Ctrl+I Complete  F2 Source  Esc".into());
                hints.join("  ")
            })
            .unwrap_or_else(|| "Esc".into());
        lines.push(hint);
        lines.truncate(usize::from(height));
        lines
    }
}

const MANAGER_HINT: &str = "Ctrl+A Add  Ctrl+S Save  Esc Cancel  Del Remove  Ctrl+Z Undo  Ctrl+Down Reorder  Ctrl+G Group  Ctrl+F Filter  Ctrl+R Refresh";

pub(crate) fn availability_label(availability: &FolderAvailability) -> String {
    match availability {
        FolderAvailability::Ready => "Ready".to_string(),
        FolderAvailability::ConnectionRequired => "Connection required".to_string(),
        FolderAvailability::Repair { reason } => reason.clone(),
    }
}

#[derive(Debug, Clone)]
pub(crate) struct FavoritesManager {
    revision: String,
    entries: Vec<HotlistEntry>,
    groups: Vec<FavoriteGroup>,
    availability: HashMap<String, String>,
    selected: Option<String>,
    draft_name: String,
    group_name: String,
    filter: String,
    filtering: bool,
    naming_group: bool,
    dirty: bool,
    confirm_discard: bool,
    diagnostic: Option<String>,
    error: Option<String>,
    undo_token: Option<String>,
}

impl FavoritesManager {
    pub(crate) fn new() -> Self {
        Self {
            revision: String::new(),
            entries: Vec::new(),
            groups: Vec::new(),
            availability: HashMap::new(),
            selected: None,
            draft_name: String::new(),
            group_name: String::new(),
            filter: String::new(),
            filtering: false,
            naming_group: false,
            dirty: false,
            confirm_discard: false,
            diagnostic: None,
            error: None,
            undo_token: None,
        }
    }

    pub(crate) fn revision(&self) -> &str {
        &self.revision
    }

    pub(crate) fn selected_id(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    pub(crate) fn group_name(&self) -> &str {
        &self.group_name
    }

    pub(crate) fn filter(&self) -> &str {
        &self.filter
    }

    pub(crate) fn dirty(&self) -> bool {
        self.dirty
    }

    pub(crate) fn undo_token(&self) -> Option<&str> {
        self.undo_token.as_deref()
    }

    pub(crate) fn naming_group(&self) -> bool {
        self.naming_group
    }

    pub(crate) fn group_id_named(&self, name: &str) -> Option<String> {
        self.groups
            .iter()
            .find(|group| group.name == name)
            .map(|group| group.id.clone())
    }

    pub(crate) fn selected_record(&self) -> Option<FavoriteRecord> {
        let entry = self.selected_entry()?;
        // The manager edits labels and groups only (pair and preset fields are
        // favorite-places 6.1), so the observed place is saved back unchanged:
        // a pair keeps both sides and every target keeps its preset.
        let place = match (&entry.kind, &entry.pair) {
            (helm_api::FavoriteRecordKind::Pair, Some(sides)) => helm_api::FavoritePlace::Pair {
                left: helm_api::FavoritePlaceTarget {
                    target: sides.left.target.clone(),
                    view: sides.left.view.clone(),
                },
                right: helm_api::FavoritePlaceTarget {
                    target: sides.right.target.clone(),
                    view: sides.right.view.clone(),
                },
            },
            // A pair observed without its sides cannot be saved faithfully.
            (helm_api::FavoriteRecordKind::Pair, None) => return None,
            (helm_api::FavoriteRecordKind::Folder, _) => {
                helm_api::FavoritePlace::Folder(helm_api::FavoritePlaceTarget {
                    target: entry.target.clone(),
                    view: entry.view.clone(),
                })
            }
        };
        Some(FavoriteRecord {
            id: entry.id.clone(),
            name: self.draft_name.clone(),
            place,
            group_id: entry.group_id.clone(),
            alias: entry.alias.clone(),
            quick_key: entry.quick_key,
        })
    }

    pub(crate) fn apply_window(&mut self, window: HotlistWindow, preserve_draft: bool) {
        self.revision = window.revision;
        self.entries = window.entries;
        self.groups = window.groups;
        self.diagnostic = window.diagnostic;
        if self
            .selected
            .as_ref()
            .is_none_or(|id| !self.entries.iter().any(|entry| &entry.id == id))
        {
            self.selected = self.entries.first().map(|entry| entry.id.clone());
        }
        if !preserve_draft {
            self.reset_draft();
        }
    }

    pub(crate) fn set_availability(&mut self, availability: HashMap<String, String>) {
        self.availability = availability;
    }

    pub(crate) fn note_mutation(&mut self, revision: String, undo_token: Option<String>) {
        self.revision = revision;
        if undo_token.is_some() {
            self.undo_token = undo_token;
        }
        self.error = None;
        self.dirty = false;
        self.confirm_discard = false;
        self.naming_group = false;
    }

    pub(crate) fn fail(&mut self, message: String) {
        self.error = Some(message);
    }

    pub(crate) fn begin_filter(&mut self) {
        self.filtering = true;
        self.filter.clear();
        self.confirm_discard = false;
    }

    pub(crate) fn begin_group(&mut self) {
        self.naming_group = true;
        self.filtering = false;
        self.group_name.clear();
        self.confirm_discard = false;
    }

    pub(crate) fn push_char(&mut self, ch: char) {
        if self.confirm_discard {
            return;
        }
        if self.filtering {
            self.filter.push(ch);
            return;
        }
        if self.naming_group {
            self.group_name.push(ch);
            return;
        }
        self.draft_name.push(ch);
        self.dirty = true;
        self.confirm_discard = false;
    }

    pub(crate) fn pop_char(&mut self) {
        if self.filtering {
            self.filter.pop();
            return;
        }
        if self.naming_group {
            self.group_name.pop();
            return;
        }
        if self.draft_name.pop().is_some() {
            self.dirty = true;
        }
    }

    pub(crate) fn clear_filter(&mut self) {
        self.filtering = false;
        self.filter.clear();
    }

    pub(crate) fn move_selection(&mut self, delta: isize) -> bool {
        if self.dirty || self.entries.is_empty() {
            return false;
        }
        let current = self
            .selected
            .as_ref()
            .and_then(|id| self.entries.iter().position(|entry| &entry.id == id))
            .unwrap_or(0);
        let next = if delta < 0 {
            current.saturating_sub(delta.unsigned_abs())
        } else {
            current
                .saturating_add(delta as usize)
                .min(self.entries.len() - 1)
        };
        self.selected = Some(self.entries[next].id.clone());
        self.reset_draft();
        true
    }

    pub(crate) fn request_discard(&mut self) -> bool {
        if self.filtering {
            return false;
        }
        if !self.dirty {
            return false;
        }
        self.confirm_discard = true;
        true
    }

    pub(crate) fn keep_draft(&mut self) {
        self.confirm_discard = false;
    }

    pub(crate) fn confirm_discard(&self) -> bool {
        self.confirm_discard
    }

    fn reset_draft(&mut self) {
        self.draft_name = self
            .selected_entry()
            .map(|entry| entry.name.clone())
            .unwrap_or_default();
        self.dirty = false;
        self.confirm_discard = false;
        self.naming_group = false;
    }

    fn selected_entry(&self) -> Option<&HotlistEntry> {
        self.selected
            .as_ref()
            .and_then(|id| self.entries.iter().find(|entry| &entry.id == id))
    }

    pub(crate) fn lines(&self, height: u16) -> Vec<String> {
        let mut lines = vec![
            "Favorites manager".to_string(),
            format!("Filter: {}", self.filter),
            format!("Draft:{}", self.draft_name),
            format!("Group:{}", self.group_name),
        ];
        if self.confirm_discard {
            lines.push("Discard draft? y discards, n keeps editing".to_string());
        }
        if let Some(error) = &self.error {
            lines.push(format!("Error: {error}"));
        }
        if let Some(diagnostic) = &self.diagnostic {
            lines.push(format!("Store: {diagnostic}"));
        }
        if self.entries.is_empty() {
            lines.push(if self.filter.trim().is_empty() {
                "No favorites".to_string()
            } else {
                "No match".to_string()
            });
        }
        for entry in &self.entries {
            let availability = self
                .availability
                .get(&entry.id)
                .map(String::as_str)
                .unwrap_or("");
            let group = entry
                .group_id
                .as_ref()
                .and_then(|id| self.groups.iter().find(|group| &group.id == id))
                .map(|group| group.name.as_str())
                .unwrap_or("");
            lines.push(format!(
                "Id:{} {} {} {}",
                entry.id, entry.name, availability, group
            ));
        }
        while lines.len() + 1 < usize::from(height) {
            lines.push(String::new());
        }
        lines.push(MANAGER_HINT.to_string());
        lines.truncate(usize::from(height));
        lines
    }
}
