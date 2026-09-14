//! Shared SFTP connection handle: connect, session access, reconnect-with-backoff.
//!
//! Owned (via `Arc`) by [`crate::SftpProvider`] and mid-transfer read/write sinks.
//! Disconnect classification (`is_reconnectable`) gates transparent offset resume.

use std::future::Future;
use std::path::PathBuf;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use russh::keys::ssh_key::PublicKey;
use russh_sftp::client::SftpSession;
use tokio::sync::{Mutex, MutexGuard};

use crate::error::{Result, VfsError};

/// Connection parameters for [`SftpConnection::connect`] / [`crate::SftpProvider::connect`].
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
    /// When true, learn an **unknown** host key into `known_hosts` (OpenSSH
    /// accept-new). A **changed** key is still refused as [`VfsError::HostKeyMismatch`].
    pub accept_new_host_key: bool,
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
            .field("accept_new_host_key", &self.accept_new_host_key)
            .field("known_hosts_path", &self.known_hosts_path)
            .finish()
    }
}

/// Exponential backoff schedule for [`SftpConnection::reconnect_with_backoff`].
#[derive(Debug, Clone, Copy)]
pub struct SftpReconnectPolicy {
    /// Delay before the second attempt (first attempt is immediate after drop).
    pub initial_delay: Duration,
    /// Cap on delay growth after doubling.
    pub max_delay: Duration,
    /// Maximum connect attempts (including the first immediate try).
    pub max_attempts: u32,
}

impl Default for SftpReconnectPolicy {
    fn default() -> Self {
        Self {
            initial_delay: Duration::from_millis(50),
            max_delay: Duration::from_millis(800),
            max_attempts: 5,
        }
    }
}

/// Live SSH + SFTP session pair. The SSH handle must outlive the SFTP channel.
pub(crate) struct SftpSessionState {
    /// Kept alive so the SFTP channel's SSH session is not torn down.
    pub(crate) _ssh: russh::client::Handle<HostKeyHandler>,
    pub(crate) sftp: Arc<SftpSession>,
}

/// Shared remote-connection handle used by [`crate::SftpProvider`].
pub struct SftpConnection {
    opts: SftpConnectOptions,
    policy: SftpReconnectPolicy,
    rt: tokio::runtime::Runtime,
    state: Mutex<Option<SftpSessionState>>,
}

impl SftpConnection {
    /// Connect, authenticate with a password, and open the SFTP subsystem.
    ///
    /// Spawns a dedicated tokio runtime for all subsequent sync callers.
    pub fn connect(opts: SftpConnectOptions) -> Result<Self> {
        Self::connect_with_policy(opts, SftpReconnectPolicy::default())
    }

    /// Like [`Self::connect`] with an explicit reconnect backoff policy.
    pub fn connect_with_policy(
        opts: SftpConnectOptions,
        policy: SftpReconnectPolicy,
    ) -> Result<Self> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("helm-sftp")
            .build()
            .map_err(|err| VfsError::Other {
                message: format!("failed to create SFTP runtime: {err}"),
            })?;

        let state = rt.block_on(connect_sftp(opts.clone()))?;

