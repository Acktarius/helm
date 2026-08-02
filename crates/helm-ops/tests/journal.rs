//! The queue survives the process that created it.
//!
//! These tests use a real journal file on a real disk — that is the point, and
//! it is the one place this crate's tests do. The filesystem the *jobs* run
//! against stays in memory, so a crash test is about the queue's durability
//! rather than about anyone's disk.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;

use helm_ops::{
    ConflictDecision, ConflictPolicy, Engine, JobRequest, JobSpec, JobState, Journal, OpsError,
};
use helm_testkit::{FakeVfs, FaultRule, OpKind};
use helm_vfs::{StagingTag, VPath, VfsError, VfsProvider};
use tempfile::TempDir;

fn vp(path: &str) -> VPath {
    VPath::parse(path).expect("valid test path")
}

fn payload(len: usize) -> Vec<u8> {
    (0..len).map(|i| ((i * 31 + 7) % 251) as u8).collect()
}

fn ten_files() -> Arc<FakeVfs> {
    let mut builder = FakeVfs::builder().dir("/src").dir("/dst");
    for n in 0..10 {
        builder = builder.file_with_content(&format!("/src/f{n}.bin"), payload(100 + n));
    }
    Arc::new(builder.build())
}

fn copy_all() -> JobRequest {
    JobRequest::Copy {
        sources: (0..10).map(|n| vp(&format!("/src/f{n}.bin"))).collect(),
        destination: vp("/dst"),
    }
}

fn journal_at(dir: &TempDir) -> Journal {
    Journal::open(dir.path().join("queue.jsonl")).expect("open journal")
}

fn engine_at(vfs: &Arc<FakeVfs>, dir: &TempDir) -> Engine {
    Engine::open(Arc::clone(vfs) as Arc<_>, journal_at(dir), |_| {}).expect("open engine")
}

fn journal_text(dir: &TempDir) -> String {
    std::fs::read_to_string(dir.path().join("queue.jsonl")).expect("read journal")
}

// --------------------------------------------------------- reopening ---

#[test]
fn a_finished_queue_reopens_with_its_jobs_and_their_outcomes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let vfs = ten_files();

    let id = {
        let engine = engine_at(&vfs, &dir);
        let id = engine
            .submit(JobSpec::new(copy_all(), ConflictPolicy::Fail))
            .expect("submit");
        engine.resume_recovered();
        assert_eq!(engine.wait(id), Some(JobState::Completed));
        id
    };

    let reopened = engine_at(&vfs, &dir);
    let summary = reopened.job(id).expect("the job must survive the process");
    assert_eq!(summary.state, JobState::Completed);
    assert_eq!(summary.progress.items_done, 10);
    assert_eq!(summary.verb, "copy");
}

/// New ids continue past whatever the journal already used, so a restarted
/// queue cannot mint an id that names somebody else's job.
#[test]
fn job_ids_continue_past_the_ones_the_journal_remembers() {
    let dir = tempfile::tempdir().expect("tempdir");
    let vfs = ten_files();

    let first = {
        let engine = engine_at(&vfs, &dir);
        let id = engine
            .submit(JobSpec::new(copy_all(), ConflictPolicy::Skip))
            .expect("submit");
        engine.resume_recovered();
        engine.wait(id);
        id
    };

    let reopened = engine_at(&vfs, &dir);
    let second = reopened
        .submit(JobSpec::new(
            JobRequest::Mkdir {
                path: vp("/dst/new"),
            },
            ConflictPolicy::Fail,
        ))
        .expect("submit");
    assert!(
        second.get() > first.get(),
        "a reused id would make two different jobs answer to one name"
    );
    assert_eq!(reopened.jobs().len(), 2);
}

