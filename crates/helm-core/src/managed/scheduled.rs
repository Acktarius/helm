use std::ffi::OsStr;
use std::io::Read as _;
use std::path::Path;
use std::sync::Arc;

use chrono::SecondsFormat;
use helm_api::{
    ManagedApplyOutcome, ManagedPlan, ManagedPurgeCommand, ManagedPurgeMode, ManagedPurgeStatus,
    ManagedRootLayout, ManagedVerdict,
};
use helm_ops::Engine;
use helm_platform::fs_no_follow;
use helm_platform::trash::Trash;
use serde::{Deserialize, Serialize};

use super::config::{Config, Documents, EffectiveRoot, PORTABLE};
use super::lease::{self, Lease};
use super::plan_file::plan_digest;
use super::quarantine::open_apply_queue;
use super::quarantine_actions::RecordedFolder;
use super::{now, ManagedError, ManagedStore};

/// Schema identifier for `last-report.json` written by scheduled checks.
pub const SCHEDULED_REPORT_SCHEMA: &str = "helm.scheduled-report/v1";
/// File name under Helm's managed configuration directory read for startup notices.
pub const LAST_REPORT_FILE: &str = "last-report.json";

/// Outcome recorded for one folder during a scheduled check.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ManagedScheduledStatus {
    Planned,
    Quarantined,
    Purged,
    Skipped,
    Failed,
}

/// Summary of one folder checked, moved, purged, or skipped by `run_scheduled`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ManagedScheduledFolder {
    pub path: String,
    pub root: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    pub status: ManagedScheduledStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destination: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receipt: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<String>,
}

/// Summary written to `last-report.json` and returned by `helm-cli managed run-scheduled`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ManagedScheduledReport {
    pub schema: String,
    pub ran_at: String,
    pub dry_run: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report_path: Option<String>,
    pub ready_to_quarantine: usize,
    pub ready_to_quarantine_bytes: u64,
    pub quarantined: Vec<ManagedScheduledFolder>,
    pub quarantined_bytes: u64,
    pub purged: Vec<ManagedScheduledFolder>,
    pub purged_bytes: u64,
    pub skipped: Vec<ManagedScheduledFolder>,
    pub issues: Vec<String>,
}

