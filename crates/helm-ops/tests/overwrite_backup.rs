//! Durable overwrite-backup ordering at the engine/provider boundary.

#![allow(clippy::expect_used)]

use std::sync::{Arc, Mutex};

use helm_ops::{
    scan, BackupCheckpoint, BackupOwnership, BackupState, ConflictPolicy, Control, Engine,
    Executed, ItemContext, JobRequest, JobSpec, JobState, Journal, OverwriteBackupContext,
    ProviderIdentity,
};
use helm_platform::trash::FakeTrash;
use helm_testkit::{FakeVfs, FaultRule, OpKind};
use helm_vfs::{DeleteMode, UndoBackupTag, VPath, VfsError, VfsProvider};

fn path(value: &str) -> VPath {
    VPath::parse(value).expect("valid test path")
}

fn read(vfs: &FakeVfs, value: &str) -> Vec<u8> {
    vfs.read(&path(value))
        .expect("open file")
        .read_to_end()
        .expect("read file")
}

#[test]
fn default_open_overwrites_without_claiming_backup_ownership() {
    let directory = tempfile::tempdir().expect("tempdir");
    let journal_path = directory.path().join("queue.jsonl");
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/source.txt", b"new bytes".to_vec())
            .dir("/destination")
            .file_with_content("/destination/source.txt", b"old bytes".to_vec())
            .build(),
    );
    let journal = Journal::open(&journal_path).expect("open journal");
    let engine = Engine::open(Arc::clone(&vfs) as Arc<_>, journal, |_| {}).expect("open engine");

    let job = engine
        .submit(JobSpec::new(
            JobRequest::Copy {
                sources: vec![path("/source.txt")],
                destination: path("/destination"),
            },
            ConflictPolicy::Overwrite,
        ))
        .expect("submit overwrite");
    assert_eq!(engine.wait(job), Some(JobState::Completed));
    drop(engine);

    assert_eq!(read(&vfs, "/destination/source.txt"), b"new bytes");
    let recovered = helm_ops::replay(&journal_path).expect("replay journal");
    assert!(recovered.pending_backups.is_empty());
    let journal_text = std::fs::read_to_string(&journal_path).expect("read journal");
    assert!(!journal_text.contains("BackupOwned"));
    assert!(!journal_text.contains("engine-vfs"));
}

#[test]
fn overwrite_publishes_only_after_the_exact_old_entry_is_durably_owned_and_stashed() {
    let directory = tempfile::tempdir().expect("tempdir");
    let journal_path = directory.path().join("queue.jsonl");
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/source.txt", b"new bytes".to_vec())
            .dir("/destination")
            .file_with_content("/destination/source.txt", b"old bytes".to_vec())
            .build(),
    );
    let journal = Journal::open(&journal_path).expect("open journal");
    let engine = Engine::open(Arc::clone(&vfs) as Arc<_>, journal, |_| {})
        .expect("open engine")
        .with_provider_identity(ProviderIdentity::new("fake:backup-test-root"));

    let job = engine
        .submit(JobSpec::new(
            JobRequest::Copy {
                sources: vec![path("/source.txt")],
                destination: path("/destination"),
            },
            ConflictPolicy::Overwrite,
        ))
        .expect("submit overwrite");
    assert_eq!(engine.wait(job), Some(JobState::Completed));
    drop(engine);

    assert_eq!(read(&vfs, "/destination/source.txt"), b"new bytes");
    let recovered = helm_ops::replay(&journal_path).expect("replay journal");
    assert_eq!(recovered.pending_backups.len(), 1);
    let backup = &recovered.pending_backups[0];
    assert_eq!(backup.state, BackupState::Published);
    assert_eq!(
        backup.ownership.destination().provider().as_str(),
        "fake:backup-test-root"
    );
    assert_eq!(
        backup.ownership.destination().path(),
        &path("/destination/source.txt")
    );

    vfs.delete(&path("/destination/source.txt"), DeleteMode::Single)
        .expect("remove replacement for assertion");
    vfs.restore_undo_backup(
        backup.ownership.destination().path(),
        backup.ownership.tag(),
    )
    .expect("restore exact recorded backup");
    assert_eq!(read(&vfs, "/destination/source.txt"), b"old bytes");
}

