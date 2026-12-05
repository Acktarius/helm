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

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use helm_api::JobId;
use serde::{Deserialize, Serialize};

use crate::error::{OpsError, Result, RetentionError};
use helm_api::{ConflictDecision, ConflictPolicy, ErrorPolicy, JobState};

use crate::job::{ItemAction, JobRequest, PlanItem};
use crate::reverse::ReversePlanItem;
use crate::undo::{BackupOwnership, UndoReceipt, UndoUnavailable};

/// The highest journal format this build reads.
///
/// A journal whose version this build does not understand is refused rather
/// than guessed at: acting on a half-understood record is how a recovery
/// deletes the wrong file.
const FORMAT_VERSION: u32 = RETRY_HISTORY_FORMAT_VERSION;
/// Format 11: terminal failed-item details and links to the original job.
const RETRY_HISTORY_FORMAT_VERSION: u32 = 11;
const FAILED_ITEMS_RECORD_VERSION: u16 = 1;
pub(crate) const FAILED_ITEMS_RECORDED_MAX: usize = 1_000;
/// Format 10: durable issue acknowledgement and explicit history dismissal.
/// Declared lazily before the first such record.
const HISTORY_LIFECYCLE_FORMAT_VERSION: u32 = 10;
/// Format 9: attribute edits, split, and combine requests and item payloads.
/// Declared lazily before the first such record.
const ATTRIBUTES_SPLIT_FORMAT_VERSION: u32 = 9;
/// Format 8: incomplete sync jobs require fresh approval after restart.
const REVIEWED_FORMAT_VERSION: u32 = 8;
/// Format 7: one source parent plus exact native child names.
/// Declared lazily before the first compact request, in the same durable write.
const CHILDREN_FORMAT_VERSION: u32 = 7;
/// Format 6: indexed pending collisions and supplied destination decisions.
/// Declared lazily in the same synced write as the first decision record.
const DECISION_FORMAT_VERSION: u32 = 6;
/// Format 5: [`Record::Retired`]. Only a compacted journal declares it — as
/// its first record, since compaction rewrites the whole file ([`compacted`]).
const RETIRED_FORMAT_VERSION: u32 = 5;
/// Format 4: [`Record::StartedBatch`]. Declared lazily — durably, in the same
/// write as the first batch record — so a journal that never holds a batch
/// stays readable by a format-3 build, while one that does is refused by it
/// at the transition (`3 -> 4` is beyond what it knows) instead of being cut
/// short at the first record it cannot parse, as if that were a torn tail.
const BATCH_FORMAT_VERSION: u32 = 4;
/// Format 3: deferred preparation. What [`Journal::open`] creates and upgrades
/// older journals to.
const DEFERRED_FORMAT_VERSION: u32 = 3;
const UNDO_FORMAT_VERSION: u32 = 2;
const LEGACY_FORMAT_VERSION: u32 = 1;
const UNDO_RECORD_VERSION: u16 = 1;
const BACKUP_RECORD_VERSION: u16 = 1;
const REVERSE_RECORD_VERSION: u16 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct FailedItemRecord {
    source: Option<PathRecord>,
    target: Option<PathRecord>,
    reason: String,
}

impl FailedItemRecord {
    pub(crate) fn new(
        source: Option<&helm_vfs::VPath>,
        target: Option<&helm_vfs::VPath>,
        reason: String,
    ) -> Self {
        Self {
            source: source.map(PathRecord::of),
            target: target.map(PathRecord::of),
            reason,
        }
    }

    pub(crate) fn into_parts(self) -> (Option<helm_vfs::VPath>, Option<helm_vfs::VPath>, String) {
        (
            self.source.map(|path| path.to_vpath()),
            self.target.map(|path| path.to_vpath()),
            self.reason,
        )
    }
}

/// A path as the journal stores it.
///
/// Segments rather than one joined string, so no separator can be ambiguous,
/// and `exact` records whether the text is a faithful rendering of the name on
/// disk.
///
/// Format 6 adds optional native-name overlays using helm-platform's codec.
/// Unicode records keep their old shape. The decoded component is authoritative;
/// malformed/foreign overlays refuse opening rather than using display text.
/// Historical `exact: false` records remain inexact and cannot be resumed.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
struct PathRecord {
    segments: Vec<String>,
    #[serde(default = "yes")]
    exact: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    native_segments: Vec<crate::native_path::NativeSegment>,
    #[serde(skip)]
    decoded: Vec<helm_vfs::VfsName>,
}

impl<'de> Deserialize<'de> for PathRecord {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Wire {
            segments: Vec<String>,
            #[serde(default = "yes")]
            exact: bool,
            #[serde(default)]
            native_segments: Vec<crate::native_path::NativeSegment>,
        }
        let wire = Wire::deserialize(deserializer)?;
        let decoded = if wire.native_segments.is_empty() {
            Vec::new()
        } else {
            crate::native_path::decode(&wire.segments, &wire.native_segments)
                .map_err(serde::de::Error::custom)?
        };
        Ok(Self {
            segments: wire.segments,
            exact: wire.exact,
            native_segments: wire.native_segments,
            decoded,
        })
    }
}

fn yes() -> bool {
    true
}

impl PathRecord {
    fn of(path: &helm_vfs::VPath) -> Self {
        Self::of_names(path.segments())
    }

    fn of_names(names: &[helm_vfs::VfsName]) -> Self {
        let segments = names
            .iter()
            // A name that is valid Unicode is its own faithful text; only
            // the rest go through the lossy display. Converting every name
            // both ways cost a 135k-path request ~0.2 s to journal.
            .map(|name| match name.as_os_str().to_str() {
                Some(text) => text.to_owned(),
                None => name.display(),
            })
            .collect();
        let native_segments = crate::native_path::encode(names);
        let decoded = if native_segments.is_empty() {
            Vec::new()
        } else {
            names.to_vec()
        };
        Self {
            segments,
            exact: true,
            native_segments,
            decoded,
        }
    }

    fn to_vpath(&self) -> helm_vfs::VPath {
        let names = if self.native_segments.is_empty() {
            self.segments
                .iter()
                .map(|name| helm_vfs::VfsName::from(name.as_str()))
                .collect()
        } else {
            self.decoded.clone()
        };
        helm_vfs::VPath::from_segments(names)
    }
}

/// Faithful collision kind without changing the provider's public types.
#[derive(Debug, Clone, Serialize, Deserialize)]
enum ExistingRecord {
    File,
    Dir,
    Symlink { target_is_dir: Option<bool> },
}

impl ExistingRecord {
    fn of(kind: helm_vfs::FileType) -> Self {
        match kind {
            helm_vfs::FileType::File => Self::File,
            helm_vfs::FileType::Dir => Self::Dir,
            helm_vfs::FileType::Symlink { target } => Self::Symlink {
                target_is_dir: target.map(|t| t == helm_vfs::TargetKind::Dir),
            },
        }
    }

    fn to_kind(&self) -> helm_vfs::FileType {
        match self {
            Self::File => helm_vfs::FileType::File,
            Self::Dir => helm_vfs::FileType::Dir,
            Self::Symlink { target_is_dir } => helm_vfs::FileType::Symlink {
                target: target_is_dir.map(|dir| {
                    if dir {
                        helm_vfs::TargetKind::Dir
                    } else {
                        helm_vfs::TargetKind::File
                    }
                }),
            },
        }
    }
}

