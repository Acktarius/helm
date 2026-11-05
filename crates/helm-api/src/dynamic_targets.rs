//! Shared validation and observation types for explicit dynamic favorite targets.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Applies only to explicit editor/CLI dynamic input, never loaded templates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NativeVariablePolicy {
    #[default]
    Convert,
    Literal,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum DynamicDraftWarning {
    UndefinedVariable { name: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DynamicTargetClass {
    NoIo,
    FileSystem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TemplateProblem {
    UnknownToken,
    WrongCase,
    MisplacedToken,
    RepeatedBase,
    RepeatedNewest,
    EmptyToken,
    UnclosedToken,
    UnescapedBrace,
    InvalidName,
    InvalidPattern,
    RelativeTemplate,
    Traversal,
    LimitExceeded,
    InvalidRemotePath,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum DynamicTargetError {
    InvalidTemplate {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        record_id: Option<String>,
        offset: u32,
        problem: TemplateProblem,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        token: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        suggestion: Option<String>,
    },
    LocalOnlyToken {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        record_id: Option<String>,
        token: String,
        offset: u32,
    },
}
