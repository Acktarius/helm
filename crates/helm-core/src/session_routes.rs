//! Version 2 schema beside the legacy loader. Activation of durable v2 writes
//! requires first-conversion backup support; encode_v2 never touches disk.
use super::*;
use helm_api::{PaneRoute, RemoteRouteIdentity};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    version: u32,
    #[serde(default = "left_side")]
    active_side: String,
    #[serde(default)]
    quick_view_enabled: bool,
    #[serde(default)]
    left: Pane,
    #[serde(default)]
    right: Pane,
}
fn left_side() -> String {
    "left".into()
}
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pane {
    #[serde(default)]
    active_tab: usize,
    #[serde(default)]
    tabs: Vec<SavedTab>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedTab {
    route: PaneRoute,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cursor_name: Option<String>,
    #[serde(default)]
    selected_names: Vec<String>,
    #[serde(default)]
    history_back: Vec<PaneRoute>,
    #[serde(default)]
    history_forward: Vec<PaneRoute>,
    #[serde(default)]
    sort_key: Option<String>,
    #[serde(default)]
    sort_direction: Option<String>,
    #[serde(default)]
    show_hidden: bool,
}
fn syntax(path: &Path, reason: impl Into<String>) -> SessionError {
    SessionError::Syntax {
        path: path.display().to_string(),
        reason: reason.into(),
    }
}
fn validate_route(path: &Path, route: &PaneRoute) -> Result<(), SessionError> {
    let host_valid = |host: &str| {
        helm_platform::drives::SmbIdentity::new(host, "validation")
            .is_some_and(|identity| identity.host == host)
    };
    let relative_valid = |value: &str| {
        !value.starts_with('/')
            && !value.contains('\\')
            && !value.chars().any(char::is_control)
            && value.split('/').all(|part| part != ".." && part != ".")
    };
    let valid = match route {
        PaneRoute::File { path: file, remote } => {
            helm_vfs::VPath::parse(file.as_str()).is_ok()
                && match remote {
                    None => true,
                    Some(RemoteRouteIdentity::Smb {
                        host,
                        share,
                        relative_path,
                    }) => {
                        host_valid(host)
                            && helm_platform::drives::SmbIdentity::new(host, share).is_some()
                            && relative_valid(relative_path)
                    }
                    Some(RemoteRouteIdentity::Sftp {
                        host,
                        port,
                        username,
                        root,
                        relative_path,
                    }) => {
                        host_valid(host)
                            && *port != 0
                            && !username.chars().any(char::is_control)
                            && root.starts_with('/')
                            && helm_vfs::VPath::parse(root).is_ok()
                            && relative_valid(relative_path)
                    }
                }
        }
        PaneRoute::Network { .. } => true,
        PaneRoute::Server { host, .. } => host_valid(host),
    };
    if valid {
        Ok(())
    } else {
        Err(syntax(
            path,
            "invalid route path or canonical remote identity",
        ))
    }
}
pub(super) fn bounded(routes: Vec<PaneRoute>) -> Vec<PaneRoute> {
    let skip = routes.len().saturating_sub(100);
    routes.into_iter().skip(skip).collect()
}
fn pane_in(path: &Path, pane: Pane) -> Result<PaneSession, SessionError> {
    let mut tabs = Vec::new();
    for tab in pane.tabs {
        for route in std::iter::once(&tab.route)
            .chain(&tab.history_back)
            .chain(&tab.history_forward)
        {
            validate_route(path, route)?;
        }
        tabs.push(TabSession {
            route: tab.route,
            cursor_name: tab.cursor_name.filter(|n| !n.is_empty()),
            selected_names: tab.selected_names,
            history_back: bounded(tab.history_back),
            history_forward: bounded(tab.history_forward),
            sort_key: tab
                .sort_key
                .as_deref()
                .and_then(parse_tab_sort_key)
                .unwrap_or(helm_api::SortKey::Name),
            sort_direction: tab
                .sort_direction
                .as_deref()
                .and_then(parse_tab_sort_direction)
                .unwrap_or(helm_api::SortDirection::Asc),
            show_hidden: tab.show_hidden,
        });
    }
    if tabs.is_empty() {
        tabs.push(TabSession::default());
    }
    Ok(PaneSession {
        active_tab: if pane.active_tab < tabs.len() {
            pane.active_tab
        } else {
            0
        },
        tabs,
    })
}
pub(super) fn decode(path: &Path, source: &str) -> Result<Session, SessionError> {
    let doc: Document = toml::from_str(source).map_err(|e| syntax(path, e.to_string()))?;
    Ok(Session {
        active_side: parse_active_side(&doc.active_side)?,
        quick_view_enabled: doc.quick_view_enabled,
        left: pane_in(path, doc.left)?,
        right: pane_in(path, doc.right)?,
    })
}
fn pane_out_v2(pane: &PaneSession) -> Pane {
    Pane {
        active_tab: pane.active_tab,
        tabs: pane
            .tabs
            .iter()
            .map(|tab| SavedTab {
                route: tab.route.clone(),
                cursor_name: tab.cursor_name.clone(),
                selected_names: tab.selected_names.clone(),
                history_back: bounded(tab.history_back.clone()),
                history_forward: bounded(tab.history_forward.clone()),
                sort_key: Some(tab_sort_key_as_str(tab.sort_key).into()),
                sort_direction: Some(tab_sort_direction_as_str(tab.sort_direction).into()),
                show_hidden: tab.show_hidden,
            })
            .collect(),
    }
}
impl SessionStore {
    /// Validate and encode typed routes without writing or converting the store.
    /// Durable activation requires the pre-migration backup in the next slice.
    pub fn encode_v2(&self, session: &Session) -> Result<String, SessionError> {
        for tab in session.left.tabs.iter().chain(&session.right.tabs) {
            for route in std::iter::once(&tab.route)
                .chain(&tab.history_back)
                .chain(&tab.history_forward)
            {
                validate_route(&self.path, route)?;
            }
        }
        toml::to_string_pretty(&Document {
            version: 2,
            active_side: active_side_str(session.active_side).into(),
            quick_view_enabled: session.quick_view_enabled,
            left: pane_out_v2(&session.left),
            right: pane_out_v2(&session.right),
        })
        .map_err(|e| syntax(&self.path, e.to_string()))
    }
}
pub(super) fn validate_legacy_write(path: &Path, session: &Session) -> Result<(), SessionError> {
    for tab in session.left.tabs.iter().chain(&session.right.tabs) {
        for route in std::iter::once(&tab.route)
            .chain(&tab.history_back)
            .chain(&tab.history_forward)
        {
            if !matches!(route, PaneRoute::File { remote: None, .. }) {
                return Err(syntax(
                    path,
                    "typed route requires version-2 writer with migration backup",
                ));
            }
        }
    }
    // Never replace an unreadable store or erase a newer schema.
    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(SessionError::Io {
                path: path.display().to_string(),
                reason: error.to_string(),
            });
        }
    };
    super::parse_session_toml(path, &source)?;
    let value: toml::Value = toml::from_str(&source).map_err(|e| syntax(path, e.to_string()))?;
    if value
        .get("version")
        .and_then(toml::Value::as_integer)
        .is_some_and(|v| v != 1)
    {
        return Err(syntax(path, "refusing legacy write over non-v1 session"));
    }
    Ok(())
}
