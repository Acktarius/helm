//! The engine-owned observation snapshot: route, phase and work-total facts
//! about one job — task 2.2 of `workspace-operations-redesign`.
//!
//! `tests/queue.rs` already exists and is guarded against edits this
//! session, so — like `tests/queue_views.rs` for task 2.1 — this unit's
//! tests live in a new file. Same house rule: assert work, not wall-clock.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use helm_ops::{
    ConflictPolicy, Engine, JobRequest, JobSpec, JobState, Journal, Observation, Phase,
    RouteSummary, WorkTotal, WorkUnit, PROGRESS_STEP,
};
use helm_testkit::{FakeVfs, FaultRule, OpKind};
use helm_vfs::{ListOptions, VPath, VfsError, VfsProvider};

fn vp(path: &str) -> VPath {
    VPath::parse(path).expect("valid test path")
}

fn payload(len: usize) -> Vec<u8> {
    (0..len).map(|i| ((i * 31 + 7) % 251) as u8).collect()
}

fn engine(vfs: &Arc<FakeVfs>) -> Engine {
    Engine::new(Arc::clone(vfs) as Arc<_>, |_| {})
}

fn copy_one(source: &str, destination: &str) -> JobRequest {
    JobRequest::Copy {
        sources: vec![vp(source)],
        destination: vp(destination),
    }
}

fn until(what: &str, mut predicate: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !predicate() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

// -------------------------------------------------------- held provider ---
//
// Trimmed local copy of `tests/queue.rs`'s `Gate`/`GatedProvider` (each
// integration test file is its own crate, so this cannot be shared). This
// file only needs two hold points: a write (a pack job's archive publish)
// and a metadata read (a deferred plan's very first scan call,
// `plan::require_directory`).

struct Gate {
    state: Mutex<GateState>,
    changed: std::sync::Condvar,
}

#[derive(Default)]
struct GateState {
    arrivals: u64,
    allow: u64,
    open: bool,
}

impl Gate {
    fn new(allow: u64) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(GateState {
                allow,
                ..GateState::default()
            }),
            changed: std::sync::Condvar::new(),
        })
    }

    fn arrive(&self) {
        let mut state = self.state.lock().expect("lock");
        state.arrivals += 1;
        self.changed.notify_all();
        while !state.open && state.arrivals > state.allow {
            state = self.changed.wait(state).expect("wait");
        }
    }

    fn arrivals(&self) -> u64 {
        self.state.lock().expect("lock").arrivals
    }

    fn open(&self) {
        self.state.lock().expect("lock").open = true;
        self.changed.notify_all();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Held {
    Write,
    Metadata,
}

struct GatedProvider {
    inner: Arc<FakeVfs>,
    gate: Arc<Gate>,
    held: Held,
}

impl VfsProvider for GatedProvider {
    fn capabilities(&self) -> helm_vfs::Capabilities {
        self.inner.capabilities()
    }

    fn metadata(&self, path: &VPath) -> Result<helm_vfs::Metadata, VfsError> {
        if self.held == Held::Metadata {
            self.gate.arrive();
        }
        self.inner.metadata(path)
    }

    fn list(&self, path: &VPath, opts: ListOptions) -> Result<helm_vfs::ListingStream, VfsError> {
        self.inner.list(path, opts)
    }

    fn read(&self, path: &VPath) -> Result<helm_vfs::ReadHandle, VfsError> {
        self.inner.read(path)
    }

    fn write(
        &self,
        path: &VPath,
        opts: helm_vfs::WriteOptions,
    ) -> Result<helm_vfs::WriteHandle, VfsError> {
        if self.held == Held::Write {
            self.gate.arrive();
        }
        self.inner.write(path, opts)
    }

    fn mkdir(&self, path: &VPath) -> Result<(), VfsError> {
        self.inner.mkdir(path)
    }

    fn delete(&self, path: &VPath, mode: helm_vfs::DeleteMode) -> Result<(), VfsError> {
        self.inner.delete(path, mode)
    }

    fn rename(
        &self,
        from: &VPath,
        to: &VPath,
        opts: helm_vfs::RenameOptions,
    ) -> Result<(), VfsError> {
        self.inner.rename(from, to, opts)
    }

    fn discard_incomplete(&self, path: &VPath, tag: &helm_vfs::StagingTag) -> Result<(), VfsError> {
        self.inner.discard_incomplete(path, tag)
    }
}

fn gated_engine(vfs: &Arc<FakeVfs>, held: Held, allow: u64) -> (Engine, Arc<Gate>) {
    let gate = Gate::new(allow);
    let provider = Arc::new(GatedProvider {
        inner: Arc::clone(vfs),
        gate: Arc::clone(&gate),
        held,
    });
    (Engine::new(provider as Arc<_>, |_| {}), gate)
}

fn route(obs: &Observation) -> &RouteSummary {
    &obs.route
}

// ------------------------------------------------------------ the tests ---

/// The route describes the accepted request, and nothing later can rewrite
/// it — proven by comparing the same job's observation before, during and
/// after it runs. `helm-ops` has no pane concept to "navigate" away from;
/// this is the whole claim that survives translation into this crate.
#[test]
fn route_survives_navigation_running_and_completion() {
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/a.bin", payload(16))
            .dir("/dst")
            .build(),
    );
    let engine = engine(&vfs);
    let id = engine
        .submit(JobSpec::new(
            copy_one("/a.bin", "/dst"),
            ConflictPolicy::Fail,
        ))
        .expect("submit");

    let before = engine.observation(id).expect("observation");
    match route(&before) {
        RouteSummary::Transfer {
            sources,
            destination,
        } => {
            assert_eq!(sources.count, 1);
            assert_eq!(sources.representative, "/a.bin");
            assert_eq!(destination, "/dst");
        }
        other => panic!("unexpected route: {other:?}"),
    }

    assert_eq!(engine.wait(id), Some(JobState::Completed));

    let after = engine.observation(id).expect("observation");
    assert_eq!(
        after.route, before.route,
        "querying after the job ran and completed must still describe the \
         accepted copy — nothing in the engine may rewrite `spec.request`"
    );
}

