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
    /// Task 5.6: [`crate::workspace::Workspace`] refused to close the last
    /// remaining tab in a pane column — the workspace-session spec's "closing
    /// the last tab in a column MUST be refused with a typed error" scenario.
    /// The column (and its one remaining tab) is left completely untouched.
    #[error("cannot close the last remaining tab in the {side} column")]
    LastTabInColumn {
        /// Which column (`"left"`/`"right"`) refused the close.
        side: &'static str,
    },
    /// Task 5.6: a tab index passed to a pane column's tab-lifecycle
    /// operation (`close`/`set_active`) names no tab currently open in that
    /// column.
    #[error("tab index {index} is out of range for the {side} column ({count} tab(s) open)")]
    TabIndexOutOfRange {
        /// Which column (`"left"`/`"right"`) the index was checked against.
        side: &'static str,
        /// The out-of-range index that was requested.
        index: usize,
        /// How many tabs the column actually has.
        count: usize,
    },
    /// Task 5.9: `hotlist.go` named an entry that was never added via
    /// `hotlist.add` (or added under a different label).
    #[error("no hotlist entry named `{0}`")]
    UnknownHotlistEntry(String),
    /// Group 5 follow-up (cursor movement): `cursor.to` named a row index
    /// that isn't in the active tab's active view right now — rejected
    /// rather than silently clamped, per the workspace-session spec's
    /// cursor-movement addendum. Relative movement (`cursor.up`/`down`/
    /// `first`/`last`/`page_up`/`page_down`) never raises this: it clamps
    /// to the nearest in-range row instead, since it has no caller-supplied
    /// target to have gotten wrong.
    #[error("cursor index {index} is out of range for the active view ({total} row(s))")]
    CursorIndexOutOfRange {
        /// The out-of-range index `cursor.to` was asked to move to.
        index: u64,
        /// How many rows the active view actually has right now.
        total: u64,
    },
}

/// Result alias for core fallible paths.
pub type Result<T> = std::result::Result<T, CoreError>;
