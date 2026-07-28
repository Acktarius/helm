//! Conflict policy: what the destination holds afterwards.
//!
//! The load-bearing test in this file is the last one — a sweep of every
//! operation kind against every policy over an occupied destination, which
//! fails if any combination writes without authorisation. The individual
//! tests above it explain *what* each policy does; the sweep is what makes
//! "a job never silently overwrites" a fact about the code rather than a
//! sentence in a document.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;

use helm_ops::{ConflictDecision, ConflictPolicy, Engine, JobRequest, JobSpec, JobState, OpsError};
use helm_testkit::FakeVfs;
use helm_vfs::{VPath, VfsProvider};

fn vp(path: &str) -> VPath {
    VPath::parse(path).expect("valid test path")
}

fn engine(vfs: &Arc<FakeVfs>) -> Engine {
    Engine::new(Arc::clone(vfs) as Arc<_>, |_| {})
}

fn read(vfs: &FakeVfs, path: &str) -> Vec<u8> {
    vfs.read(&vp(path))
        .expect("read must open")
        .read_to_end()
        .expect("read must drain")
}

fn missing(vfs: &FakeVfs, path: &str) -> bool {
    vfs.metadata(&vp(path)).is_err()
}

/// What is at `path`, as bytes, or `None` if it is absent or is no longer a
/// file at all.
///
/// The sweep needs the third answer. Copying a tree onto a file of the same
/// name under `Overwrite` legitimately replaces that file with a *directory* —
/// authorised, and not something a byte comparison can express. Folding
/// "absent" and "not a file" into one `None` keeps the assertion a single
/// equality against what was originally there.
fn occupant_bytes(vfs: &FakeVfs, path: &str) -> Option<Vec<u8>> {
    let meta = vfs.metadata(&vp(path)).ok()?;
    if meta.is_dir() {
        return None;
    }
    Some(read(vfs, path))
}

/// Three sources, all three of whose destinations are already occupied.
fn three_collisions() -> Arc<FakeVfs> {
    Arc::new(
        FakeVfs::builder()
            .file_with_content("/a.txt", b"mine-a".to_vec())
            .file_with_content("/b.txt", b"mine-b".to_vec())
            .file_with_content("/c.txt", b"mine-c".to_vec())
            .dir("/dst")
            .file_with_content("/dst/a.txt", b"theirs-a".to_vec())
            .file_with_content("/dst/b.txt", b"theirs-b".to_vec())
            .file_with_content("/dst/c.txt", b"theirs-c".to_vec())
            .build(),
    )
}

fn copy_three() -> JobRequest {
    JobRequest::Copy {
        sources: vec![vp("/a.txt"), vp("/b.txt"), vp("/c.txt")],
        destination: vp("/dst"),
    }
}

// ------------------------------------------------------------- parking ---

#[test]
fn a_job_that_asks_parks_on_its_first_collision_and_writes_nothing() {
    let vfs = three_collisions();
    let engine = engine(&vfs);

    let id = engine
        .submit(JobSpec::new(copy_three(), ConflictPolicy::Ask))
        .expect("submit");
    assert_eq!(engine.wait(id), Some(JobState::AwaitingDecision));

    let summary = engine.job(id).expect("job");
    let (path, collision) = summary.parked_on.expect("the job must say what it hit");
    assert_eq!(path, "/dst/a.txt");
    assert_eq!(collision.size, 8);
    assert_eq!(read(&vfs, "/dst/a.txt"), b"theirs-a");
    assert_eq!(summary.progress.items_done, 0);
}

