//! Shared SFTP connection handle: connect, session access, reconnect-with-backoff.
//!
//! Owned (via `Arc`) by [`crate::SftpProvider`] and mid-transfer read/write sinks.
//! Disconnect classification (`is_reconnectable`) gates transparent offset resume.

use std::future::Future;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};

use russh::keys::ssh_key::PublicKey;
use russh_sftp::client::SftpSession;
use tokio::sync::{Mutex, MutexGuard, Notify};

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

/// Identity of one shared reconnect-with-backoff attempt, scoped to the
/// [`SftpConnection`] that minted it.
///
/// A distinct type from `helm_core::workspace::connection_attempts`' caller-
/// named `u64` connect-attempt ids on purpose (KF7, `workspace-network-
/// connections`): that subsystem admits the *initial* connect before a
/// mount exists; this one instruments reconnect on an *already-mounted*
/// [`crate::SftpProvider`]. They are different Rust types minted from
/// different counters in different crates, so a caller cannot compare or
/// alias one against the other even by accident — the collision KF7 found
/// is structurally impossible here rather than merely avoided by
/// convention.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RetryAttemptId(u64);

impl RetryAttemptId {
    /// The raw counter value, for display/logging only — never compare this
    /// against another provider's attempt ids (see the type's own doc).
    pub fn get(self) -> u64 {
        self.0
    }

    /// Rebuild an id from the raw value carried across the
    /// [`crate::provider::VfsProvider::stop_recovery_attempt`] boundary,
    /// which is provider-agnostic and so cannot name this type. `pub(crate)`
    /// — only [`crate::SftpProvider`] reconstructs one, from a value that
    /// itself only ever came from [`RetryObservation::attempt_id`].
    pub(crate) fn from_raw(id: u64) -> Self {
        Self(id)
    }
}

/// Where a live retry attempt is right now — a typed enum, never text parsed
/// from a log line, so a caller can render "reconnecting" vs "waiting to
/// retry" without interpreting a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryStage {
    /// A connect attempt is in flight right now.
    Connecting,
    /// Between attempts, sleeping out the backoff delay.
    Backoff,
}

/// A bounded, read-only snapshot of the connection's current retry.
///
/// Reading this can never start, extend or cancel anything (`frontend-api`
/// spec: "a bounded snapshot provides its current generation and outcome
/// without launching another retry") — see [`SftpConnection::observe_retry`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryObservation {
    pub attempt_id: RetryAttemptId,
    /// Mints alongside `attempt_id` today (both come from the same
    /// per-connection counter) — kept as its own field because the
    /// `remote-connect` spec names generation and attempt id as separate
    /// facts, and a caller that compares generations to detect a stale
    /// snapshot should not depend on them being numerically fused forever.
    pub generation: u64,
    pub stage: RetryStage,
    /// `None` while [`RetryStage::Connecting`] (nothing scheduled — a
    /// connect is already in flight); `Some` while [`RetryStage::Backoff`].
    pub next_retry_in: Option<Duration>,
}

/// How one retry attempt settled, for every waiter that was joined to it.
///
/// Every waiter gets exactly one of these — never a bare `Result` a stale
/// generation could stitch onto a newer state (`remote-connect` spec: "a
/// stale generation cannot publish success or navigation").
#[derive(Debug, Clone)]
pub(crate) enum RetryOutcome {
    Reconnected,
    Exhausted(VfsError),
    Stopped,
}

fn outcome_to_result(outcome: RetryOutcome) -> Result<()> {
    match outcome {
        RetryOutcome::Reconnected => Ok(()),
        RetryOutcome::Exhausted(err) => Err(err),
        RetryOutcome::Stopped => Err(VfsError::Io {
            message: "SFTP retry attempt was stopped".to_owned(),
        }),
    }
}

/// One shared, in-flight (or just-settled) retry — the single owner of
/// retry scheduling a connection ever has at once (`remote-connect` spec:
/// "the existing handle SHALL remain the sole owner of retry scheduling").
///
/// A second caller that finds this already set joins it (subscribes to
/// `outcome`) instead of starting its own backoff loop and tearing down the
/// session state a second time — the "two competing retries" reading task
/// 3.3's brief flagged as `assumed — verify`.
struct RetryState {
    attempt_id: RetryAttemptId,
    generation: u64,
    stage: StdMutex<RetryStage>,
    next_retry_at: StdMutex<Option<Instant>>,
    /// Set by [`SftpConnection::stop_retry`]; checked between attempts and
    /// right after a connect resolves, so a connect that completes after
    /// Stop is discarded rather than published (task 3.4: "a connect that
    /// completes after Stop must not revive anything").
    stop_requested: AtomicBool,
    /// Wakes a waiting backoff sleep immediately on Stop, instead of leaving
    /// it to finish its delay before noticing.
    stop_notify: Notify,
    outcome: tokio::sync::watch::Sender<Option<RetryOutcome>>,
}

/// Fail-closed safety net for the owner branch of
/// [`SftpConnection::reconnect_with_backoff_async`] (group-3 review fix 4).
///
/// If `run_retry_loop` itself unwinds, the owner's normal settle (send the
/// outcome, then clear the shared slot) never runs — `self.retry` would
/// keep the `Arc<RetryState>`, and with it the `watch::Sender` inside it,
/// alive forever with nothing left to ever send. Every later caller
/// joining that attempt would then block in `rx.changed()` with no
/// timeout, forever. Armed for the lifetime of the owner's attempt, this
/// guard settles it on drop instead — unless [`Self::disarm`] already ran,
/// which is the ordinary, non-unwinding path.
struct RetrySettleGuard<'a> {
    conn: &'a SftpConnection,
    state: Arc<RetryState>,
    armed: bool,
}

