//! Find session, query types, and recursive walk worker.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use helm_api::{ApiError, EnumerationPhase as ApiEnumerationPhase, Row, WindowResult};
use helm_vfs::{DirEntry, FileType, ListOptions, VPath, VfsProvider};

use crate::clock::{Clock, SystemClock};
use crate::error::{CoreError, Result};
use crate::listing_deadline::{EnumerationPhase, ListingDeadlinePolicy};
use crate::name_filter::FindNameMatcher;

use super::content::{content_contains, ContentMatchOptions, ContentMatcher};

fn lock_or_recover<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Which entry kinds a find returns (power-search filter).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FindTarget {
    /// Files and directories (today's behavior).
    #[default]
    All,
    /// Non-directories only (regular files, symlinks).
    Files,
    /// Directories only.
    Dirs,
}

/// Power-search filters on a find walk. `Default` reproduces the original
/// behavior: case-insensitive plain name match, no type/size/date/depth
/// restriction.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FindFilters {
    /// Case-sensitive name and content matching (default: insensitive).
    pub case_sensitive: bool,
    /// Treat every `;`-separated name pattern part as a regular expression.
    pub regex: bool,
    /// Content matches must be whole words (ASCII word bytes).
    pub whole_words: bool,
    /// Entry-kind restriction.
    pub target: FindTarget,
    /// Minimum entry size in bytes. Setting a size filter restricts results
    /// to files (directory sizes are filesystem implementation details).
    pub size_min: Option<u64>,
    /// Maximum entry size in bytes.
    pub size_max: Option<u64>,
    /// Only entries modified at or after this unix-second timestamp. Entries
    /// with no mtime are excluded whenever a date filter is set.
    pub modified_after: Option<i64>,
    /// Only entries modified at or before this unix-second timestamp.
    pub modified_before: Option<i64>,
    /// Walk depth cap: root's own entries are depth 0 — `Some(0)` matches
    /// root entries only, `Some(1)` one level down, `None` unlimited.
    pub max_depth: Option<u32>,
}

/// Name (+ optional content) find parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindQuery {
    /// Directory to start the recursive walk from.
    pub root: VPath,
    /// Quick-filter name pattern. Empty means every entry name matches
    /// (combined with a content pattern: all regular files are
    /// content-scanned). `;` separates OR'ed alternatives.
    pub name_pattern: String,
    /// Optional UTF-8 substring to search inside candidate files. `None` or
    /// empty disables content search.
    pub content_pattern: Option<String>,
    /// Power-search filters (default = original behavior).
    pub filters: FindFilters,
}

impl FindQuery {
    /// Build a query. Empty `content` is treated as no content filter.
    pub fn new(root: VPath, name_pattern: impl Into<String>, content: Option<String>) -> Self {
        Self {
            root,
            name_pattern: name_pattern.into(),
            content_pattern: content.filter(|s| !s.is_empty()),
            filters: FindFilters::default(),
        }
    }

    /// Attach power-search filters.
    pub fn with_filters(mut self, filters: FindFilters) -> Self {
        self.filters = filters;
        self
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
            // A find hit is not a row of any tab's own listing, so no owned
            // Cut offer can name it — see `Row::pending_cut`.
            pending_cut: false,
            // Nor a row of any enumeration the rename token identifies: a find
            // hit's name is a full path and its listing slot is not one an
            // inline rename draft can be captured from.
            entry_token: None,
        }
    }
}

struct Shared {
    source_id: u64,
    hits: Mutex<Vec<FindHit>>,
    generation: AtomicU64,
    cancel: AtomicBool,
    complete: AtomicBool,
    phase: AtomicU8,
    /// Entries visited by the walk (hits or not) — progress feedback.
    scanned: AtomicU64,
    /// Directory the walk is currently listing (display string) — progress
    /// feedback. `None` once the walk settles (complete, failed, cancelled).
    current_dir: Mutex<Option<String>>,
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
        let mut hits = lock_or_recover(&self.hits);
        hits.push(hit);
        self.bump();
    }

    fn record_error(&self, err: CoreError) {
        let mut slot = lock_or_recover(&self.first_error);
        if slot.is_none() {
            *slot = Some(err);
        }
    }

    fn finish_ok(&self) {
        *lock_or_recover(&self.current_dir) = None;
        if self.phase() == EnumerationPhase::Failed {
            self.complete.store(true, Ordering::SeqCst);
            return;
        }
        self.set_phase(EnumerationPhase::Complete);
        self.complete.store(true, Ordering::SeqCst);
        self.bump();
    }

    fn finish_failed(&self, err: CoreError) {
        // Overwrite, never record_error: the slot may hold an incidental
        // per-entry error from earlier in the walk (an unreadable socket,
        // a permission-denied subtree), and reporting THAT as the reason
        // the walk died sends the user chasing the wrong problem.
        *lock_or_recover(&self.first_error) = Some(err);
        self.set_phase(EnumerationPhase::Failed);
        self.complete.store(true, Ordering::SeqCst);
        *lock_or_recover(&self.current_dir) = None;
        self.bump();
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }
}

