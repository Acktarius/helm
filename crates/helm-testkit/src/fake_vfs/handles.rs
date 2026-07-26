//! The streaming read/write handles [`FakeVfs`](super::FakeVfs) hands out.
//!
//! Both are thin adapters over [`Tree`](super::model::Tree): the write sink
//! never touches the published node map, it only feeds a staging slot and
//! then asks the tree to publish it. That separation is what makes group 4's
//! "abandon at a chosen byte" a matter of dropping the handle early rather
//! than of unwinding half-applied state.

use std::sync::{Arc, Mutex};

use helm_vfs::{ReadSource, Result as VfsResult, VPath, VfsError, WriteSink};

use super::faults::{ChunkOutcome, FaultSchedule};
use super::model::{FileBody, StageId, Tree};
use super::util::lock_or_recover;

/// Reads a snapshot of a file's content taken when the handle was opened.
pub(crate) enum FakeReadSource {
    Bytes {
        bytes: Vec<u8>,
        pos: usize,
    },
    /// A fixture-declared size with no explicit content: yields that many
    /// zero bytes without ever allocating them (see [`FileBody::Declared`]).
    Zeros {
        remaining: u64,
    },
}

impl FakeReadSource {
    pub(crate) fn new(body: &FileBody) -> Self {
        match body {
            FileBody::Declared(size) => Self::Zeros { remaining: *size },
            FileBody::Bytes(bytes) => Self::Bytes {
                bytes: bytes.clone(),
                pos: 0,
            },
        }
    }
}

impl ReadSource for FakeReadSource {
    fn read_chunk(&mut self, buf: &mut [u8]) -> VfsResult<usize> {
        match self {
            Self::Bytes { bytes, pos } => {
                let take = buf.len().min(bytes.len().saturating_sub(*pos));
                buf[..take].copy_from_slice(&bytes[*pos..*pos + take]);
                *pos += take;
                Ok(take)
            }
            Self::Zeros { remaining } => {
                let take = (buf.len() as u64).min(*remaining) as usize;
                buf[..take].fill(0);
                *remaining -= take as u64;
                Ok(take)
            }
        }
    }
}

/// Accepts bytes into a staging slot and publishes them on `finish`.
pub(crate) struct StagedWriteSink {
    tree: Arc<Mutex<Tree>>,
    /// Shared with the provider: a byte budget is spent here, not at `write`.
    faults: Arc<Mutex<FaultSchedule>>,
    dest: VPath,
    stage: StageId,
    /// Cleared by the first of `finish`/`abandon` to run, so the second is a
    /// no-op rather than a double-publish or a double-free.
    live: bool,
}

impl StagedWriteSink {
    pub(crate) fn new(
        tree: Arc<Mutex<Tree>>,
        faults: Arc<Mutex<FaultSchedule>>,
        dest: VPath,
        stage: StageId,
    ) -> Self {
        Self {
            tree,
            faults,
            dest,
            stage,
            live: true,
        }
    }

    fn spent() -> VfsError {
        VfsError::Other {
            message: "write handle used after it was completed or abandoned".to_owned(),
        }
    }
}

impl WriteSink for StagedWriteSink {
    fn write_chunk(&mut self, buf: &[u8]) -> VfsResult<usize> {
        if !self.live {
            return Err(Self::spent());
        }
        if buf.is_empty() {
            // `WriteHandle::write` never offers an empty buffer, so this is a
            // boundary guard rather than a path a caller reaches: it keeps
            // `before_chunk`'s "accept at least one byte" total instead of a
            // panic waiting on some future caller. Nothing offered is also not
            // a call the schedule should charge for.
            return Ok(0);
        }
        // The schedule lock is released before the tree lock is taken.
        let accepted = match lock_or_recover(&self.faults).before_chunk(&self.dest, buf.len()) {
            ChunkOutcome::Fail(err) => return Err(err),
            ChunkOutcome::Accept(accepted) => accepted,
        };
        lock_or_recover(&self.tree).stage_bytes(self.stage, &buf[..accepted])
    }

    fn finish(&mut self) -> VfsResult<()> {
        if !self.live {
            return Err(Self::spent());
        }
        self.live = false;
        lock_or_recover(&self.tree).publish(self.stage, &self.dest)
    }

    fn abandon(&mut self) {
        if !self.live {
            return;
        }
        self.live = false;
        lock_or_recover(&self.tree).discard(self.stage);
    }
}