impl<'a> RetrySettleGuard<'a> {
    fn new(conn: &'a SftpConnection, state: Arc<RetryState>) -> Self {
        Self {
            conn,
            state,
            armed: true,
        }
    }

    /// Disarm after the normal settle (send-then-clear) already ran.
    fn disarm(mut self) {
        self.armed = false;
    }
}

impl Drop for RetrySettleGuard<'_> {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        // Same fact an ordinary Exhausted/Stopped settle would record: this
        // provider's session is genuinely gone, not merely mid-retry.
        self.conn.lost_provider.store(true, Ordering::SeqCst);
        // Send before clearing, and `send_replace` (not `send`) — same
        // reasoning as the ordinary settle path just above: a caller that
        // subscribes for the first time in the window this drop is running
        // must still observe the failure, not a stale `None` a
        // receiver-gated `send` would silently drop.
        self.state
            .outcome
            .send_replace(Some(RetryOutcome::Exhausted(VfsError::Io {
                message: "SFTP retry attempt panicked before settling".to_owned(),
            })));
        let mut retry = self
            .conn
            .retry
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        if retry
            .as_ref()
            .is_some_and(|current| Arc::ptr_eq(current, &self.state))
        {
            *retry = None;
        }
    }
}

/// Test-only hook state, carried **per connection** rather than as crate
/// globals (group-3 review follow-up to fixes 3/4): a test used to flip a
/// shared `static` that `connect_sftp` read regardless of which
/// `SftpConnection` was dialing, so one test's delay or simulated panic
/// could fire inside an unrelated, concurrently-running test's real
/// connect — reproduced live as a spurious panic inside
/// `stop_retry_settles_every_shared_waiter_with_typed_stopped_outcome`
/// under a parallel `cargo test` run, with a serializing lock across only
/// the hook-arming tests unable to close it (that test arms no hook at
/// all). Scoping these to the instance a test itself constructs makes the
/// race structurally impossible instead of narrowing its window, and
/// closes Minor 9 (`TEST_CONNECT_DELAY_MS` shared by parallel unit tests)
/// as the same defect class in the same file.
#[cfg(test)]
#[derive(Debug, Default)]
struct TestHooks {
    /// Artificial delay before a reconnect's dial — lets a test hold a
    /// connect "in flight" for a controlled window, to prove a decision
    /// (e.g. Stop) made during that window is honoured rather than raced.
    connect_delay_ms: AtomicU64,
    /// Panics instead of dialing when true. Used to prove the owner branch
    /// of `reconnect_with_backoff_async` settles its waiters even when the
    /// retry loop itself unwinds (group-3 review fix 4) — nothing on the
    /// real path panics today; this is a simulated crash site, not a
    /// reproduction of one.
    panic_on_connect: AtomicBool,
    /// Artificial pause inside the owner branch of
    /// `reconnect_with_backoff_async`, between its two settle-bookkeeping
    /// steps (sending the outcome and clearing the shared retry slot) —
    /// holds that window open long enough for a second caller to race into
    /// it deterministically (group-3 review fix 3).
    settle_pause_ms: AtomicU64,
    /// `true` for exactly the duration of the pause above, so a test can
    /// wait for the window to open instead of guessing a sleep.
    settle_pause_active: AtomicBool,
}

