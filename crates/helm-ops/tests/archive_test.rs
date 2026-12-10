// Fixture helpers should report their failed setup step in the test output.
#![allow(
    clippy::expect_used,
    reason = "fixture helpers report failed setup steps"
)]

use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Weak,
};
use std::time::{Duration, Instant};

use helm_api::JobId;
use helm_ops::{
    Clock, ConflictPolicy, Engine, JobRequest, JobSpec, JobState, Journal, ProviderIdentity,
};
use helm_testkit::{
    archive_fixtures::{hostile_archive, HostileArchiveCase, PAYLOAD},
    FakeVfs, OpKind,
};
use helm_vfs::{
    pack_and_publish, ArchiveKind, ArchiveVerifyFailure, PackInput, VPath, WriteOptions,
};

fn path(value: &str) -> VPath {
    VPath::parse(value).expect("fixture path")
}

fn archive_test(sources: Vec<VPath>) -> JobSpec {
    JobSpec::new(JobRequest::TestArchive { sources }, ConflictPolicy::Fail)
}

fn open(vfs: &Arc<FakeVfs>, journal: &std::path::Path) -> Engine {
    Engine::open_with_provider_identity(
        Arc::clone(vfs) as Arc<_>,
        ProviderIdentity::new("fake:archive-test"),
        Journal::open(journal).expect("open journal"),
        |_| {},
    )
    .expect("open engine")
}

fn run(engine: &Engine, request: JobRequest) -> JobId {
    let id = engine
        .submit(JobSpec::new(request, ConflictPolicy::Fail))
        .expect("submit job");
    assert_eq!(engine.wait_terminal(id), Some(JobState::Completed));
    id
}

fn seed_undo_and_redo(engine: &Engine) {
    run(
        engine,
        JobRequest::Copy {
            sources: vec![path("/also.txt")],
            destination: path("/copy"),
        },
    );
    run(
        engine,
        JobRequest::Mkdir {
            path: path("/later"),
        },
    );
    let undo = engine.submit_undo().expect("undo directory creation");
    assert_eq!(engine.wait_terminal(undo), Some(JobState::Completed));
    assert!(matches!(
        engine.undo_status(),
        helm_ops::EngineUndoStatus::Ready(_)
    ));
    assert!(matches!(
        engine.redo_status(),
        helm_ops::EngineUndoStatus::Ready(_)
    ));
}

#[test]
fn archive_test_is_read_only_and_preserves_undo_redo_and_summary_on_reopen() {
    let bytes =
        hostile_archive(ArchiveKind::Zip, HostileArchiveCase::Backslash).expect("ZIP fixture");
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/sample.zip", bytes)
            .file_with_content("/also.txt", PAYLOAD)
            .dir("/copy")
            .build(),
    );
    let temp = tempfile::tempdir().expect("journal directory");
    let journal = temp.path().join("jobs.jsonl");
    let engine = open(&vfs, &journal);
    seed_undo_and_redo(&engine);
    let before = (
        engine.undo_status(),
        engine.redo_status(),
        vfs.inspect(&path("/")).expect("root"),
    );
    let writes = vfs.call_count(OpKind::Write);

    let sources = vec![path("/sample.zip")];
    let id = run(
        &engine,
        JobRequest::TestArchive {
            sources: sources.clone(),
        },
    );
    let info = engine.job(id).expect("completed job");
    assert_eq!(info.progress.bytes_done, PAYLOAD.len() as u64);
    let summary = engine.archive_test_summary(id).expect("verified summary");
    assert_eq!(summary.checked, sources.len() as u64);
    assert_eq!(summary.ok, summary.checked);
    assert!(summary.failures.is_empty());
    assert_eq!(
        (
            engine.undo_status(),
            engine.redo_status(),
            vfs.inspect(&path("/")).expect("root")
        ),
        before
    );
    assert_eq!(vfs.call_count(OpKind::Write), writes);
    drop(engine);
    Journal::open(&journal)
        .expect("reopen journal")
        .compact()
        .expect("compact journal");
    let reopened = open(&vfs, &journal);
    assert_eq!(reopened.archive_test_summary(id), Some(summary));
    assert_eq!(
        (reopened.undo_status(), reopened.redo_status()),
        (before.0, before.1)
    );
}

