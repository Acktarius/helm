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

/// Minimal deterministic clock for THIS CRATE's own `#[cfg(test)]` code,
/// shared by any module here that needs to drive a watch-debounce window
/// deterministically (`select.toggle_size`'s cancellation tests, a `Rescan`
/// landing predictably, …).
///
/// Deliberately NOT `helm_testkit::TestClock`, even though that type exists
/// and implements `Clock` with identical origin-plus-simulated-elapsed
/// semantics: `helm-core` dev-depends on `helm-testkit`, and `helm-testkit`
/// depends back on `helm-core` for exactly this trait — a cyclic crate
/// graph. Cargo compiles the crate-under-test build of `helm-core` (this
/// very test binary) SEPARATELY from the plain build `helm-testkit` links
/// against, so to rustc those are two distinct compilations of the same
/// source — `helm_testkit::TestClock` implements a `Clock` trait that is
/// NOT (from in here) the same type as `crate::Clock`, even though it
/// demonstrably is from every OTHER crate's point of view. This sidesteps
/// that by staying entirely inside the crate-under-test compilation.
#[cfg(test)]
pub(crate) mod test_support {
    use super::Clock;
    use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
    use std::time::{Duration, Instant};

    fn lock_or_recover<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
        mutex.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[derive(Clone)]
    pub(crate) struct LocalTestClock {
        state: Arc<Mutex<(Instant, Duration)>>,
    }

    impl LocalTestClock {
        pub(crate) fn new() -> Self {
            Self {
                state: Arc::new(Mutex::new((Instant::now(), Duration::ZERO))),
            }
        }

        pub(crate) fn advance(&self, by: Duration) {
            let mut state = lock_or_recover(&self.state);
            state.1 += by;
        }
    }

    impl Clock for LocalTestClock {
        fn now(&self) -> Instant {
            let state = lock_or_recover(&self.state);
            state.0 + state.1
        }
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
