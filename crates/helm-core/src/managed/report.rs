use std::path::Path;

use chrono::{DateTime, Days, Utc};
use helm_api::{
    ManagedFolderReport, ManagedLeaseState, ManagedPin, ManagedRootReport, ManagedSize,
};
use helm_vfs::{FileType, ListOptions, TargetKind, VPath, VfsError, VfsProvider};

use super::config::{canonical_folder, Config, Documents, EffectiveRoot};
use super::lease::{self, Lease};

pub(super) const SIZE_BUDGET: usize = 10_000;

pub(super) fn scan_root(
    provider: &dyn VfsProvider,
    base: &VPath,
    root: &EffectiveRoot,
    documents: &Documents,
    config: &Config,
    now: DateTime<Utc>,
    budget: &mut usize,
) -> ManagedRootReport {
    let mut report = ManagedRootReport {
        id: root.id.clone(),
        mode: root.mode,
        path: root.path.as_ref().map(|path| path.display().to_string()),
        dormant: root.path.is_none(),
        folders: Vec::new(),
        reasons: Vec::new(),
    };
    let Some(path) = &root.path else {
        report
            .reasons
            .push("No folder is set for this managed location on this machine.".into());
        return report;
    };
    let entries = match provider.list(
        base,
        ListOptions {
            max_workers: Some(0),
        },
    ) {
        Ok(entries) => entries,
        Err(error) => {
            report
                .reasons
                .push(format!("Could not list this managed location: {error}"));
            return report;
        }
    };
    let mut folders = Vec::new();
    for entry in entries {
        match entry {
            Ok(entry)
                if matches!(
                    entry.metadata.file_type,
                    FileType::Dir
                        | FileType::Symlink {
                            target: None | Some(TargetKind::Dir)
                        }
                ) =>
            {
                folders.push(entry);
            }
            Ok(_) => {}
            Err(error) => report
                .reasons
                .push(format!("Could not read an entry: {error}")),
        }
    }
    folders.sort_unstable_by(|a, b| a.name.as_os_str().cmp(b.name.as_os_str()));
    for entry in folders {
        let path = path.join(entry.name.as_os_str());
        let mut relative = base.clone();
        relative.push(entry.name);
        let mut folder = blank(&path);
        if entry.metadata.is_symlink() {
            folder.state = ManagedLeaseState::Link;
            folder.reasons.push("Folder link was skipped.".into());
        } else {
            let inspection = Inspection {
                provider,
                documents,
                config,
                now,
            };
            inspection.inspect(&relative, &path, &mut folder, budget);
        }
        report.folders.push(folder);
    }
    report
}

pub(super) fn blank(path: &Path) -> ManagedFolderReport {
    ManagedFolderReport {
        path: path.display().to_string(),
        size: ManagedSize::Pending,
        kind: None,
        age_seconds: None,
        created: None,
        retain_until: None,
        producer: None,
        reason: None,
        state: ManagedLeaseState::Unclassified,
        pins: Vec::new(),
        reasons: Vec::new(),
    }
}

pub(super) struct Inspection<'a> {
    pub provider: &'a dyn VfsProvider,
    pub documents: &'a Documents,
    pub config: &'a Config,
    pub now: DateTime<Utc>,
}

