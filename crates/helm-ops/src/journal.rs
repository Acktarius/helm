//! The queue's durable record.
//!
//! # Why this module touches a real file
//!
//! Every other module in this crate reaches the filesystem only through
//! [`helm_vfs::VfsProvider`], and `tests/independence.rs` enforces it. This one
//! does not, and the exception is narrow and argued rather than convenient.
//!
//! The journal is not an *operation path* — it is the engine's own state, and
//! it needs two things the VFS contract deliberately does not offer: appending
//! to an existing file, and forcing a write to the medium before continuing.
//! `VfsProvider::write` is create-or-replace with atomic publish (ADR-0012),
//! which is exactly the wrong shape: rewriting the whole journal on every
//! checkpoint would turn a crash into a truncated document that might still
//! parse, and there is no way to ask it to fsync.
//!
//! So the exception is: this module may use `std::fs`, and **must not** name
//! `VfsProvider`. The independence test asserts both halves, so the boundary
//! is a fact rather than a comment.
//!
//! # Why append-only, one record per line
//!
//! A crash can only ever truncate the final record. Recovery reads until a
//! line fails to parse and discards the remainder — the standard recovery, and
//! the reason the format is line-oriented rather than a single re-serialised
//! document that a crash could cut into something still valid and wrong.
//!
//! JSON rather than a compact binary encoding: a queue journal is something a
//! user will be asked to send us when a copy goes wrong, and a format that
//! `cat` explains is worth more here than the bytes it costs.

use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use helm_api::JobId;
use serde::{Deserialize, Serialize};

use crate::error::{OpsError, Result};
use helm_api::{ConflictDecision, ConflictPolicy, ErrorPolicy, JobState};

use crate::job::{ItemAction, JobRequest, PlanItem};

/// Journal format version, written as the first record.
///
/// A journal whose version this build does not understand is refused rather
/// than guessed at: acting on a half-understood record is how a recovery
/// deletes the wrong file.
const FORMAT_VERSION: u32 = 1;

/// A path as the journal stores it.
///
/// Segments rather than one joined string, so no separator can be ambiguous,
/// and `exact` records whether the text is a faithful rendering of the name on
/// disk.
///
/// # The lossy case, stated rather than hidden
///
/// `VfsName` carries exact OS bytes and its display form is a lossy projection
/// (ADR-0006). A name that is not valid UTF-8 therefore cannot be written here
/// and read back as the same name — and a journal that got a path *slightly*
/// wrong would resume by acting on a different file, which is worse than not
/// resuming at all.
///
/// So such a path is recorded with `exact: false`, and recovery refuses to
/// resume any job containing one. The job is reported failed with a reason
/// naming the path. That is a real limitation on Unix, where non-UTF-8 names
/// are legal and occasionally deliberate; it is bounded, visible, and it never
/// touches the wrong file. A byte-exact encoding needs platform-specific
/// handling (`OsStrExt` differs between Unix bytes and Windows wide chars),
/// which is `helm-platform`'s business, not this crate's.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct PathRecord {
    segments: Vec<String>,
    #[serde(default = "yes")]
    exact: bool,
}

fn yes() -> bool {
    true
}

impl PathRecord {
    fn of(path: &helm_vfs::VPath) -> Self {
        let mut exact = true;
        let segments = path
            .segments()
            .iter()
            .map(|name| {
                let text = name.display();
                if helm_vfs::VfsName::from(text.as_str()).as_os_str() != name.as_os_str() {
                    exact = false;
                }
                text
            })
            .collect();
        Self { segments, exact }
    }

    fn to_vpath(&self) -> helm_vfs::VPath {
        helm_vfs::VPath::from_segments(
            self.segments
                .iter()
                .map(|s| helm_vfs::VfsName::from(s.as_str()))
                .collect(),
        )
    }
}

/// One line of the journal.
#[derive(Debug, Clone, Serialize, Deserialize)]
enum Record {
    /// Always first. A journal that does not begin with one is not ours.
    Version(u32),
    /// A job was accepted, with the policies it runs under.
    Submitted {
        job: u64,
        request: RequestRecord,
        conflict: ConflictPolicy,
        error: ErrorPolicy,
    },
    /// One item of a job's plan, in execution order.
    Item {
        job: u64,
        action: ItemAction,
        source: Option<PathRecord>,
        target: PathRecord,
        bytes: u64,
        guarded: bool,
    },
    /// A job's plan is complete and it may start.
    Planned { job: u64 },
    /// About to execute an item. Written and **made durable before the write
    /// handle exists**, so the staging artefact a kill would leave is already
    /// named by something that survives the kill.
    Started {
        job: u64,
        index: usize,
        tag: String,
        target: PathRecord,
    },
    /// The checkpoint: an item finished. The provider's publish is atomic, so
    /// this records a fact the medium already guarantees.
    Finished {
        job: u64,
        index: usize,
        outcome: ItemOutcome,
        bytes: u64,
    },
    /// A move that could not rename grew into these items.
    Expanded {
        job: u64,
        index: usize,
        items: Vec<ExpandedItem>,
    },
    /// A decision arrived for a parked job.
    Resolved {
        job: u64,
        decision: ConflictDecision,
        apply_to_all: bool,
    },
    /// A job stopped for good.
    Terminal { job: u64, state: JobState },
}

