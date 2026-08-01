//! [`SftpProvider`]: a [`VfsProvider`] over SFTP (`russh` / `russh-sftp`).
//!
//! Browse/read plus write with staging+rename atomic publish (same
//! `.helm-staging.` contract as [`crate::LocalProvider`]). `VfsProvider` is
//! synchronous (ADR-0005); async russh I/O is driven on a dedicated
//! multi-thread tokio runtime owned by the provider.

use std::ffi::OsStr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use russh::keys::ssh_key::PublicKey;
use russh_sftp::client::SftpSession;
use russh_sftp::protocol::{OpenFlags, StatusCode};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::Mutex;

/// Counter for unique rename-aside temporary names within this process.
static RENAME_ASIDE_COUNTER: AtomicU64 = AtomicU64::new(0);

use crate::error::{Result, VfsError};
use crate::local_write::{is_staging_name, staging_basename, staging_prefix_for};
use crate::name::VfsName;
use crate::provider::{
    unsupported, Capabilities, DeleteMode, DirEntry, FileType, ListOptions, ListingStream,
    Metadata, ReadHandle, ReadSource, RenameOptions, StagingTag, TargetKind, VfsProvider,
    WriteHandle, WriteOptions, WriteSink,
};
use crate::vpath::VPath;

/// Connection parameters for [`SftpProvider::connect`].
#[derive(Clone)]
pub struct SftpConnectOptions {
    /// Hostname or IP.
    pub host: String,
    /// TCP port (typically 22).
    pub port: u16,
    /// SSH username.
    pub username: String,
    /// Password for this capability slice (key auth is a follow-up).
    pub password: String,
    /// Absolute remote path that maps to VFS `/` (e.g. `"/"` or `"/home/user"`).
    pub remote_root: String,
    /// When true, accept any server host key (fixture / e2e only).
    ///
    /// Default is false: verify against OpenSSH-format `known_hosts`.
    pub insecure_accept_any_host_key: bool,
    /// OpenSSH-format known_hosts file. `None` → `~/.ssh/known_hosts`.
    pub known_hosts_path: Option<PathBuf>,
}

impl std::fmt::Debug for SftpConnectOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SftpConnectOptions")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("username", &self.username)
            .field("password", &"<redacted>")
            .field("remote_root", &self.remote_root)
            .field(
                "insecure_accept_any_host_key",
                &self.insecure_accept_any_host_key,
            )
            .field("known_hosts_path", &self.known_hosts_path)
            .finish()
    }
}

/// SFTP-backed [`VfsProvider`] supporting browse plus write-side mutations.
///
/// Writes stage beside the destination under `.helm-staging.*` and rename into
/// place on `finish` (`atomic_publish: true`). `watch` reports
/// [`VfsError::Unsupported`].
pub struct SftpProvider {
    rt: tokio::runtime::Runtime,
    state: Mutex<SftpState>,
    remote_root: String,
}

struct SftpState {
    /// Kept alive so the SFTP channel's SSH session is not torn down.
    _ssh: russh::client::Handle<HostKeyHandler>,
    sftp: Arc<SftpSession>,
}

/// SSH client handler that verifies (or optionally skips) the server host key.
struct HostKeyHandler {
    host: String,
    port: u16,
    insecure_accept_any: bool,
    known_hosts_path: Option<PathBuf>,
}

impl russh::client::Handler for HostKeyHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKey,
    ) -> std::result::Result<bool, Self::Error> {
        if self.insecure_accept_any {
            return Ok(true);
        }
        // Fail closed: unknown keys, changed keys, and known_hosts I/O errors
        // all refuse the connection (mapped to HostKeyUntrusted / Other).
        let verified = match &self.known_hosts_path {
            Some(path) => {
                russh::keys::check_known_hosts_path(&self.host, self.port, server_public_key, path)
            }
            None => russh::keys::check_known_hosts(&self.host, self.port, server_public_key),
        };
        match verified {
            Ok(true) => Ok(true),
            Ok(false) => Ok(false),
            Err(russh::keys::Error::KeyChanged { .. }) => Ok(false),
            Err(_) => Ok(false),
        }
    }
}

