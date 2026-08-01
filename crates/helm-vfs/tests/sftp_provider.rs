//! `SftpProvider` against an embedded russh SFTP fixture (temp tree, no Docker).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::HashMap;

use helm_vfs::sftp_fixture::{FixtureNode, FixtureServer, FIXTURE_PASS, FIXTURE_USER};
use helm_vfs::{
    DeleteMode, FileType, ListOptions, RenameOptions, SftpConnectOptions, SftpConnection,
    SftpProvider, StagingTag, VPath, VfsError, VfsProvider, WriteOptions,
};

fn vp(path: &str) -> VPath {
    VPath::parse(path).expect("vpath")
}

#[test]
fn sftp_capabilities_advertise_write_mkdir_delete_rename_atomic_not_watch() {
    let server = FixtureServer::start(&[("readme.txt", FixtureNode::File(b"hi"))]);
    let provider = server.connect_provider();
    let caps = provider.capabilities();
    assert!(caps.list && caps.metadata && caps.read && caps.write);
    assert!(caps.mkdir && caps.delete && caps.rename);
    assert!(caps.atomic_publish);
    assert!(!caps.watch);
}

#[test]
fn sftp_write_in_flight_is_invisible_at_final_name() {
    let keep = b"keep-visible";
    let payload = b"mid-flight-staging-payload";
    let server = FixtureServer::start(&[("keep.txt", FixtureNode::File(keep))]);
    let provider = server.connect_provider();

    let mut handle = provider
        .write(&vp("/pending.bin"), WriteOptions::default())
        .expect("write open");
    handle.write_all(payload).expect("write bytes");

    // Final name must not exist yet; staging must not appear in the listing.
    assert!(matches!(
        provider.metadata(&vp("/pending.bin")),
        Err(VfsError::NotFound { .. })
    ));
    let listed: Vec<String> = provider
        .list(&vp("/"), ListOptions::default())
        .expect("list")
        .map(|e| e.expect("entry").name.display())
        .collect();
    assert_eq!(
        listed,
        vec!["keep.txt".to_owned()],
        "neither dest nor staging may be enumerable mid-flight, got {listed:?}"
    );

    handle.finish().expect("finish");
    let mut reader = provider
        .read(&vp("/pending.bin"))
        .expect("read after finish");
    assert_eq!(reader.read_to_end().expect("bytes"), payload);
}

#[test]
fn sftp_abandoned_write_leaves_no_final_path() {
    let keep = b"untouched-after-abandon";
    let server = FixtureServer::start(&[("keep.txt", FixtureNode::File(keep))]);
    let provider = server.connect_provider();

    let mut handle = provider
        .write(&vp("/abandoned.bin"), WriteOptions::default())
        .expect("write open");
    handle
        .write_all(b"should-never-publish")
        .expect("write bytes");
    handle.abandon();

    assert!(matches!(
        provider.metadata(&vp("/abandoned.bin")),
        Err(VfsError::NotFound { .. })
    ));
    let listed: Vec<String> = provider
        .list(&vp("/"), ListOptions::default())
        .expect("list")
        .map(|e| e.expect("entry").name.display())
        .collect();
    assert_eq!(listed, vec!["keep.txt".to_owned()]);

    let mut keep_reader = provider.read(&vp("/keep.txt")).expect("read keep");
    assert_eq!(keep_reader.read_to_end().expect("keep bytes"), keep);
}

#[test]
fn sftp_abandoned_overwrite_leaves_original_bytes() {
    let original = b"original-dest-payload";
    let server = FixtureServer::start(&[("dest.bin", FixtureNode::File(original))]);
    let provider = server.connect_provider();

    let mut handle = provider
        .write(&vp("/dest.bin"), WriteOptions::default())
        .expect("overwrite write open");
    handle.write_all(b"partial-replacement").expect("write");
    handle.abandon();

    let mut reader = provider.read(&vp("/dest.bin")).expect("read original");
    assert_eq!(
        reader.read_to_end().expect("bytes"),
        original,
        "abandon must not publish a partial overwrite"
    );
}