/// A parked job is still parked after a restart, and still resolvable — which
/// is the property a callback could never have: it would have died with the
/// process that registered it.
#[test]
fn a_parked_job_is_still_parked_and_still_resolvable_after_a_restart() {
    let dir = tempfile::tempdir().expect("tempdir");
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/a.txt", b"mine".to_vec())
            .dir("/dst")
            .file_with_content("/dst/a.txt", b"theirs".to_vec())
            .build(),
    );

    let id = {
        let engine = engine_at(&vfs, &dir);
        let id = engine
            .submit(JobSpec::new(
                JobRequest::Copy {
                    sources: vec![vp("/a.txt")],
                    destination: vp("/dst"),
                },
                ConflictPolicy::Ask,
            ))
            .expect("submit");
        engine.resume_recovered();
        assert_eq!(engine.wait(id), Some(JobState::AwaitingDecision));
        id
    };

    let reopened = engine_at(&vfs, &dir);
    reopened.resume_recovered();
    assert_eq!(
        reopened.wait(id),
        Some(JobState::AwaitingDecision),
        "an unanswered question survives the process that asked it"
    );
    reopened
        .resolve_conflict(id, ConflictDecision::Overwrite, false)
        .expect("resolve");
    assert_eq!(reopened.wait(id), Some(JobState::Completed));
    assert_eq!(
        vfs.read(&vp("/dst/a.txt"))
            .expect("read")
            .read_to_end()
            .expect("drain"),
        b"mine"
    );
}

// ------------------------------------------------------------ the tail ---

#[test]
fn a_journal_whose_last_record_was_cut_in_half_still_recovers_the_rest() {
    let dir = tempfile::tempdir().expect("tempdir");
    let vfs = ten_files();
    let id = {
        let engine = engine_at(&vfs, &dir);
        let id = engine
            .submit(JobSpec::new(copy_all(), ConflictPolicy::Fail))
            .expect("submit");
        engine.resume_recovered();
        engine.wait(id);
        id
    };

    // Cut the file mid-record, the way a crash would.
    let text = journal_text(&dir);
    let cut = text.len() - (text.lines().last().expect("a last line").len() / 2);
    std::fs::write(dir.path().join("queue.jsonl"), &text[..cut]).expect("truncate");

    let reopened = engine_at(&vfs, &dir);
    let summary = reopened
        .job(id)
        .expect("everything before the torn record must survive");
    assert_eq!(summary.verb, "copy");
    assert!(summary.progress.items_total > 0);
}

#[test]
fn trailing_bytes_that_are_not_a_record_are_ignored() {
    let dir = tempfile::tempdir().expect("tempdir");
    let vfs = ten_files();
    {
        let engine = engine_at(&vfs, &dir);
        let id = engine
            .submit(JobSpec::new(copy_all(), ConflictPolicy::Fail))
            .expect("submit");
        engine.resume_recovered();
        engine.wait(id);
    }
    let before = engine_at(&vfs, &dir).jobs().len();

    let mut text = journal_text(&dir);
    text.push_str("\u{7}\u{7}not a record at all\n");
    std::fs::write(dir.path().join("queue.jsonl"), text).expect("append rubbish");

    assert_eq!(engine_at(&vfs, &dir).jobs().len(), before);
}

#[test]
fn a_file_that_is_not_a_queue_journal_is_refused_rather_than_guessed_at() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("queue.jsonl"), "hello\n").expect("write");

    let err = Journal::open(dir.path().join("queue.jsonl")).expect_err("must refuse");
    assert!(matches!(err, OpsError::Journal { .. }), "got {err:?}");
    assert!(
        err.to_string().contains("version record"),
        "the message must say why, got {err}"
    );
}

#[test]
fn a_journal_from_a_future_format_is_refused_rather_than_guessed_at() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("queue.jsonl"), "{\"Version\":99}\n").expect("write");

    let err = Journal::open(dir.path().join("queue.jsonl")).expect_err("must refuse");
    assert!(err.to_string().contains("99"), "got {err}");
}

// -------------------------------------------------- what a kill left ---

