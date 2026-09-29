//! The TUI shell's single piece of state: one [`Workspace`], registry, and keymap.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use helm_core::{
    build_registry, default_keymap_with_terminal_and_user_overrides, EventSubscription, Keymap,
    KeymapSources, Registry, Workspace,
};
use helm_vfs::{MountTable, VPath};

use crate::connections_file::resolve_connections_store;
use crate::error::ShellError;
use crate::hotlist_file::resolve_hotlist_store;
use crate::queue_dir::prepare_queue_dir;
use crate::saved_searches_file::resolve_saved_searches_store;
use crate::settings_file::resolve_settings_store;

/// Everything the TUI owns, behind one lock.
pub struct ShellState {
    inner: Mutex<Inner>,
    queue_dir: Option<PathBuf>,
    queue_error: Option<String>,
    /// Actionable reason a configured keymap layer could not be loaded.
    ///
    /// Non-fatal, same as the queue: the TUI still starts, on the shipped
    /// default bindings. Making it fatal instead — which is what
    /// propagating the composition error did — meant a typo in one of
    /// `settings.toml`'s enumerated fields stopped the TUI from starting at
    /// all, with no way to fix it from inside the app.
    keymap_error: Option<String>,
    /// Actionable reason the settings store could not be resolved (platform
    /// data dir unavailable). Non-fatal: `[safety]`/`[panel]`/`[keymap]`
    /// read as their own defaults until it is fixed. `None` when a
    /// settings store IS attached — it may still fail to *load* later
    /// (corrupt TOML), which soft-fails elsewhere (`Query::Settings`,
    /// [`Self::keymap_error`]), not here.
    settings_error: Option<String>,
    connections_error: Option<String>,
    /// Typed reason the durable hotlist store could not be resolved or
    /// loaded. Non-fatal: panes remain available and the broken store stays
    /// detached so a later add cannot claim persistence.
    hotlist_error: Option<helm_core::CoreError>,
    known_hosts_path: Option<PathBuf>,
    fake_credentials: Option<Arc<helm_platform::credentials::FakeCredentialStore>>,
}

struct Inner {
    workspace: Workspace,
    registry: Registry<Workspace>,
    keymap: Keymap,
}

impl ShellState {
    /// Open a workspace with both panes rooted at `root`.
    ///
    /// Resolves and prepares the durable queue directory, then opens and attaches
    /// one operation engine. Failure there does **not** abort startup.
    pub fn open(root: &Path) -> Result<Self, ShellError> {
        Self::open_with_connections_resolution(root, resolve_connections_store())
    }

    #[allow(dead_code)]
    pub(crate) fn open_with_connections_resolution(
        root: &Path,
        resolved_connections: Result<helm_core::ConnectionStore, String>,
    ) -> Result<Self, ShellError> {
        let canonical = std::fs::canonicalize(root)
            .map_err(|err| ShellError::Startup(format!("{}: {err}", root.display())))?;
        let vpath = VPath::from_os_path(&canonical)
            .map_err(|err| ShellError::Startup(format!("{}: {err}", canonical.display())))?;

        // Resolved BEFORE the workspace opens and threaded into
        // construction — not attached only afterward via
        // `set_settings_store` — so the two initial tabs see configured
        // `[panel]` defaults the same way `helm-desktop`'s `ShellState::open`
        // and `helm-cli`'s `open_workspace_pair_with_drives` do (phase-7
        // task 6.3). `HELM_SETTINGS_FILE` / the platform data dir default,
        // the same override `helm-desktop` uses (`settings_file::resolve_settings_store`).
        // Resolution failure is non-fatal — `Self::settings_error` carries
        // the reason, the workspace opens with no store at all, and
        // `[safety]`/`[panel]`/`[keymap]` all read as their own defaults
        // until it is fixed (phase-7 group-7 review, finding I-1: this used
        // to never happen at all, so a user's `confirm_permanent_delete =
        // false` was silently ignored and there was no way to confirm a
        // permanent delete from inside the TUI).
        let resolved_settings = resolve_settings_store();
        let settings_store = resolved_settings.as_ref().ok().cloned();
        let settings_error = resolved_settings.err();

        let mut workspace = Workspace::new_with_settings(
            MountTable::platform_local(),
            vpath.clone(),
            vpath,
            settings_store.clone(),
        )
        .map_err(|err| ShellError::Startup(err.to_string()))?;

        let connections_error = match resolved_connections {
            Ok(store) => {
                workspace.set_connection_store(store);
                None
            }
            Err(reason) => Some(reason),
        };

        let hotlist_error = match resolve_hotlist_store() {
            Ok(store) => workspace.attach_hotlist_store(store).err(),
            Err(error) => Some(error.into()),
        };
        // Attaching reads nothing: a malformed or newer saved-searches file
        // is reported by the operation that uses it. Without a resolvable
        // data dir no store is attached and every saved-search operation is
        // refused (typed `SavedSearchIo`), never kept in memory only.
        if let Ok(store) = resolve_saved_searches_store() {
            workspace.attach_saved_search_store(store);
        }

        let known_hosts_path = std::env::var_os("HELM_SFTP_KNOWN_HOSTS")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);

        let fake_credentials_enabled = matches!(
            std::env::var("HELM_FAKE_CREDENTIALS").ok().as_deref(),
            Some("1" | "true")
        );
        let fake_credentials = fake_credentials_enabled
            .then(|| Arc::new(helm_platform::credentials::FakeCredentialStore::new()));
        if let Some(store) = fake_credentials.as_ref() {
            workspace.set_credential_store(
                Arc::clone(store) as Arc<dyn helm_platform::credentials::CredentialStore>
            );
        }

