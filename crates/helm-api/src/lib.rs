//! Helm frontend API types (commands, queries, events) — v2.
//!
//! Versioned Command / Query / Event contract for all frontends.
//! Payloads are bounded by design — listings always carry an explicit window
//! `len`; `Query::Workspace`/`Query::Commands` are bounded by tab count and
//! registry size respectively, never by directory size (ADR-0002).
//!
//! `helm-api` depends on nothing internal (founding principle P2): every
//! type here is plain serializable data, safe to send across a socket with
//! no process-local references (ADR-0004) — see the
//! `public_api_surface_round_trips_through_json` test.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Serializable virtual-path representation crossing the frontend API boundary.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct VPathRepr(String);

impl VPathRepr {
    /// Create a path representation from any string-like value.
    pub fn new(path: impl Into<String>) -> Self {
        Self(path.into())
    }

    /// Borrow the path as a string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for VPathRepr {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for VPathRepr {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

impl AsRef<str> for VPathRepr {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

/// Opaque, stable identity for one open tab, addressed across the frontend
/// boundary instead of a directory path.
///
/// Phase 2's fix for the ambiguity `helm_core::dispatch`'s Phase-0 doc
/// comment named: two tabs open on the SAME directory could not previously
/// be told apart by a path-addressed query. Minted by
/// `helm_core::workspace::Workspace`'s monotonic counter and never reused
/// for the lifetime of the workspace that issued it. A frontend treats this
/// as opaque: store it, echo it back on later `Query`/`Command` traffic,
/// never infer meaning from its numeric value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct TabId(u64);

impl TabId {
    /// Construct a `TabId` from its raw numeric value.
    ///
    /// `pub` so `helm_core::workspace::Workspace` — which owns tab identity
    /// allocation — can mint one from its monotonic counter. `helm-api` has
    /// no internal caller of its own: it depends on nothing internal
    /// (founding principle P2), so every real construction happens on the
    /// `helm-core` side of the boundary.
    pub fn new(id: u64) -> Self {
        Self(id)
    }

    /// The raw numeric value — for error messages and debug rendering only;
    /// not meant to be interpreted (see the type's doc comment).
    pub fn get(self) -> u64 {
        self.0
    }
}

/// Which pane a pane-targeted value refers to.
///
/// Moved here from `helm-core` (Phase 2, group 7): it already appeared
/// inside command argument payloads that cross the wire as JSON (e.g.
/// `nav.open_in_other_pane`'s pane argument), so its schema was always part
/// of the public surface even before `helm-api` had a copy of its own.
/// `helm-core` re-exports this one definition (`pub use helm_api::PaneSide`)
/// instead of keeping a second, parallel type with a boundary conversion —
/// see the group-7 report for the reasoning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PaneSide {
    /// The left pane.
    Left,
    /// The right pane.
    Right,
}

impl PaneSide {
    /// The other side — `Left.other() == Right` and vice versa.
    pub fn other(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// Sort key for [`Command::SetSort`].
///
/// Wire-level mirror of `helm_core::listing::SortKey` — kept as a distinct
/// enum (not shared) because helm-api and helm-core are separate
/// namespaces: helm-api must not leak the engine's internal type across the
/// frontend boundary, and helm-core must not take on a serde/schemars
/// dependency on the wire format just to be queried. `helm_core::dispatch`
/// maps one onto the other at the boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum SortKey {
    /// Natural, case-insensitive display name.
    Name,
    /// File extension.
    Ext,
    Size,
    Mtime,
}

/// Sort direction for [`Command::SetSort`].
///
/// Wire-level mirror of `helm_core::listing::SortDirection` — see
/// [`SortKey`]'s doc comment for why this is a distinct type rather than a
/// shared one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum SortDirection {
    Asc,
    Desc,
}

/// Palette/enumeration grouping for [`CommandInfo`].
///
/// Wire-level mirror of `helm_core::command::Category` — see [`SortKey`]'s
/// doc comment for why this is a distinct type rather than a shared one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum Category {
    Panel,
    Navigation,
    Tabs,
    History,
    Hotlist,
    Cursor,
    Selection,
    Palette,
}

