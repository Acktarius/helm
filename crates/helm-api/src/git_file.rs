//! Read-only Git views of one file: staged/unstaged diffs, history and blame.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::DiffWindowAnswer;

/// Most commits returned by one [`crate::Query::GitFileHistory`] page.
pub const MAX_GIT_HISTORY_ROWS: usize = 50;

/// Most lines one [`crate::Command::BlameGitFile`] request may cover.
pub const MAX_GIT_BLAME_LINES: u32 = 500;

/// Which side of a changed file to compare.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GitDiffKind {
    /// `HEAD` to the index: what the next commit contains.
    Staged,
    /// The index to the file on disk: edits not staged yet.
    Unstaged,
}

/// Answer to [`crate::Query::QuickViewGitDiff`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct QuickViewGitDiff {
    /// The diff the user chose, or `None` for the normal preview.
    pub kind: Option<GitDiffKind>,
    /// Diffs the cursor file offers. Empty when Git is off, the file has no
    /// changes, or its Git status is not known yet.
    pub available: Vec<GitDiffKind>,
    /// The diff of the cursor file. `None` means show the normal preview.
    pub window: Option<DiffWindowAnswer>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct GitHistoryCommit {
    pub oid: String,
    /// First parent; `None` for a root commit.
    pub parent: Option<String>,
    pub author: String,
    /// Author time in seconds since the Unix epoch.
    pub time: i64,
    pub summary: String,
    /// The file's worktree-relative path in this commit.
    pub path: String,
    /// The file's path in the parent commit (differs after a rename).
    pub parent_path: String,
}

/// Answer to [`crate::Query::GitFileHistory`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum GitFileHistoryPage {
    Disabled,
    Closed,
    Pending,
    Unavailable(String),
    Ready {
        /// Worktree-relative path the history was opened for.
        file: String,
        /// Changes when another file's history opens; commands echo it.
        generation: u64,
        /// Commits loaded so far.
        total: usize,
        commits: Vec<GitHistoryCommit>,
        /// More commits exist beyond `total`.
        has_more: bool,
        /// A further page is loading.
        loading: bool,
        error: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct GitBlameLine {
    /// One-based line in the file on disk.
    pub line: u32,
    /// All zeros for lines not committed yet.
    pub oid: String,
    pub author: String,
    /// Author time in seconds since the Unix epoch.
    pub time: i64,
    pub summary: String,
}

/// Answer to [`crate::Query::GitBlame`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum GitBlameAnswer {
    Disabled,
    /// No blame was requested, or it was cancelled.
    Idle,
    Pending,
    Unavailable(String),
    Ready {
        /// Worktree-relative path.
        file: String,
        start: u32,
        end: u32,
        lines: Vec<GitBlameLine>,
    },
}
