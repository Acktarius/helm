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
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use thiserror::Error;

const TRASH_RECEIPT_VERSION: u16 = 1;
const MAX_UNAVAILABLE_REASON_BYTES: usize = 256;
const WINDOWS_TRASH_UNDO_UNAVAILABLE: &str = "native trash moved the item, but exact safe programmatic restore is unavailable on Windows; recover it through the Recycle Bin";
static NEXT_FAKE_BACKEND_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NativeTrashUndoPolicy {
    ExactReceipt,
    ManualRecovery(&'static str),
}

fn native_trash_undo_policy(target_os: &str) -> NativeTrashUndoPolicy {
    match target_os {
        "linux" => NativeTrashUndoPolicy::ExactReceipt,
        "windows" => NativeTrashUndoPolicy::ManualRecovery(WINDOWS_TRASH_UNDO_UNAVAILABLE),
        "macos" => NativeTrashUndoPolicy::ManualRecovery(
            "native trash moved the item, but macOS does not expose exact programmatic restore; recover it from the OS Trash",
        ),
        _ => NativeTrashUndoPolicy::ManualRecovery(
            "native trash moved the item, but this platform does not expose exact programmatic restore; recover it from the OS trash",
        ),
    }
}

/// An opaque, portable handle for restoring one exact trash item.
///
/// Callers may serialize this value and inspect its safe metadata. Backend
/// identity remains private to this module, and receipts can only be created
/// by a successful [`Trash::move_to_trash`] call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrashReceipt {
    version: u16,
    original_path: PathBuf,
    original_path_wire: OsStringWire,
    backend: ReceiptBackend,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ReceiptBackend {
    Fake {
        backend_id: u64,
        item_id: u64,
    },
    #[cfg(target_os = "linux")]
    Native(NativeTrashReceipt),
    Unsupported {
        backend: String,
        identity: String,
    },
}

#[derive(Serialize, Deserialize)]
struct TrashReceiptWire {
    version: u16,
    original_path: OsStringWire,
    backend: String,
    identity: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "encoding", content = "units")]
enum OsStringWire {
    #[serde(rename = "unix-bytes")]
    UnixBytes(Vec<u8>),
    #[serde(rename = "windows-wide")]
    WindowsWide(Vec<u16>),
    #[serde(rename = "utf8")]
    Utf8(String),
}

impl OsStringWire {
    fn from_current(value: &std::ffi::OsStr) -> Self {
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;

            Self::UnixBytes(value.as_bytes().to_vec())
        }
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;

            Self::WindowsWide(value.encode_wide().collect())
        }
        #[cfg(not(any(unix, windows)))]
        {
            Self::Utf8(value.to_string_lossy().into_owned())
        }
    }

    fn to_current(&self) -> Option<std::ffi::OsString> {
        match self {
            #[cfg(unix)]
            Self::UnixBytes(bytes) => {
                use std::os::unix::ffi::OsStringExt;

                Some(std::ffi::OsString::from_vec(bytes.clone()))
            }
            #[cfg(not(unix))]
            Self::UnixBytes(_) => None,
            #[cfg(windows)]
            Self::WindowsWide(units) => {
                use std::os::windows::ffi::OsStringExt;

                Some(std::ffi::OsString::from_wide(units))
            }
            #[cfg(not(windows))]
            Self::WindowsWide(_) => None,
            Self::Utf8(value) => Some(value.into()),
        }
    }
}

#[cfg(target_os = "linux")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum NativeTrashPlatform {
    Freedesktop,
}

#[cfg(target_os = "linux")]
impl NativeTrashPlatform {
    fn current() -> Self {
        Self::Freedesktop
    }
}

#[cfg(target_os = "linux")]
#[derive(Debug, Clone, PartialEq, Eq)]
struct NativeTrashReceipt {
    platform: NativeTrashPlatform,
    id: std::ffi::OsString,
    name: std::ffi::OsString,
    original_parent: PathBuf,
    time_deleted: i64,
}

#[cfg(target_os = "linux")]
impl NativeTrashReceipt {
    fn from_item(platform: NativeTrashPlatform, item: &trash::TrashItem) -> Self {
        Self {
            platform,
            id: item.id.clone(),
            name: item.name.clone(),
            original_parent: item.original_parent.clone(),
            time_deleted: item.time_deleted,
        }
    }

    fn original_path(&self) -> PathBuf {
        self.original_parent.join(&self.name)
    }

    fn matches_item(&self, item: &trash::TrashItem) -> bool {
        self.id == item.id
            && self.name == item.name
            && self.original_parent == item.original_parent
            && self.time_deleted == item.time_deleted
    }
}

#[cfg(target_os = "linux")]
#[derive(Serialize, Deserialize)]
struct NativeTrashReceiptWire {
    platform: NativeTrashPlatform,
    id: OsStringWire,
    name: OsStringWire,
    original_parent: OsStringWire,
    time_deleted: i64,
}

#[cfg(target_os = "linux")]
impl NativeTrashReceiptWire {
    fn from_receipt(receipt: &NativeTrashReceipt) -> Self {
        Self {
            platform: receipt.platform,
            id: OsStringWire::from_current(&receipt.id),
            name: OsStringWire::from_current(&receipt.name),
            original_parent: OsStringWire::from_current(receipt.original_parent.as_os_str()),
            time_deleted: receipt.time_deleted,
        }
    }

    fn into_receipt(self) -> Option<NativeTrashReceipt> {
        if self.platform != NativeTrashPlatform::current() {
            return None;
        }
        Some(NativeTrashReceipt {
            platform: self.platform,
            id: self.id.to_current()?,
            name: self.name.to_current()?,
            original_parent: PathBuf::from(self.original_parent.to_current()?),
            time_deleted: self.time_deleted,
        })
    }
}

impl TrashReceipt {
    fn fake(original_path: PathBuf, backend_id: u64, item_id: u64) -> Self {
        Self {
            version: TRASH_RECEIPT_VERSION,
            original_path_wire: OsStringWire::from_current(original_path.as_os_str()),
            original_path,
            backend: ReceiptBackend::Fake {
                backend_id,
                item_id,
            },
        }
    }

    #[cfg(target_os = "linux")]
    fn native(original_path: PathBuf, receipt: NativeTrashReceipt) -> Self {
        Self {
            version: TRASH_RECEIPT_VERSION,
            original_path_wire: OsStringWire::from_current(original_path.as_os_str()),
            original_path,
            backend: ReceiptBackend::Native(receipt),
        }
    }

    /// Receipt schema version.
    pub fn version(&self) -> u16 {
        self.version
    }

    /// Exact original location recorded when the item moved to trash.
    pub fn original_path(&self) -> &Path {
        &self.original_path
    }
}

impl Serialize for TrashReceipt {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let (backend, identity) = match &self.backend {
            ReceiptBackend::Fake {
                backend_id,
                item_id,
            } => ("fake".to_string(), format!("{backend_id}:{item_id}")),
            #[cfg(target_os = "linux")]
            ReceiptBackend::Native(receipt) => {
                let wire = NativeTrashReceiptWire::from_receipt(receipt);
                let identity = serde_json::to_string(&wire).map_err(serde::ser::Error::custom)?;
                ("os-trash".to_string(), identity)
            }
            ReceiptBackend::Unsupported { backend, identity } => {
                (backend.clone(), identity.clone())
            }
        };
        TrashReceiptWire {
            version: self.version,
            original_path: self.original_path_wire.clone(),
            backend,
            identity,
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for TrashReceipt {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let wire = TrashReceiptWire::deserialize(deserializer)?;
        if wire.version != TRASH_RECEIPT_VERSION {
            return Err(serde::de::Error::custom(format!(
                "unsupported trash receipt version {}; expected {}",
                wire.version, TRASH_RECEIPT_VERSION
            )));
        }
        let backend = if wire.backend == "fake" {
            let Some((backend_id, item_id)) = wire.identity.split_once(':') else {
                return Err(serde::de::Error::custom(
                    "invalid fake trash receipt identity",
                ));
            };
            let backend_id = backend_id
                .parse()
                .map_err(|_| serde::de::Error::custom("invalid fake trash backend identity"))?;
            let item_id = item_id
                .parse()
                .map_err(|_| serde::de::Error::custom("invalid fake trash item identity"))?;
            ReceiptBackend::Fake {
                backend_id,
                item_id,
            }
        } else if wire.backend == "os-trash" {
            #[cfg(target_os = "linux")]
            {
                match serde_json::from_str::<NativeTrashReceiptWire>(&wire.identity)
                    .ok()
                    .and_then(NativeTrashReceiptWire::into_receipt)
                {
                    Some(receipt) => ReceiptBackend::Native(receipt),
                    None => ReceiptBackend::Unsupported {
                        backend: wire.backend.clone(),
                        identity: wire.identity.clone(),
                    },
                }
            }
            #[cfg(not(target_os = "linux"))]
            {
                ReceiptBackend::Unsupported {
                    backend: wire.backend.clone(),
                    identity: wire.identity.clone(),
                }
            }
        } else {
            ReceiptBackend::Unsupported {
                backend: wire.backend.clone(),
                identity: wire.identity.clone(),
            }
        };
        let original_path_wire = wire.original_path;
        let original_path = original_path_wire
            .to_current()
            .map(PathBuf::from)
            .unwrap_or_default();
        Ok(Self {
            version: wire.version,
            original_path,
            original_path_wire,
            backend,
        })
    }
}

/// Successful result of moving one item to trash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrashMoveOutcome {
    /// Helm can restore this exact item by passing the receipt back.
    Restorable(TrashReceipt),
    /// The move succeeded, but exact programmatic restore is unavailable.
    MovedWithoutReceipt {
        /// Short reason suitable for showing to a user or recording in a log.
        reason: String,
    },
}