#[test]
fn sftp_discard_incomplete_removes_orphaned_staging() {
    let marker = b"marker-stays";
    let server = FixtureServer::start(&[("marker.txt", FixtureNode::File(marker))]);
    let provider = server.connect_provider();
    let tag = StagingTag::new("job1-item0").expect("tag");

    let before: Vec<String> = std::fs::read_dir(server.root_path())
        .expect("read_dir")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();

    let mut handle = provider
        .write(
            &vp("/killed.bin"),
            WriteOptions {
                staging_tag: Some(tag.clone()),
            },
        )
        .expect("tagged write");
    handle.write_all(b"orphan-bytes").expect("write");
    // Simulate process kill: destructor never runs.
    std::mem::forget(handle);

    let orphans: Vec<String> = std::fs::read_dir(server.root_path())
        .expect("read_dir")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .filter(|name| !before.contains(name))
        .collect();
    assert_eq!(
        orphans.len(),
        1,
        "expected one staging orphan, got {orphans:?}"
    );
    assert!(
        orphans[0].starts_with(".helm-staging."),
        "orphan must be a staging name, got {:?}",
        orphans[0]
    );

    provider
        .discard_incomplete(&vp("/killed.bin"), &tag)
        .expect("discard");

    let after: Vec<String> = std::fs::read_dir(server.root_path())
        .expect("read_dir")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        !after.iter().any(|n| n.starts_with(".helm-staging.")),
        "discard must remove the orphan, got {after:?}"
    );
    assert!(matches!(
        provider.metadata(&vp("/killed.bin")),
        Err(VfsError::NotFound { .. })
    ));
}

#[test]
fn sftp_watch_returns_unsupported() {
    let server = FixtureServer::start(&[("readme.txt", FixtureNode::File(b"hi"))]);
    let provider = server.connect_provider();
    assert!(matches!(
        provider.watch(&vp("/readme.txt")),
        Err(VfsError::Unsupported { op: "watch" })
    ));
}

#[test]
fn sftp_mkdir_creates_dir_and_second_mkdir_fails() {
    let server = FixtureServer::start(&[("keep.txt", FixtureNode::File(b"keep"))]);
    let provider = server.connect_provider();
    let dir = vp("/fresh-dir");

    provider.mkdir(&dir).expect("mkdir");
    let meta = provider.metadata(&dir).expect("metadata after mkdir");
    assert_eq!(meta.file_type, FileType::Dir);

    match provider.mkdir(&dir) {
        Err(VfsError::AlreadyExists { path }) => assert!(path.contains("fresh-dir")),
        other => panic!("expected AlreadyExists, got {other:?}"),
    }

    // Sibling fixture file must stay untouched.
    let keep = b"keep";
    let mut reader = provider.read(&vp("/keep.txt")).expect("read keep");
    assert_eq!(reader.read_to_end().expect("keep bytes"), keep);
}

#[test]
fn sftp_delete_missing_maps_to_not_found() {
    let server = FixtureServer::start(&[("exists.txt", FixtureNode::File(b"x"))]);
    let provider = server.connect_provider();

    match provider.delete(&vp("/no-such-file"), DeleteMode::Single) {
        Err(VfsError::NotFound { path }) => assert!(path.contains("no-such-file")),
        other => panic!("expected NotFound, got {other:?}"),
    }
}

#[test]
fn sftp_delete_single_empty_dir_succeeds_despite_dot_entries() {
    // Fixture readdir emits "." / ".." like OpenSSH. Empty dirs must still
    // delete under DeleteMode::Single (dir_has_children must skip dots).
    let server = FixtureServer::start(&[]);
    let provider = server.connect_provider();

    provider.mkdir(&vp("/empty")).expect("mkdir empty");
    provider
        .delete(&vp("/empty"), DeleteMode::Single)
        .expect("Single delete of empty dir must succeed even when readdir includes . and ..");
    match provider.metadata(&vp("/empty")) {
        Err(VfsError::NotFound { .. }) => {}
        other => panic!("expected NotFound after empty dir delete, got {other:?}"),
    }
}

