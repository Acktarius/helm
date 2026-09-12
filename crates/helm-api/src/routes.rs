//! Shared restorable pane routes. These carry intent, never live handles or credentials.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Which retained catalogue group the pane shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NetworkRouteView {
    /// Saved endpoints and current mounts.
    SavedConnected,
    /// Advisory discovery observations.
    Nearby,
}

/// Authoritative remote identity captured from a provider or OS mount.
/// Never construct this from a friendly label or a guessed legacy path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "protocol", rename_all = "snake_case", deny_unknown_fields)]
pub enum RemoteRouteIdentity {
    /// Exact SMB endpoint and path within the share.
    Smb {
        host: String,
        share: String,
        relative_path: String,
    },
    /// Exact SFTP connection and path within its registered root.
    Sftp {
        host: String,
        port: u16,
        username: String,
        root: String,
        relative_path: String,
    },
}

/// The destination and view intent of a pane tab or history entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PaneRoute {
    /// Filesystem listing, optionally tied to authoritative remote identity.
    File {
        path: crate::VPathRepr,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        remote: Option<RemoteRouteIdentity>,
    },
    /// Network catalogue; cursor is a stable catalogue row key.
    Network {
        view: NetworkRouteView,
        #[serde(default)]
        filter: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cursor: Option<String>,
    },
    /// SMB server; host uses canonical endpoint spelling.
    Server {
        host: String,
        #[serde(default)]
        filter: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cursor: Option<String>,
    },
}

impl PaneRoute {
    /// A file route without guessed remote identity.
    pub fn file(path: impl Into<crate::VPathRepr>) -> Self {
        Self::File {
            path: path.into(),
            remote: None,
        }
    }

    /// File path, absent for catalogue routes.
    pub fn file_path(&self) -> Option<&str> {
        match self {
            Self::File { path, .. } => Some(path.as_str()),
            _ => None,
        }
    }
}
