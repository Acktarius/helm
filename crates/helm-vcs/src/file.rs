//! Read-only Git readers for one file: blob versions, history and blame.
//!
//! Every reader runs the installed Git without a shell, with literal
//! pathspecs, through the same cancellable runner as the status scan.

use std::collections::HashMap;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::AtomicBool;

use crate::{git, git_with_input};

/// Largest blob Helm reads for a diff or a historical view.
pub const MAX_BLOB_BYTES: u64 = 32 * 1024 * 1024;

/// Commits per history page.
pub const HISTORY_PAGE: usize = 50;

/// Which stored version of a file to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Revision<'a> {
    Head,
    Index,
    Commit(&'a str),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Blob {
    /// The revision has no file at this path.
    Missing,
    Bytes(Vec<u8>),
    /// Above the cap; the content was not read.
    TooLarge {
        size: u64,
    },
}

/// Read one version of `path` (relative to the worktree `root`).
pub fn read_blob(
    root: &Path,
    path: &Path,
    revision: Revision<'_>,
    cap: u64,
    cancel: &AtomicBool,
) -> io::Result<Blob> {
    let spec = git_path(path)?;
    let oid = match revision {
        Revision::Index => index_oid(root, &spec, cancel)?,
        Revision::Head => tree_oid(root, "HEAD", &spec, cancel)?,
        Revision::Commit(commit) => tree_oid(root, &checked_oid(commit)?, &spec, cancel)?,
    };
    let Some(oid) = oid else {
        return Ok(Blob::Missing);
    };
    let size = git(root, &["cat-file", "-s", &oid], cancel)?;
    let size: u64 = std::str::from_utf8(&size)
        .ok()
        .and_then(|text| text.trim().parse().ok())
        .ok_or_else(|| invalid("Git reported an unreadable blob size"))?;
    if size > cap {
        return Ok(Blob::TooLarge { size });
    }
    // ponytail: the size is known and capped, so the blob is read whole.
    let bytes = git(root, &["cat-file", "blob", &oid], cancel)?;
    if bytes.len() as u64 != size {
        return Err(invalid("Git returned a blob of an unexpected size"));
    }
    Ok(Blob::Bytes(bytes))
}

fn index_oid(root: &Path, spec: &str, cancel: &AtomicBool) -> io::Result<Option<String>> {
    let out = git(
        root,
        &["--literal-pathspecs", "ls-files", "-s", "-z", "--", spec],
        cancel,
    )?;
    let mut found = None;
    for record in out.split(|&byte| byte == 0).filter(|r| !r.is_empty()) {
        // `<mode> <oid> <stage>\t<path>`
        let (meta, name) = split_once(record, b'\t').ok_or_else(|| invalid("Bad index record"))?;
        if name != spec.as_bytes() {
            continue;
        }
        let mut fields = meta.split(|&byte| byte == b' ');
        let (Some(_mode), Some(oid), Some(stage)) = (fields.next(), fields.next(), fields.next())
        else {
            return Err(invalid("Bad index record"));
        };
        if stage != b"0" {
            return Err(io::Error::other(
                "This file has a merge conflict. Resolve the conflict first.",
            ));
        }
        found = Some(checked_oid(&String::from_utf8_lossy(oid))?);
    }
    Ok(found)
}

fn tree_oid(root: &Path, rev: &str, spec: &str, cancel: &AtomicBool) -> io::Result<Option<String>> {
    let out = match git(
        root,
        &["--literal-pathspecs", "ls-tree", "-z", rev, "--", spec],
        cancel,
    ) {
        Ok(out) => out,
        // An unborn branch has no HEAD tree: every file is missing there.
        Err(_) if rev == "HEAD" && !has_head(root, cancel)? => return Ok(None),
        Err(error) => return Err(error),
    };
    for record in out.split(|&byte| byte == 0).filter(|r| !r.is_empty()) {
        // `<mode> <type> <oid>\t<path>`
        let (meta, name) = split_once(record, b'\t').ok_or_else(|| invalid("Bad tree record"))?;
        if name != spec.as_bytes() {
            continue;
        }
        let mut fields = meta.split(|&byte| byte == b' ');
        let (Some(_mode), Some(kind), Some(oid)) = (fields.next(), fields.next(), fields.next())
        else {
            return Err(invalid("Bad tree record"));
        };
        if kind != b"blob" {
            return Err(io::Error::other(
                "This path is not a file in that revision.",
            ));
        }
        return checked_oid(&String::from_utf8_lossy(oid)).map(Some);
    }
    Ok(None)
}

