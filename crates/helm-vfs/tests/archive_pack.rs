//! Public pack-and-publish behavior across every writable archive format.

#![allow(clippy::expect_used)]

use std::sync::{Arc, Mutex};

use helm_vfs::{
    member_names_for_sources, pack_and_publish, pack_kind_from_name, sniff_archive, ArchiveKind,
    Capabilities, ListOptions, LocalProvider, PackInput, ReadHandle, Result as VfsResult,
    SevenZArchiveProvider, TarArchiveProvider, VPath, VfsError, VfsProvider, WriteHandle,
    WriteOptions, WriteSink, ZipArchiveProvider,
};

#[derive(Clone, Copy)]
enum PublishFault {
    Write,
    Finish,
}

struct FaultingPublishProvider {
    local: LocalProvider,
    fault: PublishFault,
}

impl VfsProvider for FaultingPublishProvider {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            read: true,
            write: true,
            ..Capabilities::default()
        }
    }

    fn read(&self, path: &VPath) -> VfsResult<ReadHandle> {
        self.local.read(path)
    }

    fn write(&self, _path: &VPath, _opts: WriteOptions) -> VfsResult<WriteHandle> {
        Ok(WriteHandle::new(Box::new(FaultingSink {
            fault: self.fault,
        })))
    }
}

struct FaultingSink {
    fault: PublishFault,
}

impl WriteSink for FaultingSink {
    fn write_chunk(&mut self, buf: &[u8]) -> VfsResult<usize> {
        match self.fault {
            PublishFault::Write => Err(VfsError::Io {
                message: "injected archive publish write failure".to_owned(),
            }),
            PublishFault::Finish => Ok(buf.len()),
        }
    }

    fn finish(&mut self) -> VfsResult<()> {
        match self.fault {
            PublishFault::Write => Ok(()),
            PublishFault::Finish => Err(VfsError::Io {
                message: "injected archive publish finish failure".to_owned(),
            }),
        }
    }

    fn abandon(&mut self) {}
}

fn vp(path: &str) -> VPath {
    VPath::parse(path).expect("valid path")
}

fn read_all(provider: &dyn VfsProvider, path: &VPath) -> Vec<u8> {
    let mut handle = provider.read(path).expect("open read");
    let mut bytes = Vec::new();
    let mut buffer = [0; 64];
    loop {
        let count = handle.read(&mut buffer).expect("read");
        if count == 0 {
            return bytes;
        }
        bytes.extend_from_slice(&buffer[..count]);
    }
}

#[test]
fn supported_formats_round_trip_nested_members_and_report_progress() {
    let dir = tempfile::tempdir().expect("tempdir");
    let a_bytes = b"alpha";
    let b_bytes = b"bravo!";
    std::fs::create_dir(dir.path().join("nested")).expect("source directory");
    std::fs::write(dir.path().join("nested/a.txt"), a_bytes).expect("source a");
    std::fs::write(dir.path().join("b.txt"), b_bytes).expect("source b");
    let provider = Arc::new(LocalProvider::new(dir.path().to_path_buf()));
    let a = vp("/nested/a.txt");
    let b = vp("/b.txt");
    let inputs = [
        PackInput {
            member_name: "nested/a.txt",
            source: &a,
        },
        PackInput {
            member_name: "b.txt",
            source: &b,
        },
    ];

    for (name, kind) in [
        ("out.zip", ArchiveKind::Zip),
        ("out.tar", ArchiveKind::Tar),
        ("out.tar.gz", ArchiveKind::TarGz),
        ("out.7z", ArchiveKind::SevenZ),
    ] {
        let progress = Mutex::new(Vec::new());
        let destination = vp(&format!("/{name}"));
        let total = pack_and_publish(
            provider.as_ref(),
            &inputs,
            &destination,
            kind,
            &|| false,
            Some(&|bytes| progress.lock().expect("progress lock").push(bytes)),
            WriteOptions::default(),
        )
        .expect("pack");
        let expected_total = (a_bytes.len() + b_bytes.len()) as u64;
        assert_eq!(total, expected_total);
        assert_eq!(pack_kind_from_name(name), Some(kind));
        assert_eq!(
            *progress.lock().expect("progress lock"),
            vec![a_bytes.len() as u64, expected_total]
        );

        let parent = Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>;
        let archive = mount_packed_archive(kind, parent, destination);
        let root: Vec<_> = archive
            .list(&vp("/"), ListOptions::default())
            .expect("list root")
            .map(|entry| entry.expect("entry").name.display())
            .collect();
        assert_eq!(root, vec!["b.txt", "nested"]);
        assert_eq!(read_all(archive.as_ref(), &vp("/nested/a.txt")), a_bytes);
        assert_eq!(read_all(archive.as_ref(), &vp("/b.txt")), b_bytes);
    }
}

