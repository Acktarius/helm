//! Task 3.3 (`workspace-operations-redesign`, group 3), bullets 2 and 3:
//! `queue show`'s retained inspection folds in the new observation facts
//! (`Query::TransferDetail`), and the cross-process boundary is honest about
//! it — a job this session's own engine ran reports real timing/current-item
//! facts, and a job recovered from another process's journal reports them as
//! **unavailable**, never as zero or as a fabricated success.
//!
//! `apps/helm-cli/tests/queue_ops.rs` is guarded (pre-existing) and is this
//! file's technique reference: `until`/`state`/`queue_dir` below are the same
//! small helpers that file defines, duplicated here rather than imported —
//! every integration test file in this crate owns its own fixtures.
//!
//! No sleep: every assertion is made either against a settled (waited) job or
//! against a job parked on a conflict, which is the engine's own deterministic
//! stopping point (see `queue_ops.rs`'s module doc for why a CLI test cannot
//! hold a copy still mid-file, and does not need to for what this file
//! proves).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use helm_api::{ConflictPolicy, JobId, JobState};
use helm_cli::{run_queue, QueueAction, QueueLocation, QueueSession};
use tempfile::TempDir;

fn workspace() -> TempDir {
    tempfile::tempdir().expect("temporary directory")
}

fn queue_dir(dir: &TempDir) -> PathBuf {
    let path = dir.path().join("queue");
    fs::create_dir_all(&path).expect("queue directory");
    path
}

fn put(path: &Path, content: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("parent directory");
    }
    fs::write(path, content).expect("fixture file");
}