        Ok(Self {
            opts,
            policy,
            rt,
            state: Mutex::new(Some(state)),
        })
    }

    /// Tokio runtime owned by this connection (drives sync [`crate::VfsProvider`] calls).
    pub(crate) fn runtime(&self) -> &tokio::runtime::Runtime {
        &self.rt
    }

    /// Lock the live session state for the duration of a provider operation.
    pub(crate) async fn lock(&self) -> Result<MutexGuard<'_, Option<SftpSessionState>>> {
        let guard = self.state.lock().await;
        if guard.is_none() {
            return Err(VfsError::Io {
                message: "SFTP session is not connected".to_owned(),
            });
        }
        Ok(guard)
    }

    /// Borrow the live session from a lock guard (guard must be connected).
    pub(crate) fn session_ref<'a>(
        guard: &'a MutexGuard<'_, Option<SftpSessionState>>,
    ) -> Result<&'a SftpSessionState> {
        match guard.as_ref() {
            Some(state) => Ok(state),
            None => Err(VfsError::Io {
                message: "SFTP session is not connected".to_owned(),
            }),
        }
    }

    /// Run an async closure against a cloned [`SftpSession`] handle.
    ///
    /// The session mutex is released before `f` runs so the closure may await
    /// freely; callers that need exclusive use for a whole op should use
    /// [`Self::lock`] instead.
    pub fn with_session<F, Fut, T>(&self, f: F) -> Result<T>
    where
        F: FnOnce(Arc<SftpSession>) -> Fut,
        Fut: Future<Output = Result<T>>,
    {
        self.rt.block_on(async {
            let sftp = {
                let guard = self.lock().await?;
                Arc::clone(&Self::session_ref(&guard)?.sftp)
            };
            f(sftp).await
        })
    }

    /// Clear the live session without reconnecting.
    ///
    /// After this, [`Self::with_session`] / [`Self::lock`] fail until
    /// [`Self::reconnect_with_backoff`] restores a session. Test helper so
    /// reconnect coverage can fail closed on a no-op reconnect.
    pub fn drop_session_for_test(&self) {
        self.rt.block_on(async {
            let mut state = self.state.lock().await;
            let _ = state.take();
        });
    }

    /// Build a connection handle with no live session (inject failing reconnect).
    ///
    /// Used to prove [`Self::reconnect_with_backoff`] exhausts the schedule and
    /// surfaces a typed failure when the endpoint is unreachable — without
    /// requiring a successful first connect.
    pub fn disconnected_for_test(
        opts: SftpConnectOptions,
        policy: SftpReconnectPolicy,
    ) -> Result<Self> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("helm-sftp")
            .build()
            .map_err(|err| VfsError::Other {
                message: format!("failed to create SFTP runtime: {err}"),
            })?;

        Ok(Self {
            opts,
            policy,
            rt,
            state: Mutex::new(None),
        })
    }

    /// Drop the current session and re-TCP + SSH + auth + SFTP with backoff.
    ///
    /// Re-authenticates with the same [`SftpConnectOptions`] used at connect.
    /// Exhausting the schedule surfaces the last connect failure.
    pub fn reconnect_with_backoff(&self) -> Result<()> {
        self.rt.block_on(self.reconnect_with_backoff_async())
    }

    /// Run a sync provider op; on reconnectable failure, reconnect and retry once.
    ///
    /// Ordinary remote outcomes (`NotFound`, permission, …) propagate without
    /// reconnect. Used by [`crate::SftpProvider`] metadata/list/open paths so a
    /// killed TCP session still recovers without a fresh `connect`.
    pub(crate) fn run_with_reconnect<F, T>(&self, mut op: F) -> Result<T>
    where
        F: FnMut() -> Result<T>,
    {
        match op() {
            Ok(v) => Ok(v),
            Err(err) if is_reconnectable(&err) => {
                self.reconnect_with_backoff()?;
                op()
            }
            Err(err) => Err(err),
        }
    }

    async fn reconnect_with_backoff_async(&self) -> Result<()> {
        // Drop the live session before attempting a fresh connect.
        {
            let mut state = self.state.lock().await;
            let _ = state.take();
        }
        let mut delay = self.policy.initial_delay;
        let mut last_err: Option<VfsError> = None;
        let attempts = self.policy.max_attempts.max(1);

        for attempt in 0..attempts {
            if attempt > 0 {
                tokio::time::sleep(delay).await;
                delay = delay.saturating_mul(2).min(self.policy.max_delay);
            }

            match connect_sftp(self.opts.clone()).await {
                Ok(new_state) => {
                    let mut state = self.state.lock().await;
                    *state = Some(new_state);
                    return Ok(());
                }
                Err(err) => {
                    last_err = Some(err);
                }
            }
        }

        Err(last_err.unwrap_or_else(|| VfsError::Io {
            message: "SFTP reconnect exhausted backoff with no error detail".to_owned(),
        }))
    }
}

/// SSH client handler that verifies (or optionally learns) the server host key.
pub(crate) struct HostKeyHandler {
    host: String,
    port: u16,
    insecure_accept_any: bool,
    accept_new: bool,
    known_hosts_path: Option<PathBuf>,
    /// Filled when verification refuses so [`map_ssh_connect_err`] can type the failure.
    refusal: Arc<StdMutex<Option<HostKeyRefusal>>>,
}

#[derive(Debug, Clone)]
enum HostKeyRefusal {
    Untrusted {
        algorithm: String,
        fingerprint: String,
    },
    Mismatch {
        algorithm: String,
        fingerprint: String,
    },
}

/// OpenSSH key-type name of the presented key (`ssh-ed25519`, `ssh-rsa`, …), so
/// a trust prompt can show what the administrator should compare, not just a hash.
fn host_key_algorithm(key: &PublicKey) -> String {
    key.algorithm().as_str().to_owned()
}