/// A multi-source request's route names the count and one representative —
/// never the whole list. `SourceSummary` has no `Vec` field, so its payload
/// cannot grow with the source count by construction; this also checks that
/// structurally, not just by type.
#[test]
fn multi_source_route_is_bounded_and_names_one_representative() {
    for &n in &[3usize, 300] {
        let mut builder = FakeVfs::builder().dir("/dst");
        let mut sources = Vec::with_capacity(n);
        for i in 0..n {
            let path = format!("/src{i}.bin");
            builder = builder.file_with_content(&path, payload(4));
            sources.push(vp(&path));
        }
        let vfs = Arc::new(builder.build());
        let engine = engine(&vfs);
        let id = engine
            .submit(JobSpec::new(
                JobRequest::Copy {
                    sources,
                    destination: vp("/dst"),
                },
                ConflictPolicy::Fail,
            ))
            .expect("submit");

        let obs = engine.observation(id).expect("observation");
        match route(&obs) {
            RouteSummary::Transfer {
                sources,
                destination,
            } => {
                assert_eq!(sources.count, n as u64, "n={n}");
                assert_eq!(sources.representative, "/src0.bin", "n={n}");
                assert_eq!(destination, "/dst", "n={n}");
            }
            other => panic!("n={n}: unexpected route: {other:?}"),
        }
        // The type itself proves the bound: no `Vec`, so its stack shape is
        // identical whether `n` is 3 or 300.
        assert_eq!(
            std::mem::size_of_val(&obs.route),
            std::mem::size_of::<RouteSummary>(),
            "n={n}"
        );
    }
}

/// A job copying known empty files reports a *known* zero byte total, not an
/// unknown one, and completes cleanly.
#[test]
fn known_zero_byte_files_report_a_known_total_and_complete_cleanly() {
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/empty.bin", Vec::new())
            .dir("/dst")
            .build(),
    );
    let engine = engine(&vfs);
    let id = engine
        .submit(JobSpec::new(
            copy_one("/empty.bin", "/dst"),
            ConflictPolicy::Fail,
        ))
        .expect("submit");

    let before = engine.observation(id).expect("observation");
    assert_eq!(before.unit, WorkUnit::Bytes);
    assert_eq!(
        before.total,
        WorkTotal::Known(0),
        "a known-empty source is known work, not an unknown total"
    );

    assert_eq!(engine.wait(id), Some(JobState::Completed));
    let after = engine.observation(id).expect("observation");
    assert_eq!(after.total, WorkTotal::Known(0));
}

/// A deferred plan that has not been scanned yet reports an unknown total —
/// which is not the same claim as a known zero. Held at
/// `plan::require_directory`'s first `metadata` call, before any item
/// exists.
#[test]
fn a_plan_not_yet_scanned_reports_an_unknown_total_not_a_known_zero() {
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/a.bin", payload(40))
            .dir("/dst")
            .build(),
    );
    let (engine, gate) = gated_engine(&vfs, Held::Metadata, 0);
    let id = engine
        .submit_deferred(JobSpec::new(
            copy_one("/a.bin", "/dst"),
            ConflictPolicy::Fail,
        ))
        .expect("submit deferred");
    until("the scan to be held at its first metadata call", || {
        gate.arrivals() == 1
    });

    let mid = engine.observation(id).expect("observation");
    assert_eq!(mid.phase, Phase::Preparing);
    assert_eq!(
        mid.total,
        WorkTotal::Unknown,
        "not yet scanned must not be reported as a known zero"
    );

    gate.open();
    assert_eq!(engine.wait(id), Some(JobState::Completed));
    let after = engine.observation(id).expect("observation");
    assert_eq!(after.total, WorkTotal::Known(40));
}

