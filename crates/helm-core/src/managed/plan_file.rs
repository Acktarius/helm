use std::collections::BTreeMap;
use std::path::Path;

use chrono::{SecondsFormat, TimeDelta};
use helm_api::ManagedLeaseState;
use helm_platform::folder_identity::FolderIdentity;
use helm_vfs::{LocalProvider, VPath};
use serde::{Deserialize, Serialize};

use super::config::{invalid, Config, PORTABLE};
use super::plan::{
    allows_quarantine, decide, CheckName, CheckStatus, FolderFacts, Platform, ProbeFacts, Verdict,
};
use super::report::{self, Inspection, NoteFacts};
use super::{capture_folder_identity, now, ManagedError, ManagedStore};

const SCHEMA: &str = "helm.plan/v1";
const PLAN_LIFETIME: TimeDelta = TimeDelta::hours(1);

#[derive(Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CleanupPlan {
    pub schema: String,
    pub created: String,
    pub expires: String,
    pub platform: String,
    pub config_revision: String,
    pub folders: Vec<PlannedFolder>,
}

#[derive(Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlannedFolder {
    pub path: String,
    pub identity: Option<FolderIdentity>,
    pub root: String,
    pub kind: Option<String>,
    pub verdict: Verdict,
    pub reasons: Vec<String>,
    pub bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes_reason: Option<String>,
    pub checks: BTreeMap<CheckName, CheckStatus>,
}

impl ManagedStore {
    /// Build a cleanup plan and optionally save it to an output file.
    pub fn plan(
        &self,
        root: Option<&str>,
        output: Option<&Path>,
    ) -> Result<CleanupPlan, ManagedError> {
        self.plan_with_probes(root, output, |_, _, _, _| ProbeFacts {
            walk: Err("The folder walk is unavailable.".into()),
            processes: Err("The process snapshot is unavailable.".into()),
            git: Err("The Git check is unavailable.".into()),
        })
    }

    /// Collect expensive facts only for eligible folders. The probe receives the
    /// root's provider and path, plus the folder's relative and absolute paths.
    pub(super) fn plan_with_probes(
        &self,
        root: Option<&str>,
        output: Option<&Path>,
        mut probe: impl FnMut(&LocalProvider, &Path, &VPath, &Path) -> ProbeFacts,
    ) -> Result<CleanupPlan, ManagedError> {
        let (documents, portable, local) = self.read_snapshot()?;
        let config = documents.validate(&self.dir)?;
        self.check_root(&config, root)?;
        if let Some(path) = output {
            refuse_output_in_folder(&config, &self.dir.join(PORTABLE), path)?;
        }
        let created = now();
        let expires = created
            .checked_add_signed(PLAN_LIFETIME)
            .ok_or(ManagedError::PlanExpiry)?;
        let platform = match std::env::consts::OS {
            "windows" => Platform::Windows,
            "linux" => Platform::Linux,
            "macos" => Platform::Macos,
            _ => Platform::Other,
        };
        let mut folders = Vec::new();
        for root_config in config
            .roots
            .iter()
            .filter(|item| root.is_none_or(|id| id == item.id))
        {
            let Some(root_path) = root_config.path.as_deref() else {
                continue;
            };
            let provider = LocalProvider::new(root_path.to_path_buf());
            let base = VPath::root();
            let mut issues = Vec::new();
            let entries = report::root_entries(&provider, &base, &mut issues);
            if !issues.is_empty() {
                return Err(ManagedError::PlanRoot {
                    root: root_config.id.clone(),
                    reason: issues.join(" "),
                });
            }
            let inspection = Inspection {
                provider: &provider,
                documents: &documents,
                config: &config,
                now: created,
            };
            for entry in entries {
                let path = root_path.join(entry.name.as_os_str());
                let mut relative = base.clone();
                relative.push(entry.name);
                let mut report = report::blank(&path);
                let (identity, notes) = if entry.metadata.is_symlink() {
                    report.state = ManagedLeaseState::Link;
                    report.reasons.push("Folder link was skipped.".into());
                    (None, NoteFacts::default())
                } else {
                    let identity = capture_folder_identity(&path);
                    let notes = inspection.inspect_notes(&relative, &path, &mut report);
                    (identity, notes)
                };
                let decision = decide(
                    FolderFacts {
                        path: &path,
                        report: &report,
                        lease_process: notes.lease_process,
                        pin_error: notes.pin_error.as_deref(),
                        identity_available: identity.is_some(),
                        allow_quarantine: allows_quarantine(&config, report.kind.as_deref()),
                    },
                    platform,
                    created,
                    &config.never_touch,
                    || probe(&provider, root_path, &relative, &path),
                );
                folders.push(PlannedFolder {
                    path: report.path,
                    identity,
                    root: root_config.id.clone(),
                    kind: report.kind,
                    verdict: decision.verdict,
                    reasons: decision.reasons,
                    bytes: decision.bytes,
                    bytes_reason: decision.bytes_reason,
                    checks: decision.checks,
                });
            }
        }
        let plan = CleanupPlan {
            schema: SCHEMA.into(),
            created: created.to_rfc3339_opts(SecondsFormat::AutoSi, true),
            expires: expires.to_rfc3339_opts(SecondsFormat::AutoSi, true),
            platform: std::env::consts::OS.into(),
            config_revision: config_revision(
                portable.as_deref().unwrap_or_default(),
                local.as_deref().unwrap_or_default(),
            ),
            folders,
        };
        if let Some(path) = output {
            let bytes = serde_json::to_vec_pretty(&plan).map_err(ManagedError::PlanEncoding)?;
            crate::atomic_file::write(path, &bytes)
                .map_err(|error| ManagedError::io(path, "save cleanup plan", error))?;
        }
        Ok(plan)
    }
}

/// Saving into a managed folder would change it, and planning must change nothing.
/// A file directly in a managed location is not inside a managed folder.
fn refuse_output_in_folder(
    config: &Config,
    file: &Path,
    output: &Path,
) -> Result<(), ManagedError> {
    let parent = match output.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    // A missing folder fails later with its own save error.
    let Ok(parent) = dunce::canonicalize(parent) else {
        return Ok(());
    };
    let inside = config
        .roots
        .iter()
        .filter_map(|root| root.path.as_deref())
        .filter_map(|root| dunce::canonicalize(root).ok())
        .any(|root| {
            parent
                .strip_prefix(&root)
                .is_ok_and(|rest| rest.components().next().is_some())
        });
    if inside {
        return Err(invalid(
            file,
            "--out",
            format!("{} is inside a managed folder", output.display()),
            "save the plan outside managed folders, for example directly in the managed location",
        ));
    }
    Ok(())
}

fn config_revision(portable: &[u8], local: &[u8]) -> String {
    // Prefix the portable file length so bytes cannot shift between scopes.
    let mut hasher = blake3::Hasher::new();
    hasher.update(&(portable.len() as u64).to_le_bytes());
    hasher.update(portable);
    hasher.update(local);
    hasher.finalize().to_hex().to_string()
}