fn host_key_fingerprint(key: &PublicKey) -> String {
    key.fingerprint(russh::keys::ssh_key::HashAlg::Sha256)
        .to_string()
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

        let algorithm = host_key_algorithm(server_public_key);
        let fingerprint = host_key_fingerprint(server_public_key);
        let verified = match &self.known_hosts_path {
            Some(path) => {
                russh::keys::check_known_hosts_path(&self.host, self.port, server_public_key, path)
            }
            None => russh::keys::check_known_hosts(&self.host, self.port, server_public_key),
        };

        match verified {
            Ok(true) => Ok(true),
            Ok(false) => {
                if self.accept_new {
                    let learn = match &self.known_hosts_path {
                        Some(path) => russh::keys::known_hosts::learn_known_hosts_path(
                            &self.host,
                            self.port,
                            server_public_key,
                            path,
                        ),
                        None => russh::keys::known_hosts::learn_known_hosts(
                            &self.host,
                            self.port,
                            server_public_key,
                        ),
                    };
                    match learn {
                        Ok(()) => Ok(true),
                        Err(_) => {
                            let mut guard = self.refusal.lock().unwrap_or_else(|e| e.into_inner());
                            *guard = Some(HostKeyRefusal::Untrusted {
                                algorithm,
                                fingerprint,
                            });
                            Ok(false)
                        }
                    }
                } else {
                    let mut guard = self.refusal.lock().unwrap_or_else(|e| e.into_inner());
                    *guard = Some(HostKeyRefusal::Untrusted {
                        algorithm,
                        fingerprint,
                    });
                    Ok(false)
                }
            }
            Err(russh::keys::Error::KeyChanged { .. }) => {
                let mut guard = self.refusal.lock().unwrap_or_else(|e| e.into_inner());
                *guard = Some(HostKeyRefusal::Mismatch {
                    algorithm,
                    fingerprint,
                });
                Ok(false)
            }
            Err(_) => {
                let mut guard = self.refusal.lock().unwrap_or_else(|e| e.into_inner());
                *guard = Some(HostKeyRefusal::Untrusted {
                    algorithm,
                    fingerprint,
                });
                Ok(false)
            }
        }
    }
}

async fn connect_sftp(opts: SftpConnectOptions) -> Result<SftpSessionState> {
    let host = opts.host.clone();
    let port = opts.port;
    let refusal = Arc::new(StdMutex::new(None));
    let handler = HostKeyHandler {
        host: host.clone(),
        port,
        insecure_accept_any: opts.insecure_accept_any_host_key,
        accept_new: opts.accept_new_host_key,
        known_hosts_path: opts.known_hosts_path.clone(),
        refusal: Arc::clone(&refusal),
    };
    let config = Arc::new(russh::client::Config::default());
    let mut ssh = russh::client::connect(config, (opts.host.as_str(), opts.port), handler)
        .await
        .map_err(|err| {
            let taken = refusal.lock().unwrap_or_else(|e| e.into_inner()).take();
            map_ssh_connect_err(err, &host, port, taken)
        })?;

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

    Ok(SftpSessionState {
        _ssh: ssh,
        sftp: Arc::new(sftp),
    })
}

fn map_ssh_connect_err(
    err: russh::Error,
    host: &str,
    port: u16,
    refusal: Option<HostKeyRefusal>,
) -> VfsError {
    match (err, refusal) {
        (
            russh::Error::UnknownKey,
            Some(HostKeyRefusal::Mismatch {
                algorithm,
                fingerprint,
            }),
        ) => VfsError::HostKeyMismatch {
            host: host.to_owned(),
            port,
            algorithm,
            fingerprint,
        },
        (
            russh::Error::UnknownKey,
            Some(HostKeyRefusal::Untrusted {
                algorithm,
                fingerprint,
            }),
        ) => VfsError::HostKeyUntrusted {
            host: host.to_owned(),
            port,
            algorithm,
            fingerprint,
        },
        (russh::Error::UnknownKey, None) => VfsError::HostKeyUntrusted {
            host: host.to_owned(),
            port,
            algorithm: String::new(),
            fingerprint: String::new(),
        },
        (other, _) => VfsError::Other {
            message: format!("SFTP TCP/SSH connect failed: {other}"),
        },
    }
}

/// Whether `err` is a transport/session disconnect that warrants reconnect.
///
/// Ordinary remote outcomes (`NotFound`, permission denied, SFTP status codes,
/// auth rejection, host-key refusal) return false so callers surface them
/// without reconnect storms. Message shapes match [`crate::SftpProvider`]
/// mapping and measured post-disconnect chunk I/O (`{path}: Timeout` from
/// russh-sftp request timeout / our chunk I/O bound).
pub(crate) fn is_reconnectable(err: &VfsError) -> bool {
    match err {
        VfsError::Io { message } => is_reconnectable_io_message(message),
        // Auth, host-key, NotFound, AlreadyExists, … never trigger reconnect.
        _ => false,
    }
}

