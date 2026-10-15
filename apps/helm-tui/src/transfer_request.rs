//! The editable transfer owns input; the prepared provider probe owns no UI lock.
use super::*;
use helm_api::{
    TransferDraft, TransferInterpretation, TransferOperation, TransferRefusal, TransferValidation,
};
use std::sync::mpsc::{self, Receiver, TryRecvError};

pub(super) struct TransferDialog {
    owner: u64,
    pub(super) draft: TransferDraft,
    destination: String,
    revision: u64,
    validation: Option<TransferValidation>,
    error: Option<String>,
    dirty: bool,
    confirming: bool,
    cursor: usize,
}

pub(super) struct TransferWorker {
    owner: u64,
    revision: u64,
    interpretation: Option<TransferInterpretation>,
    receiver: Receiver<helm_core::TransferValidationOutcome>,
}

impl App {
    pub(super) fn open_transfer(&mut self, operation: TransferOperation) -> FeedOutcome {
        self.dismiss_transfer();
        match self
            .shell
            .with_workspace_mut(|ws, _| ws.prepare_transfer(operation))
        {
            Ok(draft) => {
                self.transfer_owner = self.transfer_owner.wrapping_add(1);
                self.transfer_dialog = Some(TransferDialog {
                    owner: self.transfer_owner,
                    destination: draft.destination.clone(),
                    cursor: draft.destination.len(),
                    draft,
                    revision: 0,
                    validation: None,
                    error: None,
                    dirty: true,
                    confirming: false,
                });
                self.mode = UiMode::TransferRequest;
                self.start_transfer_probe(None);
                self.record_outcome(FeedOutcome::NeedsConfirmation {
                    id: if operation == TransferOperation::Copy {
                        "file.copy"
                    } else {
                        "file.move"
                    }
                    .into(),
                })
            }
            Err(error) => self.record_outcome(FeedOutcome::Failed {
                message: error.to_string(),
            }),
        }
    }

    fn dismiss_transfer(&mut self) {
        if let Some(dialog) = self.transfer_dialog.take() {
            self.shell
                .with_workspace_mut(|ws, _| ws.release_transfer(dialog.draft.capture));
            self.mode = UiMode::Normal;
        }
        // Retain the one worker slot until its actual provider call has returned.
    }

    fn start_transfer_probe(&mut self, interpretation: Option<TransferInterpretation>) {
        if self.transfer_worker.is_some() {
            return;
        }
        let Some(dialog) = self.transfer_dialog.as_mut() else {
            return;
        };
        if interpretation.is_none() && !dialog.dirty {
            return;
        }
        dialog.dirty = false;
        dialog.confirming = interpretation.is_some();
        let prepared = self.shell.with_workspace_mut(|ws, _| {
            ws.prepare_transfer_validation(dialog.draft.capture, dialog.destination.clone())
        });
        let (sender, receiver) = mpsc::sync_channel(1);
        self.transfer_worker = Some(TransferWorker {
            owner: dialog.owner,
            revision: dialog.revision,
            interpretation,
            receiver,
        });
        if prepared.requires_provider_work() {
            std::thread::spawn(move || {
                let _ = sender.send(prepared.perform());
            });
        } else {
            let _ = sender.send(prepared.perform());
        }
    }

