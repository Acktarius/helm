use std::collections::HashMap;
use std::path::Path;

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use helm_api::{
    ApiError, ApiErrorKind, CmdlineDockState, CmdlineInsertSource, CmdlineLineMode,
    CmdlineOutputStream, CmdlineOutputWindow, CmdlineRunId, CmdlineRunState, CmdlineRunSummary,
    CmdlineShellState, CmdlineSubmitOutcome, Command, PaneSide, Query, QueryResult, TabId,
};
use ratatui::{layout::Rect, style::Style, text::Line, widgets::Paragraph, Frame};

use super::{
    api_internal, format_actionable_api_error, is_text_input, pane_snapshot, App, FeedOutcome,
    UiMode,
};
use crate::{presentation, theme::TuiTheme};

#[derive(Default)]
pub(super) struct CommandDock {
    drafts: HashMap<TabId, Draft>,
    target: Option<(PaneSide, TabId)>,
    confirmation: Option<Confirmation>,
    history: Option<History>,
    output: Option<Output>,
}

#[derive(Clone, Default)]
struct Draft {
    text: String,
    caret: usize,
}

impl Draft {
    fn replace(&mut self, text: String) {
        self.caret = text.len();
        self.text = text;
    }

    fn insert(&mut self, text: &str) {
        self.text.insert_str(self.caret, text);
        self.caret += text.len();
    }

    fn edit(&mut self, key: KeyEvent) -> bool {
        let previous = self.text[..self.caret]
            .char_indices()
            .next_back()
            .map_or(0, |(position, _)| position);
        let next = self.caret
            + self.text[self.caret..]
                .chars()
                .next()
                .map_or(0, char::len_utf8);
        match (key.code, key.modifiers) {
            (KeyCode::Left, KeyModifiers::NONE) => self.caret = previous,
            (KeyCode::Right, KeyModifiers::NONE) => self.caret = next,
            (KeyCode::Home, KeyModifiers::NONE) => self.caret = 0,
            (KeyCode::End, KeyModifiers::NONE) => self.caret = self.text.len(),
            (KeyCode::Backspace, KeyModifiers::NONE) if previous < self.caret => {
                self.text.drain(previous..self.caret);
                self.caret = previous;
                return true;
            }
            (KeyCode::Delete, KeyModifiers::NONE) if next > self.caret => {
                self.text.drain(self.caret..next);
                return true;
            }
            (KeyCode::Char(ch), modifiers) if !ch.is_control() && is_text_input(modifiers, ch) => {
                self.text.insert(self.caret, ch);
                self.caret += ch.len_utf8();
                return true;
            }
            _ => {}
        }
        false
    }
}

struct Confirmation {
    interactive: bool,
    folder: String,
    pattern: String,
}

struct History {
    original: Draft,
    lines: Vec<String>,
    index: usize,
}

struct Output {
    run: CmdlineRunId,
    summary: Option<CmdlineRunSummary>,
    window: Option<CmdlineOutputWindow>,
    offset: Option<u64>,
    rows: u32,
    error: Option<String>,
}

impl Output {
    fn new(run: CmdlineRunId) -> Self {
        Self {
            run,
            summary: None,
            window: None,
            offset: None,
            rows: 0,
            error: None,
        }
    }

    fn generation(&self) -> u64 {
        match (&self.summary, &self.window) {
            (Some(summary), Some(window)) => summary.generation.min(window.generation),
            _ => 0,
        }
    }
}

impl App {
    fn dock_query(&self, query: Query) -> Result<QueryResult, ApiError> {
        self.shell
            .with_workspace(|ws, reg, km| helm_core::handle_query(Some(ws), reg, km, query))
    }

    fn dock_state(&self, pane: PaneSide, tab: TabId) -> Result<CmdlineDockState, ApiError> {
        let result = self.dock_query(Query::CmdlineDockState {
            pane,
            line: self
                .command_dock
                .drafts
                .get(&tab)
                .map(|draft| draft.text.clone()),
        })?;
        match result {
            QueryResult::CmdlineDockState(state) if state.tab == tab => Ok(state),
            _ => Err(api_internal("The dock's active tab changed.".into())),
        }
    }

