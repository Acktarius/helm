//! [`SftpProvider`]: a browse/read [`VfsProvider`] over SFTP (`russh` / `russh-sftp`).
//!
//! `VfsProvider` is synchronous (ADR-0005). Async russh I/O is driven on a
//! dedicated multi-thread tokio runtime owned by the provider.

use std::ffi::OsStr;
use std::path::PathBuf;
use std::sync::Arc;

use russh::keys::ssh_key::PublicKey;
use russh_sftp::client::SftpSession;
use russh_sftp::protocol::StatusCode;
use tokio::io::AsyncReadExt;
use tokio::sync::Mutex;

use crate::error::{Result, VfsError};
use crate::name::VfsName;
use crate::provider::{
    unsupported, Capabilities, DirEntry, FileType, ListOptions, ListingStream, Metadata,
    ReadHandle, ReadSource, TargetKind, VfsProvider,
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

/// SFTP-backed [`VfsProvider`] supporting `list` / `metadata` / `read`.
///
/// Write-side operations and `watch` report [`VfsError::Unsupported`].
pub struct SftpProvider {
    rt: tokio::runtime::Runtime,
    state: Mutex<SftpState>,
    remote_root: String,
}

struct SftpState {
    /// Kept alive so the SFTP channel's SSH session is not torn down.
    _ssh: russh::client::Handle<HostKeyHandler>,
    sftp: SftpSession,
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

    Ok(SftpState { _ssh: ssh, sftp })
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
            write: false,
            mkdir: false,
            delete: false,
            rename: false,
            watch: false,
            atomic_publish: false,
        }
    }

    fn list(&self, path: &VPath, _opts: ListOptions) -> Result<ListingStream> {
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

    fn write(
        &self,
        path: &VPath,
        opts: crate::provider::WriteOptions,
    ) -> Result<crate::provider::WriteHandle> {
        let _ = (path, opts);
        unsupported("write")
    }

    fn mkdir(&self, path: &VPath) -> Result<()> {
        let _ = path;
        unsupported("mkdir")
    }

    fn delete(&self, path: &VPath, mode: crate::provider::DeleteMode) -> Result<()> {
        let _ = (path, mode);
        unsupported("delete")
    }

    fn rename(&self, from: &VPath, to: &VPath, opts: crate::provider::RenameOptions) -> Result<()> {
        let _ = (from, to, opts);
        unsupported("rename")
    }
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

#[cfg(test)]
mod tests {
    use super::SftpConnectOptions;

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
}
