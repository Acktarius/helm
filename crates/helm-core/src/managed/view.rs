use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::DateTime;
use helm_api::{
    ManagedCheck, ManagedCheckStatus, ManagedConfigEdit, ManagedFolderGroup, ManagedLeaseState,
    ManagedLocationDraft, ManagedQuarantineRow, ManagedQuarantineWindow, ManagedReportRow,
    ManagedReportWindow, ManagedSize, ManagedVerdict, MANAGED_WINDOW_LIMIT,
};
use helm_platform::process_probe::{OsProcessProbe, ProcessProbe};
use helm_vfs::{LocalProvider, VPath};

use super::config::{invalid, Config, Documents, PORTABLE};
use super::plan::allows_quarantine;
use super::plan_file::{canonicalize, check_git, decide_from_report, probe_facts, walk_candidate};
use super::quarantine_store::QUARANTINE_DIRECTORY;
use super::report::{Inspection, SIZE_BUDGET};
use super::{capture_folder_identity, now, ConfigView, ManagedError, ManagedStore};

pub(crate) struct ManagedInventory {
    groups: BTreeMap<ManagedFolderGroup, Vec<ManagedReportRow>>,
    issues: Vec<String>,
}

pub(crate) struct QuarantineInventory {
    rows: Vec<ManagedQuarantineRow>,
    issues: Vec<String>,
}

impl QuarantineInventory {
    pub(crate) fn window(&self, offset: usize, limit: usize) -> ManagedQuarantineWindow {
        ManagedQuarantineWindow {
            pending: false,
            total: self.rows.len(),
            offset,
            rows: self
                .rows
                .iter()
                .skip(offset)
                .take(limit.min(MANAGED_WINDOW_LIMIT))
                .cloned()
                .collect(),
            issues: self.issues.clone(),
        }
    }
}

impl ManagedInventory {
    pub(crate) fn window(
        &self,
        group: Option<ManagedFolderGroup>,
        offset: usize,
        limit: usize,
    ) -> ManagedReportWindow {
        let mut total = 0;
        let mut skip = offset;
        let mut rows = Vec::new();
        let limit = limit.min(MANAGED_WINDOW_LIMIT);
        for (_, group) in self
            .groups
            .iter()
            .filter(|(key, _)| group.is_none_or(|group| group == **key))
        {
            total += group.len();
            if skip < group.len() {
                rows.extend(group[skip..].iter().take(limit - rows.len()).cloned());
            }
            skip = skip.saturating_sub(group.len());
        }
        ManagedReportWindow {
            pending: false,
            total,
            offset,
            counts: self
                .groups
                .iter()
                .map(|(key, group)| (*key, group.len()))
                .collect(),
            rows,
            issues: self.issues.clone(),
        }
    }
}

impl ManagedStore {
    pub(crate) fn inventory(&self) -> Result<ManagedInventory, ManagedError> {
        let ConfigView {
            documents,
            effective,
        } = self.config()?;
        Ok(self.scan_inventory(&documents, &effective, None))
    }

    pub(crate) fn preview_location(
        &self,
        draft: ManagedLocationDraft,
    ) -> Result<ManagedInventory, ManagedError> {
        let ConfigView {
            mut documents,
            effective,
        } = self.config()?;
        let id = draft.id;
        documents.edit(
            &self.dir,
            &effective,
            ManagedConfigEdit::AddRoot {
                id: id.clone(),
                mode: draft.mode,
                path: Some(draft.path),
            },
        )?;
        let effective = documents.validate(&self.dir)?;
        Ok(self.scan_inventory(&documents, &effective, Some(&id)))
    }

