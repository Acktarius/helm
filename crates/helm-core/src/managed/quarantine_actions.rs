use std::fs;
use std::io::{self, Read as _};
use std::path::{Component, Path, PathBuf};

use chrono::{DateTime, NaiveDate, Utc};
use helm_api::{ManagedRestoreCommand, ManagedRestoreReport};
use helm_platform::folder_identity::FolderIdentity;

use super::config::{Config, Documents};
use super::plan::contains_path;
use super::plan_file::{canonicalize, current_platform, plan_identity, walk_before_move};
use super::quarantine_store::{
    plain_identity, sync_directory, Location, Receipt, QUARANTINE_DIRECTORY,
};
use super::{ManagedError, ManagedStore};

pub(super) const RECEIPT_EXTENSION: &str = ".receipt.json";
pub(super) const PENDING_EXTENSION: &str = ".pending.json";
const RECEIPT_LIMIT: usize = 1024 * 1024;

impl ManagedStore {
    /// Return the exact quarantined folder to its original path without replacing an entry.
    pub fn restore(
        &self,
        command: &ManagedRestoreCommand,
    ) -> Result<ManagedRestoreReport, ManagedError> {
        let _settings = self.lock_writer()?;
        let (documents, _, _) = Documents::read(&self.dir)?;
        let config = documents.validate(&self.dir)?;
        let config_dir = canonicalize(&self.dir).map_err(|error| {
            ManagedError::io(&self.dir, "resolve configuration directory", error)
        })?;
        let recovery = super::quarantine_recovery::reconcile(&config, &config_dir, None);
        match restore_folder(&command.receipt, &config, &config_dir) {
            Ok(mut report) => {
                report.recovery = recovery;
                Ok(report)
            }
            Err(error) => Err(error.after_recovery(recovery)),
        }
    }
}

fn restore_folder(
    path: &Path,
    config: &Config,
    config_dir: &Path,
) -> Result<ManagedRestoreReport, ManagedError> {
    let candidate = RecordedFolder::open(path, config, config_dir)
        .map_err(|error| ManagedError::io(path, "verify quarantine receipt", error))?;
    let original = &candidate.receipt.original;
    let source = candidate
        .actionable_path()
        .map_err(|error| ManagedError::io(&candidate.path, "locate quarantined folder", error))?;
    if source.is_none()
        && plain_identity(original)
            .is_ok_and(|identity| plan_identity(&identity) == candidate.receipt.identity)
    {
        return Ok(candidate.finish_restore());
    }
    let source = source.ok_or_else(|| {
        ManagedError::Quarantine(format!(
            "There is no quarantined folder for receipt {}.",
            candidate.path.display()
        ))
    })?;
    if exists(original)
        .map_err(|error| ManagedError::io(original, "check restore destination", error))?
    {
        return Err(occupied(original));
    }
    let (identity, _) = candidate
        .check_folder(&source)
        .map_err(ManagedError::Quarantine)?;
    candidate.location.revalidate().map_err(|error| {
        ManagedError::io(
            &candidate.location.date,
            "verify quarantine location",
            error,
        )
    })?;
    let tag = format!("restore-{}", candidate.id);
    if let Err(error) = move_verified_folder(
        &source,
        original,
        &identity,
        &candidate.location.root_identity,
        &tag,
    ) {
        if error.kind() == io::ErrorKind::AlreadyExists {
            return Err(occupied(original));
        }
        return Err(ManagedError::Quarantine(format!(
                "Could not restore {}. Check the original path, {}, and recovery folder {}. The receipt remains at {}. {error}",
                original.display(),
                source.display(),
                candidate.location.date.join(format!(".helm-staging.relocation.{tag}")).display(),
                candidate.path.display(),
            )));
    }

    Ok(candidate.finish_restore())
}

fn occupied(path: &Path) -> ManagedError {
    ManagedError::Quarantine(format!(
        "The original path {} is occupied. The folder is still restorable from quarantine after that path is cleared.",
        path.display()
    ))
}

pub(super) struct RecordedFolder {
    pub path: PathBuf,
    pub location: Location,
    pub folder: PathBuf,
    pub id: String,
    pub receipt: Receipt,
    receipt_contents: Vec<u8>,
}

impl RecordedFolder {
    pub fn open(path: &Path, config: &Config, config_dir: &Path) -> io::Result<Self> {
        Self::open_receipt(path, config, config_dir, RECEIPT_EXTENSION)
    }

    pub fn open_pending(path: &Path, config: &Config, config_dir: &Path) -> io::Result<Self> {
        Self::open_receipt(path, config, config_dir, PENDING_EXTENSION)
    }

