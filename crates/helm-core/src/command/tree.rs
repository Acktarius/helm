use schemars::JsonSchema;
use serde::Deserialize;

use super::{Category, CommandId, CommandMeta, NoArgs};

#[derive(Default, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct TreeNodeArgs {
    /// `shared`, `left`, `right` or `tab:ID`. Defaults to the focused view.
    pub view: Option<String>,
    /// Opaque id from a row in the addressed view.
    #[serde(alias = "node_id")]
    pub node: Option<String>,
    /// Absolute virtual path of a node in the addressed view.
    pub path: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct TreeCursorArgs {
    pub view: Option<String>,
    #[serde(rename = "move")]
    pub movement: TreeCursorMove,
    /// Number of visible rows to move for a page step.
    pub rows: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TreeCursorMove {
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Parent,
}

#[derive(Default, Deserialize, JsonSchema)]
pub(crate) struct TreeOpenArgs {
    #[serde(flatten)]
    pub node: TreeNodeArgs,
    #[serde(default)]
    pub target: TreeOpenTarget,
}

#[derive(Default, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TreeOpenTarget {
    #[default]
    Default,
    Other,
}

pub(super) fn metadata() -> [CommandMeta; 9] {
    fn tree<A: JsonSchema>(id: &'static str, title: &'static str) -> CommandMeta {
        CommandMeta::new::<A>(CommandId::new(id), title, Category::Navigation, None)
    }

    [
        tree::<NoArgs>("tree.panel_cycle", "Cycle Folder Tree Layout"),
        tree::<NoArgs>("tree.pane_toggle", "Toggle In-Pane Folder Tree"),
        tree::<NoArgs>("tree.focus", "Focus Folder Tree"),
        tree::<NoArgs>("tree.unfocus", "Return Focus to Pane"),
        tree::<TreeCursorArgs>("tree.cursor", "Move Folder Tree Cursor"),
        tree::<Option<TreeNodeArgs>>("tree.expand", "Expand Folder Tree Node"),
        tree::<Option<TreeNodeArgs>>("tree.collapse", "Collapse Folder Tree Node"),
        tree::<Option<TreeOpenArgs>>("tree.open", "Open Folder Tree Node"),
        tree::<Option<TreeNodeArgs>>("tree.reload", "Reload Folder Tree Node"),
    ]
}
