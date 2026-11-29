use helm_api::{CompareFilesArgs, DiffWindowAnswer, MAX_DIFF_WINDOW_ROWS};
use helm_vfs::{VPath, VfsName};

use super::Workspace;
use crate::diff::{DiffSession, Input, TextOptions, MAX_TEXT_BYTES};
use crate::{CoreError, PaneSide, Result};

impl Workspace {
    pub(super) fn compare_files(&mut self, args: CompareFilesArgs) -> Result<()> {
        let paths = match (args.left, args.right) {
            (Some(left), Some(right)) => {
                [VPath::parse(left.as_str())?, VPath::parse(right.as_str())?]
            }
            (None, None) => self.default_diff_paths()?,
            _ => return Err(diff_argument("Supply both file paths or omit both.")),
        };
        let limit = args
            .text_limit_bytes
            .map_or(MAX_TEXT_BYTES, |bytes| bytes as usize);
        if limit > MAX_TEXT_BYTES {
            return Err(diff_argument(
                "The text limit cannot exceed 32 MiB per file.",
            ));
        }
        if self
            .retired_diff
            .as_ref()
            .is_some_and(|worker| !worker.is_finished())
        {
            return Err(diff_argument(
                "A previous comparison is still stopping. Try again once its read returns.",
            ));
        }
        let [left, right] = paths;
        let input = |absolute: VPath| {
            let (provider, relative) = self.mounts.resolve(&absolute)?;
            Ok::<_, CoreError>(Input {
                absolute,
                relative,
                provider,
            })
        };
        let session = self.diff_session_id.wrapping_add(1);
        let next = DiffSession::start(
            session,
            [input(left)?, input(right)?],
            TextOptions {
                ignore_whitespace: args.ignore_whitespace,
                ignore_case: args.ignore_case,
            },
            limit,
            self.global_event_sender(),
        )
        .map_err(|error| diff_argument(format!("Could not start comparison: {error}")))?;
        self.retired_diff = self.diff.replace(next).and_then(DiffSession::retire);
        self.diff_session_id = session;
        Ok(())
    }

    pub(super) fn cancel_file_diff(&self) -> Result<()> {
        self.diff.as_ref().ok_or(CoreError::NoDiffSession)?.cancel();
        Ok(())
    }

    pub(crate) fn file_diff_window(&self, offset: u64, len: u32) -> Result<DiffWindowAnswer> {
        Ok(self
            .diff
            .as_ref()
            .ok_or(CoreError::NoDiffSession)?
            .window(offset, len.min(MAX_DIFF_WINDOW_ROWS)))
    }

    fn default_diff_paths(&self) -> Result<[VPath; 2]> {
        let tab = self.active_tab();
        if let Some(view) = self.active_fed_view() {
            if view.state.selected.len() == 2 {
                let hits = view.chosen_hits();
                if let [left, right] = &hits[..] {
                    if !left.is_dir && !right.is_dir {
                        return Ok([left.path.clone(), right.path.clone()]);
                    }
                }
            }
        } else if tab.find_view().is_none() {
            let active = tab.file()?;
            if active.selection().len() == 2 {
                let ids: Vec<_> = active.selection().iter().copied().collect();
                if let Some(mut rows) = active.rows_within_epoch(&ids) {
                    rows.sort_unstable_by(|a, b| a.name.cmp(&b.name));
                    if let [left, right] = &rows[..] {
                        if !left.is_dir && !right.is_dir {
                            return Ok([
                                join(active.path(), &left.name),
                                join(active.path(), &right.name),
                            ]);
                        }
                    }
                }
            }
        }
        let cursor = |side| -> Result<VPath> {
            let tab = self.column(side).active();
            if tab.find_view().is_some() {
                return self
                    .fed_view_of(tab.id())
                    .and_then(|view| view.cursor_hit())
                    .filter(|hit| !hit.is_dir)
                    .map(|hit| hit.path)
                    .ok_or(CoreError::NothingChosen);
            }
            let file = tab.file()?;
            let row = file
                .cursor_row_within_epoch()
                .filter(|row| !row.is_dir)
                .ok_or(CoreError::NothingChosen)?;
            Ok(join(file.path(), &row.name))
        };
        Ok([cursor(PaneSide::Left)?, cursor(PaneSide::Right)?])
    }
}

fn join(root: &VPath, name: &str) -> VPath {
    let mut path = root.clone();
    path.push(VfsName::from(name));
    path
}

fn diff_argument(message: impl Into<String>) -> CoreError {
    CoreError::InvalidArguments {
        id: "compare.files".into(),
        message: message.into(),
    }
}
