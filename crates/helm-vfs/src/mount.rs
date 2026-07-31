//! [`MountTable`]: resolves a [`VPath`] to a provider by longest mount-point prefix.

use std::sync::{Arc, OnceLock};

use helm_platform::drives::{DriveCache, DriveEntry, DriveSnapshot};

use crate::error::{Result, VfsError};
use crate::local::LocalProvider;
use crate::provider::VfsProvider;
use crate::vpath::VPath;

/// A registered mount: the absolute [`VPath`] it is mounted at, plus the
/// provider serving everything under that path.
///
/// `Clone` is cheap: `VPath` is owned data, and the provider `Arc`'s
/// `Clone` is a refcount bump, not a deep copy — cloning a `Mount` (and
/// therefore a whole [`MountTable`]) never constructs a new provider.
#[derive(Clone)]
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
///
/// `Clone` is what lets [`Self::platform_local`] cache one
/// assembled table process-wide and hand every caller a cheap copy that
/// still shares the same underlying providers.
#[derive(Default, Clone)]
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
    /// The *assembled table itself* — not just the drive/mount snapshot —
    /// is cached process-wide: [`DriveCache::native`] is probed and mapped
    /// through [`Self::from_drive_snapshot`] at most once, on whichever call
    /// reaches the `OnceLock` first; every call after that clones the
    /// cached table. That clone is cheap — a mount holds an `Arc` to its
    /// provider, so cloning shares rather than rebuilds — and therefore
    /// every caller's resolved provider for the same mount is the exact
    /// same `Arc` allocation as every other caller's — proven directly by
    /// `platform_local_shares_one_process_wide_provider_across_calls` below
    /// via `Arc::ptr_eq`, which a rebuild-per-call implementation fails.
    ///
    /// Caching the snapshot alone (and rebuilding the table from it on each
    /// call) is not enough: `from_drive_snapshot` allocates a fresh
    /// `LocalProvider` per mount every time it runs, so a `platform_local`
    /// that only cached the `DriveSnapshot` would still avoid re-probing
    /// the OS but would still rebuild every mount's provider — and would
    /// hand different callers different `Arc`s, silently reintroducing the
    /// per-call cost this function exists to remove, undetected by a test
    /// that only checks probe counts. Caching the table itself closes that
    /// gap.
    ///
    /// This replaces the original implementation, which probed drive
    /// letters `A:`..`Z:` with a bare `Path::exists()` call on *every*
    /// call — a disconnected mapped network drive could make one of those
    /// probes block on an SMB timeout, on every `helm-cli` invocation.
    pub fn platform_local() -> Self {
        static PLATFORM_MOUNTS: OnceLock<MountTable> = OnceLock::new();
        PLATFORM_MOUNTS
            .get_or_init(|| Self::from_drive_snapshot(&DriveCache::native().read()))
            .clone()
    }

    /// Build a mount table directly from an already-obtained
    /// [`DriveSnapshot`] — no OS access, and no caching concern of its own.
    /// [`Self::platform_local`] is exactly this function fed the
    /// process-wide cached snapshot; kept separate so the snapshot-to-mounts
    /// mapping is testable against a fake [`helm_platform::drives::DriveProbe`]
    /// without touching the real filesystem or the process-wide cache.
    ///
    /// - Unix: one root mount, `/` -> [`LocalProvider`] rooted at the
    ///   snapshot's entry (normally `/`, since [`helm_platform`]'s Unix
    ///   probe enumerates only the root mount). The root `VPath` (no
    ///   segments) is built directly via `VPath::from_segments(Vec::new())`
    ///   rather than `VPath::parse("/")` — both produce the same value, but
    ///   this form can't fail, so there is no infallible `Result` to unwrap.
    /// - Windows: one mount per enumerated drive, `/X` -> [`LocalProvider`]
    ///   rooted at `X:\` — matching the drive-segment mapping
    ///   [`VPath::from_os_path`] already applies to Windows paths. The
    ///   letter is read off each [`DriveEntry`]'s `label`, not re-derived by
    ///   probing. `helm-platform`'s native probe always shapes `label` as a
    ///   single ASCII letter optionally followed by `:` (e.g. `"C:"`); this
    ///   function is public, though, so a hand-built [`DriveSnapshot`] (as
    ///   tests construct) could carry any string. A label that doesn't fit
    ///   that shape is treated like an enumeration error below — the
    ///   candidate is skipped, not mounted at a nonsensical path — see
    ///   `mount_point_for`.
    ///
    /// [`DriveSnapshot::errors`] candidates are never mounted: a mount built
    /// from a drive that failed to enumerate would fail confusingly on every
    /// operation performed through it, instead of surfacing the one
    /// enumeration failure up front. They are silently skipped, not
    /// retried or logged — this crate has no logging.
    pub fn from_drive_snapshot(snapshot: &DriveSnapshot) -> Self {
        let mut table = Self::new();
        for entry in &snapshot.entries {
            let Some(mount_point) = mount_point_for(entry) else {
                continue;
            };
            let provider: Arc<dyn VfsProvider + Send + Sync> =
                Arc::new(LocalProvider::new(entry.root.clone()));
            table.mount(mount_point, provider);
        }
        table
    }
}

