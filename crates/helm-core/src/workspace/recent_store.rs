//! Durable recent folders on a workspace.
//!
//! The writer for `recent-folders.toml` opens beside the suggestions file when
//! that store attaches, so every frontend gets it without its own wiring.
//! Navigation only queues [`RecentOp`]s on the folder state; the writer takes
//! them under its own mutex on the `helm-suggestions` thread, the UI poll
//! (never waiting) or a flush, then replaces the in-memory list with what the
//! merged file holds. Lock order: writer mutex, then folder visits.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};

use helm_api::{FavoriteTarget, SuggestionSettingsTransition};

use super::folders::FolderState;
use super::suggestions::SuggestionsState;
use crate::clock::Clock;
use crate::recent_folders::{path_beside, RecentSave, RecentStatus, RecentWriter};
use crate::suggestions::{SuggestionPath, SuggestionTimings};

/// A change waiting for the writer.
pub(super) enum RecentOp {
    Record(SuggestionPath),
    Forget(SuggestionPath),
}

pub(super) fn target_of(path: SuggestionPath) -> FavoriteTarget {
    let SuggestionPath::Local { segments } = path;
    FavoriteTarget::Local { segments }
}

pub(super) fn path_of(target: &FavoriteTarget) -> Option<SuggestionPath> {
    match target {
        FavoriteTarget::Local { segments } => Some(SuggestionPath::Local {
            segments: segments.clone(),
        }),
        _ => None,
    }
}

/// Open the writer beside `suggestions` and restore its records. A failed
/// open leaves recents session-only for this process.
pub(super) fn attach(
    state: &SuggestionsState,
    folders: &FolderState,
    suggestions: &Path,
    clock: Arc<dyn Clock>,
    timings: SuggestionTimings,
) {
    let mut slot = lock(&state.recent);
    *slot = None;
    let Ok((writer, restored)) = RecentWriter::open(
        path_beside(suggestions),
        clock,
        Arc::new(std::thread::sleep),
        timings,
    ) else {
        return;
    };
    folders.seed_recents(restored.into_iter().map(target_of).collect());
    *slot = Some(writer);
}

pub(super) fn detach(state: &SuggestionsState) {
    *lock(&state.recent) = None;
}

pub(super) fn status(state: &SuggestionsState) -> Option<RecentStatus> {
    lock(&state.recent)
        .as_ref()
        .map(|writer| writer.status().clone())
}

/// Hand queued changes to the writer and save when due (`force`: now).
/// `wait: false` skips the turn while another caller holds the writer.
pub(super) fn save(state: &SuggestionsState, folders: &FolderState, force: bool, wait: bool) {
    let mut guard = if wait {
        lock(&state.recent)
    } else {
        match state.recent.try_lock() {
            Ok(guard) => guard,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return,
        }
    };
    let Some(writer) = guard.as_mut() else {
        return;
    };
    for op in folders.take_recent_ops() {
        match op {
            RecentOp::Record(path) => writer.record(path),
            RecentOp::Forget(path) => writer.forget(&path),
        }
    }
    let enabled = || folders.recording_enabled() && state.record_recent_setting();
    let saved = if force {
        writer.save(enabled)
    } else {
        writer.poll(enabled)
    };
    if let Ok(RecentSave::Merged { stored } | RecentSave::Reset { stored }) = saved {
        folders.rebuild_recents(stored.into_iter().map(target_of).collect());
    }
}

/// Empty in-memory recents and delete the file and its siblings.
pub(super) fn clear(
    state: &SuggestionsState,
    folders: &FolderState,
) -> SuggestionSettingsTransition {
    let mut guard = lock(&state.recent);
    folders.clear_recents();
    let remaining = guard.as_mut().map(RecentWriter::clear).unwrap_or_default();
    if remaining.is_empty() {
        SuggestionSettingsTransition::Deleted {}
    } else {
        SuggestionSettingsTransition::Remaining { paths: remaining }
    }
}

/// `record_recent_folders` turned off: delete the file. In-memory recents are
/// emptied when the published setting reaches the workspace.
pub(super) fn apply_settings(
    state: &SuggestionsState,
    old: &crate::NavigationSettings,
    new: &crate::NavigationSettings,
) -> Option<SuggestionSettingsTransition> {
    if !old.record_recent_folders || new.record_recent_folders {
        return None;
    }
    let remaining = lock(&state.recent).as_mut()?.clear();
    Some(if remaining.is_empty() {
        SuggestionSettingsTransition::Deleted {}
    } else {
        SuggestionSettingsTransition::Remaining { paths: remaining }
    })
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