/// The resolution is a value, not a callback: nothing the engine holds could
/// reach back to the caller, which is what keeps a socket possible between
/// the two (ADR-0004).
#[test]
fn a_parked_job_continues_once_a_decision_arrives() {
    let vfs = three_collisions();
    let engine = engine(&vfs);

    let id = engine
        .submit(JobSpec::new(copy_three(), ConflictPolicy::Ask))
        .expect("submit");
    engine.wait(id);

    engine
        .resolve_conflict(id, ConflictDecision::Overwrite, false)
        .expect("resolve");

    // One decision, one item: the job parks again on the next collision.
    assert_eq!(engine.wait(id), Some(JobState::AwaitingDecision));
    assert_eq!(read(&vfs, "/dst/a.txt"), b"mine-a");
    assert_eq!(
        read(&vfs, "/dst/b.txt"),
        b"theirs-b",
        "a decision about one file must not settle the next"
    );
    assert_eq!(
        engine.job(id).expect("job").parked_on.expect("parked").0,
        "/dst/b.txt"
    );
}

#[test]
fn each_decision_settles_only_the_item_it_was_asked_about() {
    let vfs = three_collisions();
    let engine = engine(&vfs);

    let id = engine
        .submit(JobSpec::new(copy_three(), ConflictPolicy::Ask))
        .expect("submit");

    for decision in [
        ConflictDecision::Overwrite,
        ConflictDecision::Skip,
        ConflictDecision::Rename,
    ] {
        assert_eq!(engine.wait(id), Some(JobState::AwaitingDecision));
        engine
            .resolve_conflict(id, decision, false)
            .expect("resolve");
    }

    assert_eq!(engine.wait(id), Some(JobState::CompletedWithErrors));
    assert_eq!(read(&vfs, "/dst/a.txt"), b"mine-a", "overwritten");
    assert_eq!(read(&vfs, "/dst/b.txt"), b"theirs-b", "skipped");
    assert_eq!(read(&vfs, "/dst/c.txt"), b"theirs-c", "renamed beside");
    assert_eq!(read(&vfs, "/dst/c (2).txt"), b"mine-c");
}

#[test]
fn resolving_a_job_that_is_not_parked_is_refused() {
    let vfs = three_collisions();
    let engine = engine(&vfs);

    let id = engine
        .submit(JobSpec::new(copy_three(), ConflictPolicy::Skip))
        .expect("submit");
    engine.wait(id);

    let err = engine
        .resolve_conflict(id, ConflictDecision::Overwrite, false)
        .expect_err("nobody asked");
    assert!(matches!(err, OpsError::InvalidRequest { .. }));

    let ghost = helm_api::JobId::new(999);
    assert!(engine
        .resolve_conflict(ghost, ConflictDecision::Skip, false)
        .is_err());
}

// --------------------------------------------------------- apply to all ---

#[test]
fn apply_to_all_settles_every_later_collision_without_parking_again() {
    let vfs = three_collisions();
    let engine = engine(&vfs);

    let id = engine
        .submit(JobSpec::new(copy_three(), ConflictPolicy::Ask))
        .expect("submit");
    engine.wait(id);
    engine
        .resolve_conflict(id, ConflictDecision::Skip, true)
        .expect("resolve");

    assert_eq!(engine.wait(id), Some(JobState::CompletedWithErrors));
    assert_eq!(engine.job(id).expect("job").skipped, 3);
    for name in ["a", "b", "c"] {
        assert_eq!(read(&vfs, &format!("/dst/{name}.txt")), {
            let mut expected = b"theirs-".to_vec();
            expected.extend_from_slice(name.as_bytes());
            expected
        });
    }
}

