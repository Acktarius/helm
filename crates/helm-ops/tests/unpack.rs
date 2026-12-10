// Fixture helpers should report their failed setup step in the test output.
#![allow(clippy::expect_used, reason = "fixture helpers report failed setup steps")]

use std::sync::Arc;

use helm_ops::{
    ConflictDecision, ConflictPolicy, Engine, JobRequest, JobSpec, JobState, Journal,
    ProviderIdentity,
};
use helm_testkit::{
    archive_fixtures::{
        escaping_tar_symlink, hostile_archive, HostileArchiveCase, ESCAPING_LINK, PAYLOAD,
    },
    FakeVfs, FaultRule,
};
use helm_vfs::{
    pack_and_publish, ArchiveKind, PackInput, VPath, VfsError, VfsProvider, WriteOptions,
};

fn path(value: &str) -> VPath {
    VPath::parse(value).expect("fixture path")
}

fn unpack(sources: &[&str], nested: bool, preserve: bool, policy: ConflictPolicy) -> JobSpec {
    JobSpec::new(
        JobRequest::Unpack {
            sources: sources.iter().map(|name| path(name)).collect(),
            destination: path("/out"),
            each_to_separate_subdir: nested,
            preserve_paths: preserve,
            filter: Some("*.txt".to_owned()),
        },
        policy,
    )
}

fn read(vfs: &FakeVfs, name: &str) -> Vec<u8> {
    vfs.read(&path(name))
        .expect("open fixture file")
        .read_to_end()
        .expect("read fixture file")
}

#[test]
fn unpack_writes_member_bytes_and_can_undo_them() {
    let bytes = hostile_archive(ArchiveKind::Zip, HostileArchiveCase::Backslash)
        .expect("build ZIP fixture");
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/alpha.zip", bytes)
            .dir("/out")
            .file_with_content("/out/keep.txt", b"unrelated")
            .build(),
    );
    let temp = tempfile::tempdir().expect("journal directory");
    let engine = Engine::open_with_provider_identity(
        Arc::clone(&vfs) as Arc<_>,
        ProviderIdentity::new("fake:unpack"),
        Journal::open(temp.path().join("jobs.jsonl")).expect("open journal"),
        |_| {},
    )
    .expect("open engine");
    let job = engine
        .submit(unpack(&["/alpha.zip"], true, true, ConflictPolicy::Fail))
        .expect("submit unpack");
    assert_eq!(engine.wait_terminal(job), Some(JobState::Completed));
    assert_eq!(read(&vfs, "/out/alpha/dir/file.txt"), PAYLOAD);
    let undo = engine.submit_undo().expect("unpack supports undo");
    assert_eq!(engine.wait_terminal(undo), Some(JobState::Completed));
    assert!(vfs.metadata(&path("/out/alpha")).is_err());
    assert!(vfs.metadata(&path("/out/keep.txt")).is_ok());
}

#[test]
fn unpack_refuses_unsafe_names_even_when_flattening() {
    let cases = [
        HostileArchiveCase::ParentTraversal,
        HostileArchiveCase::Absolute,
        HostileArchiveCase::DriveQualified,
    ];
    for kind in [ArchiveKind::Zip, ArchiveKind::Tar, ArchiveKind::SevenZ] {
        let archive = match kind {
            ArchiveKind::Zip => "/input.zip",
            ArchiveKind::Tar => "/input.tar",
            ArchiveKind::SevenZ => "/input.7z",
            _ => unreachable!("fixture formats"),
        };
        for case in cases {
            let bytes = hostile_archive(kind, case).expect("build archive fixture");
            let vfs = Arc::new(
                FakeVfs::builder()
                    .file_with_content(archive, bytes)
                    .dir("/out")
                    .dir("/etc")
                    .build(),
            );
            let engine = Engine::new(Arc::clone(&vfs) as Arc<_>, |_| {});
            let job = engine
                .submit(unpack(&[archive], false, false, ConflictPolicy::Fail))
                .expect("submit unpack");
            assert_ne!(engine.wait_terminal(job), Some(JobState::Completed));
            let failure = engine.failures(job, 0, 1).expect("unpack failure");
            assert!(
                matches!(&failure.failures[0].error, VfsError::PathTraversal { path }
                    if path == case.member_name()),
                "{kind:?} {case:?}: {failure:?}",
            );
            for target in ["/escape.txt", "/etc/x", "/out/escape.txt", "/out/x"] {
                assert!(vfs.metadata(&path(target)).is_err(), "{target} was written");
            }
        }
    }
}