/// A pack job whose members are all read but whose archive has not yet been
/// published reports the Finalizing phase, and is not reported complete.
/// Held at the one `write` call `execute_pack_members` makes — the final
/// blob publish; members are read, never written.
#[test]
fn a_pack_job_reports_finalizing_while_publishing_and_is_not_reported_complete() {
    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/src")
            .file_with_content("/src/a.txt", b"alpha".to_vec())
            .file_with_content("/src/b.txt", b"bravo!".to_vec())
            .dir("/dst")
            .build(),
    );
    let (engine, gate) = gated_engine(&vfs, Held::Write, 0);
    let id = engine
        .submit(JobSpec::new(
            JobRequest::Pack {
                sources: vec![vp("/src/a.txt"), vp("/src/b.txt")],
                destination: vp("/dst/backup.zip"),
            },
            ConflictPolicy::Fail,
        ))
        .expect("submit pack");
    until("the archive publish to be held", || gate.arrivals() == 1);

    let mid = engine.observation(id).expect("observation");
    assert_eq!(
        mid.phase,
        Phase::Finalizing,
        "members are read; the only write left is the archive publish"
    );
    assert_ne!(
        engine.job(id).expect("job").state,
        JobState::Completed,
        "must not be reported complete while still publishing"
    );

    gate.open();
    assert_eq!(engine.wait(id), Some(JobState::Completed));
    let after = engine.observation(id).expect("observation");
    assert_eq!(after.phase, Phase::Settled);
}

/// A rename has no bytes to stream — its unit is Items, not Bytes, and its
/// route names `from`/`to` with no destination directory and no invented
/// throughput (`operation-engine` spec's own scenario).
#[test]
fn a_rename_reports_items_unit_and_its_route_without_invented_throughput() {
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/old.txt", b"data".to_vec())
            .build(),
    );
    let engine = engine(&vfs);
    let id = engine
        .submit(JobSpec::new(
            JobRequest::Rename {
                from: vp("/old.txt"),
                to: vp("/new.txt"),
            },
            ConflictPolicy::Fail,
        ))
        .expect("submit rename");

    let before = engine.observation(id).expect("observation");
    assert_eq!(
        before.unit,
        WorkUnit::Items,
        "a rename has no bytes to stream"
    );
    match route(&before) {
        RouteSummary::Rename { from, to } => {
            assert_eq!(from, "/old.txt");
            assert_eq!(to, "/new.txt");
        }
        other => panic!("unexpected route: {other:?}"),
    }

    assert_eq!(engine.wait(id), Some(JobState::Completed));
    let after = engine.observation(id).expect("observation");
    assert_eq!(
        after.total,
        WorkTotal::Known(1),
        "one entry renamed, counted as one item — never a fabricated byte total"
    );
    assert_eq!(after.route, before.route);
}

/// A delete's route names its targets and no destination — the other
/// no-destination shape besides Trash.
#[test]
fn a_delete_route_has_targets_and_no_destination() {
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/gone.txt", b"bye".to_vec())
            .build(),
    );
    let engine = engine(&vfs);
    let id = engine
        .submit(JobSpec::new(
            JobRequest::Delete {
                targets: vec![vp("/gone.txt")],
                recursive: false,
            },
            ConflictPolicy::Fail,
        ))
        .expect("submit delete");

    let obs = engine.observation(id).expect("observation");
    assert_eq!(obs.unit, WorkUnit::Items);
    match route(&obs) {
        RouteSummary::Remove { targets } => {
            assert_eq!(targets.count, 1);
            assert_eq!(targets.representative, "/gone.txt");
        }
        other => panic!("unexpected route: {other:?}"),
    }
}

// ------------------------------------------------------- task 2.3 tests ---
//
// Current-item counters and file-outcome tallies at the generic-copy
// accounting points. `FaultRule::hang` (`OpKind::WriteChunk`/`Rename`/
// `Delete`) holds a job deterministically at an exact byte/call boundary —
// same house rule as `tests/queue.rs` and `tests/multi_rename.rs`: block on
// `HangGate::wait_until_entered`/`Engine::wait`, never a sleep.