/// Failures from restoring an exact trash receipt.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum TrashRestoreError {
    /// Something already occupies the recorded original path.
    #[error("cannot restore `{path}`: original path is occupied")]
    Collision {
        /// Occupied original path.
        path: String,
    },
    /// The receipt does not name a current item, or was already used.
    #[error("cannot restore `{path}`: receipt is missing or already spent")]
    MissingOrSpent {
        /// Original path recorded by the receipt.
        path: String,
    },
    /// A path-only lookup found more than one possible trash item.
    #[error("cannot restore `{path}`: multiple trash items share this original path")]
    Ambiguous {
        /// Shared original path.
        path: String,
    },
    /// This backend cannot understand or restore the receipt.
    #[error("cannot restore trash receipt: unsupported ({reason})")]
    UnsupportedReceipt {
        /// Short reason naming the unsupported backend or identity.
        reason: String,
    },
    /// The backend or operating system refused restoration.
    #[error("cannot restore `{path}`: refused ({reason})")]
    Refused {
        /// Original path that could not be restored.
        path: String,
        /// Human-readable refusal reason.
        reason: String,
    },
    /// An IO-class restore failure.
    #[error("cannot restore `{path}`: {reason}")]
    Io {
        /// Original path that could not be restored.
        path: String,
        /// Human-readable IO reason.
        reason: String,
    },
}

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
    fn move_to_trash(&self, path: &Path) -> Result<TrashMoveOutcome, TrashError>;

    /// [`Self::move_to_trash`] for several paths: one result per path, in
    /// order, under the same contract (an `Err` path MUST remain in place).
    ///
    /// Exists so a backend can amortise per-call cost across a group — one
    /// shell operation on Windows, one trash inventory per group on Linux. The
    /// default is one [`Self::move_to_trash`] per path.
    fn move_many_to_trash(&self, paths: &[PathBuf]) -> Vec<Result<TrashMoveOutcome, TrashError>> {
        paths.iter().map(|path| self.move_to_trash(path)).collect()
    }

    /// Restore the exact item named by `receipt` to its original path.
    ///
    /// The default fails closed for backends that have not added exact restore
    /// support. Implementations must not guess by filename or recency.
    fn restore(&self, _receipt: &TrashReceipt) -> Result<(), TrashRestoreError> {
        Err(TrashRestoreError::UnsupportedReceipt {
            reason: "this trash backend does not support exact restore".to_string(),
        })
    }

    /// Check whether an exact receipt is current and its original path is
    /// vacant, without restoring or consuming the item.
    ///
    /// This is a preflight hint. [`Self::restore`] must repeat every guard at
    /// its no-overwrite mutation boundary.
    fn validate_restore(&self, _receipt: &TrashReceipt) -> Result<(), TrashRestoreError> {
        Err(TrashRestoreError::UnsupportedReceipt {
            reason: "this trash backend cannot validate exact restore receipts".to_string(),
        })
    }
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
    fn move_to_trash(&self, path: &Path) -> Result<TrashMoveOutcome, TrashError> {
        #[cfg(target_os = "linux")]
        {
            linux_trash_many(&[path.to_path_buf()])
                .pop()
                .unwrap_or_else(|| {
                    Err(TrashError::Io {
                        path: path.display().to_string(),
                        reason: "native trash returned no outcome".to_string(),
                    })
                })
        }
        #[cfg(windows)]
        {
            trash::delete(path)
                .map_err(|err| map_trash_crate_error(path, err))
                .map(|()| TrashMoveOutcome::MovedWithoutReceipt {
                    reason: WINDOWS_TRASH_UNDO_UNAVAILABLE.to_string(),
                })
        }
        #[cfg(target_os = "macos")]
        {
            trash::delete(path)
                .map_err(|err| map_trash_crate_error(path, err))
                .map(|()| TrashMoveOutcome::MovedWithoutReceipt {
                    reason: "native trash moved the item, but macOS does not expose exact programmatic restore; recover it from the OS Trash"
                        .to_string(),
                })
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        {
            Err(TrashError::Unsupported {
                path: path.display().to_string(),
                reason: "OS trash is not available on this target".to_string(),
            })
        }
    }

    fn move_many_to_trash(&self, paths: &[PathBuf]) -> Vec<Result<TrashMoveOutcome, TrashError>> {
        #[cfg(target_os = "linux")]
        {
            linux_trash_many(paths)
        }
        #[cfg(windows)]
        {
            windows_trash_many(self, paths)
        }
        #[cfg(not(any(target_os = "linux", windows)))]
        {
            paths.iter().map(|path| self.move_to_trash(path)).collect()
        }
    }

    fn restore(&self, receipt: &TrashReceipt) -> Result<(), TrashRestoreError> {
        #[cfg(target_os = "linux")]
        {
            restore_native_receipt_with_policy(
                receipt,
                native_trash_undo_policy(std::env::consts::OS),
            )
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = receipt;
            let reason = match native_trash_undo_policy(std::env::consts::OS) {
                NativeTrashUndoPolicy::ManualRecovery(reason) => reason,
                NativeTrashUndoPolicy::ExactReceipt => {
                    "this platform does not expose exact native trash restore"
                }
            };
            Err(TrashRestoreError::UnsupportedReceipt {
                reason: reason.to_string(),
            })
        }
    }

    fn validate_restore(&self, receipt: &TrashReceipt) -> Result<(), TrashRestoreError> {
        #[cfg(target_os = "linux")]
        {
            validate_native_receipt_with_policy(
                receipt,
                native_trash_undo_policy(std::env::consts::OS),
            )
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = receipt;
            let reason = match native_trash_undo_policy(std::env::consts::OS) {
                NativeTrashUndoPolicy::ManualRecovery(reason) => reason,
                NativeTrashUndoPolicy::ExactReceipt => {
                    "this platform does not expose exact native trash restore"
                }
            };
            Err(TrashRestoreError::UnsupportedReceipt {
                reason: reason.to_string(),
            })
        }
    }
}

#[cfg(target_os = "linux")]
fn restore_native_receipt_with_policy(
    receipt: &TrashReceipt,
    policy: NativeTrashUndoPolicy,
) -> Result<(), TrashRestoreError> {
    match policy {
        NativeTrashUndoPolicy::ExactReceipt => restore_native_receipt(receipt),
        NativeTrashUndoPolicy::ManualRecovery(reason) => {
            Err(TrashRestoreError::UnsupportedReceipt {
                reason: reason.to_string(),
            })
        }
    }
}

#[cfg(target_os = "linux")]
fn validate_native_receipt_with_policy(
    receipt: &TrashReceipt,
    policy: NativeTrashUndoPolicy,
) -> Result<(), TrashRestoreError> {
    match policy {
        NativeTrashUndoPolicy::ExactReceipt => validate_native_receipt(receipt),
        NativeTrashUndoPolicy::ManualRecovery(reason) => {
            Err(TrashRestoreError::UnsupportedReceipt {
                reason: reason.to_string(),
            })
        }
    }
}

#[cfg(target_os = "linux")]
fn bounded_unavailable_reason(mut reason: String) -> String {
    while reason.len() > MAX_UNAVAILABLE_REASON_BYTES {
        reason.pop();
    }
    reason
}

/// One shell operation for the whole group: a per-path `trash::delete` pays
/// the shell's fixed cost every time, which dominated large trash jobs. When
/// the group fails as a whole, whatever is still in place is retried one by
/// one so each path gets its own typed outcome — a path present before the
/// group and gone after it was moved. A path already absent before never
/// joins the group, so its absence afterwards is not mistaken for a move; it
/// takes the single-path call and its typed error.
#[cfg(windows)]
fn windows_trash_many(
    port: &OsTrash,
    paths: &[PathBuf],
) -> Vec<Result<TrashMoveOutcome, TrashError>> {
    let moved = || {
        Ok(TrashMoveOutcome::MovedWithoutReceipt {
            reason: WINDOWS_TRASH_UNDO_UNAVAILABLE.to_string(),
        })
    };
    let present: Vec<bool> = paths
        .iter()
        .map(|path| fs::symlink_metadata(path).is_ok())
        .collect();
    let group: Vec<&PathBuf> = paths
        .iter()
        .zip(&present)
        .filter_map(|(path, &here)| here.then_some(path))
        .collect();
    let group_moved = !group.is_empty() && trash::delete_all(&group).is_ok();
    paths
        .iter()
        .zip(present)
        .map(|(path, was_here)| {
            if !was_here {
                return port.move_to_trash(path);
            }
            if group_moved {
                return moved();
            }
            match fs::symlink_metadata(path) {
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => moved(),
                _ => port.move_to_trash(path),
            }
        })
        .collect()
}

/// Trash `paths` with ONE inventory of the trash before and ONE after the
/// whole group. Listing per item made a large trash job quadratic in the
/// trash's size; receipts are still matched per item by original path and
/// held kernel identity ([`discover_native_receipt`]), so sharing the two
/// inventories changes nothing about which candidate each item claims.
#[cfg(target_os = "linux")]
fn linux_trash_many(paths: &[PathBuf]) -> Vec<Result<TrashMoveOutcome, TrashError>> {
    type Prepared = (PathBuf, Result<HeldLinuxEntry, String>);
    let prepared: Vec<Result<Prepared, TrashError>> = paths
        .iter()
        .map(|path| {
            let original_path = resolve_native_original_path(path)?;
            let held_entry = hold_linux_entry(&original_path);
            Ok((original_path, held_entry))
        })
        .collect();
    let list = || trash::os_limited::list().map_err(|err| err.to_string());
    let before = if prepared.iter().any(Result::is_ok) {
        list()
    } else {
        Ok(Vec::new())
    };
    let moved: Vec<Result<Prepared, TrashError>> = prepared
        .into_iter()
        .zip(paths)
        .map(|(prepared, path)| {
            let prepared = prepared?;
            trash::delete(path).map_err(|err| map_trash_crate_error(path, err))?;
            Ok(prepared)
        })
        .collect();
    let after = if moved.iter().any(Result::is_ok) {
        list()
    } else {
        Ok(Vec::new())
    };

    moved
        .into_iter()
        .map(|moved| {
            let (original_path, held_entry) = moved?;
            let before = match &before {
                Ok(items) => items.as_slice(),
                Err(err) => {
                    return Ok(TrashMoveOutcome::MovedWithoutReceipt {
                        reason: bounded_unavailable_reason(format!(
                            "native trash moved the item, but inventory before moving failed ({err}); recover it from the OS trash"
                        )),
                    });
                }
            };
            let after = match &after {
                Ok(items) => items.as_slice(),
                Err(err) => {
                    return Ok(TrashMoveOutcome::MovedWithoutReceipt {
                        reason: bounded_unavailable_reason(format!(
                            "native trash moved the item, but inventory after moving failed ({err}); recover it from the OS trash"
                        )),
                    });
                }
            };
            Ok(
                match discover_native_receipt(
                    &original_path,
                    NativeTrashPlatform::current(),
                    held_entry.as_ref().map_err(String::as_str),
                    Ok(before),
                    Ok(after),
                ) {
                    Ok(native) => {
                        TrashMoveOutcome::Restorable(TrashReceipt::native(original_path, native))
                    }
                    Err(reason) => TrashMoveOutcome::MovedWithoutReceipt { reason },
                },
            )
        })
        .collect()
}