    pub(super) fn poll_transfer(&mut self) {
        let result = self
            .transfer_worker
            .as_ref()
            .map(|worker| worker.receiver.try_recv());
        match result {
            Some(Ok(outcome)) => {
                let Some(worker) = self.transfer_worker.take() else {
                    return;
                };
                let current = self
                    .transfer_dialog
                    .as_ref()
                    .is_some_and(|d| d.owner == worker.owner && d.revision == worker.revision);
                if current {
                    if let Some(interpretation) = worker.interpretation {
                        match self.shell.with_workspace_mut(|ws, _| {
                            ws.finish_transfer_confirmation(outcome, interpretation)
                        }) {
                            Ok(confirmation) if confirmation.job.is_some() => {
                                self.dismiss_transfer()
                            }
                            Ok(confirmation) => {
                                if let Some(dialog) = &mut self.transfer_dialog {
                                    dialog.dirty = confirmation.validation.refusal
                                        == Some(TransferRefusal::Busy);
                                    dialog.validation = Some(confirmation.validation);
                                    dialog.confirming = false;
                                }
                            }
                            Err(error) => {
                                if let Some(dialog) = &mut self.transfer_dialog {
                                    dialog.error = Some(error.to_string());
                                    dialog.confirming = false;
                                }
                            }
                        }
                    } else {
                        let validation = self
                            .shell
                            .with_workspace_mut(|ws, _| ws.finish_transfer_validation(outcome));
                        if let Some(dialog) = &mut self.transfer_dialog {
                            dialog.dirty = validation.refusal == Some(TransferRefusal::Busy);
                            dialog.validation = Some(validation);
                        }
                    }
                }
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.transfer_worker = None;
                if let Some(dialog) = &mut self.transfer_dialog {
                    dialog.error = Some(
                        "Destination check worker stopped. Edit the destination to retry.".into(),
                    );
                    dialog.confirming = false;
                }
            }
            _ => {}
        }
        self.start_transfer_probe(None);
    }

    pub(super) fn handle_transfer_key(&mut self, event: crossterm::event::KeyEvent) -> FeedOutcome {
        use crossterm::event::{KeyCode, KeyModifiers};
        if event.kind != crossterm::event::KeyEventKind::Press {
            return FeedOutcome::Ignored;
        }
        match event.code {
            KeyCode::Esc => self.dismiss_transfer(),
            KeyCode::Enter => {
                let interpretation = self
                    .transfer_dialog
                    .as_ref()
                    .filter(|d| !d.confirming)
                    .and_then(|d| d.validation.as_ref())
                    // Enter acknowledges the new displayed meaning; core still checks it fresh.
                    .filter(|v| {
                        v.refusal.is_none()
                            || v.refusal == Some(TransferRefusal::InterpretationChanged)
                    })
                    .and_then(|v| v.interpretation);
                if interpretation.is_some() {
                    self.start_transfer_probe(interpretation);
                }
            }
            KeyCode::Left | KeyCode::Right | KeyCode::Home | KeyCode::End => {
                if let Some(dialog) = &mut self.transfer_dialog {
                    dialog.cursor = match event.code {
                        KeyCode::Left => previous_boundary(&dialog.destination, dialog.cursor),
                        KeyCode::Right => next_boundary(&dialog.destination, dialog.cursor),
                        KeyCode::Home => 0,
                        _ => dialog.destination.len(),
                    };
                }
            }
            KeyCode::Backspace | KeyCode::Delete | KeyCode::Char(_) => {
                if let Some(dialog) = &mut self.transfer_dialog {
                    if !dialog.confirming {
                        match event.code {
                            KeyCode::Char('u') if event.modifiers == KeyModifiers::CONTROL => {
                                dialog.destination.clear();
                                dialog.cursor = 0;
                            }
                            KeyCode::Backspace => {
                                let before = previous_boundary(&dialog.destination, dialog.cursor);
                                dialog.destination.drain(before..dialog.cursor);
                                dialog.cursor = before;
                            }
                            KeyCode::Delete => {
                                dialog.destination.drain(
                                    dialog.cursor
                                        ..next_boundary(&dialog.destination, dialog.cursor),
                                );
                            }
                            KeyCode::Char(c)
                                if !c.is_control()
                                    && !event
                                        .modifiers
                                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                            {
                                dialog.destination.insert(dialog.cursor, c);
                                dialog.cursor += c.len_utf8();
                            }
                            _ => return FeedOutcome::Ignored,
                        }
                        dialog.revision = dialog.revision.wrapping_add(1);
                        dialog.validation = None;
                        dialog.error = None;
                        dialog.dirty = true;
                    }
                }
                self.start_transfer_probe(None);
            }
            _ => {}
        }
        FeedOutcome::Ignored
    }

