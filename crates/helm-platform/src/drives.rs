//! Drive / mount enumeration behind a portable trait.
//!
//! `helm-platform` is the only crate allowed `#[cfg(target_os)]` branching
//! for this behavior. Callers (`helm-vfs`'s `MountTable::platform_local` in
//! a later change, and eventually a `helm-cli drives` subcommand) go
//! through [`DriveCache`] and never branch on OS themselves.

use std::path::PathBuf;
use std::sync::Mutex;

use crate::PlatformError;

/// Coarse classification of an enumerated volume.
///
/// Only what can be distinguished cheaply and portably today: whether the
/// volume holds the running operating system. Finer categories (removable,
/// network, …) are not detected yet, so they are not modeled here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VolumeKind {
    /// The volume holding the running operating system: Unix's root mount
    /// (`/`), or the Windows system drive (`%SystemDrive%`).
    System,
    /// Any other enumerated mount/drive.
    Other,
}

/// One enumerated drive or mount.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveEntry {
    /// Filesystem root of the mount (e.g. `/`, `C:\`).
    pub root: PathBuf,
    /// Human-facing label (e.g. `/`, `C:`).
    pub label: String,
    /// Coarse classification of the volume.
    pub kind: VolumeKind,
}

/// Result of one enumeration pass.
///
/// A candidate that could not be queried is reported in `errors` as a typed
/// [`PlatformError`] — it never discards the entries that did enumerate
/// successfully ("Enumeration failures degrade rather than panic").
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DriveSnapshot {
    /// Drives/mounts that enumerated successfully.
    pub entries: Vec<DriveEntry>,
    /// Typed failures for candidates that could not be queried.
    pub errors: Vec<PlatformError>,
}

/// Injectable seam for probing the OS for drives/mounts.
///
/// Production code uses [`DriveCache::native`]'s OS-specific implementation.
/// Tests substitute a counting/failing fake so cache and partial-degradation
/// behavior can be asserted deterministically on every OS, rather than by
/// asserting wall-clock time or depending on real unreadable mounts.
pub trait DriveProbe: Send + Sync {
    /// Query the OS once for the current drive/mount set.
    fn probe(&self) -> DriveSnapshot;
}

/// Caches a [`DriveProbe`]'s enumeration, probing at most once until an
/// explicit [`DriveCache::refresh`].
///
/// This replaces the previous behavior where the Windows local-mount path
/// probed `A:` through `Z:` with a `Path::exists()` check on every call.
pub struct DriveCache {
    probe: Box<dyn DriveProbe>,
    cached: Mutex<Option<DriveSnapshot>>,
}

impl DriveCache {
    /// Wrap `probe` in a cache. Nothing is probed until the first
    /// [`Self::read`].
    pub fn new(probe: Box<dyn DriveProbe>) -> Self {
        Self {
            probe,
            cached: Mutex::new(None),
        }
    }

    /// A cache wired to the OS-native [`DriveProbe`] for this target.
    pub fn native() -> Self {
        #[cfg(unix)]
        {
            Self::new(Box::new(UnixDriveProbe))
        }
        #[cfg(windows)]
        {
            Self::new(Box::new(WindowsDriveProbe))
        }
    }

    /// Return the cached snapshot, probing on first access. Repeated calls
    /// reuse the cache until [`Self::refresh`] is called.
    pub fn read(&self) -> DriveSnapshot {
        let mut guard = self
            .cached
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.get_or_insert_with(|| self.probe.probe()).clone()
    }

    /// Force a fresh probe, replacing the cached snapshot, and return it.
    pub fn refresh(&self) -> DriveSnapshot {
        let snapshot = self.probe.probe();
        let mut guard = self
            .cached
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = Some(snapshot.clone());
        snapshot
    }
}

/// Inspect one drive/mount candidate via a real fallible query
/// (`std::fs::metadata`), turning the result into a typed outcome instead of
/// a boolean presence check:
///
/// - Queryable (`Ok`): `Some(Ok(entry))`.
/// - Genuinely absent (`Err` with [`std::io::ErrorKind::NotFound`]) — e.g.
///   an unassigned Windows drive letter: `None`, not an error, nothing to
///   report.
/// - Present but unqueryable (any other `Err` — permission denied, a
///   disconnected mapped network drive, …): `Some(Err(..))`, reported as
///   [`PlatformError::DriveUnavailable`] rather than silently dropped.
///
/// Both native probes below route their per-candidate check through this
/// one function so "not found" and "found but broken" can never be
/// conflated.
fn inspect_candidate(
    root: PathBuf,
    label: String,
    kind: VolumeKind,
) -> Option<std::result::Result<DriveEntry, PlatformError>> {
    match std::fs::metadata(&root) {
        Ok(_) => Some(Ok(DriveEntry { root, label, kind })),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
        Err(err) => Some(Err(PlatformError::DriveUnavailable {
            root: root.display().to_string(),
            reason: err.to_string(),
        })),
    }
}

