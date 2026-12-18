//! Planning and execution for one receipt's inverse effects.

use std::collections::HashMap;

use helm_platform::trash::{Trash, TrashReceipt, TrashRestoreError};
use helm_vfs::{
    DeleteMode, FileType, GuardedBackupRestoreOutcome, GuardedDeleteOutcome,
    GuardedRelocationOutcome, MutationProof, SetAttributesRequest, UndoBackupTag, VPath, VfsError,
    VfsProvider, WriteOptions,
};
use serde::{Deserialize, Serialize};

use crate::{
    BackupOwnership, EffectPath, ProviderIdentity, RelocationIdentity, UndoEffect, UndoReceipt,
};

/// One ordinary item in a reverse plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReversePlanItem {
    /// Remove one entry created by the source job, guarded by its exact proof.
    RemoveLink {
        target: EffectPath,
        guard: helm_vfs::LinkGuard,
    },
    RemoveCreated {
        target: EffectPath,
        proof: MutationProof,
        tag: UndoBackupTag,
    },
    /// Move the exact recorded entry from its current path back to its original path.
    Relocate {
        source: EffectPath,
        destination: EffectPath,
        identity: RelocationIdentity,
        guard_tag: UndoBackupTag,
    },
    /// Replace the still-matching published result with its exact prior backup.
    RestoreReplaced {
        target: EffectPath,
        backup: BackupOwnership,
        proof: MutationProof,
        rollback_tag: UndoBackupTag,
        /// An earlier reverse item moves this exact result away, leaving the
        /// target vacant for its prior backup.
        result_relocated_first: bool,
    },
    /// Restore the exact platform trash item to its recorded original path.
    RestoreTrashed {
        original: EffectPath,
        receipt: TrashReceipt,
    },
    /// Redo of a mkdir: create the directory an undo removed. Refuses an
    /// occupied path rather than adopting whatever is there.
    CreateDirectory { target: EffectPath },
    /// Reverse a cross-volume file move: copy `to` back to vacant `from`, then
    /// guarded-remove `to` (or restore its overwrite backup).
    RestoreCrossVolumeMove {
        from: EffectPath,
        to: EffectPath,
        proof: MutationProof,
        tag: UndoBackupTag,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        backup: Option<BackupOwnership>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rollback_tag: Option<UndoBackupTag>,
    },
}

/// Items to execute in their listed order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReversePlan {
    items: Vec<ReversePlanItem>,
}

impl ReversePlan {
    pub(crate) fn from_items(items: Vec<ReversePlanItem>) -> Self {
        Self { items }
    }

    pub fn items(&self) -> &[ReversePlanItem] {
        &self.items
    }
}

/// A receipt cannot yet be represented by the implemented reverse item set.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReversePlanError {
    #[error("undo effect {effect_index} is not supported by this reverse planner")]
    UnsupportedEffect { effect_index: usize },
    #[error("could not create the guarded-delete tag for effect {effect_index}: {message}")]
    InvalidGuardTag {
        effect_index: usize,
        message: String,
    },
}

/// Whether a missing entry has a durable completed-item checkpoint behind it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReverseExecutionMode {
    /// A new reverse attempt. Missing output is stale state, not success.
    Fresh,
    /// Recovery proved this exact inverse item completed before the restart.
    RecoveredCheckpointed,
}

/// A safe refusal that left the named public state untouched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReverseRefusal {
    ProviderIdentityMismatch,
    Stale,
    Missing,
    DirectoryNotEmpty,
    DestinationOccupied,
    BackupMissing,
    Unsupported,
}

/// Observable result of executing one reverse item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReverseItemOutcome {
    Removed,
    Relocated,
    ReplacementRestored,
    TrashRestored,
    DirectoryCreated,
    /// Accepted only for a durable recovered checkpoint.
    AlreadyRemoved,
    AlreadyRelocated,
    AlreadyRestored,
    AlreadyTrashRestored,
    Refused(ReverseRefusal),
    Failed(VfsError),
    TrashFailed(TrashRestoreError),
}

