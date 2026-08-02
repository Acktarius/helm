//! Listing-session deadline policy (Phase 5 network listing budgets).
//!
//! Thresholds are measured against an injected [`crate::Clock`], never against
//! host wall-clock in tests. Defaults match MVP intent: slow ≈ 50 ms, first
//! batch ≈ 200 ms, hard abort longer.

use std::time::Duration;

/// Configurable timers for a [`crate::ListingSession`] enumeration.
///
/// All fields are inclusive thresholds measured from enumeration start via
/// the session's injected clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListingDeadlinePolicy {
    /// Still-empty enumeration past this → [`EnumerationPhase::Slow`].
    pub slow_after: Duration,
    /// No batch landed by this → session fails with a listing timeout.
    pub first_batch_by: Duration,
    /// In-flight enumeration past this → hard abort; partial rows kept.
    pub hard_deadline: Duration,
}

impl Default for ListingDeadlinePolicy {
    fn default() -> Self {
        Self {
            slow_after: Duration::from_millis(50),
            first_batch_by: Duration::from_millis(200),
            // Longer than first-batch; product knob for hostile mounts.
            hard_deadline: Duration::from_secs(30),
        }
    }
}

impl ListingDeadlinePolicy {
    /// Construct a policy. Callers that need deterministic short deadlines in
    /// tests pass explicit values; production uses [`Self::default`].
    pub fn new(slow_after: Duration, first_batch_by: Duration, hard_deadline: Duration) -> Self {
        Self {
            slow_after,
            first_batch_by,
            hard_deadline,
        }
    }
}

/// Lifecycle of a listing session's provider enumeration.
///
/// Observable via [`crate::ListingSession::enumeration_phase`] and on the wire
/// as [`helm_api::WindowResult::enumeration_phase`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum EnumerationPhase {
    /// Enumeration in progress; not yet past the slow threshold (or a batch
    /// has already landed).
    Streaming = 0,
    /// Still empty past [`ListingDeadlinePolicy::slow_after`].
    Slow = 1,
    /// Provider stream exhausted successfully.
    Complete = 2,
    /// Timed out or provider `list` failed; no further rows will land.
    Failed = 3,
}

impl EnumerationPhase {
    pub(crate) fn from_u8(value: u8) -> Self {
        match value {
            0 => Self::Streaming,
            1 => Self::Slow,
            2 => Self::Complete,
            _ => Self::Failed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_deadline_policy_matches_mvp_intent() {
        let policy = ListingDeadlinePolicy::default();
        assert_eq!(policy.slow_after, Duration::from_millis(50));
        assert_eq!(policy.first_batch_by, Duration::from_millis(200));
        assert!(
            policy.hard_deadline > policy.first_batch_by,
            "hard deadline must be longer than first-batch, got {:?}",
            policy.hard_deadline
        );
    }
}
