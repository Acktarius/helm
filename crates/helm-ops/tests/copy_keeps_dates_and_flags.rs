//! A copy carries the source's modified time and, on Windows, its read-only,
//! hidden and system flags, whichever way the bytes travel (F3): a parallel
//! batch of small files, the platform's own copy, a verified or throttled
//! stream, or a move to another drive.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use helm_ops::{
    ConflictPolicy, Engine, JobRequest, JobSpec, JobState, Journal, ProviderIdentity,
    TransferOptions,
};
use helm_platform::file_attrs::{read_windows_attrs, set_windows_attrs, WindowsAttrsPatch};
use helm_vfs::{LocalProvider, MountTable, MountedProvider, VPath, VfsProvider};

/// Small (batched read + write), past the small-file limit, and past it by far.
const SIZES: [(&str, usize); 3] = [("small", 5_000), ("medium", 300_000), ("large", 3 << 20)];

/// Sub-second on purpose: whole seconds would hide a rounded copy.
fn old() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::new(1_000_000_000, 123_456_700)
}

fn flag(path: &Path, read_only: bool, hidden: bool) {
    if cfg!(windows) {
        let patch = WindowsAttrsPatch {
            read_only: Some(read_only),
            hidden: Some(hidden),
            archive: None,
        };
        set_windows_attrs(path, patch).expect("set flags");
    }
}

struct Fixture {
    engine: Engine,
    from: tempfile::TempDir,
    to: tempfile::TempDir,
    /// Undo needs a saved queue.
    _queue: tempfile::TempDir,
    sources: Vec<VPath>,
    names: Vec<String>,
}

impl Fixture {
    /// Two separate mounts, so a move between them copies and then deletes.
    fn new() -> Self {
        let (from, to) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let mut names = Vec::new();
        for (size, bytes) in SIZES {
            for (kind, read_only, hidden) in [
                ("plain", false, false),
                ("locked", true, false),
                ("hidden", false, true),
            ] {
                let name = format!("{size}-{kind}");
                let path = from.path().join(&name);
                fs::write(&path, vec![7; bytes]).unwrap();
                let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
                file.set_modified(old()).unwrap();
                drop(file);
                flag(&path, read_only, hidden);
                names.push(name);
            }
        }
        let mut mounts = MountTable::new();
        for (at, root) in [("/from", &from), ("/to", &to)] {
            let provider = LocalProvider::new(root.path().to_path_buf());
            mounts.mount(VPath::parse(at).unwrap(), Arc::new(provider));
        }
        let queue = tempfile::tempdir().unwrap();
        let journal = Journal::open(queue.path().join("queue.jsonl")).unwrap();
        let provider = MountedProvider::new(mounts);
        let identity = provider.stable_undo_identity().expect("local identity");
        Self {
            engine: Engine::open_with_provider_identity(
                Arc::new(provider),
                ProviderIdentity::new(identity),
                journal,
                |_| {},
            )
            .unwrap(),
            sources: names
                .iter()
                .map(|name| VPath::parse(&format!("/from/{name}")).unwrap())
                .collect(),
            from,
            to,
            _queue: queue,
            names,
        }
    }

    fn run(&self, request: JobRequest, options: TransferOptions) -> Option<JobState> {
        let spec = JobSpec::new(request, ConflictPolicy::Fail).with_transfer_options(options);
        let id = self.engine.submit(spec).expect("submit");
        let state = self.engine.wait(id);
        let failures = self.engine.failures(id, 0, 20).expect("failures");
        assert_eq!(failures.total, 0, "{:?}", failures.failures);
        state
    }

    fn copy(&self) -> JobRequest {
        JobRequest::Copy {
            sources: self.sources.clone(),
            destination: VPath::parse("/to").unwrap(),
        }
    }

    fn assert_carried(&self, way: &str) {
        for name in &self.names {
            let path = self.to.path().join(name);
            let modified = fs::metadata(&path).unwrap().modified().unwrap();
            assert_eq!(modified, old(), "{way}: {name} keeps its modified time");
            if cfg!(windows) {
                let attrs = read_windows_attrs(&path).unwrap();
                assert_eq!(attrs.read_only, name.ends_with("locked"), "{way}: {name}");
                assert_eq!(attrs.hidden, name.ends_with("hidden"), "{way}: {name}");
            }
        }
    }
}

impl Drop for Fixture {
    /// A read-only file would keep the temporary folder alive.
    fn drop(&mut self) {
        for root in [&self.from, &self.to] {
            for entry in fs::read_dir(root.path()).into_iter().flatten().flatten() {
                flag(&entry.path(), false, false);
            }
        }
    }
}

fn verified() -> TransferOptions {
    TransferOptions {
        verify: true,
        ..TransferOptions::default()
    }
}

#[test]
fn a_copy_keeps_the_modified_time_and_flags() {
    let fixture = Fixture::new();
    let state = fixture.run(fixture.copy(), TransferOptions::default());
    assert_eq!(state, Some(JobState::Completed));
    fixture.assert_carried("copy");
}

#[test]
fn a_verified_copy_keeps_the_modified_time_and_flags() {
    let fixture = Fixture::new();
    let state = fixture.run(fixture.copy(), verified());
    assert_eq!(state, Some(JobState::Completed));
    fixture.assert_carried("verified copy");
}

/// Undo has to be able to remove a read-only copy it created.
#[test]
fn undoing_a_copy_removes_its_read_only_files_too() {
    let fixture = Fixture::new();
    let state = fixture.run(fixture.copy(), verified());
    assert_eq!(state, Some(JobState::Completed));
    let undo = fixture.engine.submit_undo().expect("undo");
    let state = fixture.engine.wait(undo);
    let failures = fixture.engine.failures(undo, 0, 20).unwrap();
    assert_eq!(state, Some(JobState::Completed), "{:?}", failures.failures);
    let left = fs::read_dir(fixture.to.path()).unwrap().count();
    assert_eq!(left, 0, "undo removed every copy");
}

#[test]
fn a_move_to_another_drive_keeps_them_and_removes_the_sources() {
    for (way, options) in [
        ("move", TransferOptions::default()),
        ("verified move", verified()),
    ] {
        let fixture = Fixture::new();
        let request = JobRequest::Move {
            sources: fixture.sources.clone(),
            destination: VPath::parse("/to").unwrap(),
        };
        assert_eq!(fixture.run(request, options), Some(JobState::Completed));
        fixture.assert_carried(way);
        let left = fs::read_dir(fixture.from.path()).unwrap().count();
        assert_eq!(left, 0, "{way}: no source is left behind");
    }
}