impl SftpProvider {
    /// Connect, authenticate with a password, and open the SFTP subsystem.
    ///
    /// Spawns a dedicated tokio runtime for all subsequent sync provider calls.
    pub fn connect(opts: SftpConnectOptions) -> Result<Self> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("helm-sftp")
            .build()
            .map_err(|err| VfsError::Other {
                message: format!("failed to create SFTP runtime: {err}"),
            })?;

        let remote_root = normalize_remote_root(&opts.remote_root);
        let state = rt.block_on(connect_sftp(opts))?;

        Ok(Self {
            rt,
            state: Mutex::new(state),
            remote_root,
        })
    }

    fn remote_path(&self, path: &VPath) -> Result<String> {
        for segment in path.segments() {
            if segment.as_os_str() == OsStr::new("..") {
                return Err(VfsError::Other {
                    message: format!("path traversal segment '..' rejected in {}", path.display()),
                });
            }
        }
        if path.segments().is_empty() {
            return Ok(self.remote_root.clone());
        }
        let joined = path
            .segments()
            .iter()
            .map(VfsName::display)
            .collect::<Vec<_>>()
            .join("/");
        if self.remote_root == "/" {
            Ok(format!("/{joined}"))
        } else {
            Ok(format!(
                "{}/{joined}",
                self.remote_root.trim_end_matches('/')
            ))
        }
    }

    fn map_sftp_err(err: russh_sftp::client::error::Error, path: &VPath) -> VfsError {
        match err {
            russh_sftp::client::error::Error::Status(status) => match status.status_code {
                StatusCode::NoSuchFile => VfsError::NotFound {
                    path: path.display(),
                },
                StatusCode::PermissionDenied => VfsError::Io {
                    message: format!("{}: permission denied", path.display()),
                },
                // SFTP has no FileAlreadyExists / DirectoryNotEmpty codes —
                // callers that need those variants probe before/after Failure.
                other => VfsError::Io {
                    message: format!("{}: SFTP {other}: {}", path.display(), status.error_message),
                },
            },
            other => VfsError::Io {
                message: format!("{}: {other}", path.display()),
            },
        }
    }

    fn map_meta(attrs: &russh_sftp::protocol::FileAttributes, name: &str) -> Metadata {
        let file_type = match attrs.file_type() {
            russh_sftp::protocol::FileType::Dir => FileType::Dir,
            russh_sftp::protocol::FileType::Symlink => FileType::Symlink {
                // Target kind not resolved in this browse slice.
                target: None::<TargetKind>,
            },
            russh_sftp::protocol::FileType::File | russh_sftp::protocol::FileType::Other => {
                FileType::File
            }
        };
        Metadata {
            file_type,
            is_hidden: name.starts_with('.'),
            size: attrs.len(),
            mtime: attrs.mtime.map(i64::from),
        }
    }
}

async fn connect_sftp(opts: SftpConnectOptions) -> Result<SftpState> {
    let host = opts.host.clone();
    let port = opts.port;
    let handler = HostKeyHandler {
        host: host.clone(),
        port,
        insecure_accept_any: opts.insecure_accept_any_host_key,
        known_hosts_path: opts.known_hosts_path.clone(),
    };
    let config = Arc::new(russh::client::Config::default());
    let mut ssh = russh::client::connect(config, (opts.host.as_str(), opts.port), handler)
        .await
        .map_err(|err| map_ssh_connect_err(err, &host, port))?;

    let auth = ssh
        .authenticate_password(opts.username, opts.password)
        .await
        .map_err(|err| VfsError::Other {
            message: format!("SFTP authentication failed: {err}"),
        })?;
    if !auth.success() {
        return Err(VfsError::Other {
            message: "SFTP authentication rejected".to_owned(),
        });
    }

    let channel = ssh
        .channel_open_session()
        .await
        .map_err(|err| VfsError::Other {
            message: format!("SFTP channel open failed: {err}"),
        })?;
    channel
        .request_subsystem(true, "sftp")
        .await
        .map_err(|err| VfsError::Other {
            message: format!("SFTP subsystem request failed: {err}"),
        })?;

    let sftp = SftpSession::new(channel.into_stream())
        .await
        .map_err(|err| VfsError::Other {
            message: format!("SFTP session init failed: {err}"),
        })?;

    Ok(SftpState {
        _ssh: ssh,
        sftp: Arc::new(sftp),
    })
}

