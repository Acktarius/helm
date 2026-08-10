//! Public fast-copy validation and atomic-publication failures.

#![allow(clippy::expect_used)]

use std::sync::Arc;

use helm_vfs::{
    FastCopyOptions, LocalProvider, MountTable, MountedProvider, VPath, VfsError, VfsProvider,
    WriteOptions,
};

fn vp(path: &str) -> VPath {
    VPath::parse(path).expect("valid path")
}

#[test]
fn local_provider_rejects_root_and_directory_copy_sources_before_staging() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(dir.path().join("source-dir")).expect("source directory");
    std::fs::write(dir.path().join("file-parent"), b"not a directory").expect("file parent");
    let provider = LocalProvider::new(dir.path().to_path_buf());
    let mut continue_copy = |_| true;

    assert!(matches!(
        provider.fast_copy(
            &vp("/source-dir"),
            &vp("/destination"),
            FastCopyOptions::default(),
            &mut continue_copy,
        ),
        Err(VfsError::IsADirectory { .. })
    ));
    assert!(matches!(
        provider.fast_copy(
            &vp("/source-dir"),
            &vp("/"),
            FastCopyOptions::default(),
            &mut continue_copy,
        ),
        Err(VfsError::InvalidInput { .. })
    ));
    assert!(matches!(
        provider.write(&vp("/"), WriteOptions::default()),
        Err(VfsError::InvalidInput { .. })
    ));
    assert!(matches!(
        provider.write(&vp("/file-parent/child"), WriteOptions::default()),
        Err(VfsError::NotADirectory { .. })
    ));
    assert!(matches!(
        provider.mkdir(&vp("/source-dir")),
        Err(VfsError::AlreadyExists { .. })
    ));
    assert!(matches!(
        provider.mkdir(&vp("/")),
        Err(VfsError::AlreadyExists { .. })
    ));
    assert_eq!(
        provider.to_os_path(&vp("/source-dir")).expect("os path"),
        dir.path().join("source-dir")
    );
}

#[test]
fn interrupting_the_first_native_copy_segment_never_publishes() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("source"), vec![7_u8; 4096]).expect("source");
    let provider = LocalProvider::new(dir.path().to_path_buf());
    let mut stop = |_| false;

    let result = provider.fast_copy(
        &vp("/source"),
        &vp("/destination"),
        FastCopyOptions::default(),
        &mut stop,
    );
    assert!(matches!(
        result,
        Err(VfsError::Other { message }) if message == "operation interrupted"
    ));
    assert!(!dir.path().join("destination").exists());
    assert!(
        std::fs::read_dir(dir.path())
            .expect("root listing")
            .all(|entry| !entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .starts_with(".helm-staging.")),
        "interruption must remove staging data"
    );
}

#[test]
fn mounted_provider_routes_native_copy_and_refuses_cross_mount_copy() {
    let first = tempfile::tempdir().expect("first root");
    let second = tempfile::tempdir().expect("second root");
    std::fs::write(first.path().join("source"), b"mounted bytes").expect("source");
    let mut table = MountTable::new();
    table.mount(
        vp("/first"),
        Arc::new(LocalProvider::new(first.path().to_path_buf())),
    );
    table.mount(
        vp("/second"),
        Arc::new(LocalProvider::new(second.path().to_path_buf())),
    );
    let mounted = MountedProvider::new(table);
    let as_provider = mounted.as_provider();
    let mut continue_copy = |_| true;

    let report = as_provider
        .fast_copy(
            &vp("/first/source"),
            &vp("/first/destination"),
            FastCopyOptions::default(),
            &mut continue_copy,
        )
        .expect("same-mount copy");
    assert_eq!(report.bytes_copied, 13);
    assert_eq!(
        std::fs::read(first.path().join("destination")).expect("destination"),
        b"mounted bytes"
    );
    assert_eq!(
        as_provider
            .to_os_path(&vp("/first/destination"))
            .expect("os path"),
        first.path().join("destination")
    );

    assert!(matches!(
        as_provider.fast_copy(
            &vp("/first/source"),
            &vp("/second/destination"),
            FastCopyOptions::default(),
            &mut continue_copy,
        ),
        Err(VfsError::Unsupported { op: "fast_copy" })
    ));
    assert!(!second.path().join("destination").exists());
}

#[test]
fn fast_copy_rejects_invalid_destination_shapes_without_partial_output() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("source"), b"source bytes").expect("source");
    let provider = LocalProvider::new(dir.path().to_path_buf());
    let mut continue_copy = |_| true;

    let missing_parent = provider.fast_copy(
        &vp("/source"),
        &vp("/missing/destination"),
        FastCopyOptions::default(),
        &mut continue_copy,
    );
    assert!(matches!(missing_parent, Err(VfsError::NotFound { .. })));
    assert!(!dir.path().join("missing/destination").exists());

    std::fs::write(dir.path().join("file-parent"), b"not a directory").expect("file parent");
    let file_parent = provider.fast_copy(
        &vp("/source"),
        &vp("/file-parent/destination"),
        FastCopyOptions::default(),
        &mut continue_copy,
    );
    assert!(matches!(file_parent, Err(VfsError::NotADirectory { .. })));

    std::fs::create_dir(dir.path().join("destination-dir")).expect("destination directory");
    let directory_destination = provider.fast_copy(
        &vp("/source"),
        &vp("/destination-dir"),
        FastCopyOptions::default(),
        &mut continue_copy,
    );
    assert!(matches!(
        directory_destination,
        Err(VfsError::IsADirectory { .. })
    ));
    assert!(dir.path().join("destination-dir").is_dir());
}
