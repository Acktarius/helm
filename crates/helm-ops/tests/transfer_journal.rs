#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::parallel_support::vp;
use crate::transfer_rate_limit::SteppedClock;
use helm_ops::{
    Clock, ConflictPolicy, ElapsedTime, Engine, ErrorPolicy, FilterCounts, JobRequest, JobSpec,
    JobState, Journal, TransferFilter, TransferOptions, MIN_TRANSFER_SPEED_LIMIT,
};
use helm_testkit::{FakeVfs, FaultRule, OpKind};
use helm_vfs::{DeleteMode, LocalProvider, VfsProvider};

const RATE: u64 = MIN_TRANSFER_SPEED_LIMIT;
const TARGET: &str = "/dst/source";

fn open_fake(root: &Path, vfs: &Arc<FakeVfs>) -> Engine {
    Engine::open(
        vfs.clone(),
        Journal::open(root.join("queue")).unwrap(),
        |_| {},
    )
    .unwrap()
}

fn copy_exact(policy: ConflictPolicy, options: TransferOptions) -> JobSpec {
    JobSpec::new(
        JobRequest::CopyTo {
            source: vp("/source"),
            target: vp(TARGET),
        },
        policy,
    )
    .with_error_policy(ErrorPolicy::Continue)
    .with_transfer_options(options)
}

fn copy_filtered() -> JobSpec {
    JobSpec::new(
        JobRequest::Copy {
            sources: vec![vp("/src")],
            destination: vp("/dst"),
        },
        ConflictPolicy::Fail,
    )
    .with_error_policy(ErrorPolicy::Continue)
    .with_transfer_options(TransferOptions {
        filter: Some(TransferFilter {
            include: vec!["*.keep".into()],
            ..TransferFilter::default()
        }),
        verify: true,
        speed_limit: Some(RATE),
    })
}

fn filtered_fixture(payload: &[u8]) -> Arc<FakeVfs> {
    Arc::new(
        FakeVfs::builder()
            .dir("/dst")
            .dir("/src")
            .file_with_content("/src/data.keep", payload)
            .file_with_content("/src/omit.tmp", b"omit")
            .build(),
    )
}

#[test]
fn resumes_stored_plan_with_filter_counts_verification_and_latest_limit() {
    let dir = tempfile::tempdir().unwrap();
    let payload = vec![47; (6 * RATE) as usize];
    let vfs = filtered_fixture(&payload);
    let engine = open_fake(dir.path(), &vfs).with_clock(SteppedClock::new());
    let (rule, gate) = FaultRule::hang(OpKind::StagedReadback);
    vfs.schedule(rule.on_path(&vp("/dst/src/data.keep")));
    let spec = copy_filtered();
    let job = engine.submit(spec.clone()).unwrap();
    let entered = gate.wait_until_entered(Duration::from_secs(5));
    let rate = 2 * RATE;
    let update = engine.set_job_speed_limit(job, Some(rate));
    let scans = vfs.call_count(OpKind::List);
    let readback_before_resume = vfs.staged_readback_bytes();
    drop(engine);
    gate.release();
    assert!(entered);
    update.unwrap();

    let engine = open_fake(dir.path(), &vfs).with_clock(SteppedClock::new());
    let mut expected = spec.transfer_options;
    expected.speed_limit = Some(rate);
    let job_before_resume = engine.job(job).unwrap();
    assert_eq!(job_before_resume.transfer_options, expected);
    assert_eq!(
        job_before_resume.filter_counts,
        Some(FilterCounts {
            files_excluded: ["/src/omit.tmp"].len() as u64,
            ..FilterCounts::default()
        })
    );
    engine.resume_recovered();
    assert_eq!(engine.wait(job), Some(JobState::Completed));
    assert_eq!(vfs.call_count(OpKind::List), scans);
    assert_eq!(
        vfs.staged_readback_bytes() - readback_before_resume,
        payload.len() as u64
    );
    assert_eq!(
        vfs.metadata(&vp("/dst/src/data.keep")).unwrap().size,
        payload.len() as u64
    );
    assert!(vfs.metadata(&vp("/dst/src/omit.tmp")).is_err());
    let burst = RATE.max(rate / 4);
    let elapsed = Duration::from_secs_f64((2 * payload.len() as u64 - burst) as f64 / rate as f64);
    let observed = engine.observation(job).unwrap();
    assert_eq!(observed.timing.elapsed, ElapsedTime::Known(elapsed));
    assert_eq!(observed.verified_files, ["/src/data.keep"].len() as u64);
}

