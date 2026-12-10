use std::collections::HashMap;
use std::sync::Arc;

use helm_vfs::{
    ArchiveKind, Capabilities, FileType, ListOptions, Metadata, ReadHandle, ReadSource,
    Result as VfsResult, TarArchiveProvider, VPath, VfsError, VfsProvider,
};

struct BytesProvider {
    files: HashMap<String, Vec<u8>>,
}

struct SliceSource {
    bytes: Vec<u8>,
    pos: usize,
}

impl ReadSource for SliceSource {
    fn read_chunk(&mut self, buf: &mut [u8]) -> VfsResult<usize> {
        let remain = self.bytes.len().saturating_sub(self.pos);
        let n = remain.min(buf.len());
        buf[..n].copy_from_slice(&self.bytes[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

impl VfsProvider for BytesProvider {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            read: true,
            ..Capabilities::default()
        }
    }

    fn metadata(&self, path: &VPath) -> VfsResult<Metadata> {
        let size = self
            .files
            .get(&path.display())
            .ok_or_else(|| VfsError::NotFound {
                path: path.display(),
            })?
            .len() as u64;
        Ok(Metadata {
            attributes: Default::default(),
            object_identity: None,
            file_type: FileType::File,
            is_hidden: false,
            size,
            mtime: None,
        })
    }

    fn read(&self, path: &VPath) -> VfsResult<ReadHandle> {
        match self.files.get(&path.display()) {
            Some(bytes) => Ok(ReadHandle::new(Box::new(SliceSource {
                bytes: bytes.clone(),
                pos: 0,
            }))),
            None => Err(VfsError::NotFound {
                path: path.display(),
            }),
        }
    }
}

pub fn list(data: &[u8], kind: ArchiveKind) {
    let mut files = HashMap::new();
    files.insert("/data/fuzz.tar".to_owned(), data.to_vec());
    let parent = Arc::new(BytesProvider { files });
    let tar = TarArchiveProvider::new(
        parent as Arc<dyn VfsProvider + Send + Sync>,
        VPath::parse("/data/fuzz.tar").expect("static path"),
        kind,
    );
    let _ = tar.list(&VPath::parse("/").expect("root"), ListOptions::default());
}
