//! Helm frontend API types (commands, queries, events).
//!
//! Versioned Command / Query / Event contract for all frontends.
//! Payloads are bounded by design — listings always carry an explicit window `len`.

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

/// Sort key for [`Command::SetSort`].
///
/// Wire-level mirror of `helm_core::listing::SortKey` — kept as a distinct
/// enum (not shared) because helm-api and helm-core are separate
/// namespaces: helm-api must not leak the engine's internal type across the
/// frontend boundary, and helm-core must not take on a serde/schemars
/// dependency on the wire format just to be queried. `helm_core::dispatch`
/// (Task 5.2) maps one onto the other at the boundary.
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

/// Imperative frontend commands (fire-and-forget or await).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum Command {
    /// Navigate a pane to `path`.
    Navigate { path: VPathRepr },
    /// Re-sort the active listing view by `key`/`direction`.
    SetSort {
        key: SortKey,
        direction: SortDirection,
    },
    /// Narrow the active listing view to entries matching `pattern`.
    ///
    /// An empty `pattern` clears the active filter — the same semantic
    /// `helm_core::listing::ListingTable::set_filter` documents for the
    /// engine; the dispatch layer passes it straight through with no
    /// special-casing at the API level.
    SetFilter { pattern: String },
}

/// Synchronous-feeling reads with bounded payloads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum Query {
    /// Request a bounded window of listing rows.
    ///
    /// `len` is required — there is no unbounded list query.
    ListWindow {
        path: VPathRepr,
        offset: u64,
        len: u32,
    },
}

/// Subscription events pushed from core to frontends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum Event {
    /// The listing for `path` is no longer valid and should be refreshed.
    ListingInvalidated { path: VPathRepr },
    /// A session's listing view changed: a new enumeration batch landed, a
    /// watch-driven patch was applied, or `SetSort`/`SetFilter` was
    /// dispatched. Carries only `generation`/`total` — never a re-listing;
    /// consumers re-issue `Query::ListWindow` if they want fresh rows.
    ListingUpdated { generation: u64, total: u64 },
}

/// One row in a directory listing window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Row {
    pub name: String,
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
}

/// Aggregate of the public API surface for JSON Schema snapshotting.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PublicApiSurface {
    pub command: Command,
    pub query: Query,
    pub event: Event,
    pub window_result: WindowResult,
    pub row: Row,
    pub path: VPathRepr,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    #[test]
    fn list_window_requires_explicit_len() {
        let missing_len = r#"{"ListWindow":{"path":"/","offset":0}}"#;
        let err = serde_json::from_str::<Query>(missing_len)
            .expect_err("ListWindow without `len` must fail to deserialize");
        let msg = err.to_string();
        assert!(
            msg.contains("len") || msg.contains("missing field"),
            "expected missing-field error mentioning len, got: {msg}"
        );

        let with_len = Query::ListWindow {
            path: VPathRepr::from("/"),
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
            }],
            total: 1,
            generation: 7,
        };
        let value = serde_json::to_value(&result).expect("WindowResult should serialize");
        assert_eq!(value["total"], json!(1));
        assert_eq!(value["generation"], json!(7));
        assert_eq!(value["rows"][0]["name"], json!("readme.md"));
        assert_eq!(value["rows"][0]["size"], json!(128));
        assert_eq!(value["rows"][0]["is_dir"], json!(false));
        assert_eq!(value["rows"][0]["is_symlink"], json!(false));
        assert_eq!(value["rows"][0]["is_hidden"], json!(false));
        assert_eq!(value["rows"][0]["mtime"], json!(1_700_000_000));
    }

    #[test]
    fn row_round_trips_symlink_and_hidden_flags() {
        let row = Row {
            name: ".secret_link".into(),
            size: 0,
            is_dir: false,
            is_symlink: true,
            is_hidden: true,
            mtime: None,
        };
        let json = serde_json::to_string(&row).expect("Row should serialize");
        let round_tripped: Row = serde_json::from_str(&json).expect("Row should deserialize");
        assert_eq!(round_tripped, row);
        assert!(round_tripped.is_symlink);
        assert!(round_tripped.is_hidden);
    }

    #[test]
    fn seeded_command_query_event_serialize() {
        let command = Command::Navigate {
            path: VPathRepr::from("/docs"),
        };
        let query = Query::ListWindow {
            path: VPathRepr::from("/docs"),
            offset: 10,
            len: 50,
        };
        let event = Event::ListingInvalidated {
            path: VPathRepr::from("/docs"),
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
    fn listing_updated_event_round_trips() {
        let event = Event::ListingUpdated {
            generation: 42,
            total: 7,
        };
        let value = serde_json::to_value(&event).expect("ListingUpdated should serialize");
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
    fn public_api_schema_snapshot() {
        let schema = schemars::schema_for!(PublicApiSurface);
        let rendered =
            serde_json::to_string_pretty(&schema).expect("schema should serialize to JSON");
        insta::assert_snapshot!(rendered);
    }
}