impl ManagedStore {
    /// Run a scheduled check: evaluate cleanup safety checks, apply opt-in
    /// `auto_quarantine` and `auto_purge` rules, and record `last-report.json`.
    pub fn run_scheduled(
        &self,
        root: Option<&str>,
        dry_run: bool,
        open_queue: impl FnOnce(&Path) -> Result<Arc<Engine>, ManagedError>,
        trash: &dyn Trash,
    ) -> Result<ManagedScheduledReport, ManagedError> {
        let (documents, _, _) = Documents::read(&self.dir)?;
        let config = documents.validate(&self.dir)?;
        self.check_root(&config, root)?;

        let plan = self.plan(root, None)?;
        let mut report = ManagedScheduledReport {
            schema: SCHEDULED_REPORT_SCHEMA.into(),
            ran_at: now().to_rfc3339_opts(SecondsFormat::AutoSi, true),
            dry_run,
            report_path: None,
            ready_to_quarantine: 0,
            ready_to_quarantine_bytes: 0,
            quarantined: Vec::new(),
            quarantined_bytes: 0,
            purged: Vec::new(),
            purged_bytes: 0,
            skipped: Vec::new(),
            issues: Vec::new(),
        };

        let mut eligible_folders = Vec::new();
        for folder in &plan.folders {
            if folder.verdict != ManagedVerdict::Quarantine {
                report.skipped.push(ManagedScheduledFolder {
                    path: folder.path.clone(),
                    root: folder.root.clone(),
                    kind: folder.kind.clone(),
                    status: ManagedScheduledStatus::Skipped,
                    bytes: folder.bytes,
                    destination: None,
                    receipt: None,
                    reasons: folder.reasons.clone(),
                });
                continue;
            }

            let root_cfg = config.roots.iter().find(|item| item.id == folder.root);
            let policy = folder
                .kind
                .as_deref()
                .map(|kind| config.auto_prune(root_cfg, kind))
                .unwrap_or_default();

            match read_lease_no_follow(Path::new(&folder.path)) {
                Ok(lease) if lease.session.is_some() && lease.ended.is_none() => {
                    report.skipped.push(ManagedScheduledFolder {
                        path: folder.path.clone(),
                        root: folder.root.clone(),
                        kind: folder.kind.clone(),
                        status: ManagedScheduledStatus::Skipped,
                        bytes: folder.bytes,
                        destination: None,
                        receipt: None,
                        reasons: vec![
                            "This folder belongs to an open session and cannot be moved automatically until the session ends.".into(),
                        ],
                    });
                    continue;
                }
                Ok(_) => {}
                Err(reason) => {
                    report.skipped.push(ManagedScheduledFolder {
                        path: folder.path.clone(),
                        root: folder.root.clone(),
                        kind: folder.kind.clone(),
                        status: ManagedScheduledStatus::Skipped,
                        bytes: folder.bytes,
                        destination: None,
                        receipt: None,
                        reasons: vec![format!(
                            "Could not verify the folder note before automatic quarantine. {reason}"
                        )],
                    });
                    continue;
                }
            }

            if !policy.auto_quarantine {
                report.ready_to_quarantine = report.ready_to_quarantine.saturating_add(1);
                report.ready_to_quarantine_bytes = report
                    .ready_to_quarantine_bytes
                    .saturating_add(folder.bytes.unwrap_or(0));
                report.skipped.push(ManagedScheduledFolder {
                    path: folder.path.clone(),
                    root: folder.root.clone(),
                    kind: folder.kind.clone(),
                    status: ManagedScheduledStatus::Skipped,
                    bytes: folder.bytes,
                    destination: None,
                    receipt: None,
                    reasons: vec![
                        "Automatic quarantine is off for this folder type and location.".into(),
                    ],
                });
                continue;
            }

            eligible_folders.push(folder.clone());
        }

        if !eligible_folders.is_empty() {
            if dry_run {
                for folder in eligible_folders {
                    report.quarantined_bytes = report
                        .quarantined_bytes
                        .saturating_add(folder.bytes.unwrap_or(0));
                    report.quarantined.push(ManagedScheduledFolder {
                        path: folder.path,
                        root: folder.root,
                        kind: folder.kind,
                        status: ManagedScheduledStatus::Planned,
                        bytes: folder.bytes,
                        destination: None,
                        receipt: None,
                        reasons: vec!["Eligible for automatic quarantine.".into()],
                    });
                }
            } else {
                let mut auto_plan = ManagedPlan {
                    folders: eligible_folders.clone(),
                    integrity: None,
                    ..plan
                };
                auto_plan.integrity = Some(plan_digest(&auto_plan)?);
                let plan_path = self.dir.join(PORTABLE);
                let apply_report = self.apply_reviewed(
                    auto_plan,
                    &plan_path,
                    |config_dir| {
                        open_apply_queue(config_dir, open_queue)
                            .map(|(directory, queue)| (Some(directory), queue))
                    },
                    |_| {},
                    false,
                )?;
                for applied in apply_report.folders {
                    let planned = eligible_folders
                        .iter()
                        .find(|item| item.path == applied.path);
                    let row_root = planned
                        .map(|item| item.root.clone())
                        .unwrap_or_else(|| root.unwrap_or_default().to_owned());
                    let kind = planned.and_then(|item| item.kind.clone());
                    match applied.outcome {
                        ManagedApplyOutcome::Quarantined {
                            destination,
                            receipt,
                            bytes,
                            ..
                        } => {
                            report.quarantined_bytes =
                                report.quarantined_bytes.saturating_add(bytes);
                            report.quarantined.push(ManagedScheduledFolder {
                                path: applied.path,
                                root: row_root,
                                kind,
                                status: ManagedScheduledStatus::Quarantined,
                                bytes: Some(bytes),
                                destination: Some(destination),
                                receipt: Some(receipt),
                                reasons: Vec::new(),
                            });
                        }
                        ManagedApplyOutcome::Skipped { reasons } => {
                            report.skipped.push(ManagedScheduledFolder {
                                path: applied.path,
                                root: row_root,
                                kind,
                                status: ManagedScheduledStatus::Skipped,
                                bytes: None,
                                destination: None,
                                receipt: None,
                                reasons,
                            });
                        }
                        ManagedApplyOutcome::Failed { failure } => {
                            report.issues.push(failure.reason.clone());
                            report.skipped.push(ManagedScheduledFolder {
                                path: applied.path,
                                root: row_root,
                                kind,
                                status: ManagedScheduledStatus::Failed,
                                bytes: None,
                                destination: failure.destination,
                                receipt: failure.receipt,
                                reasons: vec![failure.reason],
                            });
                        }
                    }
                }
                if let Some(stop_reason) = apply_report.stop_reason {
                    report.issues.push(stop_reason);
                }
            }
        }

        let purge_report = self.purge_matching(
            &ManagedPurgeCommand {
                root: root.map(str::to_owned),
                mode: if dry_run {
                    ManagedPurgeMode::Preview
                } else {
                    ManagedPurgeMode::Delete
                },
            },
            trash,
            root_has_auto_purge,
            check_auto_purge_policy,
        )?;
        report.issues.extend(purge_report.issues);
        for row in purge_report.folders {
            let row_root = receipt_root_id(&config, &row.receipt, root);
            let path = row
                .folder
                .as_deref()
                .unwrap_or(&row.receipt)
                .display()
                .to_string();
            let receipt = Some(row.receipt.display().to_string());
            match row.status {
                ManagedPurgeStatus::Deleted => {
                    report.purged_bytes = report.purged_bytes.saturating_add(row.bytes);
                    report.purged.push(ManagedScheduledFolder {
                        path,
                        root: row_root,
                        kind: None,
                        status: ManagedScheduledStatus::Purged,
                        bytes: Some(row.bytes),
                        destination: None,
                        receipt,
                        reasons: row.reason.into_iter().collect(),
                    });
                }
                ManagedPurgeStatus::Eligible if dry_run => {
                    report.purged_bytes = report.purged_bytes.saturating_add(row.bytes);
                    report.purged.push(ManagedScheduledFolder {
                        path,
                        root: row_root,
                        kind: None,
                        status: ManagedScheduledStatus::Planned,
                        bytes: Some(row.bytes),
                        destination: None,
                        receipt,
                        reasons: vec!["Eligible for automatic purge.".into()],
                    });
                }
                ManagedPurgeStatus::Failed => {
                    if let Some(reason) = &row.reason {
                        report.issues.push(reason.clone());
                    }
                    report.skipped.push(ManagedScheduledFolder {
                        path,
                        root: row_root,
                        kind: None,
                        status: ManagedScheduledStatus::Failed,
                        bytes: Some(row.bytes),
                        destination: None,
                        receipt,
                        reasons: row.reason.into_iter().collect(),
                    });
                }
                ManagedPurgeStatus::Skipped
                | ManagedPurgeStatus::Eligible
                | ManagedPurgeStatus::Trashed => {
                    report.skipped.push(ManagedScheduledFolder {
                        path,
                        root: row_root,
                        kind: None,
                        status: ManagedScheduledStatus::Skipped,
                        bytes: Some(row.bytes),
                        destination: None,
                        receipt,
                        reasons: row.reason.into_iter().collect(),
                    });
                }
            }
        }

        if !dry_run {
            let report_path = self.dir.join(LAST_REPORT_FILE);
            report.report_path = Some(report_path.display().to_string());
            let bytes = serde_json::to_vec_pretty(&report).map_err(ManagedError::PlanEncoding)?;
            crate::atomic_file::write(&report_path, &bytes)
                .map_err(|error| ManagedError::io(&report_path, "write scheduled report", error))?;
        }

        Ok(report)
    }
}

