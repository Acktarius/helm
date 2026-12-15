//! File history and on-demand blame of the cursor file (`git-quick-view-diff`).
//! Core owns the history pages and the blame request; this screen pages them.

use crossterm::event::{KeyCode, KeyEvent};
use helm_api::{
    Command, GitBlameAnswer, GitFileHistoryPage, Query, QueryResult, MAX_GIT_HISTORY_ROWS,
};
use ratatui::{
    layout::Rect,
    widgets::{Block, Borders, Paragraph},
    Frame,
};
use serde_json::Value;

use super::{format_api_error, handle_query, App, FeedOutcome, TuiTheme};

/// Lines one blame request covers.
const BLAME_WINDOW: u32 = 40;

#[derive(Default)]
pub(super) struct GitHistoryView {
    selected: usize,
    blame_start: u32,
    error: Option<String>,
}

fn short(oid: &str) -> &str {
    &oid[..oid.len().min(8)]
}

impl App {
    /// After `git.file_history` ran: show the history screen.
    pub(super) fn open_git_history_view(&mut self) {
        self.git_history = Some(GitHistoryView {
            blame_start: 1,
            ..GitHistoryView::default()
        });
    }

    fn git_history_page(&self, offset: usize, limit: usize) -> GitFileHistoryPage {
        self.shell.with_workspace(|ws, registry, keymap| {
            match handle_query(
                Some(ws),
                registry,
                keymap,
                Query::GitFileHistory { offset, limit },
            ) {
                Ok(QueryResult::GitFileHistory(page)) => page,
                Ok(_) => GitFileHistoryPage::Unavailable("Missing history response".into()),
                Err(error) => GitFileHistoryPage::Unavailable(format_api_error(&error)),
            }
        })
    }

    fn git_blame(&self) -> GitBlameAnswer {
        self.shell.with_workspace(|ws, registry, keymap| {
            match handle_query(Some(ws), registry, keymap, Query::GitBlame) {
                Ok(QueryResult::GitBlame(answer)) => answer,
                Ok(_) => GitBlameAnswer::Unavailable("Missing blame response".into()),
                Err(error) => GitBlameAnswer::Unavailable(format_api_error(&error)),
            }
        })
    }

    fn history_command(&self, command: Command) -> Result<(), String> {
        self.shell
            .dispatch_command(command)
            .map(|_| ())
            .map_err(|error| format_api_error(&error))
    }

    fn history_page_size(&self) -> usize {
        usize::from(self.palette_size.get().1.saturating_sub(5)).clamp(1, MAX_GIT_HISTORY_ROWS)
    }

    pub(super) fn handle_git_history_key(&mut self, event: KeyEvent) -> FeedOutcome {
        let Some(mut view) = self.git_history.take() else {
            return FeedOutcome::Ignored;
        };
        if event.code == KeyCode::Esc {
            // Blame runs only while someone looks at it.
            let _ = self.history_command(Command::CancelGitBlame);
            return FeedOutcome::Ignored;
        }
        view.error = None;
        let (generation, total, has_more, loading) = match self.git_history_page(0, 0) {
            GitFileHistoryPage::Ready {
                generation,
                total,
                has_more,
                loading,
                ..
            } => (generation, total, has_more, loading),
            _ => (0, 0, false, false),
        };
        let page = self.history_page_size();
        let at = view.selected;
        let result = match event.code {
            KeyCode::Up => {
                view.selected = at.saturating_sub(1);
                Ok(())
            }
            KeyCode::Down if at + 1 < total => {
                view.selected += 1;
                Ok(())
            }
            // At the last loaded commit, Down asks for the next page.
            KeyCode::Down if has_more && !loading => {
                self.history_command(Command::LoadMoreGitFileHistory)
            }
            KeyCode::PageUp => {
                view.selected = at.saturating_sub(page);
                Ok(())
            }
            KeyCode::PageDown => {
                view.selected = (at + page).min(total.saturating_sub(1));
                Ok(())
            }
            KeyCode::Enter if at < total => {
                match self.history_command(Command::ViewGitHistoryCommit {
                    generation,
                    index: at,
                }) {
                    Ok(()) => {
                        self.enter_full_view();
                        return FeedOutcome::Ignored;
                    }
                    Err(error) => Err(error),
                }
            }
            KeyCode::F(3) if at < total => {
                let opened = self
                    .history_command(Command::DiffGitHistoryCommit {
                        generation,
                        index: at,
                    })
                    .and_then(|()| {
                        self.open_comparison("compare.files", Value::Null)
                            .map_err(|error| format_api_error(&error))
                    });
                match opened {
                    // The comparison screen replaces this one.
                    Ok(()) => return FeedOutcome::Ignored,
                    Err(error) => Err(error),
                }
            }
            KeyCode::Char('b') => {
                let start = view.blame_start;
                self.blame_from(&mut view, start)
            }
            KeyCode::Char('n') => {
                let start = view.blame_start + BLAME_WINDOW;
                self.blame_from(&mut view, start)
            }
            KeyCode::Char('c') => self.history_command(Command::CancelGitBlame),
            _ => Ok(()),
        };
        view.error = result.err();
        self.git_history = Some(view);
        FeedOutcome::Ignored
    }

