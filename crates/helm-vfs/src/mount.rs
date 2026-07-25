//! [`MountTable`]: resolves a [`VPath`] to a provider by longest mount-point prefix.

use std::sync::Arc;

use crate::error::{Result, VfsError};
use crate::local::LocalProvider;
use crate::provider::VfsProvider;
use crate::vpath::VPath;

/// A registered mount: the absolute [`VPath`] it is mounted at, plus the
/// provider serving everything under that path.
struct Mount {
    at: VPath,
    provider: Arc<dyn VfsProvider + Send + Sync>,
}

/// Maps `VPath` prefixes to the [`VfsProvider`] that serves them.
///
/// Providers are held behind `Arc` (not `Box`) because the engine and CLI
/// share the same mounted provider instances across threads (e.g. one
/// provider serving concurrent `list` calls) — `Arc` gives shared ownership
/// without requiring `MountTable` itself to be cloned.
///
/// Resolution picks the mount with the **longest matching prefix**, compared
/// segment-wise with exact [`crate::VfsName`] equality — `/mnt/zi` does not
/// match a mount at `/mnt/zip`. A mount at root (`/`) matches every path.
#[derive(Default)]
pub struct MountTable {
    mounts: Vec<Mount>,
}

impl MountTable {
    /// Create an empty mount table.
    pub fn new() -> Self {
        Self { mounts: Vec::new() }
    }

    /// Register `provider` to serve paths under `at`.
    ///
    /// If a later, longer-prefix mount is registered for an overlapping
    /// subtree, [`Self::resolve`] prefers the longer prefix regardless of
    /// registration order.
    pub fn mount(&mut self, at: VPath, provider: Arc<dyn VfsProvider + Send + Sync>) {
        self.mounts.push(Mount { at, provider });
    }

    /// Resolve `path` to the mount with the longest matching prefix, returning
    /// the provider and the path relative to the mount point (as an absolute
    /// `VPath`; the mount point itself resolves to `/`).
    ///
    /// Returns [`VfsError::NoMount`] — never panics — when no registered mount
    /// covers `path`.
    pub fn resolve(&self, path: &VPath) -> Result<(Arc<dyn VfsProvider + Send + Sync>, VPath)> {
        let path_segments = path.segments();

        let best = self
            .mounts
            .iter()
            .filter(|mount| is_segment_prefix(mount.at.segments(), path_segments))
            .max_by_key(|mount| mount.at.segments().len());

        match best {
            Some(mount) => {
                let relative = path_segments[mount.at.segments().len()..].to_vec();
                Ok((Arc::clone(&mount.provider), VPath::from_segments(relative)))
            }
            None => Err(VfsError::NoMount {
                path: path.display(),
            }),
        }
    }

    /// Build the platform's default local-disk mount table (helm-cli Task
    /// 6.1's `ls <os-path>` real mode, and later 6.2/6.3, both reuse this).
    ///
    /// - Unix: one root mount, `/` -> [`LocalProvider`] rooted at `/`. Every
    ///   absolute unix path lives under `/`, so a single mount covers the
    ///   whole filesystem.
    /// - Windows: one mount per available drive letter, `/X` ->
    ///   [`LocalProvider`] rooted at `X:\` — matching the drive-segment
    ///   mapping [`VPath::from_os_path`] already applies to Windows paths.
    ///   Availability is probed with a bare `Path::new("X:\\").exists()` call
    ///   per letter `A`..=`Z`; this is a deliberately simple probe (no
    ///   `GetLogicalDrives`/WMI), documented here as such — real drive
    ///   enumeration belongs to helm-platform in a later phase.
    ///
    /// This probe runs on every call (fix-round brief finding 8, nit): every
    /// `helm-cli` invocation on Windows re-probes all 26 letters, and a
    /// disconnected mapped network drive can make an individual
    /// `Path::exists()` block on an SMB timeout — documented here as a known
    /// cost, not fixed by this pass. Must move behind a cache once
    /// helm-platform takes this over in Phase 2 (documentation only — no
    /// caching is implemented here).
    pub fn platform_local() -> Self {
        let mut table = Self::new();
        #[cfg(unix)]
        {
            // The root `VPath` (no segments) built directly rather than via
            // `VPath::parse("/")` — both produce the same value, but this
            // form can't fail, so there is no infallible-`Result` to unwrap.
            let root = VPath::from_segments(Vec::new());
            let provider: Arc<dyn VfsProvider + Send + Sync> =
                Arc::new(LocalProvider::new(std::path::PathBuf::from("/")));
            table.mount(root, provider);
        }
        #[cfg(windows)]
        {
            for letter in b'A'..=b'Z' {
                let letter = letter as char;
                let drive_root = format!("{letter}:\\");
                if std::path::Path::new(&drive_root).exists() {
                    let mount_point =
                        VPath::from_segments(vec![crate::name::VfsName::from(letter.to_string())]);
                    let provider: Arc<dyn VfsProvider + Send + Sync> =
                        Arc::new(LocalProvider::new(std::path::PathBuf::from(drive_root)));
                    table.mount(mount_point, provider);
                }
            }
        }
        table
    }
}

