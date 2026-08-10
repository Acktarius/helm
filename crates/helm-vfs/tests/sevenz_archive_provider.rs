//! `SevenZArchiveProvider` against a FakeVfs parent (read-only).

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::io::Cursor;
use std::sync::Arc;

use helm_testkit::FakeVfs;
use helm_vfs::{
    DeleteMode, FileType, ListOptions, RenameOptions, SevenZArchiveProvider, VPath, VfsError,
    VfsProvider, WriteOptions,
};
use sevenz_rust::{SevenZArchiveEntry, SevenZWriter};

fn vp(s: &str) -> VPath {
    VPath::parse(s).expect("valid path")
}

fn read_all(provider: &dyn VfsProvider, path: &VPath) -> Vec<u8> {
    let mut handle = provider.read(path).expect("open read");
    let mut out = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = handle.read(&mut buf).expect("read chunk");
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n]);
    }
    out
}

fn list_names(provider: &dyn VfsProvider, path: &VPath) -> Vec<String> {
    provider
        .list(path, ListOptions::default())
        .expect("list")
        .map(|e| e.expect("entry").name.display())
        .collect()
}

/// Build a 7z containing `docs/readme.txt` with fixture bytes.
fn fixture_sevenz_bytes() -> (Vec<u8>, Vec<u8>) {
    let readme = b"hello-from-7z-fixture".to_vec();
    let mut sz = SevenZWriter::new(Cursor::new(Vec::new())).expect("sevenz writer");
    sz.set_encrypt_header(false);
    let mut first = SevenZArchiveEntry::new();
    first.name = "first.bin".to_owned();
    first.has_stream = true;
    sz.push_archive_entry(first, Some(Cursor::new(b"first-stream")))
        .expect("push preceding member");
    let mut hidden = SevenZArchiveEntry::new();
    hidden.name = ".hidden/".to_owned();
    hidden.is_directory = true;
    sz.push_archive_entry(hidden, None::<Cursor<&[u8]>>)
        .expect("push explicit directory");
    let mut entry = SevenZArchiveEntry::new();
    entry.name = "docs/readme.txt".to_owned();
    entry.has_stream = true;
    sz.push_archive_entry(entry, Some(Cursor::new(readme.as_slice())))
        .expect("push member");
    let cursor = sz.finish().expect("finish 7z");
    let bytes = cursor.into_inner();
    assert_eq!(
        &bytes[..6],
        &[b'7', b'z', 0xBC, 0xAF, 0x27, 0x1C],
        "fixture must start with 7z magic"
    );
    (bytes, readme)
}

fn open_sevenz_on_fake() -> (Arc<FakeVfs>, SevenZArchiveProvider, Vec<u8>) {
    let (sevenz_bytes, readme) = fixture_sevenz_bytes();
    let parent = Arc::new(
        FakeVfs::builder()
            .dir("/data")
            .file_with_content("/data/bundle.7z", sevenz_bytes)
            .build(),
    );
    let sevenz = SevenZArchiveProvider::new(
        Arc::clone(&parent) as Arc<dyn VfsProvider + Send + Sync>,
        vp("/data/bundle.7z"),
    );
    (parent, sevenz, readme)
}

#[test]
fn list_and_read_a_sevenz_member() {
    let (_parent, sevenz, readme) = open_sevenz_on_fake();

    let root = list_names(&sevenz, &vp("/"));
    assert_eq!(
        root,
        vec![
            ".hidden".to_string(),
            "docs".to_string(),
            "first.bin".to_string()
        ],
        "fixture root children"
    );

    let docs = list_names(&sevenz, &vp("/docs"));
    assert_eq!(
        docs,
        vec!["readme.txt".to_string()],
        "docs/ children from fixture"
    );

    let meta = sevenz.metadata(&vp("/docs/readme.txt")).expect("meta");
    assert_eq!(meta.file_type, FileType::File);
    assert_eq!(meta.size, readme.len() as u64);

    let got = read_all(&sevenz, &vp("/docs/readme.txt"));
    assert_eq!(got, readme, "member bytes must match fixture");
}

