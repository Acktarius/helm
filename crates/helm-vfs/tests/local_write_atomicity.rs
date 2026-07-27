//! `LocalProvider`'s atomic publish, checked against the **real directory**
//! rather than through the VFS.
//!
//! These tests exist because of a hole the conformance suite structurally
//! cannot cover for this provider. `LocalProvider` stages a write into a file
//! beside the destination and hides it from `list` (see `local_write`), which
//! is what lets it satisfy "no temporary is enumerable at a name a caller
//! could see". The cost is that the suite's
//! `an_abandoned_write_leaves_no_entry_and_no_enumerable_temporary` case is
//! **blind** here: a leaked staging file is invisible to the very listing the
//! case inspects, so the case passes whether or not the file was cleaned up.
//! Demonstrated, not assumed — making `abandon` leak its staging file leaves
//! the whole suite green.
//!
//! So these tests read the directory with `std::fs` directly, underneath the
//! abstraction that does the hiding. Anything asserting a property the
//! provider's own surface conceals has to.
//!
//! Every test owns a `TempDir` and removes it (`AGENTS.md`); nothing here
//! touches a path outside one.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;
use std::path::Path;

use helm_vfs::{LocalProvider, VPath, VfsError, VfsProvider, WriteOptions};
use tempfile::TempDir;

fn vp(path: &str) -> VPath {
    VPath::parse(path).expect("valid test path")
}

fn provider() -> (LocalProvider, TempDir) {
    let dir = tempfile::tempdir().expect("temporary directory");
    (LocalProvider::new(dir.path().to_path_buf()), dir)
}

/// Every name really present in `dir`, staging files included — which is the
/// entire point of reading the directory this way.
fn real_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .expect("read_dir")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

fn write_file(provider: &LocalProvider, path: &str, bytes: &[u8]) {
    let mut handle = provider
        .write(&vp(path), WriteOptions::default())
        .expect("write must open");
    handle.write_all(bytes).expect("write_all");
    handle.finish().expect("finish must publish");
}

const ORIGINAL: &[u8] = b"the original content, comfortably longer than its replacement";

// --------------------------------------------------- staging is real ---

/// The staging file exists on disk during a write, the destination does not,
/// and the VFS shows neither.
///
/// The first half is what makes the rest of this file meaningful: if staging
/// were a no-op, every "no staging file survived" assertion below would pass
/// for the wrong reason.
#[test]
fn a_write_in_flight_stages_on_disk_while_the_destination_does_not_yet_exist() {
    let (provider, dir) = provider();
    write_file(&provider, "/marker.txt", b"marker");

    let mut handle = provider
        .write(&vp("/pending.bin"), WriteOptions::default())
        .expect("write must open");
    handle.write_all(&[7u8; 4096]).expect("bytes are accepted");

    let real = real_names(dir.path());
    assert!(
        real.iter().any(|name| name.starts_with(".helm-staging.")),
        "the write must be staging somewhere on disk, got {real:?}"
    );
    assert!(
        !dir.path().join("pending.bin").exists(),
        "the destination must not exist until the write is published"
    );

    // ...and none of that is visible through the provider.
    assert!(matches!(
        provider.metadata(&vp("/pending.bin")),
        Err(VfsError::NotFound { .. })
    ));
    let listed: Vec<String> = provider
        .list(&vp("/"), Default::default())
        .expect("list")
        .map(|entry| entry.expect("entry").name.display())
        .collect();
    assert_eq!(
        listed,
        vec!["marker.txt".to_owned()],
        "neither the destination nor its staging file may be enumerable"
    );

    drop(handle);
}

/// The staging name is not a back door: it is unreachable through every
/// operation, not merely absent from listings.
#[test]
fn a_staging_name_is_unreachable_through_the_provider() {
    let (provider, dir) = provider();
    // Planted directly on disk, because the provider will not create one.
    fs::write(dir.path().join(".helm-staging.planted"), b"x").expect("plant");

    let planted = vp("/.helm-staging.planted");
    assert!(matches!(
        provider.metadata(&planted),
        Err(VfsError::NotFound { .. })
    ));
    assert!(matches!(
        provider.read(&planted),
        Err(VfsError::NotFound { .. })
    ));
    assert!(matches!(
        provider.delete(&planted, Default::default()),
        Err(VfsError::NotFound { .. })
    ));
    assert!(matches!(
        provider.write(&planted, WriteOptions::default()),
        Err(VfsError::NotFound { .. })
    ));
    assert!(
        dir.path().join(".helm-staging.planted").exists(),
        "refusing to see it must not mean deleting it"
    );
}

// ------------------------------------------- nothing is left behind ---

/// Explicitly abandoning a write removes the staging file from the real disk.
///
/// The suite cannot see this: it inspects a listing, and the listing hides
/// staging files by design.
#[test]
fn an_abandoned_write_leaves_no_staging_file_on_the_real_disk() {
    let (provider, dir) = provider();
    write_file(&provider, "/kept.txt", b"kept");

    let mut handle = provider
        .write(&vp("/abandoned.bin"), WriteOptions::default())
        .expect("write must open");
    handle.write_all(&[1u8; 8192]).expect("bytes are accepted");
    handle.abandon();

    assert_eq!(
        real_names(dir.path()),
        vec!["kept.txt".to_owned()],
        "the real directory must hold exactly what it held before"
    );
}