fn has_head(root: &Path, cancel: &AtomicBool) -> io::Result<bool> {
    let out = git_with_input(
        root,
        &["rev-parse", "--verify", "-q", "HEAD"],
        cancel,
        None,
        Some(1),
    )?;
    Ok(!out.is_empty())
}

/// One commit that touched the followed file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryCommit {
    pub oid: String,
    /// First parent, or `None` for a root commit.
    pub parent: Option<String>,
    pub author: String,
    /// Author time, seconds since the Unix epoch.
    pub time: i64,
    pub summary: String,
    /// The file's path in this commit.
    pub path: PathBuf,
    /// The file's path in the parent (differs after a rename).
    pub parent_path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryPage {
    pub commits: Vec<HistoryCommit>,
    pub has_more: bool,
}

/// One page of `git log --follow` for `path`. `after` resumes below the last
/// commit of the previous page. `--skip` is not used: Git applies it before
/// following a rename, which loses the older commits.
pub fn history(
    root: &Path,
    path: &Path,
    after: Option<&HistoryCommit>,
    limit: usize,
    cancel: &AtomicBool,
) -> io::Result<HistoryPage> {
    let (start, spec) = match after {
        Some(last) => (checked_oid(&last.oid)?, git_path(&last.path)?),
        None => ("HEAD".to_owned(), git_path(path)?),
    };
    if after.is_none() && !has_head(root, cancel)? {
        return Ok(HistoryPage {
            commits: Vec::new(),
            has_more: false,
        });
    }
    // The resumed walk repeats its starting commit; one more detects a next page.
    let count = limit + usize::from(after.is_some()) + 1;
    let out = git(
        root,
        &[
            "--literal-pathspecs",
            "log",
            "--follow",
            "-z",
            "-M",
            "--name-status",
            "--format=%x1e%H%x00%P%x00%an%x00%at%x00%s",
            &format!("--max-count={count}"),
            &start,
            "--",
            &spec,
        ],
        cancel,
    )?;
    let mut commits = parse_history(&out, Path::new(&spec))?;
    if after.is_some() && !commits.is_empty() {
        commits.remove(0);
    }
    let has_more = commits.len() > limit;
    commits.truncate(limit);
    Ok(HistoryPage { commits, has_more })
}

fn parse_history(out: &[u8], start: &Path) -> io::Result<Vec<HistoryCommit>> {
    let mut path = start.to_owned();
    let mut commits = Vec::new();
    for record in out.split(|&byte| byte == 0x1e).filter(|r| !r.is_empty()) {
        let mut fields = record.split(|&byte| byte == 0);
        let mut next = || {
            fields
                .next()
                .map(|field| String::from_utf8_lossy(field).into_owned())
                .ok_or_else(|| invalid("Bad history record"))
        };
        let oid = checked_oid(&next()?)?;
        let parent = next()?
            .split(' ')
            .next()
            .filter(|p| !p.is_empty())
            .map(str::to_owned);
        let author = next()?;
        let time = next()?.parse().map_err(|_| invalid("Bad commit time"))?;
        let summary = next()?;
        let rest: Vec<String> = std::iter::from_fn(|| next().ok()).collect();
        let rest: Vec<&str> = rest
            .iter()
            .map(|field| field.trim_start_matches('\n'))
            .filter(|field| !field.is_empty())
            .collect();
        // `M path`, `A path`, `D path`, or `R100 old new` / `C75 old new`.
        let parent_path = match rest.as_slice() {
            [status, old, new, ..] if status.starts_with(['R', 'C']) => {
                path = PathBuf::from(new);
                PathBuf::from(old)
            }
            [_, name, ..] => {
                path = PathBuf::from(name);
                path.clone()
            }
            _ => path.clone(),
        };
        commits.push(HistoryCommit {
            oid,
            parent,
            author,
            time,
            summary,
            path: path.clone(),
            parent_path: parent_path.clone(),
        });
        path = parent_path;
    }
    Ok(commits)
}