#[test]
fn sftp_delete_single_removes_file_and_refuses_nonempty_dir() {
    let server = FixtureServer::start(&[(
        "tree",
        FixtureNode::Dir(&[("child.txt", FixtureNode::File(b"nested-payload"))]),
    )]);
    let provider = server.connect_provider();
    let nested = b"nested-payload";

    match provider.delete(&vp("/tree"), DeleteMode::Single) {
        Err(VfsError::DirectoryNotEmpty { path }) => assert!(path.contains("tree")),
        other => panic!("expected DirectoryNotEmpty, got {other:?}"),
    }
    // Tree still present — derive from fixture child bytes.
    let mut reader = provider
        .read(&vp("/tree/child.txt"))
        .expect("child still readable");
    assert_eq!(reader.read_to_end().expect("child bytes"), nested);

    provider
        .delete(&vp("/tree/child.txt"), DeleteMode::Single)
        .expect("delete file");
    match provider.metadata(&vp("/tree/child.txt")) {
        Err(VfsError::NotFound { .. }) => {}
        other => panic!("expected NotFound after file delete, got {other:?}"),
    }

    provider
        .delete(&vp("/tree"), DeleteMode::Single)
        .expect("delete empty dir");
    match provider.metadata(&vp("/tree")) {
        Err(VfsError::NotFound { .. }) => {}
        other => panic!("expected NotFound after empty dir delete, got {other:?}"),
    }
}

#[test]
fn sftp_delete_recursive_removes_tree() {
    let server = FixtureServer::start(&[(
        "outer",
        FixtureNode::Dir(&[(
            "inner",
            FixtureNode::Dir(&[("leaf.txt", FixtureNode::File(b"leaf-bytes"))]),
        )]),
    )]);
    let provider = server.connect_provider();
    let leaf = b"leaf-bytes";

    // Confirm fixture leaf before delete (expected size from fixture).
    let meta = provider
        .metadata(&vp("/outer/inner/leaf.txt"))
        .expect("leaf meta");
    assert_eq!(meta.size, leaf.len() as u64);

    provider
        .delete(&vp("/outer"), DeleteMode::Recursive)
        .expect("recursive delete");
    match provider.metadata(&vp("/outer")) {
        Err(VfsError::NotFound { .. }) => {}
        other => panic!("expected NotFound after recursive delete, got {other:?}"),
    }
}

#[test]
fn sftp_rename_moves_file_and_refuses_overwrite_by_default() {
    let server = FixtureServer::start(&[
        ("src.txt", FixtureNode::File(b"rename-src-payload")),
        ("dst.txt", FixtureNode::File(b"other-payload-differs")),
    ]);
    let provider = server.connect_provider();
    let payload = b"rename-src-payload";
    let other = b"other-payload-differs";

    provider
        .rename(&vp("/src.txt"), &vp("/moved.txt"), RenameOptions::default())
        .expect("rename");

    match provider.metadata(&vp("/src.txt")) {
        Err(VfsError::NotFound { .. }) => {}
        other => panic!("expected NotFound for old name, got {other:?}"),
    }
    let mut reader = provider.read(&vp("/moved.txt")).expect("read moved");
    assert_eq!(reader.read_to_end().expect("moved bytes"), payload);

    match provider.rename(&vp("/moved.txt"), &vp("/dst.txt"), RenameOptions::default()) {
        Err(VfsError::AlreadyExists { path }) => assert!(path.contains("dst.txt")),
        other => panic!("expected AlreadyExists, got {other:?}"),
    }
    // Destination untouched — bytes from fixture.
    let mut dst = provider.read(&vp("/dst.txt")).expect("read dst");
    assert_eq!(dst.read_to_end().expect("dst bytes"), other);
}

#[test]
fn sftp_rename_overwrite_replaces_dest_with_source_bytes() {
    let src_payload = b"overwrite-src-payload";
    let dst_old = b"overwrite-dst-old-bytes";
    let server = FixtureServer::start(&[
        ("src.txt", FixtureNode::File(src_payload)),
        ("dst.txt", FixtureNode::File(dst_old)),
    ]);
    let provider = server.connect_provider();

    provider
        .rename(
            &vp("/src.txt"),
            &vp("/dst.txt"),
            RenameOptions { overwrite: true },
        )
        .expect("overwrite rename");

    match provider.metadata(&vp("/src.txt")) {
        Err(VfsError::NotFound { .. }) => {}
        other => panic!("expected NotFound for source after overwrite, got {other:?}"),
    }
    // Dest must carry source fixture bytes (not the old dest payload).
    let mut reader = provider.read(&vp("/dst.txt")).expect("read dst");
    assert_eq!(reader.read_to_end().expect("dst bytes"), src_payload);
}