/// Whole-plan preflight failure before any inverse item has run.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReversePreflightError {
    #[error("reverse item {item_index} refused preflight: {reason:?}")]
    Refused {
        item_index: usize,
        reason: ReverseRefusal,
    },
    #[error("reverse item {item_index} preflight failed: {error}")]
    Failed { item_index: usize, error: VfsError },
    #[error("reverse item {item_index} trash preflight failed: {error}")]
    TrashFailed {
        item_index: usize,
        error: TrashRestoreError,
    },
}

/// Plan Created effects in receipt reverse order.
///
/// The guard tag is derived only from durable receipt fields and the recorded
/// effect index. The resulting exact tag travels with the plan item and is
/// passed unchanged to the provider's atomic guarded delete.
pub fn plan_created_reversal(receipt: &UndoReceipt) -> Result<ReversePlan, ReversePlanError> {
    let mut items = Vec::with_capacity(receipt.effects().len());
    for (effect_index, effect) in receipt.effects().iter().enumerate().rev() {
        let UndoEffect::Created { target, proof } = effect else {
            return Err(ReversePlanError::UnsupportedEffect { effect_index });
        };
        let tag_text = format!(
            "uc-{:x}-{:x}-{effect_index:x}",
            receipt.source_job_id().get(),
            receipt.submission_sequence()
        );
        let tag =
            UndoBackupTag::new(tag_text).map_err(|error| ReversePlanError::InvalidGuardTag {
                effect_index,
                message: error.to_string(),
            })?;
        items.push(ReversePlanItem::RemoveCreated {
            target: target.clone(),
            proof: *proof,
            tag,
        });
    }
    Ok(ReversePlan { items })
}

pub(crate) fn reverse_tag(
    prefix: &str,
    receipt: &UndoReceipt,
    effect_index: usize,
) -> Result<UndoBackupTag, ReversePlanError> {
    UndoBackupTag::new(format!(
        "{prefix}-{:x}-{:x}-{effect_index:x}",
        receipt.source_job_id().get(),
        receipt.submission_sequence()
    ))
    .map_err(|error| ReversePlanError::InvalidGuardTag {
        effect_index,
        message: error.to_string(),
    })
}

/// Plan every currently supported effect in receipt reverse order.
pub fn plan_reversal(receipt: &UndoReceipt) -> Result<ReversePlan, ReversePlanError> {
    let mut items = Vec::with_capacity(receipt.effects().len());
    // Cross-volume moved directories appear leaf-first in completion order, so
    // iterating in reverse creates source parents before children, before any
    // moved files are copied back into them.
    for effect in receipt.effects().iter().rev() {
        if let UndoEffect::MovedCrossVolumeDir { from, .. } = effect {
            items.push(ReversePlanItem::CreateDirectory {
                target: from.clone(),
            });
        }
    }
    for (effect_index, effect) in receipt.effects().iter().enumerate().rev() {
        match effect {
            UndoEffect::LinkCreated { target, guard } => items.push(ReversePlanItem::RemoveLink {
                target: target.clone(),
                guard: guard.clone(),
            }),
            UndoEffect::Created { target, proof } => {
                let tag = reverse_tag("uc", receipt, effect_index)?;
                items.push(ReversePlanItem::RemoveCreated {
                    target: target.clone(),
                    proof: *proof,
                    tag,
                });
            }
            UndoEffect::Relocated { from, to, identity } => {
                items.push(ReversePlanItem::Relocate {
                    source: to.clone(),
                    destination: from.clone(),
                    identity: identity.clone(),
                    guard_tag: reverse_tag("uq", receipt, effect_index)?,
                });
            }
            UndoEffect::Replaced {
                target,
                backup,
                proof,
            } => {
                let result_relocated_first = items.iter().any(|item| {
                    matches!(item, ReversePlanItem::Relocate { source, .. } if source == target)
                });
                items.push(ReversePlanItem::RestoreReplaced {
                    target: target.clone(),
                    backup: backup.clone(),
                    proof: *proof,
                    rollback_tag: reverse_tag("ur", receipt, effect_index)?,
                    result_relocated_first,
                });
            }
            UndoEffect::Trashed { original, receipt } => {
                items.push(ReversePlanItem::RestoreTrashed {
                    original: original.clone(),
                    receipt: receipt.clone(),
                });
            }
            UndoEffect::MovedCrossVolume {
                from,
                to,
                proof,
                backup,
            } => {
                let tag = reverse_tag("ux", receipt, effect_index)?;
                let rollback_tag = backup
                    .as_ref()
                    .map(|_| reverse_tag("uxr", receipt, effect_index))
                    .transpose()?;
                items.push(ReversePlanItem::RestoreCrossVolumeMove {
                    from: from.clone(),
                    to: to.clone(),
                    proof: *proof,
                    tag,
                    backup: backup.clone(),
                    rollback_tag,
                });
            }
            UndoEffect::MovedCrossVolumeDir { .. } => {}
        }
    }
    // Remove newly created cross-volume destination directories leaf-first
    // (forward completion order) after their files have moved back.
    for (effect_index, effect) in receipt.effects().iter().enumerate() {
        if let UndoEffect::MovedCrossVolumeDir {
            to,
            created_proof: Some(proof),
            ..
        } = effect
        {
            let tag = reverse_tag("uxd", receipt, effect_index)?;
            items.push(ReversePlanItem::RemoveCreated {
                target: to.clone(),
                proof: *proof,
                tag,
            });
        }
    }
    Ok(ReversePlan { items })
}

