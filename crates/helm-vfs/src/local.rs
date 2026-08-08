//! [`LocalProvider`]: a [`VfsProvider`] over a real filesystem subtree.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use notify::event::{ModifyKind, RenameMode};
use notify::{EventKind, RecursiveMode, Watcher};

use crate::error::{Result, VfsError};
use crate::list_pool::{parallel_map, PoolConfig};
use crate::local_write::{is_staging_name, LocalReadSource, StagedFile};
use crate::name::VfsName;
use crate::provider::{
    Capabilities, DeleteMode, DirEntry, FileType, ListOptions, ListingStream, Metadata, ReadHandle,
    RenameOptions, StagingTag, TargetKind, VfsProvider, WatchEvent, WatchEventKind, WatchSender,
    WatchStream, WriteHandle, WriteOptions,
};
use crate::vpath::VPath;

/// [`VfsProvider`] backed by a real directory tree rooted at `root`.
///
/// Every [`VPath`] is resolved relative to `root`:
/// `resolve(vpath) = root.join(seg_0).join(seg_1)...`. `VPath` segments never
/// contain path separators (see [`VfsName`]), so ordinary traversal through
/// this API cannot escape `root` by construction. A defensive check still
/// rejects any segment that is literally `".."` — `VPath::parse` does not
/// collapse dot segments, so `VPath::parse("/a/../b")` yields the literal
/// segments `["a", "..", "b"]` — with a typed [`VfsError`] rather than
/// silently joining it into the resolved path.
pub struct LocalProvider {
    root: PathBuf,
    /// Geometry of the per-entry `stat` pool [`Self::list`] fans work
    /// across (Task 7.3). Defaults to [`PoolConfig::detect`]; overridable
    /// via [`Self::with_stat_workers`].
    stat_pool: PoolConfig,
    /// Number of `notify` watchers this provider currently has alive — see
    /// [`WatcherHandle`]. Incremented by [`Self::watch`] once a watcher is
    /// successfully armed, decremented by that watcher's own `Drop`.
    ///
    /// Exists so a test can prove — portably, without `/proc` or platform
    /// handle APIs — that dropping a [`WatchStream`] actually RELEASED the
    /// underlying watcher rather than merely returning promptly. Same
    /// technique, and same motivation, as `list_with_liveness`'s `Arc<()>`
    /// token for the `stat` pool.
    live_watchers: Arc<AtomicUsize>,
}

/// Owns a live `notify` watcher together with the provider's live-watcher
/// counter, so that "the watcher was released" and "the counter fell back to
/// zero" are the *same* event and cannot drift apart.
///
/// Deliberately an owning struct rather than two statements inside the
/// cleanup closure (`drop(watcher); counter.fetch_sub(..)`): the latter would
/// keep decrementing the counter even if the watcher itself were leaked,
/// which is precisely the regression this token exists to catch.
///
/// The decrement lives in a separate [`LiveToken`] field declared AFTER
/// `_watcher`, and that placement is the whole mechanism. Rust runs a type's
/// own `Drop::drop` *before* dropping its fields, so putting the
/// `fetch_sub` in `impl Drop for WatcherHandle` would decrement the counter
/// while the watcher was still alive — a zero counter would then prove
/// nothing about release. As two fields with no `Drop` impl on the outer
/// struct, fields drop in declaration order: `_watcher` (releasing its
/// inotify/kqueue/ReadDirectoryChangesW resources) first, then `LiveToken`.
/// A zero counter therefore means the watcher is already gone.
struct WatcherHandle {
    /// Held, never read — owning it is the entire point, and its `Drop` is
    /// what actually releases the OS-level watch. Underscore-prefixed so
    /// `dead_code` doesn't flag a field that exists purely for its lifetime.
    _watcher: notify::RecommendedWatcher,
    /// Declared last on purpose — see the struct docs.
    _liveness: LiveToken,
}

/// Decrements the provider's live-watcher count exactly once, when dropped.
struct LiveToken(Arc<AtomicUsize>);

impl Drop for LiveToken {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

impl LocalProvider {
    /// Create a provider rooted at `root`. Does not touch the filesystem
    /// and spawns nothing — the `stat` pool is sized here but only comes
    /// into existence when a listing stream is actually pulled.
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            stat_pool: PoolConfig::detect(),
            live_watchers: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// How many `notify` watchers created by [`Self::watch`] are still
    /// alive. See [`Self::live_watchers`](struct field docs) for why this
    /// exists; test-only, hence `#[cfg(test)]`.
    #[cfg(test)]
    pub(crate) fn live_watcher_count(&self) -> usize {
        self.live_watchers.load(Ordering::Acquire)
    }

    /// Override how many threads [`Self::list`] fans per-entry metadata
    /// resolution across (default: available parallelism, capped — see
    /// `PoolConfig::detect`).
    ///
    /// Exists so tests can pin the geometry instead of inheriting whatever
    /// the host machine reports; `1` gives fully serial behaviour, which is
    /// the useful control case. `0` is normalised to `1`.
    pub fn with_stat_workers(mut self, workers: usize) -> Self {
        self.stat_pool = PoolConfig::with_workers(workers);
        self
    }

    /// [`VfsProvider::list`] with an explicit liveness token threaded into
    /// the `stat` pool.
    ///
    /// `liveness` is held by whatever is alive on the producing side (the
    /// un-started stream, then the pool's producer and worker threads), so
    /// a test that keeps a clone can assert on [`Arc::strong_count`] and
    /// prove — portably, without `/proc` or platform thread APIs — that
    /// cancelling a listing left nothing running. Production goes through
    /// [`VfsProvider::list`], which passes a fresh token nobody observes.
    pub(crate) fn list_with_liveness(
        &self,
        path: &VPath,
        liveness: Arc<()>,
    ) -> Result<ListingStream> {
        let dir = self.resolve(path)?;
        // Eager, so a bad path (`NotFound`, permission denied on the
        // directory itself) is still reported synchronously from `list`
        // rather than surfacing as an empty stream later. Opening the
        // directory reads none of its entries.
        let read_dir = fs::read_dir(&dir).map_err(|err| map_io_error(&err, path))?;
        // Staging files are dropped *after* the stat fan-out rather than
        // before it, so the filter reads the `VfsName` the mapper already
        // built. Filtering the `read_dir` items instead would mean an
        // `OsString` allocation per entry to ask for the name a second time,
        // on the path where 100k of them measurably cost ~44 ms (see
        // `classify_file_type`). Staging entries are normally absent, so
        // stat-ing the occasional one is the cheaper trade by far.
        let entries = parallel_map(read_dir, entry_result_from_fs, self.stat_pool, liveness)
            .filter(|item| {
                item.as_ref()
                    .map_or(true, |entry| !is_staging_name(entry.name.as_os_str()))
            });
        Ok(ListingStream::from_iter(entries))
    }

    /// Resolve a [`VPath`] to a real filesystem path under `root`, in a form
    /// safe to pass directly to `std::fs` / platform trash calls regardless of
    /// path length.
    fn resolve(&self, path: &VPath) -> Result<PathBuf> {
        let mut real = self.root.clone();
        for segment in path.segments() {
            if segment.as_os_str() == OsStr::new("..") {
                return Err(VfsError::Other {
                    message: format!("path traversal segment '..' rejected in {}", path.display()),
                });
            }
            if is_staging_name(segment.as_os_str()) {
                // Staging files are not on this VFS's surface: `list` omits
                // them, so letting `metadata`, `read` or `delete` reach one
                // would be the "hidden from `list` but visible to everything
                // else" half-measure the atomic-publish contract rules out.
                // `NotFound` rather than a distinct error because, as far as
                // any caller of this provider can tell, there is nothing here.
                return Err(VfsError::NotFound {
                    path: path.display(),
                });
            }
            real.push(segment.as_os_str());
        }
        resolve_fs_path(real).map_err(|err| VfsError::Io {
            message: format!(
                "failed to resolve filesystem path for {}: {err}",
                path.display()
            ),
        })
    }
}

/// Finish resolving a joined root+segments path into the exact form handed
/// to `std::fs`.
///
/// On Windows, `std::fs` calls are subject to the legacy `MAX_PATH` (260
/// char) limit unless the path uses extended-length (`\\?\`-prefixed)
/// syntax, which in turn requires an absolute path. Rather than branch on
/// measured length (more branches, and a path that's short today can grow
/// past 260 tomorrow as segments are pushed), this unconditionally makes the
/// path absolute (`std::path::absolute`, stable since 1.79; a lexical
/// operation — it does not touch the filesystem or resolve symlinks) and
/// prepends the verbatim prefix, unless it's already there. That keeps
/// `list`/`metadata` working uniformly whether the resolved path is 20 chars
/// or 2000. Unix has no such limit (`PATH_MAX` is a per-syscall convention,
/// not enforced the way Win32 enforces `MAX_PATH`) and is left untouched.
#[cfg(windows)]
fn resolve_fs_path(real: PathBuf) -> io::Result<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStrExt;

    const VERBATIM_PREFIX: &str = r"\\?\";

    let absolute = if real.is_absolute() {
        real
    } else {
        std::path::absolute(&real)?
    };

    let prefix_wide: Vec<u16> = VERBATIM_PREFIX.encode_utf16().collect();
    let already_prefixed = absolute
        .as_os_str()
        .encode_wide()
        .take(prefix_wide.len())
        .eq(prefix_wide.iter().copied());

    if already_prefixed {
        Ok(absolute)
    } else {
        let mut prefixed = OsString::from(VERBATIM_PREFIX);
        prefixed.push(absolute.as_os_str());
        Ok(PathBuf::from(prefixed))
    }
}

#[cfg(not(windows))]
fn resolve_fs_path(real: PathBuf) -> io::Result<PathBuf> {
    Ok(real)
}

