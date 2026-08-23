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
    /// `file.delete_permanent` was refused with `ConfirmationRequired`;
    /// `y` re-issues it with `{"confirmed": true}` (finding F39).
    ConfirmDelete { target: String },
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
}