/// Mount point in `VPath` space for one enumerated [`DriveEntry`] — the
/// per-OS half of [`MountTable::from_drive_snapshot`]'s mapping. `None`
/// means the entry's data doesn't fit this OS's mount-point shape, in which
/// case the caller skips the entry entirely rather than mount it at a
/// nonsensical path — the same "don't half-handle a candidate we can't make
/// sense of" policy [`DriveSnapshot::errors`] gets.
#[cfg(unix)]
fn mount_point_for(_entry: &DriveEntry) -> Option<VPath> {
    // Unix has exactly one platform-local mount: the root. The physical
    // path served still comes from `entry.root` (see `from_drive_snapshot`);
    // only its position in `VPath` space is fixed here. Always `Some`: there
    // is no malformed shape to reject on this branch.
    Some(VPath::from_segments(Vec::new()))
}

#[cfg(windows)]
fn mount_point_for(entry: &DriveEntry) -> Option<VPath> {
    // Accept exactly one ASCII letter, with an optional trailing `:`
    // (`helm-platform`'s native probe always emits `"C:"`-shaped labels).
    // Anything else — empty, multi-character, non-letter — is rejected
    // rather than fed through as a garbage `VfsName` segment.
    let trimmed = entry.label.trim_end_matches(':');
    let mut chars = trimmed.chars();
    let letter = chars.next()?;
    if chars.next().is_some() || !letter.is_ascii_alphabetic() {
        return None;
    }
    Some(VPath::from_segments(vec![crate::name::VfsName::from(
        letter.to_ascii_uppercase().to_string(),
    )]))
}

/// True when `prefix` is a whole-segment prefix of `segments` (exact
/// `VfsName` equality per segment, not a string prefix of the display form).
fn is_segment_prefix(prefix: &[crate::name::VfsName], segments: &[crate::name::VfsName]) -> bool {
    prefix.len() <= segments.len() && prefix == &segments[..prefix.len()]
}

/// A [`VfsProvider`] that routes every call through a [`MountTable`].
///
/// Absolute paths — including Windows drive segments (`/C/Users/…`) — stay
/// absolute. Each method resolves the mount, strips the prefix, and forwards
/// to the mounted provider. That is the vocabulary a [`Workspace`] already
/// speaks, and the one the operation engine must speak when its jobs come
/// from pane state rather than from `wire_path`-stripped CLI arguments.
///
/// Cross-mount [`Self::rename`] is refused: a rename that spans two
/// `LocalProvider`s is a copy-then-delete at the engine layer, not a VFS
/// rename, and pretending otherwise would leave half a tree on each side.
pub struct MountedProvider {
    table: MountTable,
}

impl MountedProvider {
    /// Route every call through `table`.
    pub fn new(table: MountTable) -> Self {
        Self { table }
    }

    /// Route through [`MountTable::platform_local`].
    pub fn platform_local() -> Self {
        Self::new(MountTable::platform_local())
    }

    fn route(&self, path: &VPath) -> Result<(Arc<dyn VfsProvider + Send + Sync>, VPath)> {
        self.table.resolve(path)
    }
}

impl VfsProvider for MountedProvider {
    fn capabilities(&self) -> crate::provider::Capabilities {
        // Every platform-local mount is a `LocalProvider` with the same flags.
        // A hand-built table could differ per mount; take the first one's
        // report rather than inventing a merge the engine does not need yet.
        self.table
            .mounts
            .first()
            .map(|mount| mount.provider.capabilities())
            .unwrap_or_default()
    }