impl VfsProvider for LocalProvider {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            list: true,
            metadata: true,
            read: true,
            write: true,
            mkdir: true,
            delete: true,
            rename: true,
            watch: true,
            // Earned by staging beside the destination and renaming into
            // place, and held to it by the conformance suite rather than
            // asserted here — see `local_write`.
            atomic_publish: true,
            // Platform fast-copy into the same staged artefact; see
            // `local_fast_copy`. Advertised only where the OS path is
            // implemented (linux/macos/windows).
            fast_copy: cfg!(any(
                target_os = "linux",
                target_os = "macos",
                windows
            )),
        }
    }

    /// List `path`, resolving each entry's metadata across a small worker
    /// pool (Task 7.3).
    ///
    /// `read_dir` itself stays serial — it is one `getdents`-style stream
    /// and cannot be split — but the per-entry `stat` that turns a name
    /// into a [`DirEntry`] (~80% of a large listing's cost) is fanned out
    /// by `parallel_map`. That is purely a wall-clock change: the stream
    /// still yields entries in `read_dir` order, still yields a per-entry
    /// failure as an `Err` item in place rather than aborting, and is still
    /// lazy — no thread is spawned, and no directory entry is read, until
    /// the caller pulls the first item. Dropping the stream tears the pool
    /// down; see the `list_pool` module docs for the full protocol.
    fn list(&self, path: &VPath, _opts: ListOptions) -> Result<ListingStream> {
        self.list_with_liveness(path, Arc::new(()))
    }

    fn metadata(&self, path: &VPath) -> Result<Metadata> {
        let real = self.resolve(path)?;
        // `symlink_metadata`: report the node itself, not its target.
        let meta = fs::symlink_metadata(&real).map_err(|err| map_io_error(&err, path))?;
        let file_type = classify_file_type(|| real.clone(), &meta);
        // The root path (no segments) has no name of its own and is never
        // hidden; an empty `OsStr` naturally satisfies that on Unix (no
        // leading `.`) and is ignored by the Windows attribute check.
        let empty_name = OsStr::new("");
        let name = path
            .segments()
            .last()
            .map(|segment| segment.as_os_str())
            .unwrap_or(empty_name);
        Ok(Metadata {
            file_type,
            is_hidden: is_hidden(name, &meta),
            size: meta.len(),
            mtime: mtime_secs(&meta),
        })
    }

    fn read(&self, path: &VPath) -> Result<ReadHandle> {
        let real = self.resolve(path)?;
        // Checked before opening: on Unix `File::open` on a directory
        // succeeds and only the first `read` fails, which would surface the
        // error at an arbitrary later point instead of from `read` itself.
        let meta = fs::symlink_metadata(&real).map_err(|err| map_io_error(&err, path))?;
        if meta.is_dir() {
            return Err(VfsError::IsADirectory {
                path: path.display(),
            });
        }
        let file = fs::File::open(&real).map_err(|err| map_io_error(&err, path))?;
        Ok(ReadHandle::new(Box::new(LocalReadSource::new(
            file,
            path.clone(),
        ))))
    }

    fn write(&self, path: &VPath, opts: WriteOptions) -> Result<WriteHandle> {
        let real = self.resolve(path)?;
        if path.segments().is_empty() {
            return Err(VfsError::InvalidInput {
                message: "cannot write over the provider root".to_owned(),
            });
        }
        // The parent is validated up front so "there is no such directory"
        // and "that is a file, not a directory" are answered by `write`
        // rather than by whichever chunk happens to hit the disk first.
        let parent = real.parent().ok_or_else(|| VfsError::InvalidInput {
            message: format!("{} has no parent directory", path.display()),
        })?;
        match fs::symlink_metadata(parent) {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => {
                return Err(VfsError::NotADirectory {
                    path: parent_display(path),
                })
            }
            Err(err) => {
                return Err(match err.kind() {
                    io::ErrorKind::NotFound => VfsError::NotFound {
                        path: parent_display(path),
                    },
                    _ => map_io_error(&err, path),
                })
            }
        }
        // Refused here as well as in `finish`: a caller that streams a
        // gigabyte before being told the destination was a directory all
        // along has been let down.
        if fs::symlink_metadata(&real).is_ok_and(|meta| meta.is_dir()) {
            return Err(VfsError::IsADirectory {
                path: path.display(),
            });
        }
        Ok(WriteHandle::new(Box::new(StagedFile::create(
            real,
            path.clone(),
            opts.staging_tag.as_ref(),
        )?)))
    }

    fn fast_copy(
        &self,
        source: &VPath,
        dest: &VPath,
        opts: crate::provider::FastCopyOptions,
        on_segment: &mut dyn FnMut(crate::provider::FastCopyProgress) -> bool,
    ) -> Result<crate::provider::FastCopyReport> {
        if !self.capabilities().fast_copy {
            return crate::provider::unsupported("fast_copy");
        }
        let source_os = self.resolve(source)?;
        let dest_os = self.resolve(dest)?;
        if dest.segments().is_empty() {
            return Err(VfsError::InvalidInput {
                message: "cannot fast-copy over the provider root".to_owned(),
            });
        }
        // Source must be a readable file (not a directory).
        let src_meta =
            fs::symlink_metadata(&source_os).map_err(|err| map_io_error(&err, source))?;
        if src_meta.is_dir() {
            return Err(VfsError::IsADirectory {
                path: source.display(),
            });
        }
        crate::local_fast_copy::fast_copy_local(
            &source_os,
            &dest_os,
            dest,
            &opts,
            on_segment,
        )
    }

    /// Removes any staging artefact left beside `dest` under `tag`.
    ///
    /// See [`VfsProvider::discard_incomplete`] for the obligations; the
    /// mechanism is in `local_write`, which owns the naming this has to match.
    ///
    /// `dest` is resolved the same way `write` resolves it — through
    /// [`Self::resolve`], which refuses staging names — so a caller cannot
    /// reach an artefact by naming one directly, only by naming the
    /// destination it belongs to.
    fn discard_incomplete(&self, dest: &VPath, tag: &StagingTag) -> Result<()> {
        let real = self.resolve(dest)?;
        crate::local_write::discard_staged(&real, dest, tag)
    }

    fn mkdir(&self, path: &VPath) -> Result<()> {
        let real = self.resolve(path)?;
        if path.segments().is_empty() {
            return Err(VfsError::AlreadyExists {
                path: path.display(),
            });
        }
        // Windows under `\\?\` reports `NotFound` when a path component is a
        // *file* rather than a missing directory. Classify that case before
        // `create_dir` so the typed contract (`NotADirectory`) stays the same
        // on every OS — the conformance suite asserts the variant, not the
        // OS errno.
        if let Some(parent) = real.parent() {
            match fs::symlink_metadata(parent) {
                Ok(meta) if !meta.is_dir() => {
                    return Err(VfsError::NotADirectory {
                        path: path.display(),
                    });
                }
                Ok(_) | Err(_) => {}
            }
        }
        // `create_dir`, never `create_dir_all`: the trait makes "I expected
        // the parent to be there" a distinct answer from "make it so", and
        // `create_dir_all` also returns `Ok` for an existing directory, which
        // would silently satisfy a caller that wanted to own a fresh one.
        fs::create_dir(&real).map_err(|err| map_io_error(&err, path))
    }

    fn delete(&self, path: &VPath, mode: DeleteMode) -> Result<()> {
        let real = self.resolve(path)?;
        if path.segments().is_empty() {
            return Err(VfsError::InvalidInput {
                message: "cannot delete the provider root".to_owned(),
            });
        }
        let meta = fs::symlink_metadata(&real).map_err(|err| map_io_error(&err, path))?;
        // A symlink is removed as a link, never followed — deleting a link to
        // a directory must not delete the directory.
        if meta.is_dir() {
            match mode {
                DeleteMode::Single => fs::remove_dir(&real),
                DeleteMode::Recursive => fs::remove_dir_all(&real),
            }
        } else {
            fs::remove_file(&real)
        }
        .map_err(|err| map_io_error(&err, path))
    }

    /// Move `from` to `to`, refusing an existing destination unless told.
    ///
    /// # The check-then-rename window
    ///
    /// POSIX `rename(2)` silently replaces the destination and `MoveFileEx`
    /// does too once `std` asks it to, so refusing has to be implemented on
    /// top: this stats `to` and then renames. That is a check-then-act with a
    /// window, and it is the *narrowest portable* one — Linux's
    /// `RENAME_NOREPLACE` would close it but exists nowhere else, and adding
    /// a `libc` dependency to close it on one platform while leaving it open
    /// on the other two buys asymmetry rather than safety.
    ///
    /// The window is stated rather than papered over because the contract's
    /// point stands regardless: the decision is made *inside* the provider, so
    /// a caller never widens it further by doing its own `metadata`-then-
    /// `rename` across an IPC boundary.
    fn rename(&self, from: &VPath, to: &VPath, opts: RenameOptions) -> Result<()> {
        let real_from = self.resolve(from)?;
        let real_to = self.resolve(to)?;
        if from.segments().is_empty() || to.segments().is_empty() {
            return Err(VfsError::InvalidInput {
                message: "cannot rename the provider root".to_owned(),
            });
        }
        // Same path: a no-op that succeeds, per the trait (POSIX agrees, and
        // the platforms do not split here).
        if real_from == real_to {
            return fs::symlink_metadata(&real_from)
                .map(|_| ())
                .map_err(|err| map_io_error(&err, from));
        }
        if is_descendant(from, to) {
            return Err(VfsError::InvalidInput {
                message: format!(
                    "cannot move {} into its own descendant {}",
                    from.display(),
                    to.display()
                ),
            });
        }
        // `from` must exist, and the error must say so about `from`.
        fs::symlink_metadata(&real_from).map_err(|err| map_io_error(&err, from))?;

        if let Ok(existing) = fs::symlink_metadata(&real_to) {
            // A directory destination is never replaced, even with
            // `overwrite`: discarding a whole tree is not something a flag
            // should buy.
            if existing.is_dir() || !opts.overwrite {
                return Err(VfsError::AlreadyExists { path: to.display() });
            }
        }
        fs::rename(&real_from, &real_to).map_err(|err| {
            // `EXDEV` is the one rename failure that is not a failure: the
            // engine answers it by copying instead. Mapped here rather than
            // left as `Io` so that a caller can tell it apart from a
            // permission denial without matching on message text.
            if err.kind() == io::ErrorKind::CrossesDevices {
                return VfsError::CrossDevice {
                    from: from.display(),
                    to: to.display(),
                };
            }
            map_io_error(&err, to)
        })
    }

    /// Watch `path` (a directory) non-recursively via the `notify` crate.
    ///
    /// Never debounces — every backend event notify hands the callback is
    /// mapped and forwarded as-is; the engine (a later phase) owns
    /// debouncing. Events notify cannot map confidently (ambiguous rename
    /// pairing, `Any`/`Other` kinds, backend errors/overflows) become
    /// [`WatchEventKind::Rescan`] for the watched directory itself, per
    /// spec.
    ///
    /// The trait only lets this return a bare [`WatchStream`] — there is no
    /// separate slot for a cancellation guard — so the `notify` watcher's
    /// teardown is folded into the stream's own lifetime via
    /// [`WatchStream::with_guard`]: dropping the returned stream drops the
    /// guard, which drops the watcher.
    fn watch(&self, path: &VPath) -> Result<WatchStream> {
        let resolved_dir = self.resolve(path)?;
        let (stream, sender, mut guard) = WatchStream::channel();

        let base = path.clone();
        let callback_dir = resolved_dir.clone();
        let mut watcher =
            notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
                handle_notify_event(&sender, &base, &callback_dir, result);
            })
            .map_err(|err| VfsError::Io {
                message: format!("failed to create watcher for {}: {err}", path.display()),
            })?;

        watcher
            .watch(&resolved_dir, RecursiveMode::NonRecursive)
            .map_err(|err| VfsError::Io {
                message: format!("failed to watch {}: {err}", path.display()),
            })?;

        // Armed successfully: from here on the watcher owns OS-level
        // resources that must be released, so it counts as live. Counted
        // only now, after both fallible steps above, so an error path
        // cannot leave the counter permanently inflated.
        self.live_watchers.fetch_add(1, Ordering::AcqRel);
        let handle = WatcherHandle {
            _watcher: watcher,
            _liveness: LiveToken(Arc::clone(&self.live_watchers)),
        };

        // Dropping the handle (inside this closure) drops the watcher, which
        // stops it from emitting any further events and releases its
        // OS-level resources (e.g. the inotify fd), and then decrements
        // `live_watchers`; this runs exactly once, when `guard` — now folded
        // into `stream` below — is dropped. `dropping_watch_stream_releases_
        // the_watcher_without_hanging` asserts the counter returns to zero,
        // so leaking the watcher here (rather than dropping it) fails that
        // test instead of silently leaking an fd per `watch()` call.
        guard.set_cleanup(move || drop(handle));

        Ok(stream.with_guard(guard))
    }

    fn to_os_path(&self, path: &VPath) -> Result<PathBuf> {
        self.resolve(path)
    }
}