/// Imperative frontend commands (fire-and-forget or await).
///
/// Every variant other than [`Command::Execute`] acts on the workspace's
/// currently active pane's active tab — the same "current context" a
/// keybinding acts on. A frontend that wants to act on a specific,
/// possibly-inactive tab first switches to it (`Execute` with a
/// tab/pane-switching command id), then dispatches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum Command {
    /// Navigate the active pane's active tab to `path`.
    Navigate { path: VPathRepr },
    /// Re-sort the active tab's listing view by `key`/`direction`.
    SetSort {
        key: SortKey,
        direction: SortDirection,
    },
    /// Narrow the active tab's listing view to entries matching `pattern`.
    ///
    /// An empty `pattern` clears the active filter — the same semantic
    /// `helm_core::listing::ListingTable::set_filter` documents for the
    /// engine; the dispatch layer passes it straight through with no
    /// special-casing at the API level.
    SetFilter { pattern: String },
    /// Dispatch a registered command by id (e.g. `"nav.parent"`) — the wire
    /// entry point onto `helm_core::Registry<Workspace>::dispatch`.
    ///
    /// `args` is validated by the registry itself (deserialized into the
    /// command's registered argument type); an unregistered `id`, an id
    /// with no handler attached, or arguments that don't fit the handler's
    /// type all surface as a typed [`ApiError`] rather than running
    /// anything. Omitting `args` is equivalent to `null` — the shape every
    /// no-argument command (`helm_core::NoArgs`) expects.
    Execute {
        id: String,
        #[serde(default)]
        args: serde_json::Value,
    },
}

/// Synchronous-feeling reads with bounded payloads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum Query {
    /// Request a bounded window of listing rows for `tab`, addressed by its
    /// opaque [`TabId`] rather than by path — two tabs open on the same
    /// directory are told apart by which `TabId` a caller names, with no
    /// path disambiguation required.
    ///
    /// `len` is required — there is no unbounded list query.
    ListWindow { tab: TabId, offset: u64, len: u32 },
    /// The workspace's pane/tab structure: each pane's open tabs with their
    /// path, sort, filter, and counts. Bounded by tab count, never by
    /// directory size (ADR-0002) — see [`WorkspaceSnapshot`].
    Workspace,
    /// The full command registry, enumerated with each command's current
    /// binding. Bounded by registry size (ADR-0002) — see [`CommandInfo`].
    Commands,
    /// The in-memory directory hotlist. Bounded by hotlist size (ADR-0002)
    /// — see [`HotlistEntry`]. Added alongside `select.toggle_size`'s
    /// directory-size fix: `hotlist.add` was already dispatchable from the
    /// wire via `Command::Execute` with no query able to observe its
    /// result — the same "invocable, but its effect is unobservable"
    /// defect class, just unnoticed until then.
    Hotlist,
}

/// The answer to a [`Query`] — one variant per `Query` case, so a transport
/// that carries "the response to whatever was asked" has a single result
/// type to serialize.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum QueryResult {
    /// Answers [`Query::ListWindow`].
    Window(WindowResult),
    /// Answers [`Query::Workspace`].
    Workspace(WorkspaceSnapshot),
    /// Answers [`Query::Commands`].
    Commands(Vec<CommandInfo>),
    /// Answers [`Query::Hotlist`].
    Hotlist(Vec<HotlistEntry>),
}

/// Subscription events pushed from core to frontends.
///
/// Every variant carries the `pane`/`tab` it originated from (Task 7.6) —
/// the same tab addressing [`Query::ListWindow`] uses, so a consumer never
/// has to disambiguate by path. Both variants are strictly invalidation-
/// shaped: neither carries any data a consumer couldn't recover by
/// re-issuing `Query::ListWindow` for the named tab, which is what keeps a
/// missed event recoverable (ADR-0004) — see
/// `helm_core::dispatch`'s event-recovery test.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum Event {
    /// The listing for `pane`'s `tab` is no longer valid and should be
    /// refreshed via `Query::ListWindow`.
    ListingInvalidated { pane: PaneSide, tab: TabId },
    /// `pane`'s `tab` reported a landed batch, a sort/filter change, or
    /// enumeration completion. Carries only `generation`/`total` — never a
    /// re-listing; consumers re-issue `Query::ListWindow` for that `tab` if
    /// they want fresh rows.
    ListingUpdated {
        pane: PaneSide,
        tab: TabId,
        generation: u64,
        total: u64,
    },
}

