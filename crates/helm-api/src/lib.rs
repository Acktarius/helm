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

/// Imperative frontend commands (fire-and-forget or await).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum Command {
    /// Navigate a pane to `path`.
    Navigate { path: VPathRepr },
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
}

/// One row in a directory listing window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Row {
    pub name: String,
    pub size: u64,
    pub is_dir: bool,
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
                mtime: Some(1_700_000_000),
            }],
            total: 1,
        };
        let value = serde_json::to_value(&result).expect("WindowResult should serialize");
        assert_eq!(value["total"], json!(1));
        assert_eq!(value["rows"][0]["name"], json!("readme.md"));
        assert_eq!(value["rows"][0]["size"], json!(128));
        assert_eq!(value["rows"][0]["is_dir"], json!(false));
        assert_eq!(value["rows"][0]["mtime"], json!(1_700_000_000));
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
    fn public_api_schema_snapshot() {
        let schema = schemars::schema_for!(PublicApiSurface);
        let rendered =
            serde_json::to_string_pretty(&schema).expect("schema should serialize to JSON");
        insta::assert_snapshot!(rendered);
    }
}