/// Map one raw `notify` callback invocation to zero or more [`WatchEvent`]s,
/// sending each via `sender`.
///
/// - `Create(_)` -> `Created`, `Remove(_)` -> `Deleted`, `Modify(Data(_) |
///   Metadata(_))` -> `Modified`: forwarded per affected path.
/// - `Modify(Name(From))` -> `Deleted` (old name), `Modify(Name(To))` ->
///   `Created` (new name): the two halves of a rename notify reports
///   unambiguously.
/// - Anything else notify cannot map confidently — `Modify(Name(Both |
///   Other | Any))`, top-level `Any`/`Other`, or a backend
///   error/overflow — becomes a single `Rescan` for the watched directory
///   (`base`), never a guess.
fn handle_notify_event(
    sender: &WatchSender,
    base: &VPath,
    resolved_dir: &Path,
    result: notify::Result<notify::Event>,
) {
    let event = match result {
        Ok(event) => event,
        // Backend error (includes overflow/rescan-like conditions): we lost
        // confidence in the watch, tell the caller to re-list.
        Err(_err) => {
            sender.send(Ok(rescan_event(base)));
            return;
        }
    };

    match event.kind {
        EventKind::Create(_) => emit_for_paths(
            sender,
            base,
            resolved_dir,
            &event.paths,
            WatchEventKind::Created,
        ),
        EventKind::Remove(_) => emit_for_paths(
            sender,
            base,
            resolved_dir,
            &event.paths,
            WatchEventKind::Deleted,
        ),
        EventKind::Modify(ModifyKind::Data(_)) | EventKind::Modify(ModifyKind::Metadata(_)) => {
            emit_for_paths(
                sender,
                base,
                resolved_dir,
                &event.paths,
                WatchEventKind::Modified,
            )
        }
        EventKind::Modify(ModifyKind::Name(RenameMode::From)) => emit_for_paths(
            sender,
            base,
            resolved_dir,
            &event.paths,
            WatchEventKind::Deleted,
        ),
        EventKind::Modify(ModifyKind::Name(RenameMode::To)) => emit_for_paths(
            sender,
            base,
            resolved_dir,
            &event.paths,
            WatchEventKind::Created,
        ),
        // RenameMode::Both/Any/Other: notify itself can't (or didn't)
        // disambiguate old-vs-new, so guessing which path is which would be
        // wrong more often than not.
        EventKind::Modify(ModifyKind::Name(_))
        | EventKind::Modify(ModifyKind::Any)
        | EventKind::Modify(ModifyKind::Other)
        | EventKind::Any
        | EventKind::Other => sender.send(Ok(rescan_event(base))),
        // Access(_) and any future variants: not a content/structure change
        // this API promises to report; ignore rather than guess.
        _ => {}
    }
}

fn rescan_event(base: &VPath) -> WatchEvent {
    WatchEvent {
        path: base.clone(),
        kind: WatchEventKind::Rescan,
    }
}

/// Map each raw OS path in a notify event to a [`VPath`] under the watched
/// directory and send one [`WatchEvent`] per path.
///
/// - A path with no parent component, or whose parent isn't exactly
///   `resolved_dir`, can't be attributed to the watched directory (the
///   non-recursive watch should already guarantee this never happens; this
///   is belt-and-suspenders against surprising backend behavior) — mapped to
///   `Rescan` rather than guessed at.
/// - An event with no paths at all can't be attributed to anything either —
///   same treatment.
fn emit_for_paths(
    sender: &WatchSender,
    base: &VPath,
    resolved_dir: &Path,
    paths: &[PathBuf],
    kind: WatchEventKind,
) {
    if paths.is_empty() {
        sender.send(Ok(rescan_event(base)));
        return;
    }
    for event_path in paths {
        match child_vpath(resolved_dir, base, event_path) {
            Some(child) => sender.send(Ok(WatchEvent { path: child, kind })),
            // Couldn't map this OS path back to a VPath under the watched
            // dir at all — surface it as `Rescan` rather than guess or
            // silently drop it (spec: "on failure → Rescan").
            None => sender.send(Ok(rescan_event(base))),
        }
    }
}

/// Build the [`VPath`] for `event_path` as an immediate child of
/// `resolved_dir` (the directory actually being watched), or `None` if
/// `event_path` isn't exactly that — a directly-watched, non-recursive
/// child.
fn child_vpath(resolved_dir: &Path, base: &VPath, event_path: &Path) -> Option<VPath> {
    let file_name = event_path.file_name()?;
    if event_path.parent()? != resolved_dir {
        return None;
    }
    let mut child = base.clone();
    child.push(VfsName::from(file_name));
    Some(child)
}

/// How a path's *parent* should be spelled in an error about it.
///
/// `write("/missing/b.txt")` fails because `/missing` is absent, so naming
/// `/missing/b.txt` in the error would send the reader looking for the wrong
/// thing.
fn parent_display(path: &VPath) -> String {
    let segments = path.segments();
    let parent = VPath::from_segments(segments[..segments.len().saturating_sub(1)].to_vec());
    parent.display()
}

/// Is `to` strictly beneath `from`?
///
/// Segment-wise rather than on the rendered strings: `/a` must not be judged
/// a prefix of `/ab`, and comparing display forms would say it is.
fn is_descendant(from: &VPath, to: &VPath) -> bool {
    let (from, to) = (from.segments(), to.segments());
    to.len() > from.len() && to[..from.len()] == *from
}

/// Map an [`io::Error`] to the typed [`VfsError`] the trait names for it.
///
/// Every arm here exists because the conformance suite asserts that *variant*
/// for that situation, and a provider that answered `Io` for all of them would
/// be indistinguishable from one that had no idea what went wrong — the caller
/// could not tell "already there" from "the disk is on fire", which is the
/// difference between offering to overwrite and giving up.
///
/// The `io_error_more` kinds (`NotADirectory`, `IsADirectory`,
/// `DirectoryNotEmpty`) are stable since Rust 1.83; the toolchain is pinned
/// well past that.
fn map_io_error(err: &io::Error, path: &VPath) -> VfsError {
    match err.kind() {
        io::ErrorKind::NotFound => VfsError::NotFound {
            path: path.display(),
        },
        io::ErrorKind::AlreadyExists => VfsError::AlreadyExists {
            path: path.display(),
        },
        io::ErrorKind::DirectoryNotEmpty => VfsError::DirectoryNotEmpty {
            path: path.display(),
        },
        io::ErrorKind::NotADirectory => VfsError::NotADirectory {
            path: path.display(),
        },
        io::ErrorKind::IsADirectory => VfsError::IsADirectory {
            path: path.display(),
        },
        io::ErrorKind::InvalidInput | io::ErrorKind::InvalidFilename => VfsError::InvalidInput {
            message: format!("{}: {err}", path.display()),
        },
        _ => VfsError::Io {
            message: format!("{}: {err}", path.display()),
        },
    }
}

/// Classify a node's [`FileType`] from its (non-following) metadata. For
/// symlinks, resolves the target kind via a separate `fs::metadata` call
/// (which follows the link) — a missing/unresolvable target yields `None`
/// per [`FileType::Symlink`]'s documented broken-link representation. This
/// also covers a symlink cycle (`a -> b -> a`): the following `fs::metadata`
/// call returns `ELOOP`, `.ok()` turns that into `None`, and no additional
/// traversal is ever attempted — so cyclic symlinks terminate the same way
/// broken ones do, never hanging or erroring the caller.
///
/// `real` is a CLOSURE, not a `&Path`, because only the symlink branch needs
/// the node's full path and materializing one costs a `PathBuf` allocation
/// per entry. On the enumeration hot path (`std::fs::DirEntry::path()`,
/// called for all 100k entries of a stress directory) that allocation
/// measured ~44 ms of the ~190 ms listing — pure waste for the overwhelmingly
/// common non-symlink entry.
fn classify_file_type(real: impl FnOnce() -> PathBuf, meta: &fs::Metadata) -> FileType {
    if meta.file_type().is_symlink() {
        let target = fs::metadata(real()).ok().map(|target_meta| {
            if target_meta.is_dir() {
                TargetKind::Dir
            } else {
                TargetKind::File
            }
        });
        FileType::Symlink { target }
    } else if meta.is_dir() {
        FileType::Dir
    } else {
        FileType::File
    }
}

/// Map one raw `read_dir` item to a listing item, exactly as the previous
/// serial `read_dir.map(..)` adapter did.
///
/// A free `fn` (not a closure) deliberately: it is handed to
/// [`parallel_map`], which needs it to be `Send + Sync + 'static`, and this
/// way that is structural rather than a property of whatever a closure
/// happened to capture. This is where the per-entry `stat` actually
/// happens, so this is the body that runs on the pool's worker threads.
fn entry_result_from_fs(item: io::Result<fs::DirEntry>) -> Result<DirEntry> {
    match item {
        Ok(entry) => dir_entry_from_fs(&entry),
        Err(err) => Err(VfsError::Io {
            message: err.to_string(),
        }),
    }
}