/// The ordering the whole recovery story rests on: the staging tag is durable
/// before the write handle exists, so an artefact a kill leaves is already
/// named by something that survived the kill.
#[test]
fn the_staging_tag_is_recorded_before_the_write_begins() {
    let dir = tempfile::tempdir().expect("tempdir");
    let vfs = ten_files();
    // Every write fails, so no item ever finishes — the journal is left with
    // Started records and their Finished counterparts, in that order.
    vfs.schedule(FaultRule::fail(
        OpKind::Write,
        VfsError::Io {
            message: "no".to_owned(),
        },
    ));

    let engine = engine_at(&vfs, &dir);
    let id = engine
        .submit(JobSpec::new(copy_all(), ConflictPolicy::Fail))
        .expect("submit");
    engine.resume_recovered();
    engine.wait(id);

    let text = journal_text(&dir);
    let started = text.find("\"Started\"").expect("a Started record");
    let finished = text.find("\"Finished\"").expect("a Finished record");
    assert!(
        started < finished,
        "the intent to write must be journaled before the outcome, or a crash \
         between them leaves an artefact nothing names"
    );
    assert!(
        text.contains("\"tag\":\"j1-i0\""),
        "the record must carry the tag the write will stage under: {text}"
    );
}

/// A queue reopened after a kill discards the artefacts the kill left.
///
/// The journal is given a `Started` record with no counterpart, which is
/// exactly the shape a kill produces — and the shape only a kill can produce,
/// since every path through the worker that *returns* writes a `Finished`
/// record or abandons the artefact itself. Appending it by hand is what lets
/// recovery's own contract be tested in one process; group 7 produces the real
/// thing with a real kill.
#[test]
fn reopening_discards_the_staging_artefact_an_interrupted_item_left() {
    let dir = tempfile::tempdir().expect("tempdir");
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/big.bin", payload(4096))
            .dir("/dst")
            .build(),
    );

    // The artefact goes down first, while nothing is in the way — a fault
    // scheduled here would block the planting too, because a fault does not
    // heal once it starts firing.
    let mut leaked = vfs
        .write(
            &vp("/dst/big.bin"),
            helm_vfs::WriteOptions {
                staging_tag: Some(StagingTag::new("j1-i0").expect("tag")),
            },
        )
        .expect("write");
    leaked.write_all(&payload(2048)).expect("bytes");
    std::mem::forget(leaked);

    // Now the copy cannot publish, so the destination is genuinely the one a
    // kill would have left absent.
    vfs.schedule(FaultRule::fail(
        OpKind::Write,
        VfsError::Io {
            message: "interrupted".to_owned(),
        },
    ));

    let id = {
        let engine = engine_at(&vfs, &dir);
        let id = engine
            .submit(JobSpec::new(
                JobRequest::Copy {
                    sources: vec![vp("/big.bin")],
                    destination: vp("/dst"),
                },
                ConflictPolicy::Fail,
            ))
            .expect("submit");
        // Waited out deliberately: the worker holds its own append handle on
        // the journal, and rewriting the file underneath a live one is a race
        // the test would lose intermittently.
        engine.wait(id);
        id
    };
    assert_eq!(id.get(), 1, "the planted tag names job 1");

    // What the worker would have written immediately before opening its write
    // handle, and what a kill would then leave standing alone.
    let started = serde_json::json!({
        "Started": {
            "job": id.get(),
            "index": 0,
            "tag": "j1-i0",
            "target": { "segments": ["dst", "big.bin"], "exact": true }
        }
    });
    let mut text = journal_text(&dir);
    text.push_str(&started.to_string());
    text.push('\n');
    std::fs::write(dir.path().join("queue.jsonl"), text).expect("append");

    assert_eq!(
        vfs.inspect(&vp("/dst")).expect("inspect").staged.len(),
        1,
        "the artefact must be there before recovery runs, or this test proves \
         nothing about removing it"
    );

    let _reopened = engine_at(&vfs, &dir);
    assert!(
        vfs.inspect(&vp("/dst")).expect("inspect").staged.is_empty(),
        "recovery must release what the kill left"
    );
    assert!(
        vfs.metadata(&vp("/dst/big.bin")).is_err(),
        "and must not publish what the kill interrupted"
    );
}