/// Display summary of a find's query, captured at start — shown by pane
/// chrome when a tab is fed the results (`find.feed_to_listbox`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindSummary {
    /// Walk root as a display string.
    pub root: String,
    /// Name pattern as typed (`;`-separated alternatives, or a regex).
    pub pattern: String,
}

/// Streaming find results with listing-shaped window queries.
pub struct FindSession {
    shared: Arc<Shared>,
    summary: FindSummary,
}

impl std::fmt::Debug for FindSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FindSession")
            .field("generation", &self.generation())
            .field("is_complete", &self.is_complete())
            .finish_non_exhaustive()
    }
}

/// Find's own indicator (Slow) threshold, pinned independently of
/// [`ListingDeadlinePolicy::default`] so a change to listing's default
/// `slow_after` (Phase 5 network listing budgets) does not move find's Slow
/// badge timing — find must keep behaving exactly as it did before that
/// change. `stall_after` is unused by find's own `apply_deadlines` (which
/// applies `hard_deadline` for a different, no-progress rule instead), so it
/// is left at whatever [`ListingDeadlinePolicy::default`] carries.
fn default_find_deadline_policy() -> ListingDeadlinePolicy {
    ListingDeadlinePolicy {
        slow_after: Duration::from_millis(50),
        ..ListingDeadlinePolicy::default()
    }
}