/// The same, for a handle that is merely **dropped** — the `?`-unwinds-out-of-
/// a-copy-loop case, which is how it will actually happen in the engine.
#[test]
fn a_dropped_write_handle_leaves_no_staging_file_on_the_real_disk() {
    let (provider, dir) = provider();
    write_file(&provider, "/kept.txt", b"kept");

    {
        let mut handle = provider
            .write(&vp("/dropped.bin"), WriteOptions::default())
            .expect("write must open");
        handle.write_all(&[2u8; 8192]).expect("bytes are accepted");
        // No `abandon`, no `finish`: just leaves scope.
    }

    assert_eq!(real_names(dir.path()), vec!["kept.txt".to_owned()]);
}

/// And for a handle whose `finish` is **refused**.
///
/// A refusal that left the staging file behind would turn every failed
/// publish into an *invisible* orphan, which is worse than a visible one.
///
/// The refusal is real, not simulated: the destination becomes a directory
/// while the write is in flight, which `finish` must refuse rather than
/// discard. That is the one publish-time failure reachable portably — a
/// mid-write I/O error is not, which is exactly why `FakeVfs` carries the
/// fault scheduler and why task 8.5 adds a `--fail-after-bytes` hook for the
/// shell-level proof.
#[test]
fn a_refused_finish_leaves_no_staging_file_on_the_real_disk() {
    let (provider, dir) = provider();
    let dest = vp("/contested.bin");

    let mut handle = provider
        .write(&dest, WriteOptions::default())
        .expect("write must open");
    handle
        .write_all(b"bytes that will never land")
        .expect("accepted");

    // Someone else creates a directory at the destination, underneath us.
    fs::create_dir(dir.path().join("contested.bin")).expect("create the directory");

    match handle.finish() {
        Err(VfsError::IsADirectory { .. }) => {}
        other => panic!("publishing over a directory must be refused, got {other:?}"),
    }

    assert_eq!(
        real_names(dir.path()),
        vec!["contested.bin".to_owned()],
        "the refused publish must leave the directory alone and its own staging file gone"
    );
    assert!(
        dir.path().join("contested.bin").is_dir(),
        "the directory must be untouched"
    );
}

/// A destination whose directory is not writable fails at `write`, before a
/// single byte is offered — the commonest real write failure there is, and
/// the one place `create_new` can genuinely fail.
///
/// Unix-only: Windows enforces this through ACLs rather than mode bits, and
/// a `chmod` there does not deny the owner.
#[cfg(unix)]
#[test]
fn writing_into_a_directory_that_is_not_writable_fails_before_any_bytes() {
    use std::os::unix::fs::PermissionsExt;

    let (provider, dir) = provider();
    let locked = dir.path().join("locked");
    fs::create_dir(&locked).expect("create");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).expect("chmod");

    let err = provider
        .write(&vp("/locked/denied.txt"), WriteOptions::default())
        .expect_err("a read-only directory must refuse the write");
    assert!(
        matches!(err, VfsError::Io { .. }),
        "expected a typed I/O error, got {err:?}"
    );

    // Restore the mode so the TempDir can remove itself, then confirm the
    // failed write left nothing at all — not even a staging file.
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).expect("chmod back");
    assert_eq!(real_names(&locked), Vec::<String>::new());
}

// -------------------------------------------- the original survives ---

/// Task 6.4: a write that does not complete must leave the previous content
/// entirely intact — the case the whole atomic-publish contract exists for.
///
/// Size is asserted separately from content so that a same-length corruption
/// could not pass on the content check alone.
#[test]
fn an_overwrite_that_never_completes_leaves_the_original_intact_and_complete() {
    let (provider, dir) = provider();
    write_file(&provider, "/a.txt", ORIGINAL);

    let mut handle = provider
        .write(&vp("/a.txt"), WriteOptions::default())
        .expect("write must open");
    handle.write_all(b"REPLACEMENT").expect("first chunk lands");

    // The original is still whole *while* the replacement is in flight.
    assert_eq!(
        fs::read(dir.path().join("a.txt")).expect("read"),
        ORIGINAL,
        "an in-flight overwrite must not disturb a byte of the original"
    );

    drop(handle);

    assert_eq!(
        fs::read(dir.path().join("a.txt")).expect("read"),
        ORIGINAL,
        "and abandoning it must not either"
    );
    assert_eq!(
        fs::metadata(dir.path().join("a.txt")).expect("stat").len(),
        ORIGINAL.len() as u64,
        "not a truncated result either"
    );
    assert_eq!(
        real_names(dir.path()),
        vec!["a.txt".to_owned()],
        "and no staging file survives the abandonment"
    );
}

/// Publishing is a rename, so the destination is complete the instant it
/// appears — never an intermediate size.
#[test]
fn publishing_replaces_the_original_only_on_success_and_only_whole() {
    let (provider, dir) = provider();
    write_file(&provider, "/a.txt", ORIGINAL);

    let replacement = b"a wholly different, shorter body";
    write_file(&provider, "/a.txt", replacement);

    assert_eq!(
        fs::read(dir.path().join("a.txt")).expect("read"),
        replacement
    );
    assert_eq!(
        real_names(dir.path()),
        vec!["a.txt".to_owned()],
        "the replaced file leaves no staging file behind either"
    );
}