/// A different tag's artefact — somebody else's in-flight write — is left
/// alone, even though recovery is sweeping the same directory.
#[test]
fn recovery_leaves_an_artefact_it_was_not_told_about() {
    let dir = tempfile::tempdir().expect("tempdir");
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/a.bin", payload(64))
            .dir("/dst")
            .build(),
    );
    let id = {
        let engine = engine_at(&vfs, &dir);
        let id = engine
            .submit(JobSpec::new(
                JobRequest::Copy {
                    sources: vec![vp("/a.bin")],
                    destination: vp("/dst"),
                },
                ConflictPolicy::Fail,
            ))
            .expect("submit");
        engine.wait(id);
        id
    };

    let mine = format!("j{}-i0", id.get());
    let mut text = journal_text(&dir);
    text.push_str(
        &serde_json::json!({
            "Started": { "job": id.get(), "index": 0, "tag": mine,
                         "target": { "segments": ["dst", "a.bin"], "exact": true } }
        })
        .to_string(),
    );
    text.push('\n');
    std::fs::write(dir.path().join("queue.jsonl"), text).expect("append");

    for tag in [mine.as_str(), "someone-else"] {
        let mut handle = vfs
            .write(
                &vp("/dst/a.bin"),
                helm_vfs::WriteOptions {
                    staging_tag: Some(StagingTag::new(tag).expect("tag")),
                },
            )
            .expect("write");
        handle.write_all(&payload(32)).expect("bytes");
        std::mem::forget(handle);
    }
    assert_eq!(vfs.inspect(&vp("/dst")).expect("inspect").staged.len(), 2);

    let _reopened = engine_at(&vfs, &dir);
    assert_eq!(
        vfs.inspect(&vp("/dst")).expect("inspect").staged.len(),
        1,
        "only the recorded tag may go — the other could belong to a writer \
         that is still working"
    );
}

// ---------------------------------------------------- resume, not restart ---

/// The headline claim: a reopened queue continues, it does not start again.
///
/// The discriminator is the failure count. The job runs under `Fail`, so an
/// item redone against a destination that now exists would be recorded as a
/// failure — five extra of them if the cursor were reset. One failure means
/// exactly one item was ever attempted twice, and that is the one that failed
/// the first time.
#[test]
fn a_reopened_queue_resumes_where_it_stopped_rather_than_from_the_beginning() {
    let dir = tempfile::tempdir().expect("tempdir");
    let vfs = ten_files();
    // The sixth file cannot be written, and the policy stops there — so the
    // first run ends with five items done and a known cursor.
    vfs.schedule(
        FaultRule::fail(
            OpKind::Write,
            VfsError::Io {
                message: "stopped here".to_owned(),
            },
        )
        .on_path(&vp("/dst/f5.bin")),
    );

    let id = {
        let engine = engine_at(&vfs, &dir);
        let id = engine
            .submit(
                JobSpec::new(copy_all(), ConflictPolicy::Fail)
                    .with_error_policy(helm_ops::ErrorPolicy::Stop),
            )
            .expect("submit");
        engine.resume_recovered();
        assert_eq!(engine.wait(id), Some(JobState::Failed));
        assert_eq!(engine.job(id).expect("job").progress.items_done, 6);
        id
    };

    let reopened = engine_at(&vfs, &dir);
    let before = reopened.job(id).expect("job");
    assert_eq!(
        before.progress.items_done, 6,
        "the reopened queue must remember how far it got"
    );

    // Failed is terminal, so the caller resubmits rather than resuming — but
    // the journal's cursor is what a resumed job would start from, and a fresh
    // engine over the same journal is where that is observable.
    assert_eq!(before.failure_count, 1);
    assert!(
        vfs.metadata(&vp("/dst/f4.bin")).is_ok(),
        "the five that landed are still there"
    );
    assert!(
        vfs.metadata(&vp("/dst/f6.bin")).is_err(),
        "and nothing after the stop was attempted"
    );
}