#[test]
fn watch_is_unsupported_and_caps_report_watch_false() {
    let (_parent, sevenz, _readme) = open_sevenz_on_fake();
    let caps = sevenz.capabilities();
    assert!(!caps.watch, "archive providers must not claim watch");
    assert!(caps.list && caps.read && caps.metadata);
    assert!(
        !caps.write && !caps.mkdir && !caps.delete && !caps.rename,
        "7z is read-only"
    );

    let err = sevenz.watch(&vp("/")).expect_err("watch must refuse");
    assert!(
        matches!(err, VfsError::Unsupported { op: "watch" }),
        "expected Unsupported(watch), got {err:?}"
    );
}

#[test]
fn write_into_sevenz_is_unsupported() {
    let (_parent, sevenz, _readme) = open_sevenz_on_fake();
    let err = sevenz
        .write(&vp("/docs/new.txt"), WriteOptions::default())
        .expect_err("write must refuse");
    assert!(
        matches!(err, VfsError::Unsupported { op: "write" }),
        "expected Unsupported(write), got {err:?}"
    );
}

#[test]
fn mutations_into_sevenz_are_unsupported() {
    let (_parent, sevenz, _readme) = open_sevenz_on_fake();

    let err = sevenz.mkdir(&vp("/docs/extra")).expect_err("mkdir");
    assert!(
        matches!(err, VfsError::Unsupported { op: "mkdir" }),
        "{err:?}"
    );

    let err = sevenz
        .delete(&vp("/docs/readme.txt"), DeleteMode::Single)
        .expect_err("delete");
    assert!(
        matches!(err, VfsError::Unsupported { op: "delete" }),
        "{err:?}"
    );

    let err = sevenz
        .rename(
            &vp("/docs/readme.txt"),
            &vp("/docs/renamed.txt"),
            RenameOptions::default(),
        )
        .expect_err("rename");
    assert!(
        matches!(err, VfsError::Unsupported { op: "rename" }),
        "{err:?}"
    );
}

#[test]
fn metadata_listing_and_reads_distinguish_roots_directories_files_and_missing_paths() {
    let (_parent, sevenz, readme) = open_sevenz_on_fake();
    assert_eq!(sevenz.archive_path(), &vp("/data/bundle.7z"));

    let root = sevenz.metadata(&vp("/")).expect("root metadata");
    assert_eq!(root.file_type, FileType::Dir);
    let docs = sevenz.metadata(&vp("/docs")).expect("directory metadata");
    assert_eq!(docs.file_type, FileType::Dir);
    let hidden = sevenz
        .metadata(&vp("/.hidden"))
        .expect("hidden directory metadata");
    assert_eq!(hidden.file_type, FileType::Dir);
    assert!(hidden.is_hidden);
    assert!(matches!(
        sevenz.metadata(&vp("/missing")),
        Err(VfsError::NotFound { .. })
    ));

    assert!(matches!(
        sevenz.read(&vp("/")),
        Err(VfsError::IsADirectory { .. })
    ));
    assert!(matches!(
        sevenz.read(&vp("/docs")),
        Err(VfsError::IsADirectory { .. })
    ));
    assert!(matches!(
        sevenz.read(&vp("/missing")),
        Err(VfsError::NotFound { .. })
    ));
    assert_eq!(read_all(&sevenz, &vp("/docs/readme.txt")), readme);

    assert!(matches!(
        sevenz.list(&vp("/docs/readme.txt"), ListOptions::default()),
        Err(VfsError::NotADirectory { .. })
    ));
    assert!(matches!(
        sevenz.list(&vp("/missing"), ListOptions::default()),
        Err(VfsError::NotFound { .. })
    ));
}