    pub(super) fn draw_transfer_dialog(&mut self, frame: &mut Frame, area: Rect, theme: &TuiTheme) {
        let Some(dialog) = &self.transfer_dialog else {
            return;
        };
        let width = area.width.min(78);
        let height = area.height.min(11);
        let outer = Rect::new(
            area.x + area.width.saturating_sub(width) / 2,
            area.y + area.height.saturating_sub(height) / 2,
            width,
            height,
        );
        let title = if dialog.draft.operation == TransferOperation::Copy {
            "Copy"
        } else {
            "Move"
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .title(title)
            .style(theme.surface);
        let inner = block.inner(outer);
        frame.render_widget(Clear, outer);
        frame.render_widget(block, outer);
        let meaning = match dialog.validation.as_ref().and_then(|v| v.interpretation) {
            Some(TransferInterpretation::Directory) => {
                "Directory: items keep their original names."
            }
            Some(TransferInterpretation::ExactPath) => {
                "Exact path: the last part is the item's new name."
            }
            None => "Checking destination…",
        };
        let total = dialog
            .draft
            .total_bytes
            .map(|n| format!("{n} bytes"))
            .unwrap_or_else(|| "Unknown".into());
        let count = dialog.draft.count;
        let refusal = dialog
            .validation
            .as_ref()
            .and_then(|v| v.refusal)
            .map(transfer_refusal)
            .unwrap_or_default();
        let prefix = presentation::escape(&dialog.destination[..dialog.cursor]);
        let suffix = presentation::escape(&dialog.destination[dialog.cursor..]);
        let field_width = usize::from(inner.width.saturating_sub(13));
        let start = presentation::width(&prefix).saturating_sub(field_width.saturating_sub(1));
        let field = presentation::clip(
            &presentation::pan(&format!("{prefix}▏{suffix}"), start),
            field_width,
            "",
        );
        let text = format!(
            "{count} {} | Total: {total}\nDestination: {field}\n{}\n{}\n{}",
            if count == 1 { "item" } else { "items" },
            meaning,
            refusal,
            dialog
                .error
                .as_deref()
                .map(presentation::escape)
                .unwrap_or_default()
        );
        let body = Rect::new(
            inner.x,
            inner.y,
            inner.width,
            inner.height.saturating_sub(1),
        );
        frame.render_widget(
            Paragraph::new(text)
                .style(theme.primary)
                .wrap(ratatui::widgets::Wrap { trim: false }),
            body,
        );
        if inner.height > 0 {
            let footer = Rect::new(inner.x, inner.bottom().saturating_sub(1), inner.width, 1);
            frame.render_widget(
                Paragraph::new(format!("Enter {title}   Esc Cancel")).style(theme.muted),
                footer,
            );
        }
    }
}

fn previous_boundary(text: &str, cursor: usize) -> usize {
    text[..cursor]
        .char_indices()
        .last()
        .map(|(i, _)| i)
        .unwrap_or(0)
}
fn next_boundary(text: &str, cursor: usize) -> usize {
    text[cursor..]
        .chars()
        .next()
        .map(|c| cursor + c.len_utf8())
        .unwrap_or(cursor)
}

fn transfer_refusal(reason: TransferRefusal) -> &'static str {
    match reason {
        TransferRefusal::InterpretationChanged => {
            "The destination meaning changed. Check it and confirm again."
        }
        TransferRefusal::StaleCapture => {
            "Selection or location changed. Esc, then reopen Copy or Move."
        }
        TransferRefusal::Busy => "Waiting for the previous destination check.",
        TransferRefusal::InvalidPath => {
            "Enter a full path, at most 1024 bytes, without control characters."
        }
        TransferRefusal::Unavailable => "Source or destination location is unavailable.",
        TransferRefusal::MissingDirectory => {
            "The destination directory does not exist. Choose an existing directory."
        }
        TransferRefusal::NotDirectory => "The destination must be a directory for these items.",
        TransferRefusal::UnsupportedDirectoryAlias => {
            "This directory link cannot be used safely as a destination."
        }
        TransferRefusal::ReadOnly => {
            "The provider does not support the writes required for this transfer."
        }
        TransferRefusal::UnsupportedSource => "This source cannot be transferred by its provider.",
        TransferRefusal::SameSource => "The destination is the source itself. Choose another path.",
        TransferRefusal::Descendant => {
            "A directory cannot be transferred into itself or its children."
        }
        TransferRefusal::IdentityUnavailable => {
            "Cannot establish whether these directory locations share storage."
        }
    }
}