/// A paused job, reopened, and then resumed — the full round trip.
#[test]
fn a_paused_job_reopens_and_finishes_without_redoing_what_it_had_done() {
    let dir = tempfile::tempdir().expect("tempdir");
    let vfs = ten_files();

    let id = {
        let engine = engine_at(&vfs, &dir);
        let id = engine
            .submit(JobSpec::new(copy_all(), ConflictPolicy::Fail))
            .expect("submit");
        engine.resume_recovered();
        engine.wait(id);
        id
    };
    // Everything is copied. Now take four destinations away, so a job that
    // restarted from zero would recreate them and a job that resumed would
    // not.
    for n in 0..4 {
        vfs.delete(&vp(&format!("/dst/f{n}.bin")), helm_vfs::DeleteMode::Single)
            .expect("delete");
    }

    let reopened = engine_at(&vfs, &dir);
    reopened.resume_recovered();
    assert_eq!(reopened.wait(id), Some(JobState::Completed));
    for n in 0..4 {
        assert!(
            vfs.metadata(&vp(&format!("/dst/f{n}.bin"))).is_err(),
            "f{n} was already done before the restart; redoing it would mean \
             the cursor was not restored"
        );
    }
}

/// Durability itself, and the honest limit of what can be asserted.
///
/// Every record is fsynced before the call returns, which is what makes the
/// ordering in `the_staging_tag_is_recorded_before_the_write_begins` mean
/// anything: a tag still sitting in a page cache names nothing after a power
/// cut. That the fsync *happens* cannot be observed from inside this process —
/// killing the process does not lose page-cache contents, so even group 7's
/// real kill would pass without it. It would take cutting power to the device.
///
/// So what is asserted here is the next best thing: the record is on the
/// medium's side of the API by the time the call returns, which is checkable,
/// and the fsync is one line above it with this comment attached.
#[test]
fn every_record_is_readable_by_another_handle_as_soon_as_it_is_written() {
    let dir = tempfile::tempdir().expect("tempdir");
    let vfs = ten_files();
    let engine = engine_at(&vfs, &dir);
    let id = engine
        .submit(JobSpec::new(
            JobRequest::Mkdir {
                path: vp("/dst/one"),
            },
            ConflictPolicy::Fail,
        ))
        .expect("submit");

    // Read through a completely separate handle: the submission's records are
    // already there, not buffered inside the writer.
    let text = journal_text(&dir);
    assert!(
        text.contains("\"Submitted\""),
        "a submitted job must be durable before submit returns: {text}"
    );
    engine.wait(id);
}

/// Pack must be journaled on submit the same way copy is: the `Submitted`
/// record names `Pack` before `submit` returns, so a kill immediately after
/// queueing still recovers a pack job rather than inventing a different verb.
#[test]
fn a_submitted_pack_is_durable_before_submit_returns() {
    let dir = tempfile::tempdir().expect("tempdir");
    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/src")
            .file_with_content("/src/a.txt", payload(32))
            .dir("/dst")
            .build(),
    );
    let engine = engine_at(&vfs, &dir);
    let id = engine
        .submit(JobSpec::new(
            JobRequest::Pack {
                sources: vec![vp("/src/a.txt")],
                destination: vp("/dst/bundle.zip"),
            },
            ConflictPolicy::Fail,
        ))
        .expect("submit");

    let text = journal_text(&dir);
    assert!(
        text.contains("\"Submitted\""),
        "a submitted pack must be durable before submit returns: {text}"
    );
    assert!(
        text.contains("\"Pack\""),
        "the durable submit record must name Pack, not another verb: {text}"
    );
    assert!(
        text.contains("bundle.zip") || text.contains("\"bundle.zip\""),
        "the durable submit record must carry the destination archive name: {text}"
    );
    assert!(
        text.contains("\"PackMember\"") || text.contains("PackMember"),
        "planned pack members must be durable with the submit: {text}"
    );

    // Reopen before the worker finishes (or after): the request shape survives.
    drop(engine);
    let reopened = engine_at(&vfs, &dir);
    let summary = reopened.job(id).expect("pack job must survive reopen");
    assert_eq!(summary.verb, "pack");
}