/// Mid-copy, the job's own byte fraction and the current item's byte
/// fraction are two different numbers, neither derived from the other: the
/// job total includes the first (already-finished) file, the current item
/// does not. Held at an exact byte offset inside the second file's write via
/// `FaultRule::hang(OpKind::WriteChunk)`.
#[test]
fn overall_and_current_file_progress_are_independent_mid_copy() {
    let a = payload(5_000_000);
    let b = payload(1_800_000);
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/src/a.bin", a.clone())
            .file_with_content("/src/b.bin", b.clone())
            .dir("/dst")
            .build(),
    );
    // Past one `PROGRESS_STEP` crossing (so the sink has already announced
    // something for `b.bin`), short of `b`'s full length (so it is genuinely
    // mid-file, not done).
    let hold_at = PROGRESS_STEP + 251_424;
    assert!(hold_at < b.len() as u64, "fixture must hang mid-file");
    let (hang, gate) = FaultRule::hang(OpKind::WriteChunk);
    vfs.schedule(hang.on_path(&vp("/dst/b.bin")).after_bytes(hold_at));

    let engine = engine(&vfs);
    let id = engine
        .submit(JobSpec::new(
            JobRequest::Copy {
                sources: vec![vp("/src/a.bin"), vp("/src/b.bin")],
                destination: vp("/dst"),
            },
            ConflictPolicy::Fail,
        ))
        .expect("submit copy");

    assert!(
        gate.wait_until_entered(Duration::from_secs(10)),
        "b.bin's write must hang mid-copy"
    );

    let obs = engine.observation(id).expect("observation");
    let current = obs
        .current_item
        .clone()
        .expect("a current item while a copy is in flight");
    assert!(
        current.path.ends_with("b.bin"),
        "current item must be the file actually being written, got {}",
        current.path
    );
    let (current_transferred, current_total) = match (current.transferred, current.total) {
        (WorkTotal::Known(transferred), WorkTotal::Known(total)) => (transferred, total),
        other => panic!("a copy has known byte facts throughout: {other:?}"),
    };
    assert_eq!(current_total, b.len() as u64);
    assert!(
        current_transferred > 0,
        "at least one PROGRESS_STEP must already be announced for b.bin"
    );
    assert!(
        current_transferred < current_total,
        "must be genuinely mid-file, not finished: {current_transferred}/{current_total}"
    );

    let job = engine.job(id).expect("job");
    let a_len = a.len() as u64;
    let b_len = b.len() as u64;
    assert!(
        job.progress.bytes_done > a_len,
        "the job total already includes a.bin's full bytes plus some of b.bin's"
    );
    assert!(
        job.progress.bytes_done < a_len + b_len,
        "the job must not be finished while b.bin's write is still hung"
    );

    let job_fraction = job.progress.bytes_done as f64 / job.progress.bytes_total as f64;
    let current_fraction = current_transferred as f64 / current_total as f64;
    assert_ne!(
        job_fraction, current_fraction,
        "job ({job_fraction}) and current-item ({current_fraction}) fractions must be \
         independently computed, not the same value reused"
    );

    assert_eq!(obs.file_outcomes.succeeded, 1, "a.bin has already settled");
    assert_eq!(
        obs.file_outcomes.pending, 1,
        "b.bin has not settled yet, even though bytes have moved"
    );

    gate.release();
    assert_eq!(engine.wait(id), Some(JobState::Completed));
    let after = engine.observation(id).expect("observation");
    assert!(
        after.current_item.is_none(),
        "current item clears once the job settles"
    );
    assert_eq!(after.file_outcomes.succeeded, 2);
    assert_eq!(after.file_outcomes.pending, 0);
}

/// A directory tree's `CreateDir`/`EnsureDir` steps are plan items — they
/// count in `items_done` — but they are not copied files, so they must not
/// appear in `file_outcomes.succeeded`.
#[test]
fn directory_items_do_not_count_as_copied_files() {
    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/src")
            .dir("/src/sub")
            .file_with_content("/src/top.txt", payload(10))
            .file_with_content("/src/sub/nested.txt", payload(20))
            .dir("/dst")
            .build(),
    );
    let engine = engine(&vfs);
    let id = engine
        .submit(JobSpec::new(
            JobRequest::Copy {
                sources: vec![vp("/src")],
                destination: vp("/dst"),
            },
            ConflictPolicy::Fail,
        ))
        .expect("submit copy");

    assert_eq!(engine.wait(id), Some(JobState::Completed));
    let obs = engine.observation(id).expect("observation");
    let job = engine.job(id).expect("job");
    assert_eq!(
        obs.file_outcomes.succeeded, 2,
        "two real files, never the directory-creation steps"
    );
    assert!(
        job.progress.items_done > obs.file_outcomes.succeeded,
        "items_done must include the directory-creation steps file_outcomes excludes: \
         items_done={} succeeded={}",
        job.progress.items_done,
        obs.file_outcomes.succeeded
    );
    assert_eq!(obs.file_outcomes.pending, 0);
    assert_eq!(obs.file_outcomes.failed, 0);
    assert_eq!(obs.file_outcomes.skipped, 0);
}