    fn list(
        &self,
        path: &VPath,
        opts: crate::provider::ListOptions,
    ) -> Result<crate::provider::ListingStream> {
        let (provider, relative) = self.route(path)?;
        provider.list(&relative, opts)
    }

    fn metadata(&self, path: &VPath) -> Result<crate::provider::Metadata> {
        let (provider, relative) = self.route(path)?;
        provider.metadata(&relative)
    }

    fn read(&self, path: &VPath) -> Result<crate::provider::ReadHandle> {
        let (provider, relative) = self.route(path)?;
        provider.read(&relative)
    }

    fn write(
        &self,
        path: &VPath,
        opts: crate::provider::WriteOptions,
    ) -> Result<crate::provider::WriteHandle> {
        let (provider, relative) = self.route(path)?;
        provider.write(&relative, opts)
    }

    fn discard_incomplete(&self, dest: &VPath, tag: &crate::provider::StagingTag) -> Result<()> {
        let (provider, relative) = self.route(dest)?;
        provider.discard_incomplete(&relative, tag)
    }

    fn mkdir(&self, path: &VPath) -> Result<()> {
        let (provider, relative) = self.route(path)?;
        provider.mkdir(&relative)
    }

    fn delete(&self, path: &VPath, mode: crate::provider::DeleteMode) -> Result<()> {
        let (provider, relative) = self.route(path)?;
        provider.delete(&relative, mode)
    }

    fn rename(&self, from: &VPath, to: &VPath, opts: crate::provider::RenameOptions) -> Result<()> {
        let (from_provider, from_relative) = self.route(from)?;
        let (to_provider, to_relative) = self.route(to)?;
        if !Arc::ptr_eq(&from_provider, &to_provider) {
            return Err(VfsError::Other {
                message: format!(
                    "cannot rename across mounts: {} → {}",
                    from.display(),
                    to.display()
                ),
            });
        }
        from_provider.rename(&from_relative, &to_relative, opts)
    }

    fn watch(&self, path: &VPath) -> Result<crate::provider::WatchStream> {
        let (provider, relative) = self.route(path)?;
        provider.watch(&relative)
    }

    fn to_os_path(&self, path: &VPath) -> Result<std::path::PathBuf> {
        let (provider, relative) = self.route(path)?;
        provider.to_os_path(&relative)
    }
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

    /// The regression guard for the process-wide cache itself (as opposed to
    /// `crates/helm-vfs/tests/platform_local_mount.rs`'s guard, which only
    /// covers the `DriveCache` + `from_drive_snapshot` composition and
    /// cannot observe `platform_local`'s own `OnceLock` sharing): two
    /// separate `platform_local()` calls must resolve the same path to the
    /// exact same provider allocation. A `platform_local` that rebuilds the
    /// table (or just re-maps a cached snapshot) on every call constructs a
    /// fresh `LocalProvider` each time, so `p1` and `p2` would be different
    /// `Arc` allocations and this assertion would fail — this is the exact
    /// mutation a reviewer applied and confirmed slips past every other test
    /// in this crate.
    #[test]
    #[cfg(unix)]
    fn platform_local_shares_one_process_wide_provider_across_calls() {
        let query = vp("/tmp/some/nested/path");

        let (p1, _) = MountTable::platform_local()
            .resolve(&query)
            .expect("first platform_local call must resolve");
        let (p2, _) = MountTable::platform_local()
            .resolve(&query)
            .expect("second platform_local call must resolve");

        assert!(
            Arc::ptr_eq(&p1, &p2),
            "platform_local must serve a process-wide mount table; rebuilding \
             per call re-probes the OS and constructs a fresh LocalProvider"
        );
    }

    /// Windows counterpart of the process-wide sharing guard above.
    #[test]
    #[cfg(windows)]
    fn platform_local_shares_one_process_wide_provider_across_calls() {
        let boot_drive = std::env::var("SystemDrive")
            .unwrap_or_else(|_| "C:".to_string())
            .trim_end_matches(':')
            .to_ascii_uppercase();
        let query = vp(&format!("/{boot_drive}/some/path"));

        let (p1, _) = MountTable::platform_local()
            .resolve(&query)
            .expect("first platform_local call must resolve");
        let (p2, _) = MountTable::platform_local()
            .resolve(&query)
            .expect("second platform_local call must resolve");

        assert!(
            Arc::ptr_eq(&p1, &p2),
            "platform_local must serve a process-wide mount table; rebuilding \
             per call re-probes the OS and constructs a fresh LocalProvider"
        );
    }