fn map_ssh_connect_err(err: russh::Error, host: &str, port: u16) -> VfsError {
    match err {
        russh::Error::UnknownKey => VfsError::HostKeyUntrusted {
            host: host.to_owned(),
            port,
        },
        other => VfsError::Other {
            message: format!("SFTP TCP/SSH connect failed: {other}"),
        },
    }
}

fn normalize_remote_root(root: &str) -> String {
    if root.is_empty() {
        return "/".to_owned();
    }
    let trimmed = root.trim_end_matches('/');
    if trimmed.is_empty() {
        "/".to_owned()
    } else if trimmed.starts_with('/') {
        trimmed.to_owned()
    } else {
        format!("/{trimmed}")
    }
}

impl VfsProvider for SftpProvider {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            list: true,
            metadata: true,
            read: true,
            write: true,
            mkdir: true,
            delete: true,
            rename: true,
            watch: false,
            atomic_publish: true,
        }
    }

    fn list(&self, path: &VPath, _opts: ListOptions) -> Result<ListingStream> {
        refuse_staging_path(path)?;
        let remote = self.remote_path(path)?;
        let entries = self.rt.block_on(async {
            let state = self.state.lock().await;

            // Distinguish file vs missing vs directory before opendir.
            let attrs = state
                .sftp
                .symlink_metadata(&remote)
                .await
                .map_err(|err| Self::map_sftp_err(err, path))?;
            if !attrs.is_dir() {
                return Err(VfsError::NotADirectory {
                    path: path.display(),
                });
            }

            let read_dir = state
                .sftp
                .read_dir(&remote)
                .await
                .map_err(|err| Self::map_sftp_err(err, path))?;

            let mut out = Vec::new();
            for entry in read_dir {
                let name = entry.file_name();
                if is_staging_name(OsStr::new(&name)) {
                    continue;
                }
                let meta = Self::map_meta(&entry.metadata(), &name);
                out.push(DirEntry {
                    name: VfsName::from(name),
                    metadata: meta,
                });
            }
            Ok(out)
        })?;
        Ok(ListingStream::from_entries(entries))
    }

    fn metadata(&self, path: &VPath) -> Result<Metadata> {
        refuse_staging_path(path)?;
        let remote = self.remote_path(path)?;
        self.rt.block_on(async {
            let state = self.state.lock().await;
            let attrs = state
                .sftp
                .symlink_metadata(&remote)
                .await
                .map_err(|err| Self::map_sftp_err(err, path))?;
            let name = path
                .segments()
                .last()
                .map(VfsName::display)
                .unwrap_or_default();
            Ok(Self::map_meta(&attrs, &name))
        })
    }

    fn read(&self, path: &VPath) -> Result<ReadHandle> {
        refuse_staging_path(path)?;
        if path.segments().is_empty() {
            return Err(VfsError::IsADirectory {
                path: path.display(),
            });
        }
        let remote = self.remote_path(path)?;
        let display = path.display();
        let file = self.rt.block_on(async {
            let state = self.state.lock().await;
            let attrs = state
                .sftp
                .symlink_metadata(&remote)
                .await
                .map_err(|err| Self::map_sftp_err(err, path))?;
            if attrs.is_dir() {
                return Err(VfsError::IsADirectory {
                    path: path.display(),
                });
            }
            state
                .sftp
                .open(&remote)
                .await
                .map_err(|err| Self::map_sftp_err(err, path))
        })?;

        let handle = self.rt.handle().clone();
        Ok(ReadHandle::new(Box::new(SftpReadSource {
            handle,
            file: Mutex::new(file),
            path_display: display,
        })))
    }

    fn watch(&self, path: &VPath) -> Result<crate::provider::WatchStream> {
        let _ = path;
        unsupported("watch")
    }

    fn write(&self, path: &VPath, opts: WriteOptions) -> Result<WriteHandle> {
        refuse_staging_path(path)?;
        if path.segments().is_empty() {
            return Err(VfsError::InvalidInput {
                message: "cannot write over the provider root".to_owned(),
            });
        }
        let remote = self.remote_path(path)?;
        let display = path.display();
        let staging = staging_remote_path(&remote, opts.staging_tag.as_ref());
        let (file, sftp) = self.rt.block_on(async {
            let state = self.state.lock().await;

            match state.sftp.symlink_metadata(&remote).await {
                Ok(attrs) if attrs.is_dir() => {
                    return Err(VfsError::IsADirectory {
                        path: path.display(),
                    });
                }
                Ok(_) => {}
                Err(russh_sftp::client::error::Error::Status(status))
                    if status.status_code == StatusCode::NoSuchFile => {}
                Err(err) => return Err(Self::map_sftp_err(err, path)),
            }

            if let Some(parent) = parent_remote_path(&remote) {
                let parent_attrs =
                    state
                        .sftp
                        .symlink_metadata(parent)
                        .await
                        .map_err(|err| match err {
                            russh_sftp::client::error::Error::Status(status)
                                if status.status_code == StatusCode::NoSuchFile =>
                            {
                                VfsError::NotFound {
                                    path: parent.to_owned(),
                                }
                            }
                            other => Self::map_sftp_err(other, path),
                        })?;
                if !parent_attrs.is_dir() {
                    return Err(VfsError::NotADirectory {
                        path: parent.to_owned(),
                    });
                }
            }

            // Exclusive create: never truncate someone else's in-flight stage.
            let file = state
                .sftp
                .open_with_flags(
                    &staging,
                    OpenFlags::CREATE | OpenFlags::EXCLUDE | OpenFlags::WRITE,
                )
                .await
                .map_err(|err| Self::map_sftp_err(err, path))?;
            Ok((file, Arc::clone(&state.sftp)))
        })?;

        let handle = self.rt.handle().clone();
        Ok(WriteHandle::new(Box::new(SftpWriteSink {
            handle,
            sftp,
            file: Mutex::new(Some(file)),
            staging_remote: staging,
            dest_remote: remote,
            path_display: display,
        })))
    }

    fn discard_incomplete(&self, dest: &VPath, tag: &StagingTag) -> Result<()> {
        refuse_staging_path(dest)?;
        let remote = self.remote_path(dest)?;
        let Some(parent) = parent_remote_path(&remote) else {
            return Ok(());
        };
        let prefix = staging_prefix_for(tag);
        self.rt.block_on(async {
            let state = self.state.lock().await;
            let entries = match state.sftp.read_dir(parent).await {
                Ok(entries) => entries,
                Err(russh_sftp::client::error::Error::Status(status))
                    if status.status_code == StatusCode::NoSuchFile =>
                {
                    return Ok(());
                }
                Err(err) => {
                    return Err(VfsError::Io {
                        message: format!(
                            "cannot scan {parent} for an incomplete write to {}: {err}",
                            dest.display()
                        ),
                    });
                }
            };
            for entry in entries {
                let name = entry.file_name();
                if !name.starts_with(&prefix) {
                    continue;
                }
                let child = if parent == "/" {
                    format!("/{name}")
                } else {
                    format!("{parent}/{name}")
                };
                match state.sftp.remove_file(&child).await {
                    Ok(()) => {}
                    Err(russh_sftp::client::error::Error::Status(status))
                        if status.status_code == StatusCode::NoSuchFile => {}
                    Err(err) => {
                        return Err(VfsError::Io {
                            message: format!(
                                "cannot discard the incomplete write to {}: {err}",
                                dest.display()
                            ),
                        });
                    }
                }
            }
            Ok(())
        })
    }

    fn mkdir(&self, path: &VPath) -> Result<()> {
        refuse_staging_path(path)?;
        if path.segments().is_empty() {
            return Err(VfsError::AlreadyExists {
                path: path.display(),
            });
        }
        let remote = self.remote_path(path)?;
        self.rt.block_on(async {
            let state = self.state.lock().await;

            if let Some(parent) = parent_remote_path(&remote) {
                let parent_attrs =
                    state
                        .sftp
                        .symlink_metadata(parent)
                        .await
                        .map_err(|err| match err {
                            russh_sftp::client::error::Error::Status(status)
                                if status.status_code == StatusCode::NoSuchFile =>
                            {
                                VfsError::NotFound {
                                    path: parent.to_owned(),
                                }
                            }
                            other => Self::map_sftp_err(other, path),
                        })?;
                if !parent_attrs.is_dir() {
                    return Err(VfsError::NotADirectory {
                        path: parent.to_owned(),
                    });
                }
            }

            match state.sftp.create_dir(&remote).await {
                Ok(()) => Ok(()),
                Err(russh_sftp::client::error::Error::Status(status))
                    if status.status_code == StatusCode::Failure =>
                {
                    // Probe: Failure is the SFTP catch-all for "already exists".
                    match state.sftp.symlink_metadata(&remote).await {
                        Ok(_) => Err(VfsError::AlreadyExists {
                            path: path.display(),
                        }),
                        Err(_) => Err(Self::map_sftp_err(
                            russh_sftp::client::error::Error::Status(status),
                            path,
                        )),
                    }
                }
                Err(err) => Err(Self::map_sftp_err(err, path)),
            }
        })
    }

    fn delete(&self, path: &VPath, mode: DeleteMode) -> Result<()> {
        refuse_staging_path(path)?;
        if path.segments().is_empty() {
            return Err(VfsError::InvalidInput {
                message: "cannot delete the provider root".to_owned(),
            });
        }
        let remote = self.remote_path(path)?;
        self.rt.block_on(async {
            let state = self.state.lock().await;
            delete_remote(&state.sftp, path, &remote, mode).await
        })
    }

    fn rename(&self, from: &VPath, to: &VPath, opts: RenameOptions) -> Result<()> {
        refuse_staging_path(from)?;
        refuse_staging_path(to)?;
        if from.segments().is_empty() || to.segments().is_empty() {
            return Err(VfsError::InvalidInput {
                message: "cannot rename the provider root".to_owned(),
            });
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
        let remote_from = self.remote_path(from)?;
        let remote_to = self.remote_path(to)?;
        self.rt.block_on(async {
            let state = self.state.lock().await;

            // Same path: no-op success if source exists.
            if remote_from == remote_to {
                state
                    .sftp
                    .symlink_metadata(&remote_from)
                    .await
                    .map(|_| ())
                    .map_err(|err| Self::map_sftp_err(err, from))?;
                return Ok(());
            }

            let from_attrs = state
                .sftp
                .symlink_metadata(&remote_from)
                .await
                .map_err(|err| Self::map_sftp_err(err, from))?;

            let dest_exists = match state.sftp.symlink_metadata(&remote_to).await {
                Ok(existing) => {
                    if existing.is_dir() || !opts.overwrite || from_attrs.is_dir() {
                        return Err(VfsError::AlreadyExists { path: to.display() });
                    }
                    true
                }
                Err(russh_sftp::client::error::Error::Status(status))
                    if status.status_code == StatusCode::NoSuchFile =>
                {
                    false
                }
                Err(err) => return Err(Self::map_sftp_err(err, to)),
            };

            if let Some(parent) = parent_remote_path(&remote_to) {
                let parent_attrs =
                    state
                        .sftp
                        .symlink_metadata(parent)
                        .await
                        .map_err(|err| match err {
                            russh_sftp::client::error::Error::Status(status)
                                if status.status_code == StatusCode::NoSuchFile =>
                            {
                                VfsError::NotFound {
                                    path: parent.to_owned(),
                                }
                            }
                            other => Self::map_sftp_err(other, to),
                        })?;
                if !parent_attrs.is_dir() {
                    return Err(VfsError::NotADirectory {
                        path: parent.to_owned(),
                    });
                }
            }

            if dest_exists {
                // SFTP rename does not replace; use rename-aside so a failed
                // source→dest move can restore the original destination.
                rename_overwrite_aside(&state.sftp, &remote_from, &remote_to, to).await
            } else {
                state
                    .sftp
                    .rename(&remote_from, &remote_to)
                    .await
                    .map_err(|err| Self::map_sftp_err(err, to))
            }
        })
    }
}