/// One row in a directory listing window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Row {
    pub name: String,
    /// For a file: its on-disk byte size, as reported by the provider.
    ///
    /// For a DIRECTORY: `0` until a recursive size has been explicitly
    /// computed via the `select.toggle_size` command, and the LAST
    /// COMPUTED value after that — there is no third state distinguishing
    /// "never computed" from "computed and genuinely empty"; both read as
    /// `0`. A computed value is not permanent: any later change to that
    /// directory's contents invalidates it silently — the next watch
    /// `Created`/`Modified`/`Rescan` that touches the entry re-stats and
    /// re-inserts it with the provider's raw (uncomputed) size, reverting
    /// this field to `0` with no signal beyond the ordinary generation
    /// bump `Query::ListWindow` callers already watch for. A frontend that
    /// wants to show a stale-vs-fresh distinction (e.g. dim a "computed"
    /// label after a revert) must track that itself; the wire carries only
    /// the current value.
    pub size: u64,
    pub is_dir: bool,
    /// Whether the entry itself is a symlink (not whether its target is a
    /// dir — a symlink-to-dir is `is_symlink: true`, `is_dir: false`).
    pub is_symlink: bool,
    /// Provider-native "hidden" convention (dotfile on Unix, `FILE_ATTRIBUTE_HIDDEN`
    /// on Windows — see `helm_vfs::Metadata::is_hidden`).
    pub is_hidden: bool,
    /// Unix epoch seconds; `None` when the provider has no mtime.
    pub mtime: Option<i64>,
    /// Whether this entry is in the owning tab's selection set.
    ///
    /// The listing engine (`helm_core::listing::ListingTable`) always emits
    /// `false` here — it has no notion of selection (see the
    /// `listing-engine` spec). The workspace/session layer decorates a
    /// tab's window with its real selection state before it crosses this
    /// boundary (`helm_core::workspace::Tab::query_window`).
    pub selected: bool,
}

/// Bounded listing window returned for [`Query::ListWindow`].
///
/// `rows.len()` MUST NOT exceed the requested `len` (enforced by core).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WindowResult {
    pub rows: Vec<Row>,
    pub total: u64,
    /// The listing's current generation counter (see
    /// `helm_core::ListingSession::generation`). `0` when the window was
    /// produced with no session context (e.g. `ListingTable::query_window`
    /// called directly, outside a `ListingSession`) — a real session always
    /// overwrites this with its own monotonically increasing counter.
    pub generation: u64,
    /// The cursor's position in the CURRENT VIEW (post sort and filter) —
    /// not an `EntryId`, and not an offset within `rows`. `None` when there
    /// is no cursor, or its entry is not in the active view right now (e.g.
    /// filtered out). Always `None` from the listing engine/session layer
    /// alone — a real cursor position is decorated in by
    /// `helm_core::workspace::Tab::query_window`, same as [`Row::selected`].
    pub cursor_index: Option<u64>,
}

/// One tab's summary within [`PaneSnapshot`] — answers part of
/// [`Query::Workspace`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TabSnapshot {
    /// This tab's stable identity — the value a later `Query::ListWindow`
    /// names to read its rows.
    pub tab: TabId,
    pub path: VPathRepr,
    pub sort_key: SortKey,
    pub sort_direction: SortDirection,
    /// The active filter pattern, if any.
    pub filter: Option<String>,
    /// The tab's active-view entry count (post filter) — the same count
    /// `WindowResult.total` reports for this tab.
    pub total: u64,
}

/// One pane column's tab strip — answers part of [`Query::Workspace`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PaneSnapshot {
    pub side: PaneSide,
    /// Every open tab in this column, in strip order.
    pub tabs: Vec<TabSnapshot>,
    /// Identity of this column's active tab — always present in `tabs`.
    pub active_tab: TabId,
}

/// The workspace's whole pane/tab structure — answers [`Query::Workspace`].
///
/// Bounded by tab count, never by directory size (ADR-0002): however large
/// either tab's directory is, this carries exactly two [`PaneSnapshot`]s,
/// each with as many [`TabSnapshot`]s as that column has open tabs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WorkspaceSnapshot {
    pub active_side: PaneSide,
    pub left: PaneSnapshot,
    pub right: PaneSnapshot,
}

