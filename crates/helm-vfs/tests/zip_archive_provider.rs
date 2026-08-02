//! `ZipArchiveProvider` against a FakeVfs parent (rewrite-on-commit).

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::io::{Cursor, Write};
use std::sync::Arc;

use helm_testkit::FakeVfs;
use helm_vfs::{
    DeleteMode, FileType, ListOptions, RenameOptions, VPath, VfsError, VfsProvider, WriteOptions,
    ZipArchiveProvider,
};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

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

/// Build a stored zip containing `photos/a.jpg` with fixture bytes.
fn fixture_zip_bytes() -> (Vec<u8>, Vec<u8>) {
    let photo = b"JPEG-FIXTURE-BYTES".to_vec();
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        zip.add_directory("photos/", opts).expect("dir");
        zip.start_file("photos/a.jpg", opts).expect("start");
        zip.write_all(&photo).expect("write member");
        zip.finish().expect("finish zip");
    }
    (cursor.into_inner(), photo)
}

fn open_zip_on_fake() -> (Arc<FakeVfs>, ZipArchiveProvider, Vec<u8>, Vec<u8>) {
    let (zip_bytes, photo) = fixture_zip_bytes();
    let original = zip_bytes.clone();
    let parent = Arc::new(
        FakeVfs::builder()
            .dir("/data")
            .file_with_content("/data/backup.zip", zip_bytes)
            .build(),
    );
    let zip = ZipArchiveProvider::new(
        Arc::clone(&parent) as Arc<dyn VfsProvider + Send + Sync>,
        vp("/data/backup.zip"),
    );
    (parent, zip, photo, original)
}

#[test]
fn list_and_read_a_zip_member() {
    let (_parent, zip, photo, _original) = open_zip_on_fake();

    let root = list_names(&zip, &vp("/"));
    assert_eq!(root, vec!["photos".to_string()], "fixture root children");

    let photos = list_names(&zip, &vp("/photos"));
    assert_eq!(
        photos,
        vec!["a.jpg".to_string()],
        "photos/ children from fixture"
    );

    let meta = zip.metadata(&vp("/photos/a.jpg")).expect("meta");
    assert_eq!(meta.file_type, FileType::File);
    assert_eq!(meta.size, photo.len() as u64);

    let got = read_all(&zip, &vp("/photos/a.jpg"));
    assert_eq!(got, photo, "member bytes must match fixture");
}

#[test]
fn watch_is_unsupported_and_caps_report_watch_false() {
    let (_parent, zip, _photo, _original) = open_zip_on_fake();
    let caps = zip.capabilities();
    assert!(!caps.watch, "archive providers must not claim watch");
    assert!(caps.list && caps.read && caps.write && caps.atomic_publish);

    let err = zip.watch(&vp("/")).expect_err("watch must refuse");
    assert!(
        matches!(err, VfsError::Unsupported { op: "watch" }),
        "expected Unsupported(watch), got {err:?}"
    );
}

#[test]
fn write_new_member_is_visible_after_finish() {
    let (parent, zip, _photo, original) = open_zip_on_fake();
    let dest = vp("/photos/readme.txt");
    let payload = b"hello from rewrite".to_vec();

    {
        let mut handle = zip
            .write(&dest, WriteOptions::default())
            .expect("open write");
        handle.write_all(&payload).expect("write bytes");
        handle.finish().expect("publish rewrite");
    }

    let names = list_names(&zip, &vp("/photos"));
    assert!(
        names.iter().any(|n| n == "readme.txt"),
        "finished write must appear in list, got {names:?}"
    );
    assert_eq!(read_all(&zip, &dest), payload);

    let after = read_all(parent.as_ref(), &vp("/data/backup.zip"));
    assert_ne!(after, original, "parent archive blob must be replaced");
}

#[test]
fn abandoned_member_write_leaves_original_archive_intact() {
    let (parent, zip, photo, original) = open_zip_on_fake();
    let dest = vp("/photos/doomed.txt");

    {
        let mut handle = zip
            .write(&dest, WriteOptions::default())
            .expect("open write");
        handle.write_all(b"should never publish").expect("stage");
        handle.abandon();
    }

    assert_eq!(
        read_all(parent.as_ref(), &vp("/data/backup.zip")),
        original,
        "abandoned write must not replace the parent archive blob"
    );
    assert_eq!(
        list_names(&zip, &vp("/photos")),
        vec!["a.jpg".to_string()],
        "member list must be unchanged after abandon"
    );
    assert_eq!(read_all(&zip, &vp("/photos/a.jpg")), photo);
    assert!(
        matches!(zip.metadata(&dest), Err(VfsError::NotFound { .. })),
        "abandoned destination must not exist"
    );
}

