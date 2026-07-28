//! Killing the engine, for real, at every checkpoint.
//!
//! # Why a child process
//!
//! `ARCHITECTURE.md` §8.1 asks for the engine to be killed at each persisted
//! checkpoint and restarted. Nothing inside one process can do that honestly.
//! A panic *unwinds*, which runs `WriteHandle::Drop`, which abandons the
//! staging artefact cleanly — so a crash simulated by panicking would exercise
//! the one path that already works and pass while proving nothing about the
//! case that produces orphans.
//!
//! So the engine runs in a child, and the parent sends `SIGKILL`. No
//! destructors, no unwinding, no cleanup: exactly what a user's machine does
//! when it loses power or when someone reaches for the power button.
//!
//! # Why the kill point is chosen by reading the journal
//!
//! The parent watches the journal file for checkpoint records and kills once
//! it has seen N of them. That is durable, observable state rather than a
//! sleep — and if the child races ahead between the parent seeing N and the
//! signal landing, nothing is lost: the invariants must hold **wherever** it
//! died, which is the whole claim.
//!
//! Unix-only. `SIGKILL` has no portable equivalent, and this is the one test
//! that genuinely needs the un-catchable one.

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::Arc;
use std::time::{Duration, Instant};

use helm_ops::{ConflictPolicy, Engine, JobRequest, JobSpec, Journal};
use helm_vfs::{LocalProvider, VPath};

const FILES: usize = 5;
const SIZE: usize = 400_000;

/// Set in the child, so the same binary knows which side it is.
const ROLE: &str = "HELM_CRASH_CHILD_ROOT";

fn payload(seed: usize) -> Vec<u8> {
    (0..SIZE)
        .map(|i| ((i * 31 + seed * 7 + 11) % 251) as u8)
        .collect()
}

fn vp(path: &str) -> VPath {
    VPath::parse(path).expect("valid test path")
}

fn fixture(root: &Path) {
    std::fs::create_dir_all(root.join("src")).expect("mkdir src");
    std::fs::create_dir_all(root.join("dst")).expect("mkdir dst");
    for n in 0..FILES {
        std::fs::write(root.join("src").join(format!("f{n}.bin")), payload(n)).expect("write");
    }
}

fn copy_all() -> JobRequest {
    JobRequest::Copy {
        sources: (0..FILES).map(|n| vp(&format!("/src/f{n}.bin"))).collect(),
        destination: vp("/dst"),
    }
}

fn open_engine(root: &Path) -> Engine {
    let journal = Journal::open(root.join("queue.jsonl")).expect("journal");
    let provider = Arc::new(LocalProvider::new(root.to_path_buf()));
    Engine::open(provider as Arc<_>, journal, |_| {}).expect("engine")
}

