//! Captured transfer preflight. Provider work owns its inputs and never borrows
//! a workspace, queue, listing lock, or frontend state.
use super::Workspace;
use crate::{CoreError, Result};
use helm_api::{
    ChosenScope, ChosenSource, TransferDraft, TransferInterpretation as Interpretation,
    TransferOperation, TransferRefusal as Refusal, TransferValidation,
};
use helm_vfs::{FileType, MountedProvider, TargetKind, VPath, VfsError, VfsName, VfsProvider};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc,
};

static NEXT_CAPTURE: AtomicU64 = AtomicU64::new(1);
const MAX_PATH_BYTES: usize = 1024;

struct Source {
    path: VPath,
    directory: bool,
    symlink: bool,
    size: u64,
}

struct Capture {
    draft: TransferDraft,
    scope: ChosenScope,
    sources: Vec<Source>,
    routing_revision: u64,
}

#[derive(Default)]
pub(super) struct TransferState {
    // Exactly one retained selection; replacing/releasing it drops its paths
    // once any already-running read completes. There is no persistent cache.
    capture: Option<Arc<Capture>>,
    gate: Arc<AtomicBool>,
    revision: u64,
}

struct Permit(Arc<AtomicBool>);
impl Drop for Permit {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Capture under a workspace lock, perform after releasing it, then finish
/// under the lock. At most one probe per workspace can own provider work.
pub struct PreparedTransferValidation {
    capture: Option<Arc<Capture>>,
    mounts: MountedProvider,
    result: TransferValidation,
    revision: u64,
    permit: Option<Permit>,
}

pub struct TransferValidationOutcome {
    capture: Option<Arc<Capture>>,
    result: TransferValidation,
    revision: u64,
}

impl Workspace {
    pub fn prepare_transfer(&mut self, operation: TransferOperation) -> Result<TransferDraft> {
        let routing_revision = self.mounts.routing_revision();
        let scope = self.capture_chosen_scope()?;
        let file = self.column(scope.pane).active().file()?;
        let sources = match &scope.source {
            ChosenSource::Directory { .. } => {
                let ids = file.selection().iter().copied().collect::<Vec<_>>();
                file.session()
                    .resolve_captured_chosen_rows(&scope.source, &ids, file.cursor())?
                    .into_iter()
                    .map(|(name, row)| {
                        let mut path = file.path().clone();
                        path.push(name);
                        Source {
                            path,
                            directory: row.is_dir,
                            symlink: row.is_symlink,
                            size: row.size,
                        }
                    })
                    .collect::<Vec<_>>()
            }
            ChosenSource::Find { hit, .. } => {
                let (_, session) = self
                    .active_find_view()
                    .ok_or(CoreError::ContextScopeStale)?;
                let hit = session
                    .hit_at(*hit as usize)
                    .ok_or(CoreError::ContextScopeStale)?;
                vec![Source {
                    path: hit.path,
                    directory: hit.is_dir,
                    symlink: hit.is_symlink,
                    size: hit.size,
                }]
            }
        };
        if sources.is_empty() {
            return Err(CoreError::NothingChosen);
        }
        let destination = self.other_pane_path()?;
        if destination.display().len() > MAX_PATH_BYTES
            || destination
                .segments()
                .iter()
                .any(|s| s.as_os_str().to_str().is_none())
        {
            return Err(CoreError::InvalidArguments {
                id: "transfer.prepare".into(),
                message: "The inactive folder cannot be represented as editable text".into(),
            });
        }
        let total_bytes = sources.iter().try_fold(0_u64, |total, source| {
            (!source.directory && !source.symlink)
                .then_some(source.size)
                .and_then(|size| total.checked_add(size))
        });
        if self.capture_chosen_scope()? != scope
            || self.mounts.routing_revision() != routing_revision
        {
            return Err(CoreError::ContextScopeStale);
        }
        let draft = TransferDraft {
            capture: NEXT_CAPTURE.fetch_add(1, Ordering::Relaxed),
            operation,
            count: sources.len() as u64,
            total_bytes,
            destination: destination.display(),
        };
        self.transfer.capture = Some(Arc::new(Capture {
            draft: draft.clone(),
            scope,
            sources,
            routing_revision,
        }));
        self.transfer.revision = self.transfer.revision.wrapping_add(1);
        Ok(draft)
    }

