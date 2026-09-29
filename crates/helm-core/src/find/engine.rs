//! Find session, query types, and recursive walk worker.

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use helm_api::{
    ApiError, EnumerationPhase as ApiEnumerationPhase, FindOutcome, FindQueryInfo, FindStatus, Row,
    WindowResult,
};
use helm_vfs::{DirEntry, FileType, ListOptions, VPath, VfsName, VfsProvider};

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

/// Upper bound on [`FindOptions::workers`] by default. Listing and opening
/// files are syscall-bound: past a handful of threads the file system's own
/// locking, not the core count, sets the ceiling.
const MAX_WORKERS: usize = 8;

/// Directories a worker may list ahead of the oldest one not yet published.
/// Hits publish in walk order, so everything listed past a slow directory
/// waits in memory; this bounds that backlog.
const LOOKAHEAD: u64 = 4096;

/// Tunables for a find walk (chunk size is injectable so tests can force
/// boundary straddles without huge files).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FindOptions {
    /// Max bytes per [`helm_vfs::ReadHandle::read`] on the content path.
    pub chunk_size: usize,
    /// Most threads listing directories and scanning file contents at once.
    /// Hits still land in single-threaded walk order. A thread starts only
    /// when queued work finds no idle one, so a small search stays on one.
    /// `0` is treated as `1`.
    pub workers: usize,
}

