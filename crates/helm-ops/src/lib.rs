//! Helm operation engine.
//!
//! Phase 0 skeleton: typed error surface only — no queue/engine logic yet.

use thiserror::Error;

/// Errors from the operation engine.
#[derive(Debug, Error)]
pub enum OpsError {
    /// Placeholder until the operation queue is implemented.
    #[error("operation engine is not implemented yet")]
    Unimplemented,
}

/// Result alias for operation-engine fallible paths.
pub type Result<T> = std::result::Result<T, OpsError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ops_error_display_is_actionable() {
        let err = OpsError::Unimplemented;
        let msg = err.to_string();
        assert!(
            msg.contains("not implemented"),
            "OpsError display should be actionable, got: {msg}"
        );
    }

    /// The `Debug` derive is what a `Result::unwrap` panic and every
    /// `assert!` failure message render, so it is worth one line of
    /// coverage — without this the derive is the crate's only uncovered
    /// line and the ≥90% CI gate fails at 85.71%.
    #[test]
    fn ops_error_debug_names_the_variant() {
        let rendered = format!("{:?}", OpsError::Unimplemented);
        assert_eq!(rendered, "Unimplemented");
    }
}