#[test]
fn deferred_import_recovers_filter_and_a_cleared_limit() {
    let dir = tempfile::tempdir().unwrap();
    let vfs = filtered_fixture(b"kept");
    let engine = open_fake(dir.path(), &vfs);
    let (rule, gate) = FaultRule::hang(OpKind::List);
    vfs.schedule(rule.on_path(&vp("/src")));
    let spec = copy_filtered();
    let job = engine.submit_deferred(spec.clone()).unwrap();
    let entered = gate.wait_until_entered(Duration::from_secs(5));
    let update = engine.set_job_speed_limit(job, None);
    drop(engine);
    gate.release();
    assert!(entered);
    update.unwrap();

    // Reopen against the same source tree with a fresh fault schedule.
    let vfs = filtered_fixture(b"kept");
    let engine = open_fake(dir.path(), &vfs);
    let mut expected = spec.transfer_options;
    expected.speed_limit = None;
    assert_eq!(engine.job(job).unwrap().transfer_options, expected);
    let (rule, gate) = FaultRule::hang(OpKind::List);
    vfs.schedule(rule.on_path(&vp("/src")));
    engine.resume_recovered();
    let entered = gate.wait_until_entered(Duration::from_secs(5));
    expected.speed_limit = Some(3 * RATE);
    let update = engine.set_job_speed_limit(job, expected.speed_limit);
    gate.release();
    assert!(entered);
    update.unwrap();
    assert_eq!(engine.wait(job), Some(JobState::Completed));
    assert!(vfs.metadata(&vp("/dst/src/data.keep")).is_ok());
    assert!(vfs.metadata(&vp("/dst/src/omit.tmp")).is_err());
    assert_eq!(
        engine
            .job(job)
            .unwrap()
            .filter_counts
            .unwrap()
            .files_excluded,
        ["/src/omit.tmp"].len() as u64
    );
    drop(engine);
    let engine = open_fake(dir.path(), &vfs);
    assert_eq!(engine.job(job).unwrap().transfer_options, expected);
    assert!(engine.job(job).unwrap().filter_counts.is_some());
}

#[test]
fn previous_format_resumes_with_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("queue");
    let legacy = concat!(
        "{\"Version\":9}\n",
        "{\"Submitted\":{\"job\":41,\"request\":{\"Copy\":{\"sources\":[{\"segments\":[\"source\"],\"exact\":true}],\"destination\":{\"segments\":[\"dst\"],\"exact\":true}}},\"conflict\":\"Fail\",\"error\":\"Continue\"}}\n",
        "{\"Item\":{\"job\":41,\"action\":\"CopyFile\",\"source\":{\"segments\":[\"source\"],\"exact\":true},\"target\":{\"segments\":[\"dst\",\"source\"],\"exact\":true},\"bytes\":4,\"guarded\":false}}\n",
        "{\"Planned\":{\"job\":41}}\n",
    );
    fs::write(&path, legacy).unwrap();
    let payload = b"data";
    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/dst")
            .file_with_content("/source", payload)
            .build(),
    );
    let engine = open_fake(dir.path(), &vfs);
    let job = engine.jobs().pop().unwrap();
    assert_eq!(job.transfer_options, TransferOptions::default());
    assert_eq!(job.filter_counts, None);
    assert_eq!(fs::read_to_string(&path).unwrap(), legacy);
    engine.resume_recovered();
    assert_eq!(engine.wait(job.id), Some(JobState::Completed));
    assert_eq!(
        vfs.metadata(&vp(TARGET)).unwrap().size,
        payload.len() as u64
    );
    assert_eq!(vfs.staged_readback_bytes(), 0);
    assert!(!fs::read_to_string(&path)
        .unwrap()
        .contains("\"Version\":10"));
}

struct StopDuringReadback {
    root: std::path::PathBuf,
    clock: Arc<SteppedClock>,
}

impl Clock for StopDuringReadback {
    fn now(&self) -> Instant {
        self.clock.now()
    }