    /// Absolute paths with a drive-shaped mount prefix must reach the mounted
    /// provider after the prefix is stripped — the contract `MountedProvider`
    /// exists for. Without the strip, a `LocalProvider` rooted at `C:\` would
    /// look for `C:\C\Users\…`.
    #[test]
    fn mounted_provider_strips_the_mount_prefix_before_forwarding() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("marker.txt"), b"here").expect("write");
        std::fs::create_dir(dir.path().join("sub")).expect("mkdir");

        let mut table = MountTable::new();
        table.mount(
            vp("/X"),
            Arc::new(LocalProvider::new(dir.path().to_path_buf())),
        );
        let mounted = MountedProvider::new(table);

        assert!(mounted.capabilities().list);
        assert!(mounted.capabilities().write);

        let meta = mounted
            .metadata(&vp("/X/marker.txt"))
            .expect("absolute path with mount prefix must resolve");
        assert_eq!(meta.size, 4);

        let listed: Vec<_> = mounted
            .list(&vp("/X"), crate::provider::ListOptions::default())
            .expect("list")
            .collect::<Result<Vec<_>>>()
            .expect("entries");
        assert!(listed.iter().any(|e| e.name.display() == "marker.txt"));

        let mut handle = mounted.read(&vp("/X/marker.txt")).expect("read");
        let mut buf = [0u8; 4];
        assert_eq!(handle.read(&mut buf).expect("bytes"), 4);
        assert_eq!(&buf, b"here");

        mounted.mkdir(&vp("/X/made")).expect("mkdir");
        assert!(dir.path().join("made").is_dir());

        let mut writer = mounted
            .write(
                &vp("/X/fresh.txt"),
                crate::provider::WriteOptions::default(),
            )
            .expect("write");
        writer.write_all(b"new").expect("bytes");
        writer.finish().expect("publish");
        assert_eq!(
            std::fs::read(dir.path().join("fresh.txt")).expect("read"),
            b"new"
        );

        mounted
            .rename(
                &vp("/X/fresh.txt"),
                &vp("/X/renamed.txt"),
                crate::provider::RenameOptions::default(),
            )
            .expect("same-mount rename");
        assert!(dir.path().join("renamed.txt").is_file());

        mounted
            .delete(&vp("/X/renamed.txt"), crate::provider::DeleteMode::Single)
            .expect("delete");
        assert!(!dir.path().join("renamed.txt").exists());

        // No artefact under this tag — discard is idempotent and must still
        // route through the mount rather than looking under `/X` on disk.
        mounted
            .discard_incomplete(
                &vp("/X/marker.txt"),
                &crate::provider::StagingTag::new("unused").expect("tag"),
            )
            .expect("discard");

        let _watch = mounted.watch(&vp("/X/sub")).expect("watch");

        match mounted.metadata(&vp("/Y/marker.txt")) {
            Err(VfsError::NoMount { .. }) => {}
            other => panic!("unmounted drive letter must be NoMount, got {other:?}"),
        }
    }

    #[test]
    fn mounted_provider_refuses_a_rename_across_mounts() {
        let left = tempfile::tempdir().expect("left");
        let right = tempfile::tempdir().expect("right");
        std::fs::write(left.path().join("a.txt"), b"a").expect("write");

        let mut table = MountTable::new();
        table.mount(
            vp("/L"),
            Arc::new(LocalProvider::new(left.path().to_path_buf())),
        );
        table.mount(
            vp("/R"),
            Arc::new(LocalProvider::new(right.path().to_path_buf())),
        );
        let mounted = MountedProvider::new(table);

        match mounted.rename(
            &vp("/L/a.txt"),
            &vp("/R/a.txt"),
            crate::provider::RenameOptions::default(),
        ) {
            Err(VfsError::Other { message }) => {
                assert!(
                    message.contains("across mounts"),
                    "refusal must name the cross-mount rule, got {message}"
                );
            }
            other => panic!("cross-mount rename must be refused, got {other:?}"),
        }
    }

    #[test]
    fn an_empty_mounted_provider_reports_default_capabilities() {
        let mounted = MountedProvider::new(MountTable::new());
        assert_eq!(mounted.capabilities(), Capabilities::default());
    }
}
