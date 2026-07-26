//! Typed core errors — fallible paths never panic.

use helm_vfs::{VPathError, VfsError};
use thiserror::Error;

/// Errors from helm-core operations (listing engine, …).
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CoreError {
    /// Failure originating in the VFS provider.
    #[error(transparent)]
    Vfs(#[from] VfsError),
    /// A wire-level path (`helm_api::VPathRepr`) failed to parse as a
    /// [`helm_vfs::VPath`] (Task 5.2's dispatch layer, `Query::ListWindow`).
    #[error(transparent)]
    Path(#[from] VPathError),
    /// Task 5.2 dispatch: a [`crate::Query::ListWindow`]'s `path` doesn't
    /// match the [`crate::ListingSession`] it was dispatched against — a
    /// session is bound to the one directory it was opened on, so querying
    /// a different path is a caller bug rather than something the session
    /// can silently answer.
    ///
    /// [`crate::Query::ListWindow`]: helm_api::Query::ListWindow
    #[error("listing session is bound to `{session}`, but the query targeted `{query}`")]
    PathMismatch { session: String, query: String },
    /// Task 5.2 dispatch: a `Command`/`Query` variant not reachable through
    /// [`crate::handle_command`]/[`crate::handle_query`]
    /// (currently only `Command::Navigate` — a `ListingSession` is already
    /// bound to one path, so "navigate" means opening a new session
    /// elsewhere, not something this dispatch layer does; Phase 0 never
    /// wired `Navigate` through core either, so this preserves that
    /// behavior as an explicit typed error instead of a silent no-op).
    #[error("`{0}` is not supported by ListingSession dispatch")]
    Unsupported(&'static str),
    /// Task 3.2: [`crate::Registry::dispatch`] was given an id with no
    /// registered [`crate::CommandMeta`] — no handler runs.
    #[error("no command is registered under id `{0}`")]
    UnknownCommand(String),
    /// Task 3.2/3.5: `id` names a registered [`crate::CommandMeta`] but no
    /// handler has been attached yet ([`crate::Registry::attach_handler`]).
    /// This is the Phase-2A deferral made observable as a typed error
    /// rather than a silent no-op: the navigation/selection ids this change
    /// registers are metadata only, their handlers land in groups 5/6.
    #[error("command `{0}` is registered but has no handler attached")]
    CommandNotWired(String),
    /// Task 3.2: the arguments given to [`crate::Registry::dispatch`]
    /// failed to deserialize into the handler's registered argument type —
    /// the handler never ran.
    #[error("invalid arguments for command `{id}`: {message}")]
    InvalidArguments {
        /// The command whose arguments were rejected.
        id: String,
        /// Human-readable detail from the failed deserialization.
        message: String,
    },
    /// [`crate::Registry::register_meta`] was called twice for the same
    /// [`crate::CommandId`] — a catalog-construction bug, not a runtime
    /// condition a caller can trigger through normal dispatch.
    #[error("command `{0}` is already registered")]
    DuplicateCommand(String),
    /// Task 4.2: a single key chord string didn't parse — an unrecognized
    /// modifier or key name. Raised directly by [`crate::keymap::Chord`]'s
    /// `FromStr` (e.g. building the default map from catalog strings), and
    /// wrapped with binding-position context as
    /// [`CoreError::KeymapChord`] by the TOML loader.
    #[error("invalid key chord `{chord}`: {reason}")]
    InvalidChord {
        /// The chord text that failed to parse.
        chord: String,
        /// Human-readable reason (unknown modifier, unrecognized key name,
        /// empty chord, …).
        reason: String,
    },
    /// Task 4.1: a TOML keymap document itself isn't valid TOML for the
    /// keymap schema (`[[binding]]` tables of `chord`/`command`/`args`).
    #[error("keymap TOML could not be parsed: {0}")]
    KeymapSyntax(String),
    /// Task 4.1: a keymap binding's `chord` field failed to parse — the
    /// keymap spec's "an unparseable chord fails loading, identifying the
    /// chord and its location" scenario. `binding` is the 1-based position
    /// of the offending `[[binding]]` entry.
    #[error("keymap binding #{binding} has an unparseable chord `{chord}`: {reason}")]
    KeymapChord {
        /// 1-based position of the offending binding in the TOML document.
        binding: usize,
        /// The chord text that failed to parse.
        chord: String,
        /// Human-readable reason, from the underlying chord parse failure.
        reason: String,
    },
    /// Task 4.1: a keymap binding names a command id that isn't registered
    /// in the catalog it was validated against — the keymap spec's "a
    /// binding naming an unregistered command id fails loading, naming the
    /// offending binding" scenario.
    #[error("keymap binding #{binding} (chord `{chord}`) targets unknown command `{command}`")]
    KeymapUnknownCommand {
        /// 1-based position of the offending binding in the TOML document.
        binding: usize,
        /// The chord text of the offending binding.
        chord: String,
        /// The unregistered command id it named.
        command: String,
    },
}

/// Result alias for core fallible paths.
pub type Result<T> = std::result::Result<T, CoreError>;