/// Default [`DriveProbe`] on Unix: the root mount only.
///
/// A single mount (`/`) covers every absolute Unix path, so it always
/// satisfies "at least one entry whose mount root exists and is listable".
/// The candidate is still routed through [`inspect_candidate`]'s real
/// `fs::metadata` check (rather than asserted unconditionally), so a broken
/// root reports [`PlatformError::DriveUnavailable`] instead of being
/// silently hardcoded as present.
///
/// Enumerating additional mounted volumes was deliberately left out of this
/// pass: `/proc/mounts` is Linux-only, and correctly filtering it (bind
/// mounts, pseudo-filesystems like `proc`/`sysfs`/`tmpfs`, ordering, escaped
/// whitespace in paths) is its own project rather than something "cheaply
/// discoverable". Conventions like `/media`, `/mnt`, or `/Volumes` don't
/// reliably indicate a real mount either — they can be plain empty
/// directories. Root-only is the accurate, dependency-free, shell-free
/// answer to "what can be read cheaply and correctly" today.
#[cfg(unix)]
#[derive(Debug, Default, Clone, Copy)]
struct UnixDriveProbe;

#[cfg(unix)]
impl DriveProbe for UnixDriveProbe {
    fn probe(&self) -> DriveSnapshot {
        let mut entries = Vec::new();
        let mut errors = Vec::new();
        match inspect_candidate(PathBuf::from("/"), "/".to_string(), VolumeKind::System) {
            Some(Ok(entry)) => entries.push(entry),
            Some(Err(err)) => errors.push(err),
            None => {}
        }
        DriveSnapshot { entries, errors }
    }
}

/// Default [`DriveProbe`] on Windows: probes drive roots `A:` through `Z:`
/// once per [`DriveCache::read`]/[`DriveCache::refresh`] call (never per
/// read the cache serves), classifying `%SystemDrive%` as
/// [`VolumeKind::System`] and every other present letter as
/// [`VolumeKind::Other`].
///
/// Each letter is routed through [`inspect_candidate`]'s `fs::metadata`
/// check rather than a bare `Path::exists()`: an unassigned letter
/// (`NotFound`) is skipped as before, but a letter that's assigned yet
/// unqueryable (permission denied, a disconnected mapped network drive, …)
/// now reports [`PlatformError::DriveUnavailable`] instead of being
/// indistinguishable from "unassigned".
#[cfg(windows)]
#[derive(Debug, Default, Clone, Copy)]
struct WindowsDriveProbe;