/// One registered command's wire-facing summary — answers part of
/// [`Query::Commands`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CommandInfo {
    pub id: String,
    pub title: String,
    pub category: Category,
    /// The command's currently configured default key binding, or `None`
    /// if unbound.
    pub binding: Option<String>,
    /// JSON Schema for this command's argument type, rendered as plain
    /// JSON (a `schemars`-generated document, the same one
    /// `helm_core::CommandMeta::args_schema` computes at registration
    /// time) — without this, a frontend can learn a command's id and title
    /// but not what shape of `args` `Command::Execute` expects it to send,
    /// which defeats `Query::Commands`' purpose of driving a generic
    /// command palette. A no-argument command's schema describes `null`
    /// (see `helm_core::NoArgs`).
    pub args_schema: serde_json::Value,
}

/// One named hotlist shortcut — answers part of [`Query::Hotlist`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct HotlistEntry {
    pub name: String,
    pub path: VPathRepr,
}

/// Machine-readable classification of an [`ApiError`].
///
/// Maps 1:1 onto `helm_core::CoreError`'s variants (see that crate's
/// `impl From<CoreError> for ApiError`) — a frontend can branch on `kind`
/// without parsing `reason`, per this project's rule against collapsing
/// every failure into one stringly-typed variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub enum ApiErrorKind {
    /// The VFS provider itself failed (I/O, permission, not found, …).
    Vfs,
    /// A wire-level path failed to parse.
    InvalidPath,
    /// A `Query`/`Command`'s `TabId` names no tab currently open.
    UnknownTab,
    /// `Command::Execute` named an id with no registered metadata.
    UnknownCommand,
    /// The id is registered but has no handler attached yet.
    CommandNotWired,
    /// The given `args` didn't fit the command's registered argument type.
    InvalidArguments,
    /// Catalog construction registered the same id twice.
    DuplicateCommand,
    /// A key chord string failed to parse.
    InvalidChord,
    /// A keymap TOML document itself was invalid.
    KeymapSyntax,
    /// A keymap binding's chord failed to parse.
    KeymapChord,
    /// A keymap binding named an unregistered command id.
    KeymapUnknownCommand,
    /// Refused to close the last remaining tab in a pane column.
    LastTabInColumn,
    /// A tab index named no tab currently open in that column.
    TabIndexOutOfRange,
    /// `hotlist.go` named an entry that was never added.
    UnknownHotlistEntry,
    /// `cursor.to` named a row index outside the active view.
    CursorIndexOutOfRange,
}

/// A serde- and schema-derived error every core failure converts into
/// before crossing the frontend boundary (`docs/ARCHITECTURE.md` §8.5): what
/// failed (`kind`), on which target (`target`), why (`reason`), and what the
/// caller can do next (`action`). No failure reaches a frontend as an opaque
/// string.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ApiError {
    pub kind: ApiErrorKind,
    /// What the error concerned — a path, tab id, command id, chord, … —
    /// rendered as a string so every `kind` shares one field shape. `None`
    /// when the failure isn't about one specific target (e.g. malformed
    /// keymap TOML as a whole).
    pub target: Option<String>,
    /// Human-readable explanation of why it failed.
    pub reason: String,
    /// What the caller can do next, when there is something actionable to
    /// suggest.
    pub action: Option<String>,
}