    fn focus_command_dock(&mut self) -> Result<(PaneSide, TabId), ApiError> {
        let snapshot = self.workspace_snapshot()?;
        let side = snapshot.active_side;
        let tab = pane_snapshot(&snapshot, side).active_tab;
        self.dock_state(side, tab)?;
        self.command_dock.drafts.retain(|id, _| {
            snapshot
                .left
                .tabs
                .iter()
                .chain(&snapshot.right.tabs)
                .any(|tab| tab.tab == *id)
        });
        if self.command_dock.target != Some((side, tab)) {
            self.dock_edited();
        }
        self.command_dock.target = Some((side, tab));
        self.mode = UiMode::CommandDock;
        Ok((side, tab))
    }

    pub(super) fn dock_command(&mut self, id: &str) -> Option<FeedOutcome> {
        let insert = match id {
            "cmdline.insert_name" => Some(CmdlineInsertSource::Name),
            "cmdline.insert_path" => Some(CmdlineInsertSource::Path),
            "cmdline.insert_dir" => Some(CmdlineInsertSource::Directory),
            "cmdline.focus"
            | "cmdline.recall_previous"
            | "cmdline.history_open"
            | "cmdline.run"
            | "cmdline.run_in_terminal" => None,
            _ => return None,
        };
        let (pane, tab) = match self.focus_command_dock() {
            Ok(target) => target,
            Err(error) => return Some(self.dock_failed(&error)),
        };
        if let Some(source) = insert {
            match self.dock_query(Query::CmdlineInsertText { pane, source }) {
                Ok(QueryResult::CmdlineInsertText(text)) => {
                    self.command_dock
                        .drafts
                        .entry(tab)
                        .or_default()
                        .insert(&text);
                    self.dock_edited();
                }
                Ok(_) => return Some(FeedOutcome::Ignored),
                Err(error) => return Some(self.dock_failed(&error)),
            }
        }
        match id {
            "cmdline.run" => return Some(self.submit_dock(false)),
            "cmdline.run_in_terminal" => return Some(self.submit_dock(true)),
            "cmdline.recall_previous" | "cmdline.history_open" => {
                if let Err(error) = self.walk_dock_history(pane, tab, true) {
                    return Some(self.dock_failed(&error));
                }
            }
            _ => {}
        }
        Some(self.record_outcome(FeedOutcome::Executed { id: id.into() }))
    }

    fn dock_failed(&mut self, error: &ApiError) -> FeedOutcome {
        self.record_outcome(FeedOutcome::Failed {
            message: format_actionable_api_error(error),
        })
    }

    fn dock_edited(&mut self) {
        self.command_dock.confirmation = None;
        self.command_dock.history = None;
        self.last_error = None;
    }

    fn return_from_command_dock(&mut self) {
        self.command_dock.target = None;
        self.command_dock.output = None;
        self.dock_edited();
        self.mode = UiMode::Normal;
    }