/// One line of the journal.
#[derive(Debug, Clone, Serialize, Deserialize)]
enum Record {
    /// Always first. A journal that does not begin with one is not ours.
    Version(u32),
    /// Complete scan coverage follows every planned Item. This synced record
    /// also commits that stored plan if the following Planned record is torn.
    ScanCoverage {
        version: u16,
        job: u64,
        errors: Vec<(PathRecord, String)>,
    },
    PendingFailure {
        version: u16,
        job: u64,
        failure: crate::PendingFailure,
    },
    FailureResolved {
        version: u16,
        job: u64,
        decision: helm_api::FailureDecision,
        identities: Vec<crate::FailureIdentity>,
    },
    /// A job was accepted, with the policies it runs under.
    Submitted {
        #[serde(default)]
        deferred_scan: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        reviewed: bool,
        job: u64,
        request: RequestRecord,
        conflict: ConflictPolicy,
        error: ErrorPolicy,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retry_of: Option<JobId>,
    },
    /// One item of a job's plan, in execution order.
    Item {
        job: u64,
        action: ItemAction,
        source: Option<PathRecord>,
        target: PathRecord,
        bytes: u64,
        guarded: bool,
        /// `PlanItem::is_directory_step` — absent in journals written before
        /// this field existed, which reads back as `false` (a directory
        /// removal or move from an old journal is undercounted as a file
        /// until it next gets replanned; never overcounted, and never a
        /// panic).
        #[serde(default)]
        is_dir: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        attributes: Option<AttributesRecord>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        split_part: Option<SplitPartRecord>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        split_manifest: Option<SplitManifestRecord>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        combine: Option<CombineItemRecord>,
    },
    /// One versioned inverse item in an engine-created reverse job.
    ReverseItem {
        version: u16,
        job: u64,
        item: ReversePlanItem,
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
    /// [`Self::Started`] for several items of one job at once, made durable by
    /// one write **before any of their write handles exists**. Their
    /// [`Self::Finished`] records may then arrive in any order. Format 4.
    StartedBatch { job: u64, items: Vec<StartedItem> },
    /// The checkpoint: an item finished. The provider's publish is atomic, so
    /// this records a fact the medium already guarantees.
    Finished {
        job: u64,
        index: usize,
        outcome: ItemOutcome,
        bytes: u64,
        #[serde(default)]
        effects: Vec<crate::UndoEffect>,
        #[serde(default)]
        unavailable_reasons: Vec<String>,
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
    /// The actual unanswered collision, durable before it becomes answerable.
    Parked {
        version: u16,
        job: u64,
        index: usize,
        source: Option<PathRecord>,
        target: PathRecord,
        existing: ExistingRecord,
        size: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        incoming: Option<helm_api::CollisionFacts>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        observed: Option<helm_api::CollisionFacts>,
    },
    /// A supplied destination for one exact item, durable before execution.
    NamedResolved {
        version: u16,
        job: u64,
        index: usize,
        target: PathRecord,
    },
    /// Failed items and their uncapped count, synced before Terminal. Format 11.
    FailedItems {
        version: u16,
        job: u64,
        items: Vec<FailedItemRecord>,
        total: u64,
    },
    /// A job stopped for good.
    Terminal {
        job: u64,
        state: JobState,
        /// Wall-clock settlement time in whole seconds since `UNIX_EPOCH`.
        /// Absent in legacy journals, which honestly recover `finish_time: None`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        finished_at_unix_secs: Option<u64>,
    },
    /// A finished job reduced by compaction to what History shows: no plan,
    /// no checkpoints. The request keeps only the first path of each list;
    /// [`RetiredTotals::source_count`] keeps how many there were. Format 5.
    Retired {
        job: u64,
        request: RequestRecord,
        conflict: ConflictPolicy,
        error: ErrorPolicy,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retry_of: Option<JobId>,
        state: JobState,
        totals: RetiredTotals,
        items_done: u64,
        bytes_done: u64,
        failures: u64,
        skipped: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        finished_at_unix_secs: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        acknowledged_issue_version: Option<u64>,
    },
    /// Durable record that the user reviewed `job`'s terminal issues up to
    /// `version` (format 10). Survives restarts so acknowledged failures do
    /// not re-trigger the attention badge on every launch.
    IssuesAcknowledged { job: u64, version: u64 },
    /// Durable record removing finished jobs from History (single dismiss or
    /// bulk Clear History, format 10). Also acts as a job-id watermark when
    /// compaction drops all older finished jobs.
    HistoryDismissed { jobs: Vec<u64> },
    /// Complete semantic receipt, durable before any slot can name it ready.
    UndoReceipt { version: u16, receipt: UndoReceipt },
    /// Commit that makes a previously durable receipt the global ready slot.
    UndoReady {
        version: u16,
        source_job: u64,
        submission_sequence: u64,
    },
    /// An irreversible newest operation replaces the slot with an explanation.
    UndoUnavailable {
        version: u16,
        descriptor: UndoUnavailable,
    },
    /// Durable consumption of one exact ready slot.
    UndoSpent {
        version: u16,
        source_job: u64,
        submission_sequence: u64,
    },
    /// Reverse submission is being committed, so the ready slot cannot be offered again.
    UndoSpendPrepared {
        version: u16,
        source_job: u64,
        submission_sequence: u64,
        reverse_job: u64,
    },
    /// Exact ownership is durable before the provider moves old bytes aside.
    BackupOwned {
        version: u16,
        ownership: BackupOwnership,
    },
    /// Provider confirmed that the exact old destination is now in the backup.
    BackupStashed {
        version: u16,
        source_job: u64,
        item_index: usize,
        tag: helm_vfs::UndoBackupTag,
    },
    /// Replacement publication completed while the exact backup stays owned.
    BackupPublished {
        version: u16,
        source_job: u64,
        item_index: usize,
        tag: helm_vfs::UndoBackupTag,
    },
    /// Exact obsolete backup must remain discoverable until provider cleanup finishes.
    BackupCleanupPending {
        version: u16,
        ownership: BackupOwnership,
    },
    /// Provider cleanup succeeded for this exact ownership fact.
    BackupCleanupComplete {
        version: u16,
        ownership: BackupOwnership,
    },
}

impl Record {
    /// Minimum header format for this record in a compacted journal.
    /// Native path overlays in any payload additionally require format 6.
    fn compacted_format(&self) -> u32 {
        match self {
            Self::FailedItems { .. }
            | Self::Submitted {
                retry_of: Some(_), ..
            }
            | Self::Retired {
                retry_of: Some(_), ..
            }
            | Self::Submitted {
                request: RequestRecord::TransferPairs { .. },
                ..
            }
            | Self::Retired {
                request: RequestRecord::TransferPairs { .. },
                ..
            } => RETRY_HISTORY_FORMAT_VERSION,
            Self::IssuesAcknowledged { .. }
            | Self::HistoryDismissed { .. }
            | Self::Retired {
                acknowledged_issue_version: Some(_),
                ..
            } => HISTORY_LIFECYCLE_FORMAT_VERSION,
            Self::Submitted {
                request:
                    RequestRecord::ChangeAttributes { .. }
                    | RequestRecord::SplitFile { .. }
                    | RequestRecord::CombineFiles { .. },
                ..
            }
            | Self::Retired {
                request:
                    RequestRecord::ChangeAttributes { .. }
                    | RequestRecord::SplitFile { .. }
                    | RequestRecord::CombineFiles { .. },
                ..
            }
            | Self::Item {
                action:
                    ItemAction::SetAttributes
                    | ItemAction::SplitPart
                    | ItemAction::SplitManifest
                    | ItemAction::CombineFiles,
                ..
            } => ATTRIBUTES_SPLIT_FORMAT_VERSION,
            Self::Submitted { reviewed: true, .. } => REVIEWED_FORMAT_VERSION,
            record if record.compact_request().is_some() => CHILDREN_FORMAT_VERSION,
            Self::Parked { .. }
            | Self::NamedResolved { .. }
            | Self::PendingFailure { .. }
            | Self::FailureResolved { .. }
            | Self::ScanCoverage { .. }
            | Self::Submitted {
                error: ErrorPolicy::Ask,
                ..
            }
            | Self::Retired {
                error: ErrorPolicy::Ask,
                ..
            }
            | Self::Submitted {
                request: RequestRecord::CopyTo { .. } | RequestRecord::MoveTo { .. },
                ..
            }
            | Self::Retired {
                request: RequestRecord::CopyTo { .. } | RequestRecord::MoveTo { .. },
                ..
            } => DECISION_FORMAT_VERSION,
            _ => RETIRED_FORMAT_VERSION,
        }
    }

    fn compact_request(&self) -> Option<&RequestRecord> {
        match self {
            Self::Submitted { request, .. } | Self::Retired { request, .. }
                if matches!(request, RequestRecord::TransferChildren { .. }) =>
            {
                Some(request)
            }
            _ => None,
        }
    }
    fn undo_version(&self) -> Option<u16> {
        match self {
            Self::UndoReceipt { version, .. }
            | Self::UndoReady { version, .. }
            | Self::UndoUnavailable { version, .. }
            | Self::UndoSpent { version, .. }
            | Self::UndoSpendPrepared { version, .. } => Some(*version),
            _ => None,
        }
    }

    fn backup_version(&self) -> Option<u16> {
        match self {
            Self::BackupOwned { version, .. }
            | Self::BackupStashed { version, .. }
            | Self::BackupPublished { version, .. }
            | Self::BackupCleanupPending { version, .. }
            | Self::BackupCleanupComplete { version, .. } => Some(*version),
            _ => None,
        }
    }

    fn reverse_version(&self) -> Option<u16> {
        match self {
            Self::ReverseItem { version, .. } => Some(*version),
            _ => None,
        }
    }
}

/// How one item ended, for the journal's purposes.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ItemOutcome {
    Done,
    Skipped,
    Failed,
}

/// One item of a [`Record::StartedBatch`].
#[derive(Debug, Clone, Serialize, Deserialize)]
struct StartedItem {
    index: usize,
    tag: String,
    target: PathRecord,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExpandedItem {
    action: ItemAction,
    source: Option<PathRecord>,
    target: PathRecord,
    bytes: u64,
    guarded: bool,
    #[serde(default)]
    is_dir: bool,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
struct AttributesRecord {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mtime: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    atime: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    read_only: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hidden: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    archive: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    posix_mode: Option<u32>,
}

impl AttributesRecord {
    fn of(req: helm_vfs::SetAttributesRequest) -> Self {
        Self {
            mtime: req.mtime,
            atime: req.atime,
            read_only: req.read_only,
            hidden: req.hidden,
            archive: req.archive,
            posix_mode: req.posix_mode,
        }
    }

    fn to_request(self) -> helm_vfs::SetAttributesRequest {
        helm_vfs::SetAttributesRequest {
            mtime: self.mtime,
            atime: self.atime,
            read_only: self.read_only,
            hidden: self.hidden,
            archive: self.archive,
            posix_mode: self.posix_mode,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct SplitPartRecord {
    offset: u64,
    length: u64,
    #[serde(default)]
    manifest: crate::SplitManifestKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SplitManifestRecord {
    kind: crate::SplitManifestKind,
    source_name: String,
    expected_size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_proof: Option<helm_vfs::MutationProof>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CombineItemRecord {
    parts: Vec<PathRecord>,
    verify_manifest: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
enum CombineSourceRecord {
    Starter(PathRecord),
    Parts(Vec<PathRecord>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
enum RequestRecord {
    TransferChildren {
        operation: helm_api::TransferOperation,
        parent: PathRecord,
        // Reuse the exact component/native-overlay codec for a list of leaves.
        // This sequence is never interpreted as a joined path.
        names: PathRecord,
        destination: PathRecord,
    },
    CopyTo {
        source: PathRecord,
        target: PathRecord,
    },
    MoveTo {
        source: PathRecord,
        target: PathRecord,
    },
    TransferPairs {
        op: helm_api::TransferOperation,
        pairs: Vec<(PathRecord, PathRecord)>,
    },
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
    MkdirAll {
        path: PathRecord,
        levels: u32,
    },
    CreateFile {
        path: PathRecord,
    },
    Pack {
        sources: Vec<PathRecord>,
        destination: PathRecord,
    },
    ChangeAttributes {
        targets: Vec<PathRecord>,
        recursive: bool,
        attributes: AttributesRecord,
    },
    SplitFile {
        source: PathRecord,
        destination_dir: PathRecord,
        part_size_bytes: u64,
        manifest: crate::SplitManifestKind,
    },
    CombineFiles {
        source: CombineSourceRecord,
        destination: PathRecord,
        verify_manifest: bool,
    },
    Undo {
        source_job: u64,
    },
}

impl RequestRecord {
    fn valid_children(&self) -> bool {
        let Self::TransferChildren { names, .. } = self else {
            return true;
        };
        !names.segments.is_empty()
            && if names.native_segments.is_empty() {
                names
                    .segments
                    .iter()
                    .all(|name| crate::job::valid_transfer_leaf(std::ffi::OsStr::new(name)))
            } else {
                names
                    .decoded
                    .iter()
                    .all(|name| crate::job::valid_transfer_leaf(name.as_os_str()))
            }
    }
    fn of(request: &JobRequest) -> Self {
        let many = |paths: &[helm_vfs::VPath]| paths.iter().map(PathRecord::of).collect();
        match request {
            JobRequest::TransferChildren {
                operation,
                parent,
                names,
                destination,
            } => Self::TransferChildren {
                operation: *operation,
                parent: PathRecord::of(parent),
                names: PathRecord::of_names(names),
                destination: PathRecord::of(destination),
            },
            JobRequest::CopyTo { source, target } => Self::CopyTo {
                source: PathRecord::of(source),
                target: PathRecord::of(target),
            },
            JobRequest::MoveTo { source, target } => Self::MoveTo {
                source: PathRecord::of(source),
                target: PathRecord::of(target),
            },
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
            JobRequest::TransferPairs { op, pairs } => Self::TransferPairs {
                op: *op,
                pairs: pairs
                    .iter()
                    .map(|(from, to)| (PathRecord::of(from), PathRecord::of(to)))
                    .collect(),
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
            JobRequest::MkdirAll { path, levels } => Self::MkdirAll {
                path: PathRecord::of(path),
                levels: *levels,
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
            JobRequest::ChangeAttributes {
                targets,
                recursive,
                attributes,
            } => Self::ChangeAttributes {
                targets: many(targets),
                recursive: *recursive,
                attributes: AttributesRecord::of(*attributes),
            },
            JobRequest::SplitFile {
                source,
                destination_dir,
                part_size_bytes,
                manifest,
            } => Self::SplitFile {
                source: PathRecord::of(source),
                destination_dir: PathRecord::of(destination_dir),
                part_size_bytes: *part_size_bytes,
                manifest: *manifest,
            },
            JobRequest::CombineFiles {
                source,
                destination,
                verify_manifest,
            } => Self::CombineFiles {
                source: match source {
                    crate::CombineSource::Starter(starter) => {
                        CombineSourceRecord::Starter(PathRecord::of(starter))
                    }
                    crate::CombineSource::Parts(parts) => CombineSourceRecord::Parts(many(parts)),
                },
                destination: PathRecord::of(destination),
                verify_manifest: *verify_manifest,
            },
            JobRequest::Undo { source_job_id } => Self::Undo {
                source_job: source_job_id.get(),
            },
        }
    }

    fn to_request(&self) -> JobRequest {
        let many = |paths: &[PathRecord]| paths.iter().map(PathRecord::to_vpath).collect();
        match self {
            Self::TransferChildren {
                operation,
                parent,
                names,
                destination,
            } => JobRequest::TransferChildren {
                operation: *operation,
                parent: parent.to_vpath(),
                names: names.to_vpath().segments().to_vec().into(),
                destination: destination.to_vpath(),
            },
            Self::CopyTo { source, target } => JobRequest::CopyTo {
                source: source.to_vpath(),
                target: target.to_vpath(),
            },
            Self::MoveTo { source, target } => JobRequest::MoveTo {
                source: source.to_vpath(),
                target: target.to_vpath(),
            },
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
            Self::TransferPairs { op, pairs } => JobRequest::TransferPairs {
                op: *op,
                pairs: pairs
                    .iter()
                    .map(|(from, to)| (from.to_vpath(), to.to_vpath()))
                    .collect(),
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
            Self::MkdirAll { path, levels } => JobRequest::MkdirAll {
                path: path.to_vpath(),
                levels: *levels,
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
            Self::ChangeAttributes {
                targets,
                recursive,
                attributes,
            } => JobRequest::ChangeAttributes {
                targets: many(targets),
                recursive: *recursive,
                attributes: attributes.to_request(),
            },
            Self::SplitFile {
                source,
                destination_dir,
                part_size_bytes,
                manifest,
            } => JobRequest::SplitFile {
                source: source.to_vpath(),
                destination_dir: destination_dir.to_vpath(),
                part_size_bytes: *part_size_bytes,
                manifest: *manifest,
            },
            Self::CombineFiles {
                source,
                destination,
                verify_manifest,
            } => JobRequest::CombineFiles {
                source: match source {
                    CombineSourceRecord::Starter(starter) => {
                        crate::CombineSource::Starter(starter.to_vpath())
                    }
                    CombineSourceRecord::Parts(parts) => crate::CombineSource::Parts(many(parts)),
                },
                destination: destination.to_vpath(),
                verify_manifest: *verify_manifest,
            },
            Self::Undo { source_job } => JobRequest::Undo {
                source_job_id: JobId::new(*source_job),
            },
        }
    }

    /// This request with every path list cut to its first entry, and how
    /// many entries the longest list had — what a [`Record::Retired`] keeps.
    fn trimmed(&self) -> (Self, u64) {
        let first = |paths: &[PathRecord]| paths.iter().take(1).cloned().collect::<Vec<_>>();
        match self {
            Self::TransferChildren {
                operation,
                parent,
                names,
                destination,
            } => {
                let first = if names.native_segments.is_empty() {
                    names
                        .segments
                        .first()
                        .map(|name| helm_vfs::VfsName::from(name.as_str()))
                } else {
                    names.decoded.first().cloned()
                };
                (
                    Self::TransferChildren {
                        operation: *operation,
                        parent: parent.clone(),
                        names: PathRecord::of_names(&first.into_iter().collect::<Vec<_>>()),
                        destination: destination.clone(),
                    },
                    names.segments.len() as u64,
                )
            }
            Self::Copy {
                sources,
                destination,
            } => (
                Self::Copy {
                    sources: first(sources),
                    destination: destination.clone(),
                },
                sources.len() as u64,
            ),
            Self::Move {
                sources,
                destination,
            } => (
                Self::Move {
                    sources: first(sources),
                    destination: destination.clone(),
                },
                sources.len() as u64,
            ),
            Self::Pack {
                sources,
                destination,
            } => (
                Self::Pack {
                    sources: first(sources),
                    destination: destination.clone(),
                },
                sources.len() as u64,
            ),
            Self::Delete { targets, recursive } => (
                Self::Delete {
                    targets: first(targets),
                    recursive: *recursive,
                },
                targets.len() as u64,
            ),
            Self::Trash { targets } => (
                Self::Trash {
                    targets: first(targets),
                },
                targets.len() as u64,
            ),
            Self::ChangeAttributes {
                targets,
                recursive,
                attributes,
            } => (
                Self::ChangeAttributes {
                    targets: first(targets),
                    recursive: *recursive,
                    attributes: *attributes,
                },
                targets.len() as u64,
            ),
            Self::TransferPairs { op, pairs } => (
                Self::TransferPairs {
                    op: *op,
                    pairs: pairs.iter().take(1).cloned().collect(),
                },
                pairs.len() as u64,
            ),
            Self::MultiRename { pairs } => (
                Self::MultiRename {
                    pairs: pairs.iter().take(1).cloned().collect(),
                },
                pairs.len() as u64,
            ),
            Self::CombineFiles {
                source: CombineSourceRecord::Parts(parts),
                destination,
                verify_manifest,
            } => (
                Self::CombineFiles {
                    source: CombineSourceRecord::Parts(first(parts)),
                    destination: destination.clone(),
                    verify_manifest: *verify_manifest,
                },
                parts.len() as u64,
            ),
            Self::CopyTo { .. }
            | Self::MoveTo { .. }
            | Self::Rename { .. }
            | Self::Mkdir { .. }
            | Self::MkdirAll { .. }
            | Self::CreateFile { .. }
            | Self::SplitFile { .. }
            | Self::CombineFiles {
                source: CombineSourceRecord::Starter(_),
                ..
            }
            | Self::Undo { .. } => (self.clone(), 1),
        }
    }

    fn is_exact(&self) -> bool {
        let all = |paths: &[PathRecord]| paths.iter().all(|p| p.exact);
        match self {
            Self::TransferChildren {
                parent,
                names,
                destination,
                ..
            } => parent.exact && names.exact && destination.exact,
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
            Self::Delete { targets, .. }
            | Self::Trash { targets }
            | Self::ChangeAttributes { targets, .. } => all(targets),
            Self::CopyTo { source, target } | Self::MoveTo { source, target } => {
                source.exact && target.exact
            }
            Self::Rename { from, to } => from.exact && to.exact,
            Self::MultiRename { pairs } | Self::TransferPairs { pairs, .. } => {
                pairs.iter().all(|(from, to)| from.exact && to.exact)
            }
            Self::Mkdir { path } | Self::MkdirAll { path, .. } | Self::CreateFile { path } => {
                path.exact
            }
            Self::SplitFile {
                source,
                destination_dir,
                ..
            } => source.exact && destination_dir.exact,
            Self::CombineFiles {
                source,
                destination,
                ..
            } => {
                destination.exact
                    && match source {
                        CombineSourceRecord::Starter(starter) => starter.exact,
                        CombineSourceRecord::Parts(parts) => all(parts),
                    }
            }
            Self::Undo { .. } => true,
        }
    }
}

/// Encoded off the admission path; no I/O occurs until acceptance.
pub(crate) struct PreparedSubmissionRecord {
    line: Vec<u8>,
    required_format: u32,
}

// Borrowed journal encoding avoids building an owned path/string tree merely
// to serialize it. Paths and compact leaf lists share the exact native component codec.
#[derive(Clone, Copy)]
struct NativeNamesRef<'a> {
    names: &'a [helm_vfs::VfsName],
}
impl Serialize for NativeNamesRef<'_> {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        struct Names<'a>(NativeNamesRef<'a>);
        impl Serialize for Names<'_> {
            fn serialize<S: serde::Serializer>(
                &self,
                serializer: S,
            ) -> std::result::Result<S::Ok, S::Error> {
                use serde::ser::SerializeSeq;
                let mut sequence = serializer.serialize_seq(Some(self.0.names.len()))?;
                for name in self.0.names.iter() {
                    match name.as_os_str().to_str() {
                        Some(text) => sequence.serialize_element(text)?,
                        None => sequence.serialize_element(&name.display())?,
                    }
                }
                sequence.end()
            }
        }
        let native = crate::native_path::encode(self.names);
        let mut path =
            serializer.serialize_struct("PathRecord", if native.is_empty() { 2 } else { 3 })?;
        path.serialize_field("segments", &Names(*self))?;
        path.serialize_field("exact", &true)?;
        if !native.is_empty() {
            path.serialize_field("native_segments", &native)?;
        }
        path.end()
    }
}
fn requires_retry_history_format(spec: &crate::JobSpec) -> bool {
    spec.retry_of.is_some() || matches!(spec.request, JobRequest::TransferPairs { .. })
}

struct RequestRef<'a>(&'a JobRequest);
impl Serialize for RequestRef<'_> {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        enum Transfer<'a> {
            TransferChildren {
                operation: helm_api::TransferOperation,
                parent: NativeNamesRef<'a>,
                names: NativeNamesRef<'a>,
                destination: NativeNamesRef<'a>,
            },
        }
        match self.0 {
            JobRequest::TransferChildren {
                operation,
                parent,
                names,
                destination,
            } => Transfer::TransferChildren {
                operation: *operation,
                parent: NativeNamesRef {
                    names: parent.segments(),
                },
                names: NativeNamesRef { names },
                destination: NativeNamesRef {
                    names: destination.segments(),
                },
            }
            .serialize(serializer),
            request => RequestRecord::of(request).serialize(serializer),
        }
    }
}

/// An append-only journal file.
pub struct Journal {
    file: File,
    #[cfg(test)]
    writes: usize,
    path: PathBuf,
    /// What replaying this journal produced, taken once by the engine.
    ///
    /// Carried here so that a path never has to appear in the engine's own
    /// signature: this module is the only one licensed to name one, and a
    /// constructor taking `AsRef<Path>` over there would quietly widen the
    /// exception. `tests/independence.rs` is what noticed.
    recovered: Option<Recovered>,
    /// The format the file is declared to be in so far, so the batch
    /// transition is written exactly once (a repeated `Version(4)` would be
    /// an invalid `4 -> 4` transition and make the journal unreadable).
    format: u32,
    /// Move `Started` records written since the last sync ([`Self::starting_move`]).
    unsynced_moves: usize,
    /// The file's length after the last compaction (or at open): it must
    /// double past this before another is tried, so a journal whose live
    /// jobs are themselves large is not rewritten after every job.
    compacted_len: u64,
    /// A background compaction holds a snapshot of this file
    /// ([`Self::begin_compaction`]); no second one starts meanwhile.
    compacting: bool,
    retention: RetentionPolicy,
}

/// Limits on finished jobs kept in History. `None` means no age limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetentionPolicy {
    keep_jobs: u32,
    keep_days: Option<u32>,
}

/// A History retention limit outside the supported range.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RetentionPolicyError {
    #[error("History job limit {0} is outside 10..=100000")]
    KeepJobs(u32),
    #[error("History age limit {0} is outside 1..=3650 days (use no age limit to keep all ages)")]
    KeepDays(u32),
}

impl RetentionPolicy {
    pub const DEFAULT: Self = Self {
        keep_jobs: 1_000,
        keep_days: Some(90),
    };

    pub fn new(
        keep_jobs: u32,
        keep_days: Option<u32>,
    ) -> std::result::Result<Self, RetentionPolicyError> {
        if !(10..=100_000).contains(&keep_jobs) {
            return Err(RetentionPolicyError::KeepJobs(keep_jobs));
        }
        if let Some(days) = keep_days {
            if !(1..=3_650).contains(&days) {
                return Err(RetentionPolicyError::KeepDays(days));
            }
        }
        Ok(Self {
            keep_jobs,
            keep_days,
        })
    }

    fn is_expired(self, finished_at: Option<u64>, now: Option<u64>) -> bool {
        match (self.keep_days, finished_at, now) {
            (Some(days), Some(finished_at), Some(now)) => {
                now.saturating_sub(finished_at) >= u64::from(days) * 86_400
            }
            _ => false,
        }
    }
}

impl Default for RetentionPolicy {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// What the engine currently exposes for a job during a retention change.
pub(crate) enum LiveHistoryJob {
    Active,
    Finished(Option<u64>),
}

/// Below this a journal is never compacted: rewriting it would cost more
/// than the bytes it saves.
const COMPACT_MIN_BYTES: u64 = if cfg!(test) {
    64 * 1024
} else {
    32 * 1024 * 1024
};

/// Most move starts left unsynced before one fsync covers them: the bound on
/// how many finished moves a crash can forget (each re-runs and reports its
/// source gone).
const MOVE_SYNC_EVERY: usize = 64;

impl std::fmt::Debug for Journal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Journal").field("path", &self.path).finish()
    }
}

impl Journal {
    pub(crate) fn prepare_submission(
        job: JobId,
        spec: &crate::JobSpec,
    ) -> Result<PreparedSubmissionRecord> {
        #[derive(Serialize)]
        enum Submission<'a> {
            Submitted {
                deferred_scan: bool,
                job: u64,
                request: RequestRef<'a>,
                conflict: ConflictPolicy,
                error: ErrorPolicy,
                #[serde(skip_serializing_if = "Option::is_none")]
                retry_of: Option<JobId>,
            },
        }
        let capacity = match &spec.request {
            JobRequest::TransferChildren {
                parent,
                names,
                destination,
                ..
            } => {
                512 + names
                    .iter()
                    .chain(parent.segments())
                    .chain(destination.segments())
                    .map(|name| name.as_os_str().len() + 3)
                    .sum::<usize>()
            }
            _ => 128,
        };
        let mut line = Vec::with_capacity(capacity);
        serde_json::to_writer(
            &mut line,
            &Submission::Submitted {
                deferred_scan: true,
                job: job.get(),
                request: RequestRef(&spec.request),
                conflict: spec.conflict_policy,
                error: spec.error_policy,
                retry_of: spec.retry_of,
            },
        )
        .map_err(|error| OpsError::Journal {
            message: format!("cannot encode a journal record: {error}"),
        })?;
        let required_format = if requires_retry_history_format(spec) {
            RETRY_HISTORY_FORMAT_VERSION
        } else if matches!(
            spec.request,
            JobRequest::ChangeAttributes { .. }
                | JobRequest::SplitFile { .. }
                | JobRequest::CombineFiles { .. }
        ) {
            ATTRIBUTES_SPLIT_FORMAT_VERSION
        } else if matches!(spec.request, JobRequest::TransferChildren { .. }) {
            CHILDREN_FORMAT_VERSION
        } else if spec.error_policy == ErrorPolicy::Ask
            || spec.request.has_exact_target()
            || crate::native_path::encoded_overlay(&line)
        {
            DECISION_FORMAT_VERSION
        } else {
            DEFERRED_FORMAT_VERSION
        };
        line.push(b'\n');
        Ok(PreparedSubmissionRecord {
            line,
            required_format,
        })
    }

    pub(crate) fn submit_prepared(&mut self, prepared: PreparedSubmissionRecord) -> Result<()> {
        self.declare_format(prepared.required_format)?;
        self.file
            .write_all(&prepared.line)
            .map_err(|error| Self::io(&self.path, "write to", &error))?;
        self.sync()
    }

    #[cfg(test)]
    pub(crate) fn make_read_only_for_test(&mut self) {
        self.file = File::open(&self.path).expect("reopen journal read-only");
    }

    #[cfg(test)]
    pub(crate) fn read_text_for_test(&self) -> String {
        std::fs::read_to_string(&self.path).expect("journal bytes")
    }

    /// Open (creating if needed) the journal at `path`, replaying whatever a
    /// previous run left there.
    ///
    /// The replay happens before the file is opened for appending, so a
    /// journal this build cannot understand is refused without being written
    /// to.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::open_with(path, RetentionPolicy::DEFAULT)
    }

    /// Count visible finished jobs this policy would drop from the on-disk
    /// queue. Reading the journal does not open an engine or change the file.
    pub fn preview_history_retention(
        path: impl AsRef<Path>,
        policy: RetentionPolicy,
    ) -> std::result::Result<u64, RetentionError> {
        let records = read_records(path.as_ref(), None)?.records;
        let plan = compacted(
            &records,
            policy,
            current_unix_secs(),
            CompactionReason::Retention {
                jobs: &BTreeMap::new(),
                dry_run: true,
            },
        )
        .ok_or(RetentionError::Busy)?;
        Ok(plan.removed.len() as u64)
    }

    /// Open with the host's History retention policy.
    pub fn open_with(path: impl AsRef<Path>, policy: RetentionPolicy) -> Result<Self> {
        Self::open_with_at(path, policy, current_unix_secs())
    }

    /// Open `path` evaluating history age retention against `now_unix_secs`
    /// (seconds since `UNIX_EPOCH`) with the default policy.
    pub fn open_at(path: impl AsRef<Path>, now_unix_secs: Option<u64>) -> Result<Self> {
        Self::open_with_at(path, RetentionPolicy::DEFAULT, now_unix_secs)
    }

    /// Open with a policy and an explicit time for evaluating age limits.
    pub fn open_with_at(
        path: impl AsRef<Path>,
        policy: RetentionPolicy,
        now_unix_secs: Option<u64>,
    ) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        // A compaction a crash interrupted before its rename: the journal
        // itself is intact, the half-written copy is not.
        let _ = std::fs::remove_file(compact_temp_path(&path));
        let mut read = read_records(&path, None)?;
        if let Some(records) = compacted(
            &read.records,
            policy,
            now_unix_secs,
            CompactionReason::Open(read.valid_bytes),
        )
        .and_then(|plan| plan.records)
        {
            // Best effort: a journal that cannot be rewritten (a full disk is
            // the likely reason) still opens exactly as it was.
            let written = write_compact_copy(&path, &records, false)
                .and_then(|(file, len)| publish_compact_copy(&path).map(|()| (file, len)));
            if let Ok((file, len)) = written {
                drop(file);
                read = ReadRecords {
                    format_version: records_format(&records),
                    records,
                    valid_bytes: len,
                    discarded_tail: false,
                    needs_separator: false,
                };
            }
        }
        let existed = path.exists();
        // Replay discards a torn tail; remove those same bytes before writing
        // anything new, or the tail would swallow the next version/job record.
        // Trim through its own write handle: on Windows an append-only handle
        // lacks `FILE_WRITE_DATA`, so `set_len` on it is refused.
        if read.discarded_tail {
            OpenOptions::new()
                .write(true)
                .open(&path)
                .and_then(|trim| trim.set_len(read.valid_bytes))
                .map_err(|err| Self::io(&path, "truncate", &err))?;
        }
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(&path)
            .map_err(|err| Self::io(&path, "open", &err))?;
        let mut journal = Journal {
            file,
            #[cfg(test)]
            writes: 0,
            path,
            recovered: None,
            format: read.format_version.max(DEFERRED_FORMAT_VERSION),
            unsynced_moves: 0,
            compacted_len: read.valid_bytes,
            compacting: false,
            retention: policy,
        };
        if read.needs_separator {
            journal
                .file
                .write_all(
                    b"
",
                )
                .map_err(|err| Self::io(&journal.path, "separate records in", &err))?;
        }
        if read.discarded_tail || read.needs_separator {
            journal.sync()?;
        }
        if !existed {
            journal.format = DEFERRED_FORMAT_VERSION;
            journal.append(&Record::Version(DEFERRED_FORMAT_VERSION))?;
        } else if read.format_version < DEFERRED_FORMAT_VERSION {
            // Declare the transition durably before pending-scan records.
            // Older readers must refuse rather than treat these as empty plans.
            journal.append(&Record::Version(DEFERRED_FORMAT_VERSION))?;
        }
        journal.recovered = Some(fold(read.records));
        Ok(journal)
    }

    /// Rewrite the journal without the records finished jobs no longer need
    /// (see [`compacted`]). Returns whether it was rewritten.
    ///
    /// Crash-safe: the compacted copy is written and synced beside the
    /// journal and renamed over it, so a kill leaves either the old journal
    /// or the new one, never a mix.
    ///
    /// # Errors
    ///
    /// The journal cannot be read or the copy cannot be written. The journal
    /// is left as it was and stays open for appending.
    pub fn compact(&mut self) -> Result<bool> {
        self.compact_at(current_unix_secs())
    }

    /// Compact evaluating history age retention against `now_unix_secs`.
    pub fn compact_at(&mut self, now_unix_secs: Option<u64>) -> Result<bool> {
        self.sync()?;
        let read = read_records(&self.path, None)?;
        let Some(records) = compacted(
            &read.records,
            self.retention,
            now_unix_secs,
            CompactionReason::Explicit,
        )
        .and_then(|plan| plan.records) else {
            self.compacted_len = read.valid_bytes;
            return Ok(false);
        };
        self.replace_with_compacted(&records)?;
        Ok(true)
    }

    fn replace_with_compacted(&mut self, records: &[Record]) -> Result<()> {
        let (file, len) = write_compact_copy(&self.path, records, false)?;
        publish_compact_copy(&self.path)?;
        // The copy's handle followed it through the rename: it is the
        // journal's append handle now.
        self.file = file;
        self.format = records_format(records);
        self.compacted_len = len;
        Ok(())
    }

    pub(crate) fn is_compacting(&self) -> bool {
        self.compacting
    }

    /// Claim a background compaction once the file has grown past
    /// [`COMPACT_MIN_BYTES`] and doubled since the last one: sync, and hand
    /// back the durable prefix to compact. `None` when not due, or one is
    /// already under way.
    ///
    /// The slow half ([`CompactionSnapshot::prepare`]) runs without the
    /// journal lock. Done inline, it held a job's terminal record — and so
    /// the job itself, a Cancel included — for as long as it took to parse
    /// and rewrite a 120 MB journal.
    pub(crate) fn begin_compaction(&mut self) -> Option<CompactionSnapshot> {
        if self.compacting {
            return None;
        }
        let len = self.file.metadata().ok()?.len();
        if len < COMPACT_MIN_BYTES || len < self.compacted_len.saturating_mul(2) {
            return None;
        }
        self.sync().ok()?;
        self.compacting = true;
        Some(CompactionSnapshot {
            path: self.path.clone(),
            len,
            retention: self.retention,
        })
    }

    /// Commit what [`CompactionSnapshot::prepare`] produced: carry over the
    /// records appended since the snapshot, then replace the journal. Best
    /// effort — on any failure the journal stays as it is, merely large, and
    /// is not retried until it doubles again.
    pub(crate) fn finish_compaction(&mut self, prepared: Result<Option<PreparedCompaction>>) {
        self.compacting = false;
        let current = self
            .file
            .metadata()
            .map_or(self.compacted_len, |meta| meta.len());
        match prepared {
            Ok(Some(prepared)) => {
                if let Err(_error) = self.commit_compaction(prepared) {
                    let _ = std::fs::remove_file(compact_temp_path(&self.path));
                    self.compacted_len = current;
                }
            }
            Ok(None) | Err(_) => self.compacted_len = current,
        }
    }

    fn commit_compaction(&mut self, prepared: PreparedCompaction) -> Result<()> {
        self.sync()?;
        let PreparedCompaction {
            mut copy,
            mut len,
            snapshot_len,
            format,
        } = prepared;
        let tail = read_tail(&self.path, snapshot_len)?;
        let mut final_format = format;
        let mut out = std::io::BufWriter::new(&mut copy);
        for record in tail {
            if matches!(record, Record::Version(_)) {
                continue;
            }
            let mut line = serde_json::to_vec(&record).map_err(|err| OpsError::Journal {
                message: format!("cannot encode a journal record: {err}"),
            })?;
            final_format = final_format.max(record.compacted_format());
            if final_format < DECISION_FORMAT_VERSION && crate::native_path::encoded_overlay(&line)
            {
                final_format = DECISION_FORMAT_VERSION;
            }
            line.push(b'\n');
            out.write_all(&line)
                .map_err(|err| Self::io(&self.path, "compact", &err))?;
            len += line.len() as u64;
        }
        out.flush()
            .map_err(|err| Self::io(&self.path, "compact", &err))?;
        drop(out);
        if final_format > format {
            // The snapshot reserves enough room for a newer declaration
            // without rewriting any of the compacted records.
            OpenOptions::new()
                .write(true)
                .open(compact_temp_path(&self.path))
                .and_then(|mut file| {
                    file.write_all(padded_compaction_header(final_format).as_bytes())
                })
                .map_err(|err| Self::io(&self.path, "update compaction header for", &err))?;
        }
        copy.sync_all()
            .map_err(|err| Self::io(&self.path, "compact", &err))?;
        publish_compact_copy(&self.path)?;
        self.file = copy;
        self.format = final_format;
        self.compacted_len = len;
        Ok(())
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
        if record.compact_request().is_some() && self.format < CHILDREN_FORMAT_VERSION {
            self.write_record(&Record::Version(CHILDREN_FORMAT_VERSION))?;
            self.format = CHILDREN_FORMAT_VERSION;
        }
        let mut line = serde_json::to_vec(record).map_err(|err| OpsError::Journal {
            message: format!("cannot encode a journal record: {err}"),
        })?;
        if self.format < DECISION_FORMAT_VERSION && crate::native_path::encoded_overlay(&line) {
            self.write_record(&Record::Version(DECISION_FORMAT_VERSION))?;
            self.format = DECISION_FORMAT_VERSION;
        }
        line.push(b'\n');
        self.write_data(&line)
    }

    fn write_data(&mut self, bytes: &[u8]) -> Result<()> {
        #[cfg(test)]
        {
            self.writes += 1;
        }
        self.file
            .write_all(bytes)
            .map_err(|err| Self::io(&self.path, "write to", &err))
    }

    /// Force every record written so far onto the medium.
    fn sync(&mut self) -> Result<()> {
        self.unsynced_moves = 0;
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

    #[cfg(test)]
    pub(crate) fn submitted(
        &mut self,
        job: JobId,
        request: &JobRequest,
        conflict: ConflictPolicy,
        error: ErrorPolicy,
        items: &[PlanItem],
    ) -> Result<()> {
        let spec = crate::JobSpec::new(request.clone(), conflict).with_error_policy(error);
        self.submitted_with_scan_errors(job, &spec, items, &[])
    }

    pub(crate) fn submitted_with_scan_errors(
        &mut self,
        job: JobId,
        spec: &crate::JobSpec,
        items: &[PlanItem],
        errors: &[crate::ScanError],
    ) -> Result<()> {
        self.declare_submission(spec)?;
        // One fsync for the whole submission, not one per planned item: a
        // large tree copy would otherwise spend its life in sync_data.
        // Durability of the plan before any item runs is what matters, and
        // that holds as long as this method does not return until the sync
        // completes.
        self.write_record(&Record::Submitted {
            deferred_scan: false,
            reviewed: false,
            job: job.get(),
            request: RequestRecord::of(&spec.request),
            conflict: spec.conflict_policy,
            error: spec.error_policy,
            retry_of: spec.retry_of,
        })?;
        self.write_plan_items(job, items)?;
        self.scan_coverage(job, errors)?;
        self.write_record(&Record::Planned { job: job.get() })?;
        self.sync()
    }

    pub(crate) fn submitted_reviewed(
        &mut self,
        job: JobId,
        spec: &crate::JobSpec,
        items: &[PlanItem],
    ) -> Result<()> {
        self.declare_submission(spec)?;
        self.declare_format(REVIEWED_FORMAT_VERSION)?;
        self.write_record(&Record::Submitted {
            deferred_scan: false,
            reviewed: true,
            job: job.get(),
            request: RequestRecord::of(&spec.request),
            conflict: spec.conflict_policy,
            error: spec.error_policy,
            retry_of: spec.retry_of,
        })?;
        self.write_plan_items(job, items)?;
        self.write_record(&Record::Planned { job: job.get() })?;
        self.sync()
    }

    /// Persist an accepted request before its worker scans storage. Repeating
    /// Submitted resets a torn partial plan. Planned, or a synced ScanCoverage
    /// after every Item, commits the complete execution plan.
    pub(crate) fn submitted_deferred(
        &mut self,
        job: JobId,
        spec: &crate::JobSpec,
        items: Option<&[PlanItem]>,
    ) -> Result<()> {
        self.submitted_deferred_with_scan_errors(job, spec, items, &[])
    }

    pub(crate) fn submitted_deferred_with_scan_errors(
        &mut self,
        job: JobId,
        spec: &crate::JobSpec,
        items: Option<&[PlanItem]>,
        errors: &[crate::ScanError],
    ) -> Result<()> {
        self.declare_submission(spec)?;
        self.write_record(&Record::Submitted {
            deferred_scan: true,
            reviewed: false,
            job: job.get(),
            request: RequestRecord::of(&spec.request),
            conflict: spec.conflict_policy,
            error: spec.error_policy,
            retry_of: spec.retry_of,
        })?;
        if let Some(items) = items {
            self.write_plan_items(job, items)?;
            self.scan_coverage(job, errors)?;
            self.write_record(&Record::Planned { job: job.get() })?;
        }
        self.sync()
    }

    /// A plan is committed only after all Item records and Planned are synced.
    /// Bound temporary encoding storage rather than issuing one syscall per item.
    fn write_plan_items(&mut self, job: JobId, items: &[PlanItem]) -> Result<()> {
        let mut buffer = Vec::with_capacity(64 * 1024);
        for item in items {
            let start = buffer.len();
            serde_json::to_writer(
                &mut buffer,
                &Record::Item {
                    job: job.get(),
                    action: item.action(),
                    source: item.source().map(PathRecord::of),
                    target: PathRecord::of(item.target()),
                    bytes: item.bytes(),
                    guarded: item.is_guarded(),
                    is_dir: item.is_directory_step(),
                    attributes: item.attributes().map(AttributesRecord::of),
                    split_part: item.split_part_payload().map(|p| SplitPartRecord {
                        offset: p.offset,
                        length: p.length,
                        manifest: p.manifest,
                    }),
                    split_manifest: item.split_manifest_payload().map(|p| SplitManifestRecord {
                        kind: p.kind,
                        source_name: p.source_name.clone(),
                        expected_size: p.expected_size,
                        source_proof: p.source_proof,
                    }),
                    combine: item.combine_payload().map(|p| CombineItemRecord {
                        parts: p.parts.iter().map(PathRecord::of).collect(),
                        verify_manifest: p.verify_manifest,
                    }),
                },
            )
            .map_err(|err| OpsError::Journal {
                message: format!("cannot encode plan item: {err}"),
            })?;
            if self.format < DECISION_FORMAT_VERSION
                && crate::native_path::encoded_overlay(&buffer[start..])
            {
                if start > 0 {
                    self.write_data(&buffer[..start])?;
                }
                self.write_record(&Record::Version(DECISION_FORMAT_VERSION))?;
                self.format = DECISION_FORMAT_VERSION;
                buffer.drain(..start);
            }
            buffer.push(b'\n');
            if buffer.len() >= 64 * 1024 {
                self.write_data(&buffer)?;
                buffer.clear();
            }
        }
        if !buffer.is_empty() {
            self.write_data(&buffer)?;
        }
        Ok(())
    }

    fn declare_format(&mut self, version: u32) -> Result<()> {
        if self.format < version {
            self.write_record(&Record::Version(version))?;
            self.format = version;
        }
        Ok(())
    }

    fn declare_submission(&mut self, spec: &crate::JobSpec) -> Result<()> {
        if requires_retry_history_format(spec) {
            return self.declare_format(RETRY_HISTORY_FORMAT_VERSION);
        }
        if matches!(
            spec.request,
            JobRequest::ChangeAttributes { .. }
                | JobRequest::SplitFile { .. }
                | JobRequest::CombineFiles { .. }
        ) {
            self.declare_format(ATTRIBUTES_SPLIT_FORMAT_VERSION)?;
        } else if spec.error_policy == ErrorPolicy::Ask || spec.request.has_exact_target() {
            self.declare_format(DECISION_FORMAT_VERSION)?;
        }
        Ok(())
    }

    fn scan_coverage(&mut self, job: JobId, errors: &[crate::ScanError]) -> Result<()> {
        if !errors.is_empty() {
            self.decision_record(&Record::ScanCoverage {
                version: 1,
                job: job.get(),
                errors: errors
                    .iter()
                    .map(|e| (PathRecord::of(&e.path), e.error.to_string()))
                    .collect(),
            })?;
        }
        Ok(())
    }

    pub(crate) fn pending_failure(
        &mut self,
        job: JobId,
        failure: &crate::PendingFailure,
    ) -> Result<()> {
        self.decision_record(&Record::PendingFailure {
            version: 1,
            job: job.get(),
            failure: failure.clone(),
        })
    }

    pub(crate) fn failure_resolved(
        &mut self,
        job: JobId,
        decision: helm_api::FailureDecision,
        identities: &[crate::FailureIdentity],
    ) -> Result<()> {
        self.decision_record(&Record::FailureResolved {
            version: 1,
            job: job.get(),
            decision,
            identities: identities.to_vec(),
        })
    }

    /// Durably submit the complete versioned inverse plan as one queue job.
    pub(crate) fn submitted_reverse(
        &mut self,
        job: JobId,
        source_job: JobId,
        items: &[ReversePlanItem],
    ) -> Result<()> {
        self.write_record(&Record::Submitted {
            deferred_scan: false,
            reviewed: false,
            job: job.get(),
            request: RequestRecord::Undo {
                source_job: source_job.get(),
            },
            conflict: ConflictPolicy::Fail,
            error: ErrorPolicy::Stop,
            retry_of: None,
        })?;
        for item in items {
            self.write_record(&Record::ReverseItem {
                version: REVERSE_RECORD_VERSION,
                job: job.get(),
                item: item.clone(),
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

    /// [`Self::starting`] for a move, without an fsync per item — that fsync
    /// was most of a mass move's time. A rename leaves no staging artefact
    /// for recovery to find; the only one a move can create, an overwrite
    /// backup, is preceded by a synced `BackupOwned` that makes this record
    /// durable too (the file is append-only). Synced every
    /// [`MOVE_SYNC_EVERY`] so a crash forgets a bounded number of finishes.
    pub(crate) fn starting_move(
        &mut self,
        job: JobId,
        index: usize,
        tag: &str,
        target: &helm_vfs::VPath,
    ) -> Result<()> {
        self.write_record(&Record::Started {
            job: job.get(),
            index,
            tag: tag.to_owned(),
            target: PathRecord::of(target),
        })?;
        self.unsynced_moves += 1;
        if self.unsynced_moves >= MOVE_SYNC_EVERY {
            self.sync()?;
        }
        Ok(())
    }

    /// Record the intent to write several items of `job` — `(index, tag,
    /// target)` each — with **one** durable write, which must return before a
    /// write handle exists for any of them.
    ///
    /// The first batch in a journal carries the format-4 transition in that
    /// same write, so the record is never readable as a torn tail by a build
    /// that predates it. Public so the persistence contract is exercised from
    /// outside the crate, like the undo writers below.
    pub fn starting_batch(
        &mut self,
        job: JobId,
        items: &[(usize, &str, &helm_vfs::VPath)],
    ) -> Result<()> {
        if items.is_empty() {
            return Ok(());
        }
        if self.format < BATCH_FORMAT_VERSION {
            self.write_record(&Record::Version(BATCH_FORMAT_VERSION))?;
            self.format = BATCH_FORMAT_VERSION;
        }
        self.write_record(&Record::StartedBatch {
            job: job.get(),
            items: items
                .iter()
                .map(|&(index, tag, target)| StartedItem {
                    index,
                    tag: tag.to_owned(),
                    target: PathRecord::of(target),
                })
                .collect(),
        })?;
        self.sync()
    }

    pub(crate) fn finished(
        &mut self,
        job: JobId,
        index: usize,
        outcome: ItemOutcome,
        bytes: u64,
        effects: &[crate::UndoEffect],
        unavailable_reasons: &[String],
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
            effects: effects.to_vec(),
            unavailable_reasons: unavailable_reasons.to_vec(),
        })
    }

    /// Bounded non-mutating checkpoints: unchanged per-item wire records,
    /// one write and one durability fence before the engine publishes them.
    pub(crate) fn finished_skips(&mut self, job: JobId, indices: &[usize]) -> Result<()> {
        let mut bytes = Vec::new();
        for &index in indices {
            serde_json::to_writer(
                &mut bytes,
                &Record::Finished {
                    job: job.get(),
                    index,
                    outcome: ItemOutcome::Skipped,
                    bytes: 0,
                    effects: Vec::new(),
                    unavailable_reasons: Vec::new(),
                },
            )
            .map_err(|err| OpsError::Journal {
                message: format!("cannot encode skip checkpoint: {err}"),
            })?;
            bytes.push(b'\n');
        }
        self.file
            .write_all(&bytes)
            .map_err(|err| Self::io(&self.path, "write skip checkpoints to", &err))?;
        self.sync()
    }

    /// Durably checkpoint one inverse item before the next guard can run.
    pub(crate) fn finished_reverse(&mut self, job: JobId, index: usize, done: bool) -> Result<()> {
        self.append(&Record::Finished {
            job: job.get(),
            index,
            outcome: if done {
                ItemOutcome::Done
            } else {
                ItemOutcome::Failed
            },
            bytes: 0,
            effects: Vec::new(),
            unavailable_reasons: Vec::new(),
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
                    is_dir: item.is_directory_step(),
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

    pub(crate) fn failed_items(
        &mut self,
        job: JobId,
        items: Vec<FailedItemRecord>,
        total: u64,
    ) -> Result<()> {
        if items.is_empty() {
            return Ok(());
        }
        self.declare_format(RETRY_HISTORY_FORMAT_VERSION)?;
        self.append(&Record::FailedItems {
            version: FAILED_ITEMS_RECORD_VERSION,
            job: job.get(),
            items,
            total,
        })
    }

    pub(crate) fn terminal(
        &mut self,
        job: JobId,
        state: JobState,
        finished_at_unix_secs: Option<u64>,
    ) -> Result<()> {
        self.append(&Record::Terminal {
            job: job.get(),
            state,
            finished_at_unix_secs,
        })
    }

    fn history_lifecycle_record(&mut self, record: &Record) -> Result<()> {
        if self.format < HISTORY_LIFECYCLE_FORMAT_VERSION {
            self.write_record(&Record::Version(HISTORY_LIFECYCLE_FORMAT_VERSION))?;
            self.format = HISTORY_LIFECYCLE_FORMAT_VERSION;
        }
        self.write_record(record)?;
        self.sync()
    }

    pub(crate) fn issues_acknowledged(&mut self, job: JobId, version: u64) -> Result<()> {
        self.history_lifecycle_record(&Record::IssuesAcknowledged {
            job: job.get(),
            version,
        })
    }

    pub(crate) fn history_dismissed(&mut self, jobs: &[u64]) -> Result<()> {
        if jobs.is_empty() {
            return Ok(());
        }
        self.history_lifecycle_record(&Record::HistoryDismissed {
            jobs: jobs.to_vec(),
        })
    }

    fn decision_record(&mut self, record: &Record) -> Result<()> {
        if self.format < DECISION_FORMAT_VERSION {
            self.write_record(&Record::Version(DECISION_FORMAT_VERSION))?;
            self.format = DECISION_FORMAT_VERSION;
        }
        self.write_record(record)?;
        self.sync()
    }

    pub(crate) fn parked(
        &mut self,
        job: JobId,
        index: usize,
        item: &PlanItem,
        collision: &crate::Collision,
    ) -> Result<()> {
        self.decision_record(&Record::Parked {
            version: 1,
            job: job.get(),
            index,
            source: item.source().map(PathRecord::of),
            target: PathRecord::of(item.target()),
            existing: ExistingRecord::of(collision.existing),
            size: collision.size,
            incoming: collision.incoming.as_deref().cloned(),
            observed: collision.observed.as_deref().cloned(),
        })
    }

    pub(crate) fn resolved_named(
        &mut self,
        job: JobId,
        index: usize,
        target: &helm_vfs::VPath,
    ) -> Result<()> {
        self.decision_record(&Record::NamedResolved {
            version: 1,
            job: job.get(),
            index,
            target: PathRecord::of(target),
        })
    }

    /// Persist a complete receipt, then arm it as the ready global slot.
    ///
    /// Each append is synced separately. A stop after the first record leaves
    /// a durable but unarmed receipt; replay never reports it ready.
    pub fn record_undo_ready(&mut self, receipt: &UndoReceipt) -> Result<()> {
        self.record_undo_receipt(receipt)?;
        self.record_undo_ready_marker(receipt)
    }

    /// Make one complete receipt durable without making it invokable yet.
    pub fn record_undo_receipt(&mut self, receipt: &UndoReceipt) -> Result<()> {
        self.append(&Record::UndoReceipt {
            version: UNDO_RECORD_VERSION,
            receipt: receipt.clone(),
        })
    }

    /// Arm the exact receipt only after [`Self::record_undo_receipt`] is durable.
    pub fn record_undo_ready_marker(&mut self, receipt: &UndoReceipt) -> Result<()> {
        self.append(&Record::UndoReady {
            version: UNDO_RECORD_VERSION,
            source_job: receipt.source_job_id().get(),
            submission_sequence: receipt.submission_sequence(),
        })
    }

    /// Durably replace the global slot with an explicit unavailable barrier.
    pub fn record_undo_unavailable(&mut self, descriptor: &UndoUnavailable) -> Result<()> {
        self.append(&Record::UndoUnavailable {
            version: UNDO_RECORD_VERSION,
            descriptor: descriptor.clone(),
        })
    }

    /// Durably consume one exact ready receipt.
    ///
    /// The caller must first make reverse-job submission durable. Once this
    /// synced record returns, replay will not offer the receipt again.
    pub fn record_undo_spent(&mut self, receipt: &UndoReceipt) -> Result<()> {
        self.append(&Record::UndoSpent {
            version: UNDO_RECORD_VERSION,
            source_job: receipt.source_job_id().get(),
            submission_sequence: receipt.submission_sequence(),
        })
    }

    /// Durably stop offering a slot before its reverse job is committed.
    pub fn record_undo_spend_prepared(
        &mut self,
        receipt: &UndoReceipt,
        reverse_job: JobId,
    ) -> Result<()> {
        self.append(&Record::UndoSpendPrepared {
            version: UNDO_RECORD_VERSION,
            source_job: receipt.source_job_id().get(),
            submission_sequence: receipt.submission_sequence(),
            reverse_job: reverse_job.get(),
        })
    }

    /// Make one exact backup ownership fact durable before any VFS mutation.
    pub fn record_backup_owned(&mut self, ownership: &BackupOwnership) -> Result<()> {
        self.append(&Record::BackupOwned {
            version: BACKUP_RECORD_VERSION,
            ownership: ownership.clone(),
        })
    }

    /// Durably record that the provider stashed the exact owned destination.
    pub fn record_backup_stashed(&mut self, ownership: &BackupOwnership) -> Result<()> {
        self.append(&Record::BackupStashed {
            version: BACKUP_RECORD_VERSION,
            source_job: ownership.source_job_id().get(),
            item_index: ownership.item_index(),
            tag: ownership.tag().clone(),
        })
    }

    /// Durably record that replacement bytes were published after the stash.
    pub fn record_backup_published(&mut self, ownership: &BackupOwnership) -> Result<()> {
        self.append(&Record::BackupPublished {
            version: BACKUP_RECORD_VERSION,
            source_job: ownership.source_job_id().get(),
            item_index: ownership.item_index(),
            tag: ownership.tag().clone(),
        })
    }

    /// Durably schedule exact provider cleanup before any discard call.
    pub fn record_backup_cleanup_pending(&mut self, ownership: &BackupOwnership) -> Result<()> {
        self.append(&Record::BackupCleanupPending {
            version: BACKUP_RECORD_VERSION,
            ownership: ownership.clone(),
        })
    }

    /// Durably confirm that the provider consumed this exact backup through
    /// discard or a successful exact restoration.
    pub fn record_backup_cleanup_complete(&mut self, ownership: &BackupOwnership) -> Result<()> {
        self.append(&Record::BackupCleanupComplete {
            version: BACKUP_RECORD_VERSION,
            ownership: ownership.clone(),
        })
    }
}

/// What replaying a journal produced.
#[derive(Debug, Default)]
pub struct Recovered {
    pub jobs: Vec<RecoveredJob>,
    /// The highest job id the journal mentions, so new ids continue past it.
    pub last_id: u64,
    /// Durable workspace-global undo slot reconstructed from journal records.
    pub undo: RecoveredUndo,
    /// Exact overwrite backups that may still exist on their providers.
    pub pending_backups: Vec<RecoveredBackup>,
    /// Exact obsolete backups whose provider cleanup has not completed durably.
    pub pending_backup_cleanups: Vec<BackupOwnership>,
    /// Per job id, the plan indices of the items that were started and never
    /// recorded finished — the items [`RecoveredJob::in_flight`] names, by
    /// index, as they stand in [`RecoveredJob::items`] after every replayed
    /// expansion. Such an item may have published before the kill (F18).
    /// Jobs with none, or whose plan was never committed, are absent.
    pub in_flight_items: BTreeMap<u64, BTreeSet<usize>>,
}

/// Last durable checkpoint for one exact overwrite backup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupState {
    /// Ownership is durable; the old destination may not have been stashed.
    Recorded,
    /// Provider stash succeeded; replacement publication may not have run.
    Stashed,
    /// Replacement publication succeeded and the exact old entry stays owned.
    Published,
}

/// One journal-owned backup and its last durable mutation checkpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveredBackup {
    pub ownership: BackupOwnership,
    pub state: BackupState,
}

/// Durable undo state reconstructed from the append-only journal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum RecoveredUndo {
    /// A legacy journal, new queue, or incomplete receipt has no ready slot.
    #[default]
    Empty,
    /// A complete receipt followed by its durable ready commit.
    Ready(UndoReceipt),
    /// Newest operation is known but cannot be safely reversed.
    Unavailable(UndoUnavailable),
    /// Exact ready receipt has been durably consumed.
    Spent(UndoReceipt),
    /// Reverse submission was prepared; replay must not offer the receipt again.
    Consuming {
        receipt: UndoReceipt,
        reverse_job: JobId,
    },
}

/// One job as the journal remembers it.
#[derive(Debug)]
pub struct RecoveredJob {
    pub pending_failures: BTreeMap<crate::FailureIdentity, crate::PendingFailure>,
    /// Exact paths of pending scan failures, indexed by scan ordinal.
    pub(crate) pending_scan_paths: Vec<helm_vfs::VPath>,
    /// Accepted request whose complete plan was never committed. Never execute
    /// any partial items until this request has been re-scanned and committed.
    pub deferred_scan: bool,
    pub id: JobId,
    pub request: JobRequest,
    pub conflict: ConflictPolicy,
    pub error: ErrorPolicy,
    pub retry_of: Option<JobId>,
    pub items: Vec<PlanItem>,
    /// The next item to attempt: the lowest index not recorded complete.
    pub cursor: usize,
    pub state: JobState,
    pub items_done: u64,
    pub bytes_done: u64,
    pub failures: u64,
    /// The saved terminal failure rows and the total they represent.
    pub(crate) failed_items: Option<(Vec<FailedItemRecord>, u64)>,
    pub skipped: u64,
    pub bytes_skipped: Option<u64>,
    pub for_the_rest: Option<ConflictDecision>,
    /// Named item still pending, run serially under Ask after explicit resume.
    pub named_once: Option<usize>,
    /// Durable question and exact plan index; absent in legacy journals.
    pub parked: Option<(usize, crate::ParkedConflict)>,
    /// Items that were started and never finished — what a kill left behind.
    /// Each is a destination and the tag its staging artefact carries, in
    /// item-index order.
    pub in_flight: Vec<(helm_vfs::VPath, String)>,
    /// Items recorded complete above [`Self::cursor`] — items that finished
    /// out of order ahead of a lower one that did not. Resume must not run
    /// them again. Always empty for a journal without batch records.
    pub finished_beyond_cursor: BTreeSet<usize>,
    /// False when any path in this job could not be recorded faithfully. Such
    /// a job is not resumed; see [`PathRecord`].
    pub exact: bool,
    /// Successful semantic effects recovered from durable item checkpoints,
    /// in item-index order.
    pub undo_effects: Vec<crate::UndoEffect>,
    /// The item index each of [`Self::undo_effects`] came from, entry for
    /// entry — so effects of items run after recovery merge into item order
    /// rather than after every recovered one.
    pub undo_effect_items: Vec<usize>,
    /// Successful mutations that lacked a complete safe inverse.
    pub undo_unavailable_reasons: Vec<String>,
    /// Versioned inverse items for an engine-created undo job.
    pub reverse_items: Vec<ReversePlanItem>,
    /// Set for a job compaction reduced to a summary: its plan is gone, so
    /// these stand in for what the plan would have counted.
    pub retired: Option<RetiredTotals>,
    /// Wall-clock settlement time recorded by the journal, if any.
    /// `None` for legacy journals that did not record settlement timestamps.
    pub finish_time: Option<std::time::SystemTime>,
    /// Durable terminal issue acknowledgement version, if the user reviewed
    /// this job's issues.
    pub acknowledged_issue_version: Option<u64>,
}

/// What a retired job's plan counted, kept so History still reads true.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetiredTotals {
    /// How many paths the request named (its trimmed copy keeps one).
    pub source_count: u64,
    pub items_total: u64,
    pub bytes_total: u64,
    pub files_total: u64,
    pub files_settled: u64,
    #[serde(default)]
    pub bytes_skipped: Option<u64>,
}

/// Replay `path` into the queue it describes.
///
/// A torn final record is discarded along with everything after it. Nothing
/// else is tolerated: a journal that does not start with a version record, or
/// starts with a version this build does not know, is refused rather than
/// guessed at.
pub fn replay(path: impl AsRef<Path>) -> Result<Recovered> {
    Ok(fold(read_records(path.as_ref(), None)?.records))
}

/// A journal's valid records, validated against its declared format.
struct ReadRecords {
    records: Vec<Record>,
    format_version: u32,
    valid_bytes: u64,
    discarded_tail: bool,
    needs_separator: bool,
}

/// `limit` reads only the file's first `limit` bytes — a background
/// compaction's synced snapshot, which ends on a record boundary.
fn structural_children(line: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Value>(line)
        .ok()
        .is_some_and(|value| {
            value
                .get("Submitted")
                .or_else(|| value.get("Retired"))
                .and_then(|body| body.get("request"))
                .is_some_and(|request| request.get("TransferChildren").is_some())
        })
}

fn read_records(path: &Path, limit: Option<u64>) -> Result<ReadRecords> {
    read_records_up_to(path, limit, FORMAT_VERSION)
}

fn read_records_up_to(path: &Path, limit: Option<u64>, max_format: u32) -> Result<ReadRecords> {
    if !path.exists() {
        return Ok(ReadRecords {
            records: Vec::new(),
            format_version: DEFERRED_FORMAT_VERSION,
            valid_bytes: 0,
            discarded_tail: false,
            needs_separator: false,
        });
    }
    let file = File::open(path).map_err(|err| Journal::io(path, "read", &err))?;

    let mut records = Vec::new();
    let mut reader = BufReader::new(std::io::Read::take(file, limit.unwrap_or(u64::MAX)));
    let mut line = Vec::new();
    let mut valid_bytes = 0;
    let mut discarded_tail = false;
    let mut needs_separator = false;
    let mut observed_format = 0;
    loop {
        line.clear();
        let bytes = reader
            .read_until(b'\n', &mut line)
            .map_err(|err| Journal::io(path, "read", &err))?;
        if bytes == 0 {
            break;
        }
        // The torn tail. A crash can only cut the last line, so the first
        // record that fails to parse ends the replay — along with anything
        // after it, which cannot be trusted either.
        if !std::str::from_utf8(&line).is_ok_and(|text| text.trim().is_empty()) {
            let native = crate::native_path::encoded_overlay(&line)
                || (observed_format < DECISION_FORMAT_VERSION
                    && line.windows(2).any(|pair| pair == b"\\u")
                    && crate::native_path::structural_overlay(&line));
            let record = match serde_json::from_slice::<Record>(&line) {
                Ok(record) => record,
                Err(error) => {
                    if crate::native_path::structural_overlay(&line) || structural_children(&line) {
                        return Err(OpsError::Journal {
                            message: format!("invalid native path journal record: {error}"),
                        });
                    }
                    discarded_tail = true;
                    break;
                }
            };
            if let Some(request) = record.compact_request() {
                if observed_format < CHILDREN_FORMAT_VERSION || !request.valid_children() {
                    return Err(OpsError::Journal {
                        message: "compact transfer requires format 7 and nonempty native child names without path components".into(),
                    });
                }
            }
            if native && observed_format < DECISION_FORMAT_VERSION {
                return Err(OpsError::Journal {
                    message: "native path record precedes format 6 declaration".into(),
                });
            }
            if let Record::Version(version) = &record {
                observed_format = *version;
            }
            records.push(record);
        }
        valid_bytes += bytes as u64;
        needs_separator = !line.ends_with(b"\n");
    }

    let mut format_version = match records.first() {
        Some(Record::Version(v)) if (LEGACY_FORMAT_VERSION..=max_format).contains(v) => *v,
        Some(Record::Version(v)) => {
            return Err(OpsError::Journal {
                message: format!(
                    "queue journal at {} is format {v}; this build understands {max_format}",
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
    };

    for record in records.iter().skip(1) {
        if let Record::Version(next) = record {
            if *next > format_version && *next <= max_format {
                format_version = *next;
                continue;
            }
            return Err(OpsError::Journal {
                message: format!(
                    "queue journal at {} contains invalid format transition {} -> {next}",
                    path.display(),
                    format_version
                ),
            });
        }

        if format_version < UNDO_FORMAT_VERSION
            && (record.undo_version().is_some()
                || record.backup_version().is_some()
                || record.reverse_version().is_some())
        {
            return Err(OpsError::Journal {
                message: format!(
                    "queue journal at {} contains an undo or backup record before format 2 transition",
                    path.display()
                ),
            });
        }
        if format_version < DEFERRED_FORMAT_VERSION
            && matches!(
                record,
                Record::Submitted {
                    deferred_scan: true,
                    ..
                }
            )
        {
            return Err(OpsError::Journal {
                message: format!(
                    "queue journal at {} contains deferred planning before format 3 transition",
                    path.display()
                ),
            });
        }
        if format_version < RETIRED_FORMAT_VERSION && matches!(record, Record::Retired { .. }) {
            return Err(OpsError::Journal {
                message: format!(
                    "queue journal at {} contains a retired job before format 5 transition",
                    path.display()
                ),
            });
        }
        if format_version < BATCH_FORMAT_VERSION && matches!(record, Record::StartedBatch { .. }) {
            return Err(OpsError::Journal {
                message: format!(
                    "queue journal at {} contains a batched in-flight record before format 4 transition",
                    path.display()
                ),
            });
        }
        if let Some(version) = record.undo_version() {
            if version != UNDO_RECORD_VERSION {
                return Err(OpsError::Journal {
                    message: format!(
                        "queue journal at {} contains undo record version {version}; this build understands {UNDO_RECORD_VERSION}",
                        path.display()
                    ),
                });
            }
        }
        if let Some(version) = record.backup_version() {
            if version != BACKUP_RECORD_VERSION {
                return Err(OpsError::Journal {
                    message: format!(
                        "queue journal at {} contains backup record version {version}; this build understands {BACKUP_RECORD_VERSION}",
                        path.display()
                    ),
                });
            }
        }
        if let Some(version) = record.reverse_version() {
            if version != REVERSE_RECORD_VERSION {
                return Err(OpsError::Journal {
                    message: format!(
                        "queue journal at {} contains reverse-item record version {version}; this build understands {REVERSE_RECORD_VERSION}",
                        path.display()
                    ),
                });
            }
        }
        if format_version < DECISION_FORMAT_VERSION
            && matches!(
                record,
                Record::Parked { .. }
                    | Record::NamedResolved { .. }
                    | Record::PendingFailure { .. }
                    | Record::FailureResolved { .. }
                    | Record::ScanCoverage { .. }
                    | Record::Submitted {
                        error: ErrorPolicy::Ask,
                        ..
                    }
                    | Record::Retired {
                        error: ErrorPolicy::Ask,
                        ..
                    }
            )
        {
            return Err(OpsError::Journal {
                message: format!(
                    "queue journal at {} contains a decision record before format 6 transition",
                    path.display()
                ),
            });
        }
        if format_version < ATTRIBUTES_SPLIT_FORMAT_VERSION
            && matches!(
                record,
                Record::Submitted {
                    request: RequestRecord::ChangeAttributes { .. }
                        | RequestRecord::SplitFile { .. }
                        | RequestRecord::CombineFiles { .. },
                    ..
                } | Record::Retired {
                    request: RequestRecord::ChangeAttributes { .. }
                        | RequestRecord::SplitFile { .. }
                        | RequestRecord::CombineFiles { .. },
                    ..
                } | Record::Item {
                    action: ItemAction::SetAttributes
                        | ItemAction::SplitPart
                        | ItemAction::SplitManifest
                        | ItemAction::CombineFiles,
                    ..
                }
            )
        {
            return Err(OpsError::Journal {
                message: format!(
                    "queue journal at {} contains an attributes/split record before format 9 transition",
                    path.display()
                ),
            });
        }
        if format_version < HISTORY_LIFECYCLE_FORMAT_VERSION
            && matches!(
                record,
                Record::IssuesAcknowledged { .. } | Record::HistoryDismissed { .. }
            )
        {
            return Err(OpsError::Journal {
                message: format!(
                    "queue journal at {} contains a history lifecycle record before format 10 transition",
                    path.display()
                ),
            });
        }
        if format_version < RETRY_HISTORY_FORMAT_VERSION
            && matches!(
                record,
                Record::Submitted {
                    retry_of: Some(_),
                    ..
                } | Record::Retired {
                    retry_of: Some(_),
                    ..
                }
            )
        {
            return Err(OpsError::Journal {
                message: format!(
                    "queue journal at {} contains a retry link before format 11 transition",
                    path.display(),
                ),
            });
        }
        if format_version < RETRY_HISTORY_FORMAT_VERSION
            && matches!(
                record,
                Record::Submitted {
                    request: RequestRecord::TransferPairs { .. },
                    ..
                } | Record::Retired {
                    request: RequestRecord::TransferPairs { .. },
                    ..
                }
            )
        {
            return Err(OpsError::Journal {
                message: format!(
                    "queue journal at {} contains transfer pairs before format 11 transition",
                    path.display()
                ),
            });
        }
        if let Record::FailedItems {
            version,
            items,
            total,
            ..
        } = record
        {
            if format_version < RETRY_HISTORY_FORMAT_VERSION {
                return Err(OpsError::Journal {
                    message: format!(
                        "queue journal at {} contains a failed-items record before format 11 transition",
                        path.display()
                    ),
                });
            }
            if *version != FAILED_ITEMS_RECORD_VERSION
                || items.len() > FAILED_ITEMS_RECORDED_MAX
                || items.len() as u64 > *total
            {
                return Err(OpsError::Journal {
                    message: format!(
                        "queue journal at {} contains an invalid failed-items payload (version {version}, {} of {total} items)",
                        path.display(),
                        items.len()
                    ),
                });
            }
        }
        if let Record::NamedResolved { version, .. }
        | Record::Parked { version, .. }
        | Record::PendingFailure { version, .. }
        | Record::FailureResolved { version, .. }
        | Record::ScanCoverage { version, .. } = record
        {
            if *version != 1 {
                return Err(OpsError::Journal {
                    message: format!("unsupported named resolution record version {version}"),
                });
            }
        }
    }

    Ok(ReadRecords {
        records,
        format_version,
        valid_bytes,
        discarded_tail,
        needs_separator,
    })
}

/// One job's item progress while its records are replayed, keyed by item
/// index so that items completing out of order are each settled exactly.
#[derive(Default)]
struct ItemProgress {
    /// Started and not yet finished, in record order. Several entries may
    /// share an index: a resumed job re-starts its interrupted item under a
    /// fresh tag and the older entry stays listed, as it always has.
    in_flight: Vec<(usize, helm_vfs::VPath, String)>,
    /// Finished indices above the cursor.
    finished: BTreeSet<usize>,
    /// Undo effects per item index, flattened in index order at the end —
    /// the order reverse execution relies on, whatever order items finished.
    effects: BTreeMap<usize, Vec<crate::UndoEffect>>,
    /// The job holds a batch record, so a `Finished` settles only its own
    /// index (see [`Self::finish`]).
    batched: bool,
    /// Indices started and not yet finished — exactly, unlike
    /// [`Self::in_flight`], which keeps an older entry for an index a later
    /// run re-started and finished.
    in_flight_items: BTreeSet<usize>,
}

impl ItemProgress {
    fn finish(&mut self, cursor: &mut usize, index: usize, effects: Vec<crate::UndoEffect>) {
        self.in_flight_items.remove(&index);
        if let Some(at) = self.in_flight.iter().rposition(|entry| entry.0 == index) {
            self.in_flight.remove(at);
        } else if !self.batched {
            // A serially run item that journals no `Started` (a guard skip, a
            // pack member after the first) settles the most recent leftover,
            // as replay always has, so an older journal recovers unchanged.
            // Serially, a leftover can only be a stale entry from an earlier
            // interruption, discarded by the open that followed it. Once the
            // job has a batch a leftover may be a live sibling, so nothing is
            // removed.
            self.in_flight.pop();
        }
        if index >= *cursor {
            self.finished.insert(index);
            while self.finished.remove(cursor) {
                *cursor += 1;
            }
        }
        if !effects.is_empty() {
            self.effects.entry(index).or_default().extend(effects);
        }
    }

    /// The item at `index` was replaced by `count` items: keys above it move
    /// so that each still names the item it named before.
    fn expand(&mut self, index: usize, count: usize) {
        let shift = |key: usize| {
            if key > index {
                key - 1 + count
            } else {
                key
            }
        };
        for entry in &mut self.in_flight {
            entry.0 = shift(entry.0);
        }
        // Nor does the replaced item's being in flight: it was the move that
        // started, not any of the items replacing it.
        self.in_flight_items = std::mem::take(&mut self.in_flight_items)
            .into_iter()
            .filter(|&key| key != index)
            .map(shift)
            .collect();
        // The replaced item's own completion, if any, does not carry over to
        // the items that replace it: none of them has run.
        self.finished = std::mem::take(&mut self.finished)
            .into_iter()
            .filter(|&key| key != index)
            .map(shift)
            .collect();
        let mut effects: BTreeMap<usize, Vec<crate::UndoEffect>> = BTreeMap::new();
        for (key, list) in std::mem::take(&mut self.effects) {
            effects.entry(shift(key)).or_default().extend(list);
        }
        self.effects = effects;
    }
}

/// Build the queue from the records, in order.
fn fold(records: Vec<Record>) -> Recovered {
    let mut jobs: BTreeMap<u64, RecoveredJob> = BTreeMap::new();
    let mut progress: BTreeMap<u64, ItemProgress> = BTreeMap::new();
    let mut receipts: BTreeMap<(u64, u64), UndoReceipt> = BTreeMap::new();
    let mut pending_backups: BTreeMap<(u64, usize), RecoveredBackup> = BTreeMap::new();
    let mut pending_backup_cleanups: BTreeMap<(u64, usize), BackupOwnership> = BTreeMap::new();
    let mut last_id = 0;
    let mut undo = RecoveredUndo::Empty;
    let mut undo_sequence = None;
    let mut reviewed_jobs = BTreeSet::new();
    let mut dismissed_jobs = BTreeSet::new();

    for record in records {
        match record {
            Record::Version(_) => {}
            Record::FailedItems {
                job, items, total, ..
            } => {
                if let Some(entry) = jobs.get_mut(&job) {
                    entry.failed_items = Some((items, total));
                }
            }
            Record::Submitted {
                deferred_scan,
                reviewed,
                job,
                request,
                conflict,
                error,
                retry_of,
            } => {
                last_id = last_id.max(job);
                let exact = request.is_exact();
                if reviewed {
                    reviewed_jobs.insert(job);
                }
                progress.insert(job, ItemProgress::default());
                jobs.insert(
                    job,
                    RecoveredJob {
                        pending_failures: BTreeMap::new(),
                        pending_scan_paths: Vec::new(),
                        deferred_scan,
                        id: JobId::new(job),
                        request: request.to_request(),
                        conflict,
                        error,
                        retry_of,
                        items: Vec::new(),
                        cursor: 0,
                        state: JobState::Queued,
                        items_done: 0,
                        bytes_done: 0,
                        failures: 0,
                        failed_items: None,
                        skipped: 0,
                        bytes_skipped: Some(0),
                        for_the_rest: None,
                        named_once: None,
                        parked: None,
                        in_flight: Vec::new(),
                        finished_beyond_cursor: BTreeSet::new(),
                        exact,
                        undo_effects: Vec::new(),
                        undo_effect_items: Vec::new(),
                        undo_unavailable_reasons: Vec::new(),
                        reverse_items: Vec::new(),
                        retired: None,
                        finish_time: None,
                        acknowledged_issue_version: None,
                    },
                );
            }
            Record::Retired {
                job,
                request,
                conflict,
                error,
                retry_of,
                state,
                totals,
                items_done,
                bytes_done,
                failures,
                skipped,
                finished_at_unix_secs,
                acknowledged_issue_version,
            } => {
                last_id = last_id.max(job);
                // No `progress` entry: a stray checkpoint for a retired job
                // (a trailing batch item settling after `Terminal`) folds
                // into nothing, as it would for an unknown job.
                progress.remove(&job);
                jobs.insert(
                    job,
                    RecoveredJob {
                        pending_failures: BTreeMap::new(),
                        pending_scan_paths: Vec::new(),
                        deferred_scan: false,
                        id: JobId::new(job),
                        exact: request.is_exact(),
                        request: request.to_request(),
                        conflict,
                        error,
                        retry_of,
                        items: Vec::new(),
                        cursor: 0,
                        state,
                        items_done,
                        bytes_done,
                        failures,
                        failed_items: None,
                        skipped,
                        bytes_skipped: totals.bytes_skipped.or((skipped == 0).then_some(0)),
                        for_the_rest: None,
                        named_once: None,
                        parked: None,
                        in_flight: Vec::new(),
                        finished_beyond_cursor: BTreeSet::new(),
                        undo_effects: Vec::new(),
                        undo_effect_items: Vec::new(),
                        undo_unavailable_reasons: Vec::new(),
                        reverse_items: Vec::new(),
                        retired: Some(totals),
                        finish_time: finished_at_unix_secs.map(unix_secs_to_system_time),
                        acknowledged_issue_version,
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
                is_dir,
                attributes,
                split_part,
                split_manifest,
                combine,
            } => {
                if let Some(entry) = jobs.get_mut(&job) {
                    let combine_inexact = combine
                        .as_ref()
                        .is_some_and(|c| c.parts.iter().any(|p| !p.exact));
                    if !target.exact || source.as_ref().is_some_and(|s| !s.exact) || combine_inexact
                    {
                        entry.exact = false;
                    }
                    entry.items.push(rebuild(
                        action,
                        source.as_ref(),
                        &target,
                        bytes,
                        guarded,
                        is_dir,
                        attributes,
                        split_part,
                        split_manifest.as_ref(),
                        combine.as_ref(),
                    ));
                }
            }
            Record::ReverseItem { job, item, .. } => {
                if let Some(entry) = jobs.get_mut(&job) {
                    entry.reverse_items.push(item);
                }
            }
            Record::ScanCoverage { job, errors, .. } => {
                if let Some(entry) = jobs.get_mut(&job) {
                    // Both submission writers emit every Item before syncing
                    // ScanCoverage. Keep that complete original plan when the
                    // crash prefix ends here: rescanning would erase accepted
                    // Scan answers and could turn a skipped source into work.
                    entry.deferred_scan = false;
                    for (ordinal, (path, reason)) in errors.into_iter().enumerate() {
                        if !path.exact {
                            entry.exact = false;
                        }
                        if entry.error == ErrorPolicy::Ask {
                            let identity = crate::FailureIdentity::Scan { ordinal };
                            let path = path.to_vpath();
                            entry.pending_scan_paths.push(path.clone());
                            entry.pending_failures.insert(
                                identity.clone(),
                                crate::PendingFailure {
                                    decisions: None,
                                    retry_proof: crate::RetryProof::Unknown,
                                    attempt_announced_bytes: 0,
                                    retry_requested: false,
                                    identity,
                                    source: Some(path.display()),
                                    target: path.display(),
                                    reason,
                                    scan_coverage: Vec::new(),
                                    scan_coverage_total: 0,
                                    effects: Vec::new(),
                                    unavailable_reasons: Vec::new(),
                                },
                            );
                            entry.state = JobState::AwaitingDecision;
                        } else {
                            entry.failures += 1;
                        }
                    }
                }
            }
            Record::PendingFailure {
                job, mut failure, ..
            } => {
                if let Some(entry) = jobs.get_mut(&job) {
                    if failure.retry_requested
                        && !crate::engine::retry_available(&failure, &entry.items)
                    {
                        failure.retry_requested = false;
                    }
                    if let crate::FailureIdentity::Item { index, end } = failure.identity {
                        if failure.retry_proof == crate::RetryProof::ExactOverwriteRestored {
                            pending_backups.remove(&(job, index));
                        }
                        if index < entry.cursor
                            || end <= index
                            || end > entry.items.len()
                            || entry.items[index].target().display() != failure.target
                            || entry.items[index].source().map(|p| p.display()) != failure.source
                        {
                            entry.exact = false;
                        }
                        if let Some(state) = progress.get_mut(&job) {
                            state.in_flight.retain(|(at, _, _)| *at != index);
                            state.in_flight_items.remove(&index);
                            state
                                .effects
                                .entry(index)
                                .or_default()
                                .extend(failure.effects.clone());
                        }
                    }
                    entry
                        .undo_unavailable_reasons
                        .extend(failure.unavailable_reasons.clone());
                    entry
                        .pending_failures
                        .insert(failure.identity.clone(), failure);
                    if !entry.state.is_terminal() {
                        entry.state = JobState::AwaitingDecision;
                    }
                }
            }
            Record::FailureResolved {
                job,
                decision,
                identities,
                ..
            } => {
                use helm_api::FailureDecision;
                if let (Some(entry), Some(state)) = (jobs.get_mut(&job), progress.get_mut(&job)) {
                    if entry.state.is_terminal()
                        || !identities
                            .iter()
                            .any(|identity| entry.pending_failures.contains_key(identity))
                    {
                        continue;
                    }
                    for identity in identities {
                        // Consuming the exact pending identity makes a duplicate
                        // answer inert rather than counting a failed item twice.
                        let Some(mut failure) = entry.pending_failures.remove(&identity) else {
                            continue;
                        };
                        if decision == FailureDecision::Retry {
                            if crate::engine::retry_available(&failure, &entry.items) {
                                failure.retry_requested = true;
                                entry.pending_failures.insert(identity, failure);
                            } else {
                                failure.retry_requested = false;
                                entry.pending_failures.insert(identity, failure);
                            }
                        } else {
                            entry.failures += 1;
                            if let crate::FailureIdentity::Item { index, end } = identity {
                                for at in index..end {
                                    state.finish(&mut entry.cursor, at, Vec::new());
                                    entry.items_done += 1;
                                    if at > index {
                                        entry.skipped += 1;
                                    }
                                }
                                if entry.named_once == Some(index) {
                                    entry.named_once = None;
                                }
                            }
                        }
                    }
                    if decision == FailureDecision::SkipAll {
                        entry.error = ErrorPolicy::Continue;
                    }
                    entry.state = if decision == FailureDecision::Abort {
                        JobState::Cancelled
                    } else if entry
                        .pending_failures
                        .values()
                        .any(|failure| !failure.retry_requested)
                        && !entry
                            .pending_failures
                            .values()
                            .any(|failure| failure.retry_requested)
                    {
                        JobState::AwaitingDecision
                    } else {
                        JobState::Queued
                    };
                }
            }
            Record::Planned { job } => {
                if let Some(entry) = jobs.get_mut(&job) {
                    entry.deferred_scan = false;
                }
            }
            Record::Started {
                job,
                index,
                tag,
                target,
            } => {
                if let (Some(entry), Some(state)) = (jobs.get_mut(&job), progress.get_mut(&job)) {
                    if !target.exact {
                        entry.exact = false;
                    }
                    state.in_flight.push((index, target.to_vpath(), tag));
                    state.in_flight_items.insert(index);
                }
            }
            Record::StartedBatch { job, items } => {
                if let (Some(entry), Some(state)) = (jobs.get_mut(&job), progress.get_mut(&job)) {
                    state.batched = true;
                    for item in items {
                        if !item.target.exact {
                            entry.exact = false;
                        }
                        state.in_flight_items.insert(item.index);
                        state
                            .in_flight
                            .push((item.index, item.target.to_vpath(), item.tag));
                    }
                }
            }
            Record::Finished {
                job,
                index,
                outcome,
                bytes,
                effects,
                unavailable_reasons,
            } => {
                if let (Some(entry), Some(state)) = (jobs.get_mut(&job), progress.get_mut(&job)) {
                    // The item is no longer in flight: whatever it staged was
                    // either published or released by the handle's own
                    // cleanup.
                    state.finish(&mut entry.cursor, index, effects);
                    entry.pending_failures.retain(|_, failure| !matches!(failure.identity,
                        crate::FailureIdentity::Item { index: at, .. } if at == index && failure.retry_requested));
                    if entry.named_once == Some(index) {
                        entry.named_once = None;
                    }
                    entry.items_done += 1;
                    entry.bytes_done = entry.bytes_done.saturating_add(bytes);
                    entry.undo_unavailable_reasons.extend(unavailable_reasons);
                    match outcome {
                        ItemOutcome::Done => {}
                        ItemOutcome::Skipped => {
                            entry.skipped += 1;
                            entry.bytes_skipped = entry.bytes_skipped.and_then(|sum| {
                                entry
                                    .items
                                    .get(index)
                                    .and_then(|item| match item.known_bytes() {
                                        crate::WorkTotal::Known(bytes) => {
                                            Some(sum.saturating_add(bytes))
                                        }
                                        crate::WorkTotal::Unknown => None,
                                    })
                            });
                        }
                        ItemOutcome::Failed => entry.failures += 1,
                    }
                }
            }
            Record::Expanded { job, index, items } => {
                if let (Some(entry), Some(state)) = (jobs.get_mut(&job), progress.get_mut(&job)) {
                    let mut rebuilt: Vec<PlanItem> = items
                        .iter()
                        .map(|item| {
                            rebuild(
                                item.action,
                                item.source.as_ref(),
                                &item.target,
                                item.bytes,
                                item.guarded,
                                item.is_dir,
                                None,
                                None,
                                None,
                                None,
                            )
                        })
                        .collect();
                    if index < entry.items.len() {
                        if entry.named_once == Some(index) {
                            let target = entry.items[index].target().clone();
                            crate::job::apply_named_target(&mut rebuilt, 0, target);
                        }
                        state.expand(index, rebuilt.len());
                        crate::engine::shift_pending_failures(
                            &mut entry.pending_failures,
                            index,
                            rebuilt.len(),
                        );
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
                    entry.named_once = None;
                    entry.parked = None;
                    entry.state = JobState::Queued;
                    if apply_to_all {
                        entry.for_the_rest = Some(decision);
                    }
                }
            }
            Record::Parked {
                job,
                index,
                source,
                target,
                existing,
                size,
                incoming,
                observed,
                ..
            } => {
                if let Some(entry) = jobs.get_mut(&job) {
                    if !target.exact
                        || source.as_ref().is_some_and(|p| !p.exact)
                        || index < entry.cursor
                        || entry.items.get(index).is_none_or(|item| {
                            item.target() != &target.to_vpath()
                                || item.source().cloned()
                                    != source.as_ref().map(PathRecord::to_vpath)
                        })
                    {
                        entry.exact = false;
                    } else {
                        entry.parked = Some((
                            index,
                            crate::ParkedConflict {
                                source: source.map(|p| p.to_vpath().display()),
                                target: target.to_vpath().display(),
                                collision: crate::Collision {
                                    existing: existing.to_kind(),
                                    size,
                                    incoming: incoming.map(Box::new),
                                    observed: observed
                                        .or_else(|| {
                                            Some(helm_api::CollisionFacts {
                                                kind: match existing.to_kind() {
                                                    helm_vfs::FileType::File => {
                                                        helm_api::FileInformationKind::File
                                                    }
                                                    helm_vfs::FileType::Dir => {
                                                        helm_api::FileInformationKind::Directory
                                                    }
                                                    helm_vfs::FileType::Symlink { .. } => {
                                                        helm_api::FileInformationKind::Symlink
                                                    }
                                                },
                                                size: matches!(
                                                    existing.to_kind(),
                                                    helm_vfs::FileType::File
                                                )
                                                .then_some(size),
                                                modified: None,
                                            })
                                        })
                                        .map(Box::new),
                                },
                            },
                        ));
                        entry.state = JobState::AwaitingDecision;
                    }
                }
            }
            Record::NamedResolved {
                job, index, target, ..
            } => {
                if let Some(entry) = jobs.get_mut(&job) {
                    if !target.exact || index >= entry.items.len() || index < entry.cursor {
                        entry.exact = false;
                    } else {
                        crate::job::apply_named_target(&mut entry.items, index, target.to_vpath());
                        entry.named_once = Some(index);
                        entry.parked = None;
                        entry.state = JobState::Queued;
                    }
                }
            }
            Record::Terminal {
                job,
                state,
                finished_at_unix_secs,
            } => {
                if let Some(entry) = jobs.get_mut(&job) {
                    entry.state = state;
                    entry.parked = None;
                    if let Some(secs) = finished_at_unix_secs {
                        entry.finish_time = Some(unix_secs_to_system_time(secs));
                    }
                }
                if let Some(items) = progress.get_mut(&job) {
                    items.in_flight.clear();
                    items.in_flight_items.clear();
                }
            }
            Record::IssuesAcknowledged { job, version } => {
                last_id = last_id.max(job);
                if let Some(entry) = jobs.get_mut(&job) {
                    let prev = entry.acknowledged_issue_version.unwrap_or(0);
                    entry.acknowledged_issue_version = Some(prev.max(version));
                }
            }
            Record::HistoryDismissed { jobs: dismissed } => {
                for job in dismissed {
                    last_id = last_id.max(job);
                    dismissed_jobs.insert(job);
                }
            }
            Record::UndoReceipt { receipt, .. } => {
                let sequence = receipt.submission_sequence();
                let source_job = receipt.source_job_id().get();
                receipts.insert((sequence, source_job), receipt);
                if undo_sequence.is_none_or(|current| sequence >= current) {
                    undo = RecoveredUndo::Empty;
                    undo_sequence = Some(sequence);
                }
            }
            Record::UndoReady {
                source_job,
                submission_sequence,
                ..
            } => {
                if undo_sequence.is_none_or(|current| submission_sequence >= current) {
                    undo = receipts
                        .get(&(submission_sequence, source_job))
                        .cloned()
                        .map_or(RecoveredUndo::Empty, RecoveredUndo::Ready);
                    undo_sequence = Some(submission_sequence);
                }
            }
            Record::UndoUnavailable { descriptor, .. } => {
                let sequence = descriptor.submission_sequence();
                if undo_sequence.is_none_or(|current| sequence >= current) {
                    undo = RecoveredUndo::Unavailable(descriptor);
                    undo_sequence = Some(sequence);
                }
            }
            Record::UndoSpent {
                source_job,
                submission_sequence,
                ..
            } => {
                if undo_sequence.is_none_or(|current| submission_sequence >= current) {
                    let receipt = match &undo {
                        RecoveredUndo::Ready(receipt) => Some(receipt),
                        RecoveredUndo::Consuming { receipt, .. } => Some(receipt),
                        _ => None,
                    };
                    undo = receipt
                        .filter(|receipt| {
                            receipt.source_job_id().get() == source_job
                                && receipt.submission_sequence() == submission_sequence
                        })
                        .cloned()
                        .map_or(RecoveredUndo::Empty, RecoveredUndo::Spent);
                    undo_sequence = Some(submission_sequence);
                }
            }
            Record::UndoSpendPrepared {
                source_job,
                submission_sequence,
                reverse_job,
                ..
            } => {
                last_id = last_id.max(reverse_job);
                if undo_sequence.is_none_or(|current| submission_sequence >= current) {
                    undo = match &undo {
                        RecoveredUndo::Ready(receipt)
                            if receipt.source_job_id().get() == source_job
                                && receipt.submission_sequence() == submission_sequence =>
                        {
                            RecoveredUndo::Consuming {
                                receipt: receipt.clone(),
                                reverse_job: JobId::new(reverse_job),
                            }
                        }
                        _ => RecoveredUndo::Empty,
                    };
                    undo_sequence = Some(submission_sequence);
                }
            }
            Record::BackupOwned { ownership, .. } => {
                pending_backups.insert(
                    (ownership.source_job_id().get(), ownership.item_index()),
                    RecoveredBackup {
                        ownership,
                        state: BackupState::Recorded,
                    },
                );
            }
            Record::BackupStashed {
                source_job,
                item_index,
                tag,
                ..
            } => {
                if let Some(backup) = pending_backups.get_mut(&(source_job, item_index)) {
                    if backup.ownership.tag() == &tag {
                        backup.state = BackupState::Stashed;
                    }
                }
            }
            Record::BackupPublished {
                source_job,
                item_index,
                tag,
                ..
            } => {
                if let Some(backup) = pending_backups.get_mut(&(source_job, item_index)) {
                    if backup.ownership.tag() == &tag && backup.state == BackupState::Stashed {
                        backup.state = BackupState::Published;
                    }
                }
            }
            Record::BackupCleanupPending { ownership, .. } => {
                pending_backup_cleanups.insert(
                    (ownership.source_job_id().get(), ownership.item_index()),
                    ownership,
                );
            }
            Record::BackupCleanupComplete { ownership, .. } => {
                let key = (ownership.source_job_id().get(), ownership.item_index());
                if pending_backup_cleanups.get(&key) == Some(&ownership) {
                    pending_backup_cleanups.remove(&key);
                    if pending_backups
                        .get(&key)
                        .is_some_and(|backup| backup.ownership == ownership)
                    {
                        pending_backups.remove(&key);
                    }
                }
            }
        }
    }

    let mut in_flight_items = BTreeMap::new();
    for (id, entry) in &mut jobs {
        if reviewed_jobs.contains(id) && !entry.state.is_terminal() {
            entry.state = JobState::Cancelled;
        }
        if entry.request.has_exact_target() {
            for item in &mut entry.items {
                item.strict_target();
            }
        }
        let Some(state) = progress.remove(id) else {
            continue;
        };
        if !entry.deferred_scan && !state.in_flight_items.is_empty() {
            in_flight_items.insert(*id, state.in_flight_items);
        }
        let mut in_flight = state.in_flight;
        // Stable: entries sharing an index keep their record order.
        in_flight.sort_by_key(|entry| entry.0);
        entry.in_flight = in_flight
            .into_iter()
            .map(|(_, target, tag)| (target, tag))
            .collect();
        for (index, effects) in state.effects {
            entry
                .undo_effect_items
                .extend(std::iter::repeat_n(index, effects.len()));
            entry.undo_effects.extend(effects);
        }
        entry.finished_beyond_cursor = state.finished;
    }

    jobs.retain(|id, entry| !(dismissed_jobs.contains(id) && entry.state.is_terminal()));

    Recovered {
        jobs: jobs.into_values().collect(),
        last_id,
        undo,
        pending_backups: pending_backups.into_values().collect(),
        pending_backup_cleanups: pending_backup_cleanups.into_values().collect(),
        in_flight_items,
    }
}

pub(crate) fn system_time_to_unix_secs(time: std::time::SystemTime) -> Option<u64> {
    time.duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|duration| duration.as_secs())
}

fn unix_secs_to_system_time(secs: u64) -> std::time::SystemTime {
    std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs)
}

fn current_unix_secs() -> Option<u64> {
    system_time_to_unix_secs(std::time::SystemTime::now())
}

impl Record {
    /// The job a job-scoped record belongs to; `None` for version, undo and
    /// backup records, which describe the queue as a whole.
    fn job(&self) -> Option<u64> {
        match self {
            Self::Submitted { job, .. }
            | Self::Item { job, .. }
            | Self::ReverseItem { job, .. }
            | Self::Planned { job }
            | Self::Started { job, .. }
            | Self::StartedBatch { job, .. }
            | Self::Finished { job, .. }
            | Self::Expanded { job, .. }
            | Self::Resolved { job, .. }
            | Self::NamedResolved { job, .. }
            | Self::Parked { job, .. }
            | Self::ScanCoverage { job, .. }
            | Self::PendingFailure { job, .. }
            | Self::FailureResolved { job, .. }
            | Self::FailedItems { job, .. }
            | Self::Terminal { job, .. }
            | Self::Retired { job, .. }
            | Self::IssuesAcknowledged { job, .. } => Some(*job),
            Self::Version(_)
            | Self::HistoryDismissed { .. }
            | Self::UndoReceipt { .. }
            | Self::UndoReady { .. }
            | Self::UndoUnavailable { .. }
            | Self::UndoSpent { .. }
            | Self::UndoSpendPrepared { .. }
            | Self::BackupOwned { .. }
            | Self::BackupStashed { .. }
            | Self::BackupPublished { .. }
            | Self::BackupCleanupPending { .. }
            | Self::BackupCleanupComplete { .. } => None,
        }
    }
}

/// Run the same retention selection against a journal and the live job table.
/// The live table can include jobs a background compaction already pruned
/// from disk, or work whose terminal record landed before it finished in memory.
pub(crate) fn apply_history_retention(
    journal: Option<&mut Journal>,
    policy: RetentionPolicy,
    now: Option<u64>,
    jobs: &BTreeMap<u64, LiveHistoryJob>,
    dry_run: bool,
) -> std::result::Result<Vec<u64>, RetentionError> {
    let records = match &journal {
        Some(journal) => read_records(&journal.path, None)?.records,
        None => Vec::new(),
    };
    let plan = compacted(
        &records,
        policy,
        now,
        CompactionReason::Retention { jobs, dry_run },
    )
    .ok_or(RetentionError::Busy)?;
    if let Some(journal) = journal.filter(|_| !dry_run) {
        if let Some(records) = plan.records {
            journal.replace_with_compacted(&records)?;
        }
        journal.retention = policy;
    }
    Ok(plan.removed)
}

enum CompactionReason<'a> {
    Open(u64),
    Explicit,
    Retention {
        jobs: &'a BTreeMap<u64, LiveHistoryJob>,
        dry_run: bool,
    },
}

struct Compaction {
    records: Option<Vec<Record>>,
    removed: Vec<u64>,
}

/// The journal `records` describe, without what finished jobs no longer
/// need. `None` when compaction is skipped on open or while an undo is being
/// submitted (its reverse job must stay exactly as recorded).
///
/// - A job that has not finished keeps every record, verbatim and in order,
///   so it replays exactly as before — plan, checkpoints, in-flight tags.
/// - So does every job an overwrite backup still pending cleanup depends on:
///   its source job, and while any backup is pending, every undo job.
/// - The newest `policy.keep_jobs` non-dismissed, non-expired finished
///   jobs become one [`Record::Retired`] each, with any saved failure details.
/// - Older, dismissed, or age-expired finished jobs are dropped. A watermark
///   preserves the highest job id when needed so future job ids never regress.
/// - The undo slot and pending backups are re-emitted from their final
///   state: the same fold, fewer records.
fn compacted(
    records: &[Record],
    policy: RetentionPolicy,
    now_unix_secs: Option<u64>,
    reason: CompactionReason<'_>,
) -> Option<Compaction> {
    let global = fold(
        records
            .iter()
            .filter(|record| record.undo_version().is_some() || record.backup_version().is_some())
            .cloned()
            .collect(),
    );
    if matches!(global.undo, RecoveredUndo::Consuming { .. }) {
        return None;
    }

    let mut finished: BTreeMap<u64, bool> = BTreeMap::new();
    let mut finished_at: BTreeMap<u64, u64> = BTreeMap::new();
    let mut already_retired = BTreeSet::new();
    let mut ack_after_retired = BTreeSet::new();
    let mut reverse_jobs = BTreeSet::new();
    let mut dismissed = BTreeSet::new();
    let mut dismissed_record_count = 0usize;
    let mut last_dismissed_jobs: Option<&[u64]> = None;
    let mut max_seen_id = 0u64;
    // Replay starts a job afresh at each `Submitted` (a deferred job writes
    // a second one with its plan), so whatever precedes the last is dead.
    let mut last_submitted: BTreeMap<u64, usize> = BTreeMap::new();
    let mut resubmitted = BTreeSet::new();
    for (at, record) in records.iter().enumerate() {
        match record {
            Record::Submitted { job, .. } => {
                max_seen_id = max_seen_id.max(*job);
                finished.insert(*job, false);
                finished_at.remove(job);
                if last_submitted.insert(*job, at).is_some() {
                    resubmitted.insert(*job);
                }
            }
            Record::Terminal {
                job,
                finished_at_unix_secs,
                ..
            } => {
                max_seen_id = max_seen_id.max(*job);
                if let Some(done) = finished.get_mut(job) {
                    *done = true;
                }
                if let Some(ts) = finished_at_unix_secs {
                    finished_at.insert(*job, *ts);
                }
            }
            Record::FailureResolved {
                job,
                decision: helm_api::FailureDecision::Abort,
                ..
            } => {
                max_seen_id = max_seen_id.max(*job);
                if let Some(done) = finished.get_mut(job) {
                    *done = true;
                }
            }
            Record::Retired {
                job,
                finished_at_unix_secs,
                ..
            } => {
                max_seen_id = max_seen_id.max(*job);
                finished.insert(*job, true);
                already_retired.insert(*job);
                if let Some(ts) = finished_at_unix_secs {
                    finished_at.insert(*job, *ts);
                }
            }
            Record::IssuesAcknowledged { job, .. } => {
                max_seen_id = max_seen_id.max(*job);
                if already_retired.contains(job) {
                    ack_after_retired.insert(*job);
                }
            }
            Record::HistoryDismissed { jobs } => {
                dismissed_record_count += 1;
                last_dismissed_jobs = Some(jobs.as_slice());
                for job in jobs {
                    max_seen_id = max_seen_id.max(*job);
                    dismissed.insert(*job);
                }
            }
            Record::ReverseItem { job, .. } => {
                max_seen_id = max_seen_id.max(*job);
                reverse_jobs.insert(*job);
            }
            _ => {}
        }
    }

    if let CompactionReason::Retention { jobs, .. } = reason {
        for (&id, state) in jobs {
            match state {
                LiveHistoryJob::Active => {
                    finished.insert(id, false);
                }
                LiveHistoryJob::Finished(at) => {
                    if let std::collections::btree_map::Entry::Vacant(entry) = finished.entry(id) {
                        entry.insert(true);
                        if let Some(at) = at {
                            finished_at.insert(id, *at);
                        }
                    }
                }
            }
        }
    }

    let mut pinned: BTreeSet<u64> = finished
        .iter()
        .filter(|(_, done)| !**done)
        .map(|(job, _)| *job)
        .collect();
    pinned.extend(
        global
            .pending_backups
            .iter()
            .map(|backup| &backup.ownership)
            .chain(&global.pending_backup_cleanups)
            .map(|ownership| ownership.source_job_id().get()),
    );
    if !global.pending_backups.is_empty() || !global.pending_backup_cleanups.is_empty() {
        pinned.extend(&reverse_jobs);
    }

    let is_expired = |job: u64| policy.is_expired(finished_at.get(&job).copied(), now_unix_secs);

    let keep_jobs = policy.keep_jobs as usize;
    if let CompactionReason::Open(bytes) = reason {
        if bytes < COMPACT_MIN_BYTES
            && finished.values().filter(|&&done| done).count() <= keep_jobs
            && !finished.iter().any(|(&job, &done)| {
                done && (dismissed.contains(&job) || (!pinned.contains(&job) && is_expired(job)))
            })
        {
            return None;
        }
    }

    let retained: BTreeSet<u64> = finished
        .keys()
        .rev()
        .filter(|job| !pinned.contains(job) && !dismissed.contains(job) && !is_expired(**job))
        .take(keep_jobs)
        .copied()
        .collect();
    let removed: Vec<u64> = finished
        .keys()
        .filter(|job| !pinned.contains(job) && !retained.contains(job))
        .copied()
        .collect();
    if matches!(reason, CompactionReason::Retention { dry_run: true, .. }) {
        return Some(Compaction {
            records: None,
            removed: removed
                .into_iter()
                .filter(|job| !dismissed.contains(job))
                .collect(),
        });
    }

    let has_records = |job: &u64| last_submitted.contains_key(job) || already_retired.contains(job);
    let mut out_dismissed_set: BTreeSet<u64> = pinned
        .iter()
        .filter(|job| dismissed.contains(job))
        .copied()
        .collect();
    let out_max_job = pinned
        .iter()
        .chain(retained.iter())
        .filter(|job| has_records(job))
        .copied()
        .max()
        .unwrap_or(0);
    if max_seen_id > out_max_job {
        out_dismissed_set.insert(max_seen_id);
    }
    let out_dismissed: Vec<u64> = out_dismissed_set.into_iter().collect();
    let dismissed_unchanged = match (dismissed_record_count, out_dismissed.is_empty()) {
        (0, true) => true,
        (1, false) => last_dismissed_jobs == Some(out_dismissed.as_slice()),
        _ => false,
    };

    if !removed.iter().any(has_records)
        && resubmitted.is_disjoint(&pinned)
        && retained.iter().all(|job| already_retired.contains(job))
        && retained.iter().all(|job| !ack_after_retired.contains(job))
        && dismissed_unchanged
    {
        return Some(Compaction {
            records: None,
            removed,
        });
    }

    let mut out = vec![Record::Version(RETIRED_FORMAT_VERSION)];
    let mut by_job: BTreeMap<u64, Vec<Record>> = BTreeMap::new();
    for (at, record) in records.iter().enumerate() {
        let live = |job: u64| last_submitted.get(&job).is_none_or(|&first| at >= first);
        match record.job() {
            Some(job) if !live(job) => {}
            Some(job) if pinned.contains(&job) => out.push(record.clone()),
            Some(job) if retained.contains(&job) => {
                by_job.entry(job).or_default().push(record.clone());
            }
            _ => {}
        }
    }
    for records in by_job.into_values() {
        let failed_items = records
            .iter()
            .rev()
            .find(|record| matches!(record, Record::FailedItems { .. }))
            .cloned();
        if let Some(summary) = retire(records) {
            out.push(summary);
            out.extend(failed_items);
        }
    }
    if !out_dismissed.is_empty() {
        out.push(Record::HistoryDismissed {
            jobs: out_dismissed,
        });
    }

    match global.undo {
        RecoveredUndo::Empty | RecoveredUndo::Consuming { .. } => {}
        RecoveredUndo::Unavailable(descriptor) => out.push(Record::UndoUnavailable {
            version: UNDO_RECORD_VERSION,
            descriptor,
        }),
        RecoveredUndo::Ready(receipt) => out.extend(undo_ready_records(receipt)),
        RecoveredUndo::Spent(receipt) => {
            let spent = Record::UndoSpent {
                version: UNDO_RECORD_VERSION,
                source_job: receipt.source_job_id().get(),
                submission_sequence: receipt.submission_sequence(),
            };
            out.extend(undo_ready_records(receipt));
            out.push(spent);
        }
    }
    for backup in global.pending_backups {
        let (source_job, item_index, tag) = (
            backup.ownership.source_job_id().get(),
            backup.ownership.item_index(),
            backup.ownership.tag().clone(),
        );
        out.push(Record::BackupOwned {
            version: BACKUP_RECORD_VERSION,
            ownership: backup.ownership,
        });
        if matches!(backup.state, BackupState::Stashed | BackupState::Published) {
            out.push(Record::BackupStashed {
                version: BACKUP_RECORD_VERSION,
                source_job,
                item_index,
                tag: tag.clone(),
            });
        }
        if backup.state == BackupState::Published {
            out.push(Record::BackupPublished {
                version: BACKUP_RECORD_VERSION,
                source_job,
                item_index,
                tag,
            });
        }
    }
    out.extend(global.pending_backup_cleanups.into_iter().map(|ownership| {
        Record::BackupCleanupPending {
            version: BACKUP_RECORD_VERSION,
            ownership,
        }
    }));
    let mut format = out
        .iter()
        .map(Record::compacted_format)
        .max()
        .unwrap_or(RETIRED_FORMAT_VERSION);
    if format < DECISION_FORMAT_VERSION
        && records_format(records) >= DECISION_FORMAT_VERSION
        && out.iter().any(|record| {
            serde_json::to_vec(record).is_ok_and(|line| crate::native_path::encoded_overlay(&line))
        })
    {
        format = DECISION_FORMAT_VERSION;
    }
    out[0] = Record::Version(format);
    Some(Compaction {
        records: Some(out),
        removed,
    })
}

fn undo_ready_records(receipt: UndoReceipt) -> [Record; 2] {
    let ready = Record::UndoReady {
        version: UNDO_RECORD_VERSION,
        source_job: receipt.source_job_id().get(),
        submission_sequence: receipt.submission_sequence(),
    };
    [
        Record::UndoReceipt {
            version: UNDO_RECORD_VERSION,
            receipt,
        },
        ready,
    ]
}

/// One finished job's records as a single [`Record::Retired`]; a job already
/// retired keeps its summary (folding any later acknowledgement into it).
fn retire(records: Vec<Record>) -> Option<Record> {
    let latest_ack = records
        .iter()
        .filter_map(|record| match record {
            Record::IssuesAcknowledged { version, .. } => Some(*version),
            Record::Retired {
                acknowledged_issue_version,
                ..
            } => *acknowledged_issue_version,
            _ => None,
        })
        .max();
    if let Some(summary) = records
        .iter()
        .rev()
        .find(|record| matches!(record, Record::Retired { .. }))
    {
        let mut summary = summary.clone();
        if let Record::Retired {
            acknowledged_issue_version,
            ..
        } = &mut summary
        {
            *acknowledged_issue_version = latest_ack;
        }
        return Some(summary);
    }
    let request = records.iter().rev().find_map(|record| match record {
        Record::Submitted { request, .. } => Some(request.clone()),
        _ => None,
    })?;
    let job = fold(records).jobs.pop()?;
    // An unplanned job's partial items were never its plan.
    let items: &[PlanItem] = if job.deferred_scan { &[] } else { &job.items };
    let files_settled = crate::engine::count_file_items(&items[..job.cursor.min(items.len())])
        + job
            .finished_beyond_cursor
            .iter()
            .filter_map(|&index| items.get(index))
            .filter(|item| crate::engine::is_file_item(item))
            .count() as u64;
    let (request, source_count) = request.trimmed();
    Some(Record::Retired {
        job: job.id.get(),
        request,
        conflict: job.conflict,
        error: job.error,
        retry_of: job.retry_of,
        state: job.state,
        totals: RetiredTotals {
            source_count,
            items_total: if job.reverse_items.is_empty() {
                items.len() as u64
            } else {
                job.reverse_items.len() as u64
            },
            bytes_total: items
                .iter()
                .fold(0u64, |sum, item| sum.saturating_add(item.bytes())),
            files_total: crate::engine::count_file_items(items),
            files_settled,
            bytes_skipped: job.bytes_skipped,
        },
        items_done: job.items_done,
        bytes_done: job.bytes_done,
        failures: job.failures,
        skipped: job.skipped,
        finished_at_unix_secs: job.finish_time.and_then(system_time_to_unix_secs),
        acknowledged_issue_version: job.acknowledged_issue_version,
    })
}

fn compact_temp_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".compact");
    PathBuf::from(name)
}

/// A durable prefix of the journal a background compaction works from
/// ([`Journal::begin_compaction`]).
pub(crate) struct CompactionSnapshot {
    path: PathBuf,
    len: u64,
    retention: RetentionPolicy,
}

/// A written, synced compacted copy not yet in place
/// ([`Journal::finish_compaction`]).
pub(crate) struct PreparedCompaction {
    copy: File,
    len: u64,
    snapshot_len: u64,
    format: u32,
}

impl CompactionSnapshot {
    /// The slow half: read the snapshot, compact it, write the copy. Holds no
    /// lock; `Ok(None)` when there is nothing to drop.
    pub(crate) fn prepare(self) -> Result<Option<PreparedCompaction>> {
        let read = read_records(&self.path, Some(self.len))?;
        let Some(records) = compacted(
            &read.records,
            self.retention,
            current_unix_secs(),
            CompactionReason::Explicit,
        )
        .and_then(|plan| plan.records) else {
            return Ok(None);
        };
        let (copy, len) = write_compact_copy(&self.path, &records, true)?;
        Ok(Some(PreparedCompaction {
            copy,
            len,
            snapshot_len: self.len,
            format: records_format(&records),
        }))
    }
}

/// Every record appended to the journal at `path` past byte `from`.
fn read_tail(path: &Path, from: u64) -> Result<Vec<Record>> {
    use std::io::{Seek, SeekFrom};
    let mut file = File::open(path).map_err(|err| Journal::io(path, "read", &err))?;
    file.seek(SeekFrom::Start(from))
        .map_err(|err| Journal::io(path, "read", &err))?;
    let mut records = Vec::new();
    for line in BufReader::new(file).split(b'\n') {
        let line = line.map_err(|err| Journal::io(path, "read", &err))?;
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        records.push(
            serde_json::from_slice(&line).map_err(|err| OpsError::Journal {
                message: format!("cannot read a record appended during compaction: {err}"),
            })?,
        );
    }
    Ok(records)
}

/// Rename the synced copy over the journal at `path`.
fn publish_compact_copy(path: &Path) -> Result<()> {
    let temp = compact_temp_path(path);
    let published = std::fs::rename(&temp, path).and_then(|()| sync_parent(path));
    published.map_err(|err| {
        let _ = std::fs::remove_file(&temp);
        Journal::io(path, "compact", &err)
    })
}

/// Make a rename in `path`'s directory survive a crash too. Windows commits
/// a rename's metadata with the file system's own journal.
fn sync_parent(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    if let Some(dir) = path.parent() {
        File::open(dir)?.sync_all()?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

fn padded_compaction_header(format: u32) -> String {
    // Whitespace before the version number reserves room for any u32.
    format!("{{\"Version\":{format:>10}}}\n")
}

/// Write `records` to a synced copy beside `path`. Returns the append handle
/// it was written through — it follows the copy through the rename and
/// becomes the journal's — and the copy's length.
fn write_compact_copy(
    path: &Path,
    records: &[Record],
    reserve_header_width: bool,
) -> Result<(File, u64)> {
    let temp = compact_temp_path(path);
    let written = (|| -> std::io::Result<(File, u64)> {
        let _ = std::fs::remove_file(&temp);
        let file = OpenOptions::new()
            .create_new(true)
            .read(true)
            .append(true)
            .open(&temp)?;
        let mut len = 0u64;
        {
            let mut out = std::io::BufWriter::new(&file);
            for record in records {
                let line = match record {
                    Record::Version(format) if reserve_header_width => {
                        padded_compaction_header(*format).into_bytes()
                    }
                    _ => {
                        let mut line = serde_json::to_vec(record).map_err(std::io::Error::other)?;
                        line.push(b'\n');
                        line
                    }
                };
                out.write_all(&line)?;
                len += line.len() as u64;
            }
            out.flush()?;
        }
        file.sync_all()?;
        Ok((file, len))
    })();
    written.map_err(|err| {
        let _ = std::fs::remove_file(&temp);
        Journal::io(path, "compact", &err)
    })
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

#[allow(clippy::too_many_arguments)]
fn rebuild(
    action: ItemAction,
    source: Option<&PathRecord>,
    target: &PathRecord,
    bytes: u64,
    guarded: bool,
    is_dir: bool,
    attributes: Option<AttributesRecord>,
    split_part: Option<SplitPartRecord>,
    split_manifest: Option<&SplitManifestRecord>,
    combine: Option<&CombineItemRecord>,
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
        ItemAction::MoveEntry => {
            let item = PlanItem::move_entry(
                source.map_or_else(empty_path, PathRecord::to_vpath),
                target,
                bytes,
            );
            if is_dir {
                item.as_directory()
            } else {
                item
            }
        }
        ItemAction::Remove => {
            let item = PlanItem::remove(target, bytes);
            if is_dir {
                item.as_directory()
            } else {
                item
            }
        }
        ItemAction::Trash => PlanItem::trash(target),
        ItemAction::PackMember => PlanItem::pack_member(
            source.map_or_else(empty_path, PathRecord::to_vpath),
            target,
            bytes,
        ),
        ItemAction::SetAttributes => {
            let item =
                PlanItem::set_attributes(target, attributes.unwrap_or_default().to_request());
            if is_dir {
                item.as_directory()
            } else {
                item
            }
        }
        ItemAction::SplitPart => {
            let (offset, length, manifest) = match split_part {
                Some(p) => (p.offset, p.length, p.manifest),
                None => (0, bytes, crate::SplitManifestKind::None),
            };
            PlanItem::split_part(
                source.map_or_else(empty_path, PathRecord::to_vpath),
                target,
                offset,
                length,
                manifest,
            )
        }
        ItemAction::SplitManifest => {
            let (kind, source_name, expected_size, source_proof) = match split_manifest {
                Some(m) => (
                    m.kind,
                    m.source_name.clone(),
                    m.expected_size,
                    m.source_proof,
                ),
                None => (crate::SplitManifestKind::None, String::new(), 0, None),
            };
            PlanItem::split_manifest(
                source.map_or_else(empty_path, PathRecord::to_vpath),
                target,
                kind,
                source_name,
                expected_size,
                source_proof,
            )
        }
        ItemAction::CombineFiles => {
            let (parts, verify_manifest) = match combine {
                Some(c) => (
                    c.parts.iter().map(PathRecord::to_vpath).collect(),
                    c.verify_manifest,
                ),
                None => (Vec::new(), true),
            };
            PlanItem::combine_files(parts, target, verify_manifest, bytes)
        }
    };
    if guarded {
        item.guarded()
    } else {
        item
    }
}

fn records_format(records: &[Record]) -> u32 {
    records
        .iter()
        .filter_map(|r| match r {
            Record::Version(v) => Some(*v),
            _ => None,
        })
        .max()
        .unwrap_or(DEFERRED_FORMAT_VERSION)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;
    use helm_vfs::VPath;

    #[test]
    fn ux_d4_compact_intent_writes_its_parent_once_and_rejects_corrupt_leaves() {
        let parent = VPath::parse("/source/uniquely_shared_source_parent").expect("parent");
        let names: std::sync::Arc<[helm_vfs::VfsName]> = (0..2000)
            .map(|index| helm_vfs::VfsName::from(format!("file{index:05}")))
            .collect::<Vec<_>>()
            .into();
        let spec = crate::JobSpec::new(
            JobRequest::TransferChildren {
                operation: helm_api::TransferOperation::Copy,
                parent: parent.clone(),
                names: names.clone(),
                destination: VPath::parse("/out").expect("out"),
            },
            ConflictPolicy::Fail,
        );
        let encoded = Journal::prepare_submission(JobId::new(1), &spec).expect("encode");
        let text = std::str::from_utf8(&encoded.line).expect("text");
        assert_eq!(text.matches("uniquely_shared_source_parent").count(), 1);
        let legacy = RequestRecord::Copy {
            sources: names
                .iter()
                .map(|name| {
                    let mut path = parent.clone();
                    path.push(name.clone());
                    PathRecord::of(&path)
                })
                .collect(),
            destination: PathRecord::of(&VPath::parse("/out").expect("out")),
        };
        assert!(encoded.line.len() * 2 < serde_json::to_vec(&legacy).expect("legacy").len());
        let dir = tempfile::tempdir().expect("directory");
        let path = dir.path().join("queue.jsonl");
        let value: serde_json::Value = serde_json::from_slice(&encoded.line).expect("value");
        for name in ["", ".", "..", "../a", "a/b", "nul\0name"] {
            let mut invalid = value.clone();
            invalid["Submitted"]["request"]["TransferChildren"]["names"]["segments"] =
                serde_json::json!([name]);
            std::fs::write(&path, format!("{{\"Version\":7}}\n{invalid}\n")).expect("write");
            assert!(replay(&path).is_err(), "invalid leaf {name:?}");
        }
        let mut invalid = value.clone();
        invalid["Submitted"]["request"]["TransferChildren"]["operation"] =
            serde_json::json!("Delete");
        std::fs::write(&path, format!("{{\"Version\":7}}\n{invalid}\n")).expect("write");
        assert!(
            replay(&path).is_err(),
            "malformed compact records are not torn tails"
        );
        std::fs::write(&path, format!("{{\"Version\":6}}\n{}", text)).expect("write");
        assert!(
            replay(&path).is_err(),
            "compact record needs its format declaration"
        );
        std::fs::write(&path, format!("{{\"Version\":7}}\n{}", text)).expect("write");
        assert_eq!(replay(&path).expect("replay").jobs[0].request, spec.request);
    }

    #[test]
    fn ux_d4_compact_transition_survives_compaction_and_retains_history_count() {
        let dir = tempfile::tempdir().expect("directory");
        let path = dir.path().join("queue.jsonl");
        let mut journal = Journal::open(&path).expect("journal");
        let names: Vec<String> = (0..2000).map(|i| format!("{i:060}")).collect();
        let (request, items) = copy_of(&names);
        journal
            .submitted(
                JobId::new(1),
                &request,
                ConflictPolicy::Fail,
                ErrorPolicy::Continue,
                &items,
            )
            .expect("history");
        journal
            .terminal(JobId::new(1), JobState::Completed, None)
            .expect("terminal");
        let compacting = journal.begin_compaction().expect("snapshot").prepare();
        let spec = crate::JobSpec::new(
            JobRequest::TransferChildren {
                operation: helm_api::TransferOperation::Move,
                parent: VPath::parse("/source").expect("source"),
                names: names
                    .iter()
                    .map(|name| helm_vfs::VfsName::from(name.as_str()))
                    .collect::<Vec<_>>()
                    .into(),
                destination: VPath::parse("/out").expect("out"),
            },
            ConflictPolicy::Fail,
        );
        journal
            .submit_prepared(Journal::prepare_submission(JobId::new(2), &spec).expect("encode"))
            .expect("submit");
        journal.finish_compaction(compacting);
        journal
            .submit_prepared(
                Journal::prepare_submission(JobId::new(3), &spec).expect("encode after swap"),
            )
            .expect("no repeated transition");
        assert_eq!(
            replay(&path)
                .expect("valid transition")
                .jobs
                .iter()
                .find(|job| job.id == JobId::new(2))
                .expect("job")
                .request,
            spec.request
        );
        journal
            .terminal(JobId::new(2), JobState::Cancelled, None)
            .expect("cancel");
        assert!(journal.compact().expect("compact"));
        let replay = replay(&path).expect("retired");
        let job = replay
            .jobs
            .iter()
            .find(|job| job.id == JobId::new(2))
            .expect("job");
        assert_eq!(job.retired.expect("totals").source_count, 2000);
        assert!(
            matches!(&job.request, JobRequest::TransferChildren { names, .. } if names.len() == 1)
        );
    }

    #[test]
    fn ux_d5_compact_record_preserves_escaped_unicode_values() {
        for operation in [
            helm_api::TransferOperation::Copy,
            helm_api::TransferOperation::Move,
        ] {
            for parent in ["/", "/src/deep", "/quote\"/snow雪"] {
                for error in [ErrorPolicy::Ask, ErrorPolicy::Continue] {
                    let spec = crate::JobSpec::new(
                        JobRequest::TransferChildren {
                            operation,
                            parent: VPath::parse(parent).expect("parent"),
                            names: ["plain", "quote\"tab\t", "back\\slash", "雪😀"]
                                .into_iter()
                                .map(helm_vfs::VfsName::from)
                                .collect::<Vec<_>>()
                                .into(),
                            destination: VPath::parse("/target/quote\"").expect("destination"),
                        },
                        ConflictPolicy::Fail,
                    )
                    .with_error_policy(error);
                    let expected = serde_json::to_vec(&Record::Submitted {
                        deferred_scan: true,
                        reviewed: false,
                        job: 17,
                        request: RequestRecord::of(&spec.request),
                        conflict: spec.conflict_policy,
                        error,
                        retry_of: None,
                    })
                    .expect("existing format");
                    let mut actual =
                        Journal::prepare_submission(JobId::new(17), &spec).expect("encode");
                    assert_eq!(actual.required_format, 7);
                    actual.line.pop();
                    assert_eq!(actual.line, expected, "{operation:?} {parent} {error:?}");
                }
            }
        }
    }

    #[test]
    fn ux_d5_compact_children_round_trip_exact_native_names() {
        #[cfg(windows)]
        let raw = {
            use std::os::windows::ffi::OsStringExt;
            std::ffi::OsString::from_wide(&[b'a' as u16, 0xd800])
        };
        #[cfg(unix)]
        let raw = {
            use std::os::unix::ffi::OsStringExt;
            std::ffi::OsString::from_vec(vec![b'a', 0xff])
        };
        for operation in [
            helm_api::TransferOperation::Copy,
            helm_api::TransferOperation::Move,
        ] {
            for raw_location in 0..3 {
                let mut parent = VPath::parse("/src/deep").expect("parent");
                let mut names = vec![helm_vfs::VfsName::from("ordinary")];
                let mut destination = VPath::parse("/out").expect("destination");
                match raw_location {
                    0 => names.push(helm_vfs::VfsName::from(raw.clone())),
                    1 => parent.push(helm_vfs::VfsName::from(raw.clone())),
                    _ => destination.push(helm_vfs::VfsName::from(raw.clone())),
                }
                let spec = crate::JobSpec::new(
                    JobRequest::TransferChildren {
                        operation,
                        parent,
                        names: names.into(),
                        destination,
                    },
                    ConflictPolicy::Ask,
                )
                .with_error_policy(ErrorPolicy::Continue);
                let mut expected = serde_json::to_vec(&Record::Submitted {
                    deferred_scan: true,
                    reviewed: false,
                    job: 17,
                    request: RequestRecord::of(&spec.request),
                    conflict: spec.conflict_policy,
                    error: spec.error_policy,
                    retry_of: None,
                })
                .expect("ordinary format");
                expected.push(b'\n');
                let actual =
                    Journal::prepare_submission(JobId::new(17), &spec).expect("borrowed encoding");
                assert_eq!(actual.line, expected);
                assert_eq!(actual.required_format, CHILDREN_FORMAT_VERSION);
                let record: Record = serde_json::from_slice(&actual.line).expect("record");
                let Record::Submitted { request, .. } = record else {
                    panic!("submission");
                };
                assert_eq!(request.to_request(), spec.request);
            }
        }
    }

    fn copy_of(names: &[String]) -> (JobRequest, Vec<PlanItem>) {
        let path = |p: &str| VPath::parse(p).expect("path");
        let sources: Vec<VPath> = names.iter().map(|n| path(&format!("/src/{n}"))).collect();
        let items = names
            .iter()
            .map(|n| PlanItem::copy_file(path(&format!("/src/{n}")), path(&format!("/dst/{n}")), 1))
            .collect();
        (
            JobRequest::Copy {
                sources,
                destination: path("/dst"),
            },
            items,
        )
    }

    #[test]
    fn decision_format_transition_appended_during_compaction_is_preserved() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("queue.jsonl");
        let mut journal = Journal::open(&path).expect("open");
        let names: Vec<String> = (0..2_000).map(|i| format!("{:0>60}", i)).collect();
        let (request, items) = copy_of(&names);
        journal
            .submitted(
                JobId::new(1),
                &request,
                ConflictPolicy::Fail,
                ErrorPolicy::Continue,
                &items,
            )
            .expect("history");
        journal
            .terminal(JobId::new(1), JobState::Completed, None)
            .expect("terminal");
        let prepared = journal.begin_compaction().expect("snapshot").prepare();
        let (request, items) = copy_of(&["a".to_owned()]);
        let id = JobId::new(2);
        journal
            .submitted(
                id,
                &request,
                ConflictPolicy::Ask,
                ErrorPolicy::Continue,
                &items,
            )
            .expect("submit");
        journal
            .parked(
                id,
                0,
                &items[0],
                &crate::Collision {
                    existing: helm_vfs::FileType::File,
                    size: 17,
                    incoming: None,
                    observed: None,
                },
            )
            .expect("park");
        let chosen = VPath::parse("/dst/chosen").expect("chosen");
        journal.resolved_named(id, 0, &chosen).expect("answer");
        journal.finish_compaction(prepared);
        let mut renamed = items;
        crate::job::apply_named_target(&mut renamed, 0, chosen.clone());
        journal
            .parked(
                id,
                0,
                &renamed[0],
                &crate::Collision {
                    existing: helm_vfs::FileType::Dir,
                    size: 29,
                    incoming: None,
                    observed: None,
                },
            )
            .expect("repark after swap");
        let read = read_records(&path, None).expect("valid compacted journal");
        assert!(matches!(
            read.records.first(),
            Some(Record::Version(DECISION_FORMAT_VERSION))
        ));
        assert_eq!(
            read.records
                .iter()
                .filter(|record| matches!(record, Record::Version(_)))
                .count(),
            1
        );
        let replay = fold(read.records);
        let job = replay.jobs.iter().find(|j| j.id == id).expect("job");
        assert_eq!(job.items[0].target(), &chosen);
        assert_eq!(job.parked.as_ref().expect("park").1.collision.size, 29);
        assert_eq!(
            job.parked.as_ref().expect("park").1.collision.existing,
            helm_vfs::FileType::Dir
        );
    }

    /// A background compaction works from a snapshot while the queue keeps
    /// journaling; whatever lands meanwhile must survive the swap.
    #[test]
    fn records_appended_during_a_background_compaction_are_kept() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("queue.jsonl");
        let mut journal = Journal::open(&path).expect("open");
        let names: Vec<String> = (0..2_000).map(|i| format!("{:0>60}", i)).collect();
        let (request, items) = copy_of(&names);
        let old = JobId::new(1);
        journal
            .submitted(
                old,
                &request,
                ConflictPolicy::Fail,
                ErrorPolicy::Continue,
                &items,
            )
            .expect("submit");
        journal
            .terminal(old, JobState::Completed, None)
            .expect("terminal");
        assert!(journal.file.metadata().expect("meta").len() >= COMPACT_MIN_BYTES);

        let snapshot = journal.begin_compaction().expect("due");
        assert!(journal.begin_compaction().is_none(), "one at a time");
        let prepared = snapshot.prepare();

        // Meanwhile a new job arrives and a batch declares format 4.
        let (request, items) = copy_of(&names[..2]);
        let new = JobId::new(2);
        journal
            .submitted(
                new,
                &request,
                ConflictPolicy::Fail,
                ErrorPolicy::Continue,
                &items,
            )
            .expect("submit during compaction");
        let target = VPath::parse("/dst/x").expect("path");
        journal
            .starting_batch(new, &[(0, "j2-i0", &target)])
            .expect("batch");

        journal.finish_compaction(prepared);
        journal
            .finished(new, 0, ItemOutcome::Done, 1, &[], &[])
            .expect("after swap");
        journal.sync().expect("sync");
        assert!(journal.file.metadata().expect("meta").len() < COMPACT_MIN_BYTES);

        let recovered = replay(&path).expect("replay");
        let old_job = recovered
            .jobs
            .iter()
            .find(|job| job.id == old)
            .expect("old job");
        assert!(old_job.retired.is_some(), "the finished job was retired");
        let new_job = recovered
            .jobs
            .iter()
            .find(|job| job.id == new)
            .expect("new job");
        assert_eq!((new_job.items.len(), new_job.items_done), (2, 1));
    }
}

#[cfg(test)]
mod phase3_plan_write_tests {
    use super::*;
    use helm_testkit::FakeVfs;

    #[test]
    fn phase3_plan_writes_are_bounded_by_bytes_not_file_count() {
        let mut builder = FakeVfs::builder().dir("/src").dir("/dst");
        let mut sources = Vec::new();
        for index in 0..500 {
            let source = format!("/src/{index:03}");
            builder = builder.file_with_content(&source, vec![1; 500]);
            sources.push(helm_vfs::VPath::parse(&source).expect("source"));
        }
        let request = JobRequest::Copy {
            sources,
            destination: helm_vfs::VPath::parse("/dst").expect("destination"),
        };
        let plan = crate::scan(
            &builder.build(),
            &crate::JobSpec::new(request.clone(), ConflictPolicy::Fail),
        )
        .expect("scan");
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("queue.jsonl");
        let mut journal = Journal::open(&path).expect("journal");
        let before = journal.writes;
        journal
            .submitted(
                JobId::new(1),
                &request,
                ConflictPolicy::Fail,
                ErrorPolicy::Continue,
                plan.items(),
            )
            .expect("durable plan");
        assert!(
            journal.writes - before < 20,
            "500 files must not require 500 journal writes: {}",
            journal.writes - before
        );
        let recovered = replay(&path).expect("replay after return");
        assert_eq!(recovered.jobs[0].items.len(), 500);
        assert!(!recovered.jobs[0].deferred_scan);
    }
    #[test]
    fn a_restarted_reviewed_job_cannot_publish_with_discarded_live_evidence() {
        let dir = tempfile::tempdir().expect("queue directory");
        let path = dir.path().join("queue.jsonl");
        let target = helm_vfs::VPath::parse("/fixture/approved").expect("target");
        let request = crate::JobSpec::new(
            crate::JobRequest::Mkdir {
                path: target.clone(),
            },
            ConflictPolicy::Fail,
        );
        let job = JobId::new(1);
        let mut journal = Journal::open(&path).expect("journal");
        journal
            .submitted_reviewed(job, &request, &[PlanItem::create_dir(target)])
            .expect("reviewed submission");
        let pending = replay(&path).expect("pending replay");
        assert_eq!(pending.jobs[0].state, JobState::Cancelled);
        journal
            .terminal(job, JobState::Completed, None)
            .expect("completed checkpoint");
        let complete = replay(&path).expect("completed replay");
        assert_eq!(complete.jobs[0].state, JobState::Completed);
    }

    #[test]
    fn background_compaction_header_includes_retry_appended_after_snapshot() {
        let dir = tempfile::tempdir().expect("directory");
        let path = dir.path().join("queue.jsonl");
        let mut journal = Journal::open(&path).expect("journal");
        let spec = crate::JobSpec::new(
            JobRequest::CreateFile {
                path: helm_vfs::VPath::parse("/original").expect("path"),
            },
            ConflictPolicy::Fail,
        );
        let original = JobId::new(1);
        journal
            .submitted_with_scan_errors(original, &spec, &[], &[])
            .expect("submit");
        journal
            .terminal(original, JobState::Completed, None)
            .expect("terminal");
        journal
            .declare_format(RETRY_HISTORY_FORMAT_VERSION)
            .expect("earlier transition");
        journal.sync().expect("sync");
        let snapshot = CompactionSnapshot {
            path: path.clone(),
            len: journal.file.metadata().expect("metadata").len(),
            retention: journal.retention,
        };
        let prepared = snapshot
            .prepare()
            .expect("prepare")
            .expect("compacted copy");
        assert_eq!(prepared.format, RETIRED_FORMAT_VERSION);

        let retry = JobId::new(2);
        let mut retry_spec = spec;
        retry_spec.retry_of = Some(original);
        journal
            .submitted_with_scan_errors(retry, &retry_spec, &[], &[])
            .expect("retry");
        journal.finish_compaction(Ok(Some(prepared)));

        let read = read_records(&path, None).expect("read compacted journal");
        assert!(matches!(
            read.records.first(),
            Some(Record::Version(RETRY_HISTORY_FORMAT_VERSION))
        ));
        assert!(read
            .records
            .iter()
            .any(|record| matches!(record, Record::Retired { job, .. } if *job == original.get())));
        let recovered = fold(read.records);
        assert!(recovered
            .jobs
            .iter()
            .any(|job| job.id == retry && job.retry_of == Some(original)));
    }

    #[test]
    fn format_10_reader_refuses_transfer_pairs_submission() {
        let dir = tempfile::tempdir().expect("directory");
        let path = dir.path().join("queue.jsonl");
        let mut journal = Journal::open(&path).expect("journal");
        journal.history_dismissed(&[1]).expect("write format 10");
        let request = JobRequest::TransferPairs {
            op: helm_api::TransferOperation::Move,
            pairs: vec![(
                helm_vfs::VPath::parse("/source").expect("source"),
                helm_vfs::VPath::parse("/target").expect("target"),
            )],
        };
        let spec = crate::JobSpec::new(request.clone(), ConflictPolicy::Fail);
        let id = JobId::new(2);
        let prepared = Journal::prepare_submission(id, &spec).expect("encode submission");
        journal
            .submit_prepared(prepared)
            .expect("deferred submission");
        let error = read_records_up_to(&path, None, HISTORY_LIFECYCLE_FORMAT_VERSION)
            .err()
            .expect("format 10 refuses format 11");
        assert!(error.to_string().contains("10 -> 11"), "{error}");
        let recovered = fold(read_records(&path, None).expect("current format").records);
        assert_eq!(recovered.jobs[0].request, request);
        assert!(recovered.jobs[0].deferred_scan);
    }

    #[test]
    fn a_reader_pinned_to_format_10_refuses_the_written_format_11_transition() {
        let dir = tempfile::tempdir().expect("directory");
        let path = dir.path().join("queue.jsonl");
        let mut journal = Journal::open(&path).expect("journal");
        journal.history_dismissed(&[1]).expect("write format 10");
        let earlier = read_records_up_to(&path, None, HISTORY_LIFECYCLE_FORMAT_VERSION)
            .expect("format 10 accepts its own records");
        let job = JobId::new(2);
        let target = helm_vfs::VPath::parse("/failed").expect("target");
        let items = vec![FailedItemRecord::new(None, Some(&target), "failed".into())];
        let total = items.len() as u64;
        journal
            .failed_items(job, items, total)
            .expect("write format 11");
        journal
            .terminal(job, JobState::Failed, None)
            .expect("terminal");

        assert_eq!(earlier.format_version, HISTORY_LIFECYCLE_FORMAT_VERSION);
        let error = read_records_up_to(&path, None, HISTORY_LIFECYCLE_FORMAT_VERSION)
            .err()
            .expect("format 10 refuses format 11");
        assert!(error.to_string().contains("10 -> 11"), "{error}");
        let current = read_records(&path, None).expect("current reader");
        assert!(current.records.iter().any(|record| matches!(
            record,
            Record::FailedItems { job: id, items, total: actual, .. }
                if *id == job.get() && items.len() as u64 == total && *actual == total
        )));
    }
}