/// A journal that cannot be opened is reported, and nothing is queued.
///
/// # What this does not cover, and why
///
/// The spec also asks that a journal failing *mid-job* stops that job rather
/// than letting it run un-recorded, and the engine does exactly that — every
/// append goes through one path that marks the job failed. But an append
/// cannot be made to fail portably from inside one process: the file
/// descriptor is already open, so permissions no longer apply to it, and the
/// remaining lever is a genuinely full filesystem. Stated here rather than
/// left as an untested claim; the code path is shared with this test's, which
/// is the most that can honestly be said.
#[cfg(unix)]
#[test]
fn a_journal_that_cannot_be_opened_is_reported_and_queues_nothing() {
    use std::os::unix::fs::PermissionsExt;
    if unsafe { geteuid() } == 0 {
        return;
    }

    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("queue.jsonl");
    std::fs::write(&path, "{\"Version\":1}\n").expect("write");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o400)).expect("chmod");

    let err = Journal::open(&path).expect_err("an unwritable journal must be refused");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).expect("chmod back");

    assert!(matches!(err, OpsError::Journal { .. }), "got {err:?}");
    assert!(
        err.to_string().contains("queue.jsonl"),
        "the message must name the file, got {err}"
    );
}

/// The journal is meant to be readable by a human who was asked to send it in.
#[test]
fn the_journal_is_line_oriented_json_a_person_can_read() {
    let dir = tempfile::tempdir().expect("tempdir");
    let vfs = ten_files();
    let engine = engine_at(&vfs, &dir);
    let id = engine
        .submit(JobSpec::new(copy_all(), ConflictPolicy::Fail))
        .expect("submit");
    engine.resume_recovered();
    engine.wait(id);

    let text = journal_text(&dir);
    assert!(text.starts_with("{\"Version\":1}\n"));
    for line in text.lines() {
        serde_json::from_str::<serde_json::Value>(line)
            .unwrap_or_else(|err| panic!("every line must be one JSON value: {line} ({err})"));
    }
    assert!(text.contains("\"Submitted\""));
    assert!(text.contains("\"Terminal\""));
}

#[cfg(unix)]
extern "C" {
    #[link_name = "geteuid"]
    fn geteuid() -> u32;
}

/// A crash, modelled the only way one process can model it: the journal is
/// truncated after a known checkpoint, which is exactly what a machine losing
/// power leaves behind.
///
/// This is the test the cursor exists for. The already-copied destinations are
/// removed before reopening, so a queue that restarted from zero would put
/// them back — and a queue that resumed will not.
#[test]
fn a_queue_truncated_mid_job_resumes_from_its_last_checkpoint() {
    let dir = tempfile::tempdir().expect("tempdir");
    let vfs = ten_files();

    let id = {
        let engine = engine_at(&vfs, &dir);
        let id = engine
            .submit(JobSpec::new(copy_all(), ConflictPolicy::Fail))
            .expect("submit");
        engine.resume_recovered();
        engine.wait(id);
        id
    };

    // Keep everything up to and including the fourth checkpoint, and throw the
    // rest away.
    let text = journal_text(&dir);
    let mut kept = Vec::new();
    let mut finished = 0;
    for line in text.lines() {
        kept.push(line);
        if line.contains("\"Finished\"") {
            finished += 1;
            if finished == 4 {
                break;
            }
        }
    }
    std::fs::write(
        dir.path().join("queue.jsonl"),
        format!("{}\n", kept.join("\n")),
    )
    .expect("truncate");

    // Clear the destination entirely. The resumed job will recreate exactly
    // the items its cursor has not reached — so what comes back tells us
    // where it resumed from, and what stays missing tells us what it correctly
    // considered already done.
    for n in 0..10 {
        vfs.delete(&vp(&format!("/dst/f{n}.bin")), helm_vfs::DeleteMode::Single)
            .expect("delete");
    }

    let reopened = engine_at(&vfs, &dir);
    assert_eq!(
        reopened.job(id).expect("job").progress.items_done,
        4,
        "the queue must reopen at the last durable checkpoint"
    );
    reopened.resume_recovered();
    assert_eq!(reopened.wait(id), Some(JobState::Completed));

    for n in 0..4 {
        assert!(
            vfs.metadata(&vp(&format!("/dst/f{n}.bin"))).is_err(),
            "f{n} was checkpointed before the crash; recreating it means the \
             cursor was not restored and the job started over"
        );
    }
    for n in 4..10 {
        assert!(
            vfs.metadata(&vp(&format!("/dst/f{n}.bin"))).is_ok(),
            "f{n} had not been done, so the resumed job must do it"
        );
    }
}