#[test]
fn sftp_write_then_read_yields_written_bytes() {
    let payload = b"sftp-write-payload-roundtrip";
    let server = FixtureServer::start(&[("keep.txt", FixtureNode::File(b"untouched"))]);
    let provider = server.connect_provider();
    let path = vp("/written.bin");

    let mut handle = provider
        .write(&path, WriteOptions::default())
        .expect("write open");
    handle.write_all(payload).expect("write bytes");
    handle.finish().expect("finish");

    let mut reader = provider.read(&path).expect("read back");
    let got = reader.read_to_end().expect("read_to_end");
    assert_eq!(got, payload);

    // Fixture sibling must stay untouched (derive expected from fixture bytes).
    let keep = b"untouched";
    let mut keep_reader = provider.read(&vp("/keep.txt")).expect("read keep");
    assert_eq!(keep_reader.read_to_end().expect("keep bytes"), keep);
}

#[test]
fn sftp_list_yields_fixture_entries_with_names_and_types() {
    let payload_a = b"alpha-bytes";
    let payload_b = b"beta-longer-payload";
    let server = FixtureServer::start(&[
        ("alpha.txt", FixtureNode::File(payload_a)),
        ("beta.txt", FixtureNode::File(payload_b)),
        (
            "subdir",
            FixtureNode::Dir(&[("nested.txt", FixtureNode::File(b"nest"))]),
        ),
    ]);
    let provider = server.connect_provider();

    let entries: Vec<_> = provider
        .list(&vp("/"), ListOptions::default())
        .expect("list root")
        .collect::<Result<Vec<_>, _>>()
        .expect("stream");

    let mut by_name: HashMap<String, _> =
        entries.into_iter().map(|e| (e.name.display(), e)).collect();

    let alpha = by_name.remove("alpha.txt").expect("alpha.txt");
    assert_eq!(alpha.metadata.file_type, FileType::File);
    assert_eq!(alpha.metadata.size, payload_a.len() as u64);

    let beta = by_name.remove("beta.txt").expect("beta.txt");
    assert_eq!(beta.metadata.file_type, FileType::File);
    assert_eq!(beta.metadata.size, payload_b.len() as u64);

    let sub = by_name.remove("subdir").expect("subdir");
    assert_eq!(sub.metadata.file_type, FileType::Dir);

    assert!(
        by_name.is_empty(),
        "unexpected extra entries: {:?}",
        by_name.keys().collect::<Vec<_>>()
    );
}

#[test]
fn sftp_metadata_and_read_match_fixture_bytes() {
    let payload = b"sftp-read-payload-42";
    let server = FixtureServer::start(&[("data.bin", FixtureNode::File(payload))]);
    let provider = server.connect_provider();

    let meta = provider.metadata(&vp("/data.bin")).expect("metadata");
    assert_eq!(meta.file_type, FileType::File);
    assert_eq!(meta.size, payload.len() as u64);

    let mut handle = provider.read(&vp("/data.bin")).expect("read");
    let got = handle.read_to_end().expect("read_to_end");
    assert_eq!(got, payload);
}

#[test]
fn sftp_missing_path_maps_to_not_found() {
    let server = FixtureServer::start(&[("exists.txt", FixtureNode::File(b"x"))]);
    let provider = server.connect_provider();

    match provider.metadata(&vp("/no-such-file")) {
        Err(VfsError::NotFound { path }) => assert!(path.contains("no-such-file")),
        other => panic!("expected NotFound, got {other:?}"),
    }
}

#[test]
fn sftp_list_file_maps_to_not_a_directory() {
    let server = FixtureServer::start(&[("file.txt", FixtureNode::File(b"x"))]);
    let provider = server.connect_provider();

    match provider.list(&vp("/file.txt"), ListOptions::default()) {
        Err(VfsError::NotADirectory { path }) => assert!(path.contains("file.txt")),
        other => panic!("expected NotADirectory, got {other:?}"),
    }
}

#[test]
fn sftp_read_directory_maps_to_is_a_directory() {
    let server = FixtureServer::start(&[(
        "dir",
        FixtureNode::Dir(&[("a.txt", FixtureNode::File(b"a"))]),
    )]);
    let provider = server.connect_provider();

    match provider.read(&vp("/dir")) {
        Err(VfsError::IsADirectory { path }) => assert!(path.contains("dir")),
        other => panic!("expected IsADirectory, got {other:?}"),
    }
}