#[test]
fn mkdir_is_visible_after_publish() {
    let (parent, zip, _photo, original) = open_zip_on_fake();

    zip.mkdir(&vp("/albums")).expect("mkdir");

    let root = list_names(&zip, &vp("/"));
    assert!(
        root.iter().any(|n| n == "albums"),
        "mkdir must show in root list, got {root:?}"
    );
    let meta = zip.metadata(&vp("/albums")).expect("meta");
    assert_eq!(meta.file_type, FileType::Dir);

    let after = read_all(parent.as_ref(), &vp("/data/backup.zip"));
    assert_ne!(after, original, "mkdir must rewrite the parent archive");
}

#[test]
fn delete_member_removes_it_without_os_path() {
    let (_parent, zip, _photo, _original) = open_zip_on_fake();

    // Archive providers have no OS path — trash-in-archive is member delete.
    assert!(
        matches!(
            zip.to_os_path(&vp("/photos/a.jpg")),
            Err(VfsError::Unsupported { op: "to_os_path" })
        ),
        "to_os_path must stay unsupported"
    );

    zip.delete(&vp("/photos/a.jpg"), DeleteMode::Single)
        .expect("delete member");

    assert!(matches!(
        zip.metadata(&vp("/photos/a.jpg")),
        Err(VfsError::NotFound { .. })
    ));
    assert_eq!(list_names(&zip, &vp("/photos")), Vec::<String>::new());
}

#[test]
fn rename_member_moves_within_archive() {
    let (_parent, zip, photo, _original) = open_zip_on_fake();

    zip.rename(
        &vp("/photos/a.jpg"),
        &vp("/photos/b.jpg"),
        RenameOptions::default(),
    )
    .expect("rename");

    assert!(matches!(
        zip.metadata(&vp("/photos/a.jpg")),
        Err(VfsError::NotFound { .. })
    ));
    assert_eq!(read_all(&zip, &vp("/photos/b.jpg")), photo);
}

#[test]
fn truncated_zip_list_returns_typed_error() {
    // Truncated after a partial local-file header — must not panic.
    let truncated = {
        let (full, _) = fixture_zip_bytes();
        assert!(full.len() > 40, "fixture must be large enough to truncate");
        full[..40].to_vec()
    };
    let parent = Arc::new(
        FakeVfs::builder()
            .dir("/data")
            .file_with_content("/data/broken.zip", truncated)
            .build(),
    );
    let zip = ZipArchiveProvider::new(
        Arc::clone(&parent) as Arc<dyn VfsProvider + Send + Sync>,
        vp("/data/broken.zip"),
    );

    let err = zip
        .list(&vp("/"), ListOptions::default())
        .expect_err("truncated zip must fail typed");
    assert!(
        matches!(
            err,
            VfsError::InvalidInput { .. } | VfsError::Io { .. } | VfsError::Other { .. }
        ),
        "truncated zip must be a typed error, got {err:?}"
    );
}

#[test]
fn encrypted_member_read_is_refused() {
    let photo = b"secret-bytes";
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zw = ZipWriter::new(&mut cursor);
        let opts = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .with_aes_encryption(zip::AesMode::Aes128, "password");
        zw.start_file("secret.txt", opts).expect("start");
        zw.write_all(photo).expect("write");
        zw.finish().expect("finish");
    }
    let zip_bytes = cursor.into_inner();
    let parent = Arc::new(
        FakeVfs::builder()
            .dir("/data")
            .file_with_content("/data/enc.zip", zip_bytes)
            .build(),
    );
    let zip = ZipArchiveProvider::new(
        Arc::clone(&parent) as Arc<dyn VfsProvider + Send + Sync>,
        vp("/data/enc.zip"),
    );

    let err = zip.read(&vp("/secret.txt")).expect_err("encrypted read");
    assert!(
        matches!(
            err,
            VfsError::Unsupported { op: "read" } | VfsError::InvalidInput { .. }
        ),
        "encrypted member must be a typed refusal, got {err:?}"
    );
}