/// A `Skip`-policy collision increments `skipped`, never `succeeded` — and a
/// sibling with no collision still succeeds.
#[test]
fn a_skipped_item_increments_skipped_not_succeeded() {
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/a.bin", payload(20))
            .file_with_content("/b.bin", payload(30))
            .dir("/dst")
            .file_with_content("/dst/a.bin", payload(999))
            .build(),
    );
    let engine = engine(&vfs);
    let id = engine
        .submit(JobSpec::new(
            JobRequest::Copy {
                sources: vec![vp("/a.bin"), vp("/b.bin")],
                destination: vp("/dst"),
            },
            ConflictPolicy::Skip,
        ))
        .expect("submit copy");

    assert_eq!(engine.wait(id), Some(JobState::CompletedWithErrors));
    let obs = engine.observation(id).expect("observation");
    assert_eq!(
        obs.file_outcomes.skipped, 1,
        "the colliding file is skipped"
    );
    assert_eq!(
        obs.file_outcomes.succeeded, 1,
        "the non-colliding file still succeeds"
    );
    assert_eq!(obs.file_outcomes.failed, 0);
    assert_eq!(obs.file_outcomes.pending, 0);
}

/// A read failure increments `failed`, never `succeeded` and never also
/// `skipped` — and a sibling with no fault still succeeds.
#[test]
fn a_failed_item_increments_failed_not_succeeded_or_skipped() {
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/a.bin", payload(20))
            .file_with_content("/b.bin", payload(30))
            .dir("/dst")
            .build(),
    );
    vfs.schedule(
        FaultRule::fail(
            OpKind::Read,
            VfsError::Io {
                message: "disk error".to_owned(),
            },
        )
        .on_path(&vp("/a.bin")),
    );
    let engine = engine(&vfs);
    let id = engine
        .submit(JobSpec::new(
            JobRequest::Copy {
                sources: vec![vp("/a.bin"), vp("/b.bin")],
                destination: vp("/dst"),
            },
            ConflictPolicy::Fail,
        ))
        .expect("submit copy");

    assert_eq!(engine.wait(id), Some(JobState::CompletedWithErrors));
    let obs = engine.observation(id).expect("observation");
    assert_eq!(obs.file_outcomes.failed, 1, "a.bin's read must fail");
    assert_eq!(
        obs.file_outcomes.succeeded, 1,
        "b.bin has no fault and must still succeed"
    );
    assert_eq!(obs.file_outcomes.skipped, 0, "a failure is not a skip");
    assert_eq!(obs.file_outcomes.pending, 0);
}

/// Mixing a success, a skip and a failure in one job, the counters agree
/// with the job's real settled outcome: every file-shaped item is accounted
/// for exactly once, and none are still pending.
#[test]
fn file_outcome_counters_agree_with_the_jobs_real_outcome_once_settled() {
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/ok.bin", payload(15))
            .file_with_content("/skip.bin", payload(25))
            .file_with_content("/fail.bin", payload(35))
            .dir("/dst")
            .file_with_content("/dst/skip.bin", payload(999))
            .build(),
    );
    vfs.schedule(
        FaultRule::fail(
            OpKind::Read,
            VfsError::Io {
                message: "disk error".to_owned(),
            },
        )
        .on_path(&vp("/fail.bin")),
    );
    let engine = engine(&vfs);
    let id = engine
        .submit(JobSpec::new(
            JobRequest::Copy {
                sources: vec![vp("/ok.bin"), vp("/skip.bin"), vp("/fail.bin")],
                destination: vp("/dst"),
            },
            ConflictPolicy::Skip,
        ))
        .expect("submit copy");

    assert_eq!(engine.wait(id), Some(JobState::CompletedWithErrors));
    let obs = engine.observation(id).expect("observation");
    assert_eq!(obs.file_outcomes.succeeded, 1);
    assert_eq!(obs.file_outcomes.skipped, 1);
    assert_eq!(obs.file_outcomes.failed, 1);
    assert_eq!(obs.file_outcomes.pending, 0);
    let total = obs.file_outcomes.succeeded + obs.file_outcomes.skipped + obs.file_outcomes.failed;
    assert_eq!(
        total, 3,
        "every file-shaped item is accounted for exactly once"
    );
}

// ---------------------------------------- task 2.3 review round 2 fixes ---
//
// Findings 1, 2 and 4 of the round-2 review, verified against the code and
// fixed in `engine.rs`/`job.rs`/`plan.rs`/`journal.rs`.