    pub(super) fn handle_dock_key(&mut self, key: KeyEvent) -> FeedOutcome {
        let Some((pane, tab)) = self.command_dock.target else {
            return FeedOutcome::Ignored;
        };
        if key.kind != KeyEventKind::Press {
            return FeedOutcome::Ignored;
        }
        let result = match (key.code, key.modifiers) {
            (KeyCode::Esc, KeyModifiers::NONE) | (KeyCode::Char('o'), KeyModifiers::CONTROL) => {
                self.return_from_command_dock();
                return FeedOutcome::Ignored;
            }
            (KeyCode::Enter, KeyModifiers::NONE) => {
                let interactive = self
                    .command_dock
                    .confirmation
                    .as_ref()
                    .is_some_and(|confirm| confirm.interactive);
                return self.submit_dock(interactive);
            }
            (KeyCode::Enter, KeyModifiers::SHIFT) => return self.submit_dock(true),
            (KeyCode::Up, KeyModifiers::NONE) | (KeyCode::Char('e'), KeyModifiers::CONTROL) => {
                self.walk_dock_history(pane, tab, true)
            }
            (KeyCode::Down, KeyModifiers::NONE) | (KeyCode::Char('x'), KeyModifiers::CONTROL) => {
                self.walk_dock_history(pane, tab, false)
            }
            (KeyCode::Tab, KeyModifiers::NONE) => self.complete_dock(pane, tab),
            (KeyCode::Enter, KeyModifiers::CONTROL) => {
                return self
                    .dock_command("cmdline.insert_name")
                    .unwrap_or(FeedOutcome::Ignored)
            }
            (KeyCode::Enter, modifiers)
                if modifiers == KeyModifiers::CONTROL | KeyModifiers::SHIFT =>
            {
                return self
                    .dock_command("cmdline.insert_path")
                    .unwrap_or(FeedOutcome::Ignored)
            }
            _ => {
                if self.command_dock.drafts.entry(tab).or_default().edit(key) {
                    self.dock_edited();
                }
                Ok(())
            }
        };
        match result {
            Ok(()) => FeedOutcome::Ignored,
            Err(error) => self.dock_failed(&error),
        }
    }

    fn walk_dock_history(
        &mut self,
        pane: PaneSide,
        tab: TabId,
        older: bool,
    ) -> Result<(), ApiError> {
        if self.command_dock.history.is_none() {
            if !older {
                return Ok(());
            }
            let QueryResult::CmdlineHistory(history) = self.dock_query(Query::CmdlineHistory {
                pane,
                prefix: None,
                limit: 50,
            })?
            else {
                return Ok(());
            };
            let draft = self.command_dock.drafts.entry(tab).or_default();
            self.command_dock.history = Some(History {
                original: draft.clone(),
                lines: history
                    .entries
                    .into_iter()
                    .map(|entry| entry.line)
                    .collect(),
                index: 0,
            });
        }
        let Some(history) = self.command_dock.history.as_mut() else {
            return Ok(());
        };
        history.index = if older {
            (history.index + 1).min(history.lines.len())
        } else {
            history.index.saturating_sub(1)
        };
        let draft = self.command_dock.drafts.entry(tab).or_default();
        if history.index == 0 {
            *draft = history.original.clone();
        } else {
            draft.replace(history.lines[history.index - 1].clone());
        }
        self.command_dock.confirmation = None;
        self.last_error = None;
        Ok(())
    }

    fn complete_dock(&mut self, pane: PaneSide, tab: TabId) -> Result<(), ApiError> {
        let Some(draft) = self.command_dock.drafts.get(&tab) else {
            return Ok(());
        };
        let QueryResult::CmdlineCompletion(completion) =
            self.dock_query(Query::CmdlineCompletion {
                pane,
                line: draft.text.clone(),
                caret: draft.caret as u32,
            })?
        else {
            return Ok(());
        };
        if let Some(candidate) = completion.candidates.first() {
            let start = completion.replace_start as usize;
            let end = completion.replace_end as usize;
            let draft = self.command_dock.drafts.entry(tab).or_default();
            if draft.text.get(start..end).is_some() {
                draft.text.replace_range(start..end, &candidate.text);
                draft.caret = start + candidate.text.len();
                self.dock_edited();
            }
        }
        Ok(())
    }

