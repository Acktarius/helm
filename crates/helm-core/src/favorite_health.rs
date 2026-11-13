//! Typed failure classification for the favorite-source recording lifecycle.
//!
//! Call only after provenance and cancellation/staleness/no-op gates. These
//! functions do no I/O and do not record health themselves.

use helm_api::FavoriteFailureCause as Cause;
use helm_vfs::VfsError;

use crate::{ConnectionAttemptFailure, CoreError};

/// Classify a terminal folder failure while its typed VFS evidence is intact.
pub fn favorite_vfs_failure_cause(error: &VfsError) -> Option<Cause> {
    match error {
        VfsError::NotFound { .. } => Some(Cause::NotFound),
        VfsError::NotADirectory { .. } => Some(Cause::NotAFolder),
        VfsError::AccessDenied { .. } => Some(Cause::AccessDenied),
        VfsError::NoMount { .. } => Some(Cause::VolumeUnavailable),
        VfsError::Unsupported { .. } | VfsError::LinkRefused { .. } => {
            Some(Cause::UnsupportedTarget)
        }
        VfsError::AuthenticationFailed { .. } => Some(Cause::AuthenticationFailed),
        VfsError::HostKeyUntrusted { .. } | VfsError::HostKeyMismatch { .. } => {
            Some(Cause::HostKeyRejected)
        }
        VfsError::Io { .. }
        | VfsError::Other { .. }
        | VfsError::IsADirectory { .. }
        | VfsError::NotRegularFile { .. }
        | VfsError::CrossDevice { .. } => Some(Cause::IoError),
        VfsError::AlreadyExists { .. }
        | VfsError::DirectoryNotEmpty { .. }
        | VfsError::InvalidInput { .. }
        | VfsError::FastCopyFallback { .. } => None,
    }
}

/// Classify a completed connection attempt, excluding prompts and cancellation.
pub fn favorite_connection_failure_cause(error: &ConnectionAttemptFailure) -> Option<Cause> {
    match error {
        ConnectionAttemptFailure::ProviderTyped(error) => favorite_vfs_failure_cause(error),
        ConnectionAttemptFailure::Provider(_) | ConnectionAttemptFailure::OsMount(_) => {
            Some(Cause::IoError)
        }
        ConnectionAttemptFailure::OsMountMissing { .. } => Some(Cause::VolumeUnavailable),
        ConnectionAttemptFailure::Deadline => Some(Cause::Unreachable),
        ConnectionAttemptFailure::CredentialsRequired { .. }
        | ConnectionAttemptFailure::Cancelled
        | ConnectionAttemptFailure::NotConnected
        | ConnectionAttemptFailure::AmbiguousMount { .. } => None,
    }
}

/// Classify saved-connection lookup and preflight failures before API flattening.
pub fn favorite_core_failure_cause(error: &CoreError) -> Option<Cause> {
    match error {
        CoreError::Vfs(error) => favorite_vfs_failure_cause(error),
        CoreError::ConnectionsIdNotFound(_) | CoreError::ConnectionsNotFound(_) => {
            Some(Cause::ConnectionMissing)
        }
        _ => None,
    }
}
