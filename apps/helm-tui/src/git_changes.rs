use crossterm::event::{KeyCode, KeyEvent};
use helm_api::{Command, GitChangesPage, Query, QueryResult};
use ratatui::{
    layout::Rect,
    widgets::{Block, Borders, Paragraph},
    Frame,
};

use super::{format_api_error, handle_query, App, FeedOutcome, TuiTheme};

#[derive(Default)]
pub(super) struct GitView {
    selected: usize,
    error: Option<String>,
}

impl App {
    fn git_settings(&self) -> Option<(bool, bool)> {
        self.shell.with_workspace(|ws, registry, keymap| {
            match handle_query(Some(ws), registry, keymap, Query::GitSettings).ok()? {
                QueryResult::GitSettings { installed, enabled } => Some((installed, enabled)),
                _ => None,
            }
        })
    }

    pub(super) fn installed_git_setting(&self) -> Option<bool> {
        let (installed, enabled) = self.git_settings()?;
        installed.then_some(enabled)
    }

    pub(super) fn toggle_git_setting(&mut self) {
        let Some(enabled) = self.git_setting else {
            return;
        };
        match self.git_command(Command::SetGitEnabled { enabled: !enabled }) {
            Ok(()) => self.git_setting = Some(!enabled),
            Err(error) => {
                if let Some(screen) = self.settings.as_mut() {
                    screen.fail_validation(error);
                }
            }
        }
    }

    pub(super) fn draw_git_setting(&self, frame: &mut Frame, area: Rect, theme: &TuiTheme) {
        if let Some(enabled) = self.git_setting {
            if area.height > 4 && area.width >= 4 {
                let text = if enabled {
                    "Ctrl+G Disable Git · Ctrl+G opens changes in workspace"
                } else {
                    "Ctrl+G Enable Git integration"
                };
                frame.render_widget(
                    Paragraph::new(text).style(theme.surface),
                    Rect::new(
                        area.x.saturating_add(2),
                        area.bottom().saturating_sub(1),
                        area.width.saturating_sub(4),
                        1,
                    ),
                );
            }
        }
    }

    fn git_command(&self, command: Command) -> Result<(), String> {
        self.shell
            .dispatch_command(command)
            .map(|_| ())
            .map_err(|error| format_api_error(&error))
    }

    pub(super) fn open_git_view(&mut self) -> bool {
        if !self.git_settings().is_some_and(|(_, enabled)| enabled) {
            return false;
        }
        match self.git_command(Command::OpenGitChanges {
            pane: self.active_side.get(),
        }) {
            Ok(()) => self.git_view = Some(GitView::default()),
            Err(error) => self.last_error = Some(error),
        }
        true
    }

    fn git_page(&self, offset: usize, limit: usize) -> GitChangesPage {
        self.shell.with_workspace(|ws, registry, keymap| {
            match handle_query(
                Some(ws),
                registry,
                keymap,
                Query::GitChanges { offset, limit },
            ) {
                Ok(QueryResult::GitChanges(page)) => page,
                Ok(_) => GitChangesPage::Unavailable("Missing Git changes response".into()),
                Err(error) => GitChangesPage::Unavailable(format_api_error(&error)),
            }
        })
    }

    pub(super) fn handle_git_key(&mut self, event: KeyEvent) -> FeedOutcome {
        let Some(mut view) = self.git_view.take() else {
            return FeedOutcome::Ignored;
        };
        if event.code == KeyCode::Esc {
            return FeedOutcome::Ignored;
        }
        view.error = None;
        if event.code == KeyCode::Char('r') {
            match self.git_command(Command::RefreshGitChanges) {
                Ok(()) => {}
                Err(error) => view.error = Some(error),
            }
        } else if let GitChangesPage::Ready {
            generation, total, ..
        } = self.git_page(0, 0)
        {
            let page_size = self.git_page_size();
            match event.code {
                KeyCode::Up => view.selected = view.selected.saturating_sub(1),
                KeyCode::Down if view.selected + 1 < total => view.selected += 1,
                KeyCode::PageUp => view.selected = view.selected.saturating_sub(page_size),
                KeyCode::PageDown => {
                    view.selected = (view.selected + page_size).min(total.saturating_sub(1))
                }
                KeyCode::Enter if total > 0 => {
                    match self.git_command(Command::JumpGitChange {
                        generation,
                        index: view.selected,
                    }) {
                        Ok(()) => return FeedOutcome::Ignored,
                        Err(error) => view.error = Some(error),
                    }
                }
                _ => {}
            }
        }
        self.git_view = Some(view);
        FeedOutcome::Ignored
    }

    fn git_page_size(&self) -> usize {
        usize::from(self.palette_size.get().1.saturating_sub(7)).clamp(1, 250)
    }

    pub(super) fn draw_git_view(&mut self, frame: &mut Frame, area: Rect, theme: &TuiTheme) {
        let page_size = self.git_page_size();
        let Some(view) = self.git_view.as_ref() else {
            return;
        };
        let mut selected = view.selected;
        let error_message = view.error.clone();
        let mut offset = selected / page_size * page_size;
        let mut page = self.git_page(offset, page_size);
        if let GitChangesPage::Ready {
            total,
            refreshing: false,
            ..
        } = &page
        {
            let last = total.saturating_sub(1);
            if selected > last {
                selected = last;
                let last_offset = selected / page_size * page_size;
                if last_offset != offset {
                    offset = last_offset;
                    page = self.git_page(offset, page_size);
                }
                if let Some(view) = &mut self.git_view {
                    view.selected = selected;
                }
            }
        }
        let mut lines = match page {
            GitChangesPage::Pending => vec!["Scanning worktree...".into()],
            GitChangesPage::Disabled => vec!["Git integration is disabled.".into()],
            GitChangesPage::Closed => vec!["No worktree selected.".into()],
            GitChangesPage::Unavailable(error) => vec![format!("Git status unavailable: {error}")],
            GitChangesPage::Ready {
                branch,
                total,
                rows,
                refreshing,
                error,
                ..
            } => {
                let mut lines = vec![format!(
                    "{} · {total} changes",
                    branch.as_deref().unwrap_or("Unknown branch")
                )];
                if refreshing {
                    lines.push("Refreshing. Showing the previous scan.".into());
                }
                if let Some(error) = &error {
                    lines.push(format!(
                        "Refresh failed. Showing the previous scan. {error}"
                    ));
                }
                if total == 0 {
                    let clean = if refreshing || error.is_some() {
                        "The previous scan found no changes."
                    } else {
                        "Worktree is clean."
                    };
                    lines.push(clean.into());
                }
                for (index, row) in rows.iter().enumerate() {
                    let cursor = if offset + index == selected { ">" } else { " " };
                    let original = row
                        .original
                        .as_ref()
                        .map(|name| format!("{} -> ", name.escape_debug()))
                        .unwrap_or_default();
                    let conflict = if row.conflict { " (conflict)" } else { "" };
                    lines.push(format!(
                        "{cursor} {} {} {original}{}{conflict}",
                        row.staged,
                        row.unstaged,
                        row.path.escape_debug()
                    ));
                }
                lines
            }
        };
        lines.push(error_message.unwrap_or_else(|| {
            "Staged / unstaged · PgUp/PgDn Page · Enter Jump · R Refresh · Esc Close".into()
        }));
        frame.render_widget(
            Paragraph::new(lines.join("\n"))
                .style(theme.surface)
                .block(Block::default().borders(Borders::ALL).title("Git Changes")),
            area,
        );
    }
}