impl Default for FindOptions {
    fn default() -> Self {
        Self {
            chunk_size: 64 * 1024,
            workers: thread::available_parallelism()
                .map_or(1, |n| n.get())
                .clamp(1, MAX_WORKERS),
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
    /// How the walk settled ([`FindOutcome`] as `u8`, see
    /// [`outcome_to_u8`]): `Running` until the walk settles, then set once —
    /// the first settle wins.
    outcome: AtomicU8,
    /// Hit rows materialised by window queries — lets tests prove the status
    /// query builds none.
    #[cfg(test)]
    rows_served: AtomicU64,
    /// Walk scheduling (see [`Walk`]). Lock order: `walk` before `hits`,
    /// `current_dir` and `first_error`.
    walk: Mutex<Walk>,
    /// Signalled when claimable work appears or the walk settles.
    work: Condvar,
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

    /// Publish one directory's hits in one step: a single lock and a single
    /// generation bump, however many there are.
    fn push_hits(&self, new: impl IntoIterator<Item = FindHit>) {
        let mut hits = lock_or_recover(&self.hits);
        let before = hits.len();
        hits.extend(new);
        if hits.len() > before {
            self.bump();
            // Leaving Slow once results exist.
            if self.phase() == EnumerationPhase::Slow {
                self.set_phase(EnumerationPhase::Streaming);
            }
        }
    }

    /// Set the cancel flag and wake every idle worker to observe it.
    fn request_cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
        // Passing through the lock orders this wake-up after any worker's
        // check of the flag, so no worker can miss it and sleep on.
        drop(lock_or_recover(&self.walk));
        self.work.notify_all();
    }

    fn record_error(&self, err: CoreError) {
        let mut slot = lock_or_recover(&self.first_error);
        if slot.is_none() {
            *slot = Some(err);
        }
    }

    fn outcome(&self) -> FindOutcome {
        outcome_from_u8(self.outcome.load(Ordering::SeqCst))
    }

    /// Record how the walk settled unless it already has (first wins).
    fn settle_outcome(&self, outcome: FindOutcome) {
        // A lost race means an earlier settle already recorded the outcome.
        let _already_settled = self.outcome.compare_exchange(
            outcome_to_u8(FindOutcome::Running),
            outcome_to_u8(outcome),
            Ordering::SeqCst,
            Ordering::SeqCst,
        );
    }

    /// Settle without a failure: `outcome` is [`FindOutcome::Exhausted`]
    /// when the walk ran out of work, [`FindOutcome::Stopped`] when a stop
    /// ended it first. Both keep the legacy `Complete` phase.
    fn finish_ok(&self, outcome: FindOutcome) {
        *lock_or_recover(&self.current_dir) = None;
        if self.phase() == EnumerationPhase::Failed {
            self.complete.store(true, Ordering::SeqCst);
            return;
        }
        self.settle_outcome(outcome);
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
        self.settle_outcome(FindOutcome::Failed);
        self.set_phase(EnumerationPhase::Failed);
        self.complete.store(true, Ordering::SeqCst);
        *lock_or_recover(&self.current_dir) = None;
        self.bump();
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }
}

fn outcome_to_u8(outcome: FindOutcome) -> u8 {
    match outcome {
        FindOutcome::Unknown => 0,
        FindOutcome::Running => 1,
        FindOutcome::Stopped => 2,
        FindOutcome::Exhausted => 3,
        FindOutcome::Failed => 4,
    }
}

fn outcome_from_u8(value: u8) -> FindOutcome {
    match value {
        1 => FindOutcome::Running,
        2 => FindOutcome::Stopped,
        3 => FindOutcome::Exhausted,
        4 => FindOutcome::Failed,
        _ => FindOutcome::Unknown,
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
    /// Bounded criteria as submitted to `find.start` (see
    /// [`Self::with_submitted`]); `None` for a session started directly
    /// from a [`FindQuery`].
    submitted: Option<FindQueryInfo>,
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
        let started = clock.now();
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
            outcome: AtomicU8::new(outcome_to_u8(FindOutcome::Running)),
            #[cfg(test)]
            rows_served: AtomicU64::new(0),
            walk: Mutex::new(Walk::new(query.root.clone(), started)),
            work: Condvar::new(),
        });
        let summary = FindSummary {
            root: query.root.display(),
            pattern: query.name_pattern.clone(),
        };
        // Compiled once for the whole walk, not per file.
        let content_matcher = query.content_pattern.as_deref().map(|needle| {
            ContentMatcher::new(
                needle,
                ContentMatchOptions {
                    case_sensitive: query.filters.case_sensitive,
                    whole_words: query.filters.whole_words,
                },
            )
        });
        let context = Arc::new(WalkContext {
            shared: Arc::clone(&shared),
            provider,
            filters: query.filters,
            name_matcher,
            content_matcher,
            chunk_size: options.chunk_size,
            max_workers: options.workers.max(1),
            clock,
            policy,
            started,
        });
        // One thread up front; the walk starts more as work queues up.
        thread::spawn(move || walk_worker(&context));
        Ok(Self {
            shared,
            summary,
            submitted: None,
        })
    }

    /// Attach the bounded summary of the criteria this session was
    /// submitted with — what `find.start` resolved them to — so observations
    /// can label and reopen it without a frontend draft.
    pub fn with_submitted(mut self, submitted: FindQueryInfo) -> Self {
        self.submitted = Some(submitted);
        self
    }

    /// The submitted criteria summary, when the session was started through
    /// `find.start`.
    pub fn submitted(&self) -> Option<&FindQueryInfo> {
        self.submitted.as_ref()
    }

    /// This session's identity: its windows' `source_id`, new for every
    /// session and never shared with another listing or search.
    pub fn source_id(&self) -> u64 {
        self.shared.source_id
    }

    /// How the walk ended — `Running` until it settles. See
    /// [`FindOutcome`] for the mapping onto phase / `complete`.
    pub fn outcome(&self) -> FindOutcome {
        self.shared.outcome()
    }

    /// Status and counts without materialising any hit row — the bounded
    /// background observation (`Query::FindStatus`): an empty window past
    /// the last hit carries every count and flag a full window does.
    pub fn status(&self) -> FindStatus {
        let window = self.query_window(u64::MAX, 0);
        FindStatus {
            session: window.source_id,
            generation: window.generation,
            total: window.total,
            scanned: self.scanned(),
            complete: window.complete,
            enumeration_phase: window.enumeration_phase,
            outcome: self.outcome(),
            failure: window.listing_error,
            current_dir: self.current_dir(),
            query: self.submitted.clone(),
        }
    }

    /// Hit rows window queries have materialised so far.
    #[cfg(test)]
    pub(crate) fn rows_served(&self) -> u64 {
        self.shared.rows_served.load(Ordering::SeqCst)
    }

    /// Bounded window over current hits. Never blocks on provider I/O.
    pub fn query_window(&self, offset: u64, len: u32) -> WindowResult {
        let hits = lock_or_recover(&self.shared.hits);
        let total = hits.len() as u64;
        let start = offset.min(total) as usize;
        let end = start.saturating_add(len as usize).min(hits.len());
        let rows: Vec<Row> = hits[start..end].iter().map(FindHit::to_row).collect();
        #[cfg(test)]
        self.shared
            .rows_served
            .fetch_add(rows.len() as u64, Ordering::SeqCst);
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
        self.shared.request_cancel();
    }
}