/// Check every current source and original destination before any relocation runs.
///
/// The small virtual namespace applies earlier planned relocations in memory,
/// which lets rename chains and temporary-name swaps preflight as a whole.
pub fn preflight_reverse_plan(
    plan: &ReversePlan,
    provider_identity: &ProviderIdentity,
    provider: &dyn VfsProvider,
) -> Result<(), ReversePreflightError> {
    crate::redo::preflight_created_directories(plan, provider_identity, provider)?;
    preflight_reverse_plan_impl(plan, provider_identity, provider, None)
}

/// Preflight a reverse plan that may contain exact trash receipts.
pub fn preflight_reverse_plan_with_trash(
    plan: &ReversePlan,
    provider_identity: &ProviderIdentity,
    provider: &dyn VfsProvider,
    trash: &dyn Trash,
) -> Result<(), ReversePreflightError> {
    crate::redo::preflight_created_directories(plan, provider_identity, provider)?;
    preflight_reverse_plan_impl(plan, provider_identity, provider, Some(trash))
}

fn preflight_reverse_plan_impl(
    plan: &ReversePlan,
    provider_identity: &ProviderIdentity,
    provider: &dyn VfsProvider,
    trash: Option<&dyn Trash>,
) -> Result<(), ReversePreflightError> {
    let mut virtual_paths: HashMap<VPath, Option<RelocationIdentity>> = HashMap::new();
    for (item_index, item) in plan.items().iter().enumerate() {
        match item {
            ReversePlanItem::RemoveLink { target, .. } => {
                if target.provider() != provider_identity {
                    return Err(ReversePreflightError::Refused {
                        item_index,
                        reason: ReverseRefusal::ProviderIdentityMismatch,
                    });
                }
            }
            ReversePlanItem::CreateDirectory { .. } => {}
            ReversePlanItem::RemoveCreated { target, proof, .. } => {
                if target.provider() != provider_identity {
                    return Err(ReversePreflightError::Refused {
                        item_index,
                        reason: ReverseRefusal::ProviderIdentityMismatch,
                    });
                }
                match provider.mutation_proof_matches(target.path(), proof) {
                    Ok(true) => {}
                    Ok(false)
                        if plan.items()[..item_index]
                            .iter()
                            .any(|earlier| match earlier {
                                ReversePlanItem::RemoveCreated { target: child, .. }
                                | ReversePlanItem::RestoreCrossVolumeMove { to: child, .. } => {
                                    child.path().segments().len() > target.path().segments().len()
                                        && child
                                            .path()
                                            .segments()
                                            .starts_with(target.path().segments())
                                }
                                _ => false,
                            }) =>
                    {
                        // A created directory's proof was captured before its
                        // known children were added. Its authoritative proof
                        // check is therefore deferred until those earlier
                        // leaf-first items have been removed.
                    }
                    Ok(false) => {
                        return Err(ReversePreflightError::Refused {
                            item_index,
                            reason: ReverseRefusal::Stale,
                        });
                    }
                    Err(VfsError::NotFound { .. }) => {
                        return Err(ReversePreflightError::Refused {
                            item_index,
                            reason: ReverseRefusal::Missing,
                        });
                    }
                    Err(error) => {
                        return Err(ReversePreflightError::Failed { item_index, error });
                    }
                }
                virtual_paths.insert(target.path().clone(), None);
            }
            ReversePlanItem::Relocate {
                source,
                destination,
                identity,
                ..
            } => {
                if source.provider() != provider_identity
                    || destination.provider() != provider_identity
                    || source.provider() != destination.provider()
                {
                    return Err(ReversePreflightError::Refused {
                        item_index,
                        reason: ReverseRefusal::ProviderIdentityMismatch,
                    });
                }
                if !provider.supports_guarded_relocation(source.path(), destination.path()) {
                    return Err(ReversePreflightError::Failed {
                        item_index,
                        error: VfsError::Unsupported {
                            op: "relocate_if_identity_matches",
                        },
                    });
                }
                let actual_identity = match virtual_paths.get(source.path()) {
                    Some(Some(identity)) => identity.clone(),
                    Some(None) => {
                        return Err(ReversePreflightError::Refused {
                            item_index,
                            reason: ReverseRefusal::Missing,
                        });
                    }
                    None => match provider
                        .inspect_relocation_identity(source.path(), identity.as_str())
                    {
                        Ok(token) => RelocationIdentity::new(token).map_err(|error| {
                            ReversePreflightError::Failed {
                                item_index,
                                error: VfsError::InvalidInput {
                                    message: error.to_string(),
                                },
                            }
                        })?,
                        Err(VfsError::NotFound { .. }) => {
                            return Err(ReversePreflightError::Refused {
                                item_index,
                                reason: ReverseRefusal::Missing,
                            });
                        }
                        Err(error) => {
                            return Err(ReversePreflightError::Failed { item_index, error });
                        }
                    },
                };
                if &actual_identity != identity {
                    return Err(ReversePreflightError::Refused {
                        item_index,
                        reason: ReverseRefusal::Stale,
                    });
                }
                let destination_occupied = match virtual_paths.get(destination.path()) {
                    Some(value) => value.is_some(),
                    None => match provider.metadata(destination.path()) {
                        Ok(_) => true,
                        Err(VfsError::NotFound { .. }) => false,
                        Err(error) => {
                            return Err(ReversePreflightError::Failed { item_index, error });
                        }
                    },
                };
                if destination_occupied {
                    return Err(ReversePreflightError::Refused {
                        item_index,
                        reason: ReverseRefusal::DestinationOccupied,
                    });
                }
                virtual_paths.insert(source.path().clone(), None);
                virtual_paths.insert(destination.path().clone(), Some(identity.clone()));
            }
            ReversePlanItem::RestoreReplaced {
                target,
                backup,
                proof,
                result_relocated_first,
                ..
            } => {
                if target.provider() != provider_identity || backup.destination() != target {
                    return Err(ReversePreflightError::Refused {
                        item_index,
                        reason: ReverseRefusal::ProviderIdentityMismatch,
                    });
                }
                if !result_relocated_first {
                    match provider.mutation_proof_matches(target.path(), proof) {
                        Ok(true) => {}
                        Ok(false) | Err(VfsError::NotFound { .. }) => {
                            return Err(ReversePreflightError::Refused {
                                item_index,
                                reason: ReverseRefusal::Stale,
                            });
                        }
                        Err(error) => {
                            return Err(ReversePreflightError::Failed { item_index, error });
                        }
                    }
                }
                match provider.undo_backup_exists(target.path(), backup.tag()) {
                    Ok(true) => {}
                    Ok(false) | Err(VfsError::NotFound { .. }) => {
                        return Err(ReversePreflightError::Refused {
                            item_index,
                            reason: ReverseRefusal::BackupMissing,
                        });
                    }
                    Err(error) => {
                        return Err(ReversePreflightError::Failed { item_index, error });
                    }
                }
            }
            ReversePlanItem::RestoreTrashed { original, receipt } => {
                if original.provider() != provider_identity {
                    return Err(ReversePreflightError::Refused {
                        item_index,
                        reason: ReverseRefusal::ProviderIdentityMismatch,
                    });
                }
                let os_path = match provider.to_os_path(original.path()) {
                    Ok(path) => path,
                    Err(VfsError::Unsupported { .. }) => {
                        return Err(ReversePreflightError::Refused {
                            item_index,
                            reason: ReverseRefusal::Unsupported,
                        });
                    }
                    Err(error) => {
                        return Err(ReversePreflightError::Failed { item_index, error });
                    }
                };
                if os_path != receipt.original_path() {
                    return Err(ReversePreflightError::Refused {
                        item_index,
                        reason: ReverseRefusal::Stale,
                    });
                }
                match provider.metadata(original.path()) {
                    Ok(_) => {
                        return Err(ReversePreflightError::Refused {
                            item_index,
                            reason: ReverseRefusal::DestinationOccupied,
                        });
                    }
                    Err(VfsError::NotFound { .. }) => {}
                    Err(error) => {
                        return Err(ReversePreflightError::Failed { item_index, error });
                    }
                }
                let Some(trash) = trash else {
                    return Err(ReversePreflightError::Refused {
                        item_index,
                        reason: ReverseRefusal::Unsupported,
                    });
                };
                if let Err(error) = trash.validate_restore(receipt) {
                    if let Some(reason) = trash_refusal(&error) {
                        return Err(ReversePreflightError::Refused { item_index, reason });
                    }
                    return Err(ReversePreflightError::TrashFailed { item_index, error });
                }
            }
            ReversePlanItem::RestoreCrossVolumeMove {
                from,
                to,
                proof,
                backup,
                ..
            } => {
                if from.provider() != provider_identity
                    || to.provider() != provider_identity
                    || backup.as_ref().is_some_and(|b| b.destination() != to)
                {
                    return Err(ReversePreflightError::Refused {
                        item_index,
                        reason: ReverseRefusal::ProviderIdentityMismatch,
                    });
                }
                match provider.mutation_proof_matches(to.path(), proof) {
                    Ok(true) => {}
                    Ok(false) => {
                        return Err(ReversePreflightError::Refused {
                            item_index,
                            reason: ReverseRefusal::Stale,
                        });
                    }
                    Err(VfsError::NotFound { .. }) => {
                        return Err(ReversePreflightError::Refused {
                            item_index,
                            reason: ReverseRefusal::Missing,
                        });
                    }
                    Err(error) => {
                        return Err(ReversePreflightError::Failed { item_index, error });
                    }
                }
                match provider.metadata_no_follow(from.path()) {
                    Ok(_) => {
                        return Err(ReversePreflightError::Refused {
                            item_index,
                            reason: ReverseRefusal::DestinationOccupied,
                        });
                    }
                    Err(VfsError::NotFound { .. }) => {}
                    Err(error) => {
                        return Err(ReversePreflightError::Failed { item_index, error });
                    }
                }
                if let Some(backup) = backup {
                    match provider.undo_backup_exists(to.path(), backup.tag()) {
                        Ok(true) => {}
                        Ok(false) | Err(VfsError::NotFound { .. }) => {
                            return Err(ReversePreflightError::Refused {
                                item_index,
                                reason: ReverseRefusal::BackupMissing,
                            });
                        }
                        Err(error) => {
                            return Err(ReversePreflightError::Failed { item_index, error });
                        }
                    }
                }
                virtual_paths.insert(to.path().clone(), None);
            }
        }
    }
    Ok(())
}