/// Replace an existing file destination without `remove_file` first.
///
/// Moves `remote_to` aside, renames `remote_from` into place, then deletes the
/// aside. If the source rename fails, restores the aside back to `remote_to`
/// so the destination is not left destroyed.
async fn rename_overwrite_aside(
    sftp: &SftpSession,
    remote_from: &str,
    remote_to: &str,
    to: &VPath,
) -> Result<()> {
    let aside = rename_aside_remote_path(remote_to);
    sftp.rename(remote_to, &aside)
        .await
        .map_err(|err| SftpProvider::map_sftp_err(err, to))?;

    match sftp.rename(remote_from, remote_to).await {
        Ok(()) => {
            // Best-effort cleanup; source is already at dest.
            let _ = sftp.remove_file(&aside).await;
            Ok(())
        }
        Err(err) => {
            // Restore original destination before surfacing the failure.
            let _ = sftp.rename(&aside, remote_to).await;
            Err(SftpProvider::map_sftp_err(err, to))
        }
    }
}

/// Sibling temporary path for rename-aside (`.helm-rename-aside.<pid>.<n>`).
fn rename_aside_remote_path(remote_to: &str) -> String {
    let n = RENAME_ASIDE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let name = format!(".helm-rename-aside.{pid}.{n}");
    match parent_remote_path(remote_to) {
        Some("/") | None => format!("/{name}"),
        Some(parent) => format!("{parent}/{name}"),
    }
}