/// How one item ended, for the journal's purposes.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ItemOutcome {
    Done,
    Skipped,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExpandedItem {
    action: ItemAction,
    source: Option<PathRecord>,
    target: PathRecord,
    bytes: u64,
    guarded: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
enum RequestRecord {
    Copy {
        sources: Vec<PathRecord>,
        destination: PathRecord,
    },
    Move {
        sources: Vec<PathRecord>,
        destination: PathRecord,
    },
    Delete {
        targets: Vec<PathRecord>,
        recursive: bool,
    },
    Trash {
        targets: Vec<PathRecord>,
    },
    Rename {
        from: PathRecord,
        to: PathRecord,
    },
    MultiRename {
        pairs: Vec<(PathRecord, PathRecord)>,
    },
    Mkdir {
        path: PathRecord,
    },
    CreateFile {
        path: PathRecord,
    },
    Pack {
        sources: Vec<PathRecord>,
        destination: PathRecord,
    },
}

impl RequestRecord {
    fn of(request: &JobRequest) -> Self {
        let many = |paths: &[helm_vfs::VPath]| paths.iter().map(PathRecord::of).collect();
        match request {
            JobRequest::Copy {
                sources,
                destination,
            } => Self::Copy {
                sources: many(sources),
                destination: PathRecord::of(destination),
            },
            JobRequest::Move {
                sources,
                destination,
            } => Self::Move {
                sources: many(sources),
                destination: PathRecord::of(destination),
            },
            JobRequest::Delete { targets, recursive } => Self::Delete {
                targets: many(targets),
                recursive: *recursive,
            },
            JobRequest::Trash { targets } => Self::Trash {
                targets: many(targets),
            },
            JobRequest::Rename { from, to } => Self::Rename {
                from: PathRecord::of(from),
                to: PathRecord::of(to),
            },
            JobRequest::MultiRename { pairs } => Self::MultiRename {
                pairs: pairs
                    .iter()
                    .map(|(from, to)| (PathRecord::of(from), PathRecord::of(to)))
                    .collect(),
            },
            JobRequest::Mkdir { path } => Self::Mkdir {
                path: PathRecord::of(path),
            },
            JobRequest::CreateFile { path } => Self::CreateFile {
                path: PathRecord::of(path),
            },
            JobRequest::Pack {
                sources,
                destination,
            } => Self::Pack {
                sources: many(sources),
                destination: PathRecord::of(destination),
            },
        }
    }

    fn to_request(&self) -> JobRequest {
        let many = |paths: &[PathRecord]| paths.iter().map(PathRecord::to_vpath).collect();
        match self {
            Self::Copy {
                sources,
                destination,
            } => JobRequest::Copy {
                sources: many(sources),
                destination: destination.to_vpath(),
            },
            Self::Move {
                sources,
                destination,
            } => JobRequest::Move {
                sources: many(sources),
                destination: destination.to_vpath(),
            },
            Self::Delete { targets, recursive } => JobRequest::Delete {
                targets: many(targets),
                recursive: *recursive,
            },
            Self::Trash { targets } => JobRequest::Trash {
                targets: many(targets),
            },
            Self::Rename { from, to } => JobRequest::Rename {
                from: from.to_vpath(),
                to: to.to_vpath(),
            },
            Self::MultiRename { pairs } => JobRequest::MultiRename {
                pairs: pairs
                    .iter()
                    .map(|(from, to)| (from.to_vpath(), to.to_vpath()))
                    .collect(),
            },
            Self::Mkdir { path } => JobRequest::Mkdir {
                path: path.to_vpath(),
            },
            Self::CreateFile { path } => JobRequest::CreateFile {
                path: path.to_vpath(),
            },
            Self::Pack {
                sources,
                destination,
            } => JobRequest::Pack {
                sources: many(sources),
                destination: destination.to_vpath(),
            },
        }
    }

    fn is_exact(&self) -> bool {
        let all = |paths: &[PathRecord]| paths.iter().all(|p| p.exact);
        match self {
            Self::Copy {
                sources,
                destination,
            }
            | Self::Move {
                sources,
                destination,
            }
            | Self::Pack {
                sources,
                destination,
            } => all(sources) && destination.exact,
            Self::Delete { targets, .. } | Self::Trash { targets } => all(targets),
            Self::Rename { from, to } => from.exact && to.exact,
            Self::MultiRename { pairs } => pairs.iter().all(|(from, to)| from.exact && to.exact),
            Self::Mkdir { path } | Self::CreateFile { path } => path.exact,
        }
    }
}

/// An append-only journal file.
pub struct Journal {
    file: File,
    path: PathBuf,
    /// What replaying this journal produced, taken once by the engine.
    ///
    /// Carried here so that a path never has to appear in the engine's own
    /// signature: this module is the only one licensed to name one, and a
    /// constructor taking `AsRef<Path>` over there would quietly widen the
    /// exception. `tests/independence.rs` is what noticed.
    recovered: Option<Recovered>,
}

impl std::fmt::Debug for Journal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Journal").field("path", &self.path).finish()
    }
}