fn receipt_root_id(config: &Config, receipt: &Path, fallback: Option<&str>) -> String {
    config
        .roots
        .iter()
        .find(|item| {
            item.path
                .as_deref()
                .is_some_and(|root_path| receipt.starts_with(root_path))
        })
        .map(|item| item.id.clone())
        .unwrap_or_else(|| fallback.unwrap_or_default().to_owned())
}

fn read_lease_no_follow(folder: &Path) -> Result<Lease, String> {
    let lease_path = folder.join(lease::FILE_NAME);
    let file = fs_no_follow::open_regular_file(&lease_path).map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    file.take((lease::MAX_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    Lease::parse(&bytes).map_err(|error| error.to_string())
}

fn root_has_auto_purge(config: &Config, root: &EffectiveRoot) -> bool {
    config
        .kinds
        .keys()
        .any(|kind| root.accepts_kind(kind) && config.auto_prune(Some(root), kind).auto_purge)
}

fn check_auto_purge_policy(
    config: &Config,
    root: &EffectiveRoot,
    recorded: &RecordedFolder,
) -> Result<(), String> {
    let Some(kind) = recorded_folder_kind(config, root, recorded) else {
        return Err(
            "Could not determine this quarantined folder's type for automatic purge.".into(),
        );
    };
    if config.auto_prune(Some(root), &kind).auto_purge {
        Ok(())
    } else {
        Err(format!(
            "Automatic purge is off for folder type {kind:?} at location {:?}.",
            root.id
        ))
    }
}

fn recorded_folder_kind(
    config: &Config,
    root: &EffectiveRoot,
    recorded: &RecordedFolder,
) -> Option<String> {
    if let Ok(lease) = read_lease_no_follow(&recorded.folder) {
        return Some(lease.kind);
    }
    if root.layout == ManagedRootLayout::ByKind {
        if let Some(bucket) = recorded
            .receipt
            .original
            .parent()
            .and_then(Path::file_name)
            .and_then(OsStr::to_str)
        {
            if root.is_bucket_name(bucket, &config.kinds) {
                return Some(bucket.to_owned());
            }
        }
    }
    if let Some(kinds) = &root.kinds {
        if kinds.len() == 1 {
            return Some(kinds[0].clone());
        }
    }
    None
}
