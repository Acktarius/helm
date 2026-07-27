//! The write side of [`LocalProvider`](crate::LocalProvider): streaming
//! handles over real files, and the staging that makes publication atomic.
//!
//! # Why staging is named, and hidden
//!
//! A rename is only atomic within one filesystem, so the temporary a write
//! stages into has to live in the **destination's own directory** — nowhere
//! else is guaranteed to be the same filesystem. On a real disk that
//! temporary is an ordinary directory entry, which collides head-on with the
//! contract's requirement that no temporary be "enumerable at a name a caller
//! could see in a listing".
//!
//! Buffering the whole file in memory would satisfy the letter of that and is
//! not an option: a file manager copies files larger than RAM. So the
//! temporary exists on disk, and the provider takes responsibility for the
//! *listing* instead: every staging file is named with [`STAGING_PREFIX`], and
//! `LocalProvider` refuses to enumerate, stat, read or otherwise resolve any
//! such name. It is not on the medium's surface as far as this VFS is
//! concerned, which is exactly what the contract asks for and what a user
//! wants — nobody needs to see half a copied file appear beside the real one.
//!
//! The price is stated rather than hidden: a staging file orphaned by a
//! **process** that died (not merely a handle — [`StagedFile::abandon`]
//! removes it, and so does `Drop`) is invisible to this VFS and so cannot be
//! cleaned up through it. Reaping those belongs with the persisted operation
//! queue in Phase 3A-ii, which is the thing that will know a write was ever
//! in flight. Until then they are removable only from outside Helm.

use std::ffi::OsStr;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::{Result, VfsError};
use crate::provider::{ReadSource, WriteSink};
use crate::vpath::VPath;

/// Prefix marking a file as this provider's staging area.
///
/// Leading dot so it is hidden by the usual conventions too, and distinctive
/// enough that a real file colliding with it is not plausible. Anything
/// wearing this prefix is unreachable through [`LocalProvider`], so the name
/// is part of the contract rather than an implementation detail.
///
/// [`LocalProvider`]: crate::LocalProvider
pub(crate) const STAGING_PREFIX: &str = ".helm-staging.";

/// Is `name` one of this provider's staging files?
///
/// Compared as bytes on Unix so a non-UTF-8 filename is classified without a
/// lossy conversion; `to_string_lossy` would let a name whose bytes are not
/// the prefix *render* as if it were.
pub(crate) fn is_staging_name(name: &OsStr) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        name.as_bytes().starts_with(STAGING_PREFIX.as_bytes())
    }
    #[cfg(not(unix))]
    {
        name.to_string_lossy().starts_with(STAGING_PREFIX)
    }
}

/// Per-process counter making staging names unique.
///
/// Process id **and** counter: the id keeps two Helm processes sharing a
/// directory apart, the counter keeps concurrent writes within one process
/// apart. Neither is a secret and neither needs to be — the name only has to
/// be unique, and `File::create_new` below turns a collision into an error
/// rather than a silent overwrite.
static STAGING_COUNTER: AtomicU64 = AtomicU64::new(0);

fn staging_path(parent: &Path) -> PathBuf {
    let n = STAGING_COUNTER.fetch_add(1, Ordering::Relaxed);
    parent.join(format!("{STAGING_PREFIX}{}.{n}", process::id()))
}

/// Reads a real file incrementally.
pub(crate) struct LocalReadSource {
    file: fs::File,
    /// Kept for error messages: the caller thinks in [`VPath`]s, and an error
    /// naming a resolved OS path (possibly `\\?\`-prefixed) would be about a
    /// different string than the one it passed in.
    path: VPath,
}

impl LocalReadSource {
    pub(crate) fn new(file: fs::File, path: VPath) -> Self {
        Self { file, path }
    }
}

impl ReadSource for LocalReadSource {
    fn read_chunk(&mut self, buf: &mut [u8]) -> Result<usize> {
        self.file.read(buf).map_err(|err| VfsError::Io {
            message: format!("read {}: {err}", self.path.display()),
        })
    }
}

/// Accepts bytes into a staging file and publishes it by rename.
///
/// The staging file is created eagerly, at `write` rather than at `finish`, so
/// that "this directory is not writable" surfaces when the caller opens the
/// handle instead of after it has streamed a gigabyte.
pub(crate) struct StagedFile {
    /// `None` once published or abandoned, so the second of the two is a
    /// no-op rather than a double-rename or a double-unlink.
    file: Option<fs::File>,
    staging: PathBuf,
    dest: PathBuf,
    /// The caller's own spelling of the destination, for error messages.
    dest_vpath: VPath,
}

