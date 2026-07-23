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
}

/// Result alias for VFS fallible paths.
pub type Result<T> = std::result::Result<T, VfsError>;
