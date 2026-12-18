//! Per-tab presentation: Details/Thumbnails view mode, column set, and the
//! grid width that `Up`/`Down` step by in Thumbnails mode. Cursor and
//! selection stay the same `EntryId` contract in both modes; only the step
//! size changes.

use helm_api::{ColumnSetId, PaneSide, PaneViewMode};

use crate::error::Result;

use super::tab::Tab;
use super::Workspace;

/// Grid widths outside this range are clamped.
const MAX_GRID_COLUMNS: u32 = 64;

impl Tab {
    /// Details or Thumbnails. Find results and Trash always show Details:
    /// their rows are not one directory the thumbnail reader can resolve.
    pub fn view_mode(&self) -> PaneViewMode {
        if self.can_show_thumbnails() {
            self.view.mode
        } else {
            PaneViewMode::Details
        }
    }

    /// Only a plain directory listing has one folder to read thumbnails
    /// from; Trash, find results, catalogues and unavailable routes do not.
    pub(super) fn can_show_thumbnails(&self) -> bool {
        self.file().is_ok_and(|file| file.find_view().is_none())
    }

    /// Tiles per grid row last reported by the frontend.
    pub fn grid_columns(&self) -> u32 {
        self.view.grid_columns
    }
}

impl Workspace {
    /// Apply the `[ui]` enrichment settings, and tell frontends to re-query
    /// every open tab whose decorations they change: Thumbnails tabs for a
    /// new size, tabs without their own column set for a new default.
    pub(super) fn configure_enrichment(&mut self, ui: &crate::settings::UiSettings) {
        let size_changed = self.enrichment.thumbnail_size != ui.thumbnail_size;
        let default_changed = self.enrichment.default_column_set != ui.default_column_set;
        self.enrichment.configure(ui);
        if !size_changed && !default_changed {
            return;
        }
        let affected: Vec<_> = [&self.left, &self.right]
            .into_iter()
            .flat_map(|column| column.tabs())
            .filter(|tab| {
                (size_changed && tab.view_mode() == PaneViewMode::Thumbnails)
                    || (default_changed && tab.view.column_set.is_none())
            })
            .map(Tab::id)
            .collect();
        for tab in affected {
            self.enrichment.notify(tab);
        }
    }

    /// The column set a tab shows: its own choice, else `ui.default_column_set`.
    pub(crate) fn tab_column_set(&self, tab: &Tab) -> ColumnSetId {
        tab.view
            .column_set
            .unwrap_or(self.enrichment.default_column_set)
    }

    /// `Query::Thumbnail`: a cached PNG by key, `None` once evicted.
    pub fn thumbnail(&self, key: &str) -> Option<Box<helm_api::ThumbnailImage>> {
        self.enrichment.thumbnail(key)
    }

    /// `view.thumbnails_toggle`: flip the active tab between Details and
    /// Thumbnails. Cursor and selection are untouched.
    pub fn toggle_thumbnails(&mut self) -> Result<()> {
        // A no-op where the grid cannot show, so no hidden mode waits to
        // appear when the tab later becomes a plain listing again.
        if !self.active_tab().can_show_thumbnails() {
            return Ok(());
        }
        let view = &mut self.active_tab_mut().view;
        view.mode = match view.mode {
            PaneViewMode::Details => PaneViewMode::Thumbnails,
            PaneViewMode::Thumbnails => PaneViewMode::Details,
        };
        self.enrichment.notify(self.active_tab().id());
        Ok(())
    }

    /// `view.column_set`: choose the active tab's column set.
    pub fn set_column_set(&mut self, set: ColumnSetId) -> Result<()> {
        self.active_tab_mut().view.column_set = Some(set);
        self.enrichment.notify(self.active_tab().id());
        Ok(())
    }

    /// `view.column_set` without an argument: Default → Media → Permissions
    /// → Git → Default.
    pub fn cycle_column_set(&mut self) -> Result<()> {
        let next = match self.tab_column_set(self.active_tab()) {
            ColumnSetId::Default => ColumnSetId::Media,
            ColumnSetId::Media => ColumnSetId::Permissions,
            ColumnSetId::Permissions => ColumnSetId::Git,
            ColumnSetId::Git => ColumnSetId::Default,
        };
        self.set_column_set(next)
    }

    /// `view.grid_columns`: the frontend reports how many tiles fit in one
    /// grid row. Clamped to `1..=64`.
    pub fn set_grid_columns(&mut self, columns: u32, pane: Option<PaneSide>) -> Result<()> {
        let tab = match pane {
            Some(side) => self.column_mut(side).active_mut(),
            None => self.active_tab_mut(),
        };
        tab.view.grid_columns = columns.clamp(1, MAX_GRID_COLUMNS);
        Ok(())
    }

    /// How far `Up`/`Down` move: one row in Details, one grid row in Thumbnails.
    pub(super) fn vertical_step(&self) -> i64 {
        let tab = self.active_tab();
        match tab.view_mode() {
            PaneViewMode::Details => 1,
            PaneViewMode::Thumbnails => i64::from(tab.view.grid_columns),
        }
    }

    fn in_grid(&self) -> bool {
        self.active_tab().view_mode() == PaneViewMode::Thumbnails
    }

    /// `cursor.left`: previous tile in Thumbnails mode; nothing in Details.
    pub fn cursor_left(&mut self) -> Result<()> {
        if self.in_grid() {
            self.move_cursor_relative(-1)?;
        }
        Ok(())
    }

    /// `cursor.right`: next tile in Thumbnails mode; nothing in Details.
    pub fn cursor_right(&mut self) -> Result<()> {
        if self.in_grid() {
            self.move_cursor_relative(1)?;
        }
        Ok(())
    }

    /// `select.range_left`: extend the keyboard range one tile back in
    /// Thumbnails mode; nothing in Details.
    pub fn select_range_left(&mut self, additive: bool) -> Result<()> {
        if self.in_grid() {
            self.select_range_by(-1, additive)?;
        }
        Ok(())
    }

    /// `select.range_right`: extend the keyboard range one tile on.
    pub fn select_range_right(&mut self, additive: bool) -> Result<()> {
        if self.in_grid() {
            self.select_range_by(1, additive)?;
        }
        Ok(())
    }
}
