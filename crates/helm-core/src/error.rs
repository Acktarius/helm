//! Typed core errors — fallible paths never panic.

use helm_vfs::VfsError;
use thiserror::Error;

/// Errors from helm-core operations (listing engine, …).
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CoreError {
    /// Failure originating in the VFS provider.
    #[error(transparent)]
    Vfs(#[from] VfsError),
}

/// Result alias for core fallible paths.
pub type Result<T> = std::result::Result<T, CoreError>;