impl FindSession {
    /// Start a find with default options, system clock, and find deadline policy.
    ///
    /// Returns as soon as the worker is spawned — does not wait on `list`.
    ///
    /// Find reuses [`ListingDeadlinePolicy`] fields for Slow / hard-deadline
    /// signalling, but does **not** apply listing's stall threshold (see
    /// worker `apply_deadlines`), and pins its own indicator threshold — see
    /// [`default_find_deadline_policy`].
    pub fn start(provider: Arc<dyn VfsProvider + Send + Sync>, query: FindQuery) -> Result<Self> {
        Self::start_with_options(
            provider,
            query,
            FindOptions::default(),
            Arc::new(SystemClock),
            default_find_deadline_policy(),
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
        // Compile the name matcher BEFORE spawning: an invalid regex pattern
        // fails `start` instead of running a walk that can never match.
        let name_matcher = FindNameMatcher::new(
            &query.name_pattern,
            query.filters.case_sensitive,
            query.filters.regex,
        )?;
        let shared = Arc::new(Shared {
            source_id: crate::session::next_source_id(),
            hits: Mutex::new(Vec::new()),
            generation: AtomicU64::new(0),
            cancel: AtomicBool::new(false),
            complete: AtomicBool::new(false),
            phase: AtomicU8::new(EnumerationPhase::Streaming as u8),
            scanned: AtomicU64::new(0),
            current_dir: Mutex::new(None),
            first_error: Mutex::new(None),
        });
        let summary = FindSummary {
            root: query.root.display(),
            pattern: query.name_pattern.clone(),
        };
        let worker_shared = Arc::clone(&shared);
        thread::spawn(move || {
            find_worker(
                worker_shared,
                provider,
                query,
                name_matcher,
                options,
                clock.as_ref(),
                policy,
            );
        });
        Ok(Self { shared, summary })
    }

    /// Bounded window over current hits. Never blocks on provider I/O.
    pub fn query_window(&self, offset: u64, len: u32) -> WindowResult {
        let hits = lock_or_recover(&self.shared.hits);
        let total = hits.len() as u64;
        let start = offset.min(total) as usize;
        let end = start.saturating_add(len as usize).min(hits.len());
        let rows: Vec<Row> = hits[start..end].iter().map(FindHit::to_row).collect();
        let generation = self.generation();
        drop(hits);

        let phase = self.enumeration_phase();
        let api_phase = match phase {
            EnumerationPhase::Streaming => ApiEnumerationPhase::Streaming,
            EnumerationPhase::Slow => ApiEnumerationPhase::Slow,
            EnumerationPhase::Complete => ApiEnumerationPhase::Complete,
            EnumerationPhase::Failed => ApiEnumerationPhase::Failed,
            // Find never sets these itself (no stall/cancel signalling yet);
            // arms exist only because the core enum is shared with listing.
            EnumerationPhase::Stalled => ApiEnumerationPhase::Stalled,
            EnumerationPhase::Cancelled => ApiEnumerationPhase::Cancelled,
        };
        let listing_error = if phase == EnumerationPhase::Failed {
            lock_or_recover(&self.shared.first_error)
                .clone()
                .map(ApiError::from)
        } else {
            None
        };

        WindowResult {
            source_id: self.shared.source_id,
            rows,
            total,
            generation,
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

    /// Resolve a rendered hit without ever using its lossy display label.
    pub(crate) fn export_path(
        &self,
        source_id: u64,
        generation: u64,
        index: usize,
        clamp_cursor: bool,
    ) -> Result<VPath> {
        let hits = lock_or_recover(&self.shared.hits);
        if source_id == 0 || source_id != self.shared.source_id {
            return Err(CoreError::InvalidArguments {
                id: "file.export".into(),
                message: "The source search was replaced; select the file again".into(),
            });
        }
        let actual = self.generation();
        if generation != actual {
            return Err(CoreError::CursorGenerationMismatch {
                expected: generation,
                actual,
            });
        }
        let index = if clamp_cursor {
            index.min(hits.len().saturating_sub(1))
        } else {
            index
        };
        hits.get(index)
            .map(|hit| hit.path.clone())
            .ok_or(CoreError::NothingChosen)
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

    /// Entries visited by the walk so far (hits or not) — progress feedback.
    pub fn scanned(&self) -> u64 {
        self.shared.scanned.load(Ordering::SeqCst)
    }

    /// Directory the walk is currently listing (display string), or `None`
    /// once the walk has settled — a settled walk is no longer "in" any
    /// directory, so `None` is the steady state for complete/failed/cancelled.
    pub fn current_dir(&self) -> Option<String> {
        lock_or_recover(&self.shared.current_dir).clone()
    }

    /// Display summary of the query this session is walking.
    pub fn summary(&self) -> &FindSummary {
        &self.summary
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
    mut name_matcher: FindNameMatcher,
    options: FindOptions,
    clock: &dyn Clock,
    policy: ListingDeadlinePolicy,
) {
    let started = clock.now();
    // (scanned count at last observed progress, when it was observed) — the
    // hard deadline measures STALL, not total walk time. A content search
    // over a large tree legitimately runs for minutes with live progress,
    // a Stop button, and cancel; only a walk that stops advancing is dead.
    let mut last_progress = (0u64, started);
    let filters = query.filters.clone();
    // Compiled once for the whole walk, not per file.
    let content_matcher = query.content_pattern.as_deref().map(|needle| {
        ContentMatcher::new(
            needle,
            ContentMatchOptions {
                case_sensitive: filters.case_sensitive,
                whole_words: filters.whole_words,
            },
        )
    });
    let root = query.root.clone();

    // (directory, depth): the root is depth 0, so its own entries are the
    // depth-0 candidates a `max_depth: Some(0)` walk still matches.
    let mut queue: VecDeque<(VPath, u32)> = VecDeque::new();
    queue.push_back((query.root, 0));

    while let Some((dir, depth)) = queue.pop_front() {
        if shared.cancelled() {
            shared.finish_ok();
            return;
        }
        if apply_deadlines(&shared, clock, policy, started, &mut last_progress) {
            return;
        }
        *lock_or_recover(&shared.current_dir) = Some(dir.display());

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
            shared.scanned.fetch_add(1, Ordering::SeqCst);

            let mut child = dir.clone();
            child.push(entry.name.clone());

            // Only real directories are descended — never symlink-to-dir
            // (match helm-ops plan walk policy). Depth-capped walks stop
            // enqueuing once the cap's level is being listed.
            if matches!(entry.metadata.file_type, FileType::Dir)
                && filters.max_depth.is_none_or(|cap| depth < cap)
            {
                queue.push_back((child.clone(), depth + 1));
            }

            if !entry_passes_filters(&mut name_matcher, &entry, &filters) {
                continue;
            }

            if let Some(matcher) = &content_matcher {
                // Content applies only to readable non-directory files.
                if entry.metadata.is_dir() || entry.metadata.is_symlink() {
                    continue;
                }
                // Open/read failures are SKIPS, not errors: the spec scopes
                // content search to "readable non-directory files", and real
                // trees contain unreadable candidates as a matter of course —
                // /tmp holds unix sockets (open => ENXIO "no such device or
                // address") and FIFOs (the local provider refuses them rather
                // than block in open), other users' files deny permission.
                // One such entry must not taint the session's error slot, let
                // alone the whole walk.
                if let Ok(mut handle) = provider.read(&child) {
                    if let Ok(true) =
                        content_contains(&mut handle, matcher, options.chunk_size, || {
                            shared.cancelled()
                        })
                    {
                        shared.push_hit(FindHit::from_entry(child, &entry));
                    }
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

/// Name / target / size / mtime gates, in that order; content is applied by
/// the caller afterwards (it needs provider I/O).
fn entry_passes_filters(
    name_matcher: &mut FindNameMatcher,
    entry: &DirEntry,
    filters: &FindFilters,
) -> bool {
    let display = entry.name.display();
    if !name_matcher.matches(&display) {
        return false;
    }
    let is_dir = entry.metadata.is_dir();
    match filters.target {
        FindTarget::All => {}
        FindTarget::Files if is_dir => return false,
        FindTarget::Dirs if !is_dir => return false,
        _ => {}
    }
    // Size filters apply to files only — a directory's st_size is a
    // filesystem implementation detail (4096 on most ext4 dirs) and matching
    // it would pollute results (TC semantics: size criteria select files).
    let size_filter_set = filters.size_min.is_some() || filters.size_max.is_some();
    if size_filter_set {
        if is_dir {
            return false;
        }
        if filters
            .size_min
            .is_some_and(|min| entry.metadata.size < min)
            || filters
                .size_max
                .is_some_and(|max| entry.metadata.size > max)
        {
            return false;
        }
    }
    // Any date filter set → entries with no mtime are excluded.
    if filters.modified_after.is_some() || filters.modified_before.is_some() {
        match entry.metadata.mtime {
            Some(mtime) => {
                if filters.modified_after.is_some_and(|after| mtime < after)
                    || filters.modified_before.is_some_and(|before| mtime > before)
                {
                    return false;
                }
            }
            None => return false,
        }
    }
    true
}

fn apply_deadlines(
    shared: &Shared,
    clock: &dyn Clock,
    policy: ListingDeadlinePolicy,
    started: std::time::Instant,
    last_progress: &mut (u64, std::time::Instant),
) -> bool {
    if shared.phase() == EnumerationPhase::Failed || shared.complete.load(Ordering::SeqCst) {
        return true;
    }
    let now = clock.now();
    let elapsed = now.saturating_duration_since(started);
    let hit_count = lock_or_recover(&shared.hits).len();

    // Slow is UI feedback only — recursive walks often exceed listing's
    // slow_after before the first match.
    if hit_count == 0
        && elapsed >= policy.slow_after
        && shared.phase() == EnumerationPhase::Streaming
    {
        shared.set_phase(EnumerationPhase::Slow);
    }
    // Intentionally do NOT apply listing's stall threshold (zero hits past
    // `stall_after` → Stalled). That policy is for a single-directory
    // readdir; a recursive find routinely spends longer walking before the
    // first hit, and marking a whole in-progress walk "stalled" over that
    // looks wrong to callers that only check `complete`. And the hard
    // deadline measures STALL —
    // time since the walk last advanced `scanned` — never total duration:
    // a long content search with live progress is healthy, and killing it
    // at listing's 30s wall-clock made every big find "Fail" mid-flight.
    // Cancel and Stop remain the user's abort knobs.
    let scanned = shared.scanned.load(Ordering::SeqCst);
    if scanned != last_progress.0 {
        *last_progress = (scanned, now);
    }
    if now.saturating_duration_since(last_progress.1) >= policy.hard_deadline {
        shared.finish_failed(CoreError::ListingTimeout);
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Task 2.4 (item 2): `FindSession::start` must construct its policy
    /// with the pre-existing 50 ms indicator threshold regardless of
    /// listing's own default — raising listing's `slow_after` (Phase 5
    /// network listing budgets) must not silently move find's Slow badge
    /// timing. The `assert_ne!` guards against this test passing vacuously
    /// if listing's default ever again happens to equal find's pinned
    /// value.
    #[test]
    fn task_2_4_default_find_deadline_policy_pins_legacy_indicator_threshold() {
        let policy = default_find_deadline_policy();
        assert_eq!(
            policy.slow_after,
            Duration::from_millis(50),
            "find's indicator threshold must stay pinned at its historical value"
        );
        assert_ne!(
            policy.slow_after,
            ListingDeadlinePolicy::default().slow_after,
            "this pin is only meaningful while it differs from listing's own default"
        );
    }
}
