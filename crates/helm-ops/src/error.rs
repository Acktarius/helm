//! The engine's typed error surface.

use thiserror::Error;

/// Errors from the operation engine.
#[derive(Debug, Error)]
pub enum OpsError {
    /// The request cannot mean anything: no sources, a destination that is
    /// not an existing directory, or a pack destination with an unsupported
    /// archive extension.
    ///
    /// Distinct from an item failing. This one is answered before a job is
    /// accepted, so nothing was queued and nothing was touched — which is what
    /// a caller needs to know in order to fix its own call rather than go
    /// looking at the disk.
    #[error("invalid request: {message}")]
    InvalidRequest { message: String },

    /// The queue's own durable record could not be read or written.
    ///
    /// Separate from [`Self::Vfs`] because it is not about the user's files at
    /// all: it means the engine cannot remember what it is doing, which is
    /// fatal to the job it describes rather than to one item. An item executed
    /// without a durable record is an item recovery cannot clean up.
    #[error("queue journal: {message}")]
    Journal { message: String },

    /// The filesystem refused something the engine needed in order to plan.
    #[error(transparent)]
    Vfs(#[from] helm_vfs::VfsError),
}

/// Result alias for operation-engine fallible paths.
pub type Result<T> = std::result::Result<T, OpsError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_invalid_request_says_what_was_wrong_with_it() {
        let err = OpsError::InvalidRequest {
            message: "a job needs at least one source".to_owned(),
        };
        let rendered = err.to_string();
        assert!(
            rendered.contains("invalid request") && rendered.contains("at least one source"),
            "the display must be actionable, got: {rendered}"
        );
    }

    /// The `#[error(transparent)]` forward: a VFS failure must read as itself,
    /// not as "operation engine error: <the real message>".
    #[test]
    fn a_vfs_failure_renders_as_the_vfs_error_it_wraps() {
        let vfs = helm_vfs::VfsError::NotFound {
            path: "/missing".to_owned(),
        };
        let expected = vfs.to_string();
        let err: OpsError = vfs.into();
        assert_eq!(err.to_string(), expected);
    }

    /// `Debug` is what a `Result::unwrap` panic and every `assert!` failure
    /// renders, so it is worth one line of coverage.
    #[test]
    fn debug_names_the_variant() {
        let rendered = format!(
            "{:?}",
            OpsError::InvalidRequest {
                message: "x".to_owned()
            }
        );
        assert!(rendered.starts_with("InvalidRequest"), "got {rendered}");
    }
}