/// Execute one Created inverse through the provider's atomic proof guard.
///
/// There is intentionally no separate proof check followed by `delete`: the
/// provider compares and quarantines the same entry at its mutation boundary.
pub fn execute_reverse_item(
    item: &ReversePlanItem,
    provider_identity: &ProviderIdentity,
    provider: &dyn VfsProvider,
    mode: ReverseExecutionMode,
) -> ReverseItemOutcome {
    execute_reverse_item_impl(item, provider_identity, provider, None, mode)
}

/// Execute one reverse item with the platform trash port available.
pub fn execute_reverse_item_with_trash(
    item: &ReversePlanItem,
    provider_identity: &ProviderIdentity,
    provider: &dyn VfsProvider,
    trash: &dyn Trash,
    mode: ReverseExecutionMode,
) -> ReverseItemOutcome {
    execute_reverse_item_impl(item, provider_identity, provider, Some(trash), mode)
}

fn execute_reverse_item_impl(
    item: &ReversePlanItem,
    provider_identity: &ProviderIdentity,
    provider: &dyn VfsProvider,
    trash: Option<&dyn Trash>,
    mode: ReverseExecutionMode,
) -> ReverseItemOutcome {
    match item {
        ReversePlanItem::CreateDirectory { target } => {
            crate::redo::create_directory(target, provider_identity, provider)
        }
        ReversePlanItem::RemoveLink { target, guard } => {
            if target.provider() != provider_identity {
                return ReverseItemOutcome::Refused(ReverseRefusal::ProviderIdentityMismatch);
            }
            match provider.remove_link_guarded(target.path(), guard) {
                Ok(()) => ReverseItemOutcome::Removed,
                Err(VfsError::NotFound { .. })
                    if mode == ReverseExecutionMode::RecoveredCheckpointed =>
                {
                    ReverseItemOutcome::AlreadyRemoved
                }
                Err(e) => ReverseItemOutcome::Failed(e),
            }
        }
        ReversePlanItem::RemoveCreated { target, proof, tag } => {
            if target.provider() != provider_identity {
                return ReverseItemOutcome::Refused(ReverseRefusal::ProviderIdentityMismatch);
            }
            match provider.delete_if_proof_matches(target.path(), DeleteMode::Single, proof, tag) {
                Ok(GuardedDeleteOutcome::Deleted) => ReverseItemOutcome::Removed,
                Ok(GuardedDeleteOutcome::Stale) => {
                    ReverseItemOutcome::Refused(ReverseRefusal::Stale)
                }
                Err(VfsError::NotFound { .. })
                    if mode == ReverseExecutionMode::RecoveredCheckpointed =>
                {
                    ReverseItemOutcome::AlreadyRemoved
                }
                Err(VfsError::NotFound { .. }) => {
                    ReverseItemOutcome::Refused(ReverseRefusal::Missing)
                }
                Err(VfsError::DirectoryNotEmpty { .. }) => {
                    ReverseItemOutcome::Refused(ReverseRefusal::DirectoryNotEmpty)
                }
                Err(error) => ReverseItemOutcome::Failed(error),
            }
        }
        ReversePlanItem::Relocate {
            source,
            destination,
            identity,
            guard_tag,
        } => {
            if source.provider() != provider_identity
                || destination.provider() != provider_identity
                || source.provider() != destination.provider()
            {
                return ReverseItemOutcome::Refused(ReverseRefusal::ProviderIdentityMismatch);
            }
            match provider.relocate_if_identity_matches(
                source.path(),
                destination.path(),
                identity.as_str(),
                guard_tag,
            ) {
                Ok(GuardedRelocationOutcome::Relocated) => ReverseItemOutcome::Relocated,
                Ok(GuardedRelocationOutcome::Stale) => {
                    ReverseItemOutcome::Refused(ReverseRefusal::Stale)
                }
                Err(VfsError::AlreadyExists { .. }) => {
                    ReverseItemOutcome::Refused(ReverseRefusal::DestinationOccupied)
                }
                Err(VfsError::NotFound { .. })
                    if mode == ReverseExecutionMode::RecoveredCheckpointed =>
                {
                    ReverseItemOutcome::AlreadyRelocated
                }
                Err(VfsError::NotFound { .. }) => {
                    ReverseItemOutcome::Refused(ReverseRefusal::Missing)
                }
                Err(error) => ReverseItemOutcome::Failed(error),
            }
        }
        ReversePlanItem::RestoreReplaced {
            target,
            backup,
            proof,
            rollback_tag,
            result_relocated_first,
        } => {
            if target.provider() != provider_identity || backup.destination() != target {
                return ReverseItemOutcome::Refused(ReverseRefusal::ProviderIdentityMismatch);
            }
            if *result_relocated_first {
                match provider.undo_backup_exists(target.path(), backup.tag()) {
                    Ok(false) if mode == ReverseExecutionMode::RecoveredCheckpointed => {
                        return ReverseItemOutcome::AlreadyRestored;
                    }
                    Ok(false) => {
                        return ReverseItemOutcome::Refused(ReverseRefusal::BackupMissing);
                    }
                    Err(error) => return ReverseItemOutcome::Failed(error),
                    Ok(true) => {}
                }
                return match provider.restore_undo_backup(target.path(), backup.tag()) {
                    Ok(()) => ReverseItemOutcome::ReplacementRestored,
                    Err(VfsError::AlreadyExists { .. }) => {
                        ReverseItemOutcome::Refused(ReverseRefusal::DestinationOccupied)
                    }
                    Err(VfsError::NotFound { .. }) => {
                        ReverseItemOutcome::Refused(ReverseRefusal::BackupMissing)
                    }
                    Err(error) => ReverseItemOutcome::Failed(error),
                };
            }
            match provider.restore_backup_if_proof_matches(
                target.path(),
                backup.tag(),
                proof,
                rollback_tag,
            ) {
                Ok(GuardedBackupRestoreOutcome::Restored) => {
                    ReverseItemOutcome::ReplacementRestored
                }
                Ok(GuardedBackupRestoreOutcome::Stale) => {
                    ReverseItemOutcome::Refused(ReverseRefusal::Stale)
                }
                Ok(GuardedBackupRestoreOutcome::BackupMissing)
                    if mode == ReverseExecutionMode::RecoveredCheckpointed =>
                {
                    ReverseItemOutcome::AlreadyRestored
                }
                Ok(GuardedBackupRestoreOutcome::BackupMissing) => {
                    ReverseItemOutcome::Refused(ReverseRefusal::BackupMissing)
                }
                Err(error) => ReverseItemOutcome::Failed(error),
            }
        }
        ReversePlanItem::RestoreTrashed { original, receipt } => {
            if original.provider() != provider_identity {
                return ReverseItemOutcome::Refused(ReverseRefusal::ProviderIdentityMismatch);
            }
            if mode == ReverseExecutionMode::RecoveredCheckpointed {
                return ReverseItemOutcome::AlreadyTrashRestored;
            }
            let Some(trash) = trash else {
                return ReverseItemOutcome::Refused(ReverseRefusal::Unsupported);
            };
            match provider.to_os_path(original.path()) {
                Ok(path) if path == receipt.original_path() => {}
                Ok(_) => return ReverseItemOutcome::Refused(ReverseRefusal::Stale),
                Err(VfsError::Unsupported { .. }) => {
                    return ReverseItemOutcome::Refused(ReverseRefusal::Unsupported);
                }
                Err(error) => return ReverseItemOutcome::Failed(error),
            }
            match trash.restore(receipt) {
                Ok(()) => ReverseItemOutcome::TrashRestored,
                Err(error) => match trash_refusal(&error) {
                    Some(reason) => ReverseItemOutcome::Refused(reason),
                    None => ReverseItemOutcome::TrashFailed(error),
                },
            }
        }
        ReversePlanItem::RestoreCrossVolumeMove {
            from,
            to,
            proof,
            tag,
            backup,
            rollback_tag,
        } => execute_restore_cross_volume_move(
            from,
            to,
            proof,
            tag,
            backup.as_ref(),
            rollback_tag.as_ref(),
            provider_identity,
            provider,
            mode,
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn execute_restore_cross_volume_move(
    from: &EffectPath,
    to: &EffectPath,
    proof: &MutationProof,
    tag: &UndoBackupTag,
    backup: Option<&BackupOwnership>,
    rollback_tag: Option<&UndoBackupTag>,
    provider_identity: &ProviderIdentity,
    provider: &dyn VfsProvider,
    mode: ReverseExecutionMode,
) -> ReverseItemOutcome {
    if from.provider() != provider_identity
        || to.provider() != provider_identity
        || backup.is_some_and(|b| b.destination() != to)
    {
        return ReverseItemOutcome::Refused(ReverseRefusal::ProviderIdentityMismatch);
    }
    match provider.mutation_proof_matches(to.path(), proof) {
        Ok(true) => {}
        Ok(false) => return ReverseItemOutcome::Refused(ReverseRefusal::Stale),
        Err(VfsError::NotFound { .. }) => {
            if mode == ReverseExecutionMode::RecoveredCheckpointed
                && provider.metadata_no_follow(from.path()).is_ok()
            {
                return ReverseItemOutcome::AlreadyRelocated;
            }
            return ReverseItemOutcome::Refused(ReverseRefusal::Missing);
        }
        Err(error) => return ReverseItemOutcome::Failed(error),
    }
    let meta = match provider.metadata_no_follow(to.path()) {
        Ok(meta) => meta,
        Err(VfsError::NotFound { .. }) => {
            return ReverseItemOutcome::Refused(ReverseRefusal::Missing)
        }
        Err(error) => return ReverseItemOutcome::Failed(error),
    };
    if meta.file_type != FileType::File {
        return ReverseItemOutcome::Refused(ReverseRefusal::Unsupported);
    }

    let mut reader = match provider.read(to.path()) {
        Ok(reader) => reader,
        Err(VfsError::NotFound { .. }) => {
            return ReverseItemOutcome::Refused(ReverseRefusal::Missing)
        }
        Err(error) => return ReverseItemOutcome::Failed(error),
    };
    let mut writer = match provider.write(
        from.path(),
        WriteOptions {
            staging_tag: None,
            require_proof: false,
            no_replace: true,
            direct_new_file: false,
        },
    ) {
        Ok(writer) => writer,
        Err(VfsError::AlreadyExists { .. }) => {
            return ReverseItemOutcome::Refused(ReverseRefusal::DestinationOccupied);
        }
        Err(error) => return ReverseItemOutcome::Failed(error),
    };
    let mut buf = [0_u8; 64 * 1024];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if let Err(error) = writer.write(&buf[..n]) {
                    return ReverseItemOutcome::Failed(error);
                }
            }
            Err(error) => return ReverseItemOutcome::Failed(error),
        }
    }
    drop(reader);
    if let Err(error) = writer.finish() {
        return match error {
            VfsError::AlreadyExists { .. } => {
                ReverseItemOutcome::Refused(ReverseRefusal::DestinationOccupied)
            }
            other => ReverseItemOutcome::Failed(other),
        };
    }
    if let Some(mtime) = meta.mtime {
        let _ = provider.set_attributes(
            from.path(),
            &SetAttributesRequest {
                mtime: Some(mtime),
                ..SetAttributesRequest::default()
            },
        );
    }

    if let Some(backup) = backup {
        let Some(rollback_tag) = rollback_tag else {
            return ReverseItemOutcome::Refused(ReverseRefusal::Unsupported);
        };
        match provider.restore_backup_if_proof_matches(to.path(), backup.tag(), proof, rollback_tag)
        {
            Ok(GuardedBackupRestoreOutcome::Restored) => ReverseItemOutcome::ReplacementRestored,
            Ok(GuardedBackupRestoreOutcome::Stale) => {
                ReverseItemOutcome::Refused(ReverseRefusal::Stale)
            }
            Ok(GuardedBackupRestoreOutcome::BackupMissing) => {
                ReverseItemOutcome::Refused(ReverseRefusal::BackupMissing)
            }
            Err(error) => ReverseItemOutcome::Failed(error),
        }
    } else {
        match provider.delete_if_proof_matches(to.path(), DeleteMode::Single, proof, tag) {
            Ok(GuardedDeleteOutcome::Deleted) => ReverseItemOutcome::Relocated,
            Ok(GuardedDeleteOutcome::Stale) => ReverseItemOutcome::Refused(ReverseRefusal::Stale),
            Err(VfsError::NotFound { .. }) => ReverseItemOutcome::Refused(ReverseRefusal::Missing),
            Err(error) => ReverseItemOutcome::Failed(error),
        }
    }
}

fn trash_refusal(error: &TrashRestoreError) -> Option<ReverseRefusal> {
    match error {
        TrashRestoreError::Collision { .. } => Some(ReverseRefusal::DestinationOccupied),
        TrashRestoreError::MissingOrSpent { .. } => Some(ReverseRefusal::Missing),
        TrashRestoreError::Ambiguous { .. } => Some(ReverseRefusal::Stale),
        TrashRestoreError::UnsupportedReceipt { .. }
        | TrashRestoreError::CrossVolume { .. }
        | TrashRestoreError::OriginalVolumeUnavailable { .. }
        | TrashRestoreError::Unsupported { .. }
        | TrashRestoreError::Refused { .. } => Some(ReverseRefusal::Unsupported),
        TrashRestoreError::Io { .. } => None,
    }
}