#[test]
fn unpack_ask_respects_overwrite_and_cancellation() {
    let bytes = hostile_archive(ArchiveKind::Zip, HostileArchiveCase::Backslash)
        .expect("build ZIP fixture");
    let previous = b"previous file";
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/alpha.zip", bytes)
            .dir("/out")
            .file_with_content("/out/file.txt", previous)
            .build(),
    );
    let temp = tempfile::tempdir().expect("journal directory");
    let open = || {
        Engine::open(
            Arc::clone(&vfs) as Arc<_>,
            Journal::open(temp.path().join("jobs.jsonl")).expect("open journal"),
            |_| {},
        )
        .expect("open engine")
    };
    let engine = open();
    let spec = unpack(&["/alpha.zip"], false, false, ConflictPolicy::Ask);
    let cancelled = engine.submit(spec.clone()).expect("submit unpack");
    assert_eq!(engine.wait(cancelled), Some(JobState::AwaitingDecision));
    engine.cancel(cancelled).expect("cancel parked unpack");
    assert_eq!(engine.wait_terminal(cancelled), Some(JobState::Cancelled));
    assert_eq!(read(&vfs, "/out/file.txt"), previous);

    let overwritten = engine.submit(spec).expect("resubmit unpack");
    assert_eq!(engine.wait(overwritten), Some(JobState::AwaitingDecision));
    drop(engine);
    let engine = open();
    engine
        .resolve_conflict(overwritten, ConflictDecision::Overwrite, false)
        .expect("resolve overwrite");
    assert_eq!(engine.wait_terminal(overwritten), Some(JobState::Completed));
    assert_eq!(read(&vfs, "/out/file.txt"), PAYLOAD);
}

#[test]
fn unpack_refuses_archive_links_and_linked_destination_ancestors() {
    let tar = escaping_tar_symlink().expect("build TAR link fixture");
    let zip = hostile_archive(ArchiveKind::Zip, HostileArchiveCase::Backslash)
        .expect("build ZIP fixture");
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/links.tar", tar)
            .file_with_content("/members.zip", zip)
            .dir("/out")
            .symlink("/out/dir", Some(helm_vfs::TargetKind::Dir))
            .build(),
    );
    let engine = Engine::new(Arc::clone(&vfs) as Arc<_>, |_| {});
    for (archive, refused) in [("/links.tar", ESCAPING_LINK), ("/members.zip", "/out/dir")] {
        let job = engine
            .submit(unpack(&[archive], false, true, ConflictPolicy::Overwrite))
            .expect("submit unpack");
        assert_ne!(engine.wait_terminal(job), Some(JobState::Completed));
        let failures = engine.failures(job, 0, 1).expect("recorded failure");
        assert!(
            matches!(&failures.failures[0].error, VfsError::LinkRefused { path } if path == refused),
            "{failures:?}",
        );
    }
    assert!(vfs.metadata(&path("/out/link.txt")).is_err());
    assert!(vfs.metadata(&path("/out/dir/file.txt")).is_err());
}

#[test]
fn unpack_selects_member_names_and_uses_compound_stems() {
    let tar_source = FakeVfs::builder()
        .file_with_content("/keep.txt", PAYLOAD)
        .file_with_content("/ignore.bin", b"filtered")
        .build();
    let tar = path("/beta.tar.gz");
    let inputs = [
        PackInput {
            member_name: "a.txt",
            source: &path("/keep.txt"),
        },
        PackInput {
            member_name: "b.bin",
            source: &path("/ignore.bin"),
        },
    ];
    pack_and_publish(
        &tar_source,
        &inputs,
        &tar,
        ArchiveKind::TarGz,
        &|| false,
        None,
        WriteOptions::default(),
    )
    .expect("build compressed TAR fixture");
    let zip = hostile_archive(ArchiveKind::Zip, HostileArchiveCase::Backslash)
        .expect("build ZIP fixture");
    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/out")
            .file_with_content("/alpha.zip", zip)
            .file_with_content("/beta.tar.gz", read(&tar_source, "/beta.tar.gz"))
            .build(),
    );
    let target = path("/out/beta/a.txt");
    vfs.schedule(FaultRule::short_write(PAYLOAD.len() / 2).on_path(&target));
    let engine = Engine::new(Arc::clone(&vfs) as Arc<_>, |_| {});
    let job = engine
        .submit(unpack(
            &["/alpha.zip", "/beta.tar.gz"],
            true,
            false,
            ConflictPolicy::Fail,
        ))
        .expect("submit unpack");
    assert_eq!(engine.wait_terminal(job), Some(JobState::Completed));
    assert!(
        vfs.unfired_faults().is_empty(),
        "{:?}",
        vfs.unfired_faults()
    );
    assert_eq!(read(&vfs, "/out/alpha/file.txt"), PAYLOAD);
    assert_eq!(read(&vfs, "/out/beta/a.txt"), PAYLOAD);
    assert!(vfs.metadata(&path("/out/beta/b.bin")).is_err());
}
