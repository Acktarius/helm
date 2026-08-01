//! `TarArchiveProvider` against a FakeVfs parent (rewrite-on-commit).

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::io::Write;
use std::sync::Arc;

use helm_testkit::FakeVfs;
use helm_vfs::{
    ArchiveKind, DeleteMode, FileType, ListOptions, RenameOptions, TarArchiveProvider, VPath,
    VfsError, VfsProvider, WriteOptions,
};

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

/// Build an uncompressed ustar containing `photos/a.jpg` with fixture bytes.
fn fixture_tar_bytes() -> (Vec<u8>, Vec<u8>) {
    let photo = b"JPEG-FIXTURE-BYTES".to_vec();
    let mut tar_buf = Vec::new();
    {
        let mut builder = tar::Builder::new(&mut tar_buf);
        let mut dir = tar::Header::new_gnu();
        dir.set_path("photos/").expect("dir path");
        dir.set_entry_type(tar::EntryType::Directory);
        dir.set_size(0);
        dir.set_mode(0o755);
        dir.set_cksum();
        builder.append(&dir, std::io::empty()).expect("append dir");

        let mut file = tar::Header::new_gnu();
        file.set_path("photos/a.jpg").expect("file path");
        file.set_size(photo.len() as u64);
        file.set_mode(0o644);
        file.set_cksum();
        builder
            .append(&file, photo.as_slice())
            .expect("append file");
        builder.finish().expect("finish tar");
    }
    (tar_buf, photo)
}

fn gzip_wrap(tar_bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = flate2::write::GzEncoder::new(&mut out, flate2::Compression::default());
        encoder.write_all(tar_bytes).expect("gzip write");
        encoder.finish().expect("gzip finish");
    }
    out
}

fn open_tar_on_fake() -> (Arc<FakeVfs>, TarArchiveProvider, Vec<u8>, Vec<u8>) {
    let (tar_bytes, photo) = fixture_tar_bytes();
    let original = tar_bytes.clone();
    let parent = Arc::new(
        FakeVfs::builder()
            .dir("/data")
            .file_with_content("/data/backup.tar", tar_bytes)
            .build(),
    );
    let tar = TarArchiveProvider::new(
        Arc::clone(&parent) as Arc<dyn VfsProvider + Send + Sync>,
        vp("/data/backup.tar"),
        ArchiveKind::Tar,
    );
    (parent, tar, photo, original)
}

fn open_tar_gz_on_fake() -> (Arc<FakeVfs>, TarArchiveProvider, Vec<u8>, Vec<u8>) {
    let (tar_bytes, photo) = fixture_tar_bytes();
    let gz_bytes = gzip_wrap(&tar_bytes);
    let original = gz_bytes.clone();
    let parent = Arc::new(
        FakeVfs::builder()
            .dir("/data")
            .file_with_content("/data/backup.tar.gz", gz_bytes)
            .build(),
    );
    let tar = TarArchiveProvider::new(
        Arc::clone(&parent) as Arc<dyn VfsProvider + Send + Sync>,
        vp("/data/backup.tar.gz"),
        ArchiveKind::TarGz,
    );
    (parent, tar, photo, original)
}

#[test]
fn list_and_read_a_plain_tar_member() {
    let (_parent, tar, photo, _original) = open_tar_on_fake();

    let root = list_names(&tar, &vp("/"));
    assert_eq!(root, vec!["photos".to_string()], "fixture root children");

    let photos = list_names(&tar, &vp("/photos"));
    assert_eq!(
        photos,
        vec!["a.jpg".to_string()],
        "photos/ children from fixture"
    );

    let meta = tar.metadata(&vp("/photos/a.jpg")).expect("meta");
    assert_eq!(meta.file_type, FileType::File);
    assert_eq!(meta.size, photo.len() as u64);

    let got = read_all(&tar, &vp("/photos/a.jpg"));
    assert_eq!(got, photo, "member bytes must match fixture");
}

#[test]
fn list_and_read_a_tar_gz_member() {
    let (_parent, tar, photo, _original) = open_tar_gz_on_fake();

    let root = list_names(&tar, &vp("/"));
    assert_eq!(root, vec!["photos".to_string()], "tar.gz root children");

    let got = read_all(&tar, &vp("/photos/a.jpg"));
    assert_eq!(got, photo, "tar.gz member bytes must match fixture");
}

#[test]
fn watch_is_unsupported_and_caps_report_watch_false() {
    let (_parent, tar, _photo, _original) = open_tar_on_fake();
    let caps = tar.capabilities();
    assert!(!caps.watch, "archive providers must not claim watch");
    assert!(caps.list && caps.read && caps.write && caps.atomic_publish);

    let err = tar.watch(&vp("/")).expect_err("watch must refuse");
    assert!(
        matches!(err, VfsError::Unsupported { op: "watch" }),
        "expected Unsupported(watch), got {err:?}"
    );
}