    pub fn release_transfer(&mut self, capture: u64) {
        if self
            .transfer
            .capture
            .as_ref()
            .is_some_and(|c| c.draft.capture == capture)
        {
            self.transfer.capture = None;
            self.transfer.revision = self.transfer.revision.wrapping_add(1);
        }
    }

    fn transfer_current(&self, capture: &Capture) -> bool {
        self.transfer
            .capture
            .as_ref()
            .is_some_and(|c| c.draft.capture == capture.draft.capture)
            && self.mounts.routing_revision() == capture.routing_revision
            && self
                .capture_chosen_scope()
                .is_ok_and(|scope| scope == capture.scope)
    }

    pub fn prepare_transfer_validation(
        &mut self,
        capture: u64,
        destination: String,
    ) -> PreparedTransferValidation {
        self.transfer.revision = self.transfer.revision.wrapping_add(1);
        let mut result = TransferValidation {
            capture,
            destination,
            interpretation: None,
            resolved_destination: None,
            refusal: None,
        };
        let owned = self
            .transfer
            .capture
            .as_ref()
            .filter(|c| c.draft.capture == capture && self.transfer_current(c))
            .cloned();
        let permit = if result.destination.len() > MAX_PATH_BYTES
            || result.destination.chars().any(char::is_control)
        {
            result.refusal = Some(Refusal::InvalidPath);
            // Do not echo unbounded malicious input in a response.
            result.destination.clear();
            None
        } else if owned.is_none() {
            result.refusal = Some(Refusal::StaleCapture);
            None
        } else if self
            .transfer
            .gate
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            Some(Permit(self.transfer.gate.clone()))
        } else {
            result.refusal = Some(Refusal::Busy);
            None
        };
        PreparedTransferValidation {
            capture: owned,
            mounts: self.mounts.share(),
            result,
            revision: self.transfer.revision,
            permit,
        }
    }

    pub fn finish_transfer_validation(
        &mut self,
        mut outcome: TransferValidationOutcome,
    ) -> TransferValidation {
        if outcome
            .capture
            .as_ref()
            .is_some_and(|c| !self.transfer_current(c))
            || outcome.revision != self.transfer.revision
        {
            outcome.result.refusal = Some(Refusal::StaleCapture);
        }
        outcome.result
    }

    /// Finish a fresh, off-lock confirmation probe. The retained raw paths and
    /// chosen/mount fences are checked under the same lock as one submission.
    pub fn finish_transfer_confirmation(
        &mut self,
        outcome: TransferValidationOutcome,
        interpretation: Interpretation,
    ) -> Result<helm_api::TransferConfirmation> {
        let capture = outcome.capture.clone();
        let mut validation = self.finish_transfer_validation(outcome);
        if validation.refusal.is_none() && validation.interpretation != Some(interpretation) {
            validation.refusal = Some(Refusal::InterpretationChanged);
        }
        let mut result = helm_api::TransferConfirmation {
            validation,
            job: None,
        };
        if result.validation.refusal.is_some() {
            return Ok(result);
        }
        let capture = capture.ok_or(CoreError::ContextScopeStale)?;
        let destination = parse_destination(&result.validation.destination)
            .map_err(|_| CoreError::ContextScopeStale)?
            .0;
        let mut sources = capture
            .sources
            .iter()
            .map(|s| s.path.clone())
            .collect::<Vec<_>>();
        sources.sort_by(|a, b| a.segments().cmp(b.segments()));
        let request = match (capture.draft.operation, interpretation) {
            (TransferOperation::Copy, Interpretation::Directory) => helm_ops::JobRequest::Copy {
                sources,
                destination,
            },
            (TransferOperation::Move, Interpretation::Directory) => helm_ops::JobRequest::Move {
                sources,
                destination,
            },
            (operation, Interpretation::ExactPath) => {
                let source = sources.into_iter().next().ok_or(CoreError::NothingChosen)?;
                match operation {
                    TransferOperation::Copy => helm_ops::JobRequest::CopyTo {
                        source,
                        target: destination,
                    },
                    TransferOperation::Move => helm_ops::JobRequest::MoveTo {
                        source,
                        target: destination,
                    },
                }
            }
        };
        let reconciliation = self.plan_operation_capture(&request);
        let engine = self.engine().ok_or(CoreError::NoEngine)?.clone();
        if !self.transfer_current(&capture) {
            result.validation.refusal = Some(Refusal::StaleCapture);
            return Ok(result);
        }
        let job = engine
            .submit_deferred(
                helm_ops::JobSpec::new(request, helm_api::ConflictPolicy::Ask)
                    .with_error_policy(helm_api::ErrorPolicy::Ask),
            )
            .map_err(crate::dispatch::from_ops)?;
        self.record_operation_capture(job, reconciliation);
        self.release_transfer(capture.draft.capture);
        result.job = Some(job);
        Ok(result)
    }
}

