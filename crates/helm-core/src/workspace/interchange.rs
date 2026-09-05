//! Explicit file handoffs. Only lexical path conversion runs under the workspace lock.
use super::Workspace;
use crate::{CoreError, Result};
use helm_api::{
    FileDestination, FileExport, FileExportEntry, FileTransferIntent, PaneSide, TabId, VPathRepr,
    MAX_FILE_HANDOFF_BYTES, MAX_FILE_HANDOFF_ENTRIES,
};
use helm_vfs::{VPath, VfsProvider};

fn refused(reason: impl Into<String>) -> CoreError {
    CoreError::InvalidArguments {
        id: "file.handoff".into(),
        message: reason.into(),
    }
}

fn check_count(count: usize) -> Result<()> {
    if count == 0 {
        return Err(CoreError::NothingChosen);
    }
    if count > MAX_FILE_HANDOFF_ENTRIES {
        return Err(refused(
            "File handoff exceeds the entry limit; choose a smaller batch",
        ));
    }
    Ok(())
}

/// JSON string length, including escaping and quotes, without allocating.
fn text_bytes(text: &str) -> usize {
    text.bytes().fold(2usize, |sum, byte| {
        sum.saturating_add(match byte {
            b'"' | b'\\' | b'\n' | b'\r' | b'\t' | 8 | 12 => 2,
            0..=31 => 6,
            _ => 1,
        })
    })
}

fn add_bytes(bytes: &mut usize, extra: usize) -> Result<()> {
    *bytes = bytes.saturating_add(extra);
    if *bytes > MAX_FILE_HANDOFF_BYTES {
        return Err(refused(
            "File handoff exceeds the byte limit; choose a smaller batch",
        ));
    }
    Ok(())
}

fn exact_path(path: &VPath) -> Result<VPathRepr> {
    if path
        .segments()
        .iter()
        .any(|part| part.as_os_str().to_str().is_none())
    {
        return Err(refused("This path cannot be represented exactly as UTF-8"));
    }
    let repr = path.to_string();
    if !VPath::parse(&repr).is_ok_and(|parsed| parsed == *path) {
        return Err(refused(
            "This path cannot be represented exactly by the file API",
        ));
    }
    Ok(repr.into())
}

impl Workspace {
    /// Registry/headless capture uses the same atomic export as addressed UI requests.
    ///
    /// Deliberately `&self`, and deliberately NOT routed through
    /// [`Workspace::query_list_window`]. That entry point is the *panel poll*:
    /// it runs `Tab::sync_enumeration_epoch`, which reconciles a watch
    /// `Rescan` by rebinding the cursor from its saved basename. Calling it
    /// here made a file command perform a reconcile the user never asked for,
    /// so `file.copy_path` answered `Ok` for a cursor id a rescan had
    /// superseded while `Query::CursorPath` — which reads through
    /// `Tab::cursor_row_within_epoch` without reconciling — still reported
    /// absence. A command and a query that disagree about which entry the
    /// cursor is on is exactly the aliasing hazard of finding F60 (ADR-0011),
    /// and the command-registry spec requires `file.copy_path` to "refuse an
    /// absent or stale chosen set".
    ///
    /// So the source and generation the export must agree with are read from
    /// the tab as it stands. `Tab::export_names` still checks them, plus the
    /// tab's enumeration epoch, under the listing lock — which is what turns a
    /// superseded cursor into [`CoreError::NothingChosen`] here. The reconcile
    /// stays where it belongs: the panel poll, and the next cursor command
    /// (`Workspace::active_tab_mut`), which is what makes the refusal
    /// transient rather than a dead pane.
    pub(crate) fn capture_clipboard_files(&self, require_native: bool) -> Result<FileExport> {
        let pane = self.active_side();
        let tab = self.column(pane).active();
        let tab_id = tab.id();
        // Mirrors `Self::export_files`' own branch, so the window this capture
        // addresses and the listing that export reads are the same one.
        let window = match (tab.find_view(), self.find_session.as_ref()) {
            (Some(_), Some(session)) => session.query_window(0, 0),
            (Some(_), None) => return Err(CoreError::NothingChosen),
            (None, _) => tab.query_window(0, 0),
        };
        self.export_files(
            window.source_id,
            pane,
            tab_id,
            window.generation,
            None,
            require_native,
        )
    }

