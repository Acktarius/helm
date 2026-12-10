use super::{invalid_data, read_xml_text, run, Error, Output};
use quick_xml::{events::BytesStart, events::Event, name::QName, Reader, XmlVersion};
use std::collections::HashMap;
use std::ops::RangeInclusive;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::SystemTime;

const MAX_ROWS: usize = 50_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// Path relative to the scanned working copy, even for an external.
    pub path: PathBuf,
    pub working_copy_root: PathBuf,
    pub item: String,
    pub props: String,
    pub tree_conflicted: bool,
    pub switched: bool,
    pub external: bool,
    pub wc_locked: bool,
    pub local_lock: bool,
    pub revision: Option<u64>,
    pub repository: Option<RepositoryStatus>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryStatus {
    pub item: String,
    pub props: String,
    pub lock_owner: Option<String>,
}

impl RepositoryStatus {
    pub fn out_of_date(&self) -> bool {
        self.item != "none" || self.props != "none"
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Status {
    pub working_copy_root: PathBuf,
    pub repository_url: String,
    /// Revisions observed on the root and the reported rows of this working copy.
    pub revision_range: RangeInclusive<u64>,
    pub changes: Vec<Change>,
    pub partial: bool,
}

#[derive(Debug)]
pub struct ServerCheck {
    pub checked_at: SystemTime,
    pub changes: Vec<Change>,
    pub partial: bool,
}

pub fn server_check(root: &Path, cancel: &AtomicBool) -> Result<ServerCheck, Error> {
    server_check_with(root, cancel, run)
}

pub(super) fn server_check_with(
    root: &Path,
    cancel: &AtomicBool,
    run: impl FnOnce(&Path, &[&str], &AtomicBool) -> Result<Output, Error>,
) -> Result<ServerCheck, Error> {
    let output = run(root, &["status", "--xml", "-u"], cancel).map_err(|error| {
        let Error::Command(message) = error else {
            return error;
        };
        if message
            .lines()
            .any(|line| line.starts_with("svn: E170001:") || line.starts_with("svn: E215004:"))
        {
            Error::AuthenticationFailed(message)
        } else {
            Error::Server(message)
        }
    })?;
    let checked_at = SystemTime::now();
    let parsed = parse_status(&output.bytes, output.truncated, root, MAX_ROWS)?;
    Ok(ServerCheck {
        checked_at,
        changes: parsed.changes,
        partial: parsed.partial,
    })
}

/// Offline status for pane decorations. Each working copy owns its scan,
/// including externals when opened as separate panes.
pub fn pane_changes(root: &Path, cancel: &AtomicBool) -> Result<Vec<Change>, Error> {
    let output = run(
        root,
        &["status", "--xml", "--ignore-externals", "--no-ignore"],
        cancel,
    )?;
    let parsed = parse_status(&output.bytes, output.truncated, root, MAX_ROWS)?;
    if parsed.partial {
        return Err(invalid_data("SVN returned an incomplete working-copy scan"));
    }
    Ok(parsed.changes)
}

pub fn scan(root: &Path, cancel: &AtomicBool) -> Result<Status, Error> {
    let (repository_url, root_revision) = repository_info(root, cancel)?;
    let output = run(root, &["status", "--xml"], cancel)?;
    let parsed = parse_status(&output.bytes, output.truncated, root, MAX_ROWS)?;
    let (min, max) = parsed
        .changes
        .iter()
        .filter(|row| row.working_copy_root == root && !row.external)
        .filter_map(|row| row.revision)
        .fold((root_revision, root_revision), |(min, max), revision| {
            (min.min(revision), max.max(revision))
        });
    Ok(Status {
        working_copy_root: root.to_owned(),
        repository_url,
        revision_range: min..=max,
        changes: parsed.changes,
        partial: parsed.partial,
    })
}

fn repository_info(root: &Path, cancel: &AtomicBool) -> Result<(String, u64), Error> {
    let output = run(root, &["info", "--xml"], cancel)?;
    let mut reader = Reader::from_reader(output.bytes.as_slice());
    let mut revision = None;
    loop {
        match reader.read_event().map_err(invalid_data)? {
            Event::Start(element) if element.name() == QName(b"entry") => {
                revision = attribute(&element, b"revision")?
                    .map(|value| value.parse())
                    .transpose()
                    .map_err(invalid_data)?;
            }
            Event::Start(element) if element.name() == QName(b"url") => {
                let url = read_xml_text(&mut reader, element.name())?;
                let revision = revision.ok_or_else(|| invalid_data("SVN info has no revision"))?;
                return Ok((url, revision));
            }
            Event::Eof => return Err(invalid_data("SVN info has no URL")),
            _ => {}
        }
    }
}

pub(super) struct Parsed {
    pub changes: Vec<Change>,
    pub partial: bool,
}

pub(super) fn parse_status(
    bytes: &[u8],
    truncated: bool,
    root: &Path,
    max_rows: usize,
) -> Result<Parsed, Error> {
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().expand_empty_elements = true;
    let mut changes = Vec::new();
    let mut partial = truncated;
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) if element.name() == QName(b"entry") => {
                if changes.len() == max_rows {
                    partial = true;
                    break;
                }
                match read_entry(&mut reader, &element) {
                    Ok(row) => changes.push(row),
                    Err(_) if truncated && reader.buffer_position() == bytes.len() as u64 => break,
                    Err(error) => return Err(error),
                }
            }
            Ok(Event::End(element)) if element.name() == QName(b"status") => break,
            Ok(Event::Eof) | Err(_)
                if truncated && reader.buffer_position() == bytes.len() as u64 =>
            {
                break;
            }
            Ok(Event::Eof) => return Err(invalid_data("Incomplete SVN status XML")),
            Err(error) => return Err(invalid_data(error)),
            _ => {}
        }
    }
    // SVN 1.14 emits external children in the enclosing target, and can emit
    // changelist entries after that target. Use their nearest boundary path.
    let mut external_roots: HashMap<_, Option<usize>> = changes
        .iter()
        .filter(|row| row.item == "external")
        .map(|row| (row.path.clone(), None))
        .collect();
    let mut rows = Vec::with_capacity(changes.len());
    for mut row in changes {
        let is_boundary = row.item == "external";
        row.working_copy_root = row
            .path
            .ancestors()
            .skip(usize::from(is_boundary))
            .find(|path| external_roots.contains_key(*path))
            .map_or_else(|| root.to_owned(), |path| root.join(path));
        if let Some(index) = external_roots.get_mut(&row.path) {
            row.external = true;
            // A changed external root can have both a boundary and a status entry.
            if let Some(index) = *index {
                if !is_boundary {
                    rows[index] = row;
                }
                continue;
            }
            *index = Some(rows.len());
        }
        rows.push(row);
    }
    Ok(Parsed {
        changes: rows,
        partial,
    })
}