impl PreparedTransferValidation {
    /// Admission is acquired before a frontend schedules any blocking work.
    pub fn requires_provider_work(&self) -> bool {
        self.permit.is_some()
    }
    /// Read-only provider/native work. Dropping an unperformed preparation also
    /// returns its permit; cancelling a UI does not admit another blocked syscall.
    pub fn perform(mut self) -> TransferValidationOutcome {
        if self.result.refusal.is_none() {
            if let Some(capture) = &self.capture {
                if self.mounts.routing_revision() != capture.routing_revision {
                    self.result.refusal = Some(Refusal::StaleCapture);
                } else if let Err(reason) = validate(&self.mounts, capture, &mut self.result) {
                    self.result.refusal = Some(reason);
                }
            }
        }
        drop(self.permit.take());
        TransferValidationOutcome {
            capture: self.capture,
            result: self.result,
            revision: self.revision,
        }
    }
}

pub(super) fn parse_destination(text: &str) -> std::result::Result<(VPath, bool), Refusal> {
    if text.is_empty() || text.len() > MAX_PATH_BYTES || text.chars().any(char::is_control) {
        return Err(Refusal::InvalidPath);
    }
    let trailing = text.ends_with('/') || (cfg!(windows) && text.ends_with('\\'));
    let (base, value) = if cfg!(windows) && text.as_bytes().get(1) == Some(&b':') {
        if !text.as_bytes()[0].is_ascii_alphabetic()
            || !text.get(2..).is_some_and(|s| s.starts_with(['/', '\\']))
        {
            return Err(Refusal::InvalidPath);
        }
        (
            vec![VfsName::from(text[..1].to_ascii_uppercase())],
            text[3..].to_owned(),
        )
    } else if text.starts_with('/') {
        (Vec::new(), text.trim_start_matches('/').to_owned())
    } else {
        return Err(Refusal::InvalidPath);
    };
    super::folder_navigation::normalize_folder_components(base, value)
        .map(|path| (path, trailing))
        .map_err(|_| Refusal::InvalidPath)
}

fn parent(path: &VPath) -> Option<VPath> {
    path.segments()
        .split_last()
        .map(|(_, prefix)| VPath::from_segments(prefix.to_vec()))
}

fn metadata(
    provider: &dyn VfsProvider,
    path: &VPath,
) -> std::result::Result<Option<helm_vfs::Metadata>, Refusal> {
    match provider.metadata(path) {
        Ok(value) => Ok(Some(value)),
        Err(VfsError::NotFound { .. }) => Ok(None),
        Err(_) => Err(Refusal::Unavailable),
    }
}

fn directory(metadata: Option<&helm_vfs::Metadata>) -> std::result::Result<(), Refusal> {
    match metadata.map(|m| m.file_type) {
        Some(FileType::Dir) => Ok(()),
        Some(FileType::Symlink { .. }) => Err(Refusal::UnsupportedDirectoryAlias),
        Some(_) => Err(Refusal::NotDirectory),
        None => Err(Refusal::MissingDirectory),
    }
}

