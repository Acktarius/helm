//! Find session, query types, and recursive walk worker.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use helm_api::{ApiError, EnumerationPhase as ApiEnumerationPhase, Row, WindowResult};
use helm_vfs::{DirEntry, FileType, ListOptions, VPath, VfsProvider};

use crate::clock::{Clock, SystemClock};
use crate::error::{CoreError, Result};
use crate::listing_deadline::{EnumerationPhase, ListingDeadlinePolicy};
use crate::name_filter::NameMatcher;

use super::content::content_contains;

fn lock_or_recover<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Name (+ optional content) find parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindQuery {
    /// Directory to start the recursive walk from.
    pub root: VPath,
    /// Quick-filter name pattern. Empty means every entry name matches
    /// (combined with a content pattern: all regular files are content-scanned).
    pub name_pattern: String,
    /// Optional UTF-8 substring to search inside candidate files. `None` or
    /// empty disables content search.
    pub content_pattern: Option<String>,
}

impl FindQuery {
    /// Build a query. Empty `content` is treated as no content filter.
    pub fn new(root: VPath, name_pattern: impl Into<String>, content: Option<String>) -> Self {
        let content_pattern = content.filter(|s| !s.is_empty());
        Self {
            root,
            name_pattern: name_pattern.into(),
            content_pattern,
        }
    }
}

/// Tunables for a find walk (chunk size is injectable so tests can force
/// boundary straddles without huge files).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FindOptions {
    /// Max bytes per [`helm_vfs::ReadHandle::read`] on the content path.
    pub chunk_size: usize,
}

impl Default for FindOptions {
    fn default() -> Self {
        Self {
            chunk_size: 64 * 1024,
        }
    }
}

/// One find hit, enough to jump (full path + display name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindHit {
    pub path: VPath,
    pub display_name: String,
    pub size: u64,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub is_hidden: bool,
    pub mtime: Option<i64>,
}

impl FindHit {
    fn from_entry(path: VPath, entry: &DirEntry) -> Self {
        Self {
            path,
            display_name: entry.name.display(),
            size: entry.metadata.size,
            is_dir: entry.metadata.is_dir(),
            is_symlink: entry.metadata.is_symlink(),
            is_hidden: entry.metadata.is_hidden,
            mtime: entry.metadata.mtime,
        }
    }

    fn to_row(&self) -> Row {
        Row {
            // Full path so a window alone identifies the hit for jump/CLI.
            name: self.path.display(),
            size: self.size,
            is_dir: self.is_dir,
            is_symlink: self.is_symlink,
            is_hidden: self.is_hidden,
            mtime: self.mtime,
            selected: false,
        }
    }
}

struct Shared {
    hits: Mutex<Vec<FindHit>>,
    generation: AtomicU64,
    cancel: AtomicBool,
    complete: AtomicBool,
    phase: AtomicU8,
    first_error: Mutex<Option<CoreError>>,
}

impl Shared {
    fn phase(&self) -> EnumerationPhase {
        EnumerationPhase::from_u8(self.phase.load(Ordering::SeqCst))
    }

    fn set_phase(&self, phase: EnumerationPhase) {
        self.phase.store(phase as u8, Ordering::SeqCst);
    }

    fn bump(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
    }

    fn push_hit(&self, hit: FindHit) {
        lock_or_recover(&self.hits).push(hit);
        self.bump();
    }

    fn record_error(&self, err: CoreError) {
        let mut slot = lock_or_recover(&self.first_error);
        if slot.is_none() {
            *slot = Some(err);
        }
    }

    fn finish_ok(&self) {
        if self.phase() == EnumerationPhase::Failed {
            self.complete.store(true, Ordering::SeqCst);
            return;
        }
        self.set_phase(EnumerationPhase::Complete);
        self.complete.store(true, Ordering::SeqCst);
        self.bump();
    }

    fn finish_failed(&self, err: CoreError) {
        self.record_error(err);
        self.set_phase(EnumerationPhase::Failed);
        self.complete.store(true, Ordering::SeqCst);
        self.bump();
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }
}