impl Drop for FindSession {
    fn drop(&mut self) {
        self.shared.request_cancel();
    }
}

/// A directory to list: its number in walk order, and its depth (the root
/// is depth 0, so its own entries are the depth-0 candidates a
/// `max_depth: Some(0)` walk still matches).
struct DirTask {
    seq: u64,
    dir: VPath,
    depth: u32,
}

/// One listed directory, waiting for its turn to publish.
#[derive(Default)]
struct DirOutcome {
    /// Entries that passed the filters, in listing order. A content
    /// candidate stays `Some` until its scan rules it out.
    hits: Vec<Option<FindHit>>,
    /// Subdirectories to walk, in listing order, with their depth.
    subdirs: Vec<(VPath, u32)>,
    /// Content scans of `hits` still outstanding.
    pending_scans: usize,
}

enum Task {
    List(DirTask),
    Scan { seq: u64, slot: usize, path: VPath },
}

/// Scheduling state the walk's worker threads share.
///
/// Directories are numbered when their parent is published, so the numbers
/// follow exactly the breadth-first order a single-threaded walk visits.
/// Workers list directories and scan files in any order; outcomes publish
/// (hits appended, subdirectories numbered) strictly by number. Parallelism
/// changes how fast hits arrive, never which or in what order.
struct Walk {
    /// Numbered directories nobody has claimed, in number order.
    dirs: VecDeque<DirTask>,
    /// Content scans nobody has claimed, by (directory number, hit slot).
    scans: BTreeMap<(u64, usize), VPath>,
    /// Listed directories not published yet, by number.
    outcomes: BTreeMap<u64, DirOutcome>,
    /// Number the next discovered directory gets.
    next_seq: u64,
    /// Oldest directory not published yet.
    next_publish: u64,
    /// (scanned count at last observed progress, when it was observed) — the
    /// hard deadline measures STALL, not total walk time. A content search
    /// over a large tree legitimately runs for minutes with live progress,
    /// a Stop button, and cancel; only a walk that stops advancing is dead.
    last_progress: (u64, Instant),
    /// Worker threads started, and how many of them wait for work.
    workers: usize,
    idle: usize,
    /// Set once the walk has settled — completed, failed or cancelled. No
    /// worker claims or publishes anything after.
    finished: bool,
}

impl Walk {
    fn new(root: VPath, started: Instant) -> Self {
        Self {
            dirs: VecDeque::from([DirTask {
                seq: 0,
                dir: root,
                depth: 0,
            }]),
            scans: BTreeMap::new(),
            outcomes: BTreeMap::new(),
            next_seq: 1,
            next_publish: 0,
            last_progress: (0, started),
            workers: 1,
            idle: 0,
            finished: false,
        }
    }

    /// The claimable task earliest in walk order: work that unblocks
    /// publishing goes first, which also keeps the backlog small.
    fn claim(&mut self) -> Option<Task> {
        let horizon = self.next_publish.saturating_add(LOOKAHEAD);
        let dir_seq = self
            .dirs
            .front()
            .map(|task| task.seq)
            .filter(|&seq| seq < horizon);
        if let Some(scan) = self.scans.first_entry() {
            if dir_seq.is_none_or(|dir_seq| scan.key().0 <= dir_seq) {
                let ((seq, slot), path) = scan.remove_entry();
                return Some(Task::Scan { seq, slot, path });
            }
        }
        dir_seq?;
        self.dirs.pop_front().map(Task::List)
    }

    fn has_work(&self) -> bool {
        !self.dirs.is_empty() || !self.scans.is_empty()
    }

    /// Publish every outcome that is next in walk order and fully scanned,
    /// and finish the walk once nothing is left. Returns whether anything
    /// published (which can make new work claimable).
    fn publish(&mut self, shared: &Shared) -> bool {
        let mut published = false;
        while let Some(next) = self.outcomes.first_entry() {
            if *next.key() != self.next_publish
                || next.get().pending_scans > 0
                || shared.cancelled()
            {
                break;
            }
            let outcome = next.remove();
            shared.push_hits(outcome.hits.into_iter().flatten());
            for (dir, depth) in outcome.subdirs {
                self.dirs.push_back(DirTask {
                    seq: self.next_seq,
                    dir,
                    depth,
                });
                self.next_seq += 1;
            }
            self.next_publish += 1;
            published = true;
        }
        if self.next_publish == self.next_seq {
            self.finish(shared, Settle::Complete);
        }
        published
    }