impl Journal {
    /// Open (creating if needed) the journal at `path`, replaying whatever a
    /// previous run left there.
    ///
    /// The replay happens before the file is opened for appending, so a
    /// journal this build cannot understand is refused without being written
    /// to.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let recovered = replay(&path)?;
        let existed = path.exists();
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(&path)
            .map_err(|err| Self::io(&path, "open", &err))?;
        let mut journal = Journal {
            file,
            path,
            recovered: Some(recovered),
        };
        if !existed {
            journal.append(&Record::Version(FORMAT_VERSION))?;
        }
        Ok(journal)
    }

    /// Take the queue this journal remembered. Empty on the second call.
    pub fn take_recovered(&mut self) -> Recovered {
        self.recovered.take().unwrap_or_default()
    }

    fn io(path: &Path, what: &str, err: &std::io::Error) -> OpsError {
        OpsError::Journal {
            message: format!(
                "cannot {what} the queue journal at {}: {err}",
                path.display()
            ),
        }
    }

    /// Encode `record` and write it to the journal file **without** an fsync.
    ///
    /// Callers that need the record durable before returning (notably
    /// [`Self::starting`], so a staging tag survives a kill) must follow with
    /// [`Self::sync`]. Batching writers — [`Self::submitted`],
    /// [`Self::finished`] — write several records then sync once so a
    /// multi-thousand-item plan does not pay one fsync per line.
    fn write_record(&mut self, record: &Record) -> Result<()> {
        let mut line = serde_json::to_vec(record).map_err(|err| OpsError::Journal {
            message: format!("cannot encode a journal record: {err}"),
        })?;
        line.push(b'\n');
        self.file
            .write_all(&line)
            .map_err(|err| Self::io(&self.path, "write to", &err))
    }

    /// Force every record written so far onto the medium.
    fn sync(&mut self) -> Result<()> {
        self.file
            .sync_data()
            .map_err(|err| Self::io(&self.path, "sync", &err))
    }

    /// Append one record and make it durable before returning.
    ///
    /// Used for records whose durability is load-bearing at the call boundary
    /// — especially [`Self::starting`] (staging tag before the write begins).
    /// See [`Self::write_record`] for the batched path.
    fn append(&mut self, record: &Record) -> Result<()> {
        self.write_record(record)?;
        self.sync()
    }

    pub(crate) fn submitted(
        &mut self,
        job: JobId,
        request: &JobRequest,
        conflict: ConflictPolicy,
        error: ErrorPolicy,
        items: &[PlanItem],
    ) -> Result<()> {
        // One fsync for the whole submission, not one per planned item: a
        // large tree copy would otherwise spend its life in sync_data.
        // Durability of the plan before any item runs is what matters, and
        // that holds as long as this method does not return until the sync
        // completes.
        self.write_record(&Record::Submitted {
            job: job.get(),
            request: RequestRecord::of(request),
            conflict,
            error,
        })?;
        for item in items {
            self.write_record(&Record::Item {
                job: job.get(),
                action: item.action(),
                source: item.source().map(PathRecord::of),
                target: PathRecord::of(item.target()),
                bytes: item.bytes(),
                guarded: item.is_guarded(),
            })?;
        }
        self.write_record(&Record::Planned { job: job.get() })?;
        self.sync()
    }

    /// Record the intent to write, **before** the write begins.
    pub(crate) fn starting(
        &mut self,
        job: JobId,
        index: usize,
        tag: &str,
        target: &helm_vfs::VPath,
    ) -> Result<()> {
        // Durable before return: this is the record recovery uses to find
        // orphans. Also flushes any prior [`Self::finished`] writes that
        // were left unsynced on purpose.
        self.append(&Record::Started {
            job: job.get(),
            index,
            tag: tag.to_owned(),
            target: PathRecord::of(target),
        })
    }

    pub(crate) fn finished(
        &mut self,
        job: JobId,
        index: usize,
        outcome: ItemOutcome,
        bytes: u64,
    ) -> Result<()> {
        // Write without syncing: the next [`Self::starting`] or
        // [`Self::terminal`] fsync covers it. Losing a trailing Finished
        // across a kill re-runs one completed item — acceptable and far
        // cheaper than an fsync per item on large trees.
        self.write_record(&Record::Finished {
            job: job.get(),
            index,
            outcome,
            bytes,
        })
    }

    pub(crate) fn expanded(&mut self, job: JobId, index: usize, items: &[PlanItem]) -> Result<()> {
        self.append(&Record::Expanded {
            job: job.get(),
            index,
            items: items
                .iter()
                .map(|item| ExpandedItem {
                    action: item.action(),
                    source: item.source().map(PathRecord::of),
                    target: PathRecord::of(item.target()),
                    bytes: item.bytes(),
                    guarded: item.is_guarded(),
                })
                .collect(),
        })
    }

    pub(crate) fn resolved(
        &mut self,
        job: JobId,
        decision: ConflictDecision,
        apply_to_all: bool,
    ) -> Result<()> {
        self.append(&Record::Resolved {
            job: job.get(),
            decision,
            apply_to_all,
        })
    }

    pub(crate) fn terminal(&mut self, job: JobId, state: JobState) -> Result<()> {
        self.append(&Record::Terminal {
            job: job.get(),
            state,
        })
    }
}