fn validate(
    mounts: &MountedProvider,
    capture: &Capture,
    result: &mut TransferValidation,
) -> std::result::Result<(), Refusal> {
    let (destination, trailing) = parse_destination(&result.destination)?;
    let (destination_provider, destination_relative) = mounts
        .resolve(&destination)
        .map_err(|_| Refusal::Unavailable)?;
    // A selected provider validates its own native geometry; Unsupported denotes
    // a virtual namespace, whose names must not acquire host-only restrictions.
    match destination_provider.project_os_path(&destination_relative) {
        Ok(_) | Err(VfsError::Unsupported { .. }) => {}
        Err(_) => return Err(Refusal::InvalidPath),
    }
    let dest_meta = metadata(destination_provider.as_ref(), &destination_relative)?;
    if dest_meta
        .as_ref()
        .is_some_and(|m| matches!(m.file_type, FileType::Symlink { target: None }))
    {
        return Err(Refusal::UnsupportedDirectoryAlias);
    }
    let directory_intent = capture.sources.len() > 1
        || trailing
        || dest_meta.as_ref().is_some_and(|m| {
            m.is_dir()
                || matches!(
                    m.file_type,
                    FileType::Symlink {
                        target: Some(TargetKind::Dir)
                    }
                )
        });
    let interpretation = if directory_intent {
        Interpretation::Directory
    } else {
        Interpretation::ExactPath
    };
    result.interpretation = Some(interpretation);
    result.resolved_destination = Some(destination.display());
    let receiving = if directory_intent {
        directory(dest_meta.as_ref())?;
        destination.clone()
    } else {
        parent(&destination).ok_or(Refusal::InvalidPath)?
    };
    let (receiving_provider, receiving_relative) = mounts
        .resolve(&receiving)
        .map_err(|_| Refusal::Unavailable)?;
    let mut folders = HashMap::new();
    let receiving_native = folder_evidence(&receiving_provider, &receiving_relative, &mut folders)?;
    let capabilities = receiving_provider
        .capabilities_at(&receiving_relative)
        .map_err(|_| Refusal::Unavailable)?;
    let mut source_capabilities = HashMap::new();
    let mut namespaces = HashMap::new();
    for source in &capture.sources {
        let mut target = destination.clone();
        if directory_intent {
            target.push(
                source
                    .path
                    .segments()
                    .last()
                    .ok_or(Refusal::UnsupportedSource)?
                    .clone(),
            );
        }
        let (target_provider, target_relative) =
            mounts.resolve(&target).map_err(|_| Refusal::Unavailable)?;
        match target_provider.project_os_path(&target_relative) {
            Ok(_) | Err(VfsError::Unsupported { .. }) => {}
            Err(_) => return Err(Refusal::InvalidPath),
        }
        let (source_provider, source_relative) = mounts
            .resolve(&source.path)
            .map_err(|_| Refusal::Unavailable)?;
        let source_parent = parent(&source_relative).ok_or(Refusal::UnsupportedSource)?;
        let provider_key = Arc::as_ptr(&source_provider) as *const () as usize;
        let source_caps = match source_capabilities.get(&provider_key) {
            Some(caps) => *caps,
            None => {
                let caps = source_provider
                    .capabilities_at(&source_parent)
                    .map_err(|_| Refusal::Unavailable)?;
                source_capabilities.insert(provider_key, caps);
                caps
            }
        };
        let direct_rename = capture.draft.operation == TransferOperation::Move
            && Arc::ptr_eq(&source_provider, &target_provider)
            && source_caps.rename
            && capabilities.rename;
        if !direct_rename {
            if !source_caps.read
                || (capture.draft.operation == TransferOperation::Move && !source_caps.delete)
            {
                return Err(Refusal::UnsupportedSource);
            }
            if !capabilities.write || (source.directory && !capabilities.mkdir) {
                return Err(Refusal::ReadOnly);
            }
        }
        let source_parent_native = folder_evidence(&source_provider, &source_parent, &mut folders)?;
        let same_provider = Arc::ptr_eq(&source_provider, &target_provider);
        let same_namespace = same_provider
            || provider_namespace(&source_provider, &mut namespaces)
                .zip(provider_namespace(&target_provider, &mut namespaces))
                .is_some_and(|(source, target)| source == target);
        if source.directory
            && !same_namespace
            && (source_parent_native.is_none() || receiving_native.is_none())
        {
            // Distinct handles and missing/differing keys do not prove disjoint
            // storage. There is no remote canonical-path proof in this trait.
            return Err(Refusal::IdentityUnavailable);
        }
        if same_namespace {
            let insensitive = source_provider.case_insensitive_names(&source_relative);
            let prefix = path_prefix(&source_relative, &target_relative, insensitive);
            if prefix && source_relative.segments().len() == target_relative.segments().len() {
                return Err(Refusal::SameSource);
            }
            if prefix && source.directory {
                return Err(Refusal::Descendant);
            }
            if same_provider && capture.sources.len() == 1 {
                let source_meta = metadata(source_provider.as_ref(), &source_relative)?
                    .ok_or(Refusal::UnsupportedSource)?;
                if matches!(
                    source_meta.file_type,
                    FileType::Symlink {
                        target: Some(TargetKind::Dir)
                    }
                ) {
                    return Err(Refusal::UnsupportedSource);
                }
                let target_meta = metadata(target_provider.as_ref(), &target_relative)?;
                if source_meta.object_identity.is_some()
                    && target_meta
                        .as_ref()
                        .is_some_and(|m| m.object_identity == source_meta.object_identity)
                {
                    return Err(Refusal::SameSource);
                }
            }
        }
        if let (Some(mut source_native), Some(mut target_native)) =
            (source_parent_native, receiving_native.clone())
        {
            source_native.push(
                source
                    .path
                    .segments()
                    .last()
                    .ok_or(Refusal::UnsupportedSource)?
                    .as_os_str(),
            );
            target_native.push(
                target_relative
                    .segments()
                    .last()
                    .ok_or(Refusal::InvalidPath)?
                    .as_os_str(),
            );
            // A single link/file can alias an existing exact target. For a
            // marked directory selection, shared canonical parents plus raw
            // native leaves prove containment without N source stats per edit.
            if capture.sources.len() == 1 {
                source_native = std::fs::canonicalize(source_native)
                    .map_err(|_| Refusal::IdentityUnavailable)?;
                match std::fs::canonicalize(&target_native) {
                    Ok(path) => target_native = path,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(_) => return Err(Refusal::IdentityUnavailable),
                }
            }
            if source_native == target_native {
                return Err(Refusal::SameSource);
            }
            if source.directory && target_native.starts_with(source_native) {
                return Err(Refusal::Descendant);
            }
        }
    }
    Ok(())
}