#[test]
fn stash_failure_leaves_old_bytes_and_only_a_recorded_exact_ownership() {
    let directory = tempfile::tempdir().expect("tempdir");
    let journal_path = directory.path().join("queue.jsonl");
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/source.txt", b"new bytes".to_vec())
            .dir("/destination")
            .file_with_content("/destination/source.txt", b"old bytes".to_vec())
            .build(),
    );
    vfs.schedule(
        FaultRule::fail(
            OpKind::StashUndoBackup,
            VfsError::Io {
                message: "stash refused".to_owned(),
            },
        )
        .on_path(&path("/destination/source.txt")),
    );
    let journal = Journal::open(&journal_path).expect("open journal");
    let engine = Engine::open(Arc::clone(&vfs) as Arc<_>, journal, |_| {})
        .expect("open engine")
        .with_provider_identity(ProviderIdentity::new("fake:backup-test-root"));

    let job = engine
        .submit(JobSpec::new(
            JobRequest::Copy {
                sources: vec![path("/source.txt")],
                destination: path("/destination"),
            },
            ConflictPolicy::Overwrite,
        ))
        .expect("submit overwrite");
    assert_eq!(engine.wait(job), Some(JobState::CompletedWithErrors));
    drop(engine);

    assert_eq!(read(&vfs, "/destination/source.txt"), b"old bytes");
    let recovered = helm_ops::replay(&journal_path).expect("replay journal");
    assert_eq!(recovered.pending_backups.len(), 1);
    let backup = &recovered.pending_backups[0];
    assert_eq!(backup.state, BackupState::Recorded);
    assert_eq!(
        backup.ownership.destination().path(),
        &path("/destination/source.txt")
    );

    vfs.delete(&path("/destination/source.txt"), DeleteMode::Single)
        .expect("remove old public bytes for absence assertion");
    assert!(matches!(
        vfs.restore_undo_backup(
            backup.ownership.destination().path(),
            backup.ownership.tag(),
        ),
        Err(VfsError::NotFound { .. })
    ));
}

#[test]
fn publication_failure_leaves_old_bytes_in_the_exact_durably_stashed_backup() {
    let directory = tempfile::tempdir().expect("tempdir");
    let journal_path = directory.path().join("queue.jsonl");
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/source.txt", b"new bytes".to_vec())
            .dir("/destination")
            .file_with_content("/destination/source.txt", b"old bytes".to_vec())
            .build(),
    );
    vfs.schedule(
        FaultRule::fail(
            OpKind::Write,
            VfsError::Io {
                message: "publication refused".to_owned(),
            },
        )
        .on_path(&path("/destination/source.txt")),
    );
    let journal = Journal::open(&journal_path).expect("open journal");
    let engine = Engine::open(Arc::clone(&vfs) as Arc<_>, journal, |_| {})
        .expect("open engine")
        .with_provider_identity(ProviderIdentity::new("fake:backup-test-root"));

    let job = engine
        .submit(JobSpec::new(
            JobRequest::Copy {
                sources: vec![path("/source.txt")],
                destination: path("/destination"),
            },
            ConflictPolicy::Overwrite,
        ))
        .expect("submit overwrite");
    assert_eq!(engine.wait(job), Some(JobState::CompletedWithErrors));
    drop(engine);

    assert!(
        vfs.metadata(&path("/destination/source.txt")).is_err(),
        "failed publication must not put partial or new bytes at the destination"
    );
    let recovered = helm_ops::replay(&journal_path).expect("replay journal");
    assert_eq!(recovered.pending_backups.len(), 1);
    let backup = &recovered.pending_backups[0];
    assert_eq!(backup.state, BackupState::Stashed);

    vfs.restore_undo_backup(
        backup.ownership.destination().path(),
        backup.ownership.tag(),
    )
    .expect("restore exact recorded backup");
    assert_eq!(read(&vfs, "/destination/source.txt"), b"old bytes");
}

#[test]
fn ownership_journal_failure_happens_before_stash_and_preserves_old_bytes() {
    let vfs = FakeVfs::builder()
        .file_with_content("/source.txt", b"new bytes".to_vec())
        .dir("/destination")
        .file_with_content("/destination/source.txt", b"old bytes".to_vec())
        .build();
    let spec = JobSpec::new(
        JobRequest::Copy {
            sources: vec![path("/source.txt")],
            destination: path("/destination"),
        },
        ConflictPolicy::Overwrite,
    );
    let plan = scan(&vfs, &spec).expect("scan overwrite");
    let ownership = BackupOwnership::new(
        helm_api::JobId::new(80),
        0,
        helm_ops::EffectPath::new(
            ProviderIdentity::new("fake:backup-test-root"),
            path("/destination/source.txt"),
        ),
        UndoBackupTag::new("ownership-write-fails").expect("valid tag"),
    );
    let checkpoints = Mutex::new(Vec::new());
    let fail_ownership =
        |checkpoint: BackupCheckpoint, _ownership: &BackupOwnership| -> Result<(), VfsError> {
            checkpoints
                .lock()
                .expect("checkpoint lock")
                .push(checkpoint);
            Err(VfsError::Io {
                message: "journal sync refused".to_owned(),
            })
        };
    let trash = FakeTrash::new();
    let outcome = helm_ops::execute(
        &plan.items()[0],
        &ItemContext {
            provider: &vfs,
            policy: ConflictPolicy::Overwrite,
            control: Control::default(),
            progress: None,
            staging_tag: None,
            on_copy_path: None,
            force_generic_copy: false,
            trash: &trash,
            overwrite_backup: Some(OverwriteBackupContext {
                ownership: ownership.clone(),
                checkpoint: &fail_ownership,
            }),
        },
    );

    assert!(matches!(outcome, Executed::Failed(VfsError::Io { .. })));
    assert_eq!(
        *checkpoints.lock().expect("checkpoint lock"),
        vec![BackupCheckpoint::Owned]
    );
    assert_eq!(read(&vfs, "/destination/source.txt"), b"old bytes");

    vfs.delete(&path("/destination/source.txt"), DeleteMode::Single)
        .expect("remove public old bytes for absence assertion");
    assert!(matches!(
        vfs.restore_undo_backup(ownership.destination().path(), ownership.tag()),
        Err(VfsError::NotFound { .. })
    ));
}

