//! Turn a finished observation into exact, independently queued operations.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        Arc,
    },
};

use helm_api::{
    ConflictPolicy, SyncAction as Action, SyncClassification as Class, SyncEntryKind as Kind,
    SyncPlanPreview, SyncStartArgs, SyncStatus,
};
use helm_ops::{Engine, JobRequest, JobSpec};
use helm_vfs::{Metadata, MountedProvider, ObjectIdentity, ProviderKind, VPath, VfsError};
use serde::Serialize;

use super::scan::{append, parents, Observation, Root, Row, State};
use crate::diff::hash_contents;

pub(super) fn selected(row: &Row, options: &SyncStartArgs, state: &State) -> Action {
    if !row.visible || row.key.is_empty() {
        return Action::Skip;
    }
    if let Some(&action) = state.overrides.get(&row.view.relative_path) {
        return action;
    }
    match row.view.classification {
        Class::LeftOnly | Class::LeftNewer => Action::CopyLeftToRight,
        Class::RightNewer | Class::MetadataDiffers | Class::ContentDiffers
            if options.asymmetric =>
        {
            Action::CopyLeftToRight
        }
        Class::RightNewer | Class::RightOnly if !options.asymmetric => Action::CopyRightToLeft,
        Class::RightOnly
            if row.view.kinds[1] == Some(Kind::File)
                || (options.subdirs && options.filter.is_none()) =>
        {
            Action::DeleteRight
        }
        _ => Action::Skip,
    }
}

pub(super) fn validate_override(
    row: &Row,
    options: &SyncStartArgs,
    action: Action,
) -> Result<(), String> {
    let [left, right] = row.view.kinds;
    let selectable = row.visible
        && !row.key.is_empty()
        && !matches!(
            row.view.classification,
            Class::Unreadable | Class::TypeConflict
        );
    let valid = match action {
        Action::Automatic | Action::Skip => true,
        Action::CopyLeftToRight => {
            selectable && left.is_some() && right.is_none_or(|right| Some(right) == left)
        }
        Action::CopyRightToLeft => {
            selectable && right.is_some() && left.is_none_or(|left| Some(left) == right)
        }
        Action::DeleteRight => {
            selectable
                && options.asymmetric
                && left.is_none()
                && (right == Some(Kind::File) || options.subdirs && right == Some(Kind::Directory))
        }
    };
    valid
        .then_some(())
        .ok_or_else(|| "That action is unsafe for the selected row".into())
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Change {
    Mkdir {
        side: usize,
        path: String,
    },
    Copy {
        from: usize,
        source: String,
        target: String,
        overwrite: bool,
    },
    Delete {
        path: String,
        directory: bool,
    },
}

struct Step {
    change: Change,
    facts: [Option<Metadata>; 2],
    contents: [Option<blake3::Hash>; 2],
    identities: [Option<ObjectIdentity>; 2],
}

pub(super) struct Plan {
    steps: Vec<Step>,
    pub preview: SyncPlanPreview,
    root_identities: [Option<ObjectIdentity>; 2],
}

fn row_at<'a>(state: &'a State, key: &str) -> Option<&'a Row> {
    state
        .rows
        .binary_search_by(|row| row.key.as_str().cmp(key))
        .ok()
        .map(|index| &state.rows[index])
}

fn get(row: &Row, side: usize) -> Option<&Observation> {
    row.entries[side].as_ref()
}

fn metadata(row: &Row, side: usize) -> Option<Metadata> {
    get(row, side).and_then(|item| item.metadata.clone())
}

/// Retain actual observed spelling on both sides of a case-folded match.
fn target_path(state: &State, row: &Row, from: usize) -> Result<String, String> {
    let to = 1 - from;
    let mut missing_names = Vec::new();
    for key in parents(&row.key).take_while(|key| !key.is_empty()) {
        let ancestor = row_at(state, key).ok_or("Missing directory observation")?;
        if let Some(target) = get(ancestor, to) {
            let mut path = target.path.clone();
            for name in missing_names.into_iter().rev() {
                path.push('/');
                path.push_str(name);
            }
            return Ok(path);
        }
        let source = get(ancestor, from).ok_or("Missing source observation")?;
        let (_, name) = source.path.rsplit_once('/').unwrap_or(("", &source.path));
        missing_names.push(name);
    }
    missing_names.reverse();
    Ok(missing_names.join("/"))
}

