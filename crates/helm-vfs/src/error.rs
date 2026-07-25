//! Typed VFS errors — fallible paths never panic.

use thiserror::Error;

/// Errors from [`crate::VfsProvider`] operations.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum VfsError {
    /// The provider does not support this operation.
    ///
    /// Callers MUST treat this as a typed capability miss — never a panic.
    #[error("unsupported VFS operation: {op}")]
    Unsupported {
        /// Operation name (`"read"`, `"watch"`, …).
        op: &'static str,
    },

    /// The path does not exist in this provider.
    #[error("path not found: {path}")]
    NotFound {
        /// Display form of the missing path.
        path: String,
    },

    /// Other provider-level failure with actionable context.
    #[error("{message}")]
    Other {
        /// Human-readable failure description.
        message: String,
    },

    /// Underlying I/O failure that doesn't map to a more specific variant
    /// (e.g. permission denied, not-a-directory). [`std::io::Error`] isn't
    /// `PartialEq`/`Eq`/`Clone`, so the message is captured as a string.
    #[error("I/O error: {message}")]
    Io {
        /// Human-readable I/O failure description (includes the failing
        /// path when known).
        message: String,
    },

    /// [`crate::MountTable::resolve`] found no mount covering the path.
    #[error("no mount covers path: {path}")]
    NoMount {
        /// Display form of the unresolvable path.
        path: String,
    },
}

/// Result alias for VFS fallible paths.
pub type Result<T> = std::result::Result<T, VfsError>;