async fn delete_remote(
    sftp: &SftpSession,
    path: &VPath,
    remote: &str,
    mode: DeleteMode,
) -> Result<()> {
    let attrs = sftp
        .symlink_metadata(remote)
        .await
        .map_err(|err| SftpProvider::map_sftp_err(err, path))?;

    if attrs.is_dir() {
        match mode {
            DeleteMode::Single => {
                if dir_has_children(sftp, path, remote).await? {
                    return Err(VfsError::DirectoryNotEmpty {
                        path: path.display(),
                    });
                }
                sftp.remove_dir(remote)
                    .await
                    .map_err(|err| SftpProvider::map_sftp_err(err, path))
            }
            DeleteMode::Recursive => delete_dir_recursive(sftp, path, remote).await,
        }
    } else {
        sftp.remove_file(remote)
            .await
            .map_err(|err| SftpProvider::map_sftp_err(err, path))
    }
}

/// OpenSSH (and [`crate::sftp_fixture::FixtureServer`]) emit these on every
/// readdir. They are not real children — an empty dir still lists `.` / `..`.
fn is_dot_or_dotdot(name: &str) -> bool {
    name == "." || name == ".."
}

#[cfg(test)]
fn listing_has_children<'a>(names: impl IntoIterator<Item = &'a str>) -> bool {
    names.into_iter().any(|name| !is_dot_or_dotdot(name))
}