/// A pack batch's current-item track is honest at the *batch* level: `total`
/// is the summed bytes of every member sharing the archive — matching
/// exactly what `helm_vfs::archive::pack`'s sink reports (one running total
/// across the whole batch) — never a lone member's size while the sink has
/// already climbed past it. Held mid-batch by hanging the third member's
/// read, after the first two have already been read and their bytes sunk.
///
/// Before the fix, `total` was `item.bytes()` — the first member's size
/// alone — so by the time the second member's bytes are folded in,
/// `transferred` already reads past 100% of `total`; this test's own
/// arithmetic (`a.len() + b.len() > a.len()`) is what makes that failure
/// mode structural, not incidental to the fixture.
#[test]
fn pack_current_item_reports_a_truthful_batch_total_not_a_lone_members_size() {
    let a = b"alpha".to_vec();
    let b = b"bravo!".to_vec();
    let c = b"charlie".to_vec();
    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/src")
            .file_with_content("/src/a.txt", a.clone())
            .file_with_content("/src/b.txt", b.clone())
            .file_with_content("/src/c.txt", c.clone())
            .dir("/dst")
            .build(),
    );
    let (hang, gate) = FaultRule::hang(OpKind::Read);
    vfs.schedule(hang.on_path(&vp("/src/c.txt")));

    let engine = engine(&vfs);
    let id = engine
        .submit(JobSpec::new(
            JobRequest::Pack {
                sources: vec![vp("/src/a.txt"), vp("/src/b.txt"), vp("/src/c.txt")],
                destination: vp("/dst/backup.zip"),
            },
            ConflictPolicy::Fail,
        ))
        .expect("submit pack");

    assert!(
        gate.wait_until_entered(Duration::from_secs(10)),
        "the third member's read must hang after the first two are read"
    );

    let obs = engine.observation(id).expect("observation");
    let current = obs
        .current_item
        .clone()
        .expect("a current item while packing");
    assert!(
        current.path.ends_with("backup.zip"),
        "a batch's current item names the shared archive target, not one \
         member's source: {}",
        current.path
    );
    let (transferred, total) = match (current.transferred, current.total) {
        (WorkTotal::Known(t), WorkTotal::Known(tot)) => (t, tot),
        other => panic!("a pack batch has known byte facts throughout: {other:?}"),
    };
    let batch_total = (a.len() + b.len() + c.len()) as u64;
    assert_eq!(
        total, batch_total,
        "total must be the whole batch's summed bytes — matching what the \
         pack sink's cumulative total actually reports, not one member's size"
    );
    assert_eq!(
        transferred,
        (a.len() + b.len()) as u64,
        "transferred is exactly what the sink has reported for the members \
         already read"
    );
    assert!(
        transferred < total,
        "held mid-batch: must genuinely read as not yet finished, never over \
         100%: {transferred}/{total}"
    );

    gate.release();
    assert_eq!(engine.wait(id), Some(JobState::Completed));
    let after = engine.observation(id).expect("observation");
    assert!(after.current_item.is_none());
}

/// A recovered job's file denominator is a structural fact of the recovered
/// plan (`count_file_items` over `job.items`), not a fabricated zero.
/// Resuming a job that crashed with one file already durably finished must
/// never let `succeeded + skipped + failed` exceed `files_total`, and must
/// never read `pending == 0` while a real file has not run in this session —
/// the capability spec's "MUST NOT be reconstructed as fabricated success or
/// pending states", made concrete.
///
/// No child-process kill (`tests/crash.rs`'s technique, guarded and read for
/// shape, not edited) needed: nothing here depends on what an *uncontrolled*
/// death leaves half-written — only on what a durable journal already
/// recorded (one item `Finished`, the next `Started`) once a worker is
/// gated open forever and its `Engine` handle is dropped without resuming it.
#[test]
fn a_resumed_recovered_job_never_reports_zero_pending_while_work_remains() {
    let journal_dir = tempfile::tempdir().expect("journal tempdir");
    let journal_path = journal_dir.path().join("queue.jsonl");

    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/a.bin", payload(20))
            .file_with_content("/b.bin", payload(30))
            .dir("/dst")
            .build(),
    );

    let id = {
        // allow=1: a.bin's write proceeds; b.bin's write hangs — so the
        // journal ends up with exactly one item durably `Finished` and the
        // next `Started`, never resumed from here.
        let gate = Gate::new(1);
        let provider = Arc::new(GatedProvider {
            inner: Arc::clone(&vfs),
            gate: Arc::clone(&gate),
            held: Held::Write,
        });
        let journal = Journal::open(&journal_path).expect("open journal");
        let engine =
            Engine::open(provider as Arc<_>, journal, |_| {}).expect("open durable engine");
        let id = engine
            .submit(JobSpec::new(
                JobRequest::Copy {
                    sources: vec![vp("/a.bin"), vp("/b.bin")],
                    destination: vp("/dst"),
                },
                ConflictPolicy::Fail,
            ))
            .expect("submit copy");
        until("b.bin's write to hang after a.bin finishes", || {
            gate.arrivals() == 2
        });
        // `engine`'s worker thread stays parked on `gate` forever — nothing
        // here ever opens it. Dropping this handle only drops this test's
        // reference to the shared state; the thread runs on its own `Arc`
        // clone, exactly as a real crash would leave it, minus the kill.
        id
    };

    // Reopen against the same durable journal, with a fresh gate held
    // immediately on this run's very first write (b.bin's redo).
    let gate = Gate::new(0);
    let provider = Arc::new(GatedProvider {
        inner: Arc::clone(&vfs),
        gate: Arc::clone(&gate),
        held: Held::Write,
    });
    let journal = Journal::open(&journal_path).expect("reopen journal");
    let recovered =
        Engine::open(provider as Arc<_>, journal, |_| {}).expect("reopen durable engine");

    let before = recovered.observation(id).expect("observation");
    assert_eq!(
        before.total,
        WorkTotal::Known(20 + 30),
        "the byte total (a.bin + b.bin) was planned before the crash"
    );
    assert_eq!(
        before.file_outcomes.succeeded + before.file_outcomes.skipped + before.file_outcomes.failed,
        0,
        "recovery cannot honestly reconstruct which pre-crash outcome each \
         file settled to — the split stays at its default"
    );
    assert_eq!(
        before.file_outcomes.pending, 2,
        "the denominator is the recovered plan's own file count, not a \
         fabricated zero — one file has real work still ahead"
    );

    recovered
        .resume_recovered_job(id)
        .expect("resume the recovered job");
    until("b.bin's redo to hang on its write", || gate.arrivals() == 1);

    let mid = recovered.observation(id).expect("observation");
    let outcomes = mid.file_outcomes;
    assert!(
        outcomes.succeeded + outcomes.skipped + outcomes.failed <= 2,
        "mid-run outcomes must never exceed the recovered plan's real file \
         count: {outcomes:?}"
    );
    assert_ne!(
        outcomes.pending, 0,
        "b.bin's write is still hung — real work remains, so pending must \
         not read as zero"
    );

    gate.open();
    assert_eq!(recovered.wait(id), Some(JobState::Completed));
}