fn protected_parents(state: &State, options: &SyncStartArgs) -> BTreeSet<String> {
    let mut protected = BTreeSet::new();
    for row in state.rows.iter() {
        if row.entries[1].is_some() && selected(row, options, state) != Action::DeleteRight {
            protected.extend(parents(&row.key).skip(1).map(str::to_owned));
        }
    }
    protected
}

fn copy_steps(
    row: &Row,
    from: usize,
    state: &State,
    dirs: &mut BTreeMap<(usize, String), Step>,
) -> Result<Option<Step>, String> {
    let to = 1 - from;
    let source = get(row, from).ok_or("Missing source observation")?;
    for key in parents(&row.key).take_while(|key| !key.is_empty()) {
        let ancestor = row_at(state, key).ok_or("Missing enclosing directory observation")?;
        if ancestor.view.kinds[from] != Some(Kind::Directory) {
            continue;
        }
        if get(ancestor, to).is_none() {
            if state.overrides.get(&ancestor.view.relative_path) == Some(&Action::Skip) {
                return Err(format!(
                    "Copy requires the skipped directory {}",
                    ancestor.view.relative_path
                ));
            }
            let path = target_path(state, ancestor, from)?;
            dirs.entry((to, path.clone())).or_insert(Step {
                change: Change::Mkdir { side: to, path },
                facts: [None, None],
                contents: [None, None],
                identities: [None, None],
            });
        }
    }
    if row.view.kinds[from] != Some(Kind::File) {
        return Ok(None);
    }
    let target = target_path(state, row, from)?;
    let facts = [metadata(row, from), metadata(row, to)];
    Ok(Some(Step {
        change: Change::Copy {
            from,
            source: source.path.clone(),
            target,
            overwrite: facts[1].is_some(),
        },
        facts,
        contents: [None, None],
        identities: [None, None],
    }))
}

