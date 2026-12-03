use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};

use crate::{Change, Status};

type Scan = fn(&Path) -> io::Result<Status>;
type Completion = (PathBuf, u64, io::Result<Status>);

#[derive(Debug)]
pub enum Page<'a> {
    Pending,
    Unavailable(&'a str),
    Ready {
        branch: Option<&'a str>,
        total: usize,
        rows: &'a [Change],
    },
}

struct Entry {
    generation: u64,
    result: Option<Result<Status, String>>,
}

pub struct Scans {
    entries: HashMap<PathBuf, Entry>,
    send: Sender<Completion>,
    receive: Receiver<Completion>,
    scan: Scan,
}

impl Default for Scans {
    fn default() -> Self {
        Self::new(crate::scan)
    }
}

impl Scans {
    pub fn new(scan: Scan) -> Self {
        let (send, receive) = mpsc::channel();
        Self {
            entries: HashMap::new(),
            send,
            receive,
            scan,
        }
    }

    pub fn request(&mut self, root: &Path, refresh: bool) {
        let entry = self.entries.entry(root.to_owned()).or_insert(Entry {
            generation: 0,
            result: None,
        });
        if entry.generation != 0 && !refresh {
            return;
        }
        entry.generation += 1;
        entry.result = None;
        let generation = entry.generation;
        let root = root.to_owned();
        let send = self.send.clone();
        let scan = self.scan;
        if let Err(error) = std::thread::Builder::new()
            .name("helm-git-status".into())
            .spawn(move || {
                let result = scan(&root);
                let _ = send.send((root, generation, result));
            })
        {
            entry.result = Some(Err(error.to_string()));
        }
    }

    fn complete(&mut self, (root, generation, result): Completion) {
        if let Some(entry) = self.entries.get_mut(&root) {
            if entry.generation == generation {
                entry.result = Some(result.map_err(|error| error.to_string()));
            }
        }
    }

    pub fn page(&mut self, root: &Path, offset: usize, limit: usize) -> Page<'_> {
        while let Ok(completion) = self.receive.try_recv() {
            self.complete(completion);
        }
        match self
            .entries
            .get(root)
            .and_then(|entry| entry.result.as_ref())
        {
            None => Page::Pending,
            Some(Err(error)) => Page::Unavailable(error),
            Some(Ok(status)) => {
                let total = status.changes.len();
                let start = offset.min(total);
                let end = start.saturating_add(limit).min(total);
                Page::Ready {
                    branch: status.branch.as_deref(),
                    total,
                    rows: &status.changes[start..end],
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    static CALLS: AtomicUsize = AtomicUsize::new(0);

    fn fake_scan(_: &Path) -> io::Result<Status> {
        CALLS.fetch_add(1, Ordering::SeqCst);
        crate::parse(b"# branch.head current\0? first\0? second\0? third\0")
    }

    #[test]
    fn pages_share_one_scan_and_stale_completion_cannot_replace_refresh() {
        let root = Path::new("root");
        let mut scans = Scans::new(fake_scan);
        scans.request(root, false);
        scans.request(root, false);
        let first = scans.receive.recv_timeout(Duration::from_secs(5)).unwrap();
        scans.complete(first);
        assert!(
            matches!(scans.page(root, 0, 2), Page::Ready { total: 3, rows, .. } if rows.len() == 2)
        );
        assert!(
            matches!(scans.page(root, 2, 2), Page::Ready { rows, .. } if rows[0].path == Path::new("third"))
        );
        assert_eq!(CALLS.load(Ordering::SeqCst), 1);

        scans.request(root, true);
        let refreshed = scans.receive.recv_timeout(Duration::from_secs(5)).unwrap();
        scans.complete(refreshed);
        scans.complete((root.to_owned(), 1, Ok(Status::default())));
        assert!(matches!(
            scans.page(root, 0, 2),
            Page::Ready { total: 3, .. }
        ));
        assert_eq!(CALLS.load(Ordering::SeqCst), 2);
    }
}