#[cfg(target_os = "linux")]
fn resolve_native_original_path(path: &Path) -> Result<PathBuf, TrashError> {
    if path.as_os_str().is_empty() {
        return Err(map_trash_crate_error(
            path,
            trash::Error::CanonicalizePath {
                original: path.to_path_buf(),
            },
        ));
    }
    let target = if path.is_relative() {
        std::env::current_dir()
            .map_err(|err| TrashError::Io {
                path: path.display().to_string(),
                reason: format!("could not resolve current directory: {err}"),
            })?
            .join(path)
    } else {
        path.to_path_buf()
    };
    let parent = target
        .parent()
        .ok_or_else(|| map_trash_crate_error(path, trash::Error::TargetedRoot))?;
    let canonical_parent = parent.canonicalize().map_err(|_| {
        map_trash_crate_error(
            path,
            trash::Error::CanonicalizePath {
                original: parent.to_path_buf(),
            },
        )
    })?;
    Ok(match target.file_name() {
        Some(file_name) => canonical_parent.join(file_name),
        None => canonical_parent,
    })
}

#[cfg(target_os = "linux")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LinuxEntryIdentity {
    device: u64,
    inode: u64,
    kind: u32,
}

#[cfg(target_os = "linux")]
struct HeldLinuxEntry {
    _handle: std::os::fd::OwnedFd,
    identity: LinuxEntryIdentity,
}

#[cfg(target_os = "linux")]
fn hold_linux_entry(path: &Path) -> Result<HeldLinuxEntry, String> {
    use std::os::fd::{AsRawFd, FromRawFd};
    use std::os::unix::ffi::OsStrExt;

    let path = std::ffi::CString::new(path.as_os_str().as_bytes())
        .map_err(|_| "source path contains an interior NUL byte".to_string())?;
    // SAFETY: `path` is a live NUL-terminated buffer. O_PATH obtains a stable
    // reference to the directory entry without reading it, while O_NOFOLLOW
    // makes a symlink descriptor refer to the link itself.
    let raw_fd = unsafe {
        libc::open(
            path.as_ptr(),
            libc::O_PATH | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    if raw_fd < 0 {
        return Err(format!(
            "could not hold exact source identity: {}",
            std::io::Error::last_os_error()
        ));
    }
    // SAFETY: `open` returned a fresh owned descriptor above.
    let handle = unsafe { std::os::fd::OwnedFd::from_raw_fd(raw_fd) };
    let mut stat = std::mem::MaybeUninit::<libc::stat>::uninit();
    // SAFETY: `stat` points to writable storage and `handle` remains live.
    if unsafe { libc::fstat(handle.as_raw_fd(), stat.as_mut_ptr()) } != 0 {
        return Err(format!(
            "could not inspect held source identity: {}",
            std::io::Error::last_os_error()
        ));
    }
    // SAFETY: successful `fstat` initialized the full structure.
    let stat = unsafe { stat.assume_init() };
    Ok(HeldLinuxEntry {
        _handle: handle,
        identity: LinuxEntryIdentity {
            device: stat.st_dev,
            inode: stat.st_ino,
            kind: stat.st_mode & libc::S_IFMT,
        },
    })
}

#[cfg(target_os = "linux")]
fn linux_entry_identity(path: &Path) -> Result<LinuxEntryIdentity, String> {
    use std::os::unix::fs::MetadataExt;

    let metadata = fs::symlink_metadata(path)
        .map_err(|err| format!("could not inspect candidate trash data: {err}"))?;
    Ok(LinuxEntryIdentity {
        device: metadata.dev(),
        inode: metadata.ino(),
        kind: metadata.mode() & libc::S_IFMT,
    })
}

#[cfg(target_os = "linux")]
fn discover_native_receipt(
    original_path: &Path,
    platform: NativeTrashPlatform,
    held_entry: Result<&HeldLinuxEntry, &str>,
    before: Result<&[trash::TrashItem], &str>,
    after: Result<&[trash::TrashItem], &str>,
) -> Result<NativeTrashReceipt, String> {
    let before = before.map_err(|err| {
        bounded_unavailable_reason(format!(
            "native trash inventory before moving was unavailable ({err}); recover the item from the OS trash"
        ))
    })?;
    let after = after.map_err(|err| {
        bounded_unavailable_reason(format!(
            "native trash inventory after moving was unavailable ({err}); recover the item from the OS trash"
        ))
    })?;
    let held_entry = held_entry.map_err(|err| {
        bounded_unavailable_reason(format!(
            "native trash moved the item, but its exact source kernel identity was unavailable ({err}); recover it from the OS trash"
        ))
    })?;

    let mut candidates = after.iter().filter(|item| {
        if item.original_path() != original_path
            || before.iter().any(|old_item| old_item.id == item.id)
        {
            return false;
        }
        let Ok(paths) = freedesktop_trash_paths(item) else {
            return false;
        };
        matches!(
            linux_entry_identity(&paths.data),
            Ok(identity) if identity == held_entry.identity
        )
    });
    let Some(candidate) = candidates.next() else {
        return Err(bounded_unavailable_reason(
            "native trash moved the item, but no new candidate matched its held kernel identity; recover it from the OS trash"
                .to_string(),
        ));
    };
    if candidates.next().is_some() {
        return Err(bounded_unavailable_reason(
            "native trash moved the item, but multiple new candidates matched its held kernel identity; recover it from the OS trash"
                .to_string(),
        ));
    }
    Ok(NativeTrashReceipt::from_item(platform, candidate))
}

#[cfg(target_os = "linux")]
struct FreedesktopTrashPaths {
    info: PathBuf,
    data: PathBuf,
}

#[cfg(target_os = "linux")]
fn freedesktop_trash_paths(
    item: &trash::TrashItem,
) -> Result<FreedesktopTrashPaths, TrashRestoreError> {
    use std::ffi::OsStr;
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    use std::path::Component;

    let info = PathBuf::from(&item.id);
    let has_only_absolute_normal_components = info
        .components()
        .all(|component| matches!(component, Component::RootDir | Component::Normal(_)));
    let Some(info_dir) = info.parent() else {
        return Err(TrashRestoreError::UnsupportedReceipt {
            reason: "native trash receipt ID is not an absolute Freedesktop trashinfo path"
                .to_string(),
        });
    };
    let Some(trash_root) = info_dir.parent() else {
        return Err(TrashRestoreError::UnsupportedReceipt {
            reason: "native trash receipt ID has no Freedesktop trash root".to_string(),
        });
    };
    let Some(info_name) = info.file_name() else {
        return Err(TrashRestoreError::UnsupportedReceipt {
            reason: "native trash receipt ID has no trashinfo filename".to_string(),
        });
    };
    let suffix = b".trashinfo";
    let Some(data_name) = info_name.as_bytes().strip_suffix(suffix) else {
        return Err(TrashRestoreError::UnsupportedReceipt {
            reason: "native trash receipt ID does not end in .trashinfo".to_string(),
        });
    };
    if !info.is_absolute()
        || !has_only_absolute_normal_components
        || info_dir.file_name() != Some(OsStr::new("info"))
        || data_name.is_empty()
    {
        return Err(TrashRestoreError::UnsupportedReceipt {
            reason:
                "native trash receipt ID does not have the expected .../info/<name>.trashinfo shape"
                    .to_string(),
        });
    }

    let data = trash_root
        .join("files")
        .join(std::ffi::OsString::from_vec(data_name.to_vec()));
    Ok(FreedesktopTrashPaths { info, data })
}

#[cfg(target_os = "linux")]
fn select_native_restore_item(
    receipt: &NativeTrashReceipt,
    inventory: &[trash::TrashItem],
) -> Result<trash::TrashItem, TrashRestoreError> {
    let mut exact_ids = inventory.iter().filter(|item| item.id == receipt.id);
    let Some(item) = exact_ids.next() else {
        return Err(TrashRestoreError::MissingOrSpent {
            path: receipt.original_path().display().to_string(),
        });
    };
    if exact_ids.next().is_some() {
        return Err(TrashRestoreError::Ambiguous {
            path: receipt.original_path().display().to_string(),
        });
    }
    if !receipt.matches_item(item) {
        return Err(TrashRestoreError::UnsupportedReceipt {
            reason: "native trash item ID no longer matches the receipt metadata".to_string(),
        });
    }
    Ok(item.clone())
}

#[cfg(target_os = "linux")]
fn restore_selected_native_item_with<BeforePublish, RemoveInfo>(
    item: &trash::TrashItem,
    original_path: &Path,
    before_publish: BeforePublish,
    remove_info: RemoveInfo,
) -> Result<(), TrashRestoreError>
where
    BeforePublish: FnOnce() -> std::io::Result<()>,
    RemoveInfo: FnOnce(&Path) -> std::io::Result<()>,
{
    if item.original_path() != original_path {
        return Err(TrashRestoreError::UnsupportedReceipt {
            reason: "native trash item does not match the receipt original path".to_string(),
        });
    }
    let paths = freedesktop_trash_paths(item)?;
    match fs::symlink_metadata(&paths.data) {
        Ok(_) => {}
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Err(TrashRestoreError::MissingOrSpent {
                path: original_path.display().to_string(),
            });
        }
        Err(err) => {
            return Err(TrashRestoreError::Io {
                path: original_path.display().to_string(),
                reason: format!("could not inspect exact trash data: {err}"),
            });
        }
    }
    if let Some(parent) = original_path.parent() {
        fs::create_dir_all(parent).map_err(|err| TrashRestoreError::Io {
            path: original_path.display().to_string(),
            reason: format!("could not create the original parent: {err}"),
        })?;
    }
    before_publish().map_err(|err| TrashRestoreError::Io {
        path: original_path.display().to_string(),
        reason: format!("restore publication hook failed: {err}"),
    })?;

    crate::rename_no_replace(&paths.data, original_path).map_err(|err| {
        if err.kind() == std::io::ErrorKind::AlreadyExists
            || err.raw_os_error() == Some(libc::ENOTEMPTY)
        {
            TrashRestoreError::Collision {
                path: original_path.display().to_string(),
            }
        } else {
            TrashRestoreError::Io {
                path: original_path.display().to_string(),
                reason: format!("could not atomically publish exact trash data: {err}"),
            }
        }
    })?;

    match remove_info(&paths.info) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(cleanup_error) => match crate::rename_no_replace(original_path, &paths.data) {
            Ok(()) => Err(TrashRestoreError::Io {
                path: original_path.display().to_string(),
                reason: format!(
                    "could not remove exact trash metadata ({cleanup_error}); restored data was returned to trash for a safe retry"
                ),
            }),
            Err(_) => {
                // Publication has settled at the requested path. Report success
                // so callers consume the receipt instead of retrying against
                // metadata whose data entry could no longer be rolled back.
                Ok(())
            }
        },
    }
}

