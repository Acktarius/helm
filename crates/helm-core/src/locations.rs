//! Location model: browsable OS roots mapped from platform drive snapshots.
//!
//! Platform probes return [`helm_platform::drives::DriveEntry`] values; this
//! module owns the product-facing [`Location`] identity (stable id, label,
//! kind, absolute root) used by `locations.list` / `locations.open`.

use std::path::{Path, PathBuf};

use helm_platform::drives::{DriveEntry, DriveSnapshot, VolumeKind};
use helm_vfs::VPath;

/// Coarse classification of a browsable location root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LocationKind {
    /// OS system volume (`/` on Unix, `%SystemDrive%` on Windows).
    System,
    /// Ordinary local mount or drive.
    Local,
    /// Network filesystem mount (NFS/CIFS/SMB, mapped/UNC, …).
    Network,
}

/// A browsable root suitable for local VFS navigation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    /// Stable id derived from the normalized absolute root.
    pub id: String,
    /// Human-facing label (from the platform drive entry).
    pub label: String,
    /// Coarse kind mapped from [`VolumeKind`].
    pub kind: LocationKind,
    /// Absolute filesystem root path for the local provider.
    pub root: PathBuf,
}

impl Location {
    /// Map one platform drive entry into a [`Location`].
    pub fn from_drive_entry(entry: &DriveEntry) -> Self {
        Self {
            id: location_id(&entry.root),
            label: entry.label.clone(),
            kind: location_kind(entry.kind),
            root: entry.root.clone(),
        }
    }
}

/// Map every successfully enumerated drive in `snapshot` to a [`Location`].
///
/// Enumeration errors are ignored here — successfully enumerated entries
/// still become locations (partial failure must not drop them).
pub fn locations_from_snapshot(snapshot: &DriveSnapshot) -> Vec<Location> {
    snapshot
        .entries
        .iter()
        .map(Location::from_drive_entry)
        .collect()
}

fn location_kind(kind: VolumeKind) -> LocationKind {
    match kind {
        VolumeKind::System => LocationKind::System,
        VolumeKind::Local => LocationKind::Local,
        VolumeKind::Network => LocationKind::Network,
    }
}

/// Deterministic id from a normalized absolute root.
///
/// Prefer the VFS-space display form (`VPath::from_os_path`) so the same
/// mount yields the same id across refreshes; fall back to a lossy OS
/// display when the path cannot map into `VPath` yet (e.g. some UNC shapes).
pub fn location_id(root: &Path) -> String {
    match VPath::from_os_path(root) {
        Ok(vp) => format!("loc:{}", vp.display()),
        Err(_) => format!("loc:{}", root.to_string_lossy()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use helm_platform::drives::DriveSnapshot;
    use helm_platform::PlatformError;
    use std::path::PathBuf;

    fn entry(root: &str, label: &str, kind: VolumeKind) -> DriveEntry {
        DriveEntry {
            root: PathBuf::from(root),
            label: label.to_owned(),
            kind,
        }
    }

    #[test]
    fn id_is_stable_across_refresh_for_the_same_root() {
        let first = DriveSnapshot {
            entries: vec![
                entry("/", "/", VolumeKind::System),
                entry("/mnt/nas", "nas", VolumeKind::Network),
            ],
            errors: Vec::new(),
        };
        let second = DriveSnapshot {
            entries: vec![
                entry("/", "/", VolumeKind::System),
                entry("/mnt/nas", "nas", VolumeKind::Network),
            ],
            errors: vec![PlatformError::DriveUnavailable {
                root: "/mnt/broken".into(),
                reason: "offline".into(),
            }],
        };

        let a = locations_from_snapshot(&first);
        let b = locations_from_snapshot(&second);
        let nas_a = a.iter().find(|l| l.root == Path::new("/mnt/nas")).unwrap();
        let nas_b = b.iter().find(|l| l.root == Path::new("/mnt/nas")).unwrap();
        assert_eq!(nas_a.id, nas_b.id);
        assert!(!nas_a.id.is_empty());
    }

    #[test]
    fn kind_reflects_volume_classification() {
        let snapshot = DriveSnapshot {
            entries: vec![
                entry("/", "/", VolumeKind::System),
                entry("/mnt/data", "data", VolumeKind::Local),
                entry("/mnt/nas", "nas", VolumeKind::Network),
            ],
            errors: Vec::new(),
        };
        let locs = locations_from_snapshot(&snapshot);
        assert_eq!(locs[0].kind, LocationKind::System);
        assert_eq!(locs[1].kind, LocationKind::Local);
        assert_eq!(locs[2].kind, LocationKind::Network);
        assert_eq!(locs[2].label, "nas");
    }

    #[test]
    fn partial_enumeration_errors_do_not_drop_successful_entries() {
        let snapshot = DriveSnapshot {
            entries: vec![entry("/", "/", VolumeKind::System)],
            errors: vec![PlatformError::DriveUnavailable {
                root: "Z:\\".into(),
                reason: "not ready".into(),
            }],
        };
        let locs = locations_from_snapshot(&snapshot);
        assert_eq!(locs.len(), 1);
        assert_eq!(locs[0].root, PathBuf::from("/"));
    }
}