    fn blame_from(&self, view: &mut GitHistoryView, start: u32) -> Result<(), String> {
        view.blame_start = start.max(1);
        self.history_command(Command::BlameGitFile {
            path: None,
            start: view.blame_start,
            end: view.blame_start + BLAME_WINDOW - 1,
        })
    }

    pub(super) fn draw_git_history(&mut self, frame: &mut Frame, area: Rect, theme: &TuiTheme) {
        let Some(view) = self.git_history.as_ref() else {
            return;
        };
        let selected = view.selected;
        let error_message = view.error.clone();
        let page = usize::from(area.height.saturating_sub(5)).clamp(1, MAX_GIT_HISTORY_ROWS);
        let offset = selected / page * page;
        let mut lines: Vec<String> = match self.git_blame() {
            // Blame replaces the commit list until it is stopped with C.
            GitBlameAnswer::Pending => vec!["Blame running... (C to stop)".into()],
            GitBlameAnswer::Unavailable(error) => vec![format!("Blame unavailable: {error}")],
            GitBlameAnswer::Ready {
                file,
                start,
                end,
                lines: blamed,
            } => {
                let mut lines = vec![format!(
                    "Blame of {}, lines {start}-{end} (C to close)",
                    file.escape_debug()
                )];
                for line in blamed {
                    let oid = if line.oid.bytes().all(|byte| byte == b'0') {
                        "uncommitted"
                    } else {
                        short(&line.oid)
                    };
                    lines.push(format!(
                        "{:>5} {oid} {} · {}",
                        line.line,
                        line.author.escape_debug(),
                        line.summary.escape_debug()
                    ));
                }
                lines
            }
            GitBlameAnswer::Idle | GitBlameAnswer::Disabled => {
                self.history_lines(offset, page, selected)
            }
        };
        lines.push(error_message.unwrap_or_else(|| {
            "Enter View at commit · F3 Compare with parent · B Blame 40 lines · N Next lines · Esc Close".into()
        }));
        frame.render_widget(
            Paragraph::new(lines.join("\n"))
                .style(theme.surface)
                .block(Block::default().borders(Borders::ALL).title("File History")),
            area,
        );
    }

    fn history_lines(&self, offset: usize, page: usize, selected: usize) -> Vec<String> {
        match self.git_history_page(offset, page) {
            GitFileHistoryPage::Pending => vec!["Reading the history...".into()],
            GitFileHistoryPage::Disabled => vec!["Git integration is disabled.".into()],
            GitFileHistoryPage::Closed => vec!["No file history is open.".into()],
            GitFileHistoryPage::Unavailable(error) => {
                vec![format!("History unavailable: {error}")]
            }
            GitFileHistoryPage::Ready {
                file,
                total,
                commits,
                has_more,
                loading,
                error,
                ..
            } => {
                let more = if loading {
                    " · loading more"
                } else if has_more {
                    " · more below"
                } else {
                    ""
                };
                let noun = if total == 1 { "commit" } else { "commits" };
                let mut lines = vec![format!("{} · {total} {noun}{more}", file.escape_debug())];
                if let Some(error) = error {
                    lines.push(format!("Loading more failed: {error}"));
                }
                if total == 0 {
                    lines.push("No commits changed this file.".into());
                }
                for (index, commit) in commits.iter().enumerate() {
                    let cursor = if offset + index == selected { ">" } else { " " };
                    let renamed = if commit.parent_path == commit.path {
                        String::new()
                    } else {
                        format!(
                            " ({} -> {})",
                            commit.parent_path.escape_debug(),
                            commit.path.escape_debug()
                        )
                    };
                    lines.push(format!(
                        "{cursor} {} {} · {}{renamed}",
                        short(&commit.oid),
                        commit.summary.escape_debug(),
                        commit.author.escape_debug(),
                    ));
                }
                lines
            }
        }
    }
}