/// Build a [`DirEntry`] from a `std::fs::DirEntry`, taking metadata from the
/// entry itself (`DirEntry::metadata`, which does not follow symlinks) —
/// no additional stat beyond what `read_dir` already provides, except the
/// one extra `fs::metadata` call `classify_file_type` makes for symlinks to
/// resolve their target kind.
fn dir_entry_from_fs(entry: &fs::DirEntry) -> Result<DirEntry> {
    let file_name = entry.file_name();
    let meta = entry.metadata().map_err(|err| VfsError::Io {
        message: err.to_string(),
    })?;
    let hidden = is_hidden(&file_name, &meta);
    let file_type = classify_file_type(|| entry.path(), &meta);
    Ok(DirEntry {
        name: VfsName::from(file_name),
        metadata: Metadata {
            file_type,
            is_hidden: hidden,
            size: meta.len(),
            mtime: mtime_secs(&meta),
        },
    })
}

/// Modification time as Unix epoch seconds, or `None` when unavailable
/// (platform doesn't support it, or the timestamp predates the epoch).
fn mtime_secs(meta: &fs::Metadata) -> Option<i64> {
    meta.modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .and_then(|duration| i64::try_from(duration.as_secs()).ok())
}

/// Whether an entry is "hidden", unified across `list()` and `metadata()`
/// call sites:
///
/// - Unix: dotfile convention — `entry_name`'s first byte is `.`. The
///   metadata argument is unused (Unix has no hidden attribute bit).
/// - Windows: `FILE_ATTRIBUTE_HIDDEN` (`0x2`) on `meta` — the node's own
///   (non-following) attributes, since callers pass `symlink_metadata`/
///   `DirEntry::metadata` semantics. `entry_name` is unused: dotfiles on
///   Windows are deliberately NOT hidden, only the attribute counts.
///
/// `meta` is `symlink_metadata`-flavored (never follows symlinks), so a
/// hidden symlink is reported hidden by its own attribute/name, not the
/// target's.
#[cfg(unix)]
fn is_hidden(entry_name: &OsStr, _meta: &fs::Metadata) -> bool {
    use std::os::unix::ffi::OsStrExt;
    entry_name.as_bytes().first() == Some(&b'.')
}

#[cfg(windows)]
fn is_hidden(_entry_name: &OsStr, meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    meta.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0
}