    fn submit_dock(&mut self, interactive: bool) -> FeedOutcome {
        let Some((pane, tab)) = self.command_dock.target else {
            return FeedOutcome::Ignored;
        };
        let state = match self.dock_state(pane, tab) {
            Ok(state) => state,
            Err(error) => return self.dock_failed(&error),
        };
        let line = self
            .command_dock
            .drafts
            .get(&tab)
            .map_or_else(String::new, |d| d.text.clone());
        let confirmed = self
            .command_dock
            .confirmation
            .take()
            .is_some_and(|confirm| {
                confirm.interactive == interactive && confirm.folder == state.folder_display
            });
        let (id, command) = if interactive {
            (
                "cmdline.run_in_terminal",
                Command::CmdlineRunInTerminal {
                    pane,
                    line,
                    confirmed,
                },
            )
        } else {
            (
                "cmdline.run",
                Command::CmdlineSubmit {
                    pane,
                    line,
                    confirmed,
                },
            )
        };
        match self.shell.dispatch_command(command) {
            Ok(Some(QueryResult::CmdlineSubmitted(CmdlineSubmitOutcome::Empty))) => {
                return FeedOutcome::Ignored;
            }
            Ok(Some(QueryResult::CmdlineSubmitted(CmdlineSubmitOutcome::RunStarted { run }))) => {
                self.command_dock.drafts.remove(&tab);
                self.dock_edited();
                self.command_dock.output = Some(Output::new(run));
                self.mode = UiMode::CommandOutput;
                self.refresh_dock_output();
            }
            Ok(Some(QueryResult::CmdlineSubmitted(CmdlineSubmitOutcome::PaletteHandoff {
                query,
            }))) => {
                if let Err(error) = self.open_palette() {
                    return self.dock_failed(&error);
                }
                self.command_dock.drafts.remove(&tab);
                self.dock_edited();
                self.command_dock.target = None;
                return self.refresh_palette_filter(query);
            }
            Ok(Some(QueryResult::CmdlineSubmitted(CmdlineSubmitOutcome::Navigated { .. })))
            | Ok(Some(QueryResult::CmdlineTerminal(
                helm_api::CmdlineTerminalOutcome::CommandPassed,
            ))) => {
                self.command_dock.drafts.remove(&tab);
                self.return_from_command_dock();
                if interactive {
                    let _ = self.dispatch_execute("nav.refresh", serde_json::Value::Null);
                }
            }
            Err(ApiError {
                kind: ApiErrorKind::CmdlineConfirmationRequired { pattern },
                ..
            }) => {
                self.command_dock.confirmation = Some(Confirmation {
                    interactive,
                    folder: state.folder_display,
                    pattern,
                });
                self.last_error = None;
                return FeedOutcome::NeedsConfirmation { id: id.into() };
            }
            Err(error) => return self.dock_failed(&error),
            _ => return FeedOutcome::Ignored,
        }
        self.record_outcome(FeedOutcome::Executed { id: id.into() })
    }

    pub(super) fn dock_output_event(&self, run: CmdlineRunId, generation: u64) -> bool {
        self.command_dock
            .output
            .as_ref()
            .is_some_and(|output| output.run == run && generation > output.generation())
    }

    pub(super) fn refresh_dock_output(&mut self) {
        let Some(output) = self.command_dock.output.as_ref() else {
            return;
        };
        let run = output.run;
        let rows = u32::from(self.palette_size.get().1.saturating_sub(4))
            .min(helm_api::MAX_CMDLINE_OUTPUT_LINES);
        let result = (|| {
            let QueryResult::CmdlineRuns(runs) = self.dock_query(Query::CmdlineRuns)? else {
                return Err(api_internal("Expected Command Dock runs".into()));
            };
            let summary = runs.runs.into_iter().find(|summary| summary.run == run);
            let meta = self.dock_output_window(run, 0, 0)?;
            let tail = meta.first_retained_offset + u64::from(meta.total.saturating_sub(rows));
            let offset = output
                .offset
                .unwrap_or(tail)
                .clamp(meta.first_retained_offset, tail);
            let window = self.dock_output_window(run, offset, rows)?;
            Ok::<_, ApiError>((summary, window))
        })();
        if let Some(output) = &mut self.command_dock.output {
            output.rows = rows;
            match result {
                Ok((summary, window)) => {
                    output.offset = output.offset.map(|_| window.offset);
                    output.summary = summary;
                    output.window = Some(window);
                    output.error = None;
                }
                Err(error) => output.error = Some(format_actionable_api_error(&error)),
            }
        }
    }

    fn dock_output_window(
        &self,
        run: CmdlineRunId,
        offset: u64,
        limit: u32,
    ) -> Result<CmdlineOutputWindow, ApiError> {
        match self.dock_query(Query::CmdlineOutputWindow { run, offset, limit })? {
            QueryResult::CmdlineOutputWindow(window) => Ok(window),
            _ => Err(api_internal("Expected a Command Dock output window".into())),
        }
    }