#[test]
fn archive_test_reports_corrupt_and_encrypted_members_with_bounded_retention() {
    let damaged = HostileArchiveCase::Corrupt;
    let corrupt = hostile_archive(ArchiveKind::Zip, damaged).expect("corrupt fixture");
    let mut encrypted = hostile_archive(ArchiveKind::Zip, damaged).expect("ZIP fixture");
    for (signature, flag_offset) in [(b"PK\x03\x04", 6), (b"PK\x01\x02", 8)] {
        let header = encrypted
            .windows(signature.len())
            .position(|bytes| bytes == signature)
            .expect("ZIP header");
        encrypted[header + flag_offset] |= 1; // ZIP general-purpose encryption flag.
    }
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/corrupt.zip", corrupt)
            .file_with_content("/encrypted.zip", encrypted)
            .build(),
    );
    let before = vfs.inspect(&path("/")).expect("root");
    let engine = Engine::new(Arc::clone(&vfs) as Arc<_>, |_| {});
    let cap = helm_ops::MAX_ARCHIVE_TEST_FAILURES;
    let sources: Vec<_> = [path("/corrupt.zip"), path("/encrypted.zip")]
        .into_iter()
        .cycle()
        .take(cap + 1)
        .collect();
    let id = engine
        .submit(archive_test(sources.clone()))
        .expect("submit test");
    assert_eq!(
        engine.wait_terminal(id),
        Some(JobState::CompletedWithErrors)
    );
    let summary = engine.archive_test_summary(id).expect("failure summary");
    assert_eq!(summary.checked, sources.len() as u64);
    assert_eq!(summary.ok, 0);
    assert_eq!(summary.failures.len(), cap);
    assert_eq!(summary.overflow, (sources.len() - cap) as u64);
    assert_eq!(
        summary.failures[0].member.as_deref(),
        Some(damaged.member_name())
    );
    assert!(matches!(
        summary.failures[0].failure,
        ArchiveVerifyFailure::Corrupt(_)
    ));
    assert_eq!(summary.failures[1].failure, ArchiveVerifyFailure::Encrypted);
    assert_eq!(vfs.inspect(&path("/")).expect("root"), before);
}

#[test]
fn archive_test_can_cancel_during_member_streaming() {
    use helm_vfs::VfsProvider;
    let payload = vec![b'a'; helm_ops::PROGRESS_STEP as usize * 4];
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/source", &payload[..])
            .build(),
    );
    let archive = path("/sample.tar");
    pack_and_publish(
        &*vfs,
        &[PackInput {
            member_name: "source",
            source: &path("/source"),
        }],
        &archive,
        ArchiveKind::Tar,
        &|| false,
        None,
        WriteOptions::default(),
    )
    .expect("build TAR");
    let before = vfs
        .read(&archive)
        .expect("open TAR")
        .read_to_end()
        .expect("TAR bytes");
    let engine = Arc::new_cyclic(|engine: &Weak<Engine>| {
        let engine = engine.clone();
        Engine::new(Arc::clone(&vfs) as Arc<_>, move |event| {
            let Some(engine) = engine.upgrade() else {
                return;
            };
            if engine
                .job(event.job)
                .is_some_and(|job| job.state == JobState::Running && job.progress.bytes_done > 0)
            {
                engine
                    .cancel(event.job)
                    .expect("cancel streaming verification");
            }
        })
        .with_clock(Arc::new(TickClock(Instant::now(), AtomicU64::new(0))))
    });
    let id = engine
        .submit(archive_test(vec![archive.clone()]))
        .expect("submit test");
    assert_eq!(engine.wait_terminal(id), Some(JobState::Cancelled));
    let info = engine.job(id).expect("cancelled job");
    assert!(info.progress.bytes_done < payload.len() as u64);
    assert_eq!(
        vfs.read(&archive)
            .expect("open TAR")
            .read_to_end()
            .expect("TAR bytes"),
        before
    );
}

struct TickClock(Instant, AtomicU64);

impl Clock for TickClock {
    fn now(&self) -> Instant {
        self.0 + Duration::from_secs(self.1.fetch_add(1, Ordering::Relaxed))
    }
}
