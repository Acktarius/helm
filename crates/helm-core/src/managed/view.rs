use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::DateTime;
use helm_api::{
    ManagedCheck, ManagedCheckStatus, ManagedConfigEdit, ManagedFolderGroup, ManagedLeaseState,
    ManagedQuarantineRow, ManagedQuarantineWindow, ManagedReportRow, ManagedReportWindow,
    ManagedSize, ManagedVerdict, MANAGED_WINDOW_LIMIT,
};
use helm_platform::process_probe::{OsProcessProbe, ProcessProbe};
use helm_vfs::{LocalProvider, VPath};

use super::config::{invalid, Config, Documents, EffectiveRoot, PORTABLE};
use super::plan::allows_quarantine;
use super::plan_file::{canonicalize, check_git, decide_from_report, probe_facts, walk_candidate};
use super::quarantine_store::QUARANTINE_DIRECTORY;
use super::report::{Inspection, SIZE_BUDGET};
use super::{capture_folder_identity, now, ConfigView, ManagedError, ManagedStore};

pub(crate) struct ManagedInventory {
    groups: BTreeMap<ManagedFolderGroup, Vec<ManagedReportRow>>,
    issues: Vec<String>,
}

#[derive(Clone, Copy)]
enum ScanScope<'a> {
    All,
    Location(&'a str),
    ChangedRetention(&'a Config),
}

fn keep_rule(config: &Config, root: &EffectiveRoot, kind: &str) -> Option<(u32, u32)> {
    config
        .keep_days(Some(root), kind)
        .flatten()
        .map(|days| (days, config.max_retain_days))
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
        Ok(self.scan_inventory(&documents, &effective, ScanScope::All))
    }

    pub(crate) fn preview_settings(
        &self,
        edit: ManagedConfigEdit,
    ) -> Result<ManagedInventory, ManagedError> {
        let location = match &edit {
            ManagedConfigEdit::AddLocation { draft } => Some(draft.id.clone()),
            _ if edit.affects_retention() => None,
            _ => {
                return Err(invalid(
                    &self.dir.join(PORTABLE),
                    "preview",
                    "this edit has no retention preview",
                    "choose a keep time or use the settings dry run",
                ))
            }
        };
        let ConfigView {
            mut documents,
            effective,
        } = self.config()?;
        documents.edit(&self.dir, &effective, edit)?;
        let proposed = documents.validate(&self.dir)?;
        let scope = location
            .as_deref()
            .map_or(ScanScope::ChangedRetention(&effective), ScanScope::Location);
        Ok(self.scan_inventory(&documents, &proposed, scope))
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
        scope: ScanScope<'_>,
    ) -> ManagedInventory {
        let mut inventory = ManagedInventory {
            groups: BTreeMap::new(),
            issues: Vec::new(),
        };
        let now = now();
        let mut budget = SIZE_BUDGET;
        let mut processes = None;
        for root in &config.roots {
            let prior = match scope {
                ScanScope::Location(id) if root.id != id => continue,
                ScanScope::ChangedRetention(before) => {
                    let Some(old_root) =
                        before.roots.iter().find(|old_root| old_root.id == root.id)
                    else {
                        continue;
                    };
                    if !config.kinds.keys().any(|kind| {
                        keep_rule(before, old_root, kind) != keep_rule(config, root, kind)
                    }) {
                        continue;
                    }
                    Some((before, old_root))
                }
                _ => None,
            };
            let provider = LocalProvider::new(root.path.clone().unwrap_or_default());
            let inspection = Inspection {
                provider: &provider,
                documents,
                config,
                root: Some(root),
                now,
            };
            let root_report = inspection.scan_root(
                &VPath::root(),
                root,
                &mut budget,
                |path, mut folder, notes| {
                    if let Some((before, old_root)) = prior {
                        if !folder.pins.is_empty() {
                            return;
                        }
                        let old_date = folder.kind.as_deref().zip(notes.retention).and_then(
                            |(kind, dates)| {
                                let (days, max_days) = keep_rule(before, old_root, kind)?;
                                dates
                                    .resolve(days, max_days)
                                    .map(|(date, _)| date.to_rfc3339())
                            },
                        );
                        if old_date == folder.retain_until {
                            return;
                        }
                    }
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
        if !matches!(scope, ScanScope::ChangedRetention(_)) {
            let root_id = match scope {
                ScanScope::Location(id) => Some(id),
                _ => None,
            };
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
        }
        inventory.issues.truncate(MANAGED_WINDOW_LIMIT);
        inventory
    }
}
