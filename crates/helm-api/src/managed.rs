//! Shared request and report shapes for managed folders.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ManagedRootMode {
    Observe,
    Allocate,
}

#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedReportQuery {
    pub root: Option<String>,
}

#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
#[serde(
    tag = "action",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum ManagedFolderCommand {
    New {
        kind: String,
        why: String,
        root: Option<String>,
        name: Option<String>,
    },
    Pin {
        path: String,
    },
    Unpin {
        path: String,
    },
    Adopt {
        path: String,
        kind: String,
        why: Option<String>,
        #[serde(default)]
        replace: bool,
    },
}

#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
#[serde(
    tag = "action",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum ManagedConfigEdit {
    AddRoot {
        id: String,
        mode: ManagedRootMode,
        path: Option<String>,
    },
    RemoveRoot {
        id: String,
    },
    Set {
        setting: String,
        value: String,
    },
    AddKind {
        id: String,
        retain_days: Option<u32>,
    },
    RemoveKind {
        id: String,
    },
}

#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedReport {
    pub roots: Vec<ManagedRootReport>,
}

#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedRootReport {
    pub id: String,
    pub mode: ManagedRootMode,
    pub path: Option<String>,
    pub dormant: bool,
    pub folders: Vec<ManagedFolderReport>,
    pub reasons: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedFolderReport {
    pub path: String,
    pub size: ManagedSize,
    pub kind: Option<String>,
    pub age_seconds: Option<u64>,
    pub created: Option<String>,
    pub retain_until: Option<String>,
    pub producer: Option<String>,
    pub reason: Option<String>,
    pub state: ManagedLeaseState,
    pub pins: Vec<ManagedPin>,
    pub reasons: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum ManagedSize {
    Known { bytes: u64 },
    Pending,
}

#[derive(Clone, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ManagedLeaseState {
    Unclassified,
    Bound,
    Unbound,
    Invalid,
    PathMismatch,
    Link,
}

#[derive(Clone, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ManagedPin {
    User,
    KeepFile,
    Producer,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adopt_replacement_defaults_to_false_and_round_trips() {
        let legacy = r#"{"action":"adopt","path":"/managed/repro","kind":"scratch"}"#;
        let command = serde_json::from_str::<ManagedFolderCommand>(legacy).unwrap();
        assert!(matches!(
            command,
            ManagedFolderCommand::Adopt { replace: false, .. }
        ));
        let replacement = ManagedFolderCommand::Adopt {
            path: "/managed/repro".into(),
            kind: "scratch".into(),
            why: None,
            replace: true,
        };
        let encoded = serde_json::to_string(&replacement).unwrap();
        assert_eq!(
            serde_json::from_str::<ManagedFolderCommand>(&encoded).unwrap(),
            replacement
        );
    }

    #[test]
    fn managed_folders_contract() {
        let report = ManagedReport {
            roots: vec![ManagedRootReport {
                id: "scratch".into(),
                mode: ManagedRootMode::Allocate,
                path: Some("/managed".into()),
                dormant: false,
                reasons: Vec::new(),
                folders: vec![ManagedFolderReport {
                    path: "/managed/repro".into(),
                    kind: Some("scratch".into()),
                    size: ManagedSize::Pending,
                    age_seconds: Some(0),
                    created: Some("2026-12-03T08:00:00+00:00".into()),
                    retain_until: None,
                    producer: Some("runner".into()),
                    reason: Some("Parser repro".into()),
                    pins: vec![ManagedPin::Producer],
                    state: ManagedLeaseState::Unbound,
                    reasons: vec!["unbound".into()],
                }],
            }],
        };
        let request = ManagedReportQuery {
            root: Some("scratch".into()),
        };
        let command = ManagedFolderCommand::New {
            kind: "scratch".into(),
            why: "Parser repro".into(),
            root: Some("scratch".into()),
            name: Some("repro".into()),
        };
        let json = serde_json::json!({
            "report": report,
            "query": request,
            "command": command,
            "reportSchema": schemars::schema_for!(ManagedReport),
            "querySchema": schemars::schema_for!(ManagedReportQuery),
            "commandSchema": schemars::schema_for!(ManagedFolderCommand),
            "configEditSchema": schemars::schema_for!(ManagedConfigEdit),
        });
        insta::assert_snapshot!(
            "managed_folders_contract",
            serde_json::to_string_pretty(&json).unwrap()
        );
    }
}