fn is_reconnectable_io_message(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();

    // Mapped remote status / permission — not a transport death.
    if lower.contains("permission denied") {
        return false;
    }
    // `map_sftp_err` status branch: "{path}: SFTP {code}: {msg}"
    if lower.contains(": sftp ") {
        return false;
    }

    const MARKERS: &[&str] = &[
        "i/o:",
        "broken pipe",
        "connection reset",
        "connection aborted",
        "unexpected end of file",
        "unexpected eof",
        "not connected",
        "session closed",
        "channel closed",
        "disconnected",
        "timeout",
        "senderror",
        "recverror",
    ];
    MARKERS.iter().any(|marker| lower.contains(marker))
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, SocketAddr, TcpListener};
    use std::time::Duration;

    use super::{is_reconnectable, SftpConnectOptions, SftpConnection, SftpReconnectPolicy};
    use crate::VfsError;

    #[test]
    fn connect_options_debug_redacts_password() {
        let opts = SftpConnectOptions {
            host: "127.0.0.1".to_owned(),
            port: 22,
            username: "helm".to_owned(),
            password: "super-secret".to_owned(),
            remote_root: "/".to_owned(),
            insecure_accept_any_host_key: false,
            accept_new_host_key: false,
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

    /// Table-driven classification: transport/session-closed → reconnectable;
    /// NotFound / permission / ordinary SFTP status / auth rejection → not.
    ///
    /// Message shapes mirror `SftpProvider::map_sftp_err` and connect mapping so
    /// the guard matches real production errors, not invented strings.
    #[test]
    fn is_reconnectable_classifies_disconnect_vs_ordinary_errors() {
        let cases: &[(&str, VfsError, bool)] = &[
            (
                "connection reset (russh-sftp IO)",
                VfsError::Io {
                    message: "/file.bin: I/O: Connection reset by peer".to_owned(),
                },
                true,
            ),
            (
                "broken pipe",
                VfsError::Io {
                    message: "/file.bin: I/O: Broken pipe".to_owned(),
                },
                true,
            ),
            (
                "unexpected eof",
                VfsError::Io {
                    message: "/file.bin: I/O: unexpected end of file".to_owned(),
                },
                true,
            ),
            (
                "session cleared locally",
                VfsError::Io {
                    message: "SFTP session is not connected".to_owned(),
                },
                true,
            ),
            (
                "channel recv after peer close",
                VfsError::Io {
                    message: "/file.bin: RecvError: channel closed".to_owned(),
                },
                true,
            ),
            (
                "not found",
                VfsError::NotFound {
                    path: "/missing.txt".to_owned(),
                },
                false,
            ),
            (
                "permission denied status",
                VfsError::Io {
                    message: "/secret.txt: permission denied".to_owned(),
                },
                false,
            ),
            (
                "ordinary SFTP Failure status",
                VfsError::Io {
                    message: "/file.bin: SFTP Failure: failure".to_owned(),
                },
                false,
            ),
            (
                "auth rejection",
                VfsError::Other {
                    message: "SFTP authentication rejected".to_owned(),
                },
                false,
            ),
            (
                "auth protocol failure",
                VfsError::Other {
                    message: "SFTP authentication failed: protocol error".to_owned(),
                },
                false,
            ),
            (
                "host key untrusted",
                VfsError::HostKeyUntrusted {
                    host: "127.0.0.1".to_owned(),
                    port: 22,
                    algorithm: "ssh-ed25519".to_owned(),
                    fingerprint: "SHA256:test".to_owned(),
                },
                false,
            ),
        ];

        for (label, err, want) in cases {
            assert_eq!(is_reconnectable(err), *want, "case `{label}`: err={err:?}");
        }
    }

    /// Exhausting reconnect backoff against a closed port must fail closed with
    /// a typed connect failure (not hang / not Ok).
    #[test]
    fn reconnect_with_backoff_exhausted_against_closed_port_fails_closed() {
        let dead = {
            let listener =
                TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0))).expect("bind");
            listener.local_addr().expect("addr")
        }; // listener dropped → nothing accepts on this port

        let policy = SftpReconnectPolicy {
            initial_delay: Duration::from_millis(1),
            max_delay: Duration::from_millis(1),
            max_attempts: 1,
        };
        let conn = SftpConnection::disconnected_for_test(
            SftpConnectOptions {
                host: dead.ip().to_string(),
                port: dead.port(),
                username: "helm".to_owned(),
                password: "unused".to_owned(),
                remote_root: "/".to_owned(),
                insecure_accept_any_host_key: true,
                accept_new_host_key: false,
                known_hosts_path: None,
            },
            policy,
        )
        .expect("build disconnected handle");

        let err = conn
            .reconnect_with_backoff()
            .expect_err("reconnect to closed port must fail after exhausting attempts");
        assert!(
            matches!(
                err,
                VfsError::Other { .. }
                    | VfsError::Io { .. }
                    | VfsError::HostKeyUntrusted { .. }
                    | VfsError::HostKeyMismatch { .. }
            ),
            "exhausted backoff must surface typed failure, got {err:?}"
        );
    }
}