    pub(crate) fn export_files(
        &self,
        source_id: u64,
        pane: PaneSide,
        tab_id: TabId,
        generation: u64,
        fallback_index: Option<u64>,
        require_native: bool,
    ) -> Result<FileExport> {
        let tab = self.column(pane).active();
        if tab.id() != tab_id {
            return Err(refused("The source tab changed; select the files again"));
        }
        let (base, names) = if let Some(view) = tab.find_view() {
            let session = self.find_session.as_ref().ok_or(CoreError::NothingChosen)?;
            let index = fallback_index
                .map(usize::try_from)
                .transpose()
                .map_err(|_| CoreError::NothingChosen)?
                .unwrap_or(view.cursor);
            let path =
                session.export_path(source_id, generation, index, fallback_index.is_none())?;
            let name = path
                .segments()
                .last()
                .cloned()
                .ok_or(CoreError::NothingChosen)?;
            let base = VPath::from_segments(path.segments()[..path.segments().len() - 1].to_vec());
            (base, vec![name])
        } else {
            // Bound the chosen set BEFORE collecting its ids or names.
            let count = if tab.selection().is_empty() {
                1
            } else {
                tab.selection().len()
            };
            check_count(count)?;
            let ids: Vec<_> = if !tab.selection().is_empty() {
                tab.selection().iter().copied().collect()
            } else if fallback_index.is_none() {
                tab.cursor().into_iter().collect()
            } else {
                Vec::new()
            };
            let mut names = tab.export_names(source_id, generation, &ids, fallback_index)?;
            names.sort();
            (tab.path().clone(), names)
        };
        let directory = exact_path(tab.path())?;
        // Includes envelope, scalar fields and punctuation. Every repeated path
        // and escaped name is charged below, before retaining another entry.
        let mut bytes = 256;
        add_bytes(&mut bytes, text_bytes(directory.as_str()))?;
        let mut entries = Vec::with_capacity(names.len());
        for name in names {
            let mut path = base.clone();
            path.push(name.clone());
            let text = name
                .as_os_str()
                .to_str()
                .ok_or_else(|| refused("This filename cannot be represented exactly as UTF-8"))?;
            let repr = exact_path(&path)?;
            let native = match self.mounts.project_os_path(&path) {
                Ok(native) if native.is_absolute() => Some(native),
                Ok(_) | Err(_) if !require_native => None,
                Ok(_) | Err(_) => return Err(refused("This provider has no native file path; copy the files to a local directory first")),
            };
            let os_path = native
                .as_ref()
                .map(|path| {
                    path.to_str().ok_or_else(|| {
                        refused("This native path cannot be represented exactly as UTF-8")
                    })
                })
                .transpose()?;
            add_bytes(&mut bytes, 64)?;
            add_bytes(&mut bytes, text_bytes(text))?;
            add_bytes(&mut bytes, text_bytes(repr.as_str()))?;
            add_bytes(&mut bytes, os_path.map_or(4, text_bytes))?;
            entries.push(FileExportEntry {
                name: text.into(),
                path: repr,
                os_path: os_path.map(str::to_owned),
            });
        }
        Ok(FileExport {
            source_id,
            pane,
            tab: tab_id,
            generation,
            directory,
            entries,
        })
    }

    pub(crate) fn import_files_request(
        &self,
        destination: FileDestination,
        sources: Vec<String>,
        intent: FileTransferIntent,
    ) -> Result<helm_ops::JobRequest> {
        check_count(sources.len())?;
        let tab = self.column(destination.pane).active();
        if tab.id() != destination.tab
            || exact_path(tab.path())? != destination.path
            || tab.find_view().is_some()
        {
            return Err(refused(
                "The destination tab or directory changed; paste again in the intended directory",
            ));
        }
        let mut bytes = 256;
        add_bytes(&mut bytes, text_bytes(destination.path.as_str()))?;
        let mut paths = Vec::with_capacity(sources.len());
        for source in sources {
            add_bytes(&mut bytes, text_bytes(&source).saturating_add(1))?;
            if source.contains('\0') {
                return Err(refused("Native file paths must not contain NUL"));
            }
            let native = std::path::Path::new(&source);
            let path = VPath::from_os_path(native).map_err(|_| {
                refused("Supply absolute native file paths, without URLs or '.'/'..' components")
            })?;
            // Verify the inverse mapping: a virtual mount or fixture root must
            // never reinterpret an incoming physical path as another file.
            let mapped = self.mounts.project_os_path(&path).map_err(|_| {
                refused("The imported path is not accessible through a native provider")
            })?;
            if !VPath::from_os_path(&mapped).is_ok_and(|physical| physical == path) {
                return Err(refused(
                    "The imported native path maps to a different file in this workspace",
                ));
            }
            paths.push(path);
        }
        paths.sort_by(|a, b| a.segments().cmp(b.segments()));
        paths.dedup();
        let dest_dir = tab.path().clone();
        Ok(match intent {
            FileTransferIntent::Copy => helm_ops::JobRequest::Copy {
                sources: paths,
                destination: dest_dir,
            },
            FileTransferIntent::Move => helm_ops::JobRequest::Move {
                sources: paths,
                destination: dest_dir,
            },
        })
    }
}
