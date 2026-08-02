//! Viewer session: open, mode resolution, window queries.

use std::sync::Arc;

use helm_vfs::{FileType, VPath, VfsError, VfsProvider};

use crate::error::Result;

use super::hex::{self, HexWindow};
use super::image::{self, ImageInfo};
use super::syntax;
use super::text::{self, TextWindow};

/// Caller-requested open / switch mode (includes Auto).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewerMode {
    Text,
    Hex,
    Image,
    Auto,
}

/// Mode after Auto resolution (no Auto).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedMode {
    Text,
    Hex,
    Image,
}

/// Encoding reported for text windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectedEncoding {
    Utf8,
    Utf8Lossy,
}

/// Tunables for opening a viewer session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewerOpenOptions {
    pub mode: ViewerMode,
    /// Max bytes per [`helm_vfs::ReadHandle::read`] on the product path.
    pub chunk_size: usize,
    /// Files at or under this size may include raw image preview bytes.
    pub preview_max: u64,
}

impl Default for ViewerOpenOptions {
    fn default() -> Self {
        Self {
            mode: ViewerMode::Auto,
            chunk_size: 64 * 1024,
            preview_max: 512 * 1024,
        }
    }
}

/// Streaming internal viewer over a single VFS file path.
pub struct ViewerSession {
    vfs: Arc<dyn VfsProvider + Send + Sync>,
    path: VPath,
    file_size: u64,
    chunk_size: usize,
    preview_max: u64,
    mode: ResolvedMode,
    encoding: Option<DetectedEncoding>,
    /// Byte offset of the first content byte (0, or 3 after a UTF-8 BOM).
    content_start: u64,
    /// Sparse line-start byte offsets (absolute file offsets), built on demand.
    line_index: Vec<u64>,
    /// True once the line index has reached EOF.
    line_index_complete: bool,
    /// Cached image meta (sniffed once).
    image_cache: Option<Option<ImageInfo>>,
    /// File-name extension (lowered, without dot) for syntax.
    extension: String,
}

impl ViewerSession {
    /// Open `path` for viewing. Directories and unreadable paths return a typed error.
    pub fn open(
        vfs: Arc<dyn VfsProvider + Send + Sync>,
        path: VPath,
        opts: ViewerOpenOptions,
    ) -> Result<Self> {
        let chunk_size = opts.chunk_size.max(1);
        let meta = vfs.metadata(&path)?;
        if matches!(meta.file_type, FileType::Dir) {
            return Err(VfsError::IsADirectory {
                path: path.display(),
            }
            .into());
        }

        let extension = path
            .segments()
            .last()
            .map(|n| {
                let name = n.display();
                name.rsplit_once('.')
                    .map(|(_, ext)| ext.to_ascii_lowercase())
                    .unwrap_or_default()
            })
            .unwrap_or_default();

        let mut session = Self {
            vfs,
            path,
            file_size: meta.size,
            chunk_size,
            preview_max: opts.preview_max,
            mode: ResolvedMode::Text,
            encoding: None,
            content_start: 0,
            line_index: Vec::new(),
            line_index_complete: false,
            image_cache: None,
            extension,
        };

        session.mode = session.resolve_mode(opts.mode)?;
        if matches!(session.mode, ResolvedMode::Text) {
            session.detect_bom_and_encoding()?;
        }
        Ok(session)
    }

    pub fn mode(&self) -> ResolvedMode {
        self.mode
    }

    pub fn file_size(&self) -> u64 {
        self.file_size
    }

    pub fn encoding(&self) -> Option<DetectedEncoding> {
        self.encoding
    }

    pub fn path(&self) -> &VPath {
        &self.path
    }

    /// Switch display mode. `Auto` re-runs detection.
    pub fn set_mode(&mut self, mode: ViewerMode) -> Result<()> {
        self.mode = self.resolve_mode(mode)?;
        if matches!(self.mode, ResolvedMode::Text) && self.encoding.is_none() {
            self.detect_bom_and_encoding()?;
        }
        Ok(())
    }

    pub fn query_text_window(&mut self, offset: u64, len: u32) -> Result<TextWindow> {
        if self.encoding.is_none() {
            self.detect_bom_and_encoding()?;
        }
        let mut window = text::query_window(self, offset, len)?;
        window.spans = syntax::spans_for_window(&self.extension, &window.lines);
        Ok(window)
    }