fn path_prefix(source: &VPath, target: &VPath, insensitive: bool) -> bool {
    source.segments().len() <= target.segments().len()
        && source
            .segments()
            .iter()
            .zip(target.segments())
            .all(|(a, b)| {
                a == b
                    || (insensitive
                        && a.as_os_str()
                            .to_str()
                            .zip(b.as_os_str().to_str())
                            .is_some_and(|(a, b)| a.eq_ignore_ascii_case(b)))
            })
}

type FolderEvidence = HashMap<(usize, VPath), Option<PathBuf>>;

fn provider_namespace(
    provider: &Arc<dyn VfsProvider + Send + Sync>,
    cache: &mut HashMap<usize, Option<String>>,
) -> Option<String> {
    let key = Arc::as_ptr(provider) as *const () as usize;
    cache
        .entry(key)
        .or_insert_with(|| provider.stable_undo_identity())
        .clone()
}

fn folder_evidence(
    provider: &Arc<dyn VfsProvider + Send + Sync>,
    path: &VPath,
    cache: &mut FolderEvidence,
) -> std::result::Result<Option<PathBuf>, Refusal> {
    let key = (Arc::as_ptr(provider) as *const () as usize, path.clone());
    if let Some(cached) = cache.get(&key) {
        return Ok(cached.clone());
    }
    directory(metadata(provider.as_ref(), path)?.as_ref())?;
    let native = match provider.project_os_path(path) {
        Ok(native) => {
            Some(std::fs::canonicalize(native).map_err(|_| Refusal::IdentityUnavailable)?)
        }
        Err(VfsError::Unsupported { .. }) => {
            // A virtual provider has no canonical-path API. Reject observable
            // link ancestors rather than claiming their spelling proves safety.
            let mut ancestor = parent(path);
            while let Some(path) = ancestor {
                directory(metadata(provider.as_ref(), &path)?.as_ref())?;
                ancestor = parent(&path);
            }
            None
        }
        Err(_) => return Err(Refusal::InvalidPath),
    };
    cache.insert(key, native.clone());
    Ok(native)
}