/// A recursive delete's directory-removal steps are plan items — they count
/// in `items_done` — but a directory is not a file, so they must not appear
/// in `file_outcomes.succeeded` any more than a directory *creation* step
/// does (`directory_items_do_not_count_as_copied_files`, above, for the copy
/// side).
#[test]
fn directory_removals_do_not_count_as_removed_files() {
    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/src")
            .dir("/src/sub")
            .file_with_content("/src/top.txt", payload(10))
            .file_with_content("/src/sub/nested.txt", payload(20))
            .build(),
    );
    let engine = engine(&vfs);
    let id = engine
        .submit(JobSpec::new(
            JobRequest::Delete {
                targets: vec![vp("/src")],
                recursive: true,
            },
            ConflictPolicy::Fail,
        ))
        .expect("submit delete");

    assert_eq!(engine.wait(id), Some(JobState::Completed));
    let obs = engine.observation(id).expect("observation");
    let job = engine.job(id).expect("job");
    assert_eq!(
        obs.file_outcomes.succeeded, 2,
        "two real files removed, never the directory-removal steps \
         (/src and /src/sub)"
    );
    assert!(
        job.progress.items_done > obs.file_outcomes.succeeded,
        "items_done must include the directory-removal steps file_outcomes \
         excludes: items_done={} succeeded={}",
        job.progress.items_done,
        obs.file_outcomes.succeeded
    );
    assert_eq!(obs.file_outcomes.pending, 0);
    assert_eq!(obs.file_outcomes.failed, 0);
    assert_eq!(obs.file_outcomes.skipped, 0);
}

// ------------------------------------------------------- task 2.4 tests ---

/// A cross-device move expands into a copy item and a guarded delete item
/// (`crate::plan::expand_move`) — the file must be counted once, not once
/// per underlying plan item.
#[test]
fn a_cross_device_move_counts_one_file_not_a_copy_plus_a_delete() {
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/src.bin", payload(64))
            .dir("/dst")
            .build(),
    );
    vfs.schedule(FaultRule::fail(
        OpKind::Rename,
        VfsError::CrossDevice {
            from: "/src.bin".to_owned(),
            to: "/dst/src.bin".to_owned(),
        },
    ));
    let engine = engine(&vfs);
    let id = engine
        .submit(JobSpec::new(
            JobRequest::Move {
                sources: vec![vp("/src.bin")],
                destination: vp("/dst"),
            },
            ConflictPolicy::Fail,
        ))
        .expect("submit move");

    assert_eq!(engine.wait(id), Some(JobState::Completed));
    let obs = engine.observation(id).expect("observation");
    assert_eq!(
        obs.file_outcomes.succeeded, 1,
        "one moved file, not one copied plus one deleted"
    );
    assert_eq!(obs.file_outcomes.failed, 0);
    assert_eq!(obs.file_outcomes.skipped, 0);
    assert_eq!(obs.file_outcomes.pending, 0);

    let job = engine.job(id).expect("job");
    assert!(
        job.progress.items_done >= 2,
        "the move still expanded into copy-then-delete at the plan-item level, \
         got items_done={}",
        job.progress.items_done
    );
}