#[test]
fn sftp_unknown_host_key_is_refused_without_insecure_flag() {
    let server = FixtureServer::start(&[("a.txt", FixtureNode::File(b"a"))]);
    let empty_known = tempfile::NamedTempFile::new().expect("known_hosts");
    let result = SftpProvider::connect(SftpConnectOptions {
        host: server.addr().ip().to_string(),
        port: server.addr().port(),
        username: FIXTURE_USER.to_owned(),
        password: FIXTURE_PASS.to_owned(),
        remote_root: "/".to_owned(),
        insecure_accept_any_host_key: false,
        known_hosts_path: Some(empty_known.path().to_path_buf()),
    });
    match result {
        Ok(_) => panic!("unknown host key must refuse"),
        Err(VfsError::HostKeyUntrusted { host, port }) => {
            assert_eq!(host, server.addr().ip().to_string());
            assert_eq!(port, server.addr().port());
        }
        Err(other) => panic!("expected HostKeyUntrusted, got {other:?}"),
    }
}

#[test]
fn sftp_known_hosts_match_allows_connect() {
    let server = FixtureServer::start(&[("a.txt", FixtureNode::File(b"a"))]);
    let dir = tempfile::tempdir().expect("tmpdir");
    let known = dir.path().join("known_hosts");
    server.write_known_hosts(&known);

    let provider = SftpProvider::connect(SftpConnectOptions {
        host: server.addr().ip().to_string(),
        port: server.addr().port(),
        username: FIXTURE_USER.to_owned(),
        password: FIXTURE_PASS.to_owned(),
        remote_root: "/".to_owned(),
        insecure_accept_any_host_key: false,
        known_hosts_path: Some(known),
    })
    .expect("pinned known_hosts must connect");

    let names: Vec<_> = provider
        .list(&vp("/"), ListOptions::default())
        .expect("list")
        .collect::<Result<Vec<_>, _>>()
        .expect("stream")
        .into_iter()
        .map(|e| e.name.display())
        .collect();
    assert!(names.iter().any(|n| n == "a.txt"), "got {names:?}");
}

/// Task 1.1: shared connection handle reconnects and yields a working session.
///
/// Clears the live session first so a no-op `reconnect_with_backoff` cannot
/// pass: metadata must fail after the clear, then succeed again with the
/// fixture-derived marker size after a real reconnect.
#[test]
fn sftp_connection_reconnect_with_backoff_restores_working_session() {
    let marker = b"reconnect-alive-marker";
    let server = FixtureServer::start(&[("marker.txt", FixtureNode::File(marker))]);
    let conn = SftpConnection::connect(SftpConnectOptions {
        host: server.addr().ip().to_string(),
        port: server.addr().port(),
        username: FIXTURE_USER.to_owned(),
        password: FIXTURE_PASS.to_owned(),
        remote_root: "/".to_owned(),
        insecure_accept_any_host_key: true,
        known_hosts_path: None,
    })
    .expect("initial SftpConnection::connect");

    let before_len = conn
        .with_session(|sftp| async move {
            let attrs = sftp.symlink_metadata("/marker.txt").await.map_err(|err| {
                helm_vfs::VfsError::Io {
                    message: format!("pre-clear metadata: {err}"),
                }
            })?;
            Ok(attrs.len())
        })
        .expect("pre-clear metadata");
    assert_eq!(
        before_len,
        marker.len() as u64,
        "fixture marker size must match before clear"
    );

    conn.drop_session_for_test();
    assert!(
        conn.with_session(|sftp| async move {
            let _ = sftp;
            Ok(())
        })
        .is_err(),
        "with_session must fail after drop_session_for_test"
    );

    conn.reconnect_with_backoff()
        .expect("reconnect_with_backoff must re-auth against the same fixture");

    let after_len = conn
        .with_session(|sftp| async move {
            let attrs = sftp.symlink_metadata("/marker.txt").await.map_err(|err| {
                helm_vfs::VfsError::Io {
                    message: format!("post-reconnect metadata: {err}"),
                }
            })?;
            Ok(attrs.len())
        })
        .expect("post-reconnect metadata");
    assert_eq!(
        after_len,
        marker.len() as u64,
        "session after reconnect must still see fixture marker bytes"
    );
}