impl StagedFile {
    /// Create the staging file beside `dest`.
    ///
    /// `dest` must already have been resolved and its parent validated by the
    /// caller; this only opens the staging file.
    pub(crate) fn create(dest: PathBuf, dest_vpath: VPath) -> Result<Self> {
        let parent = dest.parent().ok_or_else(|| VfsError::InvalidInput {
            message: format!(
                "cannot write to {}: it has no parent directory",
                dest_vpath.display()
            ),
        })?;
        let staging = staging_path(parent);
        // `create_new`: a staging name that somehow already exists is an
        // error, never something to truncate. It would be someone else's
        // in-flight write.
        let file = fs::File::create_new(&staging).map_err(|err| VfsError::Io {
            message: format!("cannot stage a write for {}: {err}", dest_vpath.display()),
        })?;
        Ok(Self {
            file: Some(file),
            staging,
            dest,
            dest_vpath,
        })
    }

    /// Remove the staging file, reporting nothing.
    ///
    /// Infallible by contract — it runs from a `Drop` chain. A failure here
    /// leaves an orphan the module docs already account for; there is no
    /// caller left to tell, and panicking in `Drop` would turn a leaked
    /// temporary into an abort.
    fn discard(&mut self) {
        if self.file.take().is_some() {
            let _ = fs::remove_file(&self.staging);
        }
    }
}

impl WriteSink for StagedFile {
    /// # The spent-handle branches
    ///
    /// This method and [`Self::finish`] both answer "the file slot is empty"
    /// with a typed error, and **neither branch is reachable through
    /// `WriteHandle`**: `finish` and `abandon` each consume the handle, so a
    /// caller has nothing left to call afterwards. They are boundary guards
    /// for a trait that is public, not live paths — which is why no test
    /// covers them and none should be written to. Answering with a panic or
    /// an `unwrap` instead would trade an impossible error for a possible
    /// abort.
    fn write_chunk(&mut self, buf: &[u8]) -> Result<usize> {
        let file = self.file.as_mut().ok_or_else(|| VfsError::Other {
            message: format!(
                "write handle for {} used after it was completed or abandoned",
                self.dest_vpath.display()
            ),
        })?;
        // `write`, not `write_all`: a short accept is part of the contract,
        // and reporting it lets `WriteHandle` drive the retry.
        file.write(buf).map_err(|err| VfsError::Io {
            message: format!("write {}: {err}", self.dest_vpath.display()),
        })
    }

    fn finish(&mut self) -> Result<()> {
        let mut file = self.file.take().ok_or_else(|| VfsError::Other {
            message: format!(
                "write handle for {} completed twice",
                self.dest_vpath.display()
            ),
        })?;
        // Flush and fsync *before* the rename, in that order: the rename is
        // what makes the content visible, so publishing content that is still
        // only in the page cache would make the atomicity a lie after a power
        // loss rather than after a process death.
        let durable = file
            .flush()
            .and_then(|()| file.sync_all())
            .map_err(|err| VfsError::Io {
                message: format!("flushing {}: {err}", self.dest_vpath.display()),
            });
        drop(file);
        if let Err(err) = durable {
            let _ = fs::remove_file(&self.staging);
            return Err(err);
        }

        // A directory at the destination is not something a file write may
        // replace: `fs::rename` would either fail obscurely or, on some
        // platforms with an empty directory, succeed and discard it.
        if let Ok(meta) = fs::symlink_metadata(&self.dest) {
            if meta.is_dir() {
                let _ = fs::remove_file(&self.staging);
                return Err(VfsError::IsADirectory {
                    path: self.dest_vpath.display(),
                });
            }
        }

        fs::rename(&self.staging, &self.dest).map_err(|err| {
            let _ = fs::remove_file(&self.staging);
            VfsError::Io {
                message: format!("publishing {}: {err}", self.dest_vpath.display()),
            }
        })
    }

    /// Removes the staging file. This is the *only* cleanup path, and it
    /// covers a merely-dropped handle too: `WriteHandle`'s own `Drop` calls
    /// `abandon` for any handle that did not publish, including one unwound
    /// past by `?` in a copy loop.
    ///
    /// Deliberately **no** `Drop` on this type. A second cleanup here would
    /// be unreachable — `WriteHandle` always gets there first — so no test
    /// could tell whether it worked, and two mechanisms for one invariant
    /// means neither is provable. Removing this method's body fails three
    /// tests; a `Drop` alongside it failed none.
    fn abandon(&mut self) {
        self.discard();
    }
}