pub(super) fn seal(
    state: &State,
    roots: &[Root; 2],
    options: &SyncStartArgs,
    mounts: &MountedProvider,
    cancel: &AtomicBool,
) -> Result<Plan, String> {
    let deletions_blocked =
        options.asymmetric && (state.status != SyncStatus::Ready || state.unreadable > 0);
    let mut preview = SyncPlanPreview {
        plan_digest: String::new(),
        copy_count: 0,
        overwrite_count: 0,
        delete_count: 0,
        create_directories: 0,
        known_bytes: 0,
        skipped_unreadable: state.unreadable,
        deletions_blocked,
        blocked_reason: deletions_blocked
            .then(|| "Right-side deletions require a complete, readable scan".into()),
    };
    let mut digest = blake3::Hasher::new();
    digest.update(b"helm-directory-sync-v1");
    let mut settings = options.clone();
    settings.left = None;
    settings.right = None;
    hash_record(
        &mut digest,
        &(
            roots.each_ref().map(|root| root.absolute.display()),
            &settings,
            state.status,
            &state.overrides,
        ),
    )?;
    let mut dirs = BTreeMap::new();
    let mut copies = Vec::new();
    let mut deletes = Vec::new();
    let protected = if deletions_blocked || !options.asymmetric {
        BTreeSet::new()
    } else {
        protected_parents(state, options)
    };
    for row in state.rows.iter() {
        if state.status != SyncStatus::Cancelled && cancel.load(Relaxed) {
            return Err("Synchronization cancelled".into());
        }
        hash_record(
            &mut digest,
            &(
                &row.key,
                &row.view,
                row.entries.each_ref().map(observation_binding),
            ),
        )?;
        if state.status != SyncStatus::Ready {
            continue;
        }
        match selected(row, options, state) {
            Action::CopyLeftToRight | Action::CopyRightToLeft => {
                let from = usize::from(selected(row, options, state) == Action::CopyRightToLeft);
                if let Some(step) = copy_steps(row, from, state, &mut dirs)? {
                    copies.push(step);
                }
            }
            Action::DeleteRight if !deletions_blocked => {
                let directory = row.view.kinds[1] == Some(Kind::Directory);
                if directory && protected.contains(&row.key) {
                    if state.overrides.contains_key(&row.view.relative_path) {
                        return Err(format!(
                            "Deleting {} would include skipped descendants",
                            row.view.relative_path
                        ));
                    }
                    continue;
                }
                if let Some(target) = &row.entries[1] {
                    deletes.push(Step {
                        change: Change::Delete {
                            path: target.path.clone(),
                            directory,
                        },
                        facts: [metadata(row, 1), None],
                        contents: [None, None],
                        identities: [None, None],
                    });
                }
            }
            _ => {}
        }
    }
    deletes.reverse(); // Descendants sort after their parent.
    let mut steps: Vec<_> = dirs.into_values().chain(copies).chain(deletes).collect();
    let root_identities = if steps.is_empty() {
        [None, None]
    } else {
        check_roots(roots, &state.root_metadata, mounts)?;
        [
            observe_identity(&roots[0], "")?,
            observe_identity(&roots[1], "")?,
        ]
    };
    hash_record(
        &mut digest,
        &root_identities.map(|identity| identity.map(|id| id.0)),
    )?;
    for step in &mut steps {
        hash_record(&mut digest, &step.change)?;
        match &step.change {
            Change::Mkdir { side, path } => {
                check_destination(&roots[*side], path, None, true)?;
                preview.create_directories += 1;
            }
            Change::Copy {
                from,
                source,
                target,
                overwrite,
            } => {
                let [source_root, target_root] = [&roots[*from], &roots[1 - *from]];
                if !source_root.provider.capabilities().read {
                    return Err("The source provider cannot read files".into());
                }
                check_destination(target_root, target, step.facts[1].as_ref(), false)?;
                let from_meta = step.facts[0].as_ref().ok_or("Missing source metadata")?;
                step.identities[0] = observe_identity(source_root, source)?;
                let source_hash = hash_file(source_root, source, from_meta, cancel)?;
                digest.update(source_hash.as_bytes());
                step.contents[0] = Some(source_hash);
                if let Some(to_meta) = &step.facts[1] {
                    step.identities[1] = observe_identity(target_root, target)?;
                    if step.identities[0].is_some()
                        && step.identities[0] == step.identities[1]
                        && (Arc::ptr_eq(&source_root.provider, &target_root.provider)
                            || source_root.provider.kind() == ProviderKind::Local
                                && target_root.provider.kind() == ProviderKind::Local)
                    {
                        return Err("A copy source and target refer to the same file".into());
                    }
                    let target_hash = hash_file(target_root, target, to_meta, cancel)?;
                    digest.update(target_hash.as_bytes());
                    step.contents[1] = Some(target_hash);
                }
                preview.known_bytes = preview
                    .known_bytes
                    .checked_add(from_meta.size)
                    .ok_or("Known byte total is too large")?;
                if *overwrite {
                    preview.overwrite_count += 1;
                } else {
                    preview.copy_count += 1;
                }
            }
            Change::Delete { path, directory } => {
                let root = &roots[1];
                if !root.provider.capabilities().delete {
                    return Err("The right provider does not support deletion".into());
                }
                let expected = step.facts[0].as_ref().ok_or("Missing deletion metadata")?;
                check_node(root, path, Some(expected))?;
                step.identities[0] = observe_identity(root, path)?;
                if *directory && step.identities[0].is_none() {
                    return Err(
                        "The provider cannot confirm the identity of a directory to delete".into(),
                    );
                }
                if !directory {
                    let hash = hash_file(root, path, expected, cancel)?;
                    digest.update(hash.as_bytes());
                    step.contents[0] = Some(hash);
                }
                preview.delete_count += 1;
            }
        }
        hash_record(
            &mut digest,
            &step.identities.map(|identity| identity.map(|id| id.0)),
        )?;
    }
    preview.plan_digest = format!("blake3:{}", digest.finalize().to_hex());
    Ok(Plan {
        steps,
        preview,
        root_identities,
    })
}

fn observation_binding(entry: &Option<Observation>) -> Option<impl Serialize + '_> {
    entry.as_ref().map(|item| {
        (
            &item.path,
            item.metadata
                .as_ref()
                .and_then(|m| m.object_identity)
                .map(|id| id.0),
            item.content.map(|hash| *hash.as_bytes()),
            &item.issue,
        )
    })
}

fn hash_record(digest: &mut blake3::Hasher, evidence: &impl Serialize) -> Result<(), String> {
    let record = serde_json::to_vec(evidence).map_err(|err| err.to_string())?;
    digest.update(&(record.len() as u64).to_le_bytes());
    digest.update(&record);
    Ok(())
}

fn checks_match(actual: &Metadata, expected: &Metadata) -> bool {
    actual.file_type == expected.file_type
        && actual.size == expected.size
        && actual.mtime == expected.mtime
        && expected
            .object_identity
            .is_none_or(|id| actual.object_identity == Some(id))
}