#[cfg(target_os = "linux")]
fn restore_native_receipt(receipt: &TrashReceipt) -> Result<(), TrashRestoreError> {
    let native = match &receipt.backend {
        ReceiptBackend::Native(native) => native,
        ReceiptBackend::Fake { .. } => {
            return Err(TrashRestoreError::UnsupportedReceipt {
                reason: "receipt belongs to the fake trash backend".to_string(),
            });
        }
        ReceiptBackend::Unsupported { backend, .. } => {
            return Err(TrashRestoreError::UnsupportedReceipt {
                reason: format!("receipt belongs to unsupported `{backend}` backend or platform"),
            });
        }
    };
    if native.platform != NativeTrashPlatform::current() {
        return Err(TrashRestoreError::UnsupportedReceipt {
            reason: "native trash receipt belongs to another platform".to_string(),
        });
    }
    if receipt.original_path != native.original_path() {
        return Err(TrashRestoreError::UnsupportedReceipt {
            reason: "native trash identity does not match its original path".to_string(),
        });
    }

    let inventory = trash::os_limited::list()
        .map_err(|err| map_native_restore_error(&receipt.original_path, err))?;
    let item = select_native_restore_item(native, &inventory)?;
    restore_selected_native_item_with(
        &item,
        &receipt.original_path,
        || Ok(()),
        |path| fs::remove_file(path),
    )
}

#[cfg(target_os = "linux")]
fn validate_native_receipt(receipt: &TrashReceipt) -> Result<(), TrashRestoreError> {
    let native = match &receipt.backend {
        ReceiptBackend::Native(native) => native,
        ReceiptBackend::Fake { .. } => {
            return Err(TrashRestoreError::UnsupportedReceipt {
                reason: "receipt belongs to the fake trash backend".to_string(),
            });
        }
        ReceiptBackend::Unsupported { backend, .. } => {
            return Err(TrashRestoreError::UnsupportedReceipt {
                reason: format!("receipt belongs to unsupported `{backend}` backend or platform"),
            });
        }
    };
    if native.platform != NativeTrashPlatform::current()
        || receipt.original_path != native.original_path()
    {
        return Err(TrashRestoreError::UnsupportedReceipt {
            reason: "native trash identity does not match its platform and original path"
                .to_string(),
        });
    }
    match fs::symlink_metadata(&receipt.original_path) {
        Ok(_) => {
            return Err(TrashRestoreError::Collision {
                path: receipt.original_path.display().to_string(),
            });
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(TrashRestoreError::Io {
                path: receipt.original_path.display().to_string(),
                reason: format!("could not inspect original path: {error}"),
            });
        }
    }
    let inventory = trash::os_limited::list()
        .map_err(|error| map_native_restore_error(&receipt.original_path, error))?;
    let item = select_native_restore_item(native, &inventory)?;
    if item.original_path() != receipt.original_path {
        return Err(TrashRestoreError::UnsupportedReceipt {
            reason: "native trash item does not match the receipt original path".to_string(),
        });
    }
    let paths = freedesktop_trash_paths(&item)?;
    match fs::symlink_metadata(&paths.data) {
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Err(TrashRestoreError::MissingOrSpent {
                path: receipt.original_path.display().to_string(),
            })
        }
        Err(error) => Err(TrashRestoreError::Io {
            path: receipt.original_path.display().to_string(),
            reason: format!("could not inspect exact trash data: {error}"),
        }),
    }
}

#[cfg(target_os = "linux")]
fn map_native_restore_error(path: &Path, err: trash::Error) -> TrashRestoreError {
    let path_display = path.display().to_string();
    match err {
        trash::Error::RestoreCollision { path, .. } => TrashRestoreError::Collision {
            path: path.display().to_string(),
        },
        trash::Error::RestoreTwins { path, .. } => TrashRestoreError::Ambiguous {
            path: path.display().to_string(),
        },
        trash::Error::TargetedRoot => TrashRestoreError::Refused {
            path: path_display,
            reason: "native trash refused to restore a filesystem root".to_string(),
        },
        trash::Error::Os { code, description } => TrashRestoreError::Refused {
            path: path_display,
            reason: format!("OS error {code}: {description}"),
        },
        trash::Error::Unknown { description } => TrashRestoreError::Refused {
            path: path_display,
            reason: description,
        },
        trash::Error::CouldNotAccess { target } => TrashRestoreError::Io {
            path: path_display,
            reason: format!("could not access `{target}` while restoring"),
        },
        trash::Error::CanonicalizePath { original } => TrashRestoreError::Io {
            path: path_display,
            reason: format!(
                "could not canonicalize `{}` while restoring",
                original.display()
            ),
        },
        trash::Error::ConvertOsString { .. } => TrashRestoreError::Io {
            path: path_display,
            reason: "native trash could not represent a stored platform string".to_string(),
        },
        #[cfg(all(
            unix,
            not(target_os = "macos"),
            not(target_os = "ios"),
            not(target_os = "android")
        ))]
        trash::Error::FileSystem {
            path: fs_path,
            source,
        } => TrashRestoreError::Io {
            path: path_display,
            reason: format!("{}: {source}", fs_path.display()),
        },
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

/// Filesystem-backed trash double for tests: atomically stages the exact entry
/// in a private sibling directory, records the move, and can restore it.
#[derive(Debug)]
pub struct FakeTrash {
    inner: Mutex<FakeTrashState>,
    backend_id: u64,
    receipt_mode: FakeReceiptMode,
}

#[derive(Debug)]
enum FakeReceiptMode {
    Exact,
    Unavailable(String),
}

#[derive(Debug)]
struct FakeTrashState {
    next_item_id: u64,
    /// Staged files in successful move order, each with exact identity.
    staged: Vec<FakeTrashItem>,
    /// Paths that return [`TrashError::Refused`] without deleting.
    refuse: Vec<PathBuf>,
}

#[derive(Debug)]
struct FakeTrashItem {
    item_id: u64,
    original_path: PathBuf,
    storage_dir: PathBuf,
    storage_path: PathBuf,
}

impl Default for FakeTrash {
    fn default() -> Self {
        Self {
            inner: Mutex::new(FakeTrashState::default()),
            backend_id: NEXT_FAKE_BACKEND_ID.fetch_add(1, Ordering::Relaxed),
            receipt_mode: FakeReceiptMode::Exact,
        }
    }
}

impl Default for FakeTrashState {
    fn default() -> Self {
        Self {
            next_item_id: 1,
            staged: Vec::new(),
            refuse: Vec::new(),
        }
    }
}

impl FakeTrash {
    /// Empty fake with no refused paths and no recorded moves.
    pub fn new() -> Self {
        Self::default()
    }

    /// Fake that moves items successfully but cannot return exact receipts.
    pub fn without_receipts(reason: impl Into<String>) -> Self {
        let mut reason = reason.into();
        while reason.len() > MAX_UNAVAILABLE_REASON_BYTES {
            reason.pop();
        }
        if reason.trim().is_empty() {
            reason = "exact trash item identity is unavailable; recover it from the OS trash"
                .to_string();
        }
        let mut fake = Self::default();
        fake.receipt_mode = FakeReceiptMode::Unavailable(reason);
        fake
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
        guard
            .staged
            .iter()
            .map(|item| item.original_path.clone())
            .collect()
    }

    fn create_storage_dir(
        &self,
        original_path: &Path,
        item_id: u64,
    ) -> Result<PathBuf, TrashError> {
        let path_display = original_path.display().to_string();
        let Some(parent) = original_path.parent() else {
            return Err(TrashError::Refused {
                path: path_display,
                reason: "FakeTrash cannot create sibling storage for this path".to_string(),
            });
        };
        let mut attempt = 0_u64;
        loop {
            // Keep the fake's exact restore payload in Helm's reserved staging
            // namespace. LocalProvider excludes this prefix from listings,
            // watches and VFS path resolution, just like a real trash backend
            // keeps its storage outside the browsed directory.
            let storage_dir = parent.join(format!(
                ".helm-staging.fake-trash-{:016x}-{item_id:016x}-{attempt:016x}",
                self.backend_id
            ));
            match fs::create_dir(&storage_dir) {
                Ok(()) => return Ok(storage_dir),
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                    let Some(next_attempt) = attempt.checked_add(1) else {
                        return Err(TrashError::Refused {
                            path: path_display,
                            reason: "FakeTrash private storage identity space is exhausted"
                                .to_string(),
                        });
                    };
                    attempt = next_attempt;
                }
                Err(err) => {
                    return Err(TrashError::Io {
                        path: path_display,
                        reason: format!("could not create private sibling storage: {err}"),
                    });
                }
            }
        }
    }

    fn move_to_trash_with_hook<BeforeMove>(
        &self,
        path: &Path,
        before_move: BeforeMove,
    ) -> Result<TrashMoveOutcome, TrashError>
    where
        BeforeMove: FnOnce() -> std::io::Result<()>,
    {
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

        let item_id = guard.next_item_id;
        let Some(next_item_id) = item_id.checked_add(1) else {
            return Err(TrashError::Refused {
                path: path_display,
                reason: "FakeTrash item identity space is exhausted".to_string(),
            });
        };
        let storage_dir = self.create_storage_dir(path, item_id)?;
        let storage_path = storage_dir.join("entry");
        if let Err(err) = before_move() {
            let _ = fs::remove_dir(&storage_dir);
            return Err(TrashError::Io {
                path: path_display,
                reason: format!("FakeTrash move hook failed: {err}"),
            });
        }
        if let Err(err) = crate::rename_no_replace(path, &storage_path) {
            let _ = fs::remove_dir(&storage_dir);
            return Err(TrashError::Io {
                path: path_display,
                reason: format!("could not atomically stage exact entry: {err}"),
            });
        }

        let original_path = path.to_path_buf();
        guard.next_item_id = next_item_id;
        guard.staged.push(FakeTrashItem {
            item_id,
            original_path: original_path.clone(),
            storage_dir,
            storage_path,
        });
        Ok(match &self.receipt_mode {
            FakeReceiptMode::Exact => TrashMoveOutcome::Restorable(TrashReceipt::fake(
                original_path,
                self.backend_id,
                item_id,
            )),
            FakeReceiptMode::Unavailable(reason) => TrashMoveOutcome::MovedWithoutReceipt {
                reason: reason.clone(),
            },
        })
    }

    /// Put a uniquely matching trashed path back at its original location.
    ///
    /// This compatibility helper refuses when more than one staged item has
    /// the same original path. New code should keep the exact [`TrashReceipt`]
    /// and call [`Trash::restore`].
    ///
    /// # Errors
    ///
    /// A typed [`TrashRestoreError`] if the path is absent, ambiguous,
    /// occupied, or cannot be written.
    pub fn restore_path(&self, path: &Path) -> Result<(), TrashRestoreError> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut matches = guard
            .staged
            .iter()
            .enumerate()
            .filter(|(_, item)| item.original_path == path)
            .map(|(index, _)| index);
        let Some(index) = matches.next() else {
            return Err(TrashRestoreError::MissingOrSpent {
                path: path.display().to_string(),
            });
        };
        if matches.next().is_some() {
            return Err(TrashRestoreError::Ambiguous {
                path: path.display().to_string(),
            });
        }
        Self::restore_index(&mut guard, index)
    }

    fn restore_index(state: &mut FakeTrashState, index: usize) -> Result<(), TrashRestoreError> {
        let item = &state.staged[index];
        let path_display = item.original_path.display().to_string();
        match crate::rename_no_replace(&item.storage_path, &item.original_path) {
            Ok(()) => {}
            Err(err) if no_replace_destination_occupied(&err) => {
                return Err(TrashRestoreError::Collision { path: path_display });
            }
            Err(err) => {
                return Err(TrashRestoreError::Io {
                    path: path_display,
                    reason: format!("could not atomically restore exact entry: {err}"),
                });
            }
        }
        let item = state.staged.remove(index);
        // The entry has settled at its original path. Empty-directory cleanup
        // is best effort and never turns success into an unsafe retry.
        let _ = fs::remove_dir(&item.storage_dir);
        Ok(())
    }
}