fn mount_packed_archive(
    kind: ArchiveKind,
    parent: Arc<dyn VfsProvider + Send + Sync>,
    destination: VPath,
) -> Box<dyn VfsProvider> {
    match kind {
        ArchiveKind::Zip => Box::new(ZipArchiveProvider::new(parent, destination)),
        ArchiveKind::Tar | ArchiveKind::TarGz => {
            Box::new(TarArchiveProvider::new(parent, destination, kind))
        }
        ArchiveKind::SevenZ => Box::new(SevenZArchiveProvider::new(parent, destination)),
        ArchiveKind::Rar => unreachable!("supported matrix"),
    }
}

#[test]
fn invalid_inputs_and_unsupported_formats_fail_before_publish() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("a.txt"), b"alpha").expect("source");
    let provider = LocalProvider::new(dir.path().to_path_buf());
    let source = vp("/a.txt");
    let destination = vp("/out.zip");

    assert!(matches!(
        pack_and_publish(
            &provider,
            &[],
            &destination,
            ArchiveKind::Zip,
            &|| false,
            None,
            WriteOptions::default(),
        ),
        Err(VfsError::InvalidInput { .. })
    ));

    let unnamed = [PackInput {
        member_name: "",
        source: &source,
    }];
    assert!(matches!(
        pack_and_publish(
            &provider,
            &unnamed,
            &destination,
            ArchiveKind::Zip,
            &|| false,
            None,
            WriteOptions::default(),
        ),
        Err(VfsError::InvalidInput { .. })
    ));

    let input = [PackInput {
        member_name: "a.txt",
        source: &source,
    }];
    assert!(matches!(
        pack_and_publish(
            &provider,
            &input,
            &destination,
            ArchiveKind::Rar,
            &|| false,
            None,
            WriteOptions::default(),
        ),
        Err(VfsError::InvalidInput { .. })
    ));
    assert!(!dir.path().join("out.zip").exists());
}

#[test]
fn interruption_never_replaces_the_destination() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("a.txt"), b"alpha").expect("source");
    std::fs::write(dir.path().join("out.zip"), b"original").expect("destination");
    let provider = LocalProvider::new(dir.path().to_path_buf());
    let source = vp("/a.txt");
    let input = [PackInput {
        member_name: "a.txt",
        source: &source,
    }];

    for stop_at_poll in 1..=3 {
        let polls = std::cell::Cell::new(0);
        let result = pack_and_publish(
            &provider,
            &input,
            &vp("/out.zip"),
            ArchiveKind::Zip,
            &|| {
                polls.set(polls.get() + 1);
                polls.get() == stop_at_poll
            },
            None,
            WriteOptions::default(),
        );
        assert!(matches!(result, Err(VfsError::Other { message }) if message.is_empty()));
        assert_eq!(
            std::fs::read(dir.path().join("out.zip")).expect("destination"),
            b"original"
        );
    }
}

