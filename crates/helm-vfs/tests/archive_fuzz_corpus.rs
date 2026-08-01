//! Corpus replay for archive list parsers (ci-reliability bounded smoke).
//!
//! Walks the checked-in `fuzz/corpus/{zip_list,tar_list,sevenz_list}/` seeds
//! and calls the same `list` path as the cargo-fuzz targets. A panic fails the
//! test; typed errors are expected for hostile/truncated inputs.
//!
//! Stable-toolchain CI uses this instead of `cargo fuzz` (nightly + libFuzzer).
//! See `fuzz/README.md`.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use helm_vfs::{
    ArchiveKind, Capabilities, ListOptions, ReadHandle, ReadSource, Result as VfsResult,
    SevenZArchiveProvider, TarArchiveProvider, VPath, VfsError, VfsProvider, ZipArchiveProvider,
};

fn vp(s: &str) -> VPath {
    VPath::parse(s).expect("valid path")
}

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

fn corpus_dir(target: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fuzz")
        .join("corpus")
        .join(target)
}

fn load_seeds(target: &str) -> Vec<(String, Vec<u8>)> {
    let dir = corpus_dir(target);
    assert!(
        dir.is_dir(),
        "fuzz corpus missing at {} — cargo-fuzz seeds must be checked in",
        dir.display()
    );
    let mut seeds = Vec::new();
    for entry in std::fs::read_dir(&dir).expect("read corpus dir") {
        let entry = entry.expect("corpus entry");
        if !entry.file_type().expect("ft").is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let bytes = std::fs::read(entry.path()).expect("read seed");
        seeds.push((name, bytes));
    }
    assert!(
        !seeds.is_empty(),
        "corpus {target} must contain at least one seed file"
    );
    seeds.sort_by(|a, b| a.0.cmp(&b.0));
    seeds
}

#[test]
fn zip_list_corpus_never_panics() {
    let seeds = load_seeds("zip_list");
    for (name, bytes) in seeds {
        let mut files = HashMap::new();
        files.insert("/data/fuzz.zip".to_owned(), bytes);
        let parent = Arc::new(BytesProvider { files });
        let zip = ZipArchiveProvider::new(
            parent as Arc<dyn VfsProvider + Send + Sync>,
            vp("/data/fuzz.zip"),
        );
        // Typed Ok or Err is fine — a panic fails the test.
        let _ = zip.list(&vp("/"), ListOptions::default());
        let _ = name;
    }
}

#[test]
fn tar_list_corpus_never_panics() {
    let seeds = load_seeds("tar_list");
    for (name, bytes) in seeds {
        let mut files = HashMap::new();
        files.insert("/data/fuzz.tar".to_owned(), bytes);
        let parent = Arc::new(BytesProvider { files });
        let tar = TarArchiveProvider::new(
            parent as Arc<dyn VfsProvider + Send + Sync>,
            vp("/data/fuzz.tar"),
            ArchiveKind::Tar,
        );
        let _ = tar.list(&vp("/"), ListOptions::default());
        let _ = name;
    }
}

#[test]
fn sevenz_list_corpus_never_panics() {
    let seeds = load_seeds("sevenz_list");
    for (name, bytes) in seeds {
        let mut files = HashMap::new();
        files.insert("/data/fuzz.7z".to_owned(), bytes);
        let parent = Arc::new(BytesProvider { files });
        let sevenz = SevenZArchiveProvider::new(
            parent as Arc<dyn VfsProvider + Send + Sync>,
            vp("/data/fuzz.7z"),
        );
        let _ = sevenz.list(&vp("/"), ListOptions::default());
        let _ = name;
    }
}
