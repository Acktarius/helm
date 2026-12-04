//! Shared request and report shapes for managed folders.

use std::collections::BTreeMap;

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
    Env {
        shell: ManagedSessionShell,
        repo: Option<String>,
        producer: Option<String>,
        pid: Option<u32>,
    },
    Close {
        session: String,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ManagedSessionShell {
    Pwsh,
    Bash,
    Zsh,
    Fish,
    Cmd,
    Json,
}

#[derive(Clone, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
pub struct ManagedSessionEnv {
    pub session: String,
    pub path: String,
    pub env: BTreeMap<String, String>,
    pub skipped: Vec<SkippedManagedProfile>,
}

#[derive(Clone, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
pub struct SkippedManagedProfile {
    pub profile: String,
    pub reason: String,
}

#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedProfileInfo {
    pub id: String,
    pub description: String,
    pub source: ManagedProfileSource,
    pub active: bool,
    pub detected: bool,
    pub advisory_folders: Vec<ManagedProfileFolderLabel>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ManagedProfileSource {
    Bundled,
    User,
}

#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
pub struct ManagedProfileFolderLabel {
    pub path: String,
    pub kind: String,
    pub exists: bool,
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
    SetProfile {
        id: String,
        active: bool,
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
    pub session: Option<String>,
    pub ended: Option<String>,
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
                    session: Some("abcd1234".into()),
                    ended: Some("2026-12-03T08:30:00Z".into()),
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
            "sessionEnvCommand": ManagedFolderCommand::Env {
                shell: ManagedSessionShell::Json,
                repo: Some("/work/first".into()),
                producer: Some("runner".into()),
                pid: Some(84),
            },
            "sessionCloseCommand": ManagedFolderCommand::Close { session: "abcd1234".into() },
            "sessionEnvSchema": schemars::schema_for!(ManagedSessionEnv),
            "profileInfoSchema": schemars::schema_for!(ManagedProfileInfo),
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
