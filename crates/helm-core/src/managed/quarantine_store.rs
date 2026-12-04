use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use helm_api::ManagedPlanIdentity;
use helm_platform::folder_identity::FolderIdentity;
use rand::TryRng as _;
use serde::{Deserialize, Serialize};

use super::capture_folder_identity;
use super::plan_file::plan_identity;

pub(super) const QUARANTINE_DIRECTORY: &str = ".helm-quarantine";
const OWNER: &str = "location.json";

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Receipt {
    pub schema: String,
    pub root: String,
    pub plan_id: String,
    pub original: PathBuf,
    pub destination: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staging: Option<PathBuf>,
    pub identity: ManagedPlanIdentity,
    pub quarantined_at: String,
    pub bytes: u64,
}

pub(super) struct Location {
    pub date: PathBuf,
    pub date_identity: FolderIdentity,
    root: PathBuf,
    root_identity: FolderIdentity,
    base_identity: FolderIdentity,
}

impl Location {
    pub fn open(root: &Path, time: DateTime<Utc>) -> io::Result<Self> {
        let root_identity = plain_identity(root)?;
        let base = root.join(QUARANTINE_DIRECTORY);
        if matches!(fs::symlink_metadata(&base), Err(error) if error.kind() == io::ErrorKind::NotFound)
        {
            let stage = tempfile::Builder::new()
                .prefix(".helm-new-quarantine-")
                .tempdir_in(root)?;
            write_new_json(&stage.path().join(OWNER), &plan_identity(&root_identity))?;
            #[cfg(windows)]
            helm_platform::file_attrs::set_windows_attrs(
                stage.path(),
                helm_platform::file_attrs::WindowsAttrsPatch {
                    hidden: Some(true),
                    ..Default::default()
                },
            )?;
            if plain_identity(root)? != root_identity {
                return Err(io::Error::other("The managed location changed identity."));
            }
            match helm_platform::rename_no_replace(stage.path(), &base) {
                Ok(()) => {
                    let _ = stage.keep();
                    sync_directory(root)?;
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        let base_identity = plain_identity(&base)?;
        let owner =
            helm_platform::fs_no_follow::open_regular_file(&base.join(OWNER)).map_err(|error| {
                io::Error::other(format!("Cannot verify the quarantine location. {error}"))
            })?;
        let owner: ManagedPlanIdentity = serde_json::from_reader(io::BufReader::new(owner))?;
        if owner != plan_identity(&root_identity)
            || base_identity.volume() != root_identity.volume()
        {
            return Err(io::Error::other(
                "The quarantine location belongs to a different folder.",
            ));
        }
        let date = base.join(time.format("%Y-%m-%d").to_string());
        match fs::create_dir(&date) {
            Ok(()) => sync_directory(&base)?,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
        let date_identity = plain_identity(&date)?;
        if date_identity.volume() != root_identity.volume() {
            return Err(io::Error::other(
                "The quarantine folder is on a different volume.",
            ));
        }
        let location = Self {
            date,
            date_identity,
            root: root.into(),
            root_identity,
            base_identity,
        };
        location.revalidate()?;
        Ok(location)
    }

    pub fn revalidate(&self) -> io::Result<()> {
        if plain_identity(&self.root)? == self.root_identity
            && plain_identity(&self.root.join(QUARANTINE_DIRECTORY))? == self.base_identity
            && plain_identity(&self.date)? == self.date_identity
        {
            Ok(())
        } else {
            Err(io::Error::other(
                "The quarantine location changed identity.",
            ))
        }
    }

    pub fn next_paths(&self, original: &Path) -> io::Result<(PathBuf, PathBuf, PathBuf, String)> {
        let source_name = original
            .file_name()
            .and_then(|part| part.to_str())
            .ok_or_else(|| {
                io::Error::other("The folder name cannot be represented in a receipt.")
            })?;
        let mut random = [0; 8];
        rand::rngs::SysRng
            .try_fill_bytes(&mut random)
            .map_err(|error| io::Error::other(error.to_string()))?;
        let suffix: String = source_name.chars().take(48).collect();
        let id = format!("{:016x}", u64::from_le_bytes(random));
        let name = format!("{id}-{suffix}");
        Ok((
            self.date.join(&name),
            self.date.join(format!("{name}.pending.json")),
            self.date.join(format!("{name}.receipt.json")),
            id,
        ))
    }
}

pub(super) fn plain_identity(path: &Path) -> io::Result<FolderIdentity> {
    let (meta, link) = helm_platform::fs_no_follow::metadata(path)?;
    if link || !meta.is_dir() {
        return Err(io::Error::other(format!(
            "{} is a link or is not a folder.",
            path.display()
        )));
    }
    capture_folder_identity(path).ok_or_else(|| {
        io::Error::other(format!(
            "Could not check the identity of {}.",
            path.display()
        ))
    })
}

pub(super) fn write_new_json(path: &Path, value: &impl Serialize) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer(&mut temporary, value)?;
    temporary.write_all(b"\n")?;
    temporary.as_file().sync_all()?;
    let temporary = temporary.into_temp_path();
    helm_platform::rename_no_replace(&temporary, path)?;
    sync_directory(parent)
}

pub(super) fn sync_directory(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    fs::File::open(path)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}