#[cfg(not(any(unix, windows)))]
fn is_hidden(_entry_name: &OsStr, _meta: &fs::Metadata) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::time::{Duration, Instant};

    fn vp(s: &str) -> VPath {
        VPath::parse(s).expect("valid test path")
    }

    /// Exercise the provider only through the `VfsProvider` trait object —
    /// this is what engine/CLI code will actually call.
    fn as_trait(provider: &LocalProvider) -> &dyn VfsProvider {
        provider
    }

    /// Report that a test cannot verify anything in the current
    /// environment — and, in CI, make that a hard failure.
    ///
    /// Final-review finding 3: several tests below skip themselves (an
    /// `eprintln!` plus an early `return`) when a privilege or a tool they
    /// need is unavailable, which is the right call on a contributor's
    /// machine but means the test still reports `ok` having asserted
    /// nothing. That was previously policed from outside, by a CI step that
    /// grepped test output for a skip message — a guard that
    /// `cargo test <filter>` silently disarms, because it exits 0 when the
    /// filter matches nothing (`cargo test -p helm-vfs --lib zzz` →
    /// `0 passed; 94 filtered out`, exit 0), so renaming a test or flipping
    /// its `#[cfg]` left the grep looking at an empty log and CI green.
    ///
    /// Making the TEST the guard removes that failure mode entirely: there
    /// is nothing to rename around. GitHub Actions (and essentially every
    /// other CI provider) sets `CI`, so a skip on a properly provisioned
    /// runner is a red build naming exactly what was missing, while a
    /// developer machine keeps the friendly skip.
    #[cfg(any(unix, windows))]
    fn skip_unless_ci(test_name: &str, reason: &str) {
        assert!(
            std::env::var_os("CI").is_none(),
            "{test_name} could not run its real assertions in CI: {reason}. \
             This test is the guard for that coverage, so a CI environment \
             that cannot satisfy its prerequisites is a build failure, not a \
             silent skip — fix the runner (or the test's prerequisites) \
             rather than ignoring this."
        );
        eprintln!("skipping {test_name}: {reason}");
    }

    #[test]
    fn list_through_trait_object_yields_created_entries_with_name_type_size() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("a.txt"), b"hello").expect("write file");
        std::fs::create_dir(dir.path().join("sub")).expect("create subdir");

        let provider = LocalProvider::new(dir.path().to_path_buf());
        let stream = as_trait(&provider)
            .list(&vp("/"), ListOptions::default())
            .expect("list root");

        let entries: Vec<DirEntry> = stream.map(|r| r.expect("entry ok")).collect();
        assert_eq!(entries.len(), 2);

        let file = entries
            .iter()
            .find(|e| e.name.display() == "a.txt")
            .expect("a.txt present");
        assert_eq!(file.metadata.file_type, FileType::File);
        assert_eq!(file.metadata.size, 5);

        let sub = entries
            .iter()
            .find(|e| e.name.display() == "sub")
            .expect("sub present");
        assert!(sub.metadata.is_dir());
    }

    /// Structural (not behavioral-on-filesystem) proof that
    /// `ListingStream::from_iter` — the combinator `LocalProvider::list`
    /// hands `read_dir` to — is lazy: the source iterator is not driven at
    /// all until the caller calls `.next()`/consumes the stream.
    #[test]
    fn listing_stream_from_iter_does_not_drive_source_until_consumed() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        let calls = Arc::new(AtomicUsize::new(0));
        let calls_in_closure = Arc::clone(&calls);
        let source = (0..3).map(move |i| {
            calls_in_closure.fetch_add(1, Ordering::SeqCst);
            Ok(DirEntry {
                name: VfsName::from(format!("entry-{i}")),
                metadata: Metadata {
                    file_type: FileType::File,
                    is_hidden: false,
                    size: 0,
                    mtime: None,
                },
            })
        });

        let stream = ListingStream::from_iter(source);
        // Constructing the stream must not have pulled any item yet.
        assert_eq!(
            calls.load(Ordering::SeqCst),
            0,
            "from_iter must not eagerly drive its source"
        );

        let collected: Vec<_> = stream.collect();
        assert_eq!(collected.len(), 3);
        assert_eq!(
            calls.load(Ordering::SeqCst),
            3,
            "consuming the stream drives the source"
        );
    }

    /// Best-effort, real-filesystem companion to the test above: build the
    /// stream, create a new file, THEN consume — proving `LocalProvider::list`
    /// doesn't collect entries into a `Vec` up front (a collected `Vec`
    /// could never see the later-created file).
    ///
    /// Limitation: this leans on `read_dir`/`readdir(3)` not eagerly
    /// snapshotting the whole directory at open time. That's the observed
    /// behavior on common local filesystems (tmpfs/ext4) used here, not a
    /// POSIX guarantee — so this is a supporting structural signal, not a
    /// portability guarantee. The deterministic proof is the test above.
    #[test]
    fn list_reflects_entries_created_after_construction_before_iteration() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("first.txt"), b"a").expect("write first");

        let provider = LocalProvider::new(dir.path().to_path_buf());
        let stream = as_trait(&provider)
            .list(&vp("/"), ListOptions::default())
            .expect("list root");

        // Created after the stream object exists, before any iteration.
        std::fs::write(dir.path().join("second.txt"), b"b").expect("write second");

        let names: BTreeSet<String> = stream
            .map(|r| r.expect("entry ok").name.display())
            .collect();
        assert!(names.contains("first.txt"));
        assert!(
            names.contains("second.txt"),
            "expected the late-created entry to be visible (best-effort, see doc comment)"
        );
    }

    #[test]
    fn metadata_on_file_reports_file_type_and_size() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("f.txt"), b"hello world").expect("write");

        let provider = LocalProvider::new(dir.path().to_path_buf());
        let meta = as_trait(&provider)
            .metadata(&vp("/f.txt"))
            .expect("metadata");

        assert_eq!(meta.file_type, FileType::File);
        assert_eq!(meta.size, 11);
    }

    #[test]
    fn metadata_on_dir_reports_dir_type() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir(dir.path().join("sub")).expect("mkdir");

        let provider = LocalProvider::new(dir.path().to_path_buf());
        let meta = as_trait(&provider).metadata(&vp("/sub")).expect("metadata");

        assert!(meta.is_dir());
    }

    #[test]
    fn metadata_not_found_yields_typed_not_found_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        let provider = LocalProvider::new(dir.path().to_path_buf());

        match as_trait(&provider).metadata(&vp("/missing")) {
            Err(VfsError::NotFound { path }) => assert_eq!(path, "/missing"),
            other => panic!("expected NotFound, got {other:?}"),
        }
    }

    #[test]
    fn dotdot_segment_is_rejected_without_escaping_root() {
        let dir = tempfile::tempdir().expect("tempdir");
        let provider = LocalProvider::new(dir.path().to_path_buf());
        // `VPath::parse` does not collapse dot segments, so this produces a
        // literal `[".."]` segment rather than a relative escape.
        let traversal = vp("/..");

        match as_trait(&provider).metadata(&traversal) {
            Err(VfsError::Other { .. }) => {}
            other => panic!("expected a rejected-traversal error, got {other:?}"),
        }
        match as_trait(&provider).list(&traversal, ListOptions::default()) {
            Err(VfsError::Other { .. }) => {}
            other => panic!("expected list() to reject '..' too, got {other:?}"),
        }
    }

    #[test]
    #[cfg(unix)]
    fn dotfile_is_reported_hidden() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join(".hidden"), b"x").expect("write");

        let provider = LocalProvider::new(dir.path().to_path_buf());

        let meta = as_trait(&provider)
            .metadata(&vp("/.hidden"))
            .expect("metadata");
        assert!(meta.is_hidden);

        let stream = as_trait(&provider)
            .list(&vp("/"), ListOptions::default())
            .expect("list");
        let entry = stream
            .map(|r| r.expect("entry"))
            .find(|e| e.name.display() == ".hidden")
            .expect(".hidden entry present");
        assert!(entry.metadata.is_hidden);
    }

    #[test]
    #[cfg(unix)]
    fn symlink_to_file_metadata_and_listing() {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("target.txt"), b"hi").expect("write target");
        symlink(dir.path().join("target.txt"), dir.path().join("link")).expect("symlink");

        let provider = LocalProvider::new(dir.path().to_path_buf());

        let meta = as_trait(&provider)
            .metadata(&vp("/link"))
            .expect("metadata");
        match meta.file_type {
            FileType::Symlink {
                target: Some(TargetKind::File),
            } => {}
            other => panic!("expected Symlink{{target: Some(File)}}, got {other:?}"),
        }

        let stream = as_trait(&provider)
            .list(&vp("/"), ListOptions::default())
            .expect("list");
        let entry = stream
            .map(|r| r.expect("entry"))
            .find(|e| e.name.display() == "link")
            .expect("link entry present");
        match entry.metadata.file_type {
            FileType::Symlink {
                target: Some(TargetKind::File),
            } => {}
            other => panic!("expected Symlink{{target: Some(File)}} in listing, got {other:?}"),
        }
    }

    #[test]
    #[cfg(unix)]
    fn symlink_to_dir_metadata() {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir(dir.path().join("target_dir")).expect("mkdir");
        symlink(dir.path().join("target_dir"), dir.path().join("dirlink")).expect("symlink");

        let provider = LocalProvider::new(dir.path().to_path_buf());
        let meta = as_trait(&provider)
            .metadata(&vp("/dirlink"))
            .expect("metadata");

        match meta.file_type {
            FileType::Symlink {
                target: Some(TargetKind::Dir),
            } => {}
            other => panic!("expected Symlink{{target: Some(Dir)}}, got {other:?}"),
        }
    }

    #[test]
    #[cfg(unix)]
    fn broken_symlink_reports_no_target_kind() {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir().expect("tempdir");
        symlink(dir.path().join("does-not-exist"), dir.path().join("broken")).expect("symlink");

        let provider = LocalProvider::new(dir.path().to_path_buf());
        let meta = as_trait(&provider)
            .metadata(&vp("/broken"))
            .expect("metadata");

        match meta.file_type {
            FileType::Symlink { target: None } => {}
            other => panic!("expected Symlink{{target: None}}, got {other:?}"),
        }
    }

    /// Task 3.2: `symlink_to_dir_metadata` above only checks `metadata()`.
    /// `list()` goes through a separate code path (`dir_entry_from_fs` /
    /// `DirEntry::metadata`) — verify it independently classifies a
    /// symlink-to-dir entry the same way.
    #[test]
    #[cfg(unix)]
    fn symlink_to_dir_listed_via_list_yields_dir_target() {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir(dir.path().join("target_dir")).expect("mkdir");
        symlink(dir.path().join("target_dir"), dir.path().join("dirlink")).expect("symlink");

        let provider = LocalProvider::new(dir.path().to_path_buf());
        let stream = as_trait(&provider)
            .list(&vp("/"), ListOptions::default())
            .expect("list");
        let entry = stream
            .map(|r| r.expect("entry"))
            .find(|e| e.name.display() == "dirlink")
            .expect("dirlink entry present");

        match entry.metadata.file_type {
            FileType::Symlink {
                target: Some(TargetKind::Dir),
            } => {}
            other => panic!("expected Symlink{{target: Some(Dir)}} in listing, got {other:?}"),
        }
    }

    /// Task 3.2: same gap as above, for the broken-symlink case — `list()`
    /// must yield the entry (not abort enumeration) with no target kind.
    #[test]
    #[cfg(unix)]
    fn broken_symlink_listed_via_list_yields_no_target_kind() {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir().expect("tempdir");
        symlink(dir.path().join("does-not-exist"), dir.path().join("broken")).expect("symlink");

        let provider = LocalProvider::new(dir.path().to_path_buf());
        let stream = as_trait(&provider)
            .list(&vp("/"), ListOptions::default())
            .expect("list");
        let entry = stream
            .map(|r| r.expect("entry"))
            .find(|e| e.name.display() == "broken")
            .expect("broken entry present");

        match entry.metadata.file_type {
            FileType::Symlink { target: None } => {}
            other => panic!("expected Symlink{{target: None}} in listing, got {other:?}"),
        }
    }

    /// Spec scenario: a directory containing a regular file AND a broken
    /// symlink must enumerate both, with `list()` never returning an `Err`
    /// (per-entry classification, not per-entry enumeration failure).
    #[test]
    #[cfg(unix)]
    fn dir_with_regular_file_and_broken_symlink_lists_both_without_error() {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("regular.txt"), b"hi").expect("write");
        symlink(dir.path().join("does-not-exist"), dir.path().join("broken")).expect("symlink");

        let provider = LocalProvider::new(dir.path().to_path_buf());
        let stream = as_trait(&provider)
            .list(&vp("/"), ListOptions::default())
            .expect("list");

        let entries: Vec<DirEntry> = stream
            .map(|r| r.expect("list() must not abort enumeration on a broken symlink"))
            .collect();
        assert_eq!(entries.len(), 2);

        let regular = entries
            .iter()
            .find(|e| e.name.display() == "regular.txt")
            .expect("regular.txt present");
        assert_eq!(regular.metadata.file_type, FileType::File);

        let broken = entries
            .iter()
            .find(|e| e.name.display() == "broken")
            .expect("broken present");
        assert!(matches!(
            broken.metadata.file_type,
            FileType::Symlink { target: None }
        ));
    }

    /// Symlink cycle (`a -> b -> a`): target-kind resolution must terminate
    /// (the underlying `fs::metadata` follow-stat hits `ELOOP`) rather than
    /// hang, and `list()` must still yield both entries.
    #[test]
    #[cfg(unix)]
    fn symlink_cycle_resolves_to_no_target_kind_without_hanging() {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir().expect("tempdir");
        symlink(dir.path().join("b"), dir.path().join("a")).expect("symlink a -> b");
        symlink(dir.path().join("a"), dir.path().join("b")).expect("symlink b -> a");

        let provider = LocalProvider::new(dir.path().to_path_buf());
        let stream = as_trait(&provider)
            .list(&vp("/"), ListOptions::default())
            .expect("list");

        let entries: Vec<DirEntry> = stream
            .map(|r| r.expect("cyclic symlinks must not error enumeration"))
            .collect();
        assert_eq!(entries.len(), 2, "both cycle members must be listed");

        for entry in &entries {
            assert!(
                matches!(entry.metadata.file_type, FileType::Symlink { target: None }),
                "expected a cycle member to resolve to Symlink{{target: None}}, got {:?}",
                entry.metadata.file_type
            );
        }

        // Same via `metadata()` directly, for good measure.
        let meta = as_trait(&provider).metadata(&vp("/a")).expect("metadata");
        assert!(matches!(meta.file_type, FileType::Symlink { target: None }));
    }

    /// mtime for a symlink entry must come from `symlink_metadata` (the
    /// link's own timestamp), not a follow-stat of the target — and must be
    /// populated (and not error) even for a broken link, where following the
    /// target is impossible. Without adding a new dependency to control
    /// timestamps precisely, this asserts presence/no-error rather than a
    /// specific differing value (see brief 3.2).
    #[test]
    #[cfg(unix)]
    fn symlink_mtime_is_own_link_mtime_and_present_even_when_broken() {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("target.txt"), b"hi").expect("write target");
        symlink(dir.path().join("target.txt"), dir.path().join("link")).expect("symlink");
        symlink(dir.path().join("does-not-exist"), dir.path().join("broken")).expect("symlink");

        let provider = LocalProvider::new(dir.path().to_path_buf());

        let link_meta = as_trait(&provider)
            .metadata(&vp("/link"))
            .expect("metadata on valid symlink must not error");
        assert!(
            link_meta.mtime.is_some(),
            "valid symlink must report an mtime (its own, via symlink_metadata)"
        );

        let broken_meta = as_trait(&provider)
            .metadata(&vp("/broken"))
            .expect("metadata on a broken symlink must not error");
        assert!(
            broken_meta.mtime.is_some(),
            "broken symlink must still report its own (link) mtime, no follow-stat needed"
        );
    }

    /// Windows counterpart of the symlink matrix above. Creating symlinks on
    /// Windows can require Developer Mode or `SeCreateSymbolicLinkPrivilege`;
    /// when the process lacks it, `symlink_file`/`symlink_dir` fail with
    /// `PermissionDenied`. Rather than fail an under-privileged
    /// contributor's build, this test detects that specific error and skips
    /// itself — but only OUTSIDE CI: in CI it fails loudly, because this
    /// test is itself the guard for real Windows symlink coverage (see
    /// [`skip_unless_ci`]). It is NOT `#[ignore]`d, so a GitHub-hosted
    /// `windows-latest` runner (which has the privilege) exercises it for
    /// real on every build.
    #[test]
    #[cfg(windows)]
    fn windows_symlink_matrix_via_list_and_metadata() {
        use std::os::windows::fs::{symlink_dir, symlink_file};

        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("target.txt"), b"hi").expect("write target");
        std::fs::create_dir(dir.path().join("target_dir")).expect("mkdir");

        if let Err(err) = symlink_file(dir.path().join("target.txt"), dir.path().join("filelink")) {
            if err.kind() == io::ErrorKind::PermissionDenied {
                skip_unless_ci(
                    "windows_symlink_matrix_via_list_and_metadata",
                    &format!(
                        "symlink creation denied (Developer Mode / \
                         SeCreateSymbolicLinkPrivilege not available): {err}"
                    ),
                );
                return;
            }
            panic!("unexpected error creating file symlink: {err}");
        }
        symlink_dir(dir.path().join("target_dir"), dir.path().join("dirlink")).expect(
            "dir symlink creation, having just succeeded for a file symlink, should also succeed",
        );
        symlink_file(dir.path().join("does-not-exist"), dir.path().join("broken"))
            .expect("broken symlink creation, having just succeeded above, should also succeed");

        let provider = LocalProvider::new(dir.path().to_path_buf());

        let file_meta = as_trait(&provider)
            .metadata(&vp("/filelink"))
            .expect("metadata");
        assert!(matches!(
            file_meta.file_type,
            FileType::Symlink {
                target: Some(TargetKind::File)
            }
        ));

        let dir_meta = as_trait(&provider)
            .metadata(&vp("/dirlink"))
            .expect("metadata");
        assert!(matches!(
            dir_meta.file_type,
            FileType::Symlink {
                target: Some(TargetKind::Dir)
            }
        ));

        let broken_meta = as_trait(&provider)
            .metadata(&vp("/broken"))
            .expect("metadata");
        assert!(matches!(
            broken_meta.file_type,
            FileType::Symlink { target: None }
        ));

        let stream = as_trait(&provider)
            .list(&vp("/"), ListOptions::default())
            .expect("list");
        let entries: Vec<DirEntry> = stream.map(|r| r.expect("entry ok")).collect();
        let listed_filelink = entries
            .iter()
            .find(|e| e.name.display() == "filelink")
            .expect("filelink present in listing");
        assert!(matches!(
            listed_filelink.metadata.file_type,
            FileType::Symlink {
                target: Some(TargetKind::File)
            }
        ));
    }

    /// Task 3.3: `FILE_ATTRIBUTE_HIDDEN` mapping. `std` has no setter for the
    /// attribute, so this shells out to `attrib +h` (Windows-builtin); if
    /// `attrib` itself is unavailable in the environment, skip rather than
    /// fail — but only outside CI, where an unusable `attrib` means this
    /// test verified nothing and must say so (see [`skip_unless_ci`];
    /// final-review finding 3 noted this test previously had no guard at
    /// all). Also asserts the Unix dotfile rule does NOT apply on Windows:
    /// a `.dotfile` without the attribute is not hidden.
    #[test]
    #[cfg(windows)]
    fn windows_hidden_attribute_mapping_via_list_and_metadata() {
        let dir = tempfile::tempdir().expect("tempdir");
        let hidden_path = dir.path().join("secret.txt");
        std::fs::write(&hidden_path, b"x").expect("write");
        let dotfile_path = dir.path().join(".dotfile");
        std::fs::write(&dotfile_path, b"x").expect("write");

        let attrib_result = std::process::Command::new("attrib")
            .arg("+h")
            .arg(&hidden_path)
            .status();
        let status = match attrib_result {
            Ok(status) => status,
            Err(err) => {
                skip_unless_ci(
                    "windows_hidden_attribute_mapping_via_list_and_metadata",
                    &format!("`attrib` unavailable: {err}"),
                );
                return;
            }
        };
        if !status.success() {
            skip_unless_ci(
                "windows_hidden_attribute_mapping_via_list_and_metadata",
                &format!("`attrib +h` did not succeed (status {status})"),
            );
            return;
        }

        let provider = LocalProvider::new(dir.path().to_path_buf());

        let hidden_meta = as_trait(&provider)
            .metadata(&vp("/secret.txt"))
            .expect("metadata");
        assert!(
            hidden_meta.is_hidden,
            "FILE_ATTRIBUTE_HIDDEN must map to is_hidden"
        );

        let dotfile_meta = as_trait(&provider)
            .metadata(&vp("/.dotfile"))
            .expect("metadata");
        assert!(
            !dotfile_meta.is_hidden,
            "dotfiles are NOT hidden on Windows — only the attribute counts"
        );

        let stream = as_trait(&provider)
            .list(&vp("/"), ListOptions::default())
            .expect("list");
        let entries: Vec<DirEntry> = stream.map(|r| r.expect("entry ok")).collect();
        let listed_hidden = entries
            .iter()
            .find(|e| e.name.display() == "secret.txt")
            .expect("secret.txt present in listing");
        assert!(listed_hidden.metadata.is_hidden);
        let listed_dotfile = entries
            .iter()
            .find(|e| e.name.display() == ".dotfile")
            .expect(".dotfile present in listing");
        assert!(!listed_dotfile.metadata.is_hidden);
    }

    /// Build a directory tree under `root` whose absolute path exceeds 260
    /// characters, returning the segments from `root` down to the deepest
    /// directory. `LocalProvider` has no `mkdir` capability (task 3.4 only
    /// covers `list`/`metadata`), so the tree is created directly via
    /// `std::fs`, not through the provider.
    ///
    /// Windows: a bare `std::fs::create_dir` enforces the legacy `MAX_PATH`
    /// (260-char) limit unless given an extended-length (`\\?\`-prefixed)
    /// absolute path, so each level is created through `resolve_fs_path` —
    /// the same helper `LocalProvider::resolve` uses — rather than a single
    /// `create_dir_all` call. Unix has no such limit for a path this length
    /// (well under the 4096-byte `PATH_MAX`), so one `create_dir_all` call
    /// suffices there.
    fn build_deep_tree(root: &Path) -> Vec<VfsName> {
        // 6 segments of 50 chars = 300 chars of segment content alone, plus
        // separators — comfortably past 260 once joined under any tempdir.
        let segment_name = "a".repeat(50);
        let segments: Vec<VfsName> = (0..6)
            .map(|_| VfsName::from(segment_name.clone()))
            .collect();

        #[cfg(windows)]
        {
            let mut cursor = root.to_path_buf();
            for segment in &segments {
                cursor.push(segment.as_os_str());
                let prefixed =
                    resolve_fs_path(cursor.clone()).expect("resolve_fs_path must not fail");
                fs::create_dir(&prefixed).expect("create_dir at extended-length path");
            }
        }
        #[cfg(not(windows))]
        {
            let mut cursor = root.to_path_buf();
            for segment in &segments {
                cursor.push(segment.as_os_str());
            }
            fs::create_dir_all(&cursor).expect("create_dir_all");
        }

        segments
    }

    /// Spec scenario "Deep tree listed on Windows" (Windows long paths):
    /// `list`/`metadata` must work through `LocalProvider` on a path whose
    /// absolute length exceeds 260 characters. Runs on every OS: Unix
    /// exercises a >260-char absolute path with no prefix logic involved (a
    /// no-op on that platform, see `build_deep_tree`'s doc comment); Windows
    /// exercises the extended-length `resolve_fs_path` machinery for real.
    #[test]
    fn deep_tree_exceeding_260_chars_lists_and_stats_through_local_provider() {
        let dir = tempfile::tempdir().expect("tempdir");
        let segments = build_deep_tree(dir.path());

        let absolute_len = dir.path().to_string_lossy().len()
            + segments
                .iter()
                .map(|s| s.display().len() + 1)
                .sum::<usize>();
        assert!(
            absolute_len > 260,
            "test setup must itself exceed 260 chars to exercise the long-path code path, got {absolute_len}"
        );

        let provider = LocalProvider::new(dir.path().to_path_buf());
        let provider: &dyn VfsProvider = &provider;

        // metadata() on the deepest directory.
        let deep_path = VPath::from_segments(segments.clone());
        let meta = provider
            .metadata(&deep_path)
            .expect("metadata on a >260-char path must succeed");
        assert!(meta.is_dir());

        // list() on the deepest directory's parent must show the leaf.
        let parent_segments = segments[..segments.len() - 1].to_vec();
        let parent_path = VPath::from_segments(parent_segments);
        let stream = provider
            .list(&parent_path, ListOptions::default())
            .expect("list on a >260-char parent path must succeed");
        let entries: Vec<DirEntry> = stream.map(|r| r.expect("entry ok")).collect();
        assert_eq!(entries.len(), 1);
        assert!(entries[0].metadata.is_dir());
        assert_eq!(
            entries[0].name,
            *segments.last().expect("segments is non-empty")
        );
    }

    // -- Task 7.3: parallel per-entry `stat` -----------------------------

    /// Poll `predicate` until true or `timeout` elapses. A bounded
    /// deadline, never a bare sleep: a pool that fails to shut down fails
    /// the assertion instead of hanging the suite.
    fn wait_for(mut predicate: impl FnMut() -> bool, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            if predicate() {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    const POOL_DEADLINE: Duration = Duration::from_secs(10);

    /// Fan-out must be invisible: over a tree large enough to span many
    /// chunks and every worker, `list()` yields exactly the directory's
    /// entries, byte-exactly, in `read_dir` order.
    ///
    /// The order control is a second, independent `fs::read_dir` pass over
    /// the same unmodified directory — which is precisely the guarantee
    /// "yields entries in `read_dir` order" makes, and what the pre-7.3
    /// serial adapter delivered by construction.
    #[test]
    fn list_over_a_multi_chunk_tree_yields_read_dir_order_and_the_exact_name_set() {
        const ENTRIES: usize = 2_000;

        let dir = tempfile::tempdir().expect("tempdir");
        for i in 0..ENTRIES {
            std::fs::write(dir.path().join(format!("e{i:05}.dat")), b"").expect("write");
        }

        let control: Vec<VfsName> = fs::read_dir(dir.path())
            .expect("control read_dir")
            .map(|e| VfsName::from(e.expect("control entry").file_name()))
            .collect();
        assert_eq!(control.len(), ENTRIES);

        let provider = LocalProvider::new(dir.path().to_path_buf()).with_stat_workers(8);
        let listed: Vec<VfsName> = as_trait(&provider)
            .list(&vp("/"), ListOptions::default())
            .expect("list root")
            .map(|r| r.expect("entry ok").name)
            .collect();

        assert_eq!(
            listed, control,
            "parallel stat must not perturb read_dir order"
        );

        // Set-exactness, asserted independently of order so a future
        // provider that legitimately reorders still has its correctness
        // pinned.
        let listed_set: BTreeSet<&VfsName> = listed.iter().collect();
        let expected_set: BTreeSet<&VfsName> = control.iter().collect();
        assert_eq!(listed_set, expected_set);
        assert_eq!(listed_set.len(), ENTRIES, "no duplicates, no omissions");
    }

    /// A serial pool (`with_stat_workers(1)`) and a fanned-out one must be
    /// observationally identical, entry for entry — metadata included, not
    /// just names.
    #[test]
    fn serial_and_parallel_pools_produce_identical_entries() {
        let dir = tempfile::tempdir().expect("tempdir");
        for i in 0..300 {
            std::fs::write(dir.path().join(format!("f{i:03}.txt")), vec![b'x'; i])
                .expect("write file");
        }
        std::fs::create_dir(dir.path().join("subdir")).expect("mkdir");

        let collect_with = |workers: usize| -> Vec<DirEntry> {
            let provider = LocalProvider::new(dir.path().to_path_buf()).with_stat_workers(workers);
            as_trait(&provider)
                .list(&vp("/"), ListOptions::default())
                .expect("list root")
                .map(|r| r.expect("entry ok"))
                .collect()
        };

        assert_eq!(collect_with(1), collect_with(8));
    }

    /// Laziness, structurally: `list()` may open the directory (so a bad
    /// path still errors synchronously) but must not spawn a thread until
    /// the caller pulls, and must be back to nothing once the stream is
    /// gone.
    ///
    /// Only the *before* side is asserted on the count here. The converse —
    /// pulling really does start the pool — is pinned deterministically by
    /// `dropping_a_listing_stream_mid_enumeration_tears_down_the_stat_pool`
    /// below and by `list_pool::tests::dropping_mid_stream_terminates_every_worker_and_the_producer`,
    /// both of which use a source far larger than the pool's in-flight
    /// bound so the producer provably cannot have finished. Asserting it on
    /// a small directory would be a race: the pool can legitimately have
    /// completed and shut down again before the assertion runs.
    #[test]
    fn list_spawns_no_pool_threads_until_the_stream_is_pulled() {
        let dir = tempfile::tempdir().expect("tempdir");
        for i in 0..500 {
            std::fs::write(dir.path().join(format!("f{i:03}")), b"").expect("write");
        }

        let provider = LocalProvider::new(dir.path().to_path_buf()).with_stat_workers(8);
        let liveness = Arc::new(());
        let mut stream = provider
            .list_with_liveness(&vp("/"), Arc::clone(&liveness))
            .expect("list root");

        // 2 = this test's clone + the not-yet-started stream's own. Any
        // spawned thread would push it higher.
        assert_eq!(
            Arc::strong_count(&liveness),
            2,
            "constructing the stream must not spawn any pool thread"
        );

        assert!(stream.next().is_some(), "stream must yield entries");

        drop(stream);
        assert!(wait_for(
            || Arc::strong_count(&liveness) == 1,
            POOL_DEADLINE
        ));
    }

    /// Cancellation over a real, large tree: dropping the stream partway
    /// through must return immediately AND leave nothing running. Proven by
    /// the liveness token (see [`LocalProvider::list_with_liveness`]) rather
    /// than by a platform thread API, and bounded by a deadline so a
    /// regression fails loudly instead of hanging CI.
    ///
    /// The fixture is sized against the pool's in-flight bound on purpose:
    /// 4 workers can hold at most a few thousand entries across their
    /// channels, so with 20k entries the producer provably has not finished
    /// after 64 pulls — "the pool must be live mid-enumeration" is a fact
    /// here, not a hopeful race.
    #[test]
    fn dropping_a_listing_stream_mid_enumeration_tears_down_the_stat_pool() {
        const ENTRIES: usize = 20_000;

        let dir = tempfile::tempdir().expect("tempdir");
        for i in 0..ENTRIES {
            std::fs::write(dir.path().join(format!("e{i:05}.dat")), b"").expect("write");
        }

        let provider = LocalProvider::new(dir.path().to_path_buf()).with_stat_workers(4);
        let liveness = Arc::new(());
        let mut stream = provider
            .list_with_liveness(&vp("/"), Arc::clone(&liveness))
            .expect("list root");

        let mut pulled = 0;
        for _ in 0..64 {
            assert!(stream.next().is_some(), "stream must yield entries");
            pulled += 1;
        }
        assert_eq!(pulled, 64);
        assert!(
            Arc::strong_count(&liveness) > 1,
            "the pool must be live mid-enumeration"
        );

        let dropped_at = Instant::now();
        drop(stream);
        let drop_elapsed = dropped_at.elapsed();
        assert!(
            drop_elapsed < Duration::from_secs(1),
            "dropping a listing stream must not block on the pool, took {drop_elapsed:?}"
        );

        assert!(
            wait_for(|| Arc::strong_count(&liveness) == 1, POOL_DEADLINE),
            "stat-pool threads leaked after cancellation: {} still alive",
            Arc::strong_count(&liveness).saturating_sub(1)
        );
    }

    /// Per-entry `stat` failures must be yielded as `Err` items in place —
    /// enumeration continues, nothing is dropped, and the stream is not
    /// aborted.
    ///
    /// A directory that is readable but not searchable (`r--`) is the one
    /// portable-on-Unix way to make `stat` fail for entries `read_dir`
    /// still reports: `getdents` needs only read permission, `fstatat`
    /// needs the execute (search) bit. Because the bit is a property of the
    /// *directory*, every entry in it fails — the mixed healthy/failing
    /// case is covered deterministically (and portably) at the pool level
    /// by `list_pool::tests::parallel_map_yields_per_item_errors_inline_without_aborting`,
    /// which drives the identical merge machinery.
    ///
    /// Skipped when running as root, which ignores permission bits entirely
    /// — but only outside CI (see [`skip_unless_ci`]): the moment CI moves
    /// to a container (where root is the default user) that skip would
    /// silently delete this coverage, so in CI it is a failure instead.
    #[test]
    #[cfg(unix)]
    fn entries_whose_stat_fails_are_yielded_as_errors_without_aborting_enumeration() {
        use std::os::unix::fs::PermissionsExt;

        const ENTRIES: usize = 200;

        let parent = tempfile::tempdir().expect("tempdir");
        let locked = parent.path().join("locked");
        std::fs::create_dir(&locked).expect("mkdir");
        for i in 0..ENTRIES {
            std::fs::write(locked.join(format!("f{i:03}")), b"").expect("write");
        }

        // Readable, not searchable.
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o400))
            .expect("chmod 0400");

        let provider = LocalProvider::new(locked.clone()).with_stat_workers(4);
        let items: Vec<Result<DirEntry>> = as_trait(&provider)
            .list(&vp("/"), ListOptions::default())
            .expect("list must still open the readable directory")
            .collect();

        // Restore before the assertions so a failure still leaves a
        // removable tree behind for `TempDir`'s cleanup.
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700))
            .expect("restore mode");

        if items.iter().all(|item| item.is_ok()) {
            skip_unless_ci(
                "entries_whose_stat_fails_are_yielded_as_errors_without_aborting_enumeration",
                "this process can stat inside a non-searchable directory (running as \
                 root?), so there is no way to make a per-entry `stat` fail here",
            );
            return;
        }

        assert_eq!(
            items.len(),
            ENTRIES,
            "a failing entry must be yielded, not skipped, and must not truncate the stream"
        );
        assert!(
            items
                .iter()
                .all(|item| matches!(item, Err(VfsError::Io { .. }))),
            "every unstat-able entry must surface as a typed Io error"
        );
    }

    #[test]
    fn capabilities_declare_list_metadata_and_watch() {
        let dir = tempfile::tempdir().expect("tempdir");
        let provider = LocalProvider::new(dir.path().to_path_buf());
        let caps = as_trait(&provider).capabilities();

        assert!(caps.list);
        assert!(caps.metadata);
        // Task 3.5: a real `notify`-backed watcher now backs this.
        assert!(caps.watch);
        // Task group 6: the write side is implemented against a real
        // filesystem. Each flag being `true` is an obligation, discharged by
        // `tests/conformance_local.rs` running the shared suite — this
        // assertion only pins that we still *claim* them, so that turning one
        // off silently is a test failure rather than a quiet capability
        // regression.
        assert!(caps.read);
        assert!(caps.write);
        assert!(caps.mkdir);
        assert!(caps.delete);
        assert!(caps.rename);
        assert!(caps.atomic_publish);
        assert!(
            caps.fast_copy,
            "LocalProvider must advertise fast_copy once the platform hook lands (f75 2.1)"
        );
    }

    /// Mutation-testing finding (docs/mutation-testing.md, task 8.4):
    /// `is_hidden -> true` survived, because the only hidden-flag test
    /// asserted that a DOTFILE is hidden and nothing asserted that an
    /// ordinary file is not. A predicate is only pinned by both answers.
    #[test]
    #[cfg(unix)]
    fn ordinary_file_is_not_reported_hidden() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("visible.txt"), b"x").expect("write");
        std::fs::write(dir.path().join(".hidden"), b"x").expect("write");
        let provider = LocalProvider::new(dir.path().to_path_buf());

        let entries: Vec<DirEntry> = as_trait(&provider)
            .list(&vp("/"), ListOptions::default())
            .expect("list")
            .map(|entry| entry.expect("entry"))
            .collect();

        let visible = entries
            .iter()
            .find(|entry| entry.name.display() == "visible.txt")
            .expect("visible.txt must be listed");
        let hidden = entries
            .iter()
            .find(|entry| entry.name.display() == ".hidden")
            .expect(".hidden must be listed");

        assert!(
            !visible.metadata.is_hidden,
            "a name with no leading dot must not be hidden"
        );
        assert!(hidden.metadata.is_hidden, "a dotfile must be hidden");

        // The same predicate through the other call site.
        assert!(
            !as_trait(&provider)
                .metadata(&vp("/visible.txt"))
                .expect("metadata")
                .is_hidden
        );
        assert!(
            as_trait(&provider)
                .metadata(&vp("/.hidden"))
                .expect("metadata")
                .is_hidden
        );
    }

    /// Mutation-testing finding (docs/mutation-testing.md, task 8.4):
    /// `mtime_secs -> Some(0)` / `Some(1)` / `Some(-1)` all survived — every
    /// existing test asserted only that an mtime was `Some`, never that it
    /// was the file's REAL modification time. Pinned here against wall clock
    /// with a generous window (the value must track "now", not a constant).
    #[test]
    fn mtime_is_the_files_real_modification_time_not_a_constant() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("fresh.txt"), b"x").expect("write");
        let provider = LocalProvider::new(dir.path().to_path_buf());

        let now = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock must be after the unix epoch")
            .as_secs() as i64;

        let listed = as_trait(&provider)
            .list(&vp("/"), ListOptions::default())
            .expect("list")
            .map(|entry| entry.expect("entry"))
            .find(|entry| entry.name.display() == "fresh.txt")
            .expect("fresh.txt must be listed");
        let stated = as_trait(&provider)
            .metadata(&vp("/fresh.txt"))
            .expect("metadata");

        for (source, mtime) in [("list", listed.metadata.mtime), ("metadata", stated.mtime)] {
            let mtime = mtime.unwrap_or_else(|| panic!("{source} must report an mtime"));
            // A just-created file's mtime is "about now": anything more than
            // a day out means a constant, not a real timestamp.
            assert!(
                (mtime - now).abs() < 86_400,
                "{source} reported mtime {mtime}, which is not near the current \
                 epoch second {now} — it looks like a constant, not the file's \
                 real modification time"
            );
        }
    }
}

