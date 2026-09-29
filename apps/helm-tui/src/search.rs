use std::num::NonZeroU16;

use helm_api::{ApiError, EnumerationPhase, FindOutcome, FindResult};
use ratatui::{style::Style, text::Line};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SearchFocus {
    Name,
    Content,
    Root,
    Results,
}

impl SearchFocus {
    pub(crate) fn next(self) -> Self {
        match self {
            Self::Name => Self::Content,
            Self::Content => Self::Root,
            Self::Root => Self::Results,
            Self::Results => Self::Name,
        }
    }

    pub(crate) fn previous(self) -> Self {
        match self {
            Self::Name => Self::Results,
            Self::Content => Self::Name,
            Self::Root => Self::Content,
            Self::Results => Self::Root,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SearchDrafts {
    pub(crate) name: String,
    pub(crate) content: String,
    pub(crate) root: String,
}

impl SearchDrafts {
    pub(crate) fn push(&mut self, focus: SearchFocus, character: char) {
        if let Some(field) = self.field_mut(focus) {
            field.push(character);
        }
    }

    pub(crate) fn backspace(&mut self, focus: SearchFocus) {
        if let Some(field) = self.field_mut(focus) {
            field.pop();
        }
    }

    fn field_mut(&mut self, focus: SearchFocus) -> Option<&mut String> {
        match focus {
            SearchFocus::Name => Some(&mut self.name),
            SearchFocus::Content => Some(&mut self.content),
            SearchFocus::Root => Some(&mut self.root),
            SearchFocus::Results => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct SearchSelection {
    highlighted: Option<u64>,
}

impl SearchSelection {
    pub(crate) fn new(total: u64) -> Self {
        let mut selection = Self::default();
        selection.reconcile(total);
        selection
    }

    pub(crate) fn highlighted(self) -> Option<u64> {
        self.highlighted
    }

    pub(crate) fn reconcile(&mut self, total: u64) {
        self.highlighted = match (self.highlighted, total) {
            (_, 0) => None,
            (Some(index), _) => Some(index.min(total - 1)),
            (None, _) => Some(0),
        };
    }

    pub(crate) fn row_up(&mut self, total: u64) {
        self.reconcile(total);
        self.highlighted = self.highlighted.map(|index| index.saturating_sub(1));
    }

    pub(crate) fn row_down(&mut self, total: u64) {
        self.reconcile(total);
        self.highlighted = self
            .highlighted
            .map(|index| index.saturating_add(1).min(total.saturating_sub(1)));
    }

    pub(crate) fn page_up(&mut self, rows: NonZeroU16, total: u64) {
        self.reconcile(total);
        self.highlighted = self
            .highlighted
            .map(|index| index.saturating_sub(u64::from(rows.get())));
    }

    pub(crate) fn page_down(&mut self, rows: NonZeroU16, total: u64) {
        self.reconcile(total);
        self.highlighted = self.highlighted.map(|index| {
            index
                .saturating_add(u64::from(rows.get()))
                .min(total.saturating_sub(1))
        });
    }

    pub(crate) fn home(&mut self, total: u64) {
        self.highlighted = (total != 0).then_some(0);
    }

    pub(crate) fn end(&mut self, total: u64) {
        self.highlighted = total.checked_sub(1);
    }
}

pub(crate) enum SearchProjectionState<'a> {
    Ready,
    Starting,
    Fresh(&'a FindResult),
    Stale {
        last_good: &'a FindResult,
        error: &'a ApiError,
    },
    Error(&'a ApiError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SearchProjection {
    pub(crate) rows: Vec<String>,
    pub(crate) status: String,
}

pub(crate) fn project_search(
    state: SearchProjectionState<'_>,
    width: u16,
    height: u16,
) -> SearchProjection {
    if width == 0 {
        return SearchProjection {
            rows: Vec::new(),
            status: String::new(),
        };
    }

    let (result, status) = match state {
        SearchProjectionState::Ready => (None, "Ready · Enter to search".into()),
        SearchProjectionState::Starting => (None, "Starting".into()),
        SearchProjectionState::Fresh(result) => (Some(result), fresh_status(result)),
        SearchProjectionState::Stale { last_good, error } => {
            (Some(last_good), format!("Stale · {}", typed_error(error)))
        }
        SearchProjectionState::Error(error) => (None, typed_error(error)),
    };
    let mut rows = result
        .into_iter()
        .flat_map(|result| result.window.rows.iter())
        .take(usize::from(height))
        .map(|row| display_columns(&row.name, u64::from(width)))
        .collect::<Vec<_>>();
    rows.truncate(usize::from(height));

    SearchProjection {
        rows,
        status: display_columns(&status, u64::from(width)),
    }
}

/// Status line for a fresh observation. How a settled walk ended comes from
/// core's typed [`FindOutcome`], never from the phase: a stopped walk also
/// settles on [`EnumerationPhase::Complete`], and an observation without an
/// outcome is not proof that the walk finished.
fn fresh_status(result: &FindResult) -> String {
    let total = result.window.total;
    match (result.outcome, result.window.enumeration_phase) {
        (FindOutcome::Failed, _) | (_, EnumerationPhase::Failed) => {
            match result.window.listing_error.as_ref() {
                Some(error) => format!("Failed · {}", typed_error(error)),
                None => "Failed".into(),
            }
        }
        (FindOutcome::Stopped, _) => format!("Stopped · {total} hits (partial)"),
        (FindOutcome::Exhausted, _) if total == 0 => "Complete · No matches".into(),
        (FindOutcome::Exhausted, _) => format!("Complete · {total} hits"),
        (_, EnumerationPhase::Streaming) => format!("Searching · {total} hits"),
        (_, EnumerationPhase::Slow) => format!("Slow · {total} hits"),
        (_, EnumerationPhase::Stalled) => format!("Stalled · {total} hits"),
        (_, EnumerationPhase::Cancelled) => "Cancelled".into(),
        (FindOutcome::Running | FindOutcome::Unknown, EnumerationPhase::Complete) => {
            format!("Ended · {total} hits")
        }
    }
}

fn typed_error(error: &ApiError) -> String {
    format!("{:?}: {}", error.kind, error.reason)
}

fn display_columns(text: &str, width: u64) -> String {
    let line = Line::from(text);
    let mut used = 0_u64;
    let mut visible = String::new();

    for grapheme in line.styled_graphemes(Style::default()) {
        let grapheme_width = Line::from(grapheme.symbol).width() as u64;
        if grapheme_width == 0 {
            visible.push_str(grapheme.symbol);
            continue;
        }
        if used.saturating_add(grapheme_width) > width {
            break;
        }
        visible.push_str(grapheme.symbol);
        used = used.saturating_add(grapheme_width);
    }
    visible
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU16;

    use helm_api::{
        ApiError, ApiErrorKind, EnumerationPhase, FindOutcome, FindResult, Row, WindowResult,
    };
    use ratatui::text::Line;

    use super::{
        project_search, SearchDrafts, SearchFocus, SearchProjectionState, SearchSelection,
    };

    #[test]
    fn focus_cycles_fields_and_results_in_both_directions() {
        let order = [
            SearchFocus::Name,
            SearchFocus::Content,
            SearchFocus::Root,
            SearchFocus::Results,
        ];
        let mut focus = order[0];

        for expected in order.iter().copied().cycle().skip(1).take(order.len()) {
            focus = focus.next();
            assert_eq!(focus, expected);
        }
        for expected in order.iter().copied().rev().cycle().take(order.len()) {
            focus = focus.previous();
            assert_eq!(focus, expected);
        }
    }

    #[test]
    fn draft_editing_changes_only_the_focused_field_and_preserves_unicode() {
        let mut drafts = SearchDrafts {
            name: "*.rs".into(),
            content: "needle".into(),
            root: "/work".into(),
        };

        drafts.push(SearchFocus::Name, '🦀');
        drafts.backspace(SearchFocus::Content);
        drafts.push(SearchFocus::Root, '窗');
        drafts.push(SearchFocus::Results, 'x');
        drafts.backspace(SearchFocus::Results);

        assert_eq!(drafts.name, "*.rs🦀");
        assert_eq!(drafts.content, "needl");
        assert_eq!(drafts.root, "/work窗");
    }

    #[test]
    fn result_selection_uses_absolute_saturating_row_page_home_and_end_movement() {
        let hits = ["a", "b", "c", "d", "e"];
        let total = hits.len() as u64;
        let visible = &hits[..3];
        let page = NonZeroU16::new(visible.len() as u16).expect("fixture page is non-zero");
        let mut selection = SearchSelection::new(total);

        assert_eq!(selection.highlighted(), Some(0));
        selection.row_up(total);
        assert_eq!(selection.highlighted(), Some(0));
        selection.page_down(page, total);
        assert_eq!(selection.highlighted(), Some(visible.len() as u64));
        selection.page_down(page, total);
        assert_eq!(selection.highlighted(), Some(total - 1));
        selection.row_down(total);
        assert_eq!(selection.highlighted(), Some(total - 1));
        selection.page_up(page, total);
        assert_eq!(
            selection.highlighted(),
            Some(total - 1 - visible.len() as u64)
        );
        selection.home(total);
        assert_eq!(selection.highlighted(), Some(0));
        selection.end(total);
        assert_eq!(selection.highlighted(), Some(total - 1));

        selection.reconcile(0);
        assert_eq!(selection.highlighted(), None);
        selection.row_down(0);
        assert_eq!(selection.highlighted(), None);
    }

    fn row(name: &str) -> Row {
        Row {
            name: name.into(),
            size: 0,
            is_dir: false,
            is_symlink: false,
            is_hidden: false,
            mtime: None,
            selected: false,
            pending_cut: false,
            entry_token: None,
        }
    }

    fn find_result(
        rows: Vec<Row>,
        total: u64,
        phase: EnumerationPhase,
        error: Option<ApiError>,
    ) -> FindResult {
        FindResult {
            window: WindowResult {
                source_id: 0,
                rows,
                total,
                generation: 1,
                cursor_index: None,
                complete: matches!(phase, EnumerationPhase::Complete | EnumerationPhase::Failed),
                enumeration_phase: phase,
                listing_error: error,
            },
            find_cursor: 0,
            scanned: 0,
            current_dir: None,
            // What core reports alongside each phase; the stop/unknown
            // cases are built explicitly where a test needs them.
            outcome: match phase {
                EnumerationPhase::Streaming | EnumerationPhase::Slow => FindOutcome::Running,
                EnumerationPhase::Complete => FindOutcome::Exhausted,
                EnumerationPhase::Failed => FindOutcome::Failed,
                EnumerationPhase::Stalled | EnumerationPhase::Cancelled => FindOutcome::Unknown,
            },
            query: None,
            coverage: Default::default(),
        }
    }

    /// workspace-find-redesign 2.4: a stopped walk settles on the legacy
    /// Complete phase (`complete` = "a poller may stop"), so the status must
    /// come from the typed outcome — a stop reads as partial results, and an
    /// observation without an outcome is never shown as a finished search.
    #[test]
    fn find_redesign_2_4_status_reads_the_typed_outcome_not_the_complete_phase() {
        let rows = vec![row("/tmp/alpha.rs"), row("/tmp/beta.rs")];
        let total = rows.len() as u64;
        let settled = |outcome: FindOutcome| FindResult {
            outcome,
            ..find_result(rows.clone(), total, EnumerationPhase::Complete, None)
        };
        let status = |result: &FindResult| {
            project_search(SearchProjectionState::Fresh(result), 80, 4).status
        };

        let stopped = status(&settled(FindOutcome::Stopped));
        assert!(stopped.contains("Stopped"), "{stopped:?}");
        assert!(stopped.contains(&total.to_string()), "{stopped:?}");
        assert!(!stopped.contains("Complete"), "{stopped:?}");

        let exhausted = status(&settled(FindOutcome::Exhausted));
        assert!(exhausted.contains("Complete"), "{exhausted:?}");
        assert!(!exhausted.contains("Stopped"), "{exhausted:?}");

        let unknown = status(&settled(FindOutcome::Unknown));
        assert!(unknown.contains(&total.to_string()), "{unknown:?}");
        for claim in ["Complete", "No matches", "Stopped", "Searching"] {
            assert!(
                !unknown.contains(claim),
                "{unknown:?} must not claim {claim}"
            );
        }

        let stopped_empty = status(&FindResult {
            outcome: FindOutcome::Stopped,
            ..find_result(Vec::new(), 0, EnumerationPhase::Complete, None)
        });
        assert!(stopped_empty.contains("Stopped"), "{stopped_empty:?}");
        assert!(
            !stopped_empty.contains("No matches"),
            "a stopped walk has not proven there are no matches: {stopped_empty:?}"
        );
    }

    fn typed_error(reason: &str) -> ApiError {
        ApiError {
            kind: ApiErrorKind::Ops,
            target: Some("fixture".into()),
            reason: reason.into(),
            action: Some("retry".into()),
        }
    }

    #[test]
    fn projection_distinguishes_every_lifecycle_empty_stale_and_typed_error_state() {
        let fixture_rows = vec![row("/tmp/alpha.rs")];
        let total = fixture_rows.len() as u64;
        let width = 80;
        let height = 4;
        let cases = [
            ("starting", SearchProjectionState::Starting, "Starting"),
            (
                "searching",
                SearchProjectionState::Fresh(&find_result(
                    fixture_rows.clone(),
                    total,
                    EnumerationPhase::Streaming,
                    None,
                )),
                "Searching",
            ),
            (
                "slow",
                SearchProjectionState::Fresh(&find_result(
                    Vec::new(),
                    0,
                    EnumerationPhase::Slow,
                    None,
                )),
                "Slow",
            ),
            (
                "complete",
                SearchProjectionState::Fresh(&find_result(
                    fixture_rows.clone(),
                    total,
                    EnumerationPhase::Complete,
                    None,
                )),
                "Complete",
            ),
            (
                "empty",
                SearchProjectionState::Fresh(&find_result(
                    Vec::new(),
                    0,
                    EnumerationPhase::Complete,
                    None,
                )),
                "No matches",
            ),
            (
                "failed",
                SearchProjectionState::Fresh(&find_result(
                    Vec::new(),
                    0,
                    EnumerationPhase::Failed,
                    Some(typed_error("walk denied")),
                )),
                "Failed",
            ),
            (
                "stalled",
                SearchProjectionState::Fresh(&find_result(
                    fixture_rows.clone(),
                    total,
                    EnumerationPhase::Stalled,
                    None,
                )),
                "Stalled",
            ),
            (
                "cancelled",
                SearchProjectionState::Fresh(&find_result(
                    Vec::new(),
                    0,
                    EnumerationPhase::Cancelled,
                    None,
                )),
                "Cancelled",
            ),
            (
                "stale",
                SearchProjectionState::Stale {
                    last_good: &find_result(
                        fixture_rows.clone(),
                        total,
                        EnumerationPhase::Streaming,
                        None,
                    ),
                    error: &typed_error("refresh denied"),
                },
                "Stale",
            ),
            (
                "typed error",
                SearchProjectionState::Error(&typed_error("query denied")),
                "Ops: query denied",
            ),
        ];

        for (name, state, expected) in cases {
            let projection = project_search(state, width, height);
            assert!(
                projection.status.contains(expected),
                "{name} status {:?} must contain {expected:?}",
                projection.status
            );
            assert!(projection.rows.len() <= usize::from(height));
        }

        let failed = project_search(
            SearchProjectionState::Fresh(&find_result(
                Vec::new(),
                0,
                EnumerationPhase::Failed,
                Some(typed_error("walk denied")),
            )),
            width,
            height,
        );
        assert!(!failed.status.contains("Complete"));
        assert!(!failed.status.contains("No matches"));

        // Spec requirement (network-listing-budgets, frontend-api): Stalled and
        // Cancelled must each be distinguishable from Failed and from a
        // finished (Complete) listing, not just present as *some* status text.
        let stalled = project_search(
            SearchProjectionState::Fresh(&find_result(
                fixture_rows.clone(),
                total,
                EnumerationPhase::Stalled,
                None,
            )),
            width,
            height,
        );
        assert!(
            stalled.status.contains(&total.to_string()),
            "stalled status {:?} must still surface the hit count",
            stalled.status
        );
        assert!(!stalled.status.contains("Failed"));
        assert!(!stalled.status.contains("Complete"));

        let cancelled = project_search(
            SearchProjectionState::Fresh(&find_result(
                Vec::new(),
                0,
                EnumerationPhase::Cancelled,
                None,
            )),
            width,
            height,
        );
        assert!(!cancelled.status.contains("Failed"));
        assert!(!cancelled.status.contains("Complete"));
    }

    #[test]
    fn projection_clips_paths_by_display_columns_and_keeps_graphemes_whole() {
        let paths = [
            "/界/alpha.rs",
            "e\u{301}/very-long-name.rs",
            "\u{200b}/zero-width.rs",
        ];
        let rows = paths.iter().map(|path| row(path)).collect::<Vec<_>>();
        let width = Line::from("/界/al").width() as u16;
        let result = find_result(rows, paths.len() as u64, EnumerationPhase::Complete, None);

        let projection = project_search(
            SearchProjectionState::Fresh(&result),
            width,
            paths.len() as u16,
        );

        assert_eq!(projection.rows.len(), paths.len());
        assert_eq!(projection.rows[0], "/界/al");
        assert!(projection.rows[1].starts_with("e\u{301}"));
        assert!(projection.rows[2].starts_with('\u{200b}'));
        assert!(projection
            .rows
            .iter()
            .all(|path| Line::from(path.as_str()).width() <= usize::from(width)));
    }
}
