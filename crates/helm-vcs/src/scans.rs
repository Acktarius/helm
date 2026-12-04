use std::collections::{HashMap, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use crate::{Change, Status};

#[cfg(test)]
#[path = "scans/svn_tests.rs"]
mod svn_tests;

type Completion<T> = (PathBuf, u64, io::Result<T>);
const MAX_CACHED_WORKTREES: usize = 4;

#[derive(Debug)]
pub enum Page<'a> {
    Pending,
    Unavailable(&'a str),
    Ready {
        branch: Option<&'a str>,
        total: usize,
        rows: &'a [Change],
        refreshing: bool,
        error: Option<&'a str>,
    },
}

struct Entry<T> {
    generation: u64,
    status: Option<T>,
    error: Option<String>,
}

impl<T> Default for Entry<T> {
    fn default() -> Self {
        Self {
            generation: 0,
            status: None,
            error: None,
        }
    }
}

pub enum ScanState<'a, T> {
    Pending,
    Unavailable(&'a str),
    Ready {
        status: &'a T,
        refreshing: bool,
        error: Option<&'a str>,
    },
}

pub struct Scans<T = Status> {
    entries: HashMap<PathBuf, Entry<T>>,
    recent: VecDeque<PathBuf>,
    running: Option<(PathBuf, u64)>,
    queued: VecDeque<PathBuf>,
    next_generation: u64,
    cancel: Arc<AtomicBool>,
    send: Sender<Completion<T>>,
    receive: Receiver<Completion<T>>,
    scan: fn(&Path, &AtomicBool) -> io::Result<T>,
}

impl Default for Scans {
    fn default() -> Self {
        Self::new(crate::scan_with_cancel)
    }
}

impl<T> Drop for Scans<T> {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}

impl<T: Send + 'static> Scans<T> {
    pub fn new(scan: fn(&Path, &AtomicBool) -> io::Result<T>) -> Self {
        let (send, receive) = mpsc::channel();
        Self {
            entries: HashMap::new(),
            recent: VecDeque::new(),
            running: None,
            queued: VecDeque::new(),
            next_generation: 0,
            cancel: Arc::new(AtomicBool::new(false)),
            send,
            receive,
            scan,
        }
    }

    pub fn request(&mut self, root: &Path, refresh: bool) {
        self.recent.retain(|path| path != root);
        self.recent.push_back(root.to_owned());
        if self.recent.len() > MAX_CACHED_WORKTREES {
            if let Some(old) = self.recent.pop_front() {
                self.entries.remove(&old);
                self.queued.retain(|root| root != &old);
            }
        }
        let entry = self.entries.entry(root.to_owned()).or_default();
        let pending = self
            .running
            .as_ref()
            .is_some_and(|(path, version)| path == root && *version == entry.generation)
            || (entry.generation != 0 && self.queued.iter().any(|queued| queued == root));
        if refresh || (!pending && entry.status.is_none() && entry.error.is_none()) {
            self.next_generation += 1;
            entry.generation = self.next_generation;
            entry.error = None;
            if !self.queued.iter().any(|queued| queued == root) {
                self.queued.push_back(root.to_owned());
            }
        }
        self.poll();
    }

    pub fn reset(&mut self) {
        *self = Self::new(self.scan);
    }

    fn poll(&mut self) {
        while let Ok(completion) = self.receive.try_recv() {
            self.complete(completion);
        }
        if self.running.is_none() {
            if let Some(root) = self.queued.pop_front() {
                self.start(root);
            }
        }
    }

    fn start(&mut self, root: PathBuf) {
        let Some(entry) = self.entries.get_mut(&root) else {
            return;
        };
        let generation = entry.generation;
        let send = self.send.clone();
        let scan = self.scan;
        let cancel = Arc::clone(&self.cancel);
        self.running = Some((root.clone(), generation));
        if let Err(error) = std::thread::Builder::new()
            .name("helm-vcs-status".into())
            .spawn(move || {
                let result = scan(&root, &cancel);
                let _ = send.send((root, generation, result));
            })
        {
            self.running = None;
            entry.error = Some(error.to_string());
        }
    }

    fn complete(&mut self, (root, generation, result): Completion<T>) {
        if self
            .running
            .as_ref()
            .is_some_and(|(path, version)| *path == root && *version == generation)
        {
            self.running = None;
        }
        if let Some(entry) = self.entries.get_mut(&root) {
            if entry.generation == generation {
                match result {
                    Ok(status) => {
                        entry.status = Some(status);
                        entry.error = None;
                    }
                    Err(error) => entry.error = Some(error.to_string()),
                }
            }
        }
    }

    pub fn state(&mut self, root: &Path) -> ScanState<'_, T> {
        self.poll();
        let Some(entry) = self.entries.get(root) else {
            return ScanState::Pending;
        };
        let refreshing = self.queued.iter().any(|queued| queued == root)
            || self.running.as_ref().is_some_and(|(path, _)| path == root);
        let Some(status) = &entry.status else {
            return entry
                .error
                .as_deref()
                .map_or(ScanState::Pending, ScanState::Unavailable);
        };
        ScanState::Ready {
            status,
            refreshing,
            error: entry.error.as_deref(),
        }
    }
}