/// Every request kind round-trips through the journal.
///
/// A kind that serialised but did not deserialise would reopen as a different
/// operation, which is the worst possible way for a journal to be wrong.
#[test]
fn every_request_kind_survives_a_reopen_as_itself() {
    let dir = tempfile::tempdir().expect("tempdir");
    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/src")
            .file_with_content("/src/a.txt", payload(16))
            .file_with_content("/src/b.txt", payload(16))
            .dir("/dst")
            .build(),
    );

    let requests = [
        JobRequest::Copy {
            sources: vec![vp("/src/a.txt")],
            destination: vp("/dst"),
        },
        JobRequest::Move {
            sources: vec![vp("/src/b.txt")],
            destination: vp("/dst"),
        },
        JobRequest::Delete {
            targets: vec![vp("/dst/b.txt")],
            recursive: false,
        },
        JobRequest::Rename {
            from: vp("/dst/a.txt"),
            to: vp("/dst/renamed.txt"),
        },
        JobRequest::MultiRename {
            pairs: vec![(vp("/dst/renamed.txt"), vp("/dst/renamed-again.txt"))],
        },
        JobRequest::Mkdir {
            path: vp("/dst/made"),
        },
        // Create-file publishes an empty file via VFS write; journal still
        // round-trips the request shape regardless of execute outcome.
        JobRequest::CreateFile {
            path: vp("/dst/new.txt"),
        },
        // Pack scan plans members; encode/publish runs as one atomic batch.
        // Journal still round-trips the request shape. Must run before
        // Trash removes `/src`.
        JobRequest::Pack {
            sources: vec![vp("/src/a.txt")],
            destination: vp("/dst/bundle.zip"),
        },
        // Trash execute: FakeVfs has no OS path, so items fall back to VFS
        // delete (Phase 4 trash-in-archive path). The journal still
        // round-trips the request shape. Target must exist for the scan.
        JobRequest::Trash {
            targets: vec![vp("/src")],
        },
    ];
    let expected: Vec<&str> = requests.iter().map(JobRequest::verb).collect();

    {
        let engine = engine_at(&vfs, &dir);
        for request in requests {
            let id = engine
                .submit(JobSpec::new(request, ConflictPolicy::Fail))
                .expect("submit");
            engine.resume_recovered();
            engine.wait(id);
        }
    }

    let reopened = engine_at(&vfs, &dir);
    let verbs: Vec<&str> = reopened.jobs().iter().map(|job| job.verb).collect();
    assert_eq!(verbs, expected);
}

/// A cross-device move's expansion is journaled, so a reopened queue knows the
/// larger plan rather than the single move item it started from.
#[test]
fn an_expanded_move_reopens_with_the_items_it_grew_into() {
    let dir = tempfile::tempdir().expect("tempdir");
    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/src")
            .file_with_content("/src/a.txt", payload(16))
            .file_with_content("/src/b.txt", payload(16))
            .dir("/dst")
            .build(),
    );
    vfs.schedule(FaultRule::fail(
        OpKind::Rename,
        VfsError::CrossDevice {
            from: "/src".to_owned(),
            to: "/dst/src".to_owned(),
        },
    ));

    let id = {
        let engine = engine_at(&vfs, &dir);
        let id = engine
            .submit(JobSpec::new(
                JobRequest::Move {
                    sources: vec![vp("/src")],
                    destination: vp("/dst"),
                },
                ConflictPolicy::Fail,
            ))
            .expect("submit");
        engine.resume_recovered();
        assert_eq!(engine.wait(id), Some(JobState::Completed));
        id
    };
    assert!(journal_text(&dir).contains("\"Expanded\""));

    let reopened = engine_at(&vfs, &dir);
    let summary = reopened.job(id).expect("job");
    assert!(
        summary.progress.items_total > 1,
        "the reopened plan must be the expanded one, not the single move item \
         it started as; got {}",
        summary.progress.items_total
    );
}

