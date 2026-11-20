//! Cross-process serialization of Helm's short local mutation sections on
//! Windows — the counterpart of the `flock` on `/` the Linux and macOS local
//! provider takes.
//!
//! A named mutex in the session namespace (`Local\`) covers every Helm process
//! of the logged-on user. A process that dies while holding it abandons it, and
//! the next waiter acquires it, just as a dead process releases its `flock`.

use std::io;

use windows::core::w;
use windows::Win32::Foundation::{
    CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::System::Threading::{
    CreateMutexW, ReleaseMutex, WaitForSingleObject, INFINITE,
};

/// Holds the namespace lock until dropped. Not `Send`: a Windows mutex is
/// owned by the thread that acquired it and only that thread may release it.
#[derive(Debug)]
pub struct NamespaceLock {
    handle: HANDLE,
}

/// Acquire the lock, calling `on_contention` once if another holder makes this
/// call wait.
pub fn acquire(on_contention: impl FnOnce()) -> io::Result<NamespaceLock> {
    // SAFETY: the name is a static NUL-terminated wide string; default
    // security attributes; the returned handle is owned by the guard below.
    let handle = unsafe { CreateMutexW(None, false, w!(r"Local\helm-local-namespace-v1")) }
        .map_err(|error| io::Error::from_raw_os_error(error.code().0 & 0xffff))?;
    let lock = NamespaceLock { handle };
    // SAFETY: `handle` is a live mutex handle owned by `lock`.
    let mut waited = unsafe { WaitForSingleObject(lock.handle, 0) };
    if waited == WAIT_TIMEOUT {
        on_contention();
        // SAFETY: as above.
        waited = unsafe { WaitForSingleObject(lock.handle, INFINITE) };
    }
    if waited == WAIT_OBJECT_0 || waited == WAIT_ABANDONED {
        return Ok(lock);
    }
    // Not acquired: close without releasing.
    let error = io::Error::last_os_error();
    // SAFETY: the handle is live and owned here; it is closed exactly once.
    unsafe {
        let _ = CloseHandle(lock.handle);
    }
    std::mem::forget(lock);
    Err(error)
}

impl Drop for NamespaceLock {
    fn drop(&mut self) {
        // SAFETY: this thread acquired the mutex in `acquire` and the handle
        // is live until closed here, once.
        unsafe {
            let _ = ReleaseMutex(self.handle);
            let _ = CloseHandle(self.handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    /// A second holder waits for the first and reports the contention.
    #[test]
    fn a_second_acquirer_waits_and_reports_contention() {
        let first = super::acquire(|| {}).expect("first acquire");
        let (tx, rx) = mpsc::channel();
        let waiter = std::thread::spawn(move || {
            let contention = tx.clone();
            let lock = super::acquire(move || contention.send("contended").expect("send"))
                .expect("second acquire");
            tx.send("acquired").expect("send");
            drop(lock);
        });
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(30))
                .expect("contention"),
            "contended"
        );
        drop(first);
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(30)).expect("acquired"),
            "acquired"
        );
        waiter.join().expect("waiter");
    }
}