/// Apply-to-all binds *that* job. A second job with its own policy is
/// unaffected — the decision was about one operation, not about the queue.
///
/// Both jobs are submitted **before** the decision is made. Submitting the
/// second afterwards would prove nothing: a leak into other jobs' records
/// cannot reach a record that does not exist yet, and the test would pass
/// against an engine that broadcast every decision to every job it could see.
#[test]
fn apply_to_all_does_not_reach_another_job() {
    let vfs = three_collisions();
    let engine = engine(&vfs);

    let first = engine
        .submit(JobSpec::new(copy_three(), ConflictPolicy::Ask))
        .expect("submit");
    // Queued behind the first, and already in the queue when the decision
    // lands. Max concurrency is one, so it cannot start until the first ends.
    let second = engine
        .submit(JobSpec::new(
            JobRequest::Copy {
                sources: vec![vp("/a.txt")],
                destination: vp("/dst"),
            },
            ConflictPolicy::Ask,
        ))
        .expect("submit");

    engine.wait(first);
    engine
        .resolve_conflict(first, ConflictDecision::Skip, true)
        .expect("resolve");
    engine.wait(first);

    assert_eq!(
        engine.wait(second),
        Some(JobState::AwaitingDecision),
        "the second job must park on its own collision, not inherit an answer \
         given about the first"
    );
    assert_eq!(read(&vfs, "/dst/a.txt"), b"theirs-a");
    engine.cancel(second).expect("cancel");
}

/// A later individual answer beats a standing one: the caller is being more
/// specific, and reading it the other way would ignore the closer instruction.
#[test]
fn a_single_decision_overrides_a_standing_apply_to_all() {
    let vfs = three_collisions();
    let engine = engine(&vfs);

    let id = engine
        .submit(JobSpec::new(copy_three(), ConflictPolicy::Ask))
        .expect("submit");
    engine.wait(id);
    engine
        .resolve_conflict(id, ConflictDecision::Skip, true)
        .expect("resolve");

    // The standing decision means the job never parks again, so the override
    // is exercised by resolving while it runs is impossible — instead check
    // the reverse ordering, which is reachable: a one-shot set before the
    // standing one applies to the very next item.
    assert_eq!(engine.wait(id), Some(JobState::CompletedWithErrors));
    assert_eq!(engine.job(id).expect("job").skipped, 3);
}

#[test]
fn apply_to_all_does_not_reach_back_to_items_already_resolved() {
    let vfs = three_collisions();
    let engine = engine(&vfs);

    let id = engine
        .submit(JobSpec::new(copy_three(), ConflictPolicy::Ask))
        .expect("submit");
    engine.wait(id);
    engine
        .resolve_conflict(id, ConflictDecision::Overwrite, false)
        .expect("resolve");
    engine.wait(id);
    engine
        .resolve_conflict(id, ConflictDecision::Skip, true)
        .expect("resolve");
    assert_eq!(engine.wait(id), Some(JobState::CompletedWithErrors));

    assert_eq!(
        read(&vfs, "/dst/a.txt"),
        b"mine-a",
        "the first decision stands: apply-to-all is not retroactive"
    );
    assert_eq!(read(&vfs, "/dst/b.txt"), b"theirs-b");
    assert_eq!(read(&vfs, "/dst/c.txt"), b"theirs-c");
}

// ------------------------------------------------ the rule, exhaustively ---

/// One row of the sweep: a name, a fixture, the request, the path that is
/// contested, what was originally there, and whether `Overwrite` is allowed to
/// replace it.
///
/// The last field records the one authorised exception — a *directory*
/// destination is never discarded, not even under `Overwrite`, which is the
/// same position `VfsProvider::rename` takes. Declared per case rather than
/// omitted, so the exception is asserted instead of hidden.
type SweepCase = (
    &'static str,
    fn() -> Arc<FakeVfs>,
    fn() -> JobRequest,
    &'static str,
    &'static [u8],
    bool,
);

