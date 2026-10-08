//! UI modes — exclusive input focus (normal, quick filter, prompts, conflict).

use helm_api::{JobConflict, JobId, PaneSide, TabId};

/// Which interaction mode owns keyboard input.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum UiMode {
    /// Dual-pane browse: keys feed the keymap resolver.
    #[default]
    Normal,
    /// Collect a name before `Execute` (mkdir / rename — task 2.3).
    NamePrompt { command_id: String },
    /// Resolve a parked Ask conflict (task 2.4).
    Conflict { job: JobId },
    /// `file.delete_permanent` or `file.trash` was refused with
    /// `ConfirmationRequired`; `y` re-issues `command_id` with
    /// `{"confirmed": true}` (finding F39, extended to `file.trash` by
    /// confirm-trash-delete task 4.1). `command_id` is the exact id that was
    /// refused — never a rewritten one — so `y` always re-dispatches the
    /// same command the keypress requested. `reason` is core's own
    /// `ApiError::reason` text, carried through so the bottom-line prompt
    /// can distinguish an ordinary trash from one where core says a
    /// permanent-fallback subset would be involved (`confirm_trash_prompt`).
    ConfirmDelete {
        command_id: String,
        target: String,
        reason: String,
    },
    /// Live editor for one exact core tab. `draft` may differ from
    /// `committed` after a rejected update, but never becomes authoritative.
    QuickFilter {
        side: PaneSide,
        tab: TabId,
        draft: String,
        committed: String,
    },
    /// Full-screen bounded job queue, opened by resolved `queue.panel_open`.
    Jobs {
        selected: Option<JobId>,
        scroll: u64,
        view: JobPanelView,
    },
    /// Full-screen viewer. The core session is open and this mode owns input.
    Viewer,
    /// Exclusive numeric `view.goto` input inside the full-screen viewer.
    ViewerGoto,
    /// Full-screen find form/results workspace. Search owns all keyboard input.
    Search,
    /// Full-screen bounded command catalog. Palette owns all keyboard input.
    Palette,
    /// Full-screen saved-connection manager.
    Connections,
    /// Full-screen bounded picker backed by `Query::Locations`.
    Locations,
    /// Read-only, scrollable full pane identity and path presentation.
    PaneDetails,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobPanelView {
    List,
    Actions,
    Errors { offset: u64 },
    ConfirmCancel,
}

/// Commands whose chord bindings omit `{ name }` — prompt first, never fake success.
pub fn requires_name_prompt(command_id: &str) -> bool {
    matches!(command_id, "file.mkdir" | "file.rename")
}

/// Trim and validate a prompted name for `Execute` args.
pub fn confirmed_name_args(raw: &str) -> Option<serde_json::Value> {
    let name = raw.trim();
    if name.is_empty() {
        return None;
    }
    Some(serde_json::json!({ "name": name }))
}

/// Bottom-line label for a name-requiring command.
pub fn name_prompt_label(command_id: &str) -> &'static str {
    if command_id == "file.mkdir" {
        "New folder"
    } else {
        "Rename"
    }
}

/// Human-readable collision line for the conflict banner.
pub fn format_conflict_body(collision: Option<&JobConflict>) -> String {
    match collision {
        None => "Destination already exists.".to_string(),
        Some(c) => {
            let kind = if c.existing_is_dir {
                " (directory)"
            } else {
                ""
            };
            let dest = format!("destination {}{kind}", c.target.as_str());
            if let Some(source) = &c.source {
                format!(
                    "Source {} collides with {dest} — {} bytes.",
                    source.as_str(),
                    c.existing_size
                )
            } else {
                format!(
                    "Destination {}{kind} already exists — {} bytes.",
                    c.target.as_str(),
                    c.existing_size
                )
            }
        }
    }
}

/// Conflict banner key hints (local keys, not keymap).
pub fn conflict_key_hints() -> &'static str {
    "[o/1] Overwrite  [s/2] Skip  [r/3] Rename  [f/4] Fail  [Esc] Dismiss"
}