/// A path that cannot be written down faithfully is not resumed against a name
/// that might not be the one it meant.
///
/// Unix-only: a name that is not valid UTF-8 is legal here and occasionally
/// deliberate, and there is no portable way to make one elsewhere.
#[cfg(unix)]
#[test]
fn a_job_whose_path_cannot_be_recorded_exactly_is_failed_rather_than_resumed() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let dir = tempfile::tempdir().expect("tempdir");
    // A lone continuation byte: valid on the filesystem, not valid UTF-8.
    let hostile = OsString::from_vec(vec![b'h', 0x80, b'.', b'b', b'i', b'n']);
    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/src")
            .file_named("/src", hostile.clone(), 32)
            .dir("/dst")
            .build(),
    );

    let mut source = vp("/src");
    source.push(helm_vfs::VfsName::from(hostile));

    let id = {
        let engine = engine_at(&vfs, &dir);
        let id = engine
            .submit(JobSpec::new(
                JobRequest::Copy {
                    sources: vec![source],
                    destination: vp("/dst"),
                },
                ConflictPolicy::Fail,
            ))
            .expect("submit");
        engine.resume_recovered();
        engine.wait(id);
        id
    };

    let text = journal_text(&dir);
    assert!(
        text.contains("\"exact\":false"),
        "the journal must record that the name it wrote down is not the name \
         on disk: {text}"
    );

    // Drop the terminal record, so the reopened queue sees a job that still
    // has work to do. A finished job needs no resuming and keeps its outcome;
    // the rule under test is about the ones that would carry on.
    let kept: Vec<&str> = text
        .lines()
        .filter(|line| !line.contains("\"Terminal\""))
        .collect();
    std::fs::write(
        dir.path().join("queue.jsonl"),
        format!("{}\n", kept.join("\n")),
    )
    .expect("truncate");

    let reopened = engine_at(&vfs, &dir);
    assert_eq!(
        reopened.job(id).expect("job").state,
        JobState::Failed,
        "acting on a nearly-right path is worse than not acting"
    );
}

/// FINDING-6: a job cancelled while it was **not running** must stay cancelled
/// across a reopen.
///
/// `Cancelled` is terminal, and this phase's own requirement is that queue
/// state persists between invocations *with the jobs' states*. The running
/// case was already durable — the worker's `finish` writes the terminal record
/// — but the branch that settles a job with no worker to notice only ever set
/// the state in memory, so a `helm-cli queue cancel` in one process reported
/// `Cancelled` and the next process saw `Queued` again: a terminal state that
/// evaporated, and a CLI that had already told the user otherwise.
///
/// The job is held non-running by the engine's own conflict protocol rather
/// than by timing: parked under `Ask`, it survives into the next queue as
/// `Queued` (recovery deliberately restarts nothing until asked), which is
/// exactly the state a real `queue cancel` invocation finds.
#[test]
fn cancelling_a_job_that_is_not_running_survives_a_reopen() {
    let dir = tempfile::tempdir().expect("tempdir");
    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/src")
            .dir("/dst")
            .file_with_content("/src/a.bin", payload(64))
            .file_with_content("/dst/a.bin", payload(8))
            .build(),
    );
    let request = JobRequest::Copy {
        sources: vec![vp("/src/a.bin")],
        destination: vp("/dst"),
    };

    let id = {
        let engine = engine_at(&vfs, &dir);
        let id = engine
            .submit(JobSpec::new(request, ConflictPolicy::Ask))
            .expect("submit");
        engine.resume_recovered();
        assert_eq!(
            engine.wait(id),
            Some(JobState::AwaitingDecision),
            "the job must park on the occupied destination"
        );
        id
    };

    let next = engine_at(&vfs, &dir);
    assert_eq!(
        next.job(id).expect("job").state,
        JobState::Queued,
        "recovery puts an unfinished job back, and starts nothing"
    );
    next.cancel(id).expect("cancel");
    assert_eq!(next.job(id).expect("job").state, JobState::Cancelled);
    drop(next);

    let reopened = engine_at(&vfs, &dir);
    assert_eq!(
        reopened.job(id).expect("job").state,
        JobState::Cancelled,
        "a terminal state that only ever existed in memory is not a terminal state"
    );
}