/// The commit that last changed one line of the working-tree file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlameLine {
    /// One-based line number in the working-tree file.
    pub line: u32,
    pub oid: String,
    pub author: String,
    pub time: i64,
    pub summary: String,
}

/// Blame lines `start..=end` (one-based) of the working-tree file.
pub fn blame(
    root: &Path,
    path: &Path,
    start: u32,
    end: u32,
    cancel: &AtomicBool,
) -> io::Result<Vec<BlameLine>> {
    if start == 0 || end < start {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Blame needs a line range starting at 1.",
        ));
    }
    let out = git(
        root,
        &[
            "blame",
            "--porcelain",
            "-L",
            &format!("{start},{end}"),
            "--",
            &git_path(path)?,
        ],
        cancel,
    )?;
    parse_blame(&out)
}

fn parse_blame(out: &[u8]) -> io::Result<Vec<BlameLine>> {
    #[derive(Default, Clone)]
    struct Info {
        author: String,
        time: i64,
        summary: String,
    }
    let mut infos: HashMap<String, Info> = HashMap::new();
    let mut lines = Vec::new();
    let mut current: Option<(String, u32)> = None;
    for raw in out.split(|&byte| byte == b'\n') {
        if raw.first() == Some(&b'\t') {
            // Content line: closes the current header block.
            let (oid, line) = current.take().ok_or_else(|| invalid("Bad blame record"))?;
            let info = infos.get(&oid).cloned().unwrap_or_default();
            lines.push(BlameLine {
                line,
                oid,
                author: info.author,
                time: info.time,
                summary: info.summary,
            });
            continue;
        }
        let text = String::from_utf8_lossy(raw);
        let text = text.trim_end_matches('\r');
        if current.is_none() {
            if text.is_empty() {
                continue;
            }
            // `<oid> <original line> <final line> [<group size>]`
            let mut fields = text.split(' ');
            let oid = checked_oid(fields.next().unwrap_or_default())?;
            let line = fields
                .nth(1)
                .and_then(|line| line.parse().ok())
                .ok_or_else(|| invalid("Bad blame header"))?;
            infos.entry(oid.clone()).or_default();
            current = Some((oid, line));
            continue;
        }
        let Some((oid, _)) = &current else { continue };
        let info = infos.entry(oid.clone()).or_default();
        if let Some(author) = text.strip_prefix("author ") {
            info.author = author.to_owned();
        } else if let Some(time) = text.strip_prefix("author-time ") {
            info.time = time.parse().unwrap_or_default();
        } else if let Some(summary) = text.strip_prefix("summary ") {
            info.summary = summary.to_owned();
        }
    }
    Ok(lines)
}

/// Git's `/`-separated spelling of a worktree-relative path.
pub fn git_path(path: &Path) -> io::Result<String> {
    let mut parts = Vec::new();
    for component in path.components() {
        let Component::Normal(name) = component else {
            return Err(invalid("Git paths must be relative to the worktree"));
        };
        parts.push(
            name.to_str()
                .ok_or_else(|| invalid("Git paths must be valid Unicode here"))?,
        );
    }
    if parts.is_empty() {
        return Err(invalid("Git paths must name a file"));
    }
    Ok(parts.join("/"))
}

fn checked_oid(oid: &str) -> io::Result<String> {
    if (oid.len() == 40 || oid.len() == 64) && oid.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        Ok(oid.to_owned())
    } else {
        Err(invalid("Git returned an unexpected object name"))
    }
}

fn split_once(bytes: &[u8], separator: u8) -> Option<(&[u8], &[u8])> {
    let at = bytes.iter().position(|&byte| byte == separator)?;
    Some((&bytes[..at], &bytes[at + 1..]))
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