/// What replaying a journal produced.
#[derive(Debug, Default)]
pub struct Recovered {
    pub jobs: Vec<RecoveredJob>,
    /// The highest job id the journal mentions, so new ids continue past it.
    pub last_id: u64,
}

/// One job as the journal remembers it.
#[derive(Debug)]
pub struct RecoveredJob {
    pub id: JobId,
    pub request: JobRequest,
    pub conflict: ConflictPolicy,
    pub error: ErrorPolicy,
    pub items: Vec<PlanItem>,
    /// The next item to attempt.
    pub cursor: usize,
    pub state: JobState,
    pub items_done: u64,
    pub bytes_done: u64,
    pub failures: u64,
    pub skipped: u64,
    pub for_the_rest: Option<ConflictDecision>,
    /// Items that were started and never finished — what a kill left behind.
    /// Each is a destination and the tag its staging artefact carries.
    pub in_flight: Vec<(helm_vfs::VPath, String)>,
    /// False when any path in this job could not be recorded faithfully. Such
    /// a job is not resumed; see [`PathRecord`].
    pub exact: bool,
}

/// Replay `path` into the queue it describes.
///
/// A torn final record is discarded along with everything after it. Nothing
/// else is tolerated: a journal that does not start with a version record, or
/// starts with a version this build does not know, is refused rather than
/// guessed at.
pub fn replay(path: impl AsRef<Path>) -> Result<Recovered> {
    let path = path.as_ref();
    if !path.exists() {
        return Ok(Recovered::default());
    }
    let file = File::open(path).map_err(|err| Journal::io(path, "read", &err))?;

    let mut records = Vec::new();
    for line in BufReader::new(file).lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        // The torn tail. A crash can only cut the last line, so the first
        // record that fails to parse ends the replay — along with anything
        // after it, which cannot be trusted either.
        let Ok(record) = serde_json::from_str::<Record>(&line) else {
            break;
        };
        records.push(record);
    }

    match records.first() {
        Some(Record::Version(v)) if *v == FORMAT_VERSION => {}
        Some(Record::Version(v)) => {
            return Err(OpsError::Journal {
                message: format!(
                    "queue journal at {} is format {v}; this build understands {FORMAT_VERSION}",
                    path.display()
                ),
            })
        }
        _ => {
            return Err(OpsError::Journal {
                message: format!(
                    "{} does not begin with a version record, so it is not a queue journal",
                    path.display()
                ),
            })
        }
    }

    Ok(fold(records))
}