/// Aggregate of the public API surface for JSON Schema snapshotting (v2).
///
/// One field per [`QueryResult`] variant (`query_result_window`/
/// `_workspace`/`_commands`/`_hotlist`), each populated with THAT variant
/// in the round-trip test below — not one generic `query_result` field
/// holding only one variant's value. A single field would still pull every
/// variant's type definitions into the JSON Schema (schemars derives a
/// type's schema from its definition, independent of which variant any
/// test instance happens to hold), but the 7.7 round-trip test needs a REAL
/// populated value of each variant to actually flow through
/// serialize/deserialize/compare — otherwise a `#[serde(skip)]`ped field
/// buried inside, say, `TabSnapshot` (reachable only via
/// `QueryResult::Workspace`) would never be exercised at all if nothing in
/// this struct ever constructed one (independent-review fix-round finding).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PublicApiSurface {
    pub command: Command,
    pub query: Query,
    pub query_result_window: QueryResult,
    pub query_result_workspace: QueryResult,
    pub query_result_commands: QueryResult,
    pub query_result_hotlist: QueryResult,
    pub event: Event,
    pub window_result: WindowResult,
    pub row: Row,
    pub path: VPathRepr,
    pub error: ApiError,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    #[test]
    fn list_window_requires_explicit_len() {
        let missing_len = r#"{"ListWindow":{"tab":1,"offset":0}}"#;
        let err = serde_json::from_str::<Query>(missing_len)
            .expect_err("ListWindow without `len` must fail to deserialize");
        let msg = err.to_string();
        assert!(
            msg.contains("len") || msg.contains("missing field"),
            "expected missing-field error mentioning len, got: {msg}"
        );

        let with_len = Query::ListWindow {
            tab: TabId::new(1),
            offset: 0,
            len: 25,
        };
        let value = serde_json::to_value(&with_len).expect("ListWindow should serialize");
        assert_eq!(
            value.pointer("/ListWindow/len"),
            Some(&Value::from(25u32)),
            "serialized ListWindow must include explicit len"
        );
    }

    /// `Query::ListWindow` is addressed by opaque `TabId`, not path — this
    /// pins that the wire shape genuinely carries `tab`, not a
    /// re-introduced `path` field (the ambiguity Phase 2 exists to remove).
    #[test]
    fn list_window_is_addressed_by_tab_id_not_path() {
        let query = Query::ListWindow {
            tab: TabId::new(42),
            offset: 0,
            len: 10,
        };
        let value = serde_json::to_value(&query).expect("ListWindow should serialize");
        assert_eq!(value.pointer("/ListWindow/tab"), Some(&json!(42)));
        assert!(
            value.pointer("/ListWindow/path").is_none(),
            "ListWindow must not carry a path field any more"
        );
    }

    #[test]
    fn window_result_serializes() {
        let result = WindowResult {
            rows: vec![Row {
                name: "readme.md".into(),
                size: 128,
                is_dir: false,
                is_symlink: false,
                is_hidden: false,
                mtime: Some(1_700_000_000),
                selected: false,
            }],
            total: 1,
            generation: 7,
            cursor_index: Some(0),
        };
        let value = serde_json::to_value(&result).expect("WindowResult should serialize");
        assert_eq!(value["total"], json!(1));
        assert_eq!(value["generation"], json!(7));
        assert_eq!(value["cursor_index"], json!(0));
        assert_eq!(value["rows"][0]["name"], json!("readme.md"));
        assert_eq!(value["rows"][0]["size"], json!(128));
        assert_eq!(value["rows"][0]["is_dir"], json!(false));
        assert_eq!(value["rows"][0]["is_symlink"], json!(false));
        assert_eq!(value["rows"][0]["is_hidden"], json!(false));
        assert_eq!(value["rows"][0]["mtime"], json!(1_700_000_000));
        assert_eq!(value["rows"][0]["selected"], json!(false));
    }

    #[test]
    fn window_result_cursor_index_absent_round_trips_as_none() {
        let result = WindowResult {
            rows: Vec::new(),
            total: 0,
            generation: 1,
            cursor_index: None,
        };
        let value = serde_json::to_value(&result).expect("WindowResult should serialize");
        let round_tripped: WindowResult =
            serde_json::from_value(value).expect("WindowResult should deserialize");
        assert_eq!(round_tripped.cursor_index, None);
    }

    #[test]
    fn row_round_trips_symlink_hidden_and_selected_flags() {
        let row = Row {
            name: ".secret_link".into(),
            size: 0,
            is_dir: false,
            is_symlink: true,
            is_hidden: true,
            mtime: None,
            selected: true,
        };
        let json = serde_json::to_string(&row).expect("Row should serialize");
        let round_tripped: Row = serde_json::from_str(&json).expect("Row should deserialize");
        assert_eq!(round_tripped, row);
        assert!(round_tripped.is_symlink);
        assert!(round_tripped.is_hidden);
        assert!(round_tripped.selected);
    }

    #[test]
    fn seeded_command_query_event_serialize() {
        let command = Command::Navigate {
            path: VPathRepr::from("/docs"),
        };
        let query = Query::ListWindow {
            tab: TabId::new(1),
            offset: 10,
            len: 50,
        };
        let event = Event::ListingInvalidated {
            pane: PaneSide::Left,
            tab: TabId::new(1),
        };

        serde_json::to_string(&command).expect("Command::Navigate should serialize");
        serde_json::to_string(&query).expect("Query::ListWindow should serialize");
        serde_json::to_string(&event).expect("Event::ListingInvalidated should serialize");
    }

    #[test]
    fn set_sort_round_trips_key_and_direction() {
        let command = Command::SetSort {
            key: SortKey::Size,
            direction: SortDirection::Desc,
        };
        let value = serde_json::to_value(&command).expect("SetSort should serialize");
        assert_eq!(
            value.pointer("/SetSort/key"),
            Some(&Value::from("Size")),
            "expected plain-enum serialization of SortKey"
        );
        assert_eq!(
            value.pointer("/SetSort/direction"),
            Some(&Value::from("Desc")),
            "expected plain-enum serialization of SortDirection"
        );
        let round_tripped: Command =
            serde_json::from_value(value).expect("SetSort should deserialize");
        assert_eq!(round_tripped, command);
    }

    #[test]
    fn set_filter_round_trips_pattern() {
        let command = Command::SetFilter {
            pattern: "*.rs".into(),
        };
        let json = serde_json::to_string(&command).expect("SetFilter should serialize");
        let round_tripped: Command =
            serde_json::from_str(&json).expect("SetFilter should deserialize");
        assert_eq!(round_tripped, command);
    }

    #[test]
    fn execute_round_trips_id_and_args() {
        let command = Command::Execute {
            id: "nav.parent".into(),
            args: json!({"pane": "left"}),
        };
        let value = serde_json::to_value(&command).expect("Execute should serialize");
        assert_eq!(value.pointer("/Execute/id"), Some(&json!("nav.parent")));
        let round_tripped: Command =
            serde_json::from_value(value).expect("Execute should deserialize");
        assert_eq!(round_tripped, command);
    }

    /// `args` is optional on the wire (omitted == `null`) — the shape a
    /// no-argument command (`helm_core::NoArgs`) expects.
    #[test]
    fn execute_with_omitted_args_deserializes_as_null() {
        let raw = r#"{"Execute":{"id":"nav.parent"}}"#;
        let command: Command = serde_json::from_str(raw).expect("Execute must deserialize");
        assert_eq!(
            command,
            Command::Execute {
                id: "nav.parent".into(),
                args: Value::Null,
            }
        );
    }

    #[test]
    fn listing_updated_event_carries_pane_and_tab_and_round_trips() {
        let event = Event::ListingUpdated {
            pane: PaneSide::Right,
            tab: TabId::new(3),
            generation: 42,
            total: 7,
        };
        let value = serde_json::to_value(&event).expect("ListingUpdated should serialize");
        assert_eq!(
            value.pointer("/ListingUpdated/pane"),
            Some(&json!("right"))
        );
        assert_eq!(value.pointer("/ListingUpdated/tab"), Some(&json!(3)));
        assert_eq!(
            value.pointer("/ListingUpdated/generation"),
            Some(&json!(42))
        );
        assert_eq!(value.pointer("/ListingUpdated/total"), Some(&json!(7)));
        let round_tripped: Event =
            serde_json::from_value(value).expect("ListingUpdated should deserialize");
        assert_eq!(round_tripped, event);
    }

    #[test]
    fn query_workspace_and_commands_serialize_as_unit_variants() {
        assert_eq!(
            serde_json::to_value(Query::Workspace).expect("serialize"),
            json!("Workspace")
        );
        assert_eq!(
            serde_json::to_value(Query::Commands).expect("serialize"),
            json!("Commands")
        );
        assert_eq!(
            serde_json::to_value(Query::Hotlist).expect("serialize"),
            json!("Hotlist")
        );
    }

    #[test]
    fn hotlist_entry_round_trips_with_bounded_list() {
        let entries = vec![
            HotlistEntry {
                name: "projects".into(),
                path: VPathRepr::from("/home/me/projects"),
            },
            HotlistEntry {
                name: "downloads".into(),
                path: VPathRepr::from("/home/me/downloads"),
            },
        ];
        let result = QueryResult::Hotlist(entries.clone());
        let value = serde_json::to_value(&result).expect("QueryResult::Hotlist serializes");
        let round_tripped: QueryResult =
            serde_json::from_value(value).expect("QueryResult::Hotlist deserializes");
        assert_eq!(round_tripped, QueryResult::Hotlist(entries));
    }

    /// `args_schema` is what lets a generic palette discover what shape of
    /// `args` a command expects — round-tripping a schema with an actual
    /// required property (not just `{"type": "null"}`) pins that arbitrary
    /// schema JSON survives, not merely a degenerate one.
    #[test]
    fn command_info_args_schema_round_trips_a_populated_schema() {
        let info = CommandInfo {
            id: "hotlist.go".into(),
            title: "Go to Hotlist Entry".into(),
            category: Category::Hotlist,
            binding: None,
            args_schema: json!({
                "type": "object",
                "required": ["name"],
                "properties": {"name": {"type": "string"}}
            }),
        };
        let value = serde_json::to_value(&info).expect("CommandInfo should serialize");
        let round_tripped: CommandInfo =
            serde_json::from_value(value).expect("CommandInfo should deserialize");
        assert_eq!(round_tripped, info);
        assert_eq!(
            round_tripped.args_schema.pointer("/required/0"),
            Some(&json!("name"))
        );
    }

    #[test]
    fn workspace_snapshot_round_trips() {
        let snapshot = WorkspaceSnapshot {
            active_side: PaneSide::Left,
            left: PaneSnapshot {
                side: PaneSide::Left,
                tabs: vec![TabSnapshot {
                    tab: TabId::new(1),
                    path: VPathRepr::from("/a"),
                    sort_key: SortKey::Name,
                    sort_direction: SortDirection::Asc,
                    filter: None,
                    total: 3,
                }],
                active_tab: TabId::new(1),
            },
            right: PaneSnapshot {
                side: PaneSide::Right,
                tabs: vec![TabSnapshot {
                    tab: TabId::new(2),
                    path: VPathRepr::from("/b"),
                    sort_key: SortKey::Size,
                    sort_direction: SortDirection::Desc,
                    filter: Some("*.rs".into()),
                    total: 1,
                }],
                active_tab: TabId::new(2),
            },
        };
        let result = QueryResult::Workspace(snapshot.clone());
        let value = serde_json::to_value(&result).expect("QueryResult::Workspace serializes");
        let round_tripped: QueryResult =
            serde_json::from_value(value).expect("QueryResult::Workspace deserializes");
        assert_eq!(round_tripped, QueryResult::Workspace(snapshot));
    }

    #[test]
    fn command_info_round_trips_with_bounded_list() {
        let commands = vec![
            CommandInfo {
                id: "nav.parent".into(),
                title: "Parent Directory".into(),
                category: Category::Navigation,
                binding: Some("Ctrl+PgUp".into()),
                args_schema: json!({"type": "null"}),
            },
            CommandInfo {
                id: "hotlist.go".into(),
                title: "Go to Hotlist Entry".into(),
                category: Category::Hotlist,
                binding: None,
                args_schema: json!({
                    "type": "object",
                    "required": ["name"],
                    "properties": {"name": {"type": "string"}}
                }),
            },
        ];
        let result = QueryResult::Commands(commands.clone());
        let value = serde_json::to_value(&result).expect("QueryResult::Commands serializes");
        let round_tripped: QueryResult =
            serde_json::from_value(value).expect("QueryResult::Commands deserializes");
        assert_eq!(round_tripped, QueryResult::Commands(commands));
    }

    /// `ApiError` round-trips equal through JSON — the "errors are
    /// representable on the wire" requirement's serialization scenario.
    #[test]
    fn api_error_round_trips_equal() {
        let error = ApiError {
            kind: ApiErrorKind::CursorIndexOutOfRange,
            target: Some("99".into()),
            reason: "cursor index 99 is out of range for the active view (3 row(s))".into(),
            action: Some("choose an index within the current view".into()),
        };
        let value = serde_json::to_value(&error).expect("ApiError should serialize");
        let round_tripped: ApiError =
            serde_json::from_value(value).expect("ApiError should deserialize");
        assert_eq!(round_tripped, error);
    }

    #[test]
    fn api_error_with_no_target_or_action_round_trips() {
        let error = ApiError {
            kind: ApiErrorKind::KeymapSyntax,
            target: None,
            reason: "invalid TOML".into(),
            action: None,
        };
        let value = serde_json::to_value(&error).expect("ApiError should serialize");
        let round_tripped: ApiError =
            serde_json::from_value(value).expect("ApiError should deserialize");
        assert_eq!(round_tripped, error);
    }

    /// Task 7.7 / risk R8 / ADR-0004: every public wire type must be plain
    /// serializable data — no handles, pointers, shared memory, or
    /// callbacks. Proven structurally: a fully populated instance of every
    /// public type (via `PublicApiSurface`) round-trips through JSON and
    /// compares equal. A `#[serde(skip)]`ped field, or a field that failed
    /// to implement `Serialize`/`Deserialize` at all, would fail this —
    /// asserting mere trait presence would not.
    #[test]
    fn public_api_surface_round_trips_through_json() {
        let surface = PublicApiSurface {
            command: Command::Execute {
                id: "select.pattern".into(),
                args: json!({"pattern": "*.rs"}),
            },
            query: Query::ListWindow {
                tab: TabId::new(7),
                offset: 0,
                len: 50,
            },
            query_result_window: QueryResult::Window(WindowResult {
                rows: vec![Row {
                    name: "src".into(),
                    size: 0,
                    is_dir: true,
                    is_symlink: false,
                    is_hidden: false,
                    mtime: Some(1_700_000_000),
                    selected: true,
                }],
                total: 1,
                generation: 5,
                cursor_index: Some(0),
            }),
            query_result_workspace: QueryResult::Workspace(WorkspaceSnapshot {
                active_side: PaneSide::Left,
                left: PaneSnapshot {
                    side: PaneSide::Left,
                    tabs: vec![TabSnapshot {
                        tab: TabId::new(1),
                        path: VPathRepr::from("/a"),
                        sort_key: SortKey::Name,
                        sort_direction: SortDirection::Asc,
                        filter: Some("*.rs".into()),
                        total: 3,
                    }],
                    active_tab: TabId::new(1),
                },
                right: PaneSnapshot {
                    side: PaneSide::Right,
                    tabs: vec![TabSnapshot {
                        tab: TabId::new(2),
                        path: VPathRepr::from("/b"),
                        sort_key: SortKey::Size,
                        sort_direction: SortDirection::Desc,
                        filter: None,
                        total: 0,
                    }],
                    active_tab: TabId::new(2),
                },
            }),
            query_result_commands: QueryResult::Commands(vec![CommandInfo {
                id: "hotlist.go".into(),
                title: "Go to Hotlist Entry".into(),
                category: Category::Hotlist,
                binding: None,
                args_schema: json!({
                    "type": "object",
                    "required": ["name"],
                    "properties": {"name": {"type": "string"}}
                }),
            }]),
            query_result_hotlist: QueryResult::Hotlist(vec![HotlistEntry {
                name: "projects".into(),
                path: VPathRepr::from("/home/me/projects"),
            }]),
            event: Event::ListingUpdated {
                pane: PaneSide::Right,
                tab: TabId::new(7),
                generation: 5,
                total: 1,
            },
            window_result: WindowResult {
                rows: Vec::new(),
                total: 0,
                generation: 0,
                cursor_index: None,
            },
            row: Row {
                name: "readme.md".into(),
                size: 128,
                is_dir: false,
                is_symlink: true,
                is_hidden: true,
                mtime: None,
                selected: false,
            },
            path: VPathRepr::from("/docs"),
            error: ApiError {
                kind: ApiErrorKind::UnknownTab,
                target: Some("7".into()),
                reason: "no tab is open with id `7`".into(),
                action: Some("re-query Query::Workspace for the current tab list".into()),
            },
        };

        let value = serde_json::to_value(&surface).expect("PublicApiSurface should serialize");
        let round_tripped: PublicApiSurface =
            serde_json::from_value(value).expect("PublicApiSurface should deserialize");
        assert_eq!(
            round_tripped, surface,
            "every field of the public API surface must survive a JSON round trip unchanged"
        );
    }

    #[test]
    fn public_api_schema_snapshot() {
        let schema = schemars::schema_for!(PublicApiSurface);
        let rendered =
            serde_json::to_string_pretty(&schema).expect("schema should serialize to JSON");
        insta::assert_snapshot!(rendered);
    }
}