fn until(what: &str, mut predicate: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !predicate() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn state(session: &mut QueueSession, job: JobId) -> JobState {
    session
        .job(job)
        .expect("the job must still be in the queue")
        .state
}

/// A job this process's own `QueueSession` ran and waited for reports real
/// (non-"unavailable") timing, and the file-outcome split this process
/// actually observed while it ran.
#[test]
fn queue_show_folds_in_live_detail_for_a_job_this_sessions_engine_ran() {
    let dir = workspace();
    let queue = queue_dir(&dir);
    put(&dir.path().join("src/a.txt"), b"alpha");
    put(&dir.path().join("src/b.txt"), b"bravo");
    fs::create_dir(dir.path().join("dst")).expect("destination");

    let mut session = QueueSession::open(Some(&queue)).expect("the queue must open");
    let job = session
        .submit_copy(
            &[dir.path().join("src")],
            &dir.path().join("dst"),
            ConflictPolicy::Fail,
            true,
        )
        .expect("the copy must complete");

    let shown = session.show(job).expect("show must answer");
    assert!(
        shown.contains("files_succeeded=2"),
        "the two files copied must be counted separately from plan-item \
         totals, got:\n{shown}"
    );
    assert!(
        shown.contains("files_pending=0") && shown.contains("files_split_known=true"),
        "a job this process ran must report a real succeeded/skipped/failed \
         split, got:\n{shown}"
    );
    assert!(
        !shown.contains("elapsed_ms=unavailable"),
        "a job this process's own engine ran must report real elapsed time, \
         got:\n{shown}"
    );
    assert!(
        shown.contains("current_item=(none)"),
        "a finished job has no current item any more, got:\n{shown}"
    );
}

/// The reopened-queue half of the same contract, through the one-shot
/// `queue show` subcommand rather than a live `QueueSession`: a second
/// process (a fresh `run_queue` invocation) can see the durable file-count
/// totals a completed job left behind, but not the volatile timing/session
/// state nothing wrote to the journal — that must read as **unavailable**,
/// not as zero and not as a fabricated split.
#[test]
fn a_reopened_queue_reports_missing_volatile_detail_as_unavailable_not_zero() {
    let dir = workspace();
    let queue = queue_dir(&dir);
    put(&dir.path().join("src/a.txt"), b"alpha");
    put(&dir.path().join("src/b.txt"), b"bravo");
    fs::create_dir(dir.path().join("dst")).expect("destination");

    // First invocation: runs and completes the copy, then exits — its engine
    // (and every volatile sample it held) goes away with it.
    {
        let mut session = QueueSession::open(Some(&queue)).expect("the queue must open");
        session
            .submit_copy(
                &[dir.path().join("src")],
                &dir.path().join("dst"),
                ConflictPolicy::Fail,
                true,
            )
            .expect("the copy must complete");
    }

    // Second invocation: the one-shot `queue show` subcommand, a fresh
    // process's-worth of engine over the same durable journal.
    let shown = run_queue(QueueAction::Show {
        job: 1,
        at: QueueLocation {
            queue: queue.clone(),
        },
    })
    .expect("queue show must still answer for a completed, reopened job");
    assert!(
        shown.contains("state=Completed"),
        "the durable terminal state must still be reported, got:\n{shown}"
    );
    assert!(
        shown.contains("elapsed_ms=unavailable"),
        "a session that never ran this job cannot know how long it took, \
         got:\n{shown}"
    );
    assert!(
        shown.contains("current_item=(none)"),
        "a session that never ran this job has no current item to report, \
         got:\n{shown}"
    );
    assert!(
        shown.contains("files_split_known=false"),
        "the per-file succeeded/skipped/failed split was never journaled, so \
         a reopened session must say so rather than answer a fabricated \
         all-zero split, got:\n{shown}"
    );
    assert!(
        !shown.contains("files_succeeded=2"),
        "a reopened session must not claim the live succeeded count it never \
         observed, got:\n{shown}"
    );

    // And nothing here resumed anything: `queue show` is read-only, and the
    // job is terminal regardless.
    let mut later = QueueSession::open(Some(&queue)).expect("the queue must reopen again");
    assert_eq!(state(&mut later, JobId::new(1)), JobState::Completed);
}

/// A job parked on a conflict is a live, non-terminal, in-process boundary:
/// `queue show` must fold in independent file counters that already differ
/// from the plan-item counters `job_line` prints — proving the two are
/// tracked separately, not derived from one another.
///
/// `current_item` deliberately does **not** name the collision here: the
/// engine clears it the moment an item stops moving for *any* reason,
/// parking included — see `QueueSession::detail`'s doc comment. What names
/// the blocked path is `parked_on` (`show`'s own pre-existing "conflict …"
/// line), unaffected by this task; this test pins that `current_item` reads
/// `(none)` even while parked, so no reader mistakes the two.
#[test]
fn queue_show_reports_no_current_item_while_parked_and_independent_file_counters() {
    let dir = workspace();
    let queue = queue_dir(&dir);
    // `sub/inner.txt` makes the plan carry a directory-creation item that is
    // not itself file-shaped, so `items_done` and `files_succeeded` diverge —
    // a fixture where they coincided could not tell "tracked independently"
    // from "one derived from the other".
    put(&dir.path().join("src/sub/inner.txt"), b"nested");
    put(&dir.path().join("src/a.txt"), b"alpha");
    put(&dir.path().join("src/b.txt"), b"bravo-mine");
    put(&dir.path().join("dst/b.txt"), b"bravo-theirs");
    fs::create_dir_all(dir.path().join("dst")).expect("destination");

    let mut session = QueueSession::open(Some(&queue)).expect("the queue must open");
    let job = session
        .submit_copy(
            &[
                dir.path().join("src/sub"),
                dir.path().join("src/a.txt"),
                dir.path().join("src/b.txt"),
            ],
            &dir.path().join("dst"),
            ConflictPolicy::Ask,
            false,
        )
        .expect("the submission must be accepted");

    until("the job to park on b.txt", || {
        state(&mut session, job) == JobState::AwaitingDecision
    });

    let shown = session.show(job).expect("show must answer");
    assert!(
        shown.contains("current_item=(none)"),
        "a parked item has already stopped moving, so current_item must read \
         (none) — the blocked path is named by `conflict target=…` below, \
         not by current_item — got:\n{shown}"
    );
    assert!(
        shown.contains("conflict") && shown.contains("target=") && shown.contains("b.txt"),
        "the parked job's blocked path must be named by `parked_on`'s \
         `conflict target=…` line, got:\n{shown}"
    );
    assert!(
        shown.contains("files_succeeded=2") && shown.contains("files_pending=1"),
        "inner.txt and a.txt already settled (2), b.txt is still pending (1) \
         — counted over file-shaped items only, got:\n{shown}"
    );
    // `job_line`'s own `items=` counts the directory-creation step too: 3
    // settled plan items (mkdir sub, inner.txt, a.txt) against 4 total,
    // never equal to the file-only 2/3 above.
    assert!(
        shown.starts_with("job=") && shown.contains("items=3/4"),
        "the plan-item counter must be independent of (and here unequal to) \
         the file counter, got:\n{shown}"
    );
}