    fn open_receipt(
        path: &Path,
        config: &Config,
        config_dir: &Path,
        extension: &str,
    ) -> io::Result<Self> {
        if path
            .components()
            .any(|part| matches!(part, Component::ParentDir))
        {
            return Err(invalid_receipt("The receipt path contains '..'."));
        }
        let absolute = std::path::absolute(path)?;
        #[cfg(windows)]
        let absolute = dunce::simplified(&absolute).to_path_buf();
        let path = absolute;
        let invalid_layout =
            || invalid_receipt("The receipt is outside the expected quarantine layout.");
        let day = path.parent().ok_or_else(invalid_layout)?;
        let date = day
            .file_name()
            .and_then(|p| p.to_str())
            .ok_or_else(invalid_layout)?;
        let name = path
            .file_name()
            .and_then(|p| p.to_str())
            .and_then(|p| p.strip_suffix(extension))
            .ok_or_else(invalid_layout)?;
        let (id, suffix) = name.split_once('-').ok_or_else(invalid_layout)?;
        if !lower_hex(id, 16) || suffix.is_empty() || !valid_date(date) {
            return Err(invalid_layout());
        }
        let configured_root = config
            .roots
            .iter()
            .find(|root| {
                root.path.as_ref().is_some_and(|root| {
                    path.as_os_str()
                        == root
                            .join(QUARANTINE_DIRECTORY)
                            .join(date)
                            .join(format!("{name}{extension}"))
                            .as_os_str()
                })
            })
            .ok_or_else(invalid_layout)?;
        let root = configured_root.path.as_deref().ok_or_else(invalid_layout)?;
        let location = Location::existing(root, date)?;
        let receipt_contents = read_receipt(&path, &location)?;
        let receipt: Receipt = serde_json::from_slice(&receipt_contents)?;
        let folder = day.join(name);
        let date_matches = DateTime::parse_from_rfc3339(&receipt.quarantined_at)
            .is_ok_and(|at| at.with_timezone(&Utc).format("%Y-%m-%d").to_string() == date);
        let original_name = receipt
            .original
            .file_name()
            .and_then(|p| p.to_str())
            .ok_or_else(invalid_layout)?;
        if receipt.schema != "helm.quarantine/v1"
            || receipt.root != configured_root.id
            || !lower_hex(&receipt.plan_id, 64)
            || !date_matches
            || receipt.destination.as_os_str() != folder.as_os_str()
            || receipt.original.as_os_str() != root.join(original_name).as_os_str()
            || original_name.eq_ignore_ascii_case(QUARANTINE_DIRECTORY)
            || suffix != original_name.chars().take(48).collect::<String>()
            || receipt.staging.as_ref().is_some_and(|staging| {
                staging.as_os_str()
                    != root
                        .join(format!(".helm-staging.relocation.quarantine-{id}"))
                        .as_os_str()
            })
        {
            return Err(invalid_receipt(
                "The receipt fields disagree with the quarantine location.",
            ));
        }
        let platform = current_platform();
        if contains_path(&receipt.original, config_dir, platform)
            || contains_path(&location.date, config_dir, platform)
            || config
                .roots
                .iter()
                .filter_map(|root| root.path.as_deref())
                .any(|root| contains_path(&receipt.original, root, platform))
        {
            return Err(invalid_receipt(
                "The original path contains a configured managed location or Helm's configuration.",
            ));
        }
        if extension == RECEIPT_EXTENSION
            && (exists(&day.join(format!("{name}{PENDING_EXTENSION}")))?
                || receipt
                    .staging
                    .as_ref()
                    .map(|path| exists(path))
                    .transpose()?
                    .unwrap_or(false))
        {
            return Err(invalid_receipt(
                "A quarantine move is still pending. Keep the receipt and recovery folder.",
            ));
        }
        Ok(Self {
            id: id.into(),
            path,
            location,
            folder,
            receipt,
            receipt_contents,
        })
    }

    pub fn final_receipt(&self) -> PathBuf {
        let name = self
            .folder
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        self.location
            .date
            .join(format!("{name}{RECEIPT_EXTENSION}"))
    }

    pub fn publish_receipt(&self) -> io::Result<()> {
        self.location.revalidate()?;
        sync_directory(&self.location.date)?;
        helm_platform::quarantine_fs::finish_receipt(
            &self.path,
            &self.final_receipt(),
            &self.location.date_identity,
            &self.receipt_contents,
        )?;
        sync_directory(&self.location.date)
    }

    pub fn published_receipt(&self) -> Option<PathBuf> {
        let destination = self.final_receipt();
        if exists(&self.path).is_ok_and(|present| !present)
            && read_receipt(&destination, &self.location)
                .is_ok_and(|data| data == self.receipt_contents)
        {
            Some(destination)
        } else {
            None
        }
    }

    pub fn check_folder(&self, path: &Path) -> Result<(FolderIdentity, u64), String> {
        let identity = plain_identity(path).map_err(|error| error.to_string())?;
        if plan_identity(&identity) != self.receipt.identity {
            return Err(format!(
                "The folder at {} has changed identity.",
                path.display()
            ));
        }
        let walk = walk_before_move(path)?;
        if !walk.confinement_issues.is_empty() {
            return Err(walk.confinement_issues.join(" "));
        }
        self.location
            .revalidate()
            .map_err(|error| error.to_string())?;
        Ok((identity, walk.bytes))
    }