    fn finish(&mut self, shared: &Shared, how: Settle) {
        if self.finished {
            return;
        }
        self.finished = true;
        match how {
            Settle::Complete => shared.finish_ok(FindOutcome::Exhausted),
            Settle::Stopped => shared.finish_ok(FindOutcome::Stopped),
            Settle::Failed(err) => shared.finish_failed(err),
        }
    }
}

enum Settle {
    /// Every queued directory published: the walk is exhausted.
    Complete,
    /// A stop/cancel ended the walk with work left: settles with the legacy
    /// `Complete` phase, but outcome `Stopped`.
    Stopped,
    Failed(CoreError),
}

/// Everything the walk's workers read, shared by all of them.
struct WalkContext {
    shared: Arc<Shared>,
    provider: Arc<dyn VfsProvider + Send + Sync>,
    filters: FindFilters,
    /// Cloned per worker: matching reuses a per-matcher scratch buffer.
    name_matcher: FindNameMatcher,
    content_matcher: Option<ContentMatcher>,
    chunk_size: usize,
    max_workers: usize,
    clock: Arc<dyn Clock>,
    policy: ListingDeadlinePolicy,
    started: Instant,
}

/// One walk thread: claim the earliest task, run it without the lock, file
/// the result and publish whatever became publishable, until the walk
/// settles.
fn walk_worker(context: &Arc<WalkContext>) {
    let shared = &context.shared;
    let mut name_matcher = context.name_matcher.clone();
    loop {
        let (task, start_another, spare) = {
            let mut walk = lock_or_recover(&shared.walk);
            let task = loop {
                if walk.finished {
                    return;
                }
                if shared.cancelled() {
                    walk.finish(shared, Settle::Stopped);
                    drop(walk);
                    shared.work.notify_all();
                    return;
                }
                if let Some(task) = walk.claim() {
                    break task;
                }
                walk.idle += 1;
                walk = shared
                    .work
                    .wait(walk)
                    .unwrap_or_else(PoisonError::into_inner);
                walk.idle -= 1;
            };
            if let Task::List(list) = &task {
                // Checked before each listing, as the serial walk always did.
                if apply_deadlines(
                    shared,
                    context.clock.as_ref(),
                    context.policy,
                    context.started,
                    &mut walk.last_progress,
                ) {
                    walk.finished = true;
                    drop(walk);
                    shared.work.notify_all();
                    return;
                }
                *lock_or_recover(&shared.current_dir) = Some(list.dir.display());
            }
            // More work queued and nobody idle to take it: start a thread.
            let start_another =
                walk.idle == 0 && walk.has_work() && walk.workers < context.max_workers;
            if start_another {
                walk.workers += 1;
            }
            // Helper threads a listing may start: what the walk's cap leaves
            // beside its busy workers, so a big directory still lists in
            // parallel at a narrow point of the walk but nested pools never
            // add up to more threads than the machine has.
            let spare = context.max_workers.saturating_sub(walk.workers - walk.idle);
            (task, start_another, spare)
        };
        if start_another {
            spawn_worker(context);
        }

        match task {
            Task::List(list) => {
                let listed = list_dir(context, &mut name_matcher, &list, spare);
                let mut walk = lock_or_recover(&shared.walk);
                if walk.finished {
                    return;
                }
                match listed {
                    Ok((outcome, scans)) => {
                        walk.scans.extend(
                            scans
                                .into_iter()
                                .map(|(slot, path)| ((list.seq, slot), path)),
                        );
                        walk.outcomes.insert(list.seq, outcome);
                    }
                    // Root list failure aborts; nested list errors are
                    // recorded and the walk continues.
                    Err(err) if list.seq == 0 => walk.finish(shared, Settle::Failed(err)),
                    Err(err) => {
                        shared.record_error(err);
                        walk.outcomes.insert(list.seq, DirOutcome::default());
                    }
                }
                walk.publish(shared);
                drop(walk);
                shared.work.notify_all();
            }
            Task::Scan { seq, slot, path } => {
                let matched = scan_file(context, &path);
                let mut walk = lock_or_recover(&shared.walk);
                if walk.finished {
                    return;
                }
                if let Some(outcome) = walk.outcomes.get_mut(&seq) {
                    if !matched {
                        if let Some(hit) = outcome.hits.get_mut(slot) {
                            *hit = None;
                        }
                    }
                    outcome.pending_scans = outcome.pending_scans.saturating_sub(1);
                }
                if walk.publish(shared) {
                    drop(walk);
                    shared.work.notify_all();
                }
            }
        }
    }
}