async fn dir_has_children(sftp: &SftpSession, path: &VPath, remote: &str) -> Result<bool> {
    let entries = sftp
        .read_dir(remote)
        .await
        .map_err(|err| SftpProvider::map_sftp_err(err, path))?;
    // Skip "." / ".." even if a future client stops filtering them (russh-sftp
    // ReadDir already drops dots today; FixtureServer still emits them).
    Ok(entries
        .into_iter()
        .any(|entry| !is_dot_or_dotdot(&entry.file_name())))
}

async fn delete_dir_recursive(sftp: &SftpSession, path: &VPath, remote: &str) -> Result<()> {
    let entries = sftp
        .read_dir(remote)
        .await
        .map_err(|err| SftpProvider::map_sftp_err(err, path))?;
    for entry in entries {
        let name = entry.file_name();
        if is_dot_or_dotdot(&name) {
            continue;
        }
        let child_remote = if remote == "/" {
            format!("/{name}")
        } else {
            format!("{remote}/{name}")
        };
        // Child VPath for typed errors: append segment under `path`.
        let child_display = if path.segments().is_empty() {
            format!("/{name}")
        } else {
            format!("{}/{name}", path.display().trim_end_matches('/'))
        };
        let child_path = VPath::parse(&child_display).map_err(|_| VfsError::Other {
            message: format!("invalid child path {child_display}"),
        })?;
        let child_attrs = entry.metadata();
        if child_attrs.is_dir() {
            Box::pin(delete_dir_recursive(sftp, &child_path, &child_remote)).await?;
        } else {
            sftp.remove_file(&child_remote)
                .await
                .map_err(|err| SftpProvider::map_sftp_err(err, &child_path))?;
        }
    }
    sftp.remove_dir(remote)
        .await
        .map_err(|err| SftpProvider::map_sftp_err(err, path))
}