    pub(super) fn handle_dock_output_key(&mut self, key: KeyEvent) -> FeedOutcome {
        if key.kind != KeyEventKind::Press || !key.modifiers.is_empty() {
            return FeedOutcome::Ignored;
        }
        let Some(output) = &mut self.command_dock.output else {
            return FeedOutcome::Ignored;
        };
        let run = output.run;
        if key.code == KeyCode::Esc {
            self.return_from_command_dock();
            return FeedOutcome::Ignored;
        }
        if key.code == KeyCode::F(8)
            && output
                .summary
                .as_ref()
                .is_some_and(|summary| summary.state == CmdlineRunState::Running)
        {
            match self.shell.dispatch_command(Command::CmdlineStop { run }) {
                Ok(_) => {
                    return FeedOutcome::Executed {
                        id: "cmdline.stop".into(),
                    }
                }
                Err(error) => {
                    if let Some(output) = &mut self.command_dock.output {
                        output.error = Some(format_actionable_api_error(&error));
                    }
                    return self.dock_failed(&error);
                }
            }
        }
        let Some(window) = &output.window else {
            return FeedOutcome::Ignored;
        };
        let offset = window.offset;
        let page = u64::from(output.rows.max(1));
        let next = match key.code {
            KeyCode::Up => Some(offset.saturating_sub(1)),
            KeyCode::Down => Some(offset.saturating_add(1)),
            KeyCode::PageUp => Some(offset.saturating_sub(page)),
            KeyCode::PageDown => Some(offset.saturating_add(page)),
            KeyCode::Home => Some(window.first_retained_offset),
            KeyCode::End => None,
            _ => return FeedOutcome::Ignored,
        };
        let tail =
            window.first_retained_offset + u64::from(window.total.saturating_sub(output.rows));
        output.offset = next.filter(|offset| *offset < tail);
        self.refresh_dock_output();
        FeedOutcome::Ignored
    }

    pub(super) fn dock_footer(&self, theme: &TuiTheme) -> (String, Style) {
        if let Some(error) = &self.last_error {
            return (format!("Error: {error}   Esc  Pane"), theme.failure);
        }
        if self.command_dock.confirmation.is_some() {
            return (
                "Enter  Confirm   Esc  Pane   Runs outside Helm Undo".into(),
                theme.warning,
            );
        }
        (
            "Enter  Run   Esc  Pane   Up/Down  History   Tab  Complete".into(),
            theme.muted,
        )
    }

    pub(super) fn draw_command_dock(
        &self,
        frame: &mut Frame,
        area: Rect,
        theme: &TuiTheme,
        pane: PaneSide,
        tab: TabId,
    ) {
        let focused = self.mode == UiMode::CommandDock;
        let (prompt, chip) = match self.dock_state(pane, tab) {
            Ok(state) => (state.folder_display.clone(), mode_chip(&state)),
            Err(_) => (String::new(), "No folder".to_string()),
        };
        let (chip, chip_style) = if let Some(confirm) = &self.command_dock.confirmation {
            (format!("Confirm {}", confirm.pattern), theme.warning)
        } else {
            (
                chip,
                if focused {
                    theme.active_border
                } else {
                    theme.muted
                },
            )
        };
        let width = usize::from(area.width);
        let chip_width = presentation::width(&chip).min(width / 2);
        let prompt_width = presentation::width(&prompt).min((width - chip_width) / 2);
        let suffix = presentation::pan(
            &prompt,
            presentation::width(&prompt).saturating_sub(prompt_width / 3),
        );
        let prompt = presentation::clip(&prompt, prompt_width, &suffix);
        let editor_x = area.x + prompt_width as u16 + 2;
        let chip_x = area.right().saturating_sub(chip_width as u16);
        let editor_width = chip_x.saturating_sub(editor_x + 1);
        let prompt_style = if focused {
            theme.active_border
        } else {
            theme.muted
        };
        frame.render_widget(
            Paragraph::new(format!("{prompt} >")).style(prompt_style),
            Rect::new(area.x, area.y, (prompt_width + 2).min(width) as u16, 1),
        );
        frame.render_widget(
            Paragraph::new(presentation::escape(&chip)).style(chip_style),
            Rect::new(chip_x, area.y, chip_width as u16, 1),
        );
        if editor_width == 0 {
            return;
        }
        let draft = self.command_dock.drafts.get(&tab);
        let text = draft.map_or("", |draft| draft.text.as_str());
        let caret = draft.map_or(0, |draft| {
            presentation::width(&presentation::escape(&draft.text[..draft.caret]))
        });
        let pan = if focused {
            caret.saturating_sub(usize::from(editor_width) - 1)
        } else {
            0
        };
        frame.render_widget(
            Paragraph::new(presentation::pan(text, pan)).style(theme.primary),
            Rect::new(editor_x, area.y, editor_width, 1),
        );
        if focused {
            frame.set_cursor_position((editor_x + (caret - pan) as u16, area.y));
        }
    }