/// The child: run the copy and wait to be killed.
///
/// Deliberately never exits on its own. If the parent's kill never arrives the
/// parent's own deadline fails the test, which is a better failure than a
/// child that quietly finished and made the run look like a crash.
#[test]
#[ignore = "spawned by the parent test; not a test on its own"]
fn crash_child() {
    let Ok(root) = std::env::var(ROLE) else {
        return;
    };
    let root = PathBuf::from(root);
    let engine = open_engine(&root);
    let id = engine
        .submit(JobSpec::new(copy_all(), ConflictPolicy::Fail))
        .expect("submit");
    engine.resume_recovered();
    engine.wait(id);
    // Finished without being killed: hold still so the parent's assertions run
    // against a settled medium rather than a moving one.
    loop {
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn spawn_child(root: &Path) -> Child {
    Command::new(std::env::current_exe().expect("test binary"))
        .args(["--exact", "crash_child", "--ignored", "--nocapture"])
        .env(ROLE, root)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("spawn the child engine")
}

/// How many checkpoints the journal has recorded so far.
fn checkpoints(root: &Path) -> usize {
    std::fs::read_to_string(root.join("queue.jsonl"))
        .map(|text| text.matches("\"Finished\"").count())
        .unwrap_or(0)
}

/// Staging artefacts really present under `dst`, read with `std::fs`.
///
/// Beneath the VFS on purpose: `LocalProvider` hides these from its own
/// listing (ADR-0014), so this is the only vantage point from which an orphan
/// is visible at all.
fn artefacts(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(root.join("dst"))
        .map(|entries| {
            entries
                .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
                .filter(|name| name.starts_with(".helm-staging."))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// Every destination is the complete source or is absent. Nothing else.
fn assert_sound(root: &Path, what: &str) {
    for entry in std::fs::read_dir(root.join("dst")).expect("read_dir") {
        let entry = entry.expect("entry");
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(".helm-staging.") {
            continue;
        }
        let n: usize = name
            .trim_start_matches('f')
            .trim_end_matches(".bin")
            .parse()
            .unwrap_or_else(|_| panic!("{what}: {name} is not a name the job could create"));
        assert_eq!(
            std::fs::read(entry.path()).expect("read"),
            payload(n),
            "{what}: {name} is present but is not the complete source — a \
             partial file wearing a real name is the outcome this change \
             exists to prevent"
        );
    }
}

fn wait_until(what: &str, mut predicate: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while !predicate() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The whole point: kill at each checkpoint in turn, and assert the invariants
/// after every one.
#[test]
fn killing_the_engine_at_every_checkpoint_leaves_the_medium_sound() {
    for target in 0..FILES {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        fixture(root);

        let mut child = spawn_child(root);
        wait_until(&format!("checkpoint {target}"), || {
            checkpoints(root) >= target
        });
        child.kill().expect("kill the child");
        let status = child.wait().expect("reap");
        assert!(
            !status.success(),
            "the child must have been killed, not have exited on its own"
        );

        let what = format!("killed at checkpoint {target}");
        assert_sound(root, &what);

        // Recovery, then the invariants again — this time with nothing left
        // over at all.
        let engine = open_engine(root);
        assert!(
            artefacts(root).is_empty(),
            "{what}: recovery must remove what the kill left, found {:?}",
            artefacts(root)
        );
        assert_sound(root, &format!("{what}, after recovery"));

        // And the work finishes. Either the queue recovered a job and resumes
        // it, or the kill landed before the submission was durable and there
        // is nothing to resume — in which case the user asks again. Both are
        // legitimate restarts, and both must end with the whole tree copied.
        engine.resume_recovered();
        for job in engine.jobs() {
            engine.wait(job.id);
        }
        if engine.jobs().is_empty() {
            let id = engine
                .submit(JobSpec::new(copy_all(), ConflictPolicy::Fail))
                .expect("submit");
            engine.resume_recovered();
            engine.wait(id);
        }
        drop(engine);

        for n in 0..FILES {
            assert_eq!(
                std::fs::read(root.join("dst").join(format!("f{n}.bin"))).expect("read"),
                payload(n),
                "{what}: the resumed job must finish what the kill interrupted"
            );
        }
        assert!(artefacts(root).is_empty(), "{what}: after the resume");
    }
}

/// The kill must not unwind, and this is how that is known.
///
/// A crash simulated by panicking would run `WriteHandle::Drop`, which
/// abandons the staging artefact cleanly — and every assertion about recovery
/// removing one would pass without recovery doing anything at all. So the
/// artefact is asserted **present before recovery runs**. If this ever stops
/// finding one, the kill has become a tidy shutdown and the rest of this file
/// has quietly stopped testing anything.
#[test]
fn a_killed_engine_leaves_an_artefact_that_only_recovery_removes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    fixture(root);

    let mut child = spawn_child(root);
    // Wait until a write is genuinely in flight: the journal has recorded the
    // intent, and the artefact it names is on disk.
    wait_until("a staging artefact to appear", || {
        !artefacts(root).is_empty()
    });
    let before = artefacts(root);
    child.kill().expect("kill");
    child.wait().expect("reap");

    assert!(
        !artefacts(root).is_empty(),
        "the kill must leave the artefact standing: it did not unwind, so \
         nothing ran to clean it up. Found none, which means this test — and \
         every recovery assertion resting on it — is proving nothing"
    );
    assert_eq!(artefacts(root), before);

    let _engine = open_engine(root);
    assert!(
        artefacts(root).is_empty(),
        "recovery is the only thing that removes it, and it must"
    );
}

/// A second, unrelated in-flight write in the same directory survives
/// recovery. Cleaning up after a dead job must be safe to run while a live one
/// is still working.
#[test]
fn recovery_after_a_kill_leaves_another_writers_artefact_alone() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    fixture(root);

    let mut child = spawn_child(root);
    wait_until("a staging artefact to appear", || {
        !artefacts(root).is_empty()
    });
    child.kill().expect("kill");
    child.wait().expect("reap");
    assert!(!artefacts(root).is_empty());

    // Somebody else's write, in flight, under a tag this queue never issued.
    let provider = LocalProvider::new(root.to_path_buf());
    let mut theirs = helm_vfs::VfsProvider::write(
        &provider,
        &vp("/dst/theirs.bin"),
        helm_vfs::WriteOptions {
            staging_tag: Some(helm_vfs::StagingTag::new("another-process").expect("tag")),
        },
    )
    .expect("write");
    theirs.write_all(b"still working").expect("bytes");

    let _engine = open_engine(root);
    let survivors = artefacts(root);
    assert_eq!(
        survivors.len(),
        1,
        "exactly the other writer's artefact must survive, found {survivors:?}"
    );
    assert!(survivors[0].contains("another-process"));

    // And it can still publish, which is the property that matters.
    theirs
        .finish()
        .expect("the untouched write must still publish");
    assert_eq!(
        std::fs::read(root.join("dst/theirs.bin")).expect("read"),
        b"still working"
    );
}

/// A killed queue reopens knowing what it had already done.
#[test]
fn a_killed_queue_reopens_at_its_last_checkpoint() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    fixture(root);

    let mut child = spawn_child(root);
    wait_until("two checkpoints", || checkpoints(root) >= 2);
    child.kill().expect("kill");
    child.wait().expect("reap");
    let recorded = checkpoints(root);

    let engine = open_engine(root);
    let job = engine.jobs().into_iter().next().expect("one job");
    assert_eq!(
        job.progress.items_done, recorded as u64,
        "the reopened queue must agree with the journal about how far it got"
    );
    assert!(!job.state.is_terminal(), "and must still have work to do");
}
