//! Multi-rename preview + single-slot undo on the workspace.
//!
//! Handlers in [`super::commands`] call into these methods. Preview stores
//! the last computed rows for observation (handlers return `Result<()>`
//! only). Apply arms a single undo slot with the apply job id and inverse
//! pairs; undo checks clean completion then submits the reverse job.

use helm_api::JobId;
use helm_ops::JobState;
use helm_vfs::{ListOptions, VPath, VfsName};

use crate::command::{CaseArg, MultiRenameArgs};
use crate::error::{CoreError, Result};
use crate::multi_rename::{
    preview as compute_preview, CaseTransform, MultiRenameRules, PreviewRow, PreviewStatus,
};

use super::Workspace;

/// Armed undo for one successful multi-rename apply (single slot).
#[derive(Debug, Clone)]
pub(crate) struct MultiRenameUndoSlot {
    pub job_id: JobId,
    pub inverse_pairs: Vec<(VPath, VPath)>,
}

impl Workspace {
    /// Last preview rows from `file.multi_rename.preview` / `apply`, if any.
    pub fn multi_rename_preview(&self) -> Option<&[PreviewRow]> {
        self.multi_rename_preview.as_deref()
    }

    /// Undo availability for the wire preview query: `(slot_armed, apply_completed)`.
    ///
    /// Armed once apply has stored the undo slot. `apply_completed` is true only
    /// when that slot's apply job reports [`JobState::Completed`] — matching the
    /// gate in [`Self::undo_multi_rename`].
    pub fn multi_rename_undo_availability(&self) -> (bool, bool) {
        let Some(slot) = self.multi_rename_undo.as_ref() else {
            return (false, false);
        };
        let completed = self
            .engine()
            .and_then(|engine| engine.job(slot.job_id))
            .is_some_and(|summary| summary.state == JobState::Completed);
        (true, completed)
    }

    /// Compute preview for the active selection + rules; store on the workspace.
    pub(crate) fn run_multi_rename_preview(
        &mut self,
        args: &MultiRenameArgs,
    ) -> Result<Vec<PreviewRow>> {
        let paths = self.chosen_paths()?;
        let sources: Vec<String> = paths
            .iter()
            .map(|path| {
                path.segments()
                    .last()
                    .map(VfsName::display)
                    .unwrap_or_default()
            })
            .collect();
        let existing = self.sibling_basenames()?;
        let source_refs: Vec<&str> = sources.iter().map(String::as_str).collect();
        let existing_refs: Vec<&str> = existing.iter().map(String::as_str).collect();
        let rows = compute_preview(&source_refs, Some(&existing_refs), &rules_from_args(args));
        self.multi_rename_preview = Some(rows.clone());
        Ok(rows)
    }

    /// Validate preview and submit one MultiRename job; arm the undo slot.
    pub(crate) fn apply_multi_rename(&mut self, args: &MultiRenameArgs) -> Result<()> {
        let paths = self.chosen_paths()?;
        let rows = self.run_multi_rename_preview(args)?;
        if rows
            .iter()
            .any(|r| matches!(r.status, PreviewStatus::Collision | PreviewStatus::Invalid))
        {
            return Err(CoreError::MultiRenameCollision);
        }

        let parent = self.active_tab_path();
        let mut pairs: Vec<(VPath, VPath)> = Vec::new();
        let mut inverse: Vec<(VPath, VPath)> = Vec::new();
        for (path, row) in paths.iter().zip(rows.iter()) {
            if row.status == PreviewStatus::Unchanged {
                continue;
            }
            let mut to = parent.clone();
            to.push(VfsName::from(row.destination.as_str()));
            inverse.push((to.clone(), path.clone()));
            pairs.push((path.clone(), to));
        }
        if pairs.is_empty() {
            return Err(CoreError::MultiRenameCollision);
        }

        let job_id = self.submit_job_returning_id(
            helm_ops::JobRequest::MultiRename { pairs },
            helm_ops::ConflictPolicy::Fail,
        )?;
        self.multi_rename_undo = Some(MultiRenameUndoSlot {
            job_id,
            inverse_pairs: inverse,
        });
        Ok(())
    }

    /// Submit the reverse MultiRename for the armed undo slot.
    pub(crate) fn undo_multi_rename(&mut self) -> Result<()> {
        let slot = self
            .multi_rename_undo
            .as_ref()
            .ok_or(CoreError::MultiRenameNoUndo)?;
        if slot.inverse_pairs.is_empty() {
            return Err(CoreError::MultiRenameNoUndo);
        }
        let engine = self.engine().ok_or(CoreError::NoEngine)?;
        let summary = engine
            .job(slot.job_id)
            .ok_or(CoreError::MultiRenameNoUndo)?;
        if summary.state != JobState::Completed {
            return Err(CoreError::MultiRenameApplyIncomplete);
        }
        let pairs = slot.inverse_pairs.clone();
        self.submit_job_returning_id(
            helm_ops::JobRequest::MultiRename { pairs },
            helm_ops::ConflictPolicy::Fail,
        )?;
        self.multi_rename_undo = None;
        Ok(())
    }

    fn sibling_basenames(&self) -> Result<Vec<String>> {
        let path = self.active_tab_path();
        let stream = self
            .mounts
            .as_provider()
            .list(&path, ListOptions::default())
            .map_err(CoreError::from)?;
        let mut names = Vec::new();
        for entry in stream {
            let entry = entry.map_err(CoreError::from)?;
            names.push(entry.name.display());
        }
        Ok(names)
    }
}

fn rules_from_args(args: &MultiRenameArgs) -> MultiRenameRules {
    MultiRenameRules {
        search: args.search.clone(),
        replace: args.replace.clone(),
        counter_start: args.counter_start,
        counter_step: args.counter_step,
        counter_width: args.counter_width,
        case: match args.case {
            CaseArg::None => CaseTransform::None,
            CaseArg::Upper => CaseTransform::Upper,
            CaseArg::Lower => CaseTransform::Lower,
            CaseArg::Title => CaseTransform::Title,
        },
    }
}