/// Streaming find results with listing-shaped window queries.
pub struct FindSession {
    shared: Arc<Shared>,
}

impl std::fmt::Debug for FindSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FindSession")
            .field("generation", &self.generation())
            .field("is_complete", &self.is_complete())
            .finish_non_exhaustive()
    }
}

impl FindSession {
    /// Start a find with default options, system clock, and find deadline policy.
    ///
    /// Returns as soon as the worker is spawned — does not wait on `list`.
    ///
    /// Find reuses [`ListingDeadlinePolicy`] fields for Slow / hard-deadline
    /// signalling, but does **not** apply listing's `first_batch_by` (see
    /// worker `apply_deadlines`).
    pub fn start(provider: Arc<dyn VfsProvider + Send + Sync>, query: FindQuery) -> Result<Self> {
        Self::start_with_options(
            provider,
            query,
            FindOptions::default(),
            Arc::new(SystemClock),
            ListingDeadlinePolicy::default(),
        )
    }

    /// Start with explicit options / clock / deadline policy.
    pub fn start_with_options(
        provider: Arc<dyn VfsProvider + Send + Sync>,
        query: FindQuery,
        options: FindOptions,
        clock: Arc<dyn Clock>,
        policy: ListingDeadlinePolicy,
    ) -> Result<Self> {
        let shared = Arc::new(Shared {
            hits: Mutex::new(Vec::new()),
            generation: AtomicU64::new(0),
            cancel: AtomicBool::new(false),
            complete: AtomicBool::new(false),
            phase: AtomicU8::new(EnumerationPhase::Streaming as u8),
            first_error: Mutex::new(None),
        });
        let worker_shared = Arc::clone(&shared);
        thread::spawn(move || {
            find_worker(
                worker_shared,
                provider,
                query,
                options,
                clock.as_ref(),
                policy,
            );
        });
        Ok(Self { shared })
    }

    /// Bounded window over current hits. Never blocks on provider I/O.
    pub fn query_window(&self, offset: u64, len: u32) -> WindowResult {
        let hits = lock_or_recover(&self.shared.hits);
        let total = hits.len() as u64;
        let start = offset.min(total) as usize;
        let end = start.saturating_add(len as usize).min(hits.len());
        let rows: Vec<Row> = hits[start..end].iter().map(FindHit::to_row).collect();
        drop(hits);

        let phase = self.enumeration_phase();
        let api_phase = match phase {
            EnumerationPhase::Streaming => ApiEnumerationPhase::Streaming,
            EnumerationPhase::Slow => ApiEnumerationPhase::Slow,
            EnumerationPhase::Complete => ApiEnumerationPhase::Complete,
            EnumerationPhase::Failed => ApiEnumerationPhase::Failed,
        };
        let listing_error = if phase == EnumerationPhase::Failed {
            lock_or_recover(&self.shared.first_error)
                .clone()
                .map(ApiError::from)
        } else {
            None
        };

        WindowResult {
            rows,
            total,
            generation: self.generation(),
            cursor_index: None,
            complete: self.is_complete(),
            enumeration_phase: api_phase,
            listing_error,
        }
    }

    /// Stable hit at view index (for jump / feed-to-listbox).
    pub fn hit_at(&self, index: usize) -> Option<FindHit> {
        lock_or_recover(&self.shared.hits).get(index).cloned()
    }

    pub fn generation(&self) -> u64 {
        self.shared.generation.load(Ordering::SeqCst)
    }

    pub fn is_complete(&self) -> bool {
        self.shared.complete.load(Ordering::SeqCst)
    }

    pub fn enumeration_phase(&self) -> EnumerationPhase {
        self.shared.phase()
    }

    /// Signal the worker to stop appending hits and finish.
    pub fn cancel(&self) {
        self.shared.cancel.store(true, Ordering::SeqCst);
    }
}

impl Drop for FindSession {
    fn drop(&mut self) {
        self.shared.cancel.store(true, Ordering::SeqCst);
    }
}