impl Scans {
    pub fn page(&mut self, root: &Path, offset: usize, limit: usize) -> Page<'_> {
        let (status, refreshing, error) = match self.state(root) {
            ScanState::Pending => return Page::Pending,
            ScanState::Unavailable(error) => return Page::Unavailable(error),
            ScanState::Ready {
                status,
                refreshing,
                error,
            } => (status, refreshing, error),
        };
        let total = status.changes.len();
        let start = offset.min(total);
        let end = start.saturating_add(limit).min(total);
        Page::Ready {
            branch: status.branch.as_deref(),
            total,
            rows: &status.changes[start..end],
            refreshing,
            error,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::time::Duration;

    static CALLS: AtomicUsize = AtomicUsize::new(0);

    fn fake_scan(_: &Path, _: &AtomicBool) -> io::Result<Status> {
        if CALLS.fetch_add(1, Ordering::SeqCst) == 2 {
            return Err(io::Error::other("scan failed"));
        }
        crate::parse(b"# branch.head current\0? first\0? second\0? third\0")
    }

    #[test]
    fn dropping_the_cache_cancels_the_active_worker_and_discards_the_queue() {
        fn wait_for_cancel(_: &Path, cancel: &AtomicBool) -> io::Result<Status> {
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            while !cancel.load(Ordering::Acquire) && std::time::Instant::now() < deadline {
                std::thread::park_timeout(Duration::from_millis(5));
            }
            assert!(cancel.load(Ordering::Acquire));
            Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"))
        }

        let mut scans = Scans::new(wait_for_cancel);
        scans.request(Path::new("active"), false);
        for root in ["one", "two", "three", "four", "latest"] {
            scans.request(Path::new(root), true);
        }
        assert_eq!(scans.entries.len(), MAX_CACHED_WORKTREES);
        assert_eq!(scans.queued.len(), MAX_CACHED_WORKTREES);
        assert_eq!(
            scans.queued.back().map(PathBuf::as_path),
            Some(Path::new("latest"))
        );
        let (_, dummy) = mpsc::channel();
        let receive = std::mem::replace(&mut scans.receive, dummy);
        drop(scans);
        let (root, _, result) = receive.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(root, Path::new("active"));
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::Interrupted);
        assert!(matches!(
            receive.recv_timeout(Duration::from_secs(5)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        ));
    }

    #[test]
    fn refresh_intent_survives_requests_for_other_retained_worktrees() {
        fn scan(root: &Path, _: &AtomicBool) -> io::Result<Status> {
            Ok(Status {
                branch: Some(root.display().to_string()),
                changes: Vec::new(),
            })
        }
        let mut scans = Scans::new(scan);
        let a = Path::new("a");
        scans.request(a, false);
        let initial = scans.receive.recv_timeout(Duration::from_secs(5)).unwrap();
        scans.complete(initial);
        scans.request(a, true);
        let superseded = scans.receive.recv_timeout(Duration::from_secs(5)).unwrap();
        scans.request(a, true);
        scans.request(Path::new("b"), false);
        scans.request(Path::new("c"), false);
        scans.request(a, false);
        scans.complete(superseded);
        assert!(matches!(
            scans.page(a, 0, 0),
            Page::Ready {
                refreshing: true,
                ..
            }
        ));
        for root in ["a", "b", "c"] {
            let completion = scans.receive.recv_timeout(Duration::from_secs(5)).unwrap();
            assert_eq!(completion.0, Path::new(root));
            scans.complete(completion);
            scans.page(a, 0, 0);
        }
        assert!(matches!(
            scans.page(a, 0, 0),
            Page::Ready {
                refreshing: false,
                ..
            }
        ));
    }

    #[test]
    fn pages_keep_last_success_and_coalesce_refresh_while_a_scan_is_running() {
        let root = Path::new("root");
        let mut scans = Scans::new(fake_scan);
        scans.request(root, false);
        scans.request(root, false);
        let first = scans.receive.recv_timeout(Duration::from_secs(5)).unwrap();
        scans.complete(first);
        assert!(
            matches!(scans.page(root, 0, 2), Page::Ready { total: 3, rows, .. } if rows.len() == 2)
        );

        scans.request(root, true);
        let superseded = scans.receive.recv_timeout(Duration::from_secs(5)).unwrap();
        scans.request(root, true);
        scans.request(root, true);
        assert!(
            matches!(scans.page(root, 2, 2), Page::Ready { refreshing: true, rows, .. } if rows[0].path == Path::new("third"))
        );
        assert_eq!(CALLS.load(Ordering::SeqCst), 2);
        scans.complete((superseded.0, superseded.1, Ok(Status::default())));
        assert!(matches!(
            scans.page(root, 0, 2),
            Page::Ready { total: 3, .. }
        ));
        let failed = scans.receive.recv_timeout(Duration::from_secs(5)).unwrap();
        scans.complete(failed);
        assert!(
            matches!(scans.page(root, 2, 2), Page::Ready { refreshing: false, error: Some("scan failed"), rows, .. } if rows.len() == 1)
        );
        assert_eq!(CALLS.load(Ordering::SeqCst), 3);
    }
}