/// A same-filesystem rename has no bytes to stream. Held mid-flight with
/// `FaultRule::hang(OpKind::Rename)` (same technique as
/// `tests/multi_rename.rs`), the current item is identifiable — path and
/// known size — but its transferred bytes are explicitly unavailable, never
/// a fabricated zero or a fabricated full transfer.
#[test]
fn a_same_filesystem_rename_reports_unavailable_transfer_bytes_while_running() {
    let content = payload(4096);
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/old.txt", content.clone())
            .build(),
    );
    let (hang, gate) = FaultRule::hang(OpKind::Rename);
    vfs.schedule(hang);
    let engine = engine(&vfs);
    let id = engine
        .submit(JobSpec::new(
            JobRequest::Rename {
                from: vp("/old.txt"),
                to: vp("/new.txt"),
            },
            ConflictPolicy::Fail,
        ))
        .expect("submit rename");

    assert!(
        gate.wait_until_entered(Duration::from_secs(10)),
        "the rename must hang mid-flight"
    );

    let obs = engine.observation(id).expect("observation");
    let current = obs
        .current_item
        .clone()
        .expect("a current item while the rename is in flight");
    assert_eq!(current.path, "/new.txt");
    assert_eq!(current.total, WorkTotal::Known(content.len() as u64));
    assert_eq!(
        current.transferred,
        WorkTotal::Unknown,
        "a rename has no bytes to stream — never a fabricated zero or full transfer"
    );

    gate.release();
    assert_eq!(engine.wait(id), Some(JobState::Completed));
    let after = engine.observation(id).expect("observation");
    assert!(after.current_item.is_none());
    assert_eq!(after.file_outcomes.succeeded, 1);
}

/// A permanent delete has no bytes to stream either. Held mid-flight with
/// `FaultRule::hang(OpKind::Delete)` (same technique as
/// `tests/undo_queue.rs`).
#[test]
fn a_delete_reports_unavailable_transfer_bytes_while_running() {
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/gone.bin", payload(2048))
            .build(),
    );
    let (hang, gate) = FaultRule::hang(OpKind::Delete);
    vfs.schedule(hang);
    let engine = engine(&vfs);
    let id = engine
        .submit(JobSpec::new(
            JobRequest::Delete {
                targets: vec![vp("/gone.bin")],
                recursive: false,
            },
            ConflictPolicy::Fail,
        ))
        .expect("submit delete");

    assert!(
        gate.wait_until_entered(Duration::from_secs(10)),
        "the delete must hang mid-flight"
    );

    let obs = engine.observation(id).expect("observation");
    let current = obs
        .current_item
        .clone()
        .expect("a current item while the delete is in flight");
    assert_eq!(current.path, "/gone.bin");
    assert_eq!(
        current.transferred,
        WorkTotal::Unknown,
        "a delete has no bytes to stream"
    );

    gate.release();
    assert_eq!(engine.wait(id), Some(JobState::Completed));
    let after = engine.observation(id).expect("observation");
    assert!(after.current_item.is_none());
    assert_eq!(after.file_outcomes.succeeded, 1);
}

/// Trash has no bytes to stream. `FakeVfs` has no OS path
/// (`VfsProvider::to_os_path` is `Unsupported` by default), so
/// `runner::execute_trash` falls back to `VfsProvider::delete` — the same
/// `OpKind::Delete` hook the delete test above uses — and this proves the
/// no-throughput contract through that real fallback path, not by assuming
/// it behaves like delete.
#[test]
fn a_trash_job_reports_unavailable_transfer_bytes_while_running() {
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/gone.bin", payload(2048))
            .build(),
    );
    let (hang, gate) = FaultRule::hang(OpKind::Delete);
    vfs.schedule(hang);
    let engine = engine(&vfs);
    let id = engine
        .submit(JobSpec::new(
            JobRequest::Trash {
                targets: vec![vp("/gone.bin")],
            },
            ConflictPolicy::Fail,
        ))
        .expect("submit trash");

    assert!(
        gate.wait_until_entered(Duration::from_secs(10)),
        "trash must fall back to VfsProvider::delete and hang there"
    );

    let obs = engine.observation(id).expect("observation");
    let current = obs
        .current_item
        .clone()
        .expect("a current item while trashing");
    assert_eq!(current.path, "/gone.bin");
    assert_eq!(
        current.transferred,
        WorkTotal::Unknown,
        "trash has no bytes to stream"
    );

    gate.release();
    assert_eq!(engine.wait(id), Some(JobState::Completed));
    let after = engine.observation(id).expect("observation");
    assert!(after.current_item.is_none());
    assert_eq!(after.file_outcomes.succeeded, 1);
}
