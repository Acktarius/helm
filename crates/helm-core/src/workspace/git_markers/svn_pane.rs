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

pub(super) fn svn_index(root: &Path, cancel: &AtomicBool) -> io::Result<MarkerIndex> {
    let changes = svn::pane_changes(root, cancel).map_err(io::Error::other)?;
    Ok(MarkerIndex::from_paths(
        root,
        changes.iter().filter_map(|row| {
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
    ))
}

pub(super) fn svn_window(
    scan: ScanState<'_, MarkerIndex>,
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
            match index?.lookup_svn(path, name.as_ref()?.as_os_str(), row.is_dir)? {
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
        reason: reason.map(str::to_owned),
        markers,
    }
}
