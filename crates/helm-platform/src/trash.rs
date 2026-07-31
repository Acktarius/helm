//! Portable OS trash / recycle-bin port.
//!
//! `helm-platform` is the only crate allowed `#[cfg(target_os)]` branching for
//! this behavior. Callers (the operation engine via `JobRequest::Trash` in a
//! later change) go through [`Trash`] and never branch on OS themselves.
//!
//! # Backends
//!
//! | Type | Role |
//! | ---- | ---- |
//! | [`OsTrash`] | Production — Linux freedesktop Trash, Windows Recycle Bin, macOS Trash via the [`trash`](https://docs.rs/trash) crate |
//! | [`FakeTrash`] | Tests — removes the path, records moves, can refuse / restore; no real recycle bin |
//!
//! Inject either behind `dyn Trash` (or a generic bound). Prefer
//! `helm_platform::trash::…` imports — same module-path style as
//! [`crate::drives`].
//!
//! # Fail-closed contract
//!
//! Every [`TrashError`] variant means the path was **not** permanently deleted
//! and should still be present at its original location (or was never there).
//! Implementations **must not** fall through to `fs::remove_*` when the OS
//! trash call fails.
//!
//! **Permanent delete is out of scope here.** Irreversible removal stays on
//! `VfsProvider::delete` (and the engine's permanent-delete job path). This
//! port only moves into the OS trash / recycle facility.
//!
//! # Configuration
//!
//! No Helm environment variables configure trash. `OsTrash` delegates to the
//! OS / `trash` crate; `FakeTrash` is entirely in-process.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use thiserror::Error;

/// Failures from moving a path into the OS trash / recycle facility.
///
/// Fail-closed: every variant means the path was **not** permanently deleted
/// and should still be present at its original location (callers that need
/// permanent removal use `VfsProvider::delete`).
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum TrashError {
    /// The volume or platform cannot trash this path (unsupported API,
    /// network mount without trash, …).
    #[error("cannot trash `{path}`: unsupported ({reason})")]
    Unsupported {
        /// Display form of the path that could not be trashed.
        path: String,
        /// Human-readable reason naming what was unsupported.
        reason: String,
    },

    /// The platform refused the trash (permission denied, policy, …).
    #[error("cannot trash `{path}`: refused ({reason})")]
    Refused {
        /// Display form of the path that was refused.
        path: String,
        /// Human-readable reason for the refusal.
        reason: String,
    },

    /// An IO-class failure while attempting to trash the path.
    #[error("cannot trash `{path}`: {reason}")]
    Io {
        /// Display form of the path that failed.
        path: String,
        /// Human-readable reason (e.g. an `io::Error` message).
        reason: String,
    },
}

/// Injectable seam for moving paths into the OS trash / recycle facility.
///
/// Production code uses [`OsTrash`]. Tests substitute [`FakeTrash`] so trash
/// behavior can be asserted without touching a real recycle bin.
pub trait Trash: Send + Sync {
    /// Move `path` into the operating system's trash or recycle facility.
    ///
    /// On success the path is no longer present at its original location.
    /// On error the path MUST remain; implementations MUST NOT permanently
    /// delete as a fallback.
    ///
    /// # Errors
    ///
    /// Typed [`TrashError`] variants for unsupported, refused, or IO failure.
    fn move_to_trash(&self, path: &Path) -> Result<(), TrashError>;
}

/// Production trash backend for the desktop OSes Helm ships (Linux freedesktop
/// Trash, Windows Recycle Bin, macOS Trash) via the `trash` crate.
///
/// Unsupported targets and OS-reported inability to trash fail closed as
/// [`TrashError::Unsupported`] / [`TrashError::Refused`] / [`TrashError::Io`]
/// — never permanent `fs::remove_*`.
#[derive(Debug, Default, Clone, Copy)]
pub struct OsTrash;

impl OsTrash {
    /// Construct the native OS trash backend for this target.
    pub fn new() -> Self {
        Self
    }
}