/// Shared remote-connection handle used by [`crate::SftpProvider`].
pub struct SftpConnection {
    opts: SftpConnectOptions,
    policy: SftpReconnectPolicy,
    rt: tokio::runtime::Runtime,
    state: Mutex<Option<SftpSessionState>>,
    /// The one live (or just-settled, until cleared) retry, if any. `Some`
    /// exactly while a retry is in flight; cleared back to `None` the
    /// instant it settles so the next disconnect starts a fresh attempt.
    retry: StdMutex<Option<Arc<RetryState>>>,
    next_attempt_id: AtomicU64,
    /// True from the moment a retry attempt settles Exhausted or Stopped
    /// until the next attempt Reconnects — the authoritative "this
    /// provider's session is genuinely gone" fact the remote-recovery
    /// deferral (task 3.4/1.2) reads to drive a live remote tab to
    /// Unavailable with stale context. Never set by an ordinary status
    /// error (those never start a retry at all).
    lost_provider: AtomicBool,
    /// See [`TestHooks`]. Absent (zero-cost) outside a test build.
    #[cfg(test)]
    test_hooks: TestHooks,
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
            retry: StdMutex::new(None),
            next_attempt_id: AtomicU64::new(0),
            lost_provider: AtomicBool::new(false),
            #[cfg(test)]
            test_hooks: TestHooks::default(),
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
            retry: StdMutex::new(None),
            next_attempt_id: AtomicU64::new(0),
            lost_provider: AtomicBool::new(false),
            #[cfg(test)]
            test_hooks: TestHooks::default(),
        })
    }

    /// Drop the current session and re-TCP + SSH + auth + SFTP with backoff.
    ///
    /// Re-authenticates with the same [`SftpConnectOptions`] used at connect.
    /// Exhausting the schedule surfaces the last connect failure.
    ///
    /// This handle is the **sole** owner of retry scheduling (`remote-connect`
    /// spec). A caller that finds a retry already in flight joins it instead
    /// of starting a second backoff loop that would tear down the session a
    /// second time — see [`RetryState`]'s own doc comment.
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

    /// Bounded, read-only snapshot of the current retry — `None` when
    /// nothing is retrying. Never starts, extends or cancels anything
    /// (`frontend-api` spec, "Reconnect observer resynchronizes").
    pub fn observe_retry(&self) -> Option<RetryObservation> {
        let retry = self.retry.lock().unwrap_or_else(|err| err.into_inner());
        retry.as_ref().map(|state| {
            let stage = *state.stage.lock().unwrap_or_else(|err| err.into_inner());
            let next_retry_at = *state
                .next_retry_at
                .lock()
                .unwrap_or_else(|err| err.into_inner());
            RetryObservation {
                attempt_id: state.attempt_id,
                generation: state.generation,
                stage,
                next_retry_in: next_retry_at.map(|at| at.saturating_duration_since(Instant::now())),
            }
        })
    }

    /// Stop the retry identified by `attempt_id`, if it is still the live
    /// attempt. No subsequent scheduled retry starts for it, and every
    /// waiter joined to it (including this call's own, if it is one)
    /// settles with [`RetryOutcome::Stopped`] (task 3.4, `remote-connect`
    /// spec: "Stop a shared retry").
    ///
    /// A stale or unknown attempt id (already settled, already stopped, or
    /// never minted) is a no-op returning `false` — it cannot reach back and
    /// stop a *newer* attempt.
    pub fn stop_retry(&self, attempt_id: RetryAttemptId) -> bool {
        let retry = self.retry.lock().unwrap_or_else(|err| err.into_inner());
        match retry.as_ref() {
            Some(state) if state.attempt_id == attempt_id => {
                state.stop_requested.store(true, Ordering::SeqCst);
                state.stop_notify.notify_waiters();
                true
            }
            _ => false,
        }
    }

    /// True from the moment a retry attempt settles Exhausted or Stopped
    /// until the next attempt Reconnects — see [`Self::lost_provider`]'s doc
    /// comment. Consumed by `helm-core`'s workspace to drive a live remote
    /// tab on this provider's mount to Unavailable with stale context.
    pub fn lost_provider_signal(&self) -> bool {
        self.lost_provider.load(Ordering::SeqCst)
    }

    async fn reconnect_with_backoff_async(&self) -> Result<()> {
        let (state, owner) = {
            let mut retry = self.retry.lock().unwrap_or_else(|err| err.into_inner());
            match retry.as_ref() {
                Some(existing) => (Arc::clone(existing), false),
                None => {
                    let minted = self.next_attempt_id.fetch_add(1, Ordering::SeqCst) + 1;
                    let (tx, _rx) = tokio::sync::watch::channel(None);
                    let fresh = Arc::new(RetryState {
                        attempt_id: RetryAttemptId(minted),
                        generation: minted,
                        stage: StdMutex::new(RetryStage::Connecting),
                        next_retry_at: StdMutex::new(None),
                        stop_requested: AtomicBool::new(false),
                        stop_notify: Notify::new(),
                        outcome: tx,
                    });
                    *retry = Some(Arc::clone(&fresh));
                    (fresh, true)
                }
            }
        };

        if owner {
            // Fail-closed if `run_retry_loop` itself unwinds (group-3
            // review fix 4): without this, an unwind would skip the settle
            // below entirely, leaving `self.retry` holding the
            // `Arc<RetryState>` (and its `watch::Sender`) alive with
            // nothing ever sending — every later caller would join that
            // dead attempt and block forever in `rx.changed()`. Disarmed
            // once the normal settle below has run.
            let guard = RetrySettleGuard::new(self, Arc::clone(&state));
            let outcome = self.run_retry_loop(&state).await;
            // Send before clearing the shared slot (group-3 review fix 3):
            // a caller arriving between a clear and a later send would
            // otherwise see `None` and mint a fresh attempt of its own,
            // whose `run_retry_loop` immediately takes (and tears down)
            // the session this attempt just installed — surfacing to the
            // first attempt's own waiters as a transient error against a
            // session that was fine a moment ago. Every waiter subscribed
            // before this send observes it directly; one that subscribes
            // afterwards reads it back from the channel's retained last
            // value instead of hanging — and, with the slot still
            // occupied until the next statement, a caller in this exact
            // window now joins the same attempt rather than minting a new
            // one. `send_replace` (not `send`) matters here specifically:
            // `Sender::send` is a documented no-op when there are currently
            // zero receivers (tokio watch's `send` returns early without
            // updating the stored value at all in that case), and the
            // whole point of sending before clearing is to cover a caller
            // that subscribes for the FIRST time in this exact window —
            // `send` would silently drop that value and leave a fresh
            // subscriber's `rx.changed()` waiting forever.
            state.outcome.send_replace(Some(outcome.clone()));
            #[cfg(test)]
            {
                let ms = self.test_hooks.settle_pause_ms.load(Ordering::SeqCst);
                if ms > 0 {
                    self.test_hooks
                        .settle_pause_active
                        .store(true, Ordering::SeqCst);
                    tokio::time::sleep(Duration::from_millis(ms)).await;
                    self.test_hooks
                        .settle_pause_active
                        .store(false, Ordering::SeqCst);
                }
            }
            {
                let mut retry = self.retry.lock().unwrap_or_else(|err| err.into_inner());
                if retry
                    .as_ref()
                    .is_some_and(|current| Arc::ptr_eq(current, &state))
                {
                    *retry = None;
                }
            }
            guard.disarm();
            outcome_to_result(outcome)
        } else {
            let mut rx = state.outcome.subscribe();
            loop {
                if let Some(outcome) = rx.borrow().clone() {
                    return outcome_to_result(outcome);
                }
                if rx.changed().await.is_err() {
                    return Err(VfsError::Io {
                        message: "SFTP retry coordinator closed without a result".to_owned(),
                    });
                }
            }
        }
    }

    /// Own the backoff loop for `state` until it settles. Drops the live
    /// session first, then connects with the configured schedule, checking
    /// [`RetryState::stop_requested`] before every sleep, before every
    /// connect and right after a connect resolves — so Stop lands promptly
    /// (interrupts a sleep via [`RetryState::stop_notify`]) and a connect
    /// that only finishes after Stop is discarded, never published.
    async fn run_retry_loop(&self, state: &Arc<RetryState>) -> RetryOutcome {
        {
            let mut live = self.state.lock().await;
            let _ = live.take();
        }

        let mut delay = self.policy.initial_delay;
        let mut last_err: Option<VfsError> = None;
        let attempts = self.policy.max_attempts.max(1);

        for attempt in 0..attempts {
            if state.stop_requested.load(Ordering::SeqCst) {
                return self.settle_stopped();
            }
            if attempt > 0 {
                *state.stage.lock().unwrap_or_else(|err| err.into_inner()) = RetryStage::Backoff;
                *state
                    .next_retry_at
                    .lock()
                    .unwrap_or_else(|err| err.into_inner()) = Some(Instant::now() + delay);
                let stopped = tokio::select! {
                    () = tokio::time::sleep(delay) => false,
                    () = state.stop_notify.notified() => true,
                };
                if stopped || state.stop_requested.load(Ordering::SeqCst) {
                    return self.settle_stopped();
                }
                delay = delay.saturating_mul(2).min(self.policy.max_delay);
            }
            *state
                .next_retry_at
                .lock()
                .unwrap_or_else(|err| err.into_inner()) = None;
            *state.stage.lock().unwrap_or_else(|err| err.into_inner()) = RetryStage::Connecting;

            // Test-only hooks, scoped to THIS connection (group-3 review
            // follow-up): applied here, right before the dial, rather than
            // inside `connect_sftp` itself, because only this call site
            // has `self` to read them from — `connect_sftp`'s other call
            // site (`Self::connect_with_policy`'s initial dial) runs
            // before any `SftpConnection` exists to carry them, and no
            // test needs a hook on that dial.
            #[cfg(test)]
            {
                let ms = self.test_hooks.connect_delay_ms.load(Ordering::SeqCst);
                if ms > 0 {
                    tokio::time::sleep(Duration::from_millis(ms)).await;
                }
                if self.test_hooks.panic_on_connect.load(Ordering::SeqCst) {
                    panic!(
                        "TEST_PANIC_ON_CONNECT: simulated connect panic for the fail-closed retry test"
                    );
                }
            }

            match connect_sftp(self.opts.clone()).await {
                Ok(new_state) => {
                    if state.stop_requested.load(Ordering::SeqCst) {
                        // Stop landed while the connect was in flight: the
                        // session this just opened is discarded, never
                        // installed — task 3.4: "a connect that completes
                        // after Stop must not revive anything". Settling
                        // through `settle_stopped()` (not a bare
                        // `RetryOutcome::Stopped`) matters here just like
                        // every other Stop path: it is what sets
                        // `lost_provider`, the signal
                        // `settle_lost_provider_tab` reads to convert this
                        // mount's tabs (group-3 review fix 2).
                        return self.settle_stopped();
                    }
                    let mut live = self.state.lock().await;
                    *live = Some(new_state);
                    self.lost_provider.store(false, Ordering::SeqCst);
                    return RetryOutcome::Reconnected;
                }
                Err(err) => last_err = Some(err),
            }
        }

        let err = last_err.unwrap_or_else(|| VfsError::Io {
            message: "SFTP reconnect exhausted backoff with no error detail".to_owned(),
        });
        self.lost_provider.store(true, Ordering::SeqCst);
        RetryOutcome::Exhausted(err)
    }

    fn settle_stopped(&self) -> RetryOutcome {
        self.lost_provider.store(true, Ordering::SeqCst);
        RetryOutcome::Stopped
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

    use std::sync::atomic::Ordering;
    use std::sync::Arc;
    use std::thread;

    use super::{
        is_reconnectable, RetryStage, SftpConnectOptions, SftpConnection, SftpReconnectPolicy,
    };
    use crate::VfsError;

    /// A bound-to-nothing port: connects always fail, deterministically and
    /// without any real network dependency (same trick
    /// `reconnect_with_backoff_exhausted_against_closed_port_fails_closed`
    /// already uses).
    fn dead_port_opts() -> SftpConnectOptions {
        let dead = {
            let listener =
                TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0))).expect("bind");
            listener.local_addr().expect("addr")
        }; // listener dropped → nothing accepts on this port
        SftpConnectOptions {
            host: dead.ip().to_string(),
            port: dead.port(),
            username: "helm".to_owned(),
            password: "unused".to_owned(),
            remote_root: "/".to_owned(),
            insecure_accept_any_host_key: true,
            accept_new_host_key: false,
            known_hosts_path: None,
        }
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

    /// Task 3.3: an idle connection has nothing to observe, and reading that
    /// fact must never itself start a retry — `observe_retry` is read-only.
    /// Once a retry is in flight, the observation is bounded (attempt id,
    /// generation, stage, next retry).
    #[test]
    fn observe_retry_is_none_when_idle_and_bounded_once_a_retry_starts() {
        let policy = SftpReconnectPolicy {
            initial_delay: Duration::from_millis(150),
            max_delay: Duration::from_millis(150),
            max_attempts: 2,
        };
        let conn = Arc::new(
            SftpConnection::disconnected_for_test(dead_port_opts(), policy)
                .expect("build disconnected handle"),
        );

        assert!(
            conn.observe_retry().is_none(),
            "an idle connection (no reconnect ever called) must report no retry"
        );
        // Reading twice must not itself mint an attempt.
        assert!(conn.observe_retry().is_none());
        assert_eq!(
            conn.next_attempt_id.load(Ordering::SeqCst),
            0,
            "merely observing must never mint an attempt id"
        );

        let worker = Arc::clone(&conn);
        let handle = thread::spawn(move || worker.reconnect_with_backoff());

        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let obs = loop {
            if let Some(obs) = conn.observe_retry() {
                break obs;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "retry observation never appeared"
            );
            thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(
            obs.attempt_id.get(),
            1,
            "first attempt on a fresh connection is id 1"
        );
        assert_eq!(obs.generation, 1, "generation mints alongside the attempt");

        let _ = handle.join().expect("worker thread must not panic");
    }

    /// Task 3.3 — the `assumed — verify` reading in the brief: every caller
    /// of `reconnect_with_backoff` runs its own backoff loop, each tearing
    /// down the shared session state first, which looks like two competing
    /// retries rather than one shared retry both wait on.
    ///
    /// Deterministic proof (no network timing race): the dead port fails its
    /// immediate first attempt, then the owner sits in `Backoff` for a fixed
    /// window. A second waiter that calls in *during that window* — observed
    /// directly, not guessed from a sleep — must join the same attempt
    /// rather than mint a second one. If it minted its own, this connection
    /// would have started 2 attempts; it must have started exactly 1.
    #[test]
    fn two_overlapping_waiters_join_one_shared_retry_not_two_competing_loops() {
        let policy = SftpReconnectPolicy {
            initial_delay: Duration::from_millis(200),
            max_delay: Duration::from_millis(200),
            max_attempts: 3,
        };
        let conn = Arc::new(
            SftpConnection::disconnected_for_test(dead_port_opts(), policy)
                .expect("build disconnected handle"),
        );

        let owner = Arc::clone(&conn);
        let handle_a = thread::spawn(move || owner.reconnect_with_backoff());

        // Wait until the owner is observed sitting in Backoff — the window
        // the second waiter must arrive inside to prove joining, not a race.
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            if matches!(
                conn.observe_retry(),
                Some(obs) if obs.stage == RetryStage::Backoff
            ) {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "owner never reached Backoff stage"
            );
            thread::sleep(Duration::from_millis(5));
        }

        let joiner = Arc::clone(&conn);
        let handle_b = thread::spawn(move || joiner.reconnect_with_backoff());

        let result_a = handle_a.join().expect("thread a must not panic");
        let result_b = handle_b.join().expect("thread b must not panic");
        assert!(result_a.is_err(), "dead port must exhaust for the owner");
        assert!(
            result_b.is_err(),
            "a joined waiter must see the same exhausted outcome, not hang or succeed"
        );

        assert_eq!(
            conn.next_attempt_id.load(Ordering::SeqCst),
            1,
            "two overlapping waiters must share exactly one retry attempt, not start a second"
        );
    }

    /// Task 3.3: an ordinary remote status error (not a transport failure)
    /// must never trigger a reconnect at all — no attempt is minted, and
    /// `run_with_reconnect` is the single place that decides this (no second
    /// scheduler anywhere else duplicates the check).
    #[test]
    fn run_with_reconnect_never_retries_an_ordinary_status_error() {
        let conn =
            SftpConnection::disconnected_for_test(dead_port_opts(), SftpReconnectPolicy::default())
                .expect("build disconnected handle");

        let result: Result<(), VfsError> = conn.run_with_reconnect(|| {
            Err(VfsError::NotFound {
                path: "/missing.txt".to_owned(),
            })
        });

        assert!(
            matches!(result, Err(VfsError::NotFound { .. })),
            "ordinary NotFound must propagate untouched, got {result:?}"
        );
        assert!(
            conn.observe_retry().is_none(),
            "an ordinary status error must never start a retry"
        );
        assert_eq!(
            conn.next_attempt_id.load(Ordering::SeqCst),
            0,
            "no attempt id may ever be minted for a non-disconnect error"
        );
    }

    /// RAII reset for a [`super::TestHooks`] so a panic mid-assertion
    /// cannot leak an armed hook into a later test.
    ///
    /// Per-connection (holds `&SftpConnection`, not a crate-global lock):
    /// each hook lives on the `SftpConnection` a test itself constructed
    /// (group-3 review follow-up), so setting one can never reach an
    /// unrelated test's connection, and no cross-test serialization is
    /// needed — two tests each holding their own guard run in parallel
    /// exactly like every other test in this file.
    struct TestHookGuard<'a> {
        conn: &'a SftpConnection,
        delay: bool,
        panic_on_connect: bool,
        settle_pause: bool,
    }
    impl<'a> TestHookGuard<'a> {
        fn connect_delay(conn: &'a SftpConnection, ms: u64) -> Self {
            conn.test_hooks.connect_delay_ms.store(ms, Ordering::SeqCst);
            Self {
                conn,
                delay: true,
                panic_on_connect: false,
                settle_pause: false,
            }
        }

        fn connect_delay_then_panic(conn: &'a SftpConnection, ms: u64) -> Self {
            conn.test_hooks.connect_delay_ms.store(ms, Ordering::SeqCst);
            conn.test_hooks
                .panic_on_connect
                .store(true, Ordering::SeqCst);
            Self {
                conn,
                delay: true,
                panic_on_connect: true,
                settle_pause: false,
            }
        }

        fn settle_pause(conn: &'a SftpConnection, ms: u64) -> Self {
            conn.test_hooks.settle_pause_ms.store(ms, Ordering::SeqCst);
            Self {
                conn,
                delay: false,
                panic_on_connect: false,
                settle_pause: true,
            }
        }
    }
    impl Drop for TestHookGuard<'_> {
        fn drop(&mut self) {
            if self.delay {
                self.conn
                    .test_hooks
                    .connect_delay_ms
                    .store(0, Ordering::SeqCst);
            }
            if self.panic_on_connect {
                self.conn
                    .test_hooks
                    .panic_on_connect
                    .store(false, Ordering::SeqCst);
            }
            if self.settle_pause {
                self.conn
                    .test_hooks
                    .settle_pause_ms
                    .store(0, Ordering::SeqCst);
            }
        }
    }

    /// Task 3.4: Stop retrying by attempt id settles **every** waiter shared
    /// on that attempt — not just the caller that happened to name it.
    #[test]
    fn stop_retry_settles_every_shared_waiter_with_typed_stopped_outcome() {
        let policy = SftpReconnectPolicy {
            initial_delay: Duration::from_millis(200),
            max_delay: Duration::from_millis(200),
            max_attempts: 5,
        };
        let conn = Arc::new(
            SftpConnection::disconnected_for_test(dead_port_opts(), policy)
                .expect("build disconnected handle"),
        );

        let owner = Arc::clone(&conn);
        let handle_a = thread::spawn(move || owner.reconnect_with_backoff());

        let attempt_id = {
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            loop {
                if let Some(obs) = conn.observe_retry() {
                    if obs.stage == RetryStage::Backoff {
                        break obs.attempt_id;
                    }
                }
                assert!(
                    std::time::Instant::now() < deadline,
                    "owner never reached Backoff stage"
                );
                thread::sleep(Duration::from_millis(5));
            }
        };

        let joiner = Arc::clone(&conn);
        let handle_b = thread::spawn(move || joiner.reconnect_with_backoff());
        // Give the joiner a moment to actually subscribe before stopping —
        // deterministic enough: it only needs to reach the retry mutex,
        // which is uncontended and fast; the assertions below hold either
        // way (joins the live attempt or, in the worst case, a vanishingly
        // unlikely already-settled one — which `stop_retry`'s own id check
        // would then report `false` for, catching the flake instead of
        // silently passing).
        thread::sleep(Duration::from_millis(20));

        let stopped = conn.stop_retry(attempt_id);
        assert!(stopped, "stop_retry must find the still-live attempt");

        let result_a = handle_a.join().expect("thread a must not panic");
        let result_b = handle_b.join().expect("thread b must not panic");
        for (label, result) in [("owner", &result_a), ("joiner", &result_b)] {
            let err = result
                .as_ref()
                .expect_err(&format!("{label} must settle Err on Stop"));
            let message = match err {
                VfsError::Io { message } => message.clone(),
                other => panic!("{label}: expected VfsError::Io for Stopped, got {other:?}"),
            };
            assert!(
                message.to_ascii_lowercase().contains("stopped"),
                "{label}: Stopped outcome must be distinguishable from an exhausted connect failure, got {message:?}"
            );
        }

        // No subsequent scheduled retry starts for the stopped attempt.
        assert!(
            conn.observe_retry().is_none(),
            "after both waiters settle, the stopped attempt must not still be scheduled"
        );
    }

    /// Task 3.4: a connect that only resolves **after** Stop landed must be
    /// discarded, not installed — "late completion" must not revive
    /// anything. Uses a real fixture (not a dead port) so the delayed
    /// connect actually *can* succeed, proving the discard is deliberate.
    #[test]
    fn late_completing_connect_after_stop_does_not_revive_the_session() {
        let marker = b"late-completion-marker";
        let server = crate::sftp_fixture::FixtureServer::start(&[(
            "marker.txt",
            crate::sftp_fixture::FixtureNode::File(marker),
        )]);
        let policy = SftpReconnectPolicy {
            initial_delay: Duration::from_millis(500),
            max_delay: Duration::from_millis(500),
            max_attempts: 3,
        };
        let conn = Arc::new(
            SftpConnection::connect_with_policy(
                SftpConnectOptions {
                    host: server.addr().ip().to_string(),
                    port: server.addr().port(),
                    username: crate::sftp_fixture::FIXTURE_USER.to_owned(),
                    password: crate::sftp_fixture::FIXTURE_PASS.to_owned(),
                    remote_root: "/".to_owned(),
                    insecure_accept_any_host_key: true,
                    accept_new_host_key: false,
                    known_hosts_path: None,
                },
                policy,
            )
            .expect("initial connect"),
        );

        server.disconnect_clients();
        // The fixture accept loop stays up, so the delayed connect below will
        // genuinely succeed — this is what proves the discard is deliberate,
        // not just "it never got the chance to reconnect".
        let _delay_guard = TestHookGuard::connect_delay(&conn, 300);

        let worker = Arc::clone(&conn);
        let handle = thread::spawn(move || worker.reconnect_with_backoff());

        // Wait for the attempt to be visibly Connecting (the delayed dial in
        // flight), then stop it well before the 300ms delay elapses.
        let attempt_id = {
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            loop {
                if let Some(obs) = conn.observe_retry() {
                    break obs.attempt_id;
                }
                assert!(
                    std::time::Instant::now() < deadline,
                    "attempt never became observable"
                );
                thread::sleep(Duration::from_millis(5));
            }
        };
        thread::sleep(Duration::from_millis(30));
        assert!(
            conn.stop_retry(attempt_id),
            "stop must find the in-flight attempt"
        );

        let result = handle.join().expect("worker thread must not panic");
        assert!(
            result.is_err(),
            "Stop must settle the waiter even though the connect later succeeds"
        );

        // The delayed connect (≈300ms) has had time to resolve by now; if it
        // were wrongly installed, a fresh op would succeed. It must not.
        thread::sleep(Duration::from_millis(400));
        let post = conn.with_session(|sftp| async move {
            let _ = sftp;
            Ok(())
        });
        assert!(
            post.is_err(),
            "a connect that completed after Stop must not have revived the session"
        );
        assert!(
            conn.observe_retry().is_none(),
            "the stopped attempt must not still be scheduled"
        );
    }

    /// The remote-recovery deferral's signal (task 3.4): exhausting the
    /// backoff schedule is the authoritative "this provider's session is
    /// genuinely gone" fact — additional coverage alongside the RED/GREEN
    /// pair above (this method's true/false transitions were already
    /// written inside `run_retry_loop` as part of building the coordinator;
    /// this asserts them directly rather than only through Stop/exhaustion
    /// return values).
    #[test]
    fn lost_provider_signal_is_true_after_exhaustion() {
        let policy = SftpReconnectPolicy {
            initial_delay: Duration::from_millis(1),
            max_delay: Duration::from_millis(1),
            max_attempts: 1,
        };
        let conn = SftpConnection::disconnected_for_test(dead_port_opts(), policy)
            .expect("build disconnected handle");
        assert!(!conn.lost_provider_signal(), "must start false");
        let _ = conn.reconnect_with_backoff();
        assert!(
            conn.lost_provider_signal(),
            "exhausting the schedule must set the lost-provider signal"
        );
    }

    /// A real, successful reconnect clears the signal — a freshly recovered
    /// mount must not still read as lost.
    #[test]
    fn lost_provider_signal_clears_after_a_real_reconnect_succeeds() {
        let marker = b"lost-signal-marker";
        let server = crate::sftp_fixture::FixtureServer::start(&[(
            "marker.txt",
            crate::sftp_fixture::FixtureNode::File(marker),
        )]);
        let conn = SftpConnection::connect(SftpConnectOptions {
            host: server.addr().ip().to_string(),
            port: server.addr().port(),
            username: crate::sftp_fixture::FIXTURE_USER.to_owned(),
            password: crate::sftp_fixture::FIXTURE_PASS.to_owned(),
            remote_root: "/".to_owned(),
            insecure_accept_any_host_key: true,
            accept_new_host_key: false,
            known_hosts_path: None,
        })
        .expect("initial connect");

        server.disconnect_clients();
        conn.reconnect_with_backoff()
            .expect("reconnect must succeed while the fixture accept loop is up");
        assert!(
            !conn.lost_provider_signal(),
            "a successful reconnect must clear the lost-provider signal"
        );
    }

    /// Group-3 review fix 2: the "Stop arrived after a late connect" branch
    /// (`run_retry_loop`'s `Ok(new_state) => if stop_requested { ... }` arm,
    /// same scenario as `late_completing_connect_after_stop_does_not_revive_the_session`
    /// above) used to `return RetryOutcome::Stopped` directly, skipping
    /// `settle_stopped()` — so `lost_provider` was never set even though
    /// the session taken at the top of the loop was discarded and the new
    /// one thrown away. That silently disables fix 1's trigger
    /// (`settle_lost_provider_tab`) for any tab on this mount.
    #[test]
    fn stop_after_a_late_connect_still_sets_the_lost_provider_signal() {
        let marker = b"late-completion-lost-provider-marker";
        let server = crate::sftp_fixture::FixtureServer::start(&[(
            "marker.txt",
            crate::sftp_fixture::FixtureNode::File(marker),
        )]);
        let policy = SftpReconnectPolicy {
            initial_delay: Duration::from_millis(500),
            max_delay: Duration::from_millis(500),
            max_attempts: 3,
        };
        let conn = Arc::new(
            SftpConnection::connect_with_policy(
                SftpConnectOptions {
                    host: server.addr().ip().to_string(),
                    port: server.addr().port(),
                    username: crate::sftp_fixture::FIXTURE_USER.to_owned(),
                    password: crate::sftp_fixture::FIXTURE_PASS.to_owned(),
                    remote_root: "/".to_owned(),
                    insecure_accept_any_host_key: true,
                    accept_new_host_key: false,
                    known_hosts_path: None,
                },
                policy,
            )
            .expect("initial connect"),
        );
        assert!(
            !conn.lost_provider_signal(),
            "must start false right after a successful connect"
        );

        server.disconnect_clients();
        // The fixture accept loop stays up, so the delayed connect below
        // genuinely succeeds — proving `lost_provider` must be set even on
        // a Stop that lands after a connect that would otherwise revive
        // the session.
        let _delay_guard = TestHookGuard::connect_delay(&conn, 300);

        let worker = Arc::clone(&conn);
        let handle = thread::spawn(move || worker.reconnect_with_backoff());

        let attempt_id = {
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            loop {
                if let Some(obs) = conn.observe_retry() {
                    break obs.attempt_id;
                }
                assert!(
                    std::time::Instant::now() < deadline,
                    "attempt never became observable"
                );
                thread::sleep(Duration::from_millis(5));
            }
        };
        thread::sleep(Duration::from_millis(30));
        assert!(
            conn.stop_retry(attempt_id),
            "stop must find the in-flight attempt"
        );

        let result = handle.join().expect("worker thread must not panic");
        assert!(result.is_err(), "Stop must settle the waiter");

        // The delayed connect (~300ms) has had time to resolve and be
        // discarded by now.
        thread::sleep(Duration::from_millis(400));
        assert!(
            conn.lost_provider_signal(),
            "a Stop that lands after a late connect must still mark the \
             provider lost, exactly like every other Stopped/Exhausted \
             settle — the session taken at the top of the loop was \
             discarded and the new one thrown away"
        );
    }

    /// Group-3 review fix 3: the owner branch used to clear the shared
    /// retry slot BEFORE sending the settled outcome. A caller arriving in
    /// exactly that window sees `None` and mints a brand-new attempt of
    /// its own — even though the prior attempt already installed a fresh
    /// session — and that new attempt's `run_retry_loop` immediately tears
    /// the just-installed session down again (`let _ = live.take();` at
    /// its very top) before redialing.
    ///
    /// This connection's own `settle_pause` hook holds the real settle
    /// window open so this test can deterministically land a second
    /// caller inside it, then proves no *extra* attempt was minted —
    /// `next_attempt_id` is this connection's own count of how many times
    /// an owner was ever taken, so anything beyond the one attempt this
    /// scenario needs is exactly the bug.
    #[test]
    fn a_caller_arriving_between_settle_and_send_must_not_mint_a_second_attempt() {
        let marker = b"settle-race-marker";
        let server = crate::sftp_fixture::FixtureServer::start(&[(
            "marker.txt",
            crate::sftp_fixture::FixtureNode::File(marker),
        )]);
        let conn = Arc::new(
            SftpConnection::connect(SftpConnectOptions {
                host: server.addr().ip().to_string(),
                port: server.addr().port(),
                username: crate::sftp_fixture::FIXTURE_USER.to_owned(),
                password: crate::sftp_fixture::FIXTURE_PASS.to_owned(),
                remote_root: "/".to_owned(),
                insecure_accept_any_host_key: true,
                accept_new_host_key: false,
                known_hosts_path: None,
            })
            .expect("initial connect"),
        );

        server.disconnect_clients();
        let _pause_guard = TestHookGuard::settle_pause(&conn, 300);

        let owner = Arc::clone(&conn);
        let owner_handle = thread::spawn(move || owner.reconnect_with_backoff());

        // Wait for the owner to reach the settle window (its own attempt
        // already reconnected, mid-bookkeeping) before racing a second
        // caller into it.
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !conn.test_hooks.settle_pause_active.load(Ordering::SeqCst) {
            assert!(
                std::time::Instant::now() < deadline,
                "the owner never reached the settle window"
            );
            thread::sleep(Duration::from_millis(2));
        }

        let joiner = Arc::clone(&conn);
        let joiner_handle = thread::spawn(move || joiner.reconnect_with_backoff());

        owner_handle
            .join()
            .expect("owner thread must not panic")
            .expect("the owner's own reconnect must succeed");
        joiner_handle
            .join()
            .expect("joiner thread must not panic")
            .expect("a caller racing the settle window must still observe success");

        assert_eq!(
            conn.next_attempt_id.load(Ordering::SeqCst),
            1,
            "exactly one attempt should ever have been minted for this \
             single disconnect — a second one means a caller in the \
             clear-before-send window wrongly started (and tore down) a \
             fresh attempt of its own"
        );
    }

    /// Group-3 review fix 4: if the owner branch's `run_retry_loop` future
    /// unwinds, `self.retry` used to keep the `Arc<RetryState>` (and
    /// therefore its `watch::Sender`) alive with nothing left to ever send
    /// on it — every later caller would join that dead attempt and block
    /// forever in `rx.changed()`. This connection's own `panic_on_connect`
    /// hook simulates a panic inside the retry loop (nothing on the real
    /// path panics today; this proves the fail-closed drop guard, not a
    /// real crash site) and its `connect_delay` hook holds the attempt
    /// "in flight" long enough for a joiner to subscribe before it fires.
    #[test]
    fn a_panic_in_the_retry_loop_settles_waiters_instead_of_wedging_them_forever() {
        let policy = SftpReconnectPolicy {
            initial_delay: Duration::from_millis(1),
            max_delay: Duration::from_millis(1),
            max_attempts: 1,
        };
        let conn = Arc::new(
            SftpConnection::disconnected_for_test(dead_port_opts(), policy)
                .expect("build disconnected handle"),
        );
        let _hook_guard = TestHookGuard::connect_delay_then_panic(&conn, 200);

        let owner = Arc::clone(&conn);
        let owner_handle = thread::spawn(move || owner.reconnect_with_backoff());

        // Wait for the owner to actually take ownership of the retry
        // before racing a joiner into it — `observe_retry` reflects the
        // shared slot as soon as it is minted, well before the
        // delayed/panicking connect resolves.
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while conn.observe_retry().is_none() {
            assert!(
                std::time::Instant::now() < deadline,
                "the owner never started a retry attempt"
            );
            thread::sleep(Duration::from_millis(2));
        }

        let (tx, rx) = std::sync::mpsc::channel();
        let joiner = Arc::clone(&conn);
        thread::spawn(move || {
            let _ = tx.send(joiner.reconnect_with_backoff());
        });

        let owner_result = owner_handle.join();
        assert!(
            owner_result.is_err(),
            "the simulated connect panic must unwind through \
             reconnect_with_backoff_async and the owner's thread"
        );

        let joiner_result = rx.recv_timeout(Duration::from_secs(2)).expect(
            "a caller joined to a retry attempt that panics must still \
             settle, not hang forever in rx.changed()",
        );
        assert!(
            joiner_result.is_err(),
            "a panicked attempt must settle joiners with a failure, not a \
             phantom success"
        );

        assert!(
            conn.observe_retry().is_none(),
            "a panicked attempt must not be left occupying the shared \
             retry slot"
        );
    }
}