    pub(super) fn draw_dock_output(&mut self, frame: &mut Frame, area: Rect, theme: &TuiTheme) {
        let rows = u32::from(area.height.saturating_sub(4)).min(helm_api::MAX_CMDLINE_OUTPUT_LINES);
        if self
            .command_dock
            .output
            .as_ref()
            .is_some_and(|output| output.rows != rows)
        {
            self.refresh_dock_output();
        }
        let Some(output) = &self.command_dock.output else {
            return;
        };
        let running = output
            .summary
            .as_ref()
            .is_some_and(|summary| summary.state == CmdlineRunState::Running);
        let header = output.summary.as_ref().map_or_else(
            || "Command Output".to_string(),
            |summary| format!("Command Output  |  {}", run_label(&summary.state)),
        );
        let detail = output
            .summary
            .as_ref()
            .map_or("", |summary| summary.line.as_str());
        let notice = output.error.as_deref().unwrap_or_else(|| {
            if output
                .window
                .as_ref()
                .is_some_and(|window| window.dropped_earlier)
            {
                "Earlier output was discarded"
            } else {
                ""
            }
        });
        let mut lines = vec![
            Line::styled(header, theme.active_border),
            Line::styled(presentation::escape(detail), theme.muted),
            Line::styled(notice, theme.warning),
        ];
        if let Some(window) = &output.window {
            lines.extend(window.lines.iter().map(|line| {
                let style = if line.stream == CmdlineOutputStream::Stderr {
                    theme.failure
                } else {
                    theme.primary
                };
                Line::styled(presentation::escape(&line.text), style)
            }));
        }
        frame.render_widget(
            Paragraph::new(lines),
            Rect::new(area.x, area.y, area.width, area.height.saturating_sub(1)),
        );
        let actions = if running {
            "Esc  Back   Up/Down  Scroll   F8  Stop"
        } else {
            "Esc  Back   Up/Down  Scroll"
        };
        if area.height > 0 {
            frame.render_widget(
                Paragraph::new(actions).style(theme.muted),
                Rect::new(area.x, area.bottom() - 1, area.width, 1),
            );
        }
    }
}

fn mode_chip(state: &CmdlineDockState) -> String {
    match state.mode {
        Some(CmdlineLineMode::Navigate) => "Navigate".into(),
        Some(CmdlineLineMode::Palette) => "Commands".into(),
        _ if !state.is_local => "No shell here".into(),
        _ => match &state.shell {
            CmdlineShellState::Resolved { program, .. } => Path::new(program)
                .file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or(program)
                .to_string(),
            CmdlineShellState::Unavailable { .. } => "Shell unavailable".into(),
        },
    }
}

fn run_label(state: &CmdlineRunState) -> String {
    match state {
        CmdlineRunState::Running => "Running".to_string(),
        CmdlineRunState::Exited { code } => format!("Exited {code}"),
        CmdlineRunState::Stopped => "Stopped".to_string(),
        CmdlineRunState::FailedToStart { error } => format_actionable_api_error(error),
    }
}