/// Real-filesystem, timeout-bounded tests for `LocalProvider::watch`.
///
/// Module named `watch_tests` (not folded into `mod tests` above) so the
/// tier-1 filter `cargo test -p helm-vfs local::watch` selects exactly this
/// module.
#[cfg(test)]
mod watch_tests {
    use super::*;
    use std::sync::mpsc;
    use std::thread;
    use std::time::{Duration, Instant};

    use crate::provider::TryRecvResult;

    fn vp(s: &str) -> VPath {
        VPath::parse(s).expect("valid test path")
    }

    fn as_trait(provider: &LocalProvider) -> &dyn VfsProvider {
        provider
    }

    /// Poll `stream` with `try_recv` (never blocks) until `pred` matches an
    /// event, the stream terminates, or `timeout` elapses — never a single
    /// fixed sleep-and-hope, always a bounded, checkable deadline so a
    /// genuine bug fails fast instead of hanging the suite.
    fn recv_until(
        stream: &WatchStream,
        timeout: Duration,
        mut pred: impl FnMut(&WatchEvent) -> bool,
    ) -> Option<WatchEvent> {
        let deadline = Instant::now() + timeout;
        loop {
            match stream.try_recv() {
                TryRecvResult::Event(Ok(event)) => {
                    if pred(&event) {
                        return Some(event);
                    }
                }
                TryRecvResult::Event(Err(_)) => {}
                TryRecvResult::Terminated => return None,
                TryRecvResult::Empty => {}
            }
            if Instant::now() >= deadline {
                return None;
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Spec scenario "Create event observed": creating a file inside the
    /// watched directory after `watch()` starts must be observed as
    /// `Created` for that file's `VPath` — or, since backend coalescing is
    /// inherently timing-dependent, `Rescan` is also an acceptable, spec-
    /// sanctioned outcome ("Created (or Rescan)").
    #[test]
    fn watch_observes_create_event_for_new_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let provider = LocalProvider::new(dir.path().to_path_buf());
        let stream = as_trait(&provider).watch(&vp("/")).expect("watch");

        std::fs::write(dir.path().join("created.txt"), b"hi").expect("write");

        let event = recv_until(&stream, Duration::from_secs(5), |event| {
            matches!(event.kind, WatchEventKind::Created | WatchEventKind::Rescan)
        })
        .expect("expected a Created (or Rescan) event within 5s");

        if matches!(event.kind, WatchEventKind::Created) {
            assert_eq!(event.path, vp("/created.txt"));
        }
    }

    /// Spec scenario "Watch cancellation releases resources": dropping the
    /// returned stream (which carries the `notify` watcher's guard, see
    /// `WatchStream::with_guard`) must actually RELEASE the watcher, and
    /// must do so promptly.
    ///
    /// Final-review finding 2: the previous version of this test bounded
    /// `drop(stream)` in a 5 s timeout and asserted nothing else, so
    /// replacing the cleanup with `std::mem::forget(watcher)` — an inotify
    /// fd leaked on *every* `watch()` call, i.e. once per pane navigation in
    /// a real file manager — left the whole `helm-vfs` suite green. Release
    /// is now observable: [`LocalProvider::live_watchers`] is bumped when a
    /// watcher is armed and decremented by that watcher's own `Drop` (see
    /// [`WatcherHandle`]), so this test can watch it fall back to zero.
    ///
    /// Deliberately NOT an fd count from `/proc/self/fd`: that is a
    /// process-global number, and `cargo test` runs this file's tests
    /// concurrently with every other test in the crate (several of which
    /// open thousands of files), so it could only ever be a flaky check
    /// here. The counter is per-provider and therefore exact.
    ///
    /// Termination of the stream on guard drop is pinned separately, and
    /// deterministically, by
    /// `provider::watch_tests::guard_drop_terminates_stream`.
    #[test]
    fn dropping_watch_stream_releases_the_watcher_without_hanging() {
        let dir = tempfile::tempdir().expect("tempdir");
        let provider = LocalProvider::new(dir.path().to_path_buf());

        assert_eq!(
            provider.live_watcher_count(),
            0,
            "a fresh provider must own no watchers"
        );

        let stream = as_trait(&provider).watch(&vp("/")).expect("watch");
        assert_eq!(
            provider.live_watcher_count(),
            1,
            "watch() must arm exactly one watcher"
        );

        // Anti-vacuous: prove the watcher is genuinely armed and emitting
        // before asserting anything about its teardown, so "released" can
        // never be trivially satisfied by "was never really live".
        std::fs::write(dir.path().join("armed.txt"), b"hi").expect("write");
        recv_until(&stream, Duration::from_secs(5), |event| {
            matches!(event.kind, WatchEventKind::Created | WatchEventKind::Rescan)
        })
        .expect("the watcher must be live (a Created/Rescan event within 5s) before it is dropped");

        let (done_tx, done_rx) = mpsc::channel();
        let joiner = thread::spawn(move || {
            drop(stream);
            let _ = done_tx.send(());
        });

        done_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("dropping the watch stream must not hang");
        joiner.join().expect("drop must not panic");

        // Bounded deadline rather than an immediate assert: `drop` runs the
        // cleanup synchronously today, but a backend that hands teardown to
        // its own thread would still be correct — leaking it would not.
        let deadline = Instant::now() + Duration::from_secs(5);
        while provider.live_watcher_count() != 0 {
            assert!(
                Instant::now() < deadline,
                "dropping the watch stream leaked the notify watcher: {} still alive",
                provider.live_watcher_count()
            );
            thread::sleep(Duration::from_millis(10));
        }
    }
}

/// Unit tests for the raw-`notify`-event → [`WatchEvent`] translation
/// ([`handle_notify_event`] / [`child_vpath`]).
///
/// Mutation-testing finding (docs/mutation-testing.md, task 8.4): the whole
/// suite passed with EVERY non-`Create` match arm of `handle_notify_event`
/// deleted, and with `child_vpath` replaced by `None`. The real-filesystem
/// `watch_tests` above could not see that, because they accept `Rescan` as a
/// valid outcome for any scenario (backend coalescing is timing-dependent,
/// so they must) — which is exactly what a deleted arm degrades to. The
/// mapping table is therefore pinned here instead, where it is a pure
/// function of its input and nothing is timing-dependent.
#[cfg(test)]
mod notify_mapping_tests {
    use super::*;

    use notify::event::{AccessKind, CreateKind, DataChange, MetadataKind, RemoveKind};

    use crate::provider::TryRecvResult;

    fn vp(s: &str) -> VPath {
        VPath::parse(s).expect("valid test path")
    }

    fn watched_dir() -> PathBuf {
        PathBuf::from("/watched/dir")
    }

    fn raw(kind: EventKind, paths: &[PathBuf]) -> notify::Result<notify::Event> {
        let mut event = notify::Event::new(kind);
        for path in paths {
            event = event.add_path(path.clone());
        }
        Ok(event)
    }

    /// Feed one raw notify result through [`handle_notify_event`] and collect
    /// every [`WatchEvent`] it emitted, in order.
    fn mapped(base: &VPath, result: notify::Result<notify::Event>) -> Vec<WatchEvent> {
        let dir = watched_dir();
        let (stream, sender, guard) = WatchStream::channel();
        handle_notify_event(&sender, base, &dir, result);
        drop(sender);
        drop(guard);

        let mut emitted = Vec::new();
        loop {
            match stream.try_recv() {
                TryRecvResult::Event(Ok(event)) => emitted.push(event),
                TryRecvResult::Event(Err(err)) => panic!("unexpected error event: {err:?}"),
                TryRecvResult::Terminated | TryRecvResult::Empty => return emitted,
            }
        }
    }

    fn rescan_of(base: &VPath) -> Vec<WatchEvent> {
        vec![WatchEvent {
            path: base.clone(),
            kind: WatchEventKind::Rescan,
        }]
    }

    #[test]
    fn each_confident_notify_kind_maps_to_its_documented_watch_event_kind() {
        let base = vp("/base");
        let child = watched_dir().join("child.txt");

        let cases: [(&str, EventKind, WatchEventKind); 6] = [
            (
                "create",
                EventKind::Create(CreateKind::File),
                WatchEventKind::Created,
            ),
            (
                "remove",
                EventKind::Remove(RemoveKind::File),
                WatchEventKind::Deleted,
            ),
            (
                "modify-data",
                EventKind::Modify(ModifyKind::Data(DataChange::Content)),
                WatchEventKind::Modified,
            ),
            (
                "modify-metadata",
                EventKind::Modify(ModifyKind::Metadata(MetadataKind::WriteTime)),
                WatchEventKind::Modified,
            ),
            (
                "rename-from",
                EventKind::Modify(ModifyKind::Name(RenameMode::From)),
                WatchEventKind::Deleted,
            ),
            (
                "rename-to",
                EventKind::Modify(ModifyKind::Name(RenameMode::To)),
                WatchEventKind::Created,
            ),
        ];

        for (label, kind, expected) in cases {
            let emitted = mapped(&base, raw(kind, std::slice::from_ref(&child)));
            assert_eq!(
                emitted,
                vec![WatchEvent {
                    path: vp("/base/child.txt"),
                    kind: expected,
                }],
                "{label}: wrong translation"
            );
        }
    }

    #[test]
    fn every_path_of_a_multi_path_event_is_emitted_separately() {
        let base = vp("/base");
        let dir = watched_dir();
        let emitted = mapped(
            &base,
            raw(
                EventKind::Remove(RemoveKind::File),
                &[dir.join("a.txt"), dir.join("b.txt")],
            ),
        );

        assert_eq!(
            emitted,
            vec![
                WatchEvent {
                    path: vp("/base/a.txt"),
                    kind: WatchEventKind::Deleted,
                },
                WatchEvent {
                    path: vp("/base/b.txt"),
                    kind: WatchEventKind::Deleted,
                },
            ]
        );
    }

    #[test]
    fn ambiguous_kinds_and_backend_errors_escalate_to_rescan() {
        let base = vp("/base");
        let child = watched_dir().join("child.txt");

        let ambiguous = [
            EventKind::Modify(ModifyKind::Name(RenameMode::Both)),
            EventKind::Modify(ModifyKind::Name(RenameMode::Any)),
            EventKind::Modify(ModifyKind::Name(RenameMode::Other)),
            EventKind::Modify(ModifyKind::Any),
            EventKind::Modify(ModifyKind::Other),
            EventKind::Any,
            EventKind::Other,
        ];
        for kind in ambiguous {
            assert_eq!(
                mapped(&base, raw(kind, std::slice::from_ref(&child))),
                rescan_of(&base),
                "{kind:?} must escalate to Rescan, never be guessed at or dropped"
            );
        }

        assert_eq!(
            mapped(&base, Err(notify::Error::generic("backend lost the watch"))),
            rescan_of(&base),
            "a backend error must escalate to Rescan"
        );
    }

    #[test]
    fn paths_that_cannot_be_attributed_to_the_watched_dir_escalate_to_rescan() {
        let base = vp("/base");
        let dir = watched_dir();
        let create = EventKind::Create(CreateKind::File);

        // No paths at all.
        assert_eq!(mapped(&base, raw(create, &[])), rescan_of(&base));
        // Somewhere else entirely.
        assert_eq!(
            mapped(&base, raw(create, &[PathBuf::from("/elsewhere/x.txt")])),
            rescan_of(&base)
        );
        // A grandchild: the watch is non-recursive, so this is not ours.
        assert_eq!(
            mapped(&base, raw(create, &[dir.join("sub").join("x.txt")])),
            rescan_of(&base)
        );
    }

    #[test]
    fn access_events_are_ignored_rather_than_reported_or_escalated() {
        let base = vp("/base");
        let child = watched_dir().join("child.txt");

        assert!(
            mapped(&base, raw(EventKind::Access(AccessKind::Read), &[child])).is_empty(),
            "reads are not a content/structure change this API promises to report"
        );
    }

    #[test]
    fn child_vpath_accepts_only_immediate_children_of_the_watched_dir() {
        let dir = watched_dir();
        let base = vp("/base");

        assert_eq!(
            child_vpath(&dir, &base, &dir.join("a.txt")),
            Some(vp("/base/a.txt"))
        );
        assert_eq!(
            child_vpath(&dir, &base, &dir.join("sub").join("a.txt")),
            None
        );
        assert_eq!(
            child_vpath(&dir, &base, Path::new("/elsewhere/a.txt")),
            None
        );
        // No file name at all.
        assert_eq!(child_vpath(&dir, &base, Path::new("/")), None);
    }
}