fn is_descendant(from: &VPath, to: &VPath) -> bool {
    let (from, to) = (from.segments(), to.segments());
    to.len() > from.len() && to[..from.len()] == *from
}

struct SftpReadSource {
    handle: tokio::runtime::Handle,
    file: Mutex<russh_sftp::client::fs::File>,
    path_display: String,
}

impl ReadSource for SftpReadSource {
    fn read_chunk(&mut self, buf: &mut [u8]) -> Result<usize> {
        self.handle.block_on(async {
            let mut file = self.file.lock().await;
            match file.read(buf).await {
                Ok(n) => Ok(n),
                Err(err) => Err(VfsError::Io {
                    message: format!("{}: {err}", self.path_display),
                }),
            }
        })
    }
}

struct SftpWriteSink {
    handle: tokio::runtime::Handle,
    sftp: Arc<SftpSession>,
    file: Mutex<Option<russh_sftp::client::fs::File>>,
    staging_remote: String,
    dest_remote: String,
    path_display: String,
}

impl WriteSink for SftpWriteSink {
    fn write_chunk(&mut self, buf: &[u8]) -> Result<usize> {
        self.handle.block_on(async {
            let mut guard = self.file.lock().await;
            let file = guard.as_mut().ok_or_else(|| VfsError::Other {
                message: format!(
                    "write handle for {} used after it was completed or abandoned",
                    self.path_display
                ),
            })?;
            match file.write(buf).await {
                Ok(n) => Ok(n),
                Err(err) => Err(VfsError::Io {
                    message: format!("{}: {err}", self.path_display),
                }),
            }
        })
    }

    fn finish(&mut self) -> Result<()> {
        self.handle.block_on(async {
            let mut guard = self.file.lock().await;
            let mut file = guard.take().ok_or_else(|| VfsError::Other {
                message: format!("write handle for {} completed twice", self.path_display),
            })?;
            if let Err(err) = file.flush().await {
                let _ = self.sftp.remove_file(&self.staging_remote).await;
                return Err(VfsError::Io {
                    message: format!("flushing {}: {err}", self.path_display),
                });
            }
            if let Err(err) = file.shutdown().await {
                let _ = self.sftp.remove_file(&self.staging_remote).await;
                return Err(VfsError::Io {
                    message: format!("closing {}: {err}", self.path_display),
                });
            }
            drop(guard);

            // Refuse to replace a directory at the destination.
            if let Ok(attrs) = self.sftp.symlink_metadata(&self.dest_remote).await {
                if attrs.is_dir() {
                    let _ = self.sftp.remove_file(&self.staging_remote).await;
                    return Err(VfsError::IsADirectory {
                        path: self.path_display.clone(),
                    });
                }
                // Existing file: rename-aside publish so a failed move can restore.
                let dest_vpath = VPath::parse(&self.path_display).map_err(|_| VfsError::Other {
                    message: format!("invalid destination path {}", self.path_display),
                })?;
                return rename_overwrite_aside(
                    &self.sftp,
                    &self.staging_remote,
                    &self.dest_remote,
                    &dest_vpath,
                )
                .await;
            }

            match self
                .sftp
                .rename(&self.staging_remote, &self.dest_remote)
                .await
            {
                Ok(()) => Ok(()),
                Err(err) => {
                    let _ = self.sftp.remove_file(&self.staging_remote).await;
                    Err(VfsError::Io {
                        message: format!("publishing {}: {err}", self.path_display),
                    })
                }
            }
        })
    }