impl Inspection<'_> {
    pub(super) fn inspect(
        &self,
        relative: &VPath,
        path: &Path,
        folder: &mut ManagedFolderReport,
        budget: &mut usize,
    ) {
        let Ok(metadata) = self.provider.metadata_no_follow(relative) else {
            folder.reasons.push("Could not inspect this folder.".into());
            return;
        };
        if !metadata.is_dir() {
            folder.state = ManagedLeaseState::Link;
            folder
                .reasons
                .push("Entry is no longer a folder reached without links.".into());
            return;
        }
        let real = self.provider.to_os_path(relative).is_ok();
        if real {
            folder.age_seconds = helm_platform::fs_no_follow::metadata(path)
                .ok()
                .filter(|(_, link)| !link)
                .and_then(|(metadata, _)| metadata.created().ok())
                .map(DateTime::<Utc>::from)
                .map(|created| self.age_seconds(created));
        }
        let same_volume = cfg!(unix) && real;
        let volume = metadata.object_identity.map(|id| id.0[0]);
        if let Some(size) = crate::usage::scanner::bounded_folder_bytes(
            self.provider,
            relative,
            budget,
            same_volume,
            volume,
        ) {
            folder.size = ManagedSize::Known { bytes: size };
        } else {
            folder
                .reasons
                .push("Size is pending because the scan did not finish.".into());
        }

        for pin in &self.documents.portable.pin {
            if pin.path == path {
                if pin.identity.is_none() || super::folder_identity(path) == pin.identity {
                    folder.pins.push(ManagedPin::User);
                    folder.reasons.push("Pinned in user settings.".into());
                } else {
                    folder
                        .reasons
                        .push("User pin refers to a different folder identity.".into());
                }
            }
        }
        let mut keep = relative.clone();
        keep.push(".keep".into());
        if self
            .provider
            .metadata_no_follow(&keep)
            .is_ok_and(|meta| matches!(meta.file_type, FileType::File))
        {
            folder.pins.push(ManagedPin::KeepFile);
            folder.reasons.push("Pinned by a .keep file.".into());
        }
        let mut lease_path = relative.clone();
        lease_path.push(lease::FILE_NAME.into());
        let result = match self
            .provider
            .read_bounded_no_follow(&lease_path, lease::MAX_BYTES)
        {
            Ok(bytes) => Lease::parse(&bytes),
            Err(VfsError::NotFound { .. }) => {
                folder.reasons.push("Folder has no lease.".into());
                return;
            }
            Err(error) => Err(lease::LeaseError::Read(error.to_string())),
        };
        let lease = match result {
            Ok(lease) => lease,
            Err(error) => {
                folder.state = ManagedLeaseState::Invalid;
                folder.reasons.push(error.to_string());
                return;
            }
        };
        folder.state = match &lease.path {
            None => {
                folder.reasons.push("unbound: written without a path; Helm cannot tell whether this folder was copied.".into());
                ManagedLeaseState::Unbound
            }
            Some(recorded) if path_matches(path, Path::new(recorded), real) => {
                ManagedLeaseState::Bound
            }
            Some(_) => {
                folder
                    .reasons
                    .push("path-mismatch: the lease names a different folder.".into());
                folder.state = ManagedLeaseState::PathMismatch;
                return;
            }
        };
        if lease.pin {
            folder.pins.push(ManagedPin::Producer);
            folder
                .reasons
                .push("Pinned by the producer in the folder note.".into());
        }
        folder.producer = Some(lease.producer);
        folder.reason = lease.reason;
        folder.created = Some(lease.created.to_rfc3339());
        folder.age_seconds = Some(self.age_seconds(lease.created));
        let Some(default) = self.config.kinds.get(&lease.kind) else {
            folder.state = ManagedLeaseState::Invalid;
            folder
                .reasons
                .push(format!("Unknown type {:?}.", lease.kind));
            return;
        };
        folder.kind = Some(lease.kind);
        folder.retain_until = match default {
            Some(days) => {
                let earliest = lease.created.checked_add_days(Days::new(u64::from(*days)));
                let latest = lease
                    .created
                    .checked_add_days(Days::new(u64::from(self.config.max_retain_days)));
                if let Some(earliest) = earliest {
                    let latest = latest.unwrap_or(DateTime::<Utc>::MAX_UTC);
                    let requested = lease.retain_until.unwrap_or(earliest);
                    let effective = requested.clamp(earliest, latest);
                    if requested != effective {
                        folder.reasons.push(
                            "Retention was clamped to the type default or policy limit.".into(),
                        );
                    }
                    if folder.pins.is_empty() {
                        Some(effective.to_rfc3339())
                    } else {
                        None
                    }
                } else {
                    folder
                        .reasons
                        .push("Retention date falls outside the supported range.".into());
                    None
                }
            }
            None => {
                folder
                    .reasons
                    .push("This type has no age-based expiry.".into());
                None
            }
        };
    }

    fn age_seconds(&self, created: DateTime<Utc>) -> u64 {
        u64::try_from((self.now - created).num_seconds()).unwrap_or_default()
    }
}

fn path_matches(actual: &Path, recorded: &Path, real: bool) -> bool {
    if actual == recorded {
        return true;
    }
    real && canonical_folder(recorded, actual, "path").is_ok_and(|canonical| canonical == actual)
}