    fn wait_for_transfer(&self, deadline: Instant, wait: &mut dyn FnMut(Duration)) {
        // With two minimum-rate chunks and a one-chunk burst, the first
        // wait is in the copy and the second is in staged read-back.
        if self.now() - self.clock.base == Duration::from_secs(1) {
            fs::write(self.root.join("reading"), b"reading").unwrap();
            loop {
                std::thread::park();
            }
        }
        self.clock.wait_for_transfer(deadline, wait);
    }
}

fn open_local(root: &Path) -> Engine {
    Engine::open(
        Arc::new(LocalProvider::new(root.to_path_buf())),
        Journal::open(root.join("queue")).unwrap(),
        |_| {},
    )
    .unwrap()
}

fn staging_files(root: &Path) -> usize {
    fs::read_dir(root.join("dst"))
        .unwrap()
        .filter(|entry| {
            entry
                .as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".helm-staging.")
        })
        .count()
}

#[test]
#[ignore = "spawned by the read-back crash test"]
fn readback_child() {
    let root = std::path::PathBuf::from(std::env::var_os("HELM_TRANSFER_READBACK_ROOT").unwrap());
    let engine = open_local(&root).with_clock(Arc::new(StopDuringReadback {
        root,
        clock: SteppedClock::new(),
    }));
    let job = engine
        .submit(copy_exact(
            ConflictPolicy::Overwrite,
            TransferOptions {
                verify: true,
                speed_limit: Some(RATE),
                ..TransferOptions::default()
            },
        ))
        .unwrap();
    engine.wait(job);
}

#[test]
fn kill_during_readback_leaves_destination_unchanged_and_rechecks_after_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let payload = vec![17; (2 * RATE) as usize];
    let occupant = b"prior destination";
    fs::write(root.join("source"), &payload).unwrap();
    fs::create_dir(root.join("dst")).unwrap();
    fs::write(root.join("dst/source"), occupant).unwrap();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "transfer_journal::readback_child", "--ignored"])
        .env("HELM_TRANSFER_READBACK_ROOT", root)
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !root.join("reading").exists() && Instant::now() < deadline {
        if let Some(status) = child.try_wait().unwrap() {
            panic!("child exited before read-back: {status}");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(root.join("reading").exists());
    assert_eq!(fs::read(root.join("dst/source")).unwrap(), occupant);
    assert_eq!(staging_files(root), [TARGET].len());
    let engine = open_local(root).with_clock(SteppedClock::new());
    assert_eq!(fs::read(root.join("dst/source")).unwrap(), occupant);
    assert_eq!(staging_files(root), 0);
    let job = engine.jobs()[0].id;
    engine.resume_recovered();
    assert_eq!(engine.wait(job), Some(JobState::Completed));
    assert_eq!(fs::read(root.join("dst/source")).unwrap(), payload);
    assert_eq!(staging_files(root), 0);
    assert_eq!(
        engine.observation(job).unwrap().verified_files,
        [TARGET].len() as u64
    );
}

#[test]
fn verified_publication_survives_a_crash_before_finished() {
    let dir = tempfile::tempdir().unwrap();
    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/dst")
            .file_with_content("/source", b"verified")
            .build(),
    );
    let engine = open_fake(dir.path(), &vfs);
    let job = engine
        .submit(copy_exact(
            ConflictPolicy::Fail,
            TransferOptions {
                verify: true,
                ..TransferOptions::default()
            },
        ))
        .unwrap();
    assert_eq!(engine.wait(job), Some(JobState::Completed));
    drop(engine);
    let path = dir.path().join("queue");
    let text = fs::read_to_string(&path).unwrap();
    let first_finish = text.find("{\"Finished\":").unwrap();
    fs::write(&path, &text[..first_finish]).unwrap();
    vfs.delete(&vp("/source"), DeleteMode::Single).unwrap();
    let staged_before = vfs.call_count(OpKind::StagedReadback);
    let engine = open_fake(dir.path(), &vfs);
    engine.resume_recovered();
    assert_eq!(engine.wait(job), Some(JobState::Completed));
    assert_eq!(vfs.call_count(OpKind::StagedReadback), staged_before);
    assert_eq!(
        engine.observation(job).unwrap().verified_files,
        [TARGET].len() as u64
    );
}