/// Build the queue from the records, in order.
fn fold(records: Vec<Record>) -> Recovered {
    use std::collections::BTreeMap;
    let mut jobs: BTreeMap<u64, RecoveredJob> = BTreeMap::new();
    let mut last_id = 0;

    for record in records {
        match record {
            Record::Version(_) => {}
            Record::Submitted {
                job,
                request,
                conflict,
                error,
            } => {
                last_id = last_id.max(job);
                let exact = request.is_exact();
                jobs.insert(
                    job,
                    RecoveredJob {
                        id: JobId::new(job),
                        request: request.to_request(),
                        conflict,
                        error,
                        items: Vec::new(),
                        cursor: 0,
                        state: JobState::Queued,
                        items_done: 0,
                        bytes_done: 0,
                        failures: 0,
                        skipped: 0,
                        for_the_rest: None,
                        in_flight: Vec::new(),
                        exact,
                    },
                );
            }
            Record::Item {
                job,
                action,
                source,
                target,
                bytes,
                guarded,
            } => {
                if let Some(entry) = jobs.get_mut(&job) {
                    if !target.exact || source.as_ref().is_some_and(|s| !s.exact) {
                        entry.exact = false;
                    }
                    entry
                        .items
                        .push(rebuild(action, source.as_ref(), &target, bytes, guarded));
                }
            }
            Record::Planned { .. } => {}
            Record::Started {
                job, tag, target, ..
            } => {
                if let Some(entry) = jobs.get_mut(&job) {
                    if !target.exact {
                        entry.exact = false;
                    }
                    entry.in_flight.push((target.to_vpath(), tag));
                }
            }
            Record::Finished {
                job,
                index,
                outcome,
                bytes,
            } => {
                if let Some(entry) = jobs.get_mut(&job) {
                    // The item is no longer in flight: whatever it staged was
                    // either published or released by the handle's own
                    // cleanup.
                    entry.in_flight.pop();
                    entry.cursor = index + 1;
                    entry.items_done += 1;
                    entry.bytes_done = entry.bytes_done.saturating_add(bytes);
                    match outcome {
                        ItemOutcome::Done => {}
                        ItemOutcome::Skipped => entry.skipped += 1,
                        ItemOutcome::Failed => entry.failures += 1,
                    }
                }
            }
            Record::Expanded { job, index, items } => {
                if let Some(entry) = jobs.get_mut(&job) {
                    let rebuilt: Vec<PlanItem> = items
                        .iter()
                        .map(|item| {
                            rebuild(
                                item.action,
                                item.source.as_ref(),
                                &item.target,
                                item.bytes,
                                item.guarded,
                            )
                        })
                        .collect();
                    if index < entry.items.len() {
                        entry.items.splice(index..=index, rebuilt);
                    }
                }
            }
            Record::Resolved {
                job,
                decision,
                apply_to_all,
            } => {
                if let Some(entry) = jobs.get_mut(&job) {
                    if apply_to_all {
                        entry.for_the_rest = Some(decision);
                    }
                }
            }
            Record::Terminal { job, state } => {
                if let Some(entry) = jobs.get_mut(&job) {
                    entry.state = state;
                    entry.in_flight.clear();
                }
            }
        }
    }

    Recovered {
        jobs: jobs.into_values().collect(),
        last_id,
    }
}

/// The path a source-less item gets when the journal somehow lacks one.
///
/// Unreachable through the writer, which always records a source for the two
/// actions that have one. It exists so a hand-edited or truncated journal
/// produces an item that fails cleanly rather than a panic in a crate that
/// denies them.
fn empty_path() -> helm_vfs::VPath {
    helm_vfs::VPath::from_segments(Vec::new())
}

fn rebuild(
    action: ItemAction,
    source: Option<&PathRecord>,
    target: &PathRecord,
    bytes: u64,
    guarded: bool,
) -> PlanItem {
    let target = target.to_vpath();
    let item = match action {
        ItemAction::CreateDir => PlanItem::create_dir(target),
        ItemAction::EnsureDir => PlanItem::ensure_dir(target),
        ItemAction::CreateFile => PlanItem::create_file(target),
        ItemAction::CopyFile => PlanItem::copy_file(
            source.map_or_else(empty_path, PathRecord::to_vpath),
            target,
            bytes,
        ),
        ItemAction::MoveEntry => PlanItem::move_entry(
            source.map_or_else(empty_path, PathRecord::to_vpath),
            target,
            bytes,
        ),
        ItemAction::Remove => PlanItem::remove(target, bytes),
        ItemAction::Trash => PlanItem::trash(target),
        ItemAction::PackMember => PlanItem::pack_member(
            source.map_or_else(empty_path, PathRecord::to_vpath),
            target,
            bytes,
        ),
    };
    if guarded {
        item.guarded()
    } else {
        item
    }
}