#[test]
fn source_and_publish_failures_are_typed_and_preserve_existing_data() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("a.txt"), b"alpha").expect("source");
    std::fs::write(dir.path().join("out.zip"), b"original").expect("destination");
    let provider = LocalProvider::new(dir.path().to_path_buf());
    let missing = vp("/missing.txt");
    let missing_input = [PackInput {
        member_name: "missing.txt",
        source: &missing,
    }];
    assert!(matches!(
        pack_and_publish(
            &provider,
            &missing_input,
            &vp("/out.zip"),
            ArchiveKind::Zip,
            &|| false,
            None,
            WriteOptions::default(),
        ),
        Err(VfsError::NotFound { .. })
    ));

    let source = vp("/a.txt");
    let input = [PackInput {
        member_name: "a.txt",
        source: &source,
    }];
    assert!(matches!(
        pack_and_publish(
            &provider,
            &input,
            &vp("/missing/out.zip"),
            ArchiveKind::Zip,
            &|| false,
            None,
            WriteOptions::default(),
        ),
        Err(VfsError::NotFound { .. })
    ));
    assert_eq!(
        std::fs::read(dir.path().join("out.zip")).expect("destination"),
        b"original"
    );
}

#[test]
fn sevenz_cancellation_at_publish_leaves_destination_untouched() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("source.txt"), b"source").expect("source");
    let provider = LocalProvider::new(dir.path().to_path_buf());
    let source = vp("/source.txt");
    let input = [PackInput {
        member_name: "source.txt",
        source: &source,
    }];
    let destination = vp("/out.7z");
    let disk_path = dir.path().join("out.7z");

    for existing in [None, Some(b"original")] {
        if let Some(bytes) = existing {
            std::fs::write(&disk_path, bytes).expect("destination");
        }
        let polls = std::cell::Cell::new(0);
        let result = pack_and_publish(
            &provider,
            &input,
            &destination,
            ArchiveKind::SevenZ,
            &|| {
                polls.set(polls.get() + 1);
                polls.get() == input.len() + 2
            },
            None,
            WriteOptions::default(),
        );
        assert!(matches!(result, Err(VfsError::Other { message }) if message.is_empty()));
        assert_eq!(
            std::fs::read(&disk_path).ok().as_deref(),
            existing.map(|b| b.as_slice())
        );
    }
}

#[test]
fn empty_selection_and_truncated_magic_are_rejected_without_guessing() {
    assert!(member_names_for_sources(&[]).is_empty());

    let dir = tempfile::tempdir().expect("tempdir");
    let provider = LocalProvider::new(dir.path().to_path_buf());
    for (name, bytes) in [
        ("tiny.zip", vec![b'P', b'K']),
        ("tiny.7z", vec![b'7', b'z', 0xBC, 0xAF, 0x27]),
        ("tiny.tar", vec![0; 261]),
        ("tiny.tar.gz", vec![0x1f]),
    ] {
        std::fs::write(dir.path().join(name), bytes).expect("truncated archive");
        assert!(matches!(
            sniff_archive(&provider, &vp(&format!("/{name}"))),
            Err(VfsError::InvalidInput { .. })
        ));
    }
}

#[test]
fn destination_write_and_finish_failures_propagate_without_success() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("source.txt"), b"source").expect("source");
    let source = vp("/source.txt");
    let input = [PackInput {
        member_name: "source.txt",
        source: &source,
    }];

    for fault in [PublishFault::Write, PublishFault::Finish] {
        let provider = FaultingPublishProvider {
            local: LocalProvider::new(dir.path().to_path_buf()),
            fault,
        };
        assert!(matches!(
            pack_and_publish(
                &provider,
                &input,
                &vp("/archive.zip"),
                ArchiveKind::Zip,
                &|| false,
                None,
                WriteOptions::default(),
            ),
            Err(VfsError::Io { .. })
        ));
    }
    assert!(!dir.path().join("archive.zip").exists());
}
