use super::*;
use std::io::{self, Write};
use std::sync::atomic::AtomicBool;

struct Bytes {
    bytes: Arc<[u8]>,
    opens: AtomicUsize,
    largest_request: Arc<AtomicUsize>,
}

struct Source {
    bytes: Arc<[u8]>,
    offset: usize,
    largest_request: Arc<AtomicUsize>,
}

impl VfsProvider for Bytes {
    fn capabilities(&self) -> crate::Capabilities {
        crate::Capabilities {
            read: true,
            metadata: true,
            ..Default::default()
        }
    }

    fn metadata(&self, _: &VPath) -> Result<Metadata> {
        Ok(entry_metadata(
            false,
            false,
            self.bytes.len() as u64,
            Some(1),
        ))
    }

    fn read(&self, _: &VPath) -> Result<ReadHandle> {
        self.opens.fetch_add(1, Ordering::Relaxed);
        Ok(ReadHandle::new(Box::new(Source {
            bytes: Arc::clone(&self.bytes),
            offset: 0,
            largest_request: Arc::clone(&self.largest_request),
        })))
    }
}

impl ReadSource for Source {
    fn read_chunk(&mut self, buf: &mut [u8]) -> Result<usize> {
        self.largest_request.fetch_max(buf.len(), Ordering::Relaxed);
        let count = buf.len().min(self.bytes.len() - self.offset);
        buf[..count].copy_from_slice(&self.bytes[self.offset..self.offset + count]);
        self.offset += count;
        Ok(count)
    }
}

fn fixture(writer: impl Write, size: u64) {
    let mut tar = tar::Builder::new(writer);
    for name in ["one", "two", "three"] {
        let mut header = tar::Header::new_ustar();
        header.set_mode(0o644);
        header.set_size(size);
        tar.append_data(&mut header, name, io::repeat(b'x').take(size))
            .unwrap();
    }
    tar.finish().unwrap();
}

fn source(bytes: Vec<u8>) -> Arc<Bytes> {
    Arc::new(Bytes {
        bytes: bytes.into(),
        opens: AtomicUsize::default(),
        largest_request: Arc::default(),
    })
}

#[test]
fn tar_index_cap_failure_publishes_no_members() {
    let mut bytes = Vec::new();
    fixture(&mut bytes, 1);
    let parent: Arc<dyn VfsProvider + Send + Sync> = source(bytes);
    for (limits, expected) in [
        (
            Limits {
                members: 2,
                bytes: 4096,
            },
            "members",
        ),
        (
            Limits {
                members: 3,
                bytes: 4,
            },
            "bytes",
        ),
    ] {
        let cache = Cache {
            limits,
            ..Cache::default()
        };
        let path = VPath::root();
        let error = cache.get(&parent, &path, ArchiveKind::Tar, None).err();
        assert!(
            matches!(error, Some(VfsError::ArchiveIndexLimit { limit, .. }) if limit == expected)
        );
        assert!(!cache.status().unwrap().building);
        let current = cache.current.lock().unwrap();
        assert!(current
            .as_ref()
            .unwrap()
            .result
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .is_err());
    }
}

#[test]
fn tar_bzip2_cursor_decodes_in_order_to_each_member_end() {
    let size = 2 * CHUNK as u64;
    let mut encoder = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::fast());
    fixture(&mut encoder, size);
    let input = source(encoder.finish().unwrap());
    let parent: Arc<dyn VfsProvider + Send + Sync> = input.clone();
    let cache = Cache::default();
    let path = VPath::root();
    let kind = ArchiveKind::TarBzip2;
    let (index, build) = cache.get(&parent, &path, kind, None).unwrap();
    assert_eq!(input.opens.load(Ordering::Relaxed), 1);
    for (position, name) in ["one", "two", "three"].into_iter().enumerate() {
        let member = member(&index, &path, name).unwrap();
        let mut handle = read(
            build.clone(),
            parent.clone(),
            path.clone(),
            kind,
            member,
            None,
        )
        .unwrap();
        let mut buffer = vec![0; CHUNK];
        let mut total = 0;
        loop {
            let count = handle.read(&mut buffer).unwrap();
            if count == 0 {
                break;
            }
            assert!(buffer[..count].iter().all(|&byte| byte == b'x'));
            total += count as u64;
        }
        assert_eq!(total, size);
        let cursor = build.cursor.lock().unwrap();
        assert_eq!(
            cursor.as_ref().unwrap().position,
            (position as u64 + 1) * (size + 512)
        );
        assert_eq!(input.opens.load(Ordering::Relaxed), 2);
    }
    assert!(input.largest_request.load(Ordering::Relaxed) <= CHUNK);
}

#[test]
fn tar_index_one_cancelled_lease_keeps_the_other_waiter_live() {
    let cancelled = Arc::new(AtomicBool::new(false));
    let flag = cancelled.clone();
    let first = Arc::new(Lease {
        cancel: Some(Arc::new(move || flag.load(Ordering::Acquire))),
    });
    let second = Arc::new(Lease { cancel: None });
    let mut waiters = Waiters {
        leases: vec![Arc::downgrade(&first), Arc::downgrade(&second)],
        ..Default::default()
    };
    cancelled.store(true, Ordering::Release);
    assert!(waiters.has_waiters());
    assert_eq!(waiters.leases.len(), 1);
    drop(second);
    assert!(!waiters.has_waiters());
}

#[test]
fn tar_gzip_index_discards_large_payload_in_bounded_chunks() {
    // Generate the archive without a full expanded archive or member in memory.
    let size = 64 * 1024 * 1024;
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    fixture(&mut encoder, size);
    let parent = source(encoder.finish().unwrap());
    let path = VPath::root();
    let mut decoder = Cursor::open(
        parent.as_ref(),
        &path,
        ArchiveKind::TarGz,
        Arc::default(),
        None,
    )
    .unwrap();
    let members = tar_headers::index(&mut decoder, Limits::default(), "/", |_| {}).unwrap();
    assert_eq!(members.len(), 3);
    assert_eq!(decoder.position, 3 * (size + 512) + 1024);
    assert_eq!(decoder.largest_read, CHUNK);
    let retained = members.capacity() * std::mem::size_of::<Member>()
        + members.iter().map(|member| member.key.len()).sum::<usize>();
    assert!(retained <= CHUNK);
}