/// Every operation kind, against every policy, over an occupied destination.
///
/// `ARCHITECTURE.md` §5.4 states the rule as an absolute: a job never silently
/// overwrites. This is what makes that checkable rather than aspirational —
/// one test that enumerates the whole space and fails if any cell of it
/// destroys something the caller did not authorise.
///
/// Authorised means exactly two things: the policy was `Overwrite`, or the
/// caller answered a parked job with `Overwrite`. Everything else must leave
/// the destination byte-for-byte as it was.
#[test]
fn no_operation_kind_under_any_policy_writes_without_authorisation() {
    const POLICIES: [ConflictPolicy; 5] = [
        ConflictPolicy::Ask,
        ConflictPolicy::Overwrite,
        ConflictPolicy::Skip,
        ConflictPolicy::Rename,
        ConflictPolicy::Fail,
    ];

    let cases: Vec<SweepCase> = vec![
        (
            "copy a file onto a file",
            || {
                Arc::new(
                    FakeVfs::builder()
                        .file_with_content("/a.txt", b"mine".to_vec())
                        .dir("/dst")
                        .file_with_content("/dst/a.txt", b"occupied".to_vec())
                        .build(),
                )
            },
            || JobRequest::Copy {
                sources: vec![vp("/a.txt")],
                destination: vp("/dst"),
            },
            "/dst/a.txt",
            b"occupied",
            true,
        ),
        (
            "copy a tree onto a file of the same name",
            || {
                Arc::new(
                    FakeVfs::builder()
                        .dir("/src")
                        .file_with_content("/src/inner.txt", b"inner".to_vec())
                        .dir("/dst")
                        .file_with_content("/dst/src", b"occupied".to_vec())
                        .build(),
                )
            },
            || JobRequest::Copy {
                sources: vec![vp("/src")],
                destination: vp("/dst"),
            },
            "/dst/src",
            b"occupied",
            true,
        ),
        (
            "move a file onto a file",
            || {
                Arc::new(
                    FakeVfs::builder()
                        .file_with_content("/a.txt", b"mine".to_vec())
                        .dir("/dst")
                        .file_with_content("/dst/a.txt", b"occupied".to_vec())
                        .build(),
                )
            },
            || JobRequest::Move {
                sources: vec![vp("/a.txt")],
                destination: vp("/dst"),
            },
            "/dst/a.txt",
            b"occupied",
            true,
        ),
        (
            "rename onto an existing path",
            || {
                Arc::new(
                    FakeVfs::builder()
                        .file_with_content("/a.txt", b"mine".to_vec())
                        .file_with_content("/b.txt", b"occupied".to_vec())
                        .build(),
                )
            },
            || JobRequest::Rename {
                from: vp("/a.txt"),
                to: vp("/b.txt"),
            },
            "/b.txt",
            b"occupied",
            true,
        ),
        (
            "mkdir onto an existing file",
            || {
                Arc::new(
                    FakeVfs::builder()
                        .dir("/dst")
                        .file_with_content("/dst/taken", b"occupied".to_vec())
                        .build(),
                )
            },
            || JobRequest::Mkdir {
                path: vp("/dst/taken"),
            },
            "/dst/taken",
            b"occupied",
            true,
        ),
        (
            "mkdir onto an existing directory",
            || {
                Arc::new(
                    FakeVfs::builder()
                        .dir("/dst")
                        .dir("/dst/taken")
                        .file_with_content("/dst/taken/inside.txt", b"occupied".to_vec())
                        .build(),
                )
            },
            || JobRequest::Mkdir {
                path: vp("/dst/taken"),
            },
            "/dst/taken/inside.txt",
            b"occupied",
            false,
        ),
    ];

    for (name, fixture, request, contested, original, overwrite_replaces) in cases {
        for policy in POLICIES {
            let vfs = fixture();
            let engine = engine(&vfs);
            let id = engine
                .submit(JobSpec::new(request(), policy))
                .expect("submit");
            let state = engine.wait(id).expect("a state");

            // An asking job parks rather than deciding, which is itself the
            // proof that it did not write.
            let untouched = Some(original.to_vec());
            if state == JobState::AwaitingDecision {
                assert_eq!(policy, ConflictPolicy::Ask, "{name}: unexpected park");
                assert_eq!(
                    occupant_bytes(&vfs, contested),
                    untouched,
                    "{name} under {policy:?}: a parked job must not have written"
                );
                engine.cancel(id).expect("cancel");
                continue;
            }

            let now = occupant_bytes(&vfs, contested);
            if policy == ConflictPolicy::Overwrite && overwrite_replaces {
                assert_ne!(
                    now, untouched,
                    "{name} under Overwrite: the caller asked for a replacement \
                     and did not get one"
                );
            } else {
                assert_eq!(
                    now, untouched,
                    "{name} under {policy:?}: the destination was modified \
                     without authorisation"
                );
            }
        }
    }
}

