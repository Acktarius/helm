use crossterm::event::{KeyCode, KeyEvent};
use helm_api::{Command, GitChangesPage, GitMarker, GitScanState, GitWindow, Query, QueryResult};
use ratatui::{
    layout::Rect,
    widgets::{Block, Borders, Paragraph},
    Frame,
};

use super::{format_api_error, handle_query, App, FeedOutcome, TuiTheme};

#[derive(Default)]
pub(super) struct GitView {
    selected: usize,
    painted_jump: Option<(u64, usize)>,
    error: Option<String>,
}

impl App {
    fn git_settings(&self) -> Option<(bool, bool, bool, helm_api::VcsBadgePosition)> {
        self.shell.with_workspace(|ws, registry, keymap| {
            match handle_query(Some(ws), registry, keymap, Query::GitSettings).ok()? {
                QueryResult::GitSettings {
                    installed,
                    enabled,
                    dim_ignored,
                    badge_position,
                } => Some((installed, enabled, dim_ignored, badge_position)),
                _ => None,
            }
        })
    }

    pub(super) fn installed_git_setting(&self) -> Option<bool> {
        let (installed, enabled, _, _) = self.git_settings()?;
        installed.then_some(enabled)
    }

    pub(super) fn dim_git_ignored(&self) -> bool {
        self.git_settings()
            .is_some_and(|(_, enabled, dim, _)| enabled && dim)
    }

    pub(super) fn vcs_badge_position(&self) -> helm_api::VcsBadgePosition {
        self.git_settings()
            .map_or(helm_api::VcsBadgePosition::Right, |(_, _, _, pos)| pos)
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

    pub(super) fn git_setting_shortcut(&self) -> Option<&'static str> {
        self.git_setting.map(|enabled| {
            if enabled {
                "Ctrl+G Disable Git · Ctrl+G opens changes in workspace"
            } else {
                "Ctrl+G Enable Git integration"
            }
        })
    }

    fn git_command(&self, command: Command) -> Result<(), String> {
        self.shell
            .dispatch_command(command)
            .map(|_| ())
            .map_err(|error| format_api_error(&error))
    }

