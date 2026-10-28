//! Stable favorites and bounded folder navigation contracts.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{PaneSide, TabId, VPathRepr};

/// One exact native component. Non-UTF-8 data is tagged with its OS encoding.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum FavoritePathSegment {
    Text { value: String },
    Native { encoding: String, hex: String },
}

/// Durable destination identity, independent of presentation and runtime mounts.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum FavoriteTarget {
    Local {
        segments: Vec<FavoritePathSegment>,
    },
    SavedConnection {
        connection_id: String,
        relative_path: String,
    },
    UnresolvedLegacy {
        path: String,
        reason: String,
    },
}

/// A shortcut's metadata. Vec order in its document is its saved order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FavoriteRecord {
    pub id: String,
    pub name: String,
    pub target: FavoriteTarget,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quick_key: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FavoriteGroup {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CapturedFolderPane {
    pub pane: PaneSide,
    pub tab: TabId,
    pub route_generation: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FolderOpenContext {
    pub source: CapturedFolderPane,
    pub other: CapturedFolderPane,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FolderOpenMode {
    #[default]
    Current,
    NewTab,
    Other,
    OtherNewTab,
    SwitchTab,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FolderSearchSource {
    #[default]
    All,
    Favorites,
    Recent,
    OpenTabs,
}

/// Folder navigation or direct-match-only transfer destination suggestions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FolderSearchMode {
    #[default]
    Browse,
    Destination,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum FolderDestinationAvailability {
    Available,
    NotConnected {
        connection_id: String,
        label: String,
    },
    NeedsRepair {
        reason: String,
    },
    NotRepresentable,
    Unsupported {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FolderTransferDestination {
    pub target: FavoriteTarget,
    pub display: String,
    pub editable_text: Option<String>,
    pub availability: FolderDestinationAvailability,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum FolderDestinationInput {
    Favorite {
        id: String,
    },
    SearchResult {
        id: String,
        query: FolderSearchArgs,
        revision: String,
    },
    Target {
        target: FavoriteTarget,
        source: FolderSearchSource,
    },
    Path {
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FolderDestinationArgs {
    pub input: FolderDestinationInput,
    pub context: Option<FolderOpenContext>,
    pub generation: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FolderDestinationResolution {
    pub generation: u64,
    pub favorite_id: Option<String>,
    pub result_id: Option<String>,
    pub destination: FolderTransferDestination,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FolderExistingTab {
    pub pane: PaneSide,
    pub tab: TabId,
    pub route_generation: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FolderSearchRow {
    /// Live shortcuts for this row's canonical favorite ID, if any.
    #[serde(default)]
    pub bindings: Vec<String>,
    #[serde(default)]
    pub destination: Option<FolderTransferDestination>,
    pub availability: FolderAvailability,
    pub id: String,
    pub name: String,
    pub path: VPathRepr,
    pub target: FavoriteTarget,
    pub favorite_id: Option<String>,
    pub group: Option<String>,
    pub quick_key: Option<u8>,
    pub recent: bool,
    pub existing_tabs: Vec<FolderExistingTab>,
    pub switch_tab: Option<FolderExistingTab>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FolderAvailability {
    Ready,
    ConnectionRequired,
    Repair { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct FolderSearchArgs {
    pub mode: FolderSearchMode,
    pub generation: u64,
    pub text: String,
    pub source: FolderSearchSource,
    pub offset: u64,
    pub len: u32,
    pub expected_revision: Option<String>,
}

impl Default for FolderSearchArgs {
    fn default() -> Self {
        Self {
            mode: FolderSearchMode::Browse,
            generation: 0,
            text: String::new(),
            source: FolderSearchSource::All,
            offset: 0,
            len: 50,
            expected_revision: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FavoriteQuickKey {
    #[schemars(range(min = 1, max = 9))]
    pub slot: u8,
    pub id: String,
    pub name: String,
}

/// Availability of the current cached favorite store, independent of recents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FavoriteStoreState {
    Loaded,
    Empty,
    Unavailable { diagnostic: String },
}

/// Bounded navigation menu observed for a captured pane and tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FolderQuickMenu {
    pub store_revision: String,
    pub store: FavoriteStoreState,
    pub bindings: FolderPickerBindings,
    #[schemars(length(max = 14))]
    pub sections: Vec<FolderQuickMenuSection>,
    #[schemars(length(max = 9))]
    pub quick_keys: Vec<FavoriteQuickKey>,
    pub favorites_total: u64,
    #[schemars(range(max = 12))]
    pub favorites_shown: u64,
    pub favorites_omitted: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FolderQuickMenuSection {
    Ungrouped {
        #[schemars(length(max = 12))]
        rows: Vec<FolderQuickMenuRow>,
    },
    Group {
        id: String,
        name: String,
        #[schemars(length(max = 12))]
        rows: Vec<FolderQuickMenuRow>,
    },
    Recent {
        #[schemars(length(max = 5))]
        rows: Vec<FolderQuickMenuRow>,
    },
    Suggested {
        #[schemars(length(max = 5))]
        rows: Vec<FolderQuickMenuRow>,
    },
}

/// Favorite rows activate by current cached ID; recent rows use their target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FolderQuickMenuRow {
    pub id: String,
    pub name: String,
    pub path: VPathRepr,
    pub target: FavoriteTarget,
    pub favorite_id: Option<String>,
    pub source: FolderSearchSource,
    #[schemars(range(min = 1, max = 9))]
    pub quick_key: Option<u8>,
    #[serde(default)]
    pub bindings: Vec<String>,
    pub availability: FolderAvailability,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct HotlistWindow {
    pub revision: String,
    pub offset: u64,
    pub total: u64,
    pub entries: Vec<crate::HotlistEntry>,
    pub groups: Vec<FavoriteGroup>,
    /// Last valid snapshot remains visible after a failed external refresh.
    pub diagnostic: Option<String>,
    pub mutations_available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FolderPickerBindings {
    pub open: String,
    pub new_tab: String,
    pub other: String,
    pub quick_key_modifier: String,
    #[serde(default)]
    pub copy_here: Option<String>,
    #[serde(default)]
    pub move_here: Option<String>,
}

impl Default for FolderPickerBindings {
    fn default() -> Self {
        Self {
            open: "Enter".into(),
            new_tab: "Ctrl+Enter".into(),
            other: "Alt+Enter".into(),
            quick_key_modifier: "Alt".into(),
            copy_here: Some("F5".into()),
            move_here: Some("F6".into()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FolderSearchWindow {
    #[serde(default)]
    pub mode: FolderSearchMode,
    #[serde(default)]
    pub generation: u64,
    #[serde(default)]
    pub path_input: bool,
    /// Scoped dialog actions; these reserve no workspace chords.
    #[serde(default)]
    pub bindings: FolderPickerBindings,
    pub revision: String,
    pub store_revision: String,
    pub offset: u64,
    pub total: u64,
    pub rows: Vec<FolderSearchRow>,
    pub diagnostic: Option<String>,
    pub more: bool,
    pub text: String,
    pub source: FolderSearchSource,
    /// Fixed ID assignments, at most nine, independent of the current page.
    pub quick_keys: Vec<FavoriteQuickKey>,
}

/// Every explicit mutation carries the revision the editor actually read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum FavoriteMutation {
    Add { record: FavoriteRecord },
    Edit { record: FavoriteRecord },
    Remove { id: String },
    Reorder { id: String, before: Option<String> },
    ReorderGroup { id: String, before: Option<String> },
    SaveGroup { group: FavoriteGroup },
    RemoveGroup { id: String },
    Undo { token: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FavoriteMutationArgs {
    pub expected_revision: String,
    pub mutation: FavoriteMutation,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FavoriteMutationResult {
    pub revision: String,
    pub record_id: Option<String>,
    pub changed: bool,
    pub undo_token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ResolvedFolderDestination {
    pub target: FavoriteTarget,
    pub path: VPathRepr,
    pub source: FolderSearchSource,
}

/// Null retains the existing no-argument Add command; objects capture a pane or
/// supply an explicit typed record from the manager.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum HotlistAddArgs {
    Fields(Box<HotlistAddFields>),
    NoArgs(()),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HotlistAddFields {
    /// Classified dropped-folder offer. Save uses its core-owned target and revision.
    #[serde(default)]
    pub dropped_folder: Option<u64>,
    /// Completed shared Save connection flow for an unsaved remote offer.
    #[serde(default)]
    pub saved_connection_id: Option<String>,
    /// Existing folder-context token; core revalidates it when preparing the write.
    #[serde(default)]
    pub folder_context: Option<u64>,
    #[serde(default)]
    pub source: Option<CapturedFolderPane>,
    #[serde(default)]
    pub record: Option<FavoriteRecord>,
    #[serde(default)]
    pub expected_revision: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HotlistGoArgs {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub context: Option<FolderOpenContext>,
    #[serde(default)]
    pub mode: FolderOpenMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FolderResolveArgs {
    #[serde(default)]
    pub favorite_id: Option<String>,
    #[serde(default)]
    pub target: Option<FavoriteTarget>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub source: FolderSearchSource,
    #[serde(default)]
    pub context: Option<FolderOpenContext>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FolderOpenArgs {
    pub destination: FolderResolveArgs,
    pub context: FolderOpenContext,
    #[serde(default)]
    pub mode: FolderOpenMode,
    #[serde(default)]
    pub existing_tab: Option<FolderExistingTab>,
    /// Caller-generated bounded intent identity; duplicate pending activation coalesces.
    pub intent: String,
}

/// Arguments accepted by ordinary favorite command execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum HotlistGoCommandArgs {
    Fields(HotlistGoArgs),
    NoArgs(()),
}

impl<'de> Deserialize<'de> for HotlistGoCommandArgs {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        match value {
            serde_json::Value::Null => Ok(Self::NoArgs(())),
            serde_json::Value::Object(_) => serde_json::from_value(value)
                .map(Self::Fields)
                .map_err(serde::de::Error::custom),
            _ => Err(serde::de::Error::custom(
                "expected null or a HotlistGoArgs object",
            )),
        }
    }
}

impl HotlistGoCommandArgs {
    pub fn into_fields(self) -> HotlistGoArgs {
        match self {
            Self::Fields(fields) => fields,
            Self::NoArgs(()) => HotlistGoArgs::default(),
        }
    }

    /// Classify only after deserializing the complete argument value.
    pub fn has_target(&self) -> bool {
        matches!(self, Self::Fields(fields) if fields.id.is_some() || fields.name.is_some())
    }
}

/// The only argument object safe to persist in a favorite key binding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FavoriteBindingArgs {
    pub id: String,
}

/// Argument schemas registered under Execute's generic JSON boundary.
/// Keeping them in the public schema generates the same typed contracts for
/// frontend callers that registry handlers deserialize.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FavoriteCommandContracts {
    pub add: HotlistAddArgs,
    pub go: HotlistGoCommandArgs,
    pub mutate: FavoriteMutationArgs,
    pub resolve: FolderResolveArgs,
    pub open: FolderOpenArgs,
    pub complete: FolderCompletionArgs,
    pub cancel: FolderCancelArgs,
}

/// Captured Add prefill. An unsaved remote offers the shared Save connection
/// draft first; the relative folder survives that separate persistence step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FolderFavoriteDraft {
    pub source: CapturedFolderPane,
    pub name: String,
    /// First saved ID for this exact typed target, from cached metadata only.
    pub saved_id: Option<String>,
    pub target: Option<FavoriteTarget>,
    pub connection: Option<FolderRemoteDraft>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FolderRemoteDraft {
    pub kind: crate::ConnectionKind,
    pub host: String,
    pub port: Option<u16>,
    pub username: Option<String>,
    pub remote_root: Option<String>,
    pub share: Option<String>,
    pub relative_path: String,
}

/// A dropped-folder offer has no pane identity. Save remains explicit hotlist.add.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DroppedFavoriteDraft {
    pub token: u64,
    pub name: String,
    pub saved_id: Option<String>,
    pub target: Option<FavoriteTarget>,
    pub connection: Option<FolderRemoteDraft>,
}

/// One caller-owned completion stream; increasing generations supersede it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FolderCompletionArgs {
    pub intent: String,
    pub generation: u64,
    pub text: String,
    pub context: FolderOpenContext,
    #[serde(default = "default_folder_window")]
    pub len: u32,
}

fn default_folder_window() -> u32 {
    50
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FolderCancelArgs {
    pub intent: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FolderWorkStatus {
    Pending,
    Opened,
    Unchanged,
    Switched,
    Complete,
    Cancelled,
    Stale,
    Failed,
}

/// Acceptance of an open is separate from the listing's eventual outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FolderOpenResult {
    pub intent: String,
    pub status: FolderWorkStatus,
    pub tab: Option<TabId>,
    pub error: Option<crate::ApiError>,
    pub connection_attempt: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FolderCompletionRow {
    pub name: String,
    pub destination: ResolvedFolderDestination,
}

/// At most 200 rows and 4,096 scanned entries. Incomplete never means no match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FolderCompletionWindow {
    pub intent: String,
    pub generation: u64,
    pub text: String,
    pub status: FolderWorkStatus,
    pub rows: Vec<FolderCompletionRow>,
    pub scanned: u32,
    pub incomplete: bool,
    pub error: Option<crate::ApiError>,
}