fn no_replace_destination_occupied(err: &std::io::Error) -> bool {
    if err.kind() == std::io::ErrorKind::AlreadyExists {
        return true;
    }
    #[cfg(unix)]
    {
        err.raw_os_error() == Some(libc::ENOTEMPTY)
    }
    #[cfg(not(unix))]
    {
        false
    }
}

fn remove_fake_staged_entry(path: &Path) {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return;
    };
    if metadata.file_type().is_dir() {
        let _ = fs::remove_dir_all(path);
    } else {
        let _ = fs::remove_file(path);
    }
}

impl Drop for FakeTrash {
    fn drop(&mut self) {
        let state = self
            .inner
            .get_mut()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        for item in state.staged.drain(..) {
            remove_fake_staged_entry(&item.storage_path);
            let _ = fs::remove_dir(&item.storage_dir);
        }
    }
}

impl Trash for FakeTrash {
    fn move_to_trash(&self, path: &Path) -> Result<TrashMoveOutcome, TrashError> {
        self.move_to_trash_with_hook(path, || Ok(()))
    }

    fn restore(&self, receipt: &TrashReceipt) -> Result<(), TrashRestoreError> {
        let (backend_id, item_id) = match receipt.backend {
            ReceiptBackend::Fake {
                backend_id,
                item_id,
            } => (backend_id, item_id),
            #[cfg(target_os = "linux")]
            ReceiptBackend::Native(_) => {
                return Err(TrashRestoreError::UnsupportedReceipt {
                    reason: "receipt belongs to the native OS trash backend".to_string(),
                });
            }
            ReceiptBackend::Unsupported { ref backend, .. } => {
                return Err(TrashRestoreError::UnsupportedReceipt {
                    reason: format!("receipt belongs to `{backend}` backend"),
                });
            }
        };
        if backend_id != self.backend_id {
            return Err(TrashRestoreError::UnsupportedReceipt {
                reason: "receipt belongs to a different FakeTrash backend".to_string(),
            });
        }

        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(index) = guard.staged.iter().position(|item| item.item_id == item_id) else {
            return Err(TrashRestoreError::MissingOrSpent {
                path: receipt.original_path.display().to_string(),
            });
        };
        if guard.staged[index].original_path != receipt.original_path {
            return Err(TrashRestoreError::UnsupportedReceipt {
                reason: "receipt identity does not match its original path".to_string(),
            });
        }
        Self::restore_index(&mut guard, index)
    }

    fn validate_restore(&self, receipt: &TrashReceipt) -> Result<(), TrashRestoreError> {
        let (backend_id, item_id) = match receipt.backend {
            ReceiptBackend::Fake {
                backend_id,
                item_id,
            } => (backend_id, item_id),
            #[cfg(target_os = "linux")]
            ReceiptBackend::Native(_) => {
                return Err(TrashRestoreError::UnsupportedReceipt {
                    reason: "receipt belongs to the native OS trash backend".to_string(),
                });
            }
            ReceiptBackend::Unsupported { ref backend, .. } => {
                return Err(TrashRestoreError::UnsupportedReceipt {
                    reason: format!("receipt belongs to `{backend}` backend"),
                });
            }
        };
        if backend_id != self.backend_id {
            return Err(TrashRestoreError::UnsupportedReceipt {
                reason: "receipt belongs to a different FakeTrash backend".to_string(),
            });
        }
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(item) = guard.staged.iter().find(|item| item.item_id == item_id) else {
            return Err(TrashRestoreError::MissingOrSpent {
                path: receipt.original_path.display().to_string(),
            });
        };
        if item.original_path != receipt.original_path {
            return Err(TrashRestoreError::UnsupportedReceipt {
                reason: "receipt identity does not match its original path".to_string(),
            });
        }
        match fs::symlink_metadata(&item.original_path) {
            Ok(_) => Err(TrashRestoreError::Collision {
                path: item.original_path.display().to_string(),
            }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(TrashRestoreError::Io {
                path: item.original_path.display().to_string(),
                reason: format!("could not inspect original path: {error}"),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "linux")]
    use std::ffi::OsString;
    use std::fs;
    use std::path::PathBuf;

    #[cfg(target_os = "linux")]
    fn native_item(
        id: impl Into<OsString>,
        name: impl Into<OsString>,
        original_parent: impl Into<PathBuf>,
        time_deleted: i64,
    ) -> trash::TrashItem {
        trash::TrashItem {
            id: id.into(),
            name: name.into(),
            original_parent: original_parent.into(),
            time_deleted,
        }
    }

    #[test]
    fn fake_trash_atomic_move_stages_entry_at_rename_time() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("raced.txt");
        let moved_aside = dir.path().join("first-entry.txt");
        fs::write(&path, b"first entry").expect("write first entry");
        let trash = FakeTrash::new();

        let outcome = trash
            .move_to_trash_with_hook(&path, || {
                fs::rename(&path, &moved_aside)?;
                fs::write(&path, b"replacement at rename time")
            })
            .expect("atomic fake trash move");
        let TrashMoveOutcome::Restorable(receipt) = outcome else {
            panic!("exact fake must return a receipt");
        };

        assert_eq!(
            fs::read(&moved_aside).expect("read original entry"),
            b"first entry"
        );
        assert!(!path.exists(), "entry at rename time must be staged");

        trash.restore(&receipt).expect("restore exact staged entry");
        assert_eq!(
            fs::read(&path).expect("read restored replacement"),
            b"replacement at rename time"
        );
    }

    #[cfg(unix)]
    #[test]
    fn fake_trash_preserves_exact_entry_kind_and_shape() {
        use std::os::unix::ffi::OsStringExt;
        use std::os::unix::fs::{symlink, PermissionsExt};

        let dir = tempfile::tempdir().expect("tempdir");
        let trash = FakeTrash::new();

        let tree = dir.path().join("tree");
        fs::create_dir(&tree).expect("create tree");
        fs::create_dir(tree.join("nested")).expect("create nested directory");
        fs::write(tree.join("nested/child.bin"), b"nested bytes").expect("write nested file");
        fs::set_permissions(&tree, fs::Permissions::from_mode(0o750)).expect("set tree mode");
        let tree_receipt = match trash.move_to_trash(&tree).expect("trash directory") {
            TrashMoveOutcome::Restorable(receipt) => receipt,
            TrashMoveOutcome::MovedWithoutReceipt { reason } => {
                panic!("exact fake returned no directory receipt: {reason}")
            }
        };
        trash.restore(&tree_receipt).expect("restore directory");
        assert_eq!(
            fs::read(tree.join("nested/child.bin")).expect("read nested file"),
            b"nested bytes"
        );
        assert_eq!(
            fs::metadata(&tree)
                .expect("tree metadata")
                .permissions()
                .mode()
                & 0o777,
            0o750
        );

        let broken = dir.path().join("broken-link");
        let missing_target = dir.path().join("missing-target");
        symlink(&missing_target, &broken).expect("create broken symlink");
        let link_receipt = match trash.move_to_trash(&broken).expect("trash broken symlink") {
            TrashMoveOutcome::Restorable(receipt) => receipt,
            TrashMoveOutcome::MovedWithoutReceipt { reason } => {
                panic!("exact fake returned no symlink receipt: {reason}")
            }
        };
        trash
            .restore(&link_receipt)
            .expect("restore broken symlink");
        assert_eq!(
            fs::read_link(&broken).expect("read restored link"),
            missing_target
        );

        let non_utf8 = dir
            .path()
            .join(std::ffi::OsString::from_vec(b"entry-\xff".to_vec()));
        fs::write(&non_utf8, b"non-UTF-8 name").expect("write non-UTF-8 fixture");
        let name_receipt = match trash
            .move_to_trash(&non_utf8)
            .expect("trash non-UTF-8 path")
        {
            TrashMoveOutcome::Restorable(receipt) => receipt,
            TrashMoveOutcome::MovedWithoutReceipt { reason } => {
                panic!("exact fake returned no non-UTF-8 receipt: {reason}")
            }
        };
        trash
            .restore(&name_receipt)
            .expect("restore non-UTF-8 path");
        assert_eq!(
            fs::read(&non_utf8).expect("read non-UTF-8 fixture"),
            b"non-UTF-8 name"
        );
    }

    #[test]
    fn fake_trash_drop_removes_only_its_owned_staged_storage() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("drop-cleanup.txt");
        fs::write(&path, b"discarded fake trash entry").expect("write fixture");
        let trash = FakeTrash::new();
        trash.move_to_trash(&path).expect("stage exact entry");
        let storage_dir = {
            let guard = trash
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            guard.staged[0].storage_dir.clone()
        };
        assert!(
            storage_dir.is_dir(),
            "private storage must exist while staged"
        );

        drop(trash);

        assert!(
            fs::symlink_metadata(&storage_dir).is_err(),
            "drop must clean its exact staged entry and empty owned directory"
        );
    }

    #[test]
    fn fake_trash_settled_restore_does_not_delete_unknown_cleanup_blocker() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("settled-cleanup.txt");
        fs::write(&path, b"restored bytes").expect("write fixture");
        let trash = FakeTrash::new();
        let receipt = match trash.move_to_trash(&path).expect("stage exact entry") {
            TrashMoveOutcome::Restorable(receipt) => receipt,
            TrashMoveOutcome::MovedWithoutReceipt { reason } => {
                panic!("exact fake returned no receipt: {reason}")
            }
        };
        let storage_dir = {
            let guard = trash
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            guard.staged[0].storage_dir.clone()
        };
        let cleanup_blocker = storage_dir.join("not-owned-by-fake-trash");
        fs::write(&cleanup_blocker, b"leave me alone").expect("write cleanup blocker");

        trash
            .restore(&receipt)
            .expect("restore settles before cleanup");
        assert_eq!(
            fs::read(&path).expect("read restored entry"),
            b"restored bytes"
        );
        assert_eq!(
            fs::read(&cleanup_blocker).expect("read cleanup blocker"),
            b"leave me alone"
        );
        assert!(matches!(
            trash.restore(&receipt),
            Err(TrashRestoreError::MissingOrSpent { .. })
        ));

        drop(trash);
        assert_eq!(
            fs::read(&cleanup_blocker).expect("drop must not delete unknown blocker"),
            b"leave me alone"
        );
        fs::remove_file(&cleanup_blocker).expect("remove blocker fixture");
        fs::remove_dir(&storage_dir).expect("remove leftover fixture directory");
    }

