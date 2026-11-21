//! Multi-rename preview + engine-owned undo on the workspace.
//!
//! Handlers in [`super::commands`] call into these methods. Preview stores
//! the last computed rows for observation (handlers return `Result<()>`
//! only). Apply remembers only its job id for preview ownership checks. The
//! operation engine owns the semantic receipt and the only undo slot.

use helm_api::JobId;
use helm_ops::{EngineUndoStatus, JobState, UndoOrigin};
use helm_vfs::{ListOptions, VPath, VfsName};

use crate::command::{CaseArg, MultiRenameArgs};
use crate::error::{CoreError, Result};
use crate::multi_rename::{
    preview_in_folders, CaseTransform, MultiRenameRules, PreviewRow, PreviewStatus,
};

/// The folder `path` lives in (the mount root for a root-level path).
fn parent_of(path: &VPath) -> VPath {
    let segments = path.segments();
    VPath::from_segments(segments[..segments.len().saturating_sub(1)].to_vec())
}

use super::Workspace;

impl Workspace {
    /// Last preview rows from `file.multi_rename.preview` / `apply`, if any.
    pub fn multi_rename_preview(&self) -> Option<&[PreviewRow]> {
        self.multi_rename_preview.as_deref()
    }

    /// Apply ownership and undo availability for the wire preview query.
    ///
    /// The job id is observation metadata. `undo_slot_armed` is true only when
    /// the engine's global Ready descriptor still belongs to that exact apply.
    pub fn multi_rename_undo_availability(&self) -> (Option<JobId>, bool, bool) {
        let Some(job_id) = self.last_multi_rename_apply_job else {
            return (None, false, false);
        };
        let completed = self
            .engine()
            .and_then(|engine| engine.job(job_id))
            .is_some_and(|summary| summary.state == JobState::Completed);
        let armed = self.engine().is_some_and(|engine| {
            matches!(
                engine.undo_status(),
                EngineUndoStatus::Ready(descriptor)
                    if descriptor.source_job_id() == job_id
                        && descriptor.origin() == UndoOrigin::MultiRename
            )
        });
        (Some(job_id), armed, completed)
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
        // Fed find results (UX-10) can come from several folders: each name
        // is checked against its own folder, and renamed in place there.
        let mut parents: Vec<VPath> = Vec::new();
        let folders: Vec<usize> = paths
            .iter()
            .map(|path| {
                let parent = parent_of(path);
                match parents.iter().position(|known| *known == parent) {
                    Some(index) => index,
                    None => {
                        parents.push(parent);
                        parents.len() - 1
                    }
                }
            })
            .collect();
        let existing = parents
            .iter()
            .map(|parent| self.basenames_in(parent))
            .collect::<Result<Vec<_>>>()?;
        let source_refs: Vec<&str> = sources.iter().map(String::as_str).collect();
        let existing_refs: Vec<Vec<&str>> = existing
            .iter()
            .map(|names| names.iter().map(String::as_str).collect())
            .collect();
        let existing_slices: Vec<&[&str]> = existing_refs.iter().map(Vec::as_slice).collect();
        let rows = preview_in_folders(
            &source_refs,
            &folders,
            &existing_slices,
            &rules_from_args(args),
        );
        self.multi_rename_preview = Some(rows.clone());
        Ok(rows)
    }

    /// Validate preview and submit one ordinary MultiRename job.
    pub(crate) fn apply_multi_rename(&mut self, args: &MultiRenameArgs) -> Result<()> {
        let paths = self.chosen_paths()?;
        let rows = self.run_multi_rename_preview(args)?;
        if rows
            .iter()
            .any(|r| matches!(r.status, PreviewStatus::Collision | PreviewStatus::Invalid))
        {
            return Err(CoreError::MultiRenameCollision);
        }

        let mut pairs: Vec<(VPath, VPath)> = Vec::new();
        for (path, row) in paths.iter().zip(rows.iter()) {
            if row.status == PreviewStatus::Unchanged {
                continue;
            }
            let mut to = parent_of(path);
            to.push(VfsName::from(row.destination.as_str()));
            pairs.push((path.clone(), to));
        }
        if pairs.is_empty() {
            return Err(CoreError::MultiRenameCollision);
        }

        let job_id = self.submit_job_returning_id(
            helm_ops::JobRequest::MultiRename { pairs },
            helm_ops::ConflictPolicy::Fail,
        )?;
        self.last_multi_rename_apply_job = Some(job_id);
        Ok(())
    }

    /// Compatibility alias for global undo while this multi-rename owns it.
    pub(crate) fn undo_multi_rename(&mut self) -> Result<()> {
        let status = self.engine().ok_or(CoreError::NoEngine)?.undo_status();
        match status {
            EngineUndoStatus::Busy => Err(CoreError::UndoBusy),
            EngineUndoStatus::Empty => Err(CoreError::MultiRenameNoUndo),
            EngineUndoStatus::Ready(descriptor)
                if descriptor.origin() == UndoOrigin::MultiRename
                    && self
                        .last_multi_rename_apply_job
                        .is_none_or(|job_id| descriptor.source_job_id() == job_id) =>
            {
                self.submit_undo()
            }
            EngineUndoStatus::Unavailable(descriptor)
                if descriptor.origin() == UndoOrigin::MultiRename
                    && self
                        .last_multi_rename_apply_job
                        .is_none_or(|job_id| descriptor.source_job_id() == job_id) =>
            {
                Err(CoreError::UndoUnsupported(descriptor.reason().to_owned()))
            }
            EngineUndoStatus::Ready(_) | EngineUndoStatus::Unavailable(_) => {
                Err(CoreError::UndoUnsupported(
                    "the global undo slot belongs to a newer operation".into(),
                ))
            }
        }
    }

    /// Every basename currently in `path` (collision checks).
    fn basenames_in(&self, path: &VPath) -> Result<Vec<String>> {
        let stream = self
            .mounts
            .as_provider()
            .list(path, ListOptions::default())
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
        mask: args.mask.clone(),
        search: args.search.clone(),
        replace: args.replace.clone(),
        regex: args.regex,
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