#[test]
fn write_new_member_is_visible_after_finish() {
    let (parent, tar, _photo, original) = open_tar_on_fake();
    let dest = vp("/photos/readme.txt");
    let payload = b"hello from rewrite".to_vec();

    {
        let mut handle = tar
            .write(&dest, WriteOptions::default())
            .expect("open write");
        handle.write_all(&payload).expect("write bytes");
        handle.finish().expect("publish rewrite");
    }

    let names = list_names(&tar, &vp("/photos"));
    assert!(
        names.iter().any(|n| n == "readme.txt"),
        "finished write must appear in list, got {names:?}"
    );
    assert_eq!(read_all(&tar, &dest), payload);

    let after = read_all(parent.as_ref(), &vp("/data/backup.tar"));
    assert_ne!(after, original, "parent archive blob must be replaced");
}

#[test]
fn abandoned_member_write_leaves_original_archive_intact() {
    let (parent, tar, photo, original) = open_tar_on_fake();
    let dest = vp("/photos/doomed.txt");

    {
        let mut handle = tar
            .write(&dest, WriteOptions::default())
            .expect("open write");
        handle.write_all(b"should never publish").expect("stage");
        handle.abandon();
    }

    assert_eq!(
        read_all(parent.as_ref(), &vp("/data/backup.tar")),
        original,
        "abandoned write must not replace the parent archive blob"
    );
    assert_eq!(
        list_names(&tar, &vp("/photos")),
        vec!["a.jpg".to_string()],
        "member list must be unchanged after abandon"
    );
    assert_eq!(read_all(&tar, &vp("/photos/a.jpg")), photo);
    assert!(
        matches!(tar.metadata(&dest), Err(VfsError::NotFound { .. })),
        "abandoned destination must not exist"
    );
}

#[test]
fn mkdir_is_visible_after_publish() {
    let (parent, tar, _photo, original) = open_tar_on_fake();

    tar.mkdir(&vp("/albums")).expect("mkdir");

    let root = list_names(&tar, &vp("/"));
    assert!(
        root.iter().any(|n| n == "albums"),
        "mkdir must show in root list, got {root:?}"
    );
    let meta = tar.metadata(&vp("/albums")).expect("meta");
    assert_eq!(meta.file_type, FileType::Dir);

    let after = read_all(parent.as_ref(), &vp("/data/backup.tar"));
    assert_ne!(after, original, "mkdir must rewrite the parent archive");
}

#[test]
fn delete_member_removes_it_without_os_path() {
    let (_parent, tar, _photo, _original) = open_tar_on_fake();

    assert!(
        matches!(
            tar.to_os_path(&vp("/photos/a.jpg")),
            Err(VfsError::Unsupported { op: "to_os_path" })
        ),
        "to_os_path must stay unsupported"
    );

    tar.delete(&vp("/photos/a.jpg"), DeleteMode::Single)
        .expect("delete member");

    assert!(matches!(
        tar.metadata(&vp("/photos/a.jpg")),
        Err(VfsError::NotFound { .. })
    ));
    assert_eq!(list_names(&tar, &vp("/photos")), Vec::<String>::new());
}

#[test]
fn rename_member_moves_within_archive() {
    let (_parent, tar, photo, _original) = open_tar_on_fake();

    tar.rename(
        &vp("/photos/a.jpg"),
        &vp("/photos/b.jpg"),
        RenameOptions::default(),
    )
    .expect("rename");

    assert!(matches!(
        tar.metadata(&vp("/photos/a.jpg")),
        Err(VfsError::NotFound { .. })
    ));
    assert_eq!(read_all(&tar, &vp("/photos/b.jpg")), photo);
}

#[test]
fn truncated_tar_list_returns_typed_error() {
    // Truncated after a partial header — must not panic.
    let truncated = {
        let (full, _) = fixture_tar_bytes();
        assert!(full.len() > 100, "fixture must be large enough to truncate");
        full[..100].to_vec()
    };
    let parent = Arc::new(
        FakeVfs::builder()
            .dir("/data")
            .file_with_content("/data/broken.tar", truncated)
            .build(),
    );
    let tar = TarArchiveProvider::new(
        Arc::clone(&parent) as Arc<dyn VfsProvider + Send + Sync>,
        vp("/data/broken.tar"),
        ArchiveKind::Tar,
    );

    let err = tar
        .list(&vp("/"), ListOptions::default())
        .expect_err("truncated tar must fail typed");
    assert!(
        matches!(
            err,
            VfsError::InvalidInput { .. } | VfsError::Io { .. } | VfsError::Other { .. }
        ),
        "truncated tar must be a typed error, got {err:?}"
    );
}