    fn abandon(&mut self) {
        self.handle.block_on(async {
            if let Some(mut file) = self.file.lock().await.take() {
                let _ = file.shutdown().await;
            }
            let _ = self.sftp.remove_file(&self.staging_remote).await;
        });
    }
}

/// Staging name is not on this provider's surface — same contract as local.
fn refuse_staging_path(path: &VPath) -> Result<()> {
    for segment in path.segments() {
        if is_staging_name(segment.as_os_str()) {
            return Err(VfsError::NotFound {
                path: path.display(),
            });
        }
    }
    Ok(())
}

/// Sibling staging path beside `remote_dest` (`.helm-staging…`).
fn staging_remote_path(remote_dest: &str, tag: Option<&StagingTag>) -> String {
    let name = staging_basename(tag);
    match parent_remote_path(remote_dest) {
        Some("/") | None => format!("/{name}"),
        Some(parent) => format!("{parent}/{name}"),
    }
}

/// Parent directory of an absolute remote SFTP path (`"/a/b"` → `"/a"`).
fn parent_remote_path(remote: &str) -> Option<&str> {
    let trimmed = remote.trim_end_matches('/');
    if trimmed.is_empty() || trimmed == "/" {
        return None;
    }
    match trimmed.rfind('/') {
        Some(0) => Some("/"),
        Some(i) => Some(&trimmed[..i]),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        listing_has_children, parent_remote_path, rename_aside_remote_path, SftpConnectOptions,
    };

    #[test]
    fn listing_with_only_dot_entries_is_empty() {
        // Regression: OpenSSH readdir includes "." / ".." for empty dirs.
        // DeleteMode::Single must treat that as empty (not DirectoryNotEmpty).
        assert!(!listing_has_children([".", ".."]));
        assert!(!listing_has_children(["."]));
        assert!(!listing_has_children([]));
        assert!(listing_has_children([".", "..", "child.txt"]));
        assert!(listing_has_children(["child.txt"]));
    }

    #[test]
    fn connect_options_debug_redacts_password() {
        let opts = SftpConnectOptions {
            host: "127.0.0.1".to_owned(),
            port: 22,
            username: "helm".to_owned(),
            password: "super-secret".to_owned(),
            remote_root: "/".to_owned(),
            insecure_accept_any_host_key: false,
            known_hosts_path: None,
        };
        let rendered = format!("{opts:?}");
        assert!(
            rendered.contains("<redacted>"),
            "Debug must mark password redacted, got {rendered}"
        );
        assert!(
            !rendered.contains("super-secret"),
            "Debug must not leak password, got {rendered}"
        );
    }

    #[test]
    fn parent_remote_path_splits_absolute_paths() {
        assert_eq!(parent_remote_path("/a/b"), Some("/a"));
        assert_eq!(parent_remote_path("/a"), Some("/"));
        assert_eq!(parent_remote_path("/"), None);
    }

    #[test]
    fn rename_aside_path_is_sibling_under_parent() {
        let aside = rename_aside_remote_path("/dir/dst.txt");
        assert!(
            aside.starts_with("/dir/.helm-rename-aside."),
            "aside must sit beside dest under parent, got {aside}"
        );
        let root_aside = rename_aside_remote_path("/dst.txt");
        assert!(
            root_aside.starts_with("/.helm-rename-aside."),
            "root-sibling aside expected, got {root_aside}"
        );
    }
}