    pub fn purge_staging(&self) -> PathBuf {
        let stem = self
            .folder
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        self.location.date.join(format!(".helm-purging-{stem}"))
    }

    pub fn actionable_path(&self) -> io::Result<Option<PathBuf>> {
        self.location.revalidate()?;
        for action in ["restore", "purge", "return"] {
            let reserved = self
                .location
                .date
                .join(format!(".helm-staging.relocation.{action}-{}", self.id));
            if exists(&reserved)? {
                return Err(invalid_receipt(&format!(
                    "A move is still pending. Check {} and keep its receipt.",
                    reserved.display()
                )));
            }
        }
        let staged = self.purge_staging();
        match (exists(&self.folder)?, exists(&staged)?) {
            (true, false) => Ok(Some(self.folder.clone())),
            (false, true) => Ok(Some(staged)),
            (false, false) => Ok(None),
            (true, true) => Err(invalid_receipt(&format!(
                "Both the quarantine folder and {} exist. Keep both until you can verify the folder.",
                staged.display()
            ))),
        }
    }

    fn finish_restore(&self) -> ManagedRestoreReport {
        let original = &self.receipt.original;
        let parent = original.parent().unwrap_or(&self.location.date);
        let cleanup = sync_directory(parent).and_then(|()| self.remove_receipt());
        ManagedRestoreReport {
            restored: original.clone(),
            receipt_remaining: cleanup.as_ref().err().and_then(|_| {
                exists(&self.path)
                    .unwrap_or(true)
                    .then(|| self.path.clone())
            }),
            warning: cleanup.err().map(|error| {
                format!("The folder was restored. Could not finish receipt cleanup. {error}")
            }),
            recovery: Vec::new(),
        }
    }

    pub fn remove_receipt(&self) -> io::Result<()> {
        self.location.revalidate()?;
        sync_directory(&self.location.date)?;
        helm_platform::quarantine_fs::remove_receipt(
            &self.path,
            &self.location.date_identity,
            &self.receipt_contents,
        )?;
        sync_directory(&self.location.date)
    }
}

fn read_receipt(path: &Path, location: &Location) -> io::Result<Vec<u8>> {
    if !helm_platform::cleanup_walk::same_mount(&location.date, path)? {
        return Err(invalid_receipt(
            "The receipt is a link or is on another mount.",
        ));
    }
    let file = helm_platform::fs_no_follow::open_regular_file(path).map_err(io::Error::other)?;
    let mut contents = Vec::new();
    file.take((RECEIPT_LIMIT + 1) as u64)
        .read_to_end(&mut contents)?;
    if contents.len() > RECEIPT_LIMIT {
        return Err(invalid_receipt("The receipt is too large."));
    }
    location.revalidate()?;
    Ok(contents)
}

pub(super) fn valid_date(date: &str) -> bool {
    date.len() == 10
        && NaiveDate::parse_from_str(date, "%Y-%m-%d")
            .is_ok_and(|value| value.format("%Y-%m-%d").to_string() == date)
}

fn lower_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn invalid_receipt(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

pub(super) fn exists(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

pub(super) fn move_verified_folder(
    from: &Path,
    to: &Path,
    identity: &FolderIdentity,
    destination_parent: &FolderIdentity,
    _tag: &str,
) -> io::Result<()> {
    #[cfg(windows)]
    {
        let observed = helm_platform::fs_no_follow::entry_identity(from)?;
        helm_platform::rename_checked_directory(from, to, identity, destination_parent, observed[3])
    }
    #[cfg(any(all(target_os = "linux", target_env = "gnu"), target_os = "macos"))]
    {
        use helm_vfs::{
            GuardedRelocationOutcome, LocalProvider, MountedProvider, UndoBackupTag, VPath,
            VfsError, VfsProvider as _,
        };
        let from = VPath::from_os_path(from).map_err(io::Error::other)?;
        let to = VPath::from_os_path(to).map_err(io::Error::other)?;
        let identity = LocalProvider::native_directory_relocation_identity(identity)?;
        let tag = UndoBackupTag::new(_tag).map_err(io::Error::other)?;
        match MountedProvider::platform_local().relocate_checked_directory(
            &from,
            &to,
            &identity,
            destination_parent,
            &tag,
        ) {
            Ok(GuardedRelocationOutcome::Relocated) => Ok(()),
            Ok(GuardedRelocationOutcome::Stale) => Err(invalid_receipt(
                "The folder changed before it could be moved.",
            )),
            Err(error @ VfsError::AlreadyExists { .. }) => {
                Err(io::Error::new(io::ErrorKind::AlreadyExists, error))
            }
            Err(error) => Err(io::Error::other(error)),
        }
    }
    #[cfg(not(any(
        windows,
        all(target_os = "linux", target_env = "gnu"),
        target_os = "macos"
    )))]
    {
        let _ = (from, to, identity, destination_parent);
        Err(io::ErrorKind::Unsupported.into())
    }
}
