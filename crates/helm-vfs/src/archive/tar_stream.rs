//! Streaming tar input and decoded offsets.

use std::io::{self, BufRead, BufReader, Read};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use flate2::read::MultiGzDecoder;

use crate::{ArchiveKind, ReadHandle, Result, VPath, VfsError, VfsProvider};

pub(super) const CHUNK: usize = 64 * 1024;

type Liveness = Arc<dyn Fn() -> bool + Send + Sync>;

pub(super) struct Cursor {
    reader: Box<dyn Read + Send>,
    pub position: u64,
    #[cfg(test)]
    pub largest_read: usize,
    live: Option<Liveness>,
}

impl Cursor {
    pub fn open(
        parent: &dyn VfsProvider,
        path: &VPath,
        kind: ArchiveKind,
        compressed: Arc<AtomicU64>,
        live: Option<Liveness>,
    ) -> Result<Self> {
        let source = Input {
            handle: parent.read(path)?,
            compressed,
            live: live.clone(),
        };
        let reader: Box<dyn Read + Send> = match kind {
            ArchiveKind::Tar => Box::new(source),
            ArchiveKind::TarGz => Box::new(MultiGzDecoder::new(source)),
            ArchiveKind::TarXz => Box::new(XzStreams::new(BufReader::new(source))),
            ArchiveKind::TarZstd => {
                let mut decoder = zstd::stream::read::Decoder::new(source)
                    .map_err(|err| super::tar::map_tar_io(&err, &path.display()))?;
                decoder
                    .window_log_max(27)
                    .map_err(|err| super::tar::map_tar_io(&err, &path.display()))?;
                Box::new(decoder)
            }
            ArchiveKind::TarBzip2 => Box::new(bzip2::read::MultiBzDecoder::new(source)),
            _ => return Err(VfsError::Unsupported { op: "tar decoder" }),
        };
        Ok(Self {
            reader,
            position: 0,
            #[cfg(test)]
            largest_read: 0,
            live,
        })
    }

    pub fn skip(&mut self, mut bytes: u64, buffer: &mut [u8]) -> io::Result<()> {
        while bytes > 0 {
            let count = bytes.min(buffer.len() as u64) as usize;
            self.read_exact(&mut buffer[..count])?;
            bytes -= count as u64;
        }
        Ok(())
    }
}

impl Read for Cursor {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        check_live(&self.live)?;
        let len = buf.len().min(CHUNK);
        #[cfg(test)]
        {
            self.largest_read = self.largest_read.max(len);
        }
        let read = self.reader.read(&mut buf[..len])?;
        self.position += read as u64;
        Ok(read)
    }
}

// The library's multi-stream reader advances through empty streams recursively.
// Advance iteratively so input with many concatenated empty streams stays bounded.
struct XzStreams<R: BufRead>(Option<lzma_rust2::XzReader<R>>);

impl<R: BufRead> XzStreams<R> {
    fn new(input: R) -> Self {
        Self(Some(lzma_rust2::XzReader::new(input, false)))
    }
}

impl<R: BufRead> Read for XzStreams<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        while let Some(mut stream) = self.0.take() {
            let count = stream.read(buf)?;
            if count > 0 {
                self.0 = Some(stream);
                return Ok(count);
            }
            let mut input = stream.into_inner();
            if next_xz_stream(&mut input)? {
                self.0 = Some(lzma_rust2::XzReader::new(input, false));
            }
        }
        Ok(0)
    }
}

fn next_xz_stream(input: &mut impl BufRead) -> io::Result<bool> {
    let mut padding = 0;
    loop {
        let bytes = input.fill_buf()?;
        let zeros = bytes.iter().take_while(|&&byte| byte == 0).count();
        let boundary = bytes.is_empty() || zeros < bytes.len();
        let has_stream = !bytes.is_empty();
        padding = (padding + zeros) % 4;
        input.consume(zeros);
        if boundary {
            return if padding == 0 {
                Ok(has_stream)
            } else {
                Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "invalid XZ stream padding",
                ))
            };
        }
    }
}

struct Input {
    handle: ReadHandle,
    compressed: Arc<AtomicU64>,
    live: Option<Liveness>,
}

impl Read for Input {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        check_live(&self.live)?;
        let len = buf.len().min(CHUNK);
        let read = self
            .handle
            .read(&mut buf[..len])
            .map_err(io::Error::other)?;
        self.compressed.fetch_add(read as u64, Ordering::Relaxed);
        Ok(read)
    }
}

fn check_live(live: &Option<Liveness>) -> io::Result<()> {
    if live.as_ref().is_some_and(|live| !live()) {
        // read_exact retries Interrupted, so preserve cancellation as a typed inner error.
        Err(io::Error::other(cancelled()))
    } else {
        Ok(())
    }
}

pub(super) fn cancelled() -> VfsError {
    VfsError::Other {
        message: "archive indexing cancelled".into(),
    }
}
