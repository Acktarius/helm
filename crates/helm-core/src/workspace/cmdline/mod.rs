//! Command Dock line semantics and captured output.

pub mod classify;
mod complete;
mod history;
pub mod output;
pub mod quote;
pub(in crate::workspace) mod workspace;

fn is_powershell_single_quote(ch: char) -> bool {
    matches!(ch, '\'' | '\u{2018}'..='\u{201b}')
}

#[derive(schemars::JsonSchema, serde::Deserialize)]
pub(crate) struct SubmitArgs {
    pub pane: helm_api::PaneSide,
    pub line: String,
    #[serde(default, alias = "confirmed")]
    pub confirm: bool,
}

#[derive(schemars::JsonSchema, serde::Deserialize)]
pub(crate) struct StopArgs {
    pub run: helm_api::CmdlineRunId,
}

#[derive(schemars::JsonSchema, serde::Deserialize)]
pub(crate) struct ForgetArgs {
    pub line: String,
}

pub(crate) const INSERTS: [(&str, helm_api::CmdlineInsertSource); 3] = [
    ("cmdline.insert_name", helm_api::CmdlineInsertSource::Name),
    ("cmdline.insert_path", helm_api::CmdlineInsertSource::Path),
    (
        "cmdline.insert_dir",
        helm_api::CmdlineInsertSource::Directory,
    ),
];

pub(crate) const UI_ENTRIES: [&str; 3] = [
    "cmdline.focus",
    "cmdline.recall_previous",
    "cmdline.history_open",
];
