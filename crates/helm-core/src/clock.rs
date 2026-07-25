//! Deterministic clock trait for controlled time in tests and production.

use std::time::Instant;

/// A clock that provides the current instant.
///
/// Implemented by [`SystemClock`] for production (real time) and by
/// `helm_testkit::TestClock` for deterministic tests (paused/steppable).
pub trait Clock: Send + Sync {
    /// Return the current instant.
    fn now(&self) -> Instant;
}

/// System clock using real wall-clock time.
///
/// Calls [`Instant::now()`] for each invocation; monotonic non-decreasing
/// across calls (within the usual guarantees of the OS).
#[derive(Debug, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn system_clock_now_returns_instant() {
        let clock = SystemClock;
        let t1 = clock.now();
        let t2 = clock.now();
        // Should be monotonic non-decreasing within a test.
        assert!(t2 >= t1);
    }

    #[test]
    fn system_clock_now_is_monotonic_increasing() {
        let clock = SystemClock;
        let t1 = clock.now();
        thread::sleep(Duration::from_millis(1));
        let t2 = clock.now();
        assert!(t2 > t1);
    }
}