/// Bottom-line prompt for a `ConfirmationRequired` permanent delete.
pub fn confirm_delete_prompt(target: &str) -> String {
    format!("Permanently delete {target}? This cannot be undone.  [y] Delete  [n/Esc] Cancel")
}

/// Bottom-line prompt for a `ConfirmationRequired` refusal of `file.trash`
/// (confirm-trash-delete task 4.1, os-trash spec).
///
/// Trash is recoverable — targets land in the OS trash — so the default
/// wording says exactly that and never claims permanence. Core's own
/// `reason`, though, is the single source of truth for the one case where
/// permanence genuinely applies: a chosen target whose provider cannot
/// resolve an OS path (ADR-0029's permanent-delete fallback) gets refused
/// with a `reason` that names it and says plainly it would be permanently
/// deleted (`CoreError::ConfirmationRequired`'s `permanent_subset: Some`
/// branch). Detecting that case by re-deriving core's wording here would
/// drift out of sync with it, so this checks for core's own marker phrase
/// and, when present, surfaces `reason` verbatim instead of inventing a
/// paraphrase that could end up contradicting it. The bottom line is one
/// line, so there is no room to show both.
pub fn confirm_trash_prompt(target: &str, reason: &str) -> String {
    if reason.to_lowercase().contains("permanently deleted") {
        format!("{reason}  [y] Trash  [n/Esc] Cancel")
    } else {
        format!("Trash {target}? Recoverable from the OS trash.  [y] Trash  [n/Esc] Cancel")
    }
}

#[cfg(test)]
mod mode_tests {
    use super::*;

    #[test]
    fn confirmed_name_args_trims_and_rejects_empty() {
        assert_eq!(
            confirmed_name_args("  docs  "),
            Some(serde_json::json!({ "name": "docs" }))
        );
        assert_eq!(confirmed_name_args(""), None);
        assert_eq!(confirmed_name_args("   "), None);
    }

    // ---------------------------------------------- confirm-trash-delete 4.1 ---

    /// Trash is recoverable (targets land in the OS trash), so an ordinary
    /// `file.trash` refusal reason must NOT surface verbatim here when it
    /// claims permanence. Core's own trash wording no longer does (it says
    /// "delete to trash of `X` requires confirmation" since the
    /// `ConfirmationSubject` split), so this test feeds the harder,
    /// permanent-delete-shaped input to lock the prompt against any reason
    /// that does. This is the shipped-default scenario
    /// (F8 + `confirm_trash = true`).
    #[test]
    fn confirm_trash_prompt_default_wording_does_not_claim_permanence() {
        let reason = "permanent delete of `/left/alpha.txt` requires confirmation";
        let prompt = confirm_trash_prompt("/left/alpha.txt", reason);
        assert!(
            prompt.contains("/left/alpha.txt"),
            "must name the target, got: {prompt}"
        );
        assert!(
            !prompt.to_lowercase().contains("permanent"),
            "trash wording must not claim permanence, got: {prompt}"
        );
        assert!(prompt.contains("[y] Trash"));
        assert!(prompt.contains("[n/Esc] Cancel"));
    }

    /// When core's reason instead names a permanent-fallback subset (targets
    /// that cannot reach the OS trash and would be permanently deleted —
    /// ADR-0029), that reason is the single source of truth for which
    /// targets are affected: surfacing it verbatim, rather than reinventing
    /// a paraphrase, is the only way not to risk contradicting it.
    #[test]
    fn confirm_trash_prompt_surfaces_cores_permanent_subset_reason_verbatim() {
        let reason = "`/left/archive.zip/inner.txt` cannot go to the OS trash and would be \
                       permanently deleted; confirmation is required";
        let prompt = confirm_trash_prompt("/left/beta.txt, /left/archive.zip/inner.txt", reason);
        assert!(
            prompt.contains(reason),
            "must surface core's reason verbatim, got: {prompt}"
        );
        assert!(prompt.contains("[y] Trash"));
        assert!(prompt.contains("[n/Esc] Cancel"));
    }
}