fn find_worker(
    shared: Arc<Shared>,
    provider: Arc<dyn VfsProvider + Send + Sync>,
    query: FindQuery,
    options: FindOptions,
    clock: &dyn Clock,
    policy: ListingDeadlinePolicy,
) {
    let started = clock.now();
    let mut name_matcher = NameMatcher::new(&query.name_pattern);
    let content_needle = query.content_pattern.clone();
    let content_search = content_needle.is_some();
    let root = query.root.clone();

    let mut queue: VecDeque<VPath> = VecDeque::new();
    queue.push_back(query.root);

    while let Some(dir) = queue.pop_front() {
        if shared.cancelled() {
            shared.finish_ok();
            return;
        }
        if apply_deadlines(&shared, clock, policy, started) {
            return;
        }

        let stream = match provider.list(&dir, ListOptions::default()) {
            Ok(stream) => stream,
            Err(err) => {
                // Root list failure aborts; nested list errors are recorded
                // and the walk continues.
                if dir == root {
                    shared.finish_failed(CoreError::from(err));
                    return;
                }
                shared.record_error(CoreError::from(err));
                continue;
            }
        };

        if shared.cancelled() {
            shared.finish_ok();
            return;
        }

        for item in stream {
            if shared.cancelled() {
                shared.finish_ok();
                return;
            }
            let entry = match item {
                Ok(entry) => entry,
                Err(err) => {
                    shared.record_error(CoreError::from(err));
                    continue;
                }
            };

            let mut child = dir.clone();
            child.push(entry.name.clone());

            // Only real directories are descended — never symlink-to-dir
            // (match helm-ops plan walk policy).
            if matches!(entry.metadata.file_type, FileType::Dir) {
                queue.push_back(child.clone());
            }

            let display = entry.name.display();
            let casefolded = display.to_lowercase();
            let name_ok = name_matcher.matches(&casefolded);
            if !name_ok {
                continue;
            }

            if content_search {
                // Content applies only to readable non-directory files.
                if entry.metadata.is_dir() || entry.metadata.is_symlink() {
                    continue;
                }
                let needle = content_needle.as_deref().unwrap_or("");
                match provider.read(&child) {
                    Ok(mut handle) => {
                        match content_contains(&mut handle, needle, options.chunk_size, || {
                            shared.cancelled()
                        }) {
                            Ok(true) => shared.push_hit(FindHit::from_entry(child, &entry)),
                            Ok(false) => {}
                            Err(err) => shared.record_error(err),
                        }
                    }
                    Err(err) => shared.record_error(CoreError::from(err)),
                }
            } else {
                shared.push_hit(FindHit::from_entry(child, &entry));
            }

            // Leaving Slow once results exist.
            if shared.phase() == EnumerationPhase::Slow {
                shared.set_phase(EnumerationPhase::Streaming);
            }
        }
    }

    if shared.cancelled() {
        shared.finish_ok();
        return;
    }
    shared.finish_ok();
}

fn apply_deadlines(
    shared: &Shared,
    clock: &dyn Clock,
    policy: ListingDeadlinePolicy,
    started: std::time::Instant,
) -> bool {
    if shared.phase() == EnumerationPhase::Failed || shared.complete.load(Ordering::SeqCst) {
        return true;
    }
    let elapsed = clock.now().saturating_duration_since(started);
    let hit_count = lock_or_recover(&shared.hits).len();

    // Slow is UI feedback only — recursive walks often exceed listing's
    // slow_after before the first match.
    if hit_count == 0
        && elapsed >= policy.slow_after
        && shared.phase() == EnumerationPhase::Streaming
    {
        shared.set_phase(EnumerationPhase::Slow);
    }
    // Intentionally do NOT apply listing's `first_batch_by` (zero hits in
    // ~200ms → Fail). That policy is for a single-directory readdir; a
    // recursive find routinely spends longer walking before the first hit,
    // and aborting mid-walk looks like a successful empty result to callers
    // that only check `complete`. Hung individual list/read ops are not
    // modeled as a wall-clock "zero hits" deadline here — cancel + hard
    // deadline remain the walk-level abort knobs.
    if elapsed >= policy.hard_deadline {
        shared.finish_failed(CoreError::ListingTimeout);
        return true;
    }
    false
}
