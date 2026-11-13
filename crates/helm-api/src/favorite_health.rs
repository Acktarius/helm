//! Closed causes for recorded favorite failures, separate from generic API errors.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Evidence from an actual failed saved-favorite activation, never a live probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FavoriteFailureCause {
    NotFound,
    NotAFolder,
    AccessDenied,
    VolumeUnavailable,
    IoError,
    UnsupportedTarget,
    ConnectionMissing,
    Unreachable,
    AuthenticationFailed,
    HostKeyRejected,
}
