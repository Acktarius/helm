//! Location model: browsable roots mapped from platform drive snapshots and
//! connected remotes (SFTP).
//!
//! Platform probes return [`helm_platform::drives::DriveEntry`] values; this
//! module owns the product-facing [`Location`] identity (stable id, label,
//! kind, absolute root) used by `locations.list` / `locations.open`. Connected
//! remotes use an opaque mount-table root (not an OS filesystem path) served
//! by a remote [`helm_vfs::VfsProvider`].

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
    /// In-app remote connection (SFTP, …) mounted on the workspace MountTable.
    Remote,
}

/// A browsable root suitable for VFS navigation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    /// Stable id derived from the normalized absolute root (OS) or connection
    /// identity (remote).
    pub id: String,
    /// Human-facing label (from the platform drive entry or connection).
    pub label: String,
    /// Coarse kind mapped from [`VolumeKind`] or [`LocationKind::Remote`].
    pub kind: LocationKind,
    /// Root path for the MountTable: absolute OS path for local providers, or
    /// an opaque absolute virtual path for connected remotes.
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

    /// Build a remote SFTP Location from connection identity.
    ///
    /// Id and mount root are deterministic for the same
    /// `user@host:port` + normalized remote start path.
    pub fn sftp(username: &str, host: &str, port: u16, remote_root: &str) -> Self {
        let remote_root = normalize_remote_root(remote_root);
        Self {
            id: sftp_location_id(username, host, port, &remote_root),
            label: format!("{username}@{host}:{port}"),
            kind: LocationKind::Remote,
            root: sftp_mount_root(username, host, port, &remote_root),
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

/// Deterministic Location id for an SFTP connection identity.
pub fn sftp_location_id(username: &str, host: &str, port: u16, remote_root: &str) -> String {
    let remote_root = normalize_remote_root(remote_root);
    format!("loc:sftp:{username}@{host}:{port}{remote_root}")
}

/// Opaque MountTable root for an SFTP Location (`/remote/sftp/...`).
pub fn sftp_mount_root(username: &str, host: &str, port: u16, remote_root: &str) -> PathBuf {
    let remote_root = normalize_remote_root(remote_root);
    let mut path = PathBuf::from("/remote/sftp");
    path.push(host);
    path.push(port.to_string());
    path.push(username);
    if remote_root != "/" {
        for seg in remote_root.trim_start_matches('/').split('/') {
            if !seg.is_empty() {
                path.push(seg);
            }
        }
    }
    path
}

fn normalize_remote_root(root: &str) -> String {
    if root.is_empty() {
        return "/".to_owned();
    }
    let trimmed = root.trim_end_matches('/');
    if trimmed.is_empty() {
        "/".to_owned()
    } else if trimmed.starts_with('/') {
        trimmed.to_owned()
    } else {
        format!("/{trimmed}")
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

    #[test]
    fn connected_sftp_is_remote_kind_with_stable_id() {
        let a = Location::sftp("helm", "127.0.0.1", 2222, "/");
        let b = Location::sftp("helm", "127.0.0.1", 2222, "");
        assert_eq!(a.kind, LocationKind::Remote);
        assert_eq!(a.id, b.id);
        assert_eq!(a.id, "loc:sftp:helm@127.0.0.1:2222/");
        assert_eq!(a.label, "helm@127.0.0.1:2222");
        assert_eq!(a.root, PathBuf::from("/remote/sftp/127.0.0.1/2222/helm"));
        let nested = Location::sftp("helm", "127.0.0.1", 2222, "/home/helm");
        assert_ne!(nested.id, a.id);
        assert!(nested.root.ends_with("home/helm"));
    }
}
