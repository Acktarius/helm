//! Encode independent seekable ZIP members, then concatenate their local records
//! in selection order. The staged sink sees one pass, including the final directory.

use std::collections::{HashSet, VecDeque};
use std::io::{self, BufWriter, Read, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{channel, sync_channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::Duration;

use tempfile::{spooled_tempfile, SpooledTempFile};
use zip::write::SimpleFileOptions;
use zip::{AesMode, CompressionMethod, ZipArchive, ZipWriter};

use super::pack::{check_interrupt, PackEncryption, PackInput, PackOptions};
use crate::{
    ArchiveInspectLimits, Result, VPath, VfsError, VfsProvider, WriteHandle, WriteOptions,
};

// At most 12 outstanding members per worker, 24 MiB at eight workers.
// Larger records spill to unlinked files. Seekable headers keep bit 3 clear
// even for Stored members.
const MEMBER_RAM: usize = 256 * 1024;
type Member = ZipArchive<SpooledTempFile>;

fn zip_error(error: impl std::fmt::Display) -> VfsError {
    VfsError::Io {
        message: format!("zip encode: {error}"),
    }
}

fn already_compressed(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ext)| {
        matches!(
            ext.to_ascii_lowercase().as_str(),
            "zip"
                | "7z"
                | "rar"
                | "gz"
                | "xz"
                | "bz2"
                | "zst"
                | "png"
                | "jpg"
                | "jpeg"
                | "webp"
                | "mp3"
                | "mp4"
                | "mkv"
                | "mov"
                | "flac"
                | "webm"
                | "woff2"
        )
    })
}

fn encode(
    provider: &dyn VfsProvider,
    input: PackInput<'_>,
    encryption: Option<PackEncryption<'_>>,
    interrupt: &dyn Fn() -> bool,
    consumed: &dyn Fn(u64),
    buf: &mut [u8],
) -> Result<Member> {
    check_interrupt(interrupt)?;
    let mut source = provider.read(input.source)?;
    let mut n = source.read(buf)?;
    let mut zip = ZipWriter::new(spooled_tempfile(MEMBER_RAM));
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let options = if let Some(key) = encryption {
        stored.with_aes_encryption(AesMode::Aes256, key.password.expose_secret())
    } else if n < 64 || already_compressed(input.member_name) {
        stored
    } else {
        stored
            .compression_method(CompressionMethod::Deflated)
            .compression_level(Some(1))
    };
    zip.start_file(input.member_name, options)
        .map_err(zip_error)?;
    let mut size = 0;
    while n > 0 {
        check_interrupt(interrupt)?;
        zip.write_all(&buf[..n]).map_err(zip_error)?;
        size += n as u64;
        consumed(n as u64);
        check_interrupt(interrupt)?;
        n = source.read(buf)?;
    }
    let mut member = zip.finish_into_readable().map_err(zip_error)?;
    let limits = ArchiveInspectLimits::default();
    if encryption.is_none() && size > limits.ratio_floor_bytes {
        let compressed = member.by_index_raw(0).map_err(zip_error)?.compressed_size();
        if size / compressed.max(1) > limits.max_expansion_ratio {
            // Keep our own expansion guard intact. Reuse the exact bytes we
            // encoded, even if the original file has since changed.
            let mut reader = member.by_index(0).map_err(zip_error)?;
            let mut plain = ZipWriter::new(spooled_tempfile(MEMBER_RAM));
            plain
                .start_file(input.member_name, stored)
                .map_err(zip_error)?;
            loop {
                check_interrupt(interrupt)?;
                let n = reader.read(buf).map_err(zip_error)?;
                if n == 0 {
                    break;
                }
                plain.write_all(&buf[..n]).map_err(zip_error)?;
            }
            return plain.finish_into_readable().map_err(zip_error);
        }
    }
    Ok(member)
}

struct StagedZip<'a> {
    provider: &'a dyn VfsProvider,
    destination: &'a VPath,
    options: WriteOptions,
    sink: Option<WriteHandle>,
    interrupt: &'a dyn Fn() -> bool,
    error: Option<VfsError>,
}

