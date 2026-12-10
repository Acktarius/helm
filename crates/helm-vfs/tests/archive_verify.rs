#![allow(
    clippy::expect_used,
    reason = "Fixture setup errors should identify the failing test step."
)]

use std::cell::Cell;
use std::io::{Cursor, Write};

use helm_vfs::{
    pack_and_publish, verify_archive, ArchiveKind, ArchiveVerifyError, ArchiveVerifyFailure,
    LocalProvider, PackInput, VPath, WriteOptions,
};

const MEMBER: &str = "payload.txt";

struct Fixture {
    dir: tempfile::TempDir,
    provider: LocalProvider,
    archive: VPath,
}

impl Fixture {
    fn pack(kind: ArchiveKind, bytes: &[u8]) -> Self {
        let dir = tempfile::tempdir().expect("fixture directory");
        std::fs::write(dir.path().join(MEMBER), bytes).expect("member fixture");
        let provider = LocalProvider::new(dir.path().to_path_buf());
        let source = VPath::parse(&format!("/{MEMBER}")).expect("source path");
        let archive = VPath::parse("/test.archive").expect("archive path");
        let inputs = [PackInput {
            member_name: MEMBER,
            source: &source,
        }];
        pack_and_publish(
            &provider,
            &inputs,
            &archive,
            kind,
            &|| false,
            None,
            WriteOptions::default(),
        )
        .expect("pack fixture");
        Self {
            dir,
            provider,
            archive,
        }
    }

    fn corrupt(&self, kind: ArchiveKind, payload: &[u8]) {
        let path = self.dir.path().join("test.archive");
        let mut bytes = std::fs::read(&path).expect("packed archive");
        let offset = match kind {
            ArchiveKind::Zip => bytes
                .windows(payload.len())
                .position(|window| window == payload)
                .expect("stored payload"),
            ArchiveKind::Tar => 0, // A filename byte covered by the tar header checksum.
            ArchiveKind::TarGz => bytes.len() - 8, // First gzip trailer checksum byte.
            ArchiveKind::SevenZ => 32, // First packed byte after the 7z signature header.
            ArchiveKind::Rar => unreachable!("pack fixture format"),
        };
        bytes[offset] ^= 0xff;
        std::fs::write(path, bytes).expect("damaged archive");
    }
}

const FORMATS: [ArchiveKind; 4] = [
    ArchiveKind::Zip,
    ArchiveKind::Tar,
    ArchiveKind::TarGz,
    ArchiveKind::SevenZ,
];

#[test]
fn verifies_valid_members_and_counts_their_bytes() {
    let payload = b"member content";
    for kind in FORMATS {
        let fixture = Fixture::pack(kind, payload);
        let mut members = Vec::new();
        let mut processed = 0;
        verify_archive(
            &fixture.provider,
            &fixture.archive,
            kind,
            &|| false,
            &mut |count| processed += count,
            &mut |name, status| members.push((name.to_owned(), status)),
        )
        .expect("valid archive");
        assert_eq!(processed, payload.len() as u64, "{kind:?}");
        assert_eq!(members, [(MEMBER.to_owned(), Ok(()))], "{kind:?}");
    }
}

#[test]
fn detects_member_corruption_and_container_checksums() {
    let payload = b"recognizable stored content";
    for kind in FORMATS {
        let fixture = Fixture::pack(kind, payload);
        fixture.corrupt(kind, payload);
        let mut failures = Vec::new();
        let result = verify_archive(
            &fixture.provider,
            &fixture.archive,
            kind,
            &|| false,
            &mut |_| {},
            &mut |name, status| {
                if let Err(failure) = status {
                    failures.push((name.to_owned(), failure));
                }
            },
        );
        match kind {
            ArchiveKind::Zip | ArchiveKind::SevenZ => assert!(
                matches!(failures.as_slice(), [(name, ArchiveVerifyFailure::Corrupt(_))] if name == MEMBER),
                "{kind:?}: {failures:?} {result:?}"
            ),
            _ => assert!(
                matches!(
                    result,
                    Err(ArchiveVerifyError::Failure(ArchiveVerifyFailure::Corrupt(
                        _
                    )))
                ),
                "{kind:?}: {result:?}"
            ),
        }
    }
}

#[test]
fn cancellation_stops_inside_a_member_before_reporting_it_ok() {
    let payload = vec![b'x'; 256 * 1024];
    for kind in FORMATS {
        let fixture = Fixture::pack(kind, &payload);
        let processed = Cell::new(0);
        let result = verify_archive(
            &fixture.provider,
            &fixture.archive,
            kind,
            &|| processed.get() > 0,
            &mut |count| processed.set(processed.get() + count),
            &mut |_, status| assert!(status.is_err(), "cancelled member was reported as verified"),
        );
        assert_eq!(result, Err(ArchiveVerifyError::Cancelled), "{kind:?}");
        assert!(
            (1..payload.len() as u64).contains(&processed.get()),
            "{kind:?}"
        );
    }
}

#[test]
fn encrypted_zip_member_is_typed_and_does_not_hide_the_next_member() {
    let fixture = Fixture::pack(ArchiveKind::Zip, b"original");
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file(
        "secret.txt",
        options.with_aes_encryption(zip::AesMode::Aes128, "password"),
    )
    .expect("encrypted entry");
    zip.write_all(b"secret").expect("encrypted content");
    zip.start_file(MEMBER, options).expect("plain entry");
    zip.write_all(b"plain").expect("plain content");
    let bytes = zip.finish().expect("finish archive").into_inner();
    std::fs::write(fixture.dir.path().join("test.archive"), bytes).expect("encrypted archive");

    let mut members = Vec::new();
    verify_archive(
        &fixture.provider,
        &fixture.archive,
        ArchiveKind::Zip,
        &|| false,
        &mut |_| {},
        &mut |name, status| members.push((name.to_owned(), status)),
    )
    .expect("walk both members");
    assert_eq!(
        members,
        [
            (
                "secret.txt".to_owned(),
                Err(ArchiveVerifyFailure::Encrypted)
            ),
            (MEMBER.to_owned(), Ok(())),
        ]
    );
}

#[test]
fn missing_source_and_unsupported_format_are_distinct() {
    let dir = tempfile::tempdir().expect("fixture directory");
    let provider = LocalProvider::new(dir.path().to_path_buf());
    let path = VPath::parse("/missing").expect("missing path");
    let verify = |kind| {
        verify_archive(
            &provider,
            &path,
            kind,
            &|| false,
            &mut |_| {},
            &mut |_, _| {},
        )
    };
    assert!(matches!(
        verify(ArchiveKind::Tar),
        Err(ArchiveVerifyError::Failure(
            ArchiveVerifyFailure::Unreadable(_)
        ))
    ));
    assert!(matches!(
        verify(ArchiveKind::Rar),
        Err(ArchiveVerifyError::Failure(
            ArchiveVerifyFailure::Unsupported(_)
        ))
    ));
}