    pub(crate) fn open_path(&self, path: &Path) -> Result<PathBuf, ManagedError> {
        let config = self.config()?.effective;
        let file = self.dir.join(PORTABLE);
        let path = super::actions::child_folder(path, &config, &file)?;
        if path
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case(QUARANTINE_DIRECTORY))
        {
            return Err(invalid(
                &file,
                "path",
                "this is the quarantine directory",
                "choose a folder in the managed report",
            ));
        }
        Ok(path)
    }

    pub(crate) fn quarantine_inventory(
        &self,
        engine: Option<&helm_ops::Engine>,
    ) -> Result<QuarantineInventory, ManagedError> {
        use super::quarantine_actions::{RecordedFolder, RECEIPT_EXTENSION};
        let config = self.config()?.effective;
        let config_dir = canonicalize(&self.dir).unwrap_or_else(|_| self.dir.clone());
        let mut window = QuarantineInventory {
            rows: Vec::new(),
            issues: Vec::new(),
        };
        if let Some(engine) = engine {
            if let Err(error) = self.retry_receipt_metadata_cleanup(engine) {
                window.issues.push(error.to_string());
            }
        }
        let mut budget = super::plan_file::WALK_ENTRY_BUDGET;
        let mut retire_remaining = MANAGED_WINDOW_LIMIT;
        for root in config.roots.iter().filter_map(|root| root.path.as_deref()) {
            match super::quarantine_purge::list_receipts(root, &mut budget, RECEIPT_EXTENSION) {
                Ok(receipts) => {
                    for path in receipts {
                        let row =
                            RecordedFolder::open(&path, &config, &config_dir).and_then(|folder| {
                                folder.actionable_path().map(|source| (folder, source))
                            });
                        match row {
                            Ok((folder, Some(source))) if source == folder.folder => {
                                window.rows.push(ManagedQuarantineRow {
                                    receipt: path,
                                    original: folder.receipt.original,
                                    quarantined_at: folder.receipt.quarantined_at,
                                    bytes: folder.receipt.bytes,
                                });
                            }
                            Ok((folder, None)) if retire_remaining > 0 => {
                                if let Some(engine) = engine {
                                    if folder.restore_undo_is_obsolete(engine).unwrap_or(false) {
                                        retire_remaining -= 1;
                                        if let Err(error) =
                                            self.retire_restored_receipt(&path, engine)
                                        {
                                            if window.issues.len() < MANAGED_WINDOW_LIMIT {
                                                window.issues.push(error.to_string());
                                            }
                                        }
                                    }
                                }
                            }
                            Err(error) if window.issues.len() < MANAGED_WINDOW_LIMIT => {
                                window.issues.push(format!("{}: {error}", path.display()));
                            }
                            _ => {}
                        }
                    }
                }
                Err(error) if window.issues.len() < MANAGED_WINDOW_LIMIT => {
                    window.issues.push(format!("{}: {error}", root.display()));
                }
                Err(_) => {}
            }
        }
        Ok(window)
    }

    fn scan_inventory(
        &self,
        documents: &Documents,
        config: &Config,
        root_id: Option<&str>,
    ) -> ManagedInventory {
        let mut inventory = ManagedInventory {
            groups: BTreeMap::new(),
            issues: Vec::new(),
        };
        let now = now();
        let mut budget = SIZE_BUDGET;
        let mut processes = None;
        for root in config
            .roots
            .iter()
            .filter(|root| root_id.is_none_or(|id| id == root.id))
        {
            let provider = LocalProvider::new(root.path.clone().unwrap_or_default());
            let inspection = Inspection {
                provider: &provider,
                documents,
                config,
                now,
            };
            let root_report = inspection.scan_root(
                &VPath::root(),
                root,
                &mut budget,
                |path, mut folder, notes| {
                    let expired = folder
                        .retain_until
                        .as_deref()
                        .and_then(|date| DateTime::parse_from_rfc3339(date).ok())
                        .is_some_and(|date| date < now);
                    let candidate = expired && allows_quarantine(config, folder.kind.as_deref());
                    let identity_available = !candidate || capture_folder_identity(path).is_some();
                    let decision = decide_from_report(
                        &inspection,
                        path,
                        &folder,
                        notes,
                        identity_available,
                        || {
                            let processes = processes
                                .get_or_insert_with(|| {
                                    OsProcessProbe
                                        .snapshot()
                                        .map(Arc::new)
                                        .map_err(|error| error.to_string())
                                })
                                .clone();
                            let walk = walk_candidate(path);
                            let git = check_git(path, &walk);
                            probe_facts(walk, processes, git)
                        },
                    );
                    let group = match folder.kind.as_deref() {
                        Some("worktree") => ManagedFolderGroup::Worktrees,
                        Some("cache") => ManagedFolderGroup::Caches,
                        _ if decision.verdict == ManagedVerdict::Quarantine => {
                            ManagedFolderGroup::Reclaimable
                        }
                        _ if decision.checks.get(&ManagedCheck::InUse)
                            == Some(&ManagedCheckStatus::Failed) =>
                        {
                            ManagedFolderGroup::Active
                        }
                        _ if folder.state != ManagedLeaseState::Bound
                            || !folder.pins.is_empty()
                            || decision.checks.get(&ManagedCheck::NeverTouch)
                                == Some(&ManagedCheckStatus::Failed)
                            || candidate =>
                        {
                            ManagedFolderGroup::Blocked
                        }
                        _ => ManagedFolderGroup::Active,
                    };
                    folder.reasons = decision.reasons;
                    if let Some(bytes) = decision.bytes {
                        folder.size = ManagedSize::Known { bytes };
                    }
                    inventory
                        .groups
                        .entry(group)
                        .or_default()
                        .push(ManagedReportRow {
                            root: root.id.clone(),
                            group,
                            folder,
                        });
                },
            );
            inventory.issues.extend(
                root_report
                    .reasons
                    .into_iter()
                    .map(|reason| format!("{}: {reason}", root.id)),
            );
        }
        let config_dir = canonicalize(&self.dir).unwrap_or_else(|_| self.dir.clone());
        inventory.issues.extend(
            super::quarantine_recovery::inspect_pending(config, &config_dir, root_id)
                .into_iter()
                .filter_map(|entry| {
                    entry
                        .reason
                        .map(|reason| format!("{}: {reason}", entry.root))
                }),
        );
        inventory.issues.truncate(MANAGED_WINDOW_LIMIT);
        inventory
    }
}