impl Trash for OsTrash {
    fn move_to_trash(&self, path: &Path) -> Result<(), TrashError> {
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        {
            trash::delete(path).map_err(|err| map_trash_crate_error(path, err))
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        {
            Err(TrashError::Unsupported {
                path: path.display().to_string(),
                reason: "OS trash is not available on this target".to_string(),
            })
        }
    }
}

/// Map `trash` crate errors into Helm's fail-closed [`TrashError`] variants.
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn map_trash_crate_error(path: &Path, err: trash::Error) -> TrashError {
    let path_display = path.display().to_string();
    match err {
        trash::Error::TargetedRoot => TrashError::Refused {
            path: path_display,
            reason: "refusing to trash filesystem root".to_string(),
        },
        trash::Error::CouldNotAccess { target } => TrashError::Io {
            path: path_display,
            reason: format!("could not access `{target}`"),
        },
        trash::Error::CanonicalizePath { original } => TrashError::Io {
            path: path_display,
            reason: format!("could not canonicalize `{}`", original.display()),
        },
        trash::Error::ConvertOsString { .. } => TrashError::Io {
            path: path_display,
            reason: "path contains invalid Unicode for the trash API".to_string(),
        },
        trash::Error::Os { code, description } => TrashError::Refused {
            path: path_display,
            reason: format!("OS error {code}: {description}"),
        },
        trash::Error::Unknown { description } => {
            // Freedesktop often reports missing home/XDG trash or mount
            // discovery failures this way — treat as unsupported volume/API.
            TrashError::Unsupported {
                path: path_display,
                reason: description,
            }
        }
        #[cfg(all(
            unix,
            not(target_os = "macos"),
            not(target_os = "ios"),
            not(target_os = "android")
        ))]
        trash::Error::FileSystem {
            path: fs_path,
            source,
        } => TrashError::Io {
            path: path_display,
            reason: format!("{}: {source}", fs_path.display()),
        },
        // Restore-only variants — should not appear on `delete`, but map
        // closed so we never panic or swallow.
        trash::Error::RestoreCollision { path: collide, .. } => TrashError::Io {
            path: path_display,
            reason: format!("unexpected restore collision at `{}`", collide.display()),
        },
        trash::Error::RestoreTwins { path: twin, .. } => TrashError::Io {
            path: path_display,
            reason: format!("unexpected restore twins at `{}`", twin.display()),
        },
    }
}

/// In-memory trash double for tests: actually removes the path, records the
/// move, can refuse configured paths, and can restore trashed content.
///
/// Content is held in memory (not a real recycle bin) so `tempfile` stays a
/// dev-dependency and FakeTrash needs no OS trash API.
#[derive(Debug, Default)]
pub struct FakeTrash {
    inner: Mutex<FakeTrashState>,
}

#[derive(Debug, Default)]
struct FakeTrashState {
    /// Original paths successfully moved, in call order.
    moved: Vec<PathBuf>,
    /// Staged file bytes keyed by original path (for [`FakeTrash::restore`]).
    staged: Vec<(PathBuf, Vec<u8>)>,
    /// Paths that return [`TrashError::Refused`] without deleting.
    refuse: Vec<PathBuf>,
}

impl FakeTrash {
    /// Empty fake with no refused paths and no recorded moves.
    pub fn new() -> Self {
        Self::default()
    }

    /// Configure `path` to be refused on the next [`Trash::move_to_trash`].
    ///
    /// Refusal does not delete and does not record a successful move.
    pub fn refuse_path(&self, path: impl Into<PathBuf>) {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.refuse.push(path.into());
    }

    /// Original paths that were successfully moved, in call order.
    pub fn moved_paths(&self) -> Vec<PathBuf> {
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.moved.clone()
    }

    /// Put a previously trashed path back at its original location.
    ///
    /// # Errors
    ///
    /// [`TrashError::Io`] if the path was never successfully trashed, or if
    /// writing the restored file fails.
    pub fn restore(&self, path: &Path) -> Result<(), TrashError> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let idx = guard
            .staged
            .iter()
            .position(|(p, _)| p == path)
            .ok_or_else(|| TrashError::Io {
                path: path.display().to_string(),
                reason: "path was not trashed by this FakeTrash".to_string(),
            })?;
        let (original, bytes) = guard.staged.remove(idx);
        guard.moved.retain(|p| p != &original);
        drop(guard);

        fs::write(&original, &bytes).map_err(|err| TrashError::Io {
            path: original.display().to_string(),
            reason: err.to_string(),
        })
    }
}

impl Trash for FakeTrash {
    fn move_to_trash(&self, path: &Path) -> Result<(), TrashError> {
        let path_display = path.display().to_string();
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if guard.refuse.iter().any(|p| p == path) {
            return Err(TrashError::Refused {
                path: path_display,
                reason: "FakeTrash configured to refuse this path".to_string(),
            });
        }

        let bytes = fs::read(path).map_err(|err| TrashError::Io {
            path: path_display.clone(),
            reason: err.to_string(),
        })?;

        fs::remove_file(path).map_err(|err| TrashError::Io {
            path: path_display.clone(),
            reason: err.to_string(),
        })?;

        let owned = path.to_path_buf();
        guard.moved.push(owned.clone());
        guard.staged.push((owned, bytes));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    /// Successful trash must remove the path from its original location and
    /// record the move so later engine tests can assert what was trashed.
    #[test]
    fn fake_trash_success_removes_path_and_records_move() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("report.txt");
        fs::write(&path, b"fixture-bytes-for-trash").expect("write fixture");
        assert!(path.is_file(), "precondition: fixture must exist");

        let trash = FakeTrash::new();
        trash
            .move_to_trash(&path)
            .expect("supported path should trash");

        assert!(
            !path.exists(),
            "successful trash must remove the path from its original location"
        );
        let moved = trash.moved_paths();
        assert_eq!(
            moved,
            vec![path],
            "FakeTrash must record the successful move"
        );
    }

