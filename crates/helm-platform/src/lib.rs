//! Helm platform integration.
//!
//! `helm-platform` is the only crate allowed `#[cfg(target_os)]` branching.
//! Drive/mount enumeration (see [`drives`]) is its first real capability.

use thiserror::Error;

pub mod drives;

/// Errors from platform (OS) integration.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PlatformError {
    /// Placeholder until OS-specific backends are implemented.
    #[error("platform integration is not implemented yet")]
    Unimplemented,

    /// A candidate drive/mount could not be queried during enumeration.
    ///
    /// Reported per-candidate so a single failure degrades enumeration
    /// instead of discarding the entries that did enumerate successfully —
    /// see [`drives::DriveSnapshot`].
    #[error("drive {root} could not be enumerated: {reason}")]
    DriveUnavailable {
        /// Display form of the candidate mount root that failed.
        root: String,
        /// Human-readable reason (e.g. an `io::Error` message).
        reason: String,
    },
}

/// Result alias for platform fallible paths.
pub type Result<T> = std::result::Result<T, PlatformError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_error_display_is_actionable() {
        let err = PlatformError::Unimplemented;
        let msg = err.to_string();
        assert!(
            msg.contains("not implemented"),
            "PlatformError display should be actionable, got: {msg}"
        );
    }

    /// Task 1.1: the drive-enumeration error path is typed (a distinct
    /// variant, not a stringly-typed catch-all) and its display names both
    /// the failing root and the reason, so a surfaced error is actionable.
    #[test]
    fn drive_unavailable_error_display_names_root_and_reason() {
        let err = PlatformError::DriveUnavailable {
            root: "/broken".to_string(),
            reason: "permission denied".to_string(),
        };
        let msg = err.to_string();
        assert!(
            msg.contains("/broken"),
            "message should name the failing root, got: {msg}"
        );
        assert!(
            msg.contains("permission denied"),
            "message should carry the reason, got: {msg}"
        );
    }
}