        let (queue_dir, queue_error) = match prepare_queue_dir() {
            Ok(dir) => match attach_queue_engine(&mut workspace, &dir) {
                Ok(()) => (Some(dir), None),
                Err(reason) => (Some(dir), Some(reason)),
            },
            Err(reason) => (None, Some(reason)),
        };

        // Compose from the SAME store this function just resolved — not a
        // second, independent resolution inside the composition.
        // `KeymapSources::default()` used to be passed here, which meant the
        // preset layer fell back to `Ambient::PlatformDefault` and read
        // `SettingsStore::open_default()` on its own, invisible to (and, once
        // `HELM_SETTINGS_FILE` is set, inconsistent with) whatever this
        // function resolved for the workspace above. Passing the resolved
        // store here instead means an unset override still composes from
        // the platform default (the `(Some(store), _)` arm of
        // `KeymapSources` matching is exactly the ambient path, just
        // resolved once) — no behavior change for the common case, but one
        // mechanism instead of two once an override IS set.
        let composed = default_keymap_with_terminal_and_user_overrides(KeymapSources {
            settings: settings_store.as_ref(),
            user: None,
        })
        .map_err(|err| ShellError::Startup(err.to_string()))?;
        let keymap_error = if composed.errors.is_empty() {
            None
        } else {
            let joined = composed
                .errors
                .iter()
                .map(std::string::ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ");
            eprintln!("helm-tui: keymap: {joined}");
            Some(joined)
        };

        Ok(Self {
            inner: Mutex::new(Inner {
                workspace,
                registry: build_registry().map_err(|err| ShellError::Startup(err.to_string()))?,
                keymap: composed.keymap,
            }),
            queue_dir,
            queue_error,
            keymap_error,
            settings_error,
            connections_error,
            hotlist_error,
            known_hosts_path,
            fake_credentials,
        })
    }

    /// Actionable settings-resolution failure from open, if any — the
    /// platform data dir could not be resolved. `HELM_SETTINGS_FILE` naming
    /// an unusable path is NOT a failure here: any path string is accepted
    /// at resolve time, only a later `load()` call can fail, and that
    /// soft-fails elsewhere (`Query::Settings`, [`Self::keymap_error`]).
    /// `None` also on the common "no file yet" case — a missing
    /// `settings.toml` is not an error, just [`helm_core::Settings::default`].
    pub fn settings_error(&self) -> Option<&str> {
        self.settings_error.as_deref()
    }

    pub fn queue_dir(&self) -> Option<&Path> {
        self.queue_dir.as_deref()
    }

    pub fn queue_error(&self) -> Option<&str> {
        self.queue_error.as_deref()
    }

    /// Actionable reason a configured keymap layer was skipped at open, if
    /// any — the shipped default bindings are in force and this names the
    /// file to fix.
    pub fn keymap_error(&self) -> Option<&str> {
        self.keymap_error.as_deref()
    }

    pub fn connections_error(&self) -> Option<&str> {
        self.connections_error.as_deref()
    }

    /// Typed startup failure from resolving or loading the durable hotlist.
    /// `None` means the store is attached, including when its file is absent
    /// and therefore represents an empty hotlist.
    pub fn hotlist_error(&self) -> Option<&helm_core::CoreError> {
        self.hotlist_error.as_ref()
    }

    pub fn known_hosts_path(&self) -> Option<&Path> {
        self.known_hosts_path.as_deref()
    }

    #[allow(dead_code)]
    pub(crate) fn fake_credentials(
        &self,
    ) -> Option<&helm_platform::credentials::FakeCredentialStore> {
        self.fake_credentials.as_deref()
    }

    pub fn writes_available(&self) -> bool {
        self.with_workspace(|ws, _, _| ws.engine().is_some())
    }

    pub fn with_workspace_mut<T>(
        &self,
        f: impl FnOnce(&mut Workspace, &Registry<Workspace>) -> T,
    ) -> T {
        let (result, pending) = {
            let mut inner = lock(&self.inner);
            let Inner {
                workspace,
                registry,
                ..
            } = &mut *inner;
            let result = f(workspace, registry);
            let pending = workspace.take_pending_executable_launch();
            (result, pending)
        };
        if let Some(pending) = pending {
            let _ = pending.run();
        }
        result
    }

    pub fn with_workspace<T>(
        &self,
        f: impl FnOnce(&mut Workspace, &Registry<Workspace>, &Keymap) -> T,
    ) -> T {
        let mut inner = lock(&self.inner);
        let Inner {
            workspace,
            registry,
            keymap,
        } = &mut *inner;
        f(workspace, registry, keymap)
    }

    pub fn subscribe(&self) -> EventSubscription {
        lock(&self.inner).workspace.subscribe()
    }
}

fn attach_queue_engine(workspace: &mut Workspace, dir: &Path) -> Result<(), String> {
    let journal =
        helm_ops::Journal::open(dir.join("queue.jsonl")).map_err(|err| err.to_string())?;
    let provider = workspace.vfs_provider();
    let provider_identity = provider.stable_undo_identity();
    let sink = workspace.job_event_sink();
    let engine = match provider_identity {
        Some(identity) => helm_ops::Engine::open_with_provider_identity(
            provider,
            helm_ops::ProviderIdentity::new(identity),
            journal,
            sink,
        ),
        None => helm_ops::Engine::open(provider, journal, sink),
    }
    .map_err(|err| err.to_string())?;
    workspace.attach_engine(Arc::new(engine));
    Ok(())
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