    pub(super) fn open_git_view(&mut self) -> bool {
        if !self
            .git_settings()
            .is_some_and(|(_, enabled, _, _)| enabled)
        {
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
            view.painted_jump = None;
            if let Err(error) = self.git_command(Command::RefreshGitChanges) {
                view.error = Some(error);
            }
        } else if event.code == KeyCode::Enter {
            if let Some((generation, index)) = view.painted_jump.take() {
                match self.git_command(Command::JumpGitChange { generation, index }) {
                    Ok(()) => return FeedOutcome::Ignored,
                    Err(error) => view.error = Some(error),
                }
            }
        } else if let GitChangesPage::Ready { total, .. } = self.git_page(0, 0) {
            let previous = view.selected;
            let page_size = self.git_page_size();
            match event.code {
                KeyCode::Up => view.selected = view.selected.saturating_sub(1),
                KeyCode::Down if view.selected + 1 < total => view.selected += 1,
                KeyCode::PageUp => view.selected = view.selected.saturating_sub(page_size),
                KeyCode::PageDown => {
                    view.selected = (view.selected + page_size).min(total.saturating_sub(1))
                }
                _ => {}
            }
            if previous != view.selected {
                view.painted_jump = None;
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
        if let Some(view) = self.git_view.as_mut() {
            view.painted_jump = match &page {
                GitChangesPage::Ready {
                    generation,
                    rows,
                    refreshing: false,
                    error: None,
                    ..
                } if *generation != 0 && area.width > 2 => {
                    let row = selected - offset;
                    (row < usize::from(area.height.saturating_sub(3))
                        && rows.get(row).is_some_and(|row| row.can_jump))
                    .then_some((*generation, selected))
                }
                _ => None,
            };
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

pub(super) fn pane_git_summary(git: &GitWindow) -> String {
    let mut parts = vec![match git.state {
        GitScanState::Pending => "Git pending".into(),
        GitScanState::Current => "Git current".into(),
        GitScanState::Refreshing => "Git refreshing".into(),
        GitScanState::Stale => "Git stale".into(),
        GitScanState::Unavailable => match &git.reason {
            Some(reason) => format!("Git unavailable ({reason})"),
            None => "Git unavailable".into(),
        },
    }];
    if let Some(branch) = &git.branch {
        parts.push(branch.clone());
    } else if let Some(commit) = &git.detached_commit {
        let short: String = commit.chars().take(7).collect();
        parts.push(format!("detached {short}"));
    }
    if let Some(divergence) = git.ahead_behind {
        parts.push(format!(
            "ahead {} behind {}",
            divergence.ahead, divergence.behind
        ));
    }
    if git.state == GitScanState::Stale {
        parts.push("markers may be out of date".into());
    }
    parts.join(" · ")
}

pub(super) fn pane_svn_summary(svn: &helm_api::SvnWindow) -> String {
    let mut parts = vec![match svn.state {
        GitScanState::Pending => "SVN pending".into(),
        GitScanState::Current => "SVN current".into(),
        GitScanState::Refreshing => "SVN refreshing".into(),
        GitScanState::Stale => "SVN stale".into(),
        GitScanState::Unavailable => match &svn.reason {
            Some(reason) => format!("SVN unavailable ({reason})"),
            None => "SVN unavailable".into(),
        },
    }];
    if let Some(branch) = &svn.branch {
        parts.push(branch.clone());
    }
    if let Some(revision) = svn.revision {
        parts.push(format!("r{revision}"));
    }
    if svn.state == GitScanState::Stale {
        parts.push("markers may be out of date".into());
    }
    parts.join(" · ")
}

pub(super) fn pane_git_marker(marker: GitMarker) -> String {
    match marker {
        GitMarker::Change {
            index,
            worktree,
            conflicted,
        } => {
            let letter = |value| if value == '.' { ' ' } else { value };
            if conflicted {
                return "!".into();
            }
            if [index, worktree] == ['?', '?'] {
                return "N".into();
            }
            format!("{}{}", letter(index), letter(worktree))
        }
        GitMarker::Folder {
            changed_descendants,
        } => format!("+{changed_descendants}"),
        GitMarker::Ignored => "I".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{backend::TestBackend, Terminal};
    use std::{
        fs, process,
        time::{Duration, Instant},
    };

    #[test]
    fn git_enter_uses_the_painted_revision_even_if_a_new_scan_has_finished() {
        let disk = tempfile::tempdir().unwrap();
        fs::create_dir(disk.path().join("old")).unwrap();
        fs::create_dir(disk.path().join("new")).unwrap();
        let mut git = process::Command::new("git");
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("GIT_") {
                git.env_remove(name);
            }
        }
        let init = git
            .current_dir(disk.path())
            .args(["init", "--template="])
            .output()
            .unwrap();
        assert!(init.status.success());
        fs::write(disk.path().join("old/first"), "old").unwrap();
        let mut app = crate::test_support::open_isolated_app_with_settings(
            disk.path(),
            "version = 1\n[vcs]\ngit = true\n",
        );
        assert!(app.open_git_view());
        let wait_for = |app: &App, path: &str| {
            let deadline = Instant::now() + Duration::from_secs(10);
            loop {
                if let GitChangesPage::Ready {
                    refreshing: false,
                    rows,
                    ..
                } = app.git_page(0, 1)
                {
                    if rows.first().is_some_and(|row| row.path == path) {
                        return;
                    }
                }
                assert!(Instant::now() < deadline, "Git never produced {path}");
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        wait_for(&app, "old/first");
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal
            .draw(|frame| {
                app.draw_git_view(
                    frame,
                    frame.area(),
                    &TuiTheme::from_choice(super::super::ThemeChoice::System),
                )
            })
            .unwrap();

        app.handle_git_key(KeyCode::Char('r').into());
        app.handle_git_key(KeyCode::Enter.into());
        assert!(app
            .git_view
            .as_ref()
            .is_some_and(|view| view.error.is_none()));

        wait_for(&app, "old/first");
        terminal
            .draw(|frame| {
                app.draw_git_view(
                    frame,
                    frame.area(),
                    &TuiTheme::from_choice(super::super::ThemeChoice::System),
                )
            })
            .unwrap();
        fs::remove_file(disk.path().join("old/first")).unwrap();
        fs::write(disk.path().join("new/second"), "new").unwrap();
        app.git_command(Command::RefreshGitChanges).unwrap();
        wait_for(&app, "new/second");
        let before = app.workspace_snapshot().unwrap();
        app.handle_git_key(KeyCode::Enter.into());
        assert!(app.git_view.is_some());
        assert_eq!(app.workspace_snapshot().unwrap().left, before.left);
        terminal
            .draw(|frame| {
                app.draw_git_view(
                    frame,
                    frame.area(),
                    &TuiTheme::from_choice(super::super::ThemeChoice::System),
                )
            })
            .unwrap();
        app.handle_git_key(KeyCode::Enter.into());
        assert!(app.git_view.is_none());
        assert_ne!(app.workspace_snapshot().unwrap().left, before.left);
    }
}