#[test]
fn no_collision_skip_and_refusal_create_no_backup_ownership() {
    for (name, policy, occupied, expected_state) in [
        (
            "no-collision",
            ConflictPolicy::Overwrite,
            false,
            JobState::Completed,
        ),
        (
            "skip",
            ConflictPolicy::Skip,
            true,
            JobState::CompletedWithErrors,
        ),
        (
            "refusal",
            ConflictPolicy::Fail,
            true,
            JobState::CompletedWithErrors,
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        let journal_path = directory.path().join("queue.jsonl");
        let mut builder = FakeVfs::builder()
            .file_with_content("/source.txt", b"new bytes".to_vec())
            .dir("/destination");
        if occupied {
            builder = builder.file_with_content("/destination/source.txt", b"old bytes".to_vec());
        }
        let vfs = Arc::new(builder.build());
        let journal = Journal::open(&journal_path).expect("open journal");
        let engine = Engine::open(Arc::clone(&vfs) as Arc<_>, journal, |_| {})
            .expect("open engine")
            .with_provider_identity(ProviderIdentity::new("fake:backup-test-root"));
        let job = engine
            .submit(JobSpec::new(
                JobRequest::Copy {
                    sources: vec![path("/source.txt")],
                    destination: path("/destination"),
                },
                policy,
            ))
            .expect("submit copy");
        assert_eq!(engine.wait(job), Some(expected_state), "case {name}");
        drop(engine);

        let recovered = helm_ops::replay(&journal_path).expect("replay journal");
        assert!(
            recovered.pending_backups.is_empty(),
            "case {name} must not claim backup ownership"
        );
        if occupied {
            assert_eq!(
                read(&vfs, "/destination/source.txt"),
                b"old bytes",
                "case {name} must preserve the existing destination"
            );
        } else {
            assert_eq!(
                read(&vfs, "/destination/source.txt"),
                b"new bytes",
                "case {name} must publish without creating a backup"
            );
        }
    }
}

#[test]
fn crash_after_publication_before_its_checkpoint_recovers_conservatively_as_stashed() {
    let directory = tempfile::tempdir().expect("tempdir");
    let journal_path = directory.path().join("queue.jsonl");
    let vfs = Arc::new(
        FakeVfs::builder()
            .file_with_content("/source.txt", b"new bytes".to_vec())
            .dir("/destination")
            .file_with_content("/destination/source.txt", b"old bytes".to_vec())
            .build(),
    );
    let journal = Journal::open(&journal_path).expect("open journal");
    let engine = Engine::open(Arc::clone(&vfs) as Arc<_>, journal, |_| {})
        .expect("open engine")
        .with_provider_identity(ProviderIdentity::new("fake:backup-test-root"));
    let job = engine
        .submit(JobSpec::new(
            JobRequest::Copy {
                sources: vec![path("/source.txt")],
                destination: path("/destination"),
            },
            ConflictPolicy::Overwrite,
        ))
        .expect("submit overwrite");
    assert_eq!(engine.wait(job), Some(JobState::Completed));
    drop(engine);
    assert_eq!(read(&vfs, "/destination/source.txt"), b"new bytes");

    let text = std::fs::read_to_string(&journal_path).expect("read journal");
    let durable_before_publication_checkpoint = text
        .lines()
        .take_while(|line| !line.contains("\"BackupPublished\""))
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(
        &journal_path,
        format!("{durable_before_publication_checkpoint}\n"),
    )
    .expect("truncate at crash boundary");

    let recovered = helm_ops::replay(&journal_path).expect("replay journal");
    assert_eq!(recovered.pending_backups.len(), 1);
    let backup = &recovered.pending_backups[0];
    assert_eq!(backup.state, BackupState::Stashed);
    vfs.delete(&path("/destination/source.txt"), DeleteMode::Single)
        .expect("remove replacement for restore assertion");
    vfs.restore_undo_backup(
        backup.ownership.destination().path(),
        backup.ownership.tag(),
    )
    .expect("restore exact backup after conservative recovery");
    assert_eq!(read(&vfs, "/destination/source.txt"), b"old bytes");
}