/// True when `prefix` is a whole-segment prefix of `segments` (exact
/// `VfsName` equality per segment, not a string prefix of the display form).
fn is_segment_prefix(prefix: &[crate::name::VfsName], segments: &[crate::name::VfsName]) -> bool {
    prefix.len() <= segments.len() && prefix == &segments[..prefix.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::Capabilities;

    /// Unit-struct stub implementing only `capabilities()` — avoids a
    /// helm-testkit dev-dependency cycle (helm-testkit depends on helm-vfs).
    struct StubProvider;

    impl VfsProvider for StubProvider {
        fn capabilities(&self) -> Capabilities {
            Capabilities::default()
        }
    }

    fn stub() -> Arc<dyn VfsProvider + Send + Sync> {
        Arc::new(StubProvider)
    }

    fn vp(s: &str) -> VPath {
        VPath::parse(s).expect("valid test path")
    }

    #[test]
    fn longest_prefix_wins() {
        let mut table = MountTable::new();
        let root = stub();
        let zip = stub();
        table.mount(vp("/"), Arc::clone(&root));
        table.mount(vp("/mnt/zip"), Arc::clone(&zip));

        let (provider, relative) = table
            .resolve(&vp("/mnt/zip/photos/a.jpg"))
            .expect("resolves under zip mount");

        assert!(Arc::ptr_eq(&provider, &zip));
        assert_eq!(relative.display(), "/photos/a.jpg");
    }

    #[test]
    fn root_mount_resolves_everything() {
        let mut table = MountTable::new();
        let root = stub();
        table.mount(vp("/"), Arc::clone(&root));

        let (provider, relative) = table
            .resolve(&vp("/any/deep/path"))
            .expect("root mount matches");

        assert!(Arc::ptr_eq(&provider, &root));
        assert_eq!(relative.display(), "/any/deep/path");
    }

    #[test]
    fn whole_segment_matching_rejects_string_prefix() {
        let mut table = MountTable::new();
        table.mount(vp("/mnt/zip"), stub());

        // "/mnt/zi" shares a string prefix with "/mnt/zip" but is not a
        // whole-segment prefix of it, and vice versa for a lookup path.
        match table.resolve(&vp("/mnt/zi")) {
            Err(VfsError::NoMount { .. }) => {}
            Err(other) => panic!("expected NoMount, got {other:?}"),
            Ok(_) => panic!("must not match on partial segment"),
        }
    }

    #[test]
    fn mount_point_equal_input_resolves_to_root() {
        let mut table = MountTable::new();
        let zip = stub();
        table.mount(vp("/mnt/zip"), Arc::clone(&zip));

        let (provider, relative) = table
            .resolve(&vp("/mnt/zip"))
            .expect("mount point itself resolves");

        assert!(Arc::ptr_eq(&provider, &zip));
        assert_eq!(relative.display(), "/");
    }

    #[test]
    fn no_matching_mount_returns_typed_error() {
        let mut table = MountTable::new();
        table.mount(vp("/mnt/zip"), stub());

        match table.resolve(&vp("/other")) {
            Err(VfsError::NoMount { path }) => assert_eq!(path, "/other"),
            Err(other) => panic!("expected NoMount, got {other:?}"),
            Ok(_) => panic!("no mount covers /other"),
        }
    }

    #[test]
    fn empty_table_returns_typed_error_never_panics() {
        let table = MountTable::new();
        match table.resolve(&vp("/anything")) {
            Err(VfsError::NoMount { .. }) => {}
            Err(other) => panic!("expected NoMount, got {other:?}"),
            Ok(_) => panic!("no mounts registered but resolve succeeded"),
        }
    }

    /// Task 6.1: `platform_local()`'s unix root mount must resolve any
    /// absolute path (the temp dir is a real, currently-existing directory,
    /// but resolution itself doesn't touch the filesystem — only
    /// `provider.list`/`metadata` would).
    #[test]
    #[cfg(unix)]
    fn platform_local_root_mount_resolves_any_absolute_path_on_unix() {
        let table = MountTable::platform_local();

        let (_provider, relative) = table
            .resolve(&vp("/tmp/some/nested/path"))
            .expect("unix platform_local must mount a root covering every absolute path");

        assert_eq!(relative.display(), "/tmp/some/nested/path");
    }

    /// Windows counterpart: `platform_local()` must at least mount the boot
    /// drive (always present), and resolving a path on it must strip the
    /// drive segment the way `LocalProvider` (rooted at `X:\`) expects.
    #[test]
    #[cfg(windows)]
    fn platform_local_mounts_boot_drive_on_windows() {
        let table = MountTable::platform_local();

        let boot_drive = std::env::var("SystemDrive")
            .unwrap_or_else(|_| "C:".to_string())
            .trim_end_matches(':')
            .to_ascii_uppercase();
        let query = format!("/{boot_drive}/some/path");

        let (_provider, relative) = table
            .resolve(&vp(&query))
            .expect("platform_local must mount the boot drive on windows");
        assert_eq!(relative.display(), "/some/path");
    }
}
