//! Helm platform integration.
//!
//! Phase 0 skeleton: typed error surface only — no OS-specific logic yet.

use thiserror::Error;

/// Errors from platform (OS) integration.
#[derive(Debug, Error)]
pub enum PlatformError {
    /// Placeholder until OS-specific backends are implemented.
    #[error("platform integration is not implemented yet")]
    Unimplemented,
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
}