    /// Refused paths stay put, return a typed Refused error, and are not
    /// recorded among successful moves.
    #[test]
    fn fake_trash_refused_path_keeps_file_and_does_not_record_move() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("secret.key");
        let contents = b"do-not-delete-me";
        fs::write(&path, contents).expect("write fixture");

        let trash = FakeTrash::new();
        trash.refuse_path(&path);

        let err = trash
            .move_to_trash(&path)
            .expect_err("configured refuse must fail");
        match err {
            TrashError::Refused {
                path: err_path,
                reason,
            } => {
                assert_eq!(err_path, path.display().to_string());
                assert!(
                    reason.to_lowercase().contains("refuse"),
                    "reason should name the refusal, got: {reason}"
                );
            }
            other => panic!("expected TrashError::Refused, got {other:?}"),
        }

        assert!(
            path.is_file(),
            "refused trash must leave the path at its original location"
        );
        assert_eq!(
            fs::read(&path).expect("read after refuse"),
            contents,
            "refused trash must not alter file contents"
        );
        assert!(
            trash.moved_paths().is_empty(),
            "refused path must not be recorded as a successful move"
        );
    }

    /// After a successful trash, restore must put the path back with the
    /// same contents the fixture had.
    #[test]
    fn fake_trash_restore_after_trash_brings_path_back() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("notes.md");
        let contents = b"restore-me-please";
        fs::write(&path, contents).expect("write fixture");

        let trash = FakeTrash::new();
        trash
            .move_to_trash(&path)
            .expect("supported path should trash");
        assert!(
            !path.exists(),
            "precondition: path must be gone after trash"
        );

        trash.restore(&path).expect("restore after trash");

        assert!(
            path.is_file(),
            "restore must put the path back at the original location"
        );
        assert_eq!(
            fs::read(&path).expect("read restored"),
            contents,
            "restored contents must match the original fixture"
        );
        assert!(
            trash.moved_paths().is_empty(),
            "restore should clear the path from the successful-move record"
        );
    }

    /// Error displays must name the path and reason so a surfaced failure is
    /// actionable (fail-closed messaging for the engine / UI).
    #[test]
    fn trash_unsupported_display_names_path_and_reason() {
        let path = "/mnt/network/report.pdf";
        let reason = "volume does not support trash";
        let err = TrashError::Unsupported {
            path: path.to_string(),
            reason: reason.to_string(),
        };
        let msg = err.to_string();
        assert!(
            msg.contains(path),
            "Unsupported display should name the path, got: {msg}"
        );
        assert!(
            msg.contains(reason),
            "Unsupported display should carry the reason, got: {msg}"
        );
        assert!(
            msg.to_lowercase().contains("unsupported")
                || msg.to_lowercase().contains("cannot trash"),
            "Unsupported display should signal trash failure, got: {msg}"
        );
    }

    #[test]
    fn trash_refused_display_names_path_and_reason() {
        let path = "/home/user/secret.key";
        let reason = "permission denied";
        let err = TrashError::Refused {
            path: path.to_string(),
            reason: reason.to_string(),
        };
        let msg = err.to_string();
        assert!(
            msg.contains(path),
            "Refused display should name the path, got: {msg}"
        );
        assert!(
            msg.contains(reason),
            "Refused display should carry the reason, got: {msg}"
        );
        assert!(
            msg.to_lowercase().contains("refused") || msg.to_lowercase().contains("cannot trash"),
            "Refused display should signal trash failure, got: {msg}"
        );
    }

    #[test]
    fn trash_io_display_names_path_and_reason() {
        let path = "/tmp/busy.bin";
        let reason = "device busy";
        let err = TrashError::Io {
            path: path.to_string(),
            reason: reason.to_string(),
        };
        let msg = err.to_string();
        assert!(
            msg.contains(path),
            "Io display should name the path, got: {msg}"
        );
        assert!(
            msg.contains(reason),
            "Io display should carry the reason, got: {msg}"
        );
        assert!(
            msg.to_lowercase().contains("cannot trash"),
            "Io display should signal trash failure, got: {msg}"
        );
    }

    /// Compile-time + runtime proof that [`Trash`] is object-safe and
    /// `Send + Sync` like [`crate::drives::DriveProbe`], via a tiny refuse-all
    /// double (orthogonal to [`FakeTrash`] recoverability covered above).
    #[test]
    fn trash_trait_is_injectable_as_dyn_send_sync() {
        struct RefuseAll;

        impl Trash for RefuseAll {
            fn move_to_trash(&self, path: &Path) -> Result<(), TrashError> {
                Err(TrashError::Refused {
                    path: path.display().to_string(),
                    reason: "test double refuses all paths".to_string(),
                })
            }
        }

        let trash: Box<dyn Trash> = Box::new(RefuseAll);
        // Prove Send + Sync by moving across a thread boundary.
        let handle = std::thread::spawn(move || {
            let target = PathBuf::from("/tmp/helm-trash-trait-fixture.txt");
            trash.move_to_trash(&target)
        });
        let result = handle.join().expect("thread should not panic");
        let err = result.expect_err("RefuseAll must refuse");
        match err {
            TrashError::Refused { path, reason } => {
                assert_eq!(path, "/tmp/helm-trash-trait-fixture.txt");
                assert!(
                    reason.contains("refuses"),
                    "reason should come from the double, got: {reason}"
                );
            }
            other => panic!("expected Refused from test double, got {other:?}"),
        }
    }

    /// Missing path must yield a typed error (not success, not panic). The
    /// non-existent path stays non-existent — fail closed without fabricating
    /// a delete.
    #[test]
    fn os_trash_missing_path_returns_typed_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        let missing = dir.path().join("never-created.txt");
        assert!(
            !missing.exists(),
            "precondition: fixture path must not exist"
        );

        let trash = OsTrash::new();
        let err = trash
            .move_to_trash(&missing)
            .expect_err("missing path must not succeed");

        match &err {
            TrashError::Unsupported { path, reason }
            | TrashError::Refused { path, reason }
            | TrashError::Io { path, reason } => {
                assert_eq!(path.as_str(), missing.display().to_string());
                assert!(
                    !reason.is_empty(),
                    "error reason must be actionable, got empty"
                );
            }
        }
        assert!(
            !missing.exists(),
            "missing path must still be absent after fail-closed trash"
        );
    }

    /// When the OS trash call fails for an existing path, that path must remain
    /// (never fall through to permanent delete).
    #[test]
    fn os_trash_failure_keeps_existing_path() {
        // Filesystem roots are rejected by the trash crate (`TargetedRoot`)
        // without removing them — a controlled existing path we can refuse.
        let root: &Path = if cfg!(windows) {
            Path::new(r"C:\")
        } else {
            Path::new("/")
        };
        assert!(
            root.exists(),
            "precondition: filesystem root must exist on this host"
        );

        let trash = OsTrash::new();
        let err = trash
            .move_to_trash(root)
            .expect_err("trashing filesystem root must fail closed");
        match &err {
            TrashError::Unsupported { path, reason }
            | TrashError::Refused { path, reason }
            | TrashError::Io { path, reason } => {
                assert_eq!(path.as_str(), root.display().to_string());
                assert!(
                    !reason.is_empty(),
                    "error reason must be actionable, got empty"
                );
            }
        }

        assert!(
            root.exists(),
            "refused trash must leave the path at its original location"
        );
    }

    /// Live smoke: trash a tempfile on this host. Success ⇒ original gone.
    /// Unsupported/refused ⇒ typed error and path remains (fail closed). Never
    /// silent skip.
    #[test]
    fn os_trash_smoke_tempfile_or_fail_closed() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("smoke.txt");
        let contents = b"os-trash-smoke-fixture";
        fs::write(&path, contents).expect("write fixture");
        assert!(path.is_file(), "precondition: fixture must exist");

        let trash = OsTrash::new();
        match trash.move_to_trash(&path) {
            Ok(()) => {
                assert!(
                    !path.exists(),
                    "successful OS trash must remove the path from its original location"
                );
            }
            Err(err) => {
                match &err {
                    TrashError::Unsupported { path: p, reason }
                    | TrashError::Refused { path: p, reason }
                    | TrashError::Io { path: p, reason } => {
                        assert_eq!(p.as_str(), path.display().to_string());
                        assert!(!reason.is_empty(), "fail-closed reason must be actionable");
                    }
                }
                assert!(
                    path.is_file(),
                    "fail-closed OS trash must leave the path at its original location"
                );
                assert_eq!(
                    fs::read(&path).expect("read after fail-closed"),
                    contents,
                    "fail-closed OS trash must not alter contents"
                );
            }
        }
    }
}
