//! Typed core errors — fallible paths never panic.

use helm_vfs::{VPathError, VfsError};
use thiserror::Error;

/// Errors from helm-core operations (listing engine, …).
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CoreError {
    /// Failure originating in the VFS provider.
    #[error(transparent)]
    Vfs(#[from] VfsError),
    /// A wire-level path (`helm_api::VPathRepr`) failed to parse as a
    /// [`helm_vfs::VPath`] (Task 5.2's dispatch layer, `Query::ListWindow`).
    #[error(transparent)]
    Path(#[from] VPathError),
    /// Task 5.2 dispatch: a [`crate::Query::ListWindow`]'s `path` doesn't
    /// match the [`crate::ListingSession`] it was dispatched against — a
    /// session is bound to the one directory it was opened on, so querying
    /// a different path is a caller bug rather than something the session
    /// can silently answer.
    ///
    /// [`crate::Query::ListWindow`]: helm_api::Query::ListWindow
    #[error("listing session is bound to `{session}`, but the query targeted `{query}`")]
    PathMismatch { session: String, query: String },
    /// Task 5.2 dispatch: a `Command`/`Query` variant not reachable through
    /// [`crate::handle_command`]/[`crate::handle_query`]
    /// (currently only `Command::Navigate` — a `ListingSession` is already
    /// bound to one path, so "navigate" means opening a new session
    /// elsewhere, not something this dispatch layer does; Phase 0 never
    /// wired `Navigate` through core either, so this preserves that
    /// behavior as an explicit typed error instead of a silent no-op).
    #[error("`{0}` is not supported by ListingSession dispatch")]
    Unsupported(&'static str),
}

/// Result alias for core fallible paths.
pub type Result<T> = std::result::Result<T, CoreError>;