fn check_roots(
    roots: &[Root; 2],
    expected: &[Option<Metadata>; 2],
    mounts: &MountedProvider,
) -> Result<(), String> {
    for (root, expected) in roots.iter().zip(expected) {
        let (provider, relative) = mounts
            .resolve(&root.absolute)
            .map_err(|err| err.to_string())?;
        if !Arc::ptr_eq(&root.provider, &provider)
            || root.relative != relative
            || mounts.has_nested_mounts(&root.absolute)
        {
            return Err("A root or nested provider mount changed; compare again".into());
        }
        if !provider.capabilities().metadata_no_follow {
            return Err(
                "Both providers must support checking paths without following links".into(),
            );
        }
        check_node(
            root,
            "",
            Some(expected.as_ref().ok_or("Missing root metadata")?),
        )?;
    }
    let [left, right] = roots;
    let fold = roots
        .iter()
        .any(|root| root.provider.case_insensitive_names(&root.relative));
    let overlaps = |a: &VPath, b: &VPath| {
        let a = a.display();
        let b = b.display();
        let (a, b) = if fold {
            (a.to_lowercase(), b.to_lowercase())
        } else {
            (a, b)
        };
        a == b
            || a.strip_prefix(b.trim_end_matches('/'))
                .is_some_and(|tail| tail.starts_with('/'))
            || b.strip_prefix(a.trim_end_matches('/'))
                .is_some_and(|tail| tail.starts_with('/'))
    };
    if overlaps(&left.absolute, &right.absolute)
        || (Arc::ptr_eq(&left.provider, &right.provider)
            && overlaps(&left.relative, &right.relative))
    {
        return Err("Synchronization roots overlap".into());
    }
    if roots
        .iter()
        .all(|root| root.provider.kind() == ProviderKind::Local)
    {
        let native = |root: &Root| {
            let path = root
                .provider
                .to_os_path(&root.relative)
                .map_err(|error| error.to_string())?;
            let canonical = std::fs::canonicalize(path).map_err(|error| error.to_string())?;
            VPath::from_os_path(&canonical).map_err(|error| error.to_string())
        };
        if overlaps(&native(left)?, &native(right)?) {
            return Err("Synchronization roots overlap on disk".into());
        }
    }
    if expected[0]
        .as_ref()
        .and_then(|meta| meta.object_identity)
        .is_some()
        && expected[0].as_ref().and_then(|meta| meta.object_identity)
            == expected[1].as_ref().and_then(|meta| meta.object_identity)
    {
        return Err("Synchronization roots refer to the same directory".into());
    }
    Ok(())
}

/// Validate every ancestor without following links. Absent ancestors are
/// accepted only for a new destination that the plan will create.
fn check_node(root: &Root, relative: &str, expected: Option<&Metadata>) -> Result<(), String> {
    let path = root.path(relative);
    let segments = path.segments();
    for end in 0..segments.len() {
        let parent = VPath::from_segments(segments[..end].to_vec());
        match root.provider.metadata_no_follow(&parent) {
            Ok(meta) if meta.is_dir() => {}
            Err(VfsError::NotFound { .. })
                if expected.is_none() && end > root.relative.segments().len() =>
            {
                return Ok(())
            }
            Ok(_) => return Err(format!("Unsafe enclosing path {parent}")),
            Err(error) => return Err(error.to_string()),
        }
    }
    match (root.provider.metadata_no_follow(&path), expected) {
        (Ok(actual), Some(expected)) if !actual.is_symlink() && checks_match(&actual, expected) => {
            Ok(())
        }
        (Err(VfsError::NotFound { .. }), None) => Ok(()),
        _ => Err(format!(
            "Filesystem evidence changed at {path}; compare again"
        )),
    }
}

fn check_destination(
    root: &Root,
    path: &str,
    expected: Option<&Metadata>,
    directory: bool,
) -> Result<(), String> {
    let caps = root.provider.capabilities();
    if (directory && !caps.mkdir) || (!directory && (!caps.write || !caps.atomic_publish)) {
        return Err("The destination provider cannot safely publish the approved action".into());
    }
    match root.provider.project_os_path(&root.path(path)) {
        Ok(_) | Err(VfsError::Unsupported { .. }) => check_node(root, path, expected),
        Err(error) => Err(error.to_string()),
    }
}

