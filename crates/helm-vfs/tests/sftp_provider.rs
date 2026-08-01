//! `SftpProvider` against an embedded russh SFTP fixture (temp tree, no Docker).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::HashMap;

use helm_vfs::sftp_fixture::{FixtureNode, FixtureServer, FIXTURE_PASS, FIXTURE_USER};
use helm_vfs::{
    DeleteMode, FileType, ListOptions, RenameOptions, SftpConnectOptions, SftpProvider, VPath,
    VfsError, VfsProvider, WriteOptions,
};

fn vp(path: &str) -> VPath {
    VPath::parse(path).expect("vpath")
}

#[test]
fn sftp_capabilities_are_browse_only() {
    let server = FixtureServer::start(&[("readme.txt", FixtureNode::File(b"hi"))]);
    let provider = server.connect_provider();
    let caps = provider.capabilities();
    assert!(caps.list && caps.metadata && caps.read);
    assert!(!caps.watch);
    assert!(!caps.write);
    assert!(!caps.mkdir);
    assert!(!caps.delete);
    assert!(!caps.rename);
    assert!(!caps.atomic_publish);
}

#[test]
fn sftp_write_side_and_watch_return_unsupported() {
    let server = FixtureServer::start(&[("readme.txt", FixtureNode::File(b"hi"))]);
    let provider = server.connect_provider();
    let path = vp("/readme.txt");

    assert!(matches!(
        provider.watch(&path),
        Err(VfsError::Unsupported { op: "watch" })
    ));
    assert!(matches!(
        provider.write(&path, WriteOptions::default()),
        Err(VfsError::Unsupported { op: "write" })
    ));
    assert!(matches!(
        provider.mkdir(&vp("/newdir")),
        Err(VfsError::Unsupported { op: "mkdir" })
    ));
    assert!(matches!(
        provider.delete(&path, DeleteMode::Single),
        Err(VfsError::Unsupported { op: "delete" })
    ));
    assert!(matches!(
        provider.rename(&path, &vp("/other.txt"), RenameOptions::default()),
        Err(VfsError::Unsupported { op: "rename" })
    ));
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