#[cfg(windows)]
impl DriveProbe for WindowsDriveProbe {
    fn probe(&self) -> DriveSnapshot {
        let system_drive = std::env::var("SystemDrive").ok();
        let mut entries = Vec::new();
        let mut errors = Vec::new();
        for letter in b'A'..=b'Z' {
            let letter = letter as char;
            let drive_root = format!("{letter}:\\");
            let label = format!("{letter}:");
            let kind = if system_drive
                .as_deref()
                .is_some_and(|sys| sys.eq_ignore_ascii_case(&label))
            {
                VolumeKind::System
            } else {
                VolumeKind::Other
            };
            match inspect_candidate(PathBuf::from(&drive_root), label, kind) {
                Some(Ok(entry)) => entries.push(entry),
                Some(Err(err)) => errors.push(err),
                None => {}
            }
        }
        DriveSnapshot { entries, errors }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    fn sample_entry(root: &str, kind: VolumeKind) -> DriveEntry {
        DriveEntry {
            root: PathBuf::from(root),
            label: root.to_string(),
            kind,
        }
    }

    /// Counting fake: the injectable seam the design calls for. Records how
    /// many times `probe` actually ran, via a shared counter the test keeps
    /// a handle to after the fake is moved into the cache.
    struct CountingProbe {
        calls: Arc<AtomicUsize>,
        snapshot: DriveSnapshot,
    }

    impl DriveProbe for CountingProbe {
        fn probe(&self) -> DriveSnapshot {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.snapshot.clone()
        }
    }

    /// Task 1.4, the central test of the group: repeated reads must not
    /// re-probe, and an explicit refresh must probe again exactly once. This
    /// is what would have caught the real Windows defect (`A:`..`Z:`
    /// `Path::exists()` on every call) — asserting the probe *count*, never
    /// wall-clock, per this project's regression-guard policy.
    #[test]
    fn cache_probes_once_across_repeated_reads_then_again_after_refresh() {
        let calls = Arc::new(AtomicUsize::new(0));
        let probe = CountingProbe {
            calls: Arc::clone(&calls),
            snapshot: DriveSnapshot {
                entries: vec![sample_entry("/", VolumeKind::System)],
                errors: Vec::new(),
            },
        };
        let cache = DriveCache::new(Box::new(probe));

        for _ in 0..5 {
            let snapshot = cache.read();
            assert_eq!(snapshot.entries.len(), 1);
        }
        assert_eq!(
            calls.load(Ordering::SeqCst),
            1,
            "repeated reads without refresh must probe exactly once"
        );

        let refreshed = cache.refresh();
        assert_eq!(refreshed.entries.len(), 1);
        assert_eq!(
            calls.load(Ordering::SeqCst),
            2,
            "an explicit refresh must probe again"
        );

        for _ in 0..5 {
            cache.read();
        }
        assert_eq!(
            calls.load(Ordering::SeqCst),
            2,
            "reads after refresh must reuse the new cache, not re-probe"
        );
    }

    /// Task 1.4: refresh must observe a changed drive set, not just re-run
    /// the probe and discard the result.
    #[test]
    fn refresh_observes_a_changed_drive_set() {
        struct SwappingProbe {
            calls: AtomicUsize,
        }

        impl DriveProbe for SwappingProbe {
            fn probe(&self) -> DriveSnapshot {
                let n = self.calls.fetch_add(1, Ordering::SeqCst);
                let entries = if n == 0 {
                    vec![sample_entry("/", VolumeKind::System)]
                } else {
                    vec![
                        sample_entry("/", VolumeKind::System),
                        sample_entry("/mnt/usb", VolumeKind::Other),
                    ]
                };
                DriveSnapshot {
                    entries,
                    errors: Vec::new(),
                }
            }
        }

        let cache = DriveCache::new(Box::new(SwappingProbe {
            calls: AtomicUsize::new(0),
        }));

        let before = cache.read();
        assert_eq!(before.entries.len(), 1);

        let after = cache.refresh();
        assert_eq!(after.entries.len(), 2);
        assert!(after
            .entries
            .iter()
            .any(|e| e.root == Path::new("/mnt/usb")));

        // Reading again must keep serving the refreshed set, not the stale one.
        let still_after = cache.read();
        assert_eq!(still_after.entries.len(), 2);
    }

    /// Task 1.5: one candidate failing to enumerate must not discard the
    /// entries that did enumerate successfully, and the failure must be a
    /// typed error, not a panic. The seam makes this deterministic on every
    /// OS instead of depending on a real unreadable mount.
    #[test]
    fn one_failed_candidate_does_not_discard_successful_entries() {
        struct FixedProbe(DriveSnapshot);

        impl DriveProbe for FixedProbe {
            fn probe(&self) -> DriveSnapshot {
                self.0.clone()
            }
        }

        let snapshot = DriveSnapshot {
            entries: vec![
                sample_entry("/", VolumeKind::System),
                sample_entry("/mnt/good", VolumeKind::Other),
            ],
            errors: vec![PlatformError::DriveUnavailable {
                root: "/mnt/broken".to_string(),
                reason: "permission denied".to_string(),
            }],
        };

        let cache = DriveCache::new(Box::new(FixedProbe(snapshot)));
        let result = cache.read();

        assert_eq!(
            result.entries.len(),
            2,
            "the two successfully enumerated entries must survive a sibling failure"
        );
        assert_eq!(result.errors.len(), 1);
        match &result.errors[0] {
            PlatformError::DriveUnavailable { root, reason } => {
                assert_eq!(root, "/mnt/broken");
                assert_eq!(reason, "permission denied");
            }
            other => panic!("expected DriveUnavailable, got {other:?}"),
        }
    }

    /// `inspect_candidate` is the unit both native probes route through.
    /// A genuinely absent candidate (`NotFound`) must be silent absence —
    /// `None` — never an error and never a fabricated entry.
    #[test]
    fn inspect_candidate_treats_not_found_as_silent_absence() {
        let missing = PathBuf::from("/definitely/does/not/exist/helm-platform-test-fixture");
        let outcome = inspect_candidate(missing, "missing".to_string(), VolumeKind::Other);
        assert!(
            outcome.is_none(),
            "a genuinely absent candidate must not be reported at all, success or error"
        );
    }

    /// `inspect_candidate` must report a real, queryable path as a real
    /// entry — the counterpart to the not-found and unreadable cases below,
    /// so all three outcomes are exercised directly against the unit.
    #[test]
    fn inspect_candidate_reports_success_for_a_real_path() {
        let dir = tempfile::tempdir().expect("tempdir");
        let outcome = inspect_candidate(
            dir.path().to_path_buf(),
            "sample".to_string(),
            VolumeKind::Other,
        );
        match outcome {
            Some(Ok(entry)) => {
                assert_eq!(entry.root, dir.path());
                assert_eq!(entry.kind, VolumeKind::Other);
            }
            other => panic!("expected Some(Ok(entry)) for a real path, got {other:?}"),
        }
    }

    /// The point of the fix: `inspect_candidate` — and therefore both real
    /// probes — must distinguish "absent" from "present but unqueryable"
    /// against a real, uncooperative filesystem path, not a hand-built
    /// snapshot. A child of a `0o000` directory fails `fs::metadata` with
    /// `PermissionDenied`, not `NotFound`, so this proves the production
    /// code path can actually populate `DriveSnapshot.errors`.
    ///
    /// Root (and some sandboxes) bypass directory permission checks, so
    /// `fs::metadata` would succeed anyway — assert-or-skip rather than
    /// failing (or silently passing) under a bypassed environment, but only
    /// OUTSIDE CI: this test is the guard for `inspect_candidate`'s failure
    /// path, so a CI runner that cannot exercise it is a build failure, not
    /// a silent skip (same `CI`-env guard as `skip_unless_ci` in
    /// `helm-vfs`'s `local.rs`, adopted there after an earlier silent-skip
    /// defect).
    #[cfg(unix)]
    #[test]
    fn inspect_candidate_reports_unreadable_path_as_typed_error_not_absence() {
        use std::fs::Permissions;
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().expect("tempdir");
        let child = dir.path().join("child");
        std::fs::write(&child, b"x").expect("write child");

        std::fs::set_permissions(dir.path(), Permissions::from_mode(0o000))
            .expect("lock down parent directory");

        let outcome = inspect_candidate(child.clone(), "child".to_string(), VolumeKind::Other);

        // Restore permissions unconditionally so the tempdir can be cleaned
        // up regardless of the outcome below.
        std::fs::set_permissions(dir.path(), Permissions::from_mode(0o700))
            .expect("restore permissions for cleanup");

        match outcome {
            Some(Err(err)) => match err {
                PlatformError::DriveUnavailable { root, reason } => {
                    assert_eq!(root, child.display().to_string());
                    assert!(
                        !reason.is_empty(),
                        "reason should carry the real io::Error message"
                    );
                }
                other => panic!("expected DriveUnavailable, got {other:?}"),
            },
            Some(Ok(_)) => {
                // metadata() succeeded through a 0o000 directory — this
                // environment bypasses directory permission checks (e.g.
                // running as root). Can't exercise the failure path here;
                // skip rather than fail or fabricate a result — but only
                // outside CI.
                assert!(
                    std::env::var_os("CI").is_none(),
                    "inspect_candidate_reports_unreadable_path_as_typed_error_not_absence \
                     could not run its real assertion in CI: fs::metadata succeeded through \
                     a 0o000 directory (permission bypass, e.g. root). This test is the \
                     guard for that coverage, so a CI environment that cannot satisfy its \
                     prerequisites is a build failure, not a silent skip — fix the runner \
                     (or the test's prerequisites) rather than ignoring this."
                );
                eprintln!(
                    "skipping: fs::metadata succeeded through a 0o000 directory \
                     (permission bypass, e.g. root) — cannot exercise this path here"
                );
            }
            None => panic!(
                "a permission-denied candidate must not be treated as merely absent (NotFound)"
            ),
        }
    }
}