fn spawn_worker(context: &Arc<WalkContext>) {
    let worker = Arc::clone(context);
    let spawned = thread::Builder::new()
        .name("helm-find".into())
        .spawn(move || walk_worker(&worker));
    if spawned.is_err() {
        // One thread fewer is slower, never wrong: the others drain the queue.
        lock_or_recover(&context.shared.walk).workers -= 1;
    }
}

/// List one directory with at most `spare` helper threads: count its
/// entries, apply every filter but content, and return content candidates
/// to scan as `(hit slot, path)`.
fn list_dir(
    context: &WalkContext,
    name_matcher: &mut FindNameMatcher,
    task: &DirTask,
    spare: usize,
) -> Result<(DirOutcome, Vec<(usize, VPath)>)> {
    let shared = &context.shared;
    let opts = ListOptions {
        max_workers: Some(spare),
    };
    let stream = context.provider.list(&task.dir, opts)?;
    let mut outcome = DirOutcome::default();
    let mut scans = Vec::new();
    for item in stream {
        if shared.cancelled() {
            break;
        }
        let entry = match item {
            Ok(entry) => entry,
            Err(err) => {
                shared.record_error(CoreError::from(err));
                continue;
            }
        };
        shared.scanned.fetch_add(1, Ordering::SeqCst);

        // Only real directories are descended — never symlink-to-dir
        // (match helm-ops plan walk policy). Depth-capped walks stop
        // enqueuing once the cap's level is being listed.
        let descend = matches!(entry.metadata.file_type, FileType::Dir)
            && context.filters.max_depth.is_none_or(|cap| task.depth < cap);
        let passes = entry_passes_filters(name_matcher, &entry, &context.filters);
        if !descend && !passes {
            // Most entries end here; a full path costs an allocation per
            // segment, so it is built only for entries that need one.
            continue;
        }
        let child = child_path(&task.dir, &entry.name);
        if descend {
            outcome.subdirs.push((child.clone(), task.depth + 1));
        }
        if !passes {
            continue;
        }
        if context.content_matcher.is_some() {
            // Content applies only to readable non-directory files.
            if entry.metadata.is_dir() || entry.metadata.is_symlink() {
                continue;
            }
            scans.push((outcome.hits.len(), child.clone()));
        }
        outcome.hits.push(Some(FindHit::from_entry(child, &entry)));
    }
    outcome.pending_scans = scans.len();
    Ok((outcome, scans))
}

/// `dir` + `name`, allocated at its final size.
fn child_path(dir: &VPath, name: &VfsName) -> VPath {
    let mut segments = Vec::with_capacity(dir.segments().len() + 1);
    segments.extend_from_slice(dir.segments());
    segments.push(name.clone());
    VPath::from_segments(segments)
}

/// Whether the file at `path` contains the content needle.
///
/// Open/read failures are SKIPS, not errors: the spec scopes content search
/// to "readable non-directory files", and real trees contain unreadable
/// candidates as a matter of course — /tmp holds unix sockets (open =>
/// ENXIO "no such device or address"), other users' files deny permission.
/// One such entry must not taint the session's error slot, let alone the
/// whole walk.
fn scan_file(context: &WalkContext, path: &VPath) -> bool {
    let Some(matcher) = &context.content_matcher else {
        return true;
    };
    context.provider.read(path).is_ok_and(|mut handle| {
        matches!(
            content_contains(&mut handle, matcher, context.chunk_size, || {
                context.shared.cancelled()
            }),
            Ok(true)
        )
    })
}

/// Name / target / size / mtime gates, in that order; content is applied by
/// the caller afterwards (it needs provider I/O).
fn entry_passes_filters(
    name_matcher: &mut FindNameMatcher,
    entry: &DirEntry,
    filters: &FindFilters,
) -> bool {
    // Borrowed, not copied, for any name that is valid Unicode.
    let display = entry.name.as_os_str().to_string_lossy();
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