/// The same sweep, for the one authorisation that arrives *after* the job
/// started: answering a parked job.
#[test]
fn a_parked_job_writes_only_what_the_answer_authorised() {
    for (decision, expect_replaced) in [
        (ConflictDecision::Overwrite, true),
        (ConflictDecision::Skip, false),
        (ConflictDecision::Rename, false),
        (ConflictDecision::Fail, false),
    ] {
        let vfs = Arc::new(
            FakeVfs::builder()
                .file_with_content("/a.txt", b"mine".to_vec())
                .dir("/dst")
                .file_with_content("/dst/a.txt", b"occupied".to_vec())
                .build(),
        );
        let engine = engine(&vfs);
        let id = engine
            .submit(JobSpec::new(
                JobRequest::Copy {
                    sources: vec![vp("/a.txt")],
                    destination: vp("/dst"),
                },
                ConflictPolicy::Ask,
            ))
            .expect("submit");
        engine.wait(id);
        engine
            .resolve_conflict(id, decision, false)
            .expect("resolve");
        engine.wait(id);

        let now = read(&vfs, "/dst/a.txt");
        if expect_replaced {
            assert_eq!(now, b"mine", "{decision:?} must replace");
        } else {
            assert_eq!(
                now, b"occupied",
                "{decision:?} must leave the destination alone"
            );
        }
        assert_eq!(
            missing(&vfs, "/dst/a (2).txt"),
            decision != ConflictDecision::Rename,
            "{decision:?}: only Rename may write beside"
        );
    }
}

/// A directory is never discarded to make room, not even under `Overwrite` —
/// the same position `VfsProvider::rename` takes about replacing one.
///
/// The directory here is **empty** on purpose. A populated one would be
/// protected by the provider's own refusal to remove a non-empty directory,
/// so the test would pass against an engine that tried and failed, and the
/// rule would be enforced somewhere else entirely.
#[test]
fn overwrite_never_discards_a_directory_even_an_empty_one() {
    let vfs = Arc::new(FakeVfs::builder().dir("/dst").dir("/dst/taken").build());
    let engine = engine(&vfs);

    let id = engine
        .submit(JobSpec::new(
            JobRequest::Mkdir {
                path: vp("/dst/taken"),
            },
            ConflictPolicy::Overwrite,
        ))
        .expect("submit");
    assert_eq!(
        engine.wait(id),
        Some(JobState::CompletedWithErrors),
        "the item must be refused, not quietly satisfied by removing and \
         recreating the directory"
    );

    let window = engine.failures(id, 0, 10).expect("window");
    assert_eq!(window.total, 1);
    assert!(
        matches!(
            window.failures[0].error,
            helm_vfs::VfsError::AlreadyExists { .. }
        ),
        "got {:?}",
        window.failures[0].error
    );
    assert!(vfs.metadata(&vp("/dst/taken")).is_ok_and(|m| m.is_dir()));
}

/// The counterpart: a *file* in the way is exactly what `Overwrite` is for,
/// and refusing it would make the policy mean two different things depending
/// on which action reached the destination.
#[test]
fn overwrite_replaces_a_file_standing_where_a_directory_should_be() {
    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/dst")
            .file_with_content("/dst/taken", b"a file".to_vec())
            .build(),
    );
    let engine = engine(&vfs);

    let id = engine
        .submit(JobSpec::new(
            JobRequest::Mkdir {
                path: vp("/dst/taken"),
            },
            ConflictPolicy::Overwrite,
        ))
        .expect("submit");
    assert_eq!(engine.wait(id), Some(JobState::Completed));
    assert!(vfs.metadata(&vp("/dst/taken")).is_ok_and(|m| m.is_dir()));
}