fn read_entry(reader: &mut Reader<&[u8]>, entry: &BytesStart<'_>) -> Result<Change, Error> {
    let path = PathBuf::from(
        attribute(entry, b"path")?.ok_or_else(|| invalid_data("SVN entry has no path"))?,
    );
    if path != Path::new(".")
        && (path.as_os_str().is_empty()
            || !path
                .components()
                .all(|part| matches!(part, Component::Normal(_))))
    {
        return Err(invalid_data("SVN status entry must have a relative path"));
    }
    let mut row = Change {
        path,
        working_copy_root: PathBuf::new(),
        item: String::new(),
        props: String::new(),
        tree_conflicted: false,
        switched: false,
        external: false,
        wc_locked: false,
        local_lock: false,
        revision: None,
        repository: None,
    };
    let mut in_wc_status = false;
    let mut in_repos_status = false;
    let mut in_lock = false;
    loop {
        match reader.read_event().map_err(invalid_data)? {
            Event::Start(element) if element.name() == QName(b"wc-status") => {
                in_wc_status = true;
                for attribute in element.attributes() {
                    let attribute = attribute.map_err(invalid_data)?;
                    let value = attribute
                        .normalized_value(XmlVersion::Explicit1_0)
                        .map_err(invalid_data)?;
                    match attribute.key.as_ref() {
                        b"item" => row.item = value.into_owned(),
                        b"props" => row.props = value.into_owned(),
                        b"tree-conflicted" => row.tree_conflicted = value == "true",
                        b"switched" => row.switched = value == "true",
                        b"file-external" => row.external = value == "true",
                        b"wc-locked" => row.wc_locked = value == "true",
                        b"revision" if value != "-1" => {
                            row.revision = Some(value.parse().map_err(invalid_data)?);
                        }
                        _ => {}
                    }
                }
            }
            Event::Start(element) if element.name() == QName(b"repos-status") => {
                in_repos_status = true;
                let item = attribute(&element, b"item")?
                    .ok_or_else(|| invalid_data("SVN repository status has no item state"))?;
                let props = attribute(&element, b"props")?
                    .ok_or_else(|| invalid_data("SVN repository status has no property state"))?;
                row.repository = Some(RepositoryStatus {
                    item,
                    props,
                    lock_owner: None,
                });
            }
            Event::Start(element) if element.name() == QName(b"lock") => in_lock = true,
            Event::Start(element)
                if element.name() == QName(b"token") && in_wc_status && in_lock =>
            {
                row.local_lock = !read_xml_text(reader, element.name())?.is_empty();
            }
            Event::Start(element)
                if element.name() == QName(b"owner") && in_repos_status && in_lock =>
            {
                let owner = read_xml_text(reader, element.name())?;
                if let Some(repository) = &mut row.repository {
                    repository.lock_owner = Some(owner);
                }
            }
            Event::End(element) if element.name() == QName(b"lock") => in_lock = false,
            Event::End(element) if element.name() == QName(b"wc-status") => in_wc_status = false,
            Event::End(element) if element.name() == QName(b"repos-status") => {
                in_repos_status = false
            }
            Event::End(element) if element.name() == QName(b"entry") => {
                if row.item.is_empty() || row.props.is_empty() {
                    return Err(invalid_data("SVN entry has no working-copy status"));
                }
                return Ok(row);
            }
            Event::Eof => return Err(invalid_data("Incomplete SVN status entry")),
            _ => {}
        }
    }
}

fn attribute(element: &BytesStart<'_>, name: &[u8]) -> Result<Option<String>, Error> {
    element
        .try_get_attribute(name)
        .map_err(invalid_data)?
        .map(|attribute| {
            attribute
                .normalized_value(XmlVersion::Explicit1_0)
                .map(|value| value.into_owned())
                .map_err(invalid_data)
        })
        .transpose()
}
