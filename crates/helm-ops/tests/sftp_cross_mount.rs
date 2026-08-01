//! Cross-mount Engine copy: Local ↔ SFTP via MountedProvider.
//!
//! Spec (`operation-engine` delta): a copy whose source and destination resolve
//! to different mounts MUST succeed when one mount is local and the other is
//! an `SftpProvider`, going through the ordinary Engine path — not a side
//! channel. Destination bytes must match the source fixture payload.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;

use helm_ops::{ConflictPolicy, Engine, JobRequest, JobSpec, JobState};
use helm_vfs::sftp_fixture::{FixtureNode, FixtureServer};
use helm_vfs::{LocalProvider, MountTable, MountedProvider, VPath, VfsProvider};

fn vp(path: &str) -> VPath {
    VPath::parse(path).expect("valid test path")
}

/// Payload that is neither all-zero nor one repeated byte, so a provider
/// fabricating content of the right length fails the comparison.
fn payload(len: usize) -> Vec<u8> {
    (0..len).map(|i| ((i * 31 + 7) % 251) as u8).collect()
}

fn read_bytes(vfs: &dyn VfsProvider, path: &str) -> Vec<u8> {
    vfs.read(&vp(path))
        .expect("read must open")
        .read_to_end()
        .expect("read must drain")
}

/// Local TempDir at `/local`, FixtureServer SFTP at `/remote`, shared as one
/// [`MountedProvider`] for Engine submit/wait.
fn cross_mount(
    local_root: &std::path::Path,
    server: &FixtureServer,
) -> Arc<dyn VfsProvider + Send + Sync> {
    let mut table = MountTable::new();
    table.mount(
        vp("/local"),
        Arc::new(LocalProvider::new(local_root.to_path_buf())),
    );
    table.mount(vp("/remote"), Arc::new(server.connect_provider()));
    MountedProvider::new(table).as_provider()
}

#[test]
fn local_to_sftp_copy_settles_with_matching_bytes() {
    let bytes = payload(4_096);
    let local = tempfile::tempdir().expect("local tempdir");
    std::fs::write(local.path().join("payload.bin"), &bytes).expect("seed local");

    let server = FixtureServer::start(&[]);
    let vfs = cross_mount(local.path(), &server);
    let engine = Engine::new(Arc::clone(&vfs), |_| {});

    let id = engine
        .submit(JobSpec::new(
            JobRequest::Copy {
                sources: vec![vp("/local/payload.bin")],
                destination: vp("/remote"),
            },
            ConflictPolicy::Fail,
        ))
        .expect("submit");

    let state = engine.wait(id).expect("terminal or park");
    assert_eq!(
        state,
        JobState::Completed,
        "Local→SFTP copy must settle cleanly, got {state:?}"
    );
    assert!(
        engine.job(id).expect("job").state.is_clean_success(),
        "job summary must be clean success"
    );
    assert_eq!(
        read_bytes(vfs.as_ref(), "/remote/payload.bin"),
        bytes,
        "destination bytes must match the local source payload"
    );
}

#[test]
fn sftp_to_local_copy_settles_with_matching_bytes() {
    // FixtureNode::File needs `'static` bytes — fixed marker, not generated.
    const MARKER: &[u8] = b"sftp-cross-mount-marker-payload-v1";

    let local = tempfile::tempdir().expect("local tempdir");
    let server = FixtureServer::start(&[("payload.bin", FixtureNode::File(MARKER))]);
    let vfs = cross_mount(local.path(), &server);
    let engine = Engine::new(Arc::clone(&vfs), |_| {});

    let id = engine
        .submit(JobSpec::new(
            JobRequest::Copy {
                sources: vec![vp("/remote/payload.bin")],
                destination: vp("/local"),
            },
            ConflictPolicy::Fail,
        ))
        .expect("submit");

    let state = engine.wait(id).expect("terminal or park");
    assert_eq!(
        state,
        JobState::Completed,
        "SFTP→Local copy must settle cleanly, got {state:?}"
    );
    assert!(
        engine.job(id).expect("job").state.is_clean_success(),
        "job summary must be clean success"
    );
    assert_eq!(
        read_bytes(vfs.as_ref(), "/local/payload.bin"),
        MARKER,
        "destination bytes must match the SFTP source fixture"
    );
}