fn observe_identity(root: &Root, path: &str) -> Result<Option<ObjectIdentity>, String> {
    match root.provider.observe_identity(&root.path(path)) {
        Ok(identity) => Ok(identity),
        Err(VfsError::Unsupported { .. }) => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

fn hash_file(
    root: &Root,
    relative: &str,
    expected: &Metadata,
    cancel: &AtomicBool,
) -> Result<blake3::Hash, String> {
    check_node(root, relative, Some(expected))?;
    let path = root.path(relative);
    let (hash, size) = hash_contents(
        &*root.provider,
        &path,
        expected.size,
        cancel,
        &AtomicU64::new(0),
    )?;
    if size != expected.size {
        return Err(format!("File size changed at {path}; compare again"));
    }
    check_node(root, relative, Some(expected))?;
    Ok(hash)
}

impl Step {
    fn check_before_queue(&self, roots: &[Root; 2], cancel: &AtomicBool) -> Result<(), String> {
        match &self.change {
            Change::Mkdir { side, path } => check_node(&roots[*side], path, None),
            Change::Copy {
                from,
                source,
                target,
                ..
            } => {
                self.check_file(0, &roots[*from], source, cancel)?;
                if self.facts[1].is_some() {
                    self.check_file(1, &roots[1 - *from], target, cancel)?;
                } else {
                    check_node(&roots[1 - *from], target, None)?;
                }
                Ok(())
            }
            Change::Delete {
                path,
                directory: false,
            } => self.check_file(0, &roots[1], path, cancel),
            Change::Delete {
                path,
                directory: true,
            } => {
                // Approved child removals change the directory metadata. Confirm
                // it is still the same directory and queue only a nonrecursive delete.
                let root = &roots[1];
                let actual = root
                    .provider
                    .metadata_no_follow(&root.path(path))
                    .map_err(|error| error.to_string())?;
                let identity = observe_identity(root, path)?;
                if !actual.is_dir() || identity.is_none() || identity != self.identities[0] {
                    return Err(format!("Deletion target {path} changed after review"));
                }
                check_node(root, path, Some(&actual))
            }
        }
    }

    fn check_file(
        &self,
        slot: usize,
        root: &Root,
        path: &str,
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        let expected = self.facts[slot].as_ref().ok_or("Missing file evidence")?;
        let current = hash_file(root, path, expected, cancel)?;
        if self.contents[slot] != Some(current)
            || observe_identity(root, path)? != self.identities[slot]
        {
            return Err(format!("File contents changed at {path}; compare again"));
        }
        Ok(())
    }
}

impl Plan {
    pub fn execute(
        self,
        roots: &[Root; 2],
        engine: &Engine,
        mounts: &MountedProvider,
        route_revision: u64,
        cancel: &AtomicBool,
        mut progress: impl FnMut(Option<helm_api::JobId>),
    ) -> Result<(), String> {
        for step in self.steps {
            if cancel.load(Relaxed) {
                return Err("Synchronization cancelled".into());
            }
            for (root, expected) in roots.iter().zip(self.root_identities) {
                if observe_identity(root, "")? != expected {
                    return Err("A compared root changed after review".into());
                }
            }
            step.check_before_queue(roots, cancel)?;
            if mounts.routing_revision() != route_revision {
                return Err("A provider mount changed after review".into());
            }
            let (request, conflict) = match step.change {
                Change::Mkdir { side, path } => (
                    JobRequest::Mkdir {
                        path: append(&roots[side].absolute, &path),
                    },
                    ConflictPolicy::Fail,
                ),
                Change::Copy {
                    from,
                    source,
                    target,
                    overwrite,
                } => (
                    JobRequest::CopyTo {
                        source: append(&roots[from].absolute, &source),
                        target: append(&roots[1 - from].absolute, &target),
                    },
                    if overwrite {
                        ConflictPolicy::Overwrite
                    } else {
                        ConflictPolicy::Fail
                    },
                ),
                Change::Delete { path, .. } => (
                    JobRequest::Delete {
                        targets: vec![append(&roots[1].absolute, &path)],
                        recursive: false,
                    },
                    ConflictPolicy::Fail,
                ),
            };
            let job = engine
                .submit_deferred(JobSpec::new(request, conflict))
                .map_err(|error| error.to_string())?;
            progress(Some(job));
            if !engine
                .wait(job)
                .is_some_and(helm_api::JobState::is_clean_success)
            {
                return Err(format!("Synchronization stopped at queued job {job}"));
            }
            progress(None);
        }
        Ok(())
    }
}