    #[cfg(unix)]
    #[test]
    fn fake_trash_restore_refuses_broken_symlink_and_keeps_exact_entry() {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("collision.txt");
        fs::write(&path, b"trashed bytes").expect("write fixture");
        let trash = FakeTrash::new();
        let receipt = match trash.move_to_trash(&path).expect("stage exact entry") {
            TrashMoveOutcome::Restorable(receipt) => receipt,
            TrashMoveOutcome::MovedWithoutReceipt { reason } => {
                panic!("exact fake returned no receipt: {reason}")
            }
        };
        let missing_target = dir.path().join("missing-target");
        symlink(&missing_target, &path).expect("create broken symlink occupant");

        let collision = trash
            .restore(&receipt)
            .expect_err("broken symlink must occupy the original path");

        assert!(matches!(collision, TrashRestoreError::Collision { .. }));
        assert_eq!(fs::read_link(&path).expect("read occupant"), missing_target);
        fs::remove_file(&path).expect("remove broken symlink occupant");
        trash.restore(&receipt).expect("retry exact restore");
        assert_eq!(
            fs::read(&path).expect("read restored entry"),
            b"trashed bytes"
        );
    }

    #[test]
    fn windows_trash_undo_policy_requires_manual_recovery() {
        let NativeTrashUndoPolicy::ManualRecovery(reason) = native_trash_undo_policy("windows")
        else {
            panic!("Windows trash must never arm programmatic undo");
        };

        assert!(
            reason.contains("exact safe programmatic restore is unavailable"),
            "reason must explain why Helm cannot undo: {reason}"
        );
        assert!(
            reason.contains("Recycle Bin"),
            "reason must point to manual recovery: {reason}"
        );
        assert!(
            reason.len() <= MAX_UNAVAILABLE_REASON_BYTES,
            "reason must remain bounded: {reason}"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn windows_trash_restore_policy_rejects_persisted_native_receipt() {
        let parent = PathBuf::from("/home/helm/Documents");
        let item = native_item("older-build-id", "report.txt", &parent, 42);
        let receipt = TrashReceipt::native(
            parent.join("report.txt"),
            NativeTrashReceipt::from_item(NativeTrashPlatform::current(), &item),
        );
        let policy = native_trash_undo_policy("windows");

        let error = restore_native_receipt_with_policy(&receipt, policy)
            .expect_err("Windows must reject even a valid persisted native receipt");

        assert!(matches!(
            error,
            TrashRestoreError::UnsupportedReceipt { reason }
                if reason == WINDOWS_TRASH_UNDO_UNAVAILABLE
        ));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_atomic_restore_collision_preserves_both_sides_and_retries() {
        let dir = tempfile::tempdir().expect("tempdir");
        let trash_root = dir.path().join("trash");
        let info_dir = trash_root.join("info");
        let files_dir = trash_root.join("files");
        fs::create_dir_all(&info_dir).expect("create info directory");
        fs::create_dir_all(&files_dir).expect("create files directory");
        let info_path = info_dir.join("stored-name.trashinfo");
        let trash_data = files_dir.join("stored-name");
        fs::write(&info_path, b"[Trash Info]\n").expect("write trash metadata");
        fs::write(&trash_data, b"trashed bytes").expect("write trash data");

        let original_parent = dir.path().join("restore-here");
        let original_path = original_parent.join("report.txt");
        let item = native_item(&info_path, "report.txt", &original_parent, 42);

        let collision = restore_selected_native_item_with(
            &item,
            &original_path,
            || fs::write(&original_path, b"concurrent occupant"),
            |path| fs::remove_file(path),
        )
        .expect_err("the last-moment occupant must win without replacement");

        assert!(matches!(collision, TrashRestoreError::Collision { .. }));
        assert_eq!(
            fs::read(&original_path).expect("read occupant"),
            b"concurrent occupant"
        );
        assert_eq!(
            fs::read(&trash_data).expect("read preserved trash data"),
            b"trashed bytes"
        );
        assert!(info_path.is_file(), "exact metadata must remain for retry");

        fs::remove_file(&original_path).expect("free original path");
        restore_selected_native_item_with(
            &item,
            &original_path,
            || Ok(()),
            |path| fs::remove_file(path),
        )
        .expect("retry with a vacant destination must restore");

        assert_eq!(
            fs::read(&original_path).expect("read restored data"),
            b"trashed bytes"
        );
        assert!(
            !trash_data.exists(),
            "trash data must have moved exactly once"
        );
        assert!(
            !info_path.exists(),
            "exact metadata must be removed after restore"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_atomic_restore_rejects_malformed_id_without_lossy_conversion() {
        use std::os::unix::ffi::{OsStrExt, OsStringExt};

        let malformed = [
            PathBuf::from("relative/info/item.trashinfo"),
            PathBuf::from("/trash/not-info/item.trashinfo"),
            PathBuf::from("/trash/files/../info/item.trashinfo"),
            PathBuf::from("/trash/info/.trashinfo"),
        ];
        for id in malformed {
            let item = native_item(id, "report.txt", "/restore", 42);
            assert!(
                matches!(
                    freedesktop_trash_paths(&item),
                    Err(TrashRestoreError::UnsupportedReceipt { .. })
                ),
                "malformed ID must fail closed: {:?}",
                item.id
            );
        }

        let mut id = b"/trash/info/stored-".to_vec();
        id.push(0xff);
        id.extend_from_slice(b".trashinfo");
        let item = native_item(
            std::ffi::OsString::from_vec(id),
            "report.txt",
            "/restore",
            42,
        );
        let paths = freedesktop_trash_paths(&item).expect("non-UTF-8 ID must stay supported");

        assert_eq!(
            paths
                .data
                .file_name()
                .expect("derived data name")
                .as_bytes(),
            b"stored-\xff"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_atomic_restore_metadata_cleanup_failure_rolls_back_for_retry() {
        let dir = tempfile::tempdir().expect("tempdir");
        let info_dir = dir.path().join("trash/info");
        let files_dir = dir.path().join("trash/files");
        fs::create_dir_all(&info_dir).expect("create info directory");
        fs::create_dir_all(&files_dir).expect("create files directory");
        let info_path = info_dir.join("stored.trashinfo");
        let trash_data = files_dir.join("stored");
        fs::write(&info_path, b"exact metadata").expect("write metadata");
        fs::write(&trash_data, b"trashed bytes").expect("write data");

        let original_parent = dir.path().join("restore-here");
        let original_path = original_parent.join("report.txt");
        let item = native_item(&info_path, "report.txt", &original_parent, 42);

        let cleanup_error = restore_selected_native_item_with(
            &item,
            &original_path,
            || Ok(()),
            |_| {
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "injected metadata cleanup refusal",
                ))
            },
        )
        .expect_err("safe rollback must report that restore needs a retry");

        assert!(matches!(cleanup_error, TrashRestoreError::Io { .. }));
        assert!(
            !original_path.exists(),
            "failed cleanup must roll data back"
        );
        assert_eq!(
            fs::read(&trash_data).expect("read rolled-back data"),
            b"trashed bytes"
        );
        assert_eq!(
            fs::read(&info_path).expect("read exact metadata"),
            b"exact metadata"
        );

        restore_selected_native_item_with(
            &item,
            &original_path,
            || Ok(()),
            |path| fs::remove_file(path),
        )
        .expect("retry must restore after cleanup works");
        assert_eq!(
            fs::read(&original_path).expect("read restored data"),
            b"trashed bytes"
        );
        assert!(!info_path.exists(), "only exact metadata must be removed");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_atomic_restore_settles_success_when_cleanup_cannot_roll_back() {
        let dir = tempfile::tempdir().expect("tempdir");
        let info_dir = dir.path().join("trash/info");
        let files_dir = dir.path().join("trash/files");
        fs::create_dir_all(&info_dir).expect("create info directory");
        fs::create_dir_all(&files_dir).expect("create files directory");
        let info_path = info_dir.join("stored.trashinfo");
        let trash_data = files_dir.join("stored");
        fs::write(&info_path, b"exact metadata").expect("write metadata");
        fs::write(&trash_data, b"trashed bytes").expect("write data");

        let original_parent = dir.path().join("restore-here");
        let original_path = original_parent.join("report.txt");
        let item = native_item(&info_path, "report.txt", &original_parent, 42);

        restore_selected_native_item_with(
            &item,
            &original_path,
            || Ok(()),
            |_| {
                fs::write(&trash_data, b"unexpected replacement")?;
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "injected metadata cleanup refusal",
                ))
            },
        )
        .expect("settled publication must consume the receipt instead of inviting a retry");

        assert_eq!(
            fs::read(&original_path).expect("read settled restore"),
            b"trashed bytes"
        );
        assert_eq!(
            fs::read(&trash_data).expect("read rollback blocker"),
            b"unexpected replacement"
        );
        assert!(
            info_path.is_file(),
            "failed metadata cleanup is an OS-trash orphan, not a retryable Helm restore"
        );
    }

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

        trash.restore_path(&path).expect("restore after trash");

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
            fn move_to_trash(&self, path: &Path) -> Result<TrashMoveOutcome, TrashError> {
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

    #[cfg(target_os = "linux")]
    #[test]
    fn os_receipt_discovers_one_new_exact_item_and_excludes_old_twin() {
        let dir = tempfile::tempdir().expect("tempdir");
        let parent = dir.path().join("original");
        fs::create_dir(&parent).expect("create original parent");
        let original = parent.join("report.txt");
        fs::write(&original, b"exact source").expect("write source");
        let held = hold_linux_entry(&original).expect("hold source");
        let info_dir = dir.path().join("trash/info");
        let files_dir = dir.path().join("trash/files");
        fs::create_dir_all(&info_dir).expect("create info directory");
        fs::create_dir_all(&files_dir).expect("create files directory");
        let old_info = info_dir.join("old-id.trashinfo");
        let new_info = info_dir.join("new-id.trashinfo");
        let unrelated_info = info_dir.join("other-id.trashinfo");
        fs::write(&old_info, b"old metadata").expect("write old metadata");
        fs::write(&new_info, b"new metadata").expect("write new metadata");
        fs::write(&unrelated_info, b"other metadata").expect("write other metadata");
        fs::write(files_dir.join("old-id"), b"old twin").expect("write old twin");
        fs::rename(&original, files_dir.join("new-id")).expect("rename exact source");
        fs::write(files_dir.join("other-id"), b"unrelated").expect("write unrelated");
        let old_twin = native_item(&old_info, "report.txt", &parent, 10);
        let new_exact = native_item(&new_info, "report.txt", &parent, 20);
        let unrelated = native_item(&unrelated_info, "other.txt", &parent, 30);
        let before = vec![old_twin.clone()];
        let after = vec![old_twin, unrelated, new_exact.clone()];

        let receipt = discover_native_receipt(
            &original,
            NativeTrashPlatform::current(),
            Ok(&held),
            Ok(&before),
            Ok(&after),
        )
        .expect("one new exact item must yield a receipt");

        assert_eq!(receipt.id, new_exact.id);
        assert_eq!(receipt.name, new_exact.name);
        assert_eq!(receipt.original_parent, new_exact.original_parent);
        assert_eq!(receipt.time_deleted, new_exact.time_deleted);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn os_receipt_identity_rejects_same_path_different_inode() {
        let dir = tempfile::tempdir().expect("tempdir");
        let original_parent = dir.path().join("original");
        fs::create_dir(&original_parent).expect("create original parent");
        let original = original_parent.join("report.txt");
        fs::write(&original, b"entry Helm asked to trash").expect("write source");
        let held = hold_linux_entry(&original).expect("hold exact source identity");

        let info_dir = dir.path().join("trash/info");
        let files_dir = dir.path().join("trash/files");
        fs::create_dir_all(&info_dir).expect("create info directory");
        fs::create_dir_all(&files_dir).expect("create files directory");
        let info = info_dir.join("new-id.trashinfo");
        fs::write(&info, b"[Trash Info]\n").expect("write metadata");
        fs::write(files_dir.join("new-id"), b"different concurrent inode")
            .expect("write different candidate");
        let candidate = native_item(&info, "report.txt", &original_parent, 42);
        let before: Vec<trash::TrashItem> = Vec::new();
        let after = vec![candidate];

        let reason = discover_native_receipt(
            &original,
            NativeTrashPlatform::current(),
            Ok(&held),
            Ok(&before),
            Ok(&after),
        )
        .expect_err("same path and new ID must not substitute for the held inode");

        assert!(
            reason.contains("kernel identity"),
            "reason must explain the safe downgrade: {reason}"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn os_receipt_identity_accepts_exact_renamed_directory_and_symlink() {
        use std::os::unix::ffi::OsStringExt;
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir().expect("tempdir");
        let info_dir = dir.path().join("trash/info");
        let files_dir = dir.path().join("trash/files");
        fs::create_dir_all(&info_dir).expect("create info directory");
        fs::create_dir_all(&files_dir).expect("create files directory");
        let empty: Vec<trash::TrashItem> = Vec::new();

        let original_parent = dir.path().join("original");
        fs::create_dir(&original_parent).expect("create original parent");
        let tree = original_parent.join("tree");
        fs::create_dir(&tree).expect("create tree");
        fs::write(tree.join("child"), b"nested bytes").expect("write nested file");
        let held_tree = hold_linux_entry(&tree).expect("hold directory identity");
        let tree_info = info_dir.join("tree-id.trashinfo");
        fs::write(&tree_info, b"tree metadata").expect("write tree metadata");
        fs::rename(&tree, files_dir.join("tree-id")).expect("rename exact directory");
        let tree_item = native_item(&tree_info, "tree", &original_parent, 42);
        let tree_after = vec![tree_item.clone()];
        let tree_receipt = discover_native_receipt(
            &tree,
            NativeTrashPlatform::current(),
            Ok(&held_tree),
            Ok(&empty),
            Ok(&tree_after),
        )
        .expect("renamed directory identity must match");
        assert_eq!(tree_receipt.id, tree_item.id);

        let link_name = std::ffi::OsString::from_vec(b"broken-\xff".to_vec());
        let link = original_parent.join(&link_name);
        symlink(original_parent.join("missing-target"), &link).expect("create broken symlink");
        let held_link = hold_linux_entry(&link).expect("hold symlink without following");
        let info_name = std::ffi::OsString::from_vec(b"link-\xfe.trashinfo".to_vec());
        let data_name = std::ffi::OsString::from_vec(b"link-\xfe".to_vec());
        let link_info = info_dir.join(info_name);
        fs::write(&link_info, b"link metadata").expect("write link metadata");
        fs::rename(&link, files_dir.join(data_name)).expect("rename exact symlink");
        let link_item = native_item(&link_info, link_name, &original_parent, 43);
        let link_after = vec![link_item.clone()];
        let link_receipt = discover_native_receipt(
            &link,
            NativeTrashPlatform::current(),
            Ok(&held_link),
            Ok(&empty),
            Ok(&link_after),
        )
        .expect("renamed non-UTF-8 broken symlink identity must match");
        assert_eq!(link_receipt.id, link_item.id);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn os_receipt_identity_rejects_removed_or_substituted_candidate() {
        let dir = tempfile::tempdir().expect("tempdir");
        let original_parent = dir.path().join("original");
        fs::create_dir(&original_parent).expect("create original parent");
        let original = original_parent.join("report.txt");
        fs::write(&original, b"exact source").expect("write source");
        let held = hold_linux_entry(&original).expect("hold exact source");
        let info_dir = dir.path().join("trash/info");
        let files_dir = dir.path().join("trash/files");
        fs::create_dir_all(&info_dir).expect("create info directory");
        fs::create_dir_all(&files_dir).expect("create files directory");
        let info = info_dir.join("candidate.trashinfo");
        let data = files_dir.join("candidate");
        fs::write(&info, b"metadata").expect("write metadata");
        fs::rename(&original, &data).expect("rename exact source");
        let candidate = native_item(&info, "report.txt", &original_parent, 42);
        let before: Vec<trash::TrashItem> = Vec::new();
        let after = vec![candidate];

        fs::remove_file(&data).expect("remove exact candidate");
        assert!(
            discover_native_receipt(
                &original,
                NativeTrashPlatform::current(),
                Ok(&held),
                Ok(&before),
                Ok(&after),
            )
            .is_err(),
            "vanished exact candidate must be non-restorable"
        );

        fs::write(&data, b"substituted inode").expect("write substitute");
        assert!(
            discover_native_receipt(
                &original,
                NativeTrashPlatform::current(),
                Ok(&held),
                Ok(&before),
                Ok(&after),
            )
            .is_err(),
            "substituted same-path candidate must be non-restorable"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn os_receipt_discovery_refuses_missing_twins_and_inventory_failures() {
        let dir = tempfile::tempdir().expect("tempdir");
        let parent = dir.path().join("original");
        fs::create_dir(&parent).expect("create original parent");
        let original = parent.join("report.txt");
        fs::write(&original, b"exact source").expect("write source");
        let held = hold_linux_entry(&original).expect("hold source");
        let info_dir = dir.path().join("trash/info");
        let files_dir = dir.path().join("trash/files");
        fs::create_dir_all(&info_dir).expect("create info directory");
        fs::create_dir_all(&files_dir).expect("create files directory");
        let first_info = info_dir.join("first-new-id.trashinfo");
        let second_info = info_dir.join("second-new-id.trashinfo");
        fs::write(&first_info, b"first metadata").expect("write first metadata");
        fs::write(&second_info, b"second metadata").expect("write second metadata");
        let first_data = files_dir.join("first-new-id");
        fs::rename(&original, &first_data).expect("rename exact source");
        fs::hard_link(&first_data, files_dir.join("second-new-id"))
            .expect("create same-inode twin");
        let first = native_item(&first_info, "report.txt", &parent, 20);
        let second = native_item(&second_info, "report.txt", &parent, 21);
        let empty: Vec<trash::TrashItem> = Vec::new();
        let twins = vec![first, second];

        let missing = discover_native_receipt(
            &original,
            NativeTrashPlatform::current(),
            Ok(&held),
            Ok(&empty),
            Ok(&empty),
        )
        .expect_err("zero new exact items must not be guessed");
        assert!(
            missing.contains("held kernel identity"),
            "unexpected reason: {missing}"
        );

        let ambiguous = discover_native_receipt(
            &original,
            NativeTrashPlatform::current(),
            Ok(&held),
            Ok(&empty),
            Ok(&twins),
        )
        .expect_err("multiple new exact items must not be guessed");
        assert!(
            ambiguous.contains("multiple new candidates"),
            "unexpected reason: {ambiguous}"
        );

        let before_failed = discover_native_receipt(
            &original,
            NativeTrashPlatform::current(),
            Ok(&held),
            Err("pre-list refused"),
            Ok(&twins),
        )
        .expect_err("failed pre-list must never use the post-list alone");
        assert!(
            before_failed.contains("before moving"),
            "unexpected reason: {before_failed}"
        );

        let after_failed = discover_native_receipt(
            &original,
            NativeTrashPlatform::current(),
            Ok(&held),
            Ok(&empty),
            Err("post-list refused"),
        )
        .expect_err("failed post-list must be non-restorable");
        assert!(
            after_failed.contains("after moving"),
            "unexpected reason: {after_failed}"
        );

        let identity_failed = discover_native_receipt(
            &original,
            NativeTrashPlatform::current(),
            Err("O_PATH open refused"),
            Ok(&empty),
            Ok(&twins),
        )
        .expect_err("failed identity capture must never use inventory alone");
        assert!(
            identity_failed.contains("source kernel identity"),
            "unexpected reason: {identity_failed}"
        );

        for reason in [
            missing,
            ambiguous,
            before_failed,
            after_failed,
            identity_failed,
        ] {
            assert!(
                reason.len() <= MAX_UNAVAILABLE_REASON_BYTES,
                "non-restorable reason must remain bounded: {reason}"
            );
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn os_receipt_json_round_trip_preserves_non_utf8_unix_identity() {
        use std::os::unix::ffi::OsStringExt;

        let id = OsString::from_vec(b"/trash/info/item-\xFF.trashinfo".to_vec());
        let name = OsString::from_vec(b"report-\xFE.bin".to_vec());
        let parent = PathBuf::from(OsString::from_vec(b"/home/helm/parent-\xFD".to_vec()));
        let original = parent.join(&name);
        let receipt = TrashReceipt::native(
            original,
            NativeTrashReceipt::from_item(
                NativeTrashPlatform::current(),
                &native_item(id, name, parent, 1_725_000_123),
            ),
        );

        let json = serde_json::to_vec(&receipt).expect("serialize native receipt");
        let decoded: TrashReceipt =
            serde_json::from_slice(&json).expect("deserialize native receipt");

        assert_eq!(decoded, receipt);
    }

    #[cfg(windows)]
    #[test]
    fn windows_persisted_native_receipt_stays_unsupported() {
        let old_identity = serde_json::json!({
            "platform": "windows",
            "id": { "encoding": "windows-wide", "units": [58, 105, 100] },
            "name": { "encoding": "windows-wide", "units": [114, 101, 112, 111, 114, 116] },
            "original_parent": { "encoding": "windows-wide", "units": [67, 58, 92] },
            "time_deleted": 1_725_000_123_i64,
        });
        let wire = serde_json::json!({
            "version": TRASH_RECEIPT_VERSION,
            "original_path": {
                "encoding": "windows-wide",
                "units": [67, 58, 92, 114, 101, 112, 111, 114, 116],
            },
            "backend": "os-trash",
            "identity": serde_json::to_string(&old_identity).expect("serialize old identity"),
        });

        let receipt: TrashReceipt =
            serde_json::from_value(wire).expect("older native receipt must remain readable");
        assert!(matches!(
            receipt.backend,
            ReceiptBackend::Unsupported { ref backend, .. } if backend == "os-trash"
        ));

        let error = OsTrash::new()
            .restore(&receipt)
            .expect_err("deserialization must not re-enable Windows restore");
        assert!(matches!(
            error,
            TrashRestoreError::UnsupportedReceipt { reason }
                if reason == WINDOWS_TRASH_UNDO_UNAVAILABLE
        ));
    }

    #[cfg(windows)]
    #[test]
    fn windows_os_trash_success_never_returns_a_receipt() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("windows-non-restorable.txt");
        fs::write(&path, b"manual recovery fixture").expect("write fixture");

        let outcome = OsTrash::new()
            .move_to_trash(&path)
            .expect("Windows Recycle Bin move should succeed");

        assert_eq!(
            outcome,
            TrashMoveOutcome::MovedWithoutReceipt {
                reason: WINDOWS_TRASH_UNDO_UNAVAILABLE.to_string(),
            }
        );
        assert!(!path.exists(), "successful trash must remove the source");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn os_receipt_restore_inventory_requires_one_exact_matching_id() {
        let parent = PathBuf::from("/home/helm/Documents");
        let expected = native_item("exact-id", "report.txt", &parent, 42);
        let receipt = NativeTrashReceipt::from_item(NativeTrashPlatform::current(), &expected);

        let selected = select_native_restore_item(&receipt, std::slice::from_ref(&expected))
            .expect("one exact current item must be selected");
        assert_eq!(selected.id, expected.id);

        let missing = select_native_restore_item(&receipt, &[])
            .expect_err("a missing exact ID must be stale");
        assert!(matches!(missing, TrashRestoreError::MissingOrSpent { .. }));

        let mismatched = native_item("exact-id", "renamed.txt", &parent, 42);
        let mismatch = select_native_restore_item(&receipt, &[mismatched])
            .expect_err("same ID with changed metadata must fail closed");
        assert!(matches!(
            mismatch,
            TrashRestoreError::UnsupportedReceipt { .. }
        ));

        let duplicates = vec![expected.clone(), expected];
        let duplicate = select_native_restore_item(&receipt, &duplicates)
            .expect_err("duplicate exact IDs must be ambiguous");
        assert!(matches!(duplicate, TrashRestoreError::Ambiguous { .. }));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn os_receipt_spent_identity_wins_over_restored_path_collision() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("restored.txt");
        let parent = path.parent().expect("fixture parent");
        let item = native_item("spent-id", "restored.txt", parent, 42);
        let receipt = NativeTrashReceipt::from_item(NativeTrashPlatform::current(), &item);
        fs::write(&path, b"already restored").expect("write restored fixture");

        let spent = select_native_restore_item(&receipt, &[])
            .expect_err("missing exact identity must report stale before path collision");
        assert!(matches!(spent, TrashRestoreError::MissingOrSpent { .. }));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn os_receipt_broken_symlink_destination_refuses_atomically() {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir().expect("tempdir");
        let info_dir = dir.path().join("trash/info");
        let files_dir = dir.path().join("trash/files");
        fs::create_dir_all(&info_dir).expect("create info directory");
        fs::create_dir_all(&files_dir).expect("create files directory");
        let info_path = info_dir.join("stored.trashinfo");
        let trash_data = files_dir.join("stored");
        fs::write(&info_path, b"[Trash Info]\n").expect("write metadata");
        fs::write(&trash_data, b"trashed bytes").expect("write data");

        let broken = dir.path().join("broken-link");
        symlink(dir.path().join("missing-target"), &broken).expect("create broken symlink");
        assert!(!broken.exists(), "fixture symlink target must be missing");
        let item = native_item(
            &info_path,
            "broken-link",
            broken.parent().expect("fixture parent"),
            42,
        );

        let error = restore_selected_native_item_with(
            &item,
            &broken,
            || Ok(()),
            |path| fs::remove_file(path),
        )
        .expect_err("a broken symlink node must collide");

        assert!(matches!(error, TrashRestoreError::Collision { .. }));
        assert!(
            fs::symlink_metadata(&broken).is_ok(),
            "collision must leave the broken symlink untouched"
        );
        assert_eq!(
            fs::read(&trash_data).expect("read trash data"),
            b"trashed bytes"
        );
        assert!(info_path.is_file(), "metadata must remain for retry");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn os_receipt_restore_error_mapping_is_typed() {
        let path = PathBuf::from("/home/helm/Documents/report.txt");

        let collision = map_native_restore_error(
            &path,
            trash::Error::RestoreCollision {
                path: path.clone(),
                remaining_items: Vec::new(),
            },
        );
        assert!(matches!(collision, TrashRestoreError::Collision { .. }));

        let twins = map_native_restore_error(
            &path,
            trash::Error::RestoreTwins {
                path: path.clone(),
                items: Vec::new(),
            },
        );
        assert!(matches!(twins, TrashRestoreError::Ambiguous { .. }));

        let refused = map_native_restore_error(&path, trash::Error::TargetedRoot);
        assert!(matches!(refused, TrashRestoreError::Refused { .. }));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn os_receipt_macos_branch_is_explicitly_unsupported() {
        let receipt = TrashReceipt::fake(PathBuf::from("/tmp/item"), 1, 1);
        let error = OsTrash::new()
            .restore(&receipt)
            .expect_err("macOS has no list/restore API in trash::os_limited");
        assert!(matches!(
            error,
            TrashRestoreError::UnsupportedReceipt { .. }
        ));
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    #[test]
    fn os_receipt_other_platform_branch_is_explicitly_unsupported() {
        let receipt = TrashReceipt::fake(PathBuf::from("/tmp/item"), 1, 1);
        let error = OsTrash::new()
            .restore(&receipt)
            .expect_err("unsupported targets cannot restore native trash receipts");
        assert!(matches!(
            error,
            TrashRestoreError::UnsupportedReceipt { .. }
        ));
    }

    /// Grouped Recycle Bin move: every present path goes in one shell call and
    /// is reported moved; a path absent beforehand keeps its own typed error
    /// instead of being counted as moved because it is gone afterwards.
    #[cfg(windows)]
    #[test]
    fn os_trash_many_moves_present_paths_and_types_the_missing_one() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut paths: Vec<PathBuf> = (0..3)
            .map(|i| {
                let path = dir.path().join(format!("group-{i}.txt"));
                fs::write(&path, b"x").expect("write fixture");
                path
            })
            .collect();
        paths.insert(1, dir.path().join("never-existed.txt"));

        let results = OsTrash::new().move_many_to_trash(&paths);

        assert_eq!(results.len(), paths.len());
        for (path, result) in paths.iter().zip(&results) {
            if path.ends_with("never-existed.txt") {
                assert!(result.is_err(), "a missing path is not a move: {result:?}");
            } else {
                assert!(
                    matches!(result, Ok(TrashMoveOutcome::MovedWithoutReceipt { .. })),
                    "{result:?}"
                );
                assert!(!path.exists(), "moved paths leave their original location");
            }
        }
    }

    /// Timing probe, not a gate: per-path vs grouped trash of the same number
    /// of small files. `cargo test -p helm-platform --lib trash_group_timing
    /// -- --ignored --nocapture`. Leaves its files in the Recycle Bin.
    #[cfg(windows)]
    #[test]
    #[ignore = "timing probe; fills the Recycle Bin"]
    fn trash_group_timing_probe() {
        const N: usize = 200;
        let dir = tempfile::tempdir().expect("tempdir");
        let make = |tag: &str| -> Vec<PathBuf> {
            (0..N)
                .map(|i| {
                    let path = dir.path().join(format!("{tag}-{i}.txt"));
                    fs::write(&path, b"x").expect("write fixture");
                    path
                })
                .collect()
        };
        let trash = OsTrash::new();
        let single = make("single");
        let started = std::time::Instant::now();
        for path in &single {
            trash.move_to_trash(path).expect("per-path trash");
        }
        let per_path = started.elapsed();
        let grouped_paths = make("grouped");
        let started = std::time::Instant::now();
        assert!(trash
            .move_many_to_trash(&grouped_paths)
            .iter()
            .all(Result::is_ok));
        let grouped = started.elapsed();
        println!("{N} files: per-path {per_path:?}, grouped {grouped:?}");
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
            Ok(TrashMoveOutcome::Restorable(receipt)) => {
                assert!(
                    !path.exists(),
                    "successful OS trash must remove the path from its original location"
                );
                trash
                    .restore(&receipt)
                    .expect("an exact native receipt must safely restore its item");
                assert_eq!(
                    fs::read(&path).expect("read live-smoke restored file"),
                    contents
                );
                let spent = trash
                    .restore(&receipt)
                    .expect_err("restoring the same exact receipt twice must be stale");
                assert!(matches!(spent, TrashRestoreError::MissingOrSpent { .. }));
            }
            Ok(TrashMoveOutcome::MovedWithoutReceipt { reason }) => {
                assert!(
                    !path.exists(),
                    "successful OS trash must remove the path from its original location"
                );
                assert!(
                    !reason.is_empty() && reason.len() <= MAX_UNAVAILABLE_REASON_BYTES,
                    "non-restorable success must include a bounded actionable reason"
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
