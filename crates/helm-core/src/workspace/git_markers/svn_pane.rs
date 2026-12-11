use helm_api::{GitScanState, Row, SvnMarker, SvnWindow};
use helm_vcs::{svn, EntryMarker, MarkerIndex, ScanState};
use helm_vfs::VfsName;
use std::{io, path::Path, sync::atomic::AtomicBool};

fn letter(state: &str) -> u8 {
    match state {
        "normal" | "none" => b' ',
        "merged" => b'G',
        "modified" => b'M',
        "added" => b'A',
        "deleted" => b'D',
        "replaced" => b'R',
        "conflicted" => b'C',
        "unversioned" => b'?',
        "ignored" => b'I',
        "external" => b'X',
        "missing" => b'!',
        "incomplete" => b'B',
        "obstructed" => b'~',
        _ => b'*',
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct SvnPaneIndex {
    pub(super) repository_url: String,
    pub(super) branch: Option<String>,
    pub(super) revision: u64,
    pub(super) markers: MarkerIndex,
}

pub(super) fn svn_index(root: &Path, cancel: &AtomicBool) -> io::Result<SvnPaneIndex> {
    let status = svn::pane_status(root, cancel).map_err(io::Error::other)?;
    let markers = MarkerIndex::from_paths(
        root,
        status.changes.iter().filter_map(|row| {
            let mut content = letter(&row.item);
            if content == b' ' {
                content = if row.external {
                    b'X'
                } else if row.switched {
                    b'S'
                } else if row.local_lock {
                    b'K'
                } else {
                    b' '
                };
            }
            let props = letter(&row.props);
            (content != b' ' || props != b' ' || row.tree_conflicted).then_some((
                row.path.as_path(),
                [content, props],
                row.tree_conflicted,
            ))
        }),
    );
    Ok(SvnPaneIndex {
        repository_url: status.repository_url,
        branch: status.branch,
        revision: status.revision,
        markers,
    })
}

pub(super) fn svn_window(
    scan: ScanState<'_, SvnPaneIndex>,
    path: &Path,
    rows: &[Row],
    names: &[Option<VfsName>],
) -> SvnWindow {
    let (state, reason, index) = match scan {
        ScanState::Pending => (GitScanState::Pending, None, None),
        ScanState::Unavailable(reason) => (GitScanState::Unavailable, Some(reason), None),
        ScanState::Ready {
            status,
            refreshing,
            error,
        } => {
            let state = if refreshing {
                GitScanState::Refreshing
            } else if error.is_some() {
                GitScanState::Stale
            } else {
                GitScanState::Current
            };
            (state, error, Some(status))
        }
    };
    let markers = rows
        .iter()
        .zip(names)
        .map(|(row, name)| {
            match index?
                .markers
                .lookup_svn(path, name.as_ref()?.as_os_str(), row.is_dir)?
            {
                EntryMarker::Folder {
                    changed_descendants,
                } => Some(SvnMarker::Folder {
                    changed_descendants,
                }),
                EntryMarker::Change { markers, conflict } => Some(SvnMarker::Change {
                    content: char::from(markers[0]),
                    properties: char::from(markers[1]),
                    tree_conflicted: conflict,
                }),
            }
        })
        .collect();
    SvnWindow {
        state,
        branch: index.and_then(|entry| entry.branch.clone()),
        revision: index.map(|entry| entry.revision),
        repository_url: index.map(|entry| entry.repository_url.clone()),
        reason: reason.map(str::to_owned),
        markers,
    }
}