impl Write for StagedZip<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        // BufWriter retries a failed flush on drop. Never reopen the
        // destination or retry a partial write after the first error.
        if self.error.is_some() {
            return Err(io::Error::other("ZIP write already failed"));
        }
        check_interrupt(self.interrupt)
            .and_then(|()| {
                // A buffered archive does not touch the target before there
                // are bytes to publish, including on an early read failure.
                let sink = match &mut self.sink {
                    Some(sink) => sink,
                    empty => empty.insert(
                        self.provider
                            .write(self.destination, std::mem::take(&mut self.options))?,
                    ),
                };
                sink.write(buf)
            })
            .map_err(|error| {
                self.error = Some(error);
                io::Error::other("ZIP write failed")
            })
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(super) fn stream_zip(
    provider: &dyn VfsProvider,
    inputs: &[PackInput<'_>],
    destination: &VPath,
    interrupt: &dyn Fn() -> bool,
    progress: Option<&(dyn Fn(u64) + Sync)>,
    options: PackOptions<'_>,
) -> Result<(WriteHandle, u64)> {
    check_interrupt(interrupt)?;
    let encryption = options.encryption;
    // merge_archive would silently replace the first central directory entry.
    let mut names = HashSet::with_capacity(inputs.len());
    for input in inputs {
        if !names.insert(input.member_name) {
            return Err(zip_error(format!("duplicate member {}", input.member_name)));
        }
    }
    let mut staged = StagedZip {
        provider,
        destination,
        options: options.write,
        sink: None,
        interrupt,
        error: None,
    };
    let result = (|| {
        let mut buffered = BufWriter::with_capacity(128 * 1024, &mut staged);
        let mut zip = ZipWriter::new_stream(&mut buffered);
        let total = AtomicU64::new(0);
        let reported = std::cell::Cell::new(None);
        let report = || {
            if let Some(callback) = progress {
                let bytes = total.load(Relaxed);
                if reported.replace(Some(bytes)) != Some(bytes) {
                    callback(bytes);
                }
            }
        };
        let merge = |member| zip.merge_archive(member).map_err(zip_error);
        if let Some(reader) = provider.parallel_reader().filter(|_| {
            // A pair of small inputs costs more to dispatch than to read.
            inputs.len() >= 3
                && encryption.is_none()
                && inputs.iter().all(|i| provider.is_local_at(i.source))
        }) {
            parallel(reader, inputs, interrupt, &total, report, merge)?;
        } else {
            let mut merge = merge;
            let mut buf = vec![0; 64 * 1024];
            for input in inputs {
                merge(encode(
                    provider,
                    *input,
                    encryption,
                    interrupt,
                    &|n| {
                        total.fetch_add(n, Relaxed);
                        report();
                    },
                    &mut buf,
                )?)?;
            }
        }
        check_interrupt(interrupt)?;
        zip.finish().map_err(zip_error)?;
        buffered.flush().map_err(zip_error)?;
        Ok(total.load(Relaxed))
    })();
    let total = staged.error.map_or(result, Err)?;
    let sink = staged.sink.ok_or_else(|| zip_error("empty ZIP output"))?;
    Ok((sink, total))
}

fn parallel(
    provider: &(dyn VfsProvider + Sync),
    inputs: &[PackInput<'_>],
    interrupt: &dyn Fn() -> bool,
    total: &AtomicU64,
    report: impl Fn(),
    mut merge: impl FnMut(Member) -> Result<()>,
) -> Result<()> {
    let width = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(
            provider
                .parallel_items_between(inputs[0].source, inputs[0].source)
                .clamp(1, 8),
        )
        .min(inputs.len());
    let stopped = AtomicBool::new(false);
    let stop = || stopped.load(Relaxed);
    let consumed = |n| {
        total.fetch_add(n, Relaxed);
    };
    // One reply per slot lets a free worker take the next file even when
    // a large earlier file is still compressing. Only the writer advances
    // the window, so a slow member cannot create an unbounded backlog.
    let window = width * 12;
    let (tx, rx) = sync_channel::<(PackInput<'_>, Sender<Result<Member>>)>(window);
    let work = Mutex::new(rx);
    std::thread::scope(|scope| {
        let result = (|| {
            for _ in 0..width {
                std::thread::Builder::new()
                    .spawn_scoped(scope, || {
                        let mut buf = vec![0; 64 * 1024];
                        while !stop() {
                            let next = work
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner)
                                .recv();
                            let Ok((input, reply)) = next else { break };
                            let member = encode(provider, input, None, &stop, &consumed, &mut buf);
                            if reply.send(member).is_err() {
                                break;
                            }
                        }
                    })
                    .map_err(zip_error)?;
            }
            let mut receive = |reply: Receiver<Result<Member>>| loop {
                check_interrupt(interrupt)?;
                let next = reply.recv_timeout(Duration::from_millis(20));
                report();
                match next {
                    Ok(member) => return merge(member?),
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(error) => return Err(zip_error(error)),
                }
            };
            let mut pending = VecDeque::with_capacity(window);
            for input in inputs {
                let (reply, result) = channel();
                tx.send((*input, reply)).map_err(zip_error)?;
                pending.push_back(result);
                if pending.len() == window {
                    if let Some(next) = pending.pop_front() {
                        receive(next)?;
                    }
                }
            }
            for next in pending {
                receive(next)?;
            }
            Ok(())
        })();
        stopped.store(true, Relaxed);
        drop(tx);
        result
    })
}