    pub fn query_hex_window(&mut self, offset: u64, len: u32) -> Result<HexWindow> {
        hex::query_window(self, offset, len)
    }

    pub fn image_info(&mut self) -> Result<Option<ImageInfo>> {
        if let Some(cached) = &self.image_cache {
            return Ok(cached.clone());
        }
        let info = image::sniff(self)?;
        self.image_cache = Some(info.clone());
        Ok(info)
    }

    // --- internals used by submodules ---------------------------------------

    pub(super) fn chunk_size(&self) -> usize {
        self.chunk_size
    }

    pub(super) fn preview_max(&self) -> u64 {
        self.preview_max
    }

    pub(super) fn content_start(&self) -> u64 {
        self.content_start
    }

    pub(super) fn line_index(&self) -> &[u64] {
        &self.line_index
    }

    pub(super) fn line_index_mut(&mut self) -> &mut Vec<u64> {
        &mut self.line_index
    }

    pub(super) fn line_index_complete(&self) -> bool {
        self.line_index_complete
    }

    pub(super) fn set_line_index_complete(&mut self, complete: bool) {
        self.line_index_complete = complete;
    }

    pub(super) fn set_encoding(&mut self, encoding: DetectedEncoding) {
        self.encoding = Some(encoding);
    }

    pub(super) fn open_handle(&self) -> Result<helm_vfs::ReadHandle> {
        Ok(self.vfs.read(&self.path)?)
    }

    /// Skip `bytes` from the start of `handle` using only `chunk_size` buffers.
    pub(super) fn skip_bytes(
        &self,
        handle: &mut helm_vfs::ReadHandle,
        bytes: u64,
    ) -> Result<()> {
        let mut remaining = bytes;
        let mut buf = vec![0u8; self.chunk_size];
        while remaining > 0 {
            let want = (buf.len() as u64).min(remaining) as usize;
            let n = handle.read(&mut buf[..want])?;
            if n == 0 {
                break;
            }
            remaining -= n as u64;
        }
        Ok(())
    }

    /// Read up to `want` bytes into a fresh Vec using bounded chunk reads.
    pub(super) fn read_prefix(
        &self,
        handle: &mut helm_vfs::ReadHandle,
        want: usize,
    ) -> Result<Vec<u8>> {
        let mut out = Vec::with_capacity(want.min(self.chunk_size));
        let mut buf = vec![0u8; self.chunk_size];
        while out.len() < want {
            let need = (want - out.len()).min(buf.len());
            let n = handle.read(&mut buf[..need])?;
            if n == 0 {
                break;
            }
            out.extend_from_slice(&buf[..n]);
        }
        Ok(out)
    }

    fn resolve_mode(&mut self, mode: ViewerMode) -> Result<ResolvedMode> {
        match mode {
            ViewerMode::Text => Ok(ResolvedMode::Text),
            ViewerMode::Hex => Ok(ResolvedMode::Hex),
            ViewerMode::Image => Ok(ResolvedMode::Image),
            ViewerMode::Auto => {
                if image::has_image_magic(self)? {
                    Ok(ResolvedMode::Image)
                } else if self.looks_binary()? {
                    Ok(ResolvedMode::Hex)
                } else {
                    Ok(ResolvedMode::Text)
                }
            }
        }
    }

    fn looks_binary(&self) -> Result<bool> {
        let mut handle = self.open_handle()?;
        let sample = self.read_prefix(&mut handle, self.chunk_size.min(4096))?;
        if sample.is_empty() {
            return Ok(false);
        }
        let nuls = sample.iter().filter(|&&b| b == 0).count();
        // High NUL density → treat as binary / hex.
        Ok(nuls * 8 >= sample.len())
    }

    fn detect_bom_and_encoding(&mut self) -> Result<()> {
        let mut handle = self.open_handle()?;
        let sample = self.read_prefix(&mut handle, self.chunk_size.min(64 * 1024))?;
        let (start, body) = if sample.starts_with(&[0xEF, 0xBB, 0xBF]) {
            (3u64, &sample[3..])
        } else {
            (0u64, sample.as_slice())
        };
        self.content_start = start;
        self.line_index.clear();
        self.line_index.push(start);
        self.line_index_complete = self.file_size <= start;
        if std::str::from_utf8(body).is_ok() {
            self.encoding = Some(DetectedEncoding::Utf8);
        } else {
            self.encoding = Some(DetectedEncoding::Utf8Lossy);
        }
        Ok(())
    }
}
