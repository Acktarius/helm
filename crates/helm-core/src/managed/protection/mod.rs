//! Drive protection is deliberately independent of session allocation and wiring.
mod admission;
mod inventory;
mod reclaim;
#[cfg(test)]
mod tests;

use super::{capture_folder_identity, now, plan_file::canonicalize, ManagedStore};
use helm_api::{StorageAction, StorageDrive, StorageItem, StorageReport, StorageRequest};
use helm_platform::{drives::local_available_bytes, fs_no_follow, scheduler::ProtectionSchedule};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, String>;
const SETTINGS: &str = "protection.local.json";
const HISTORY: &str = "protection-history.json";
const LIMIT: usize = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Scope {
    path: PathBuf,
    volume: String,
    identity: String,
    reserve: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Policy {
    version: u8,
    enabled: bool,
    automatic: bool,
    scheduled: bool,
    #[serde(default)]
    removal_pending: bool,
    #[serde(default)]
    worker: Option<PathBuf>,
    revision: String,
    scopes: Vec<Scope>,
}

#[derive(Default, Serialize, Deserialize)]
struct History {
    #[serde(default)]
    last_attempt: Option<i64>,
    #[serde(default)]
    revision: String,
    last_check: Option<i64>,
    last_recovered: Option<u64>,
    #[serde(default)]
    samples: BTreeMap<String, u64>,
}

fn read<T: serde::de::DeserializeOwned>(dir: &Path, name: &str) -> Result<Option<T>> {
    let path = dir.join(name);
    match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
        _ => {}
    }
    let file = fs_no_follow::open_regular_file(&path).map_err(|e| format!("{name}: {e}"))?;
    let mut bytes = Vec::new();
    file.take(LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > LIMIT {
        return Err(format!("{name} exceeds 256 KiB"));
    }
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|e| format!("{name}: {e}. Correct this file before continuing."))
}

fn save(dir: &Path, name: &str, value: &impl Serialize) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    if bytes.len() > LIMIT {
        return Err(format!("{name} exceeds 256 KiB"));
    }
    crate::atomic_file::write(&dir.join(name), &bytes).map_err(|e| format!("{name}: {e}"))
}

fn size(text: &str) -> Result<u64> {
    let s = text.trim().to_ascii_uppercase();
    let boundary = s.bytes().take_while(u8::is_ascii_digit).count();
    let (n, unit) = s.split_at(boundary);
    let factor = match unit.trim() {
        "B" | "" => 1,
        "K" | "KIB" => 1 << 10,
        "M" | "MIB" => 1 << 20,
        "G" | "GIB" => 1 << 30,
        "T" | "TIB" => 1 << 40,
        _ => 0,
    };
    n.parse::<u64>()
        .ok()
        .and_then(|v| v.checked_mul(factor))
        .filter(|&v| v > 0)
        .ok_or_else(|| "Enter a positive size such as 15G or 500M.".to_owned())
}

fn key(path: &Path) -> Result<(String, String)> {
    capture_folder_identity(path)
        .map(|id| id.hex_keys())
        .ok_or_else(|| format!("Cannot verify identity of {}", path.display()))
}

fn check_path(path: &Path) -> Result<()> {
    if !path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err("Choose an absolute local folder without parent traversal.".into());
    }
    for p in path.ancestors() {
        let (meta, link) =
            fs_no_follow::metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
        if link || !meta.is_dir() {
            return Err(format!(
                "Choose a real directory without links: {}",
                p.display()
            ));
        }
    }
    Ok(())
}

impl Scope {
    fn new(path: &Path, reserve: u64) -> Result<Self> {
        check_path(path)?;
        let path = canonicalize(path).map_err(|e| e.to_string())?;
        if path.parent().is_none() || super::is_volume_root(&path) {
            return Err("Choose a projects or cache folder within the drive.".into());
        }
        let (volume, identity) = key(&path)?;
        if local_available_bytes(&path).is_none() {
            return Err("Choose an accessible local drive.".into());
        }
        Ok(Self {
            path,
            volume,
            identity,
            reserve,
        })
    }
    fn verify(&self) -> Result<()> {
        check_path(&self.path)?;
        if key(&self.path)? != (self.volume.clone(), self.identity.clone()) {
            return Err(format!(
                "{} changed identity. Review the monitored folder.",
                self.path.display()
            ));
        }
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
struct Completion {
    ended: i64,
    exit_code: i32,
}

pub(super) fn session_key(path: &Path) -> Option<String> {
    let lease = super::lease::read_disk(&path.join(super::lease::FILE_NAME)).ok()??;
    if lease.supervision_lost.is_some()
        || lease.ended.is_some()
        || lease.pid.is_none()
        || lease.pid_started.is_none()
        || lease.session.is_none()
    {
        return None;
    }
    let mut hash = blake3::Hasher::new();
    let (volume, id) = key(path).ok()?;
    hash.update(volume.as_bytes());
    hash.update(id.as_bytes());
    hash.update(&lease.encode().ok()?);
    Some(format!(
        "storage-completion-{}.json",
        hash.finalize().to_hex()
    ))
}

pub(super) fn record_completion(dir: &Path, key: &str, exit_code: i32) -> bool {
    // Failure to save optional reconciliation evidence must not suppress the
    // normal lease finalization. A missing record always leaves a lease open.
    policy(dir).is_ok_and(|p| p.enabled)
        && save(
            dir,
            key,
            &Completion {
                ended: now().timestamp(),
                exit_code,
            },
        )
        .is_ok()
}

fn revision() -> String {
    format!("{}-{}", std::process::id(), now().to_rfc3339())
}

fn policy(dir: &Path) -> Result<Policy> {
    let p = read::<Policy>(dir, SETTINGS)?.unwrap_or(Policy {
        version: 1,
        enabled: false,
        automatic: false,
        scheduled: false,
        removal_pending: false,
        worker: None,
        revision: String::new(),
        scopes: vec![],
    });
    if p.version != 1
        || (p.enabled && (p.scopes.is_empty() || p.revision.is_empty()))
        || (p.automatic && !p.scheduled)
        || (p.scheduled && !p.enabled)
        || p.scopes.iter().enumerate().any(|(i, s)| {
            s.reserve == 0
                || !s.path.is_absolute()
                || s.path.parent().is_none()
                || super::is_volume_root(&s.path)
                || s.path
                    .components()
                    .any(|c| matches!(c, std::path::Component::ParentDir))
                || s.identity.is_empty()
                || s.volume.is_empty()
                || p.scopes[..i].iter().any(|a| {
                    a.path.starts_with(&s.path)
                        || s.path.starts_with(&a.path)
                        || (s.volume == a.volume
                            && (s.identity == a.identity || s.reserve != a.reserve))
                })
        })
    {
        return Err(format!(
            "Invalid {SETTINGS}. Review the version, folders, permissions and reserves."
        ));
    }
    Ok(p)
}

fn configure(mut p: Policy, r: &StorageRequest) -> Result<Policy> {
    if r.watch.is_empty() {
        return Err("Choose at least one folder to monitor.".into());
    }
    if r.manual && r.automatic {
        return Err("Automatic removal needs scheduled checks.".into());
    }
    let reserve = size(&r.keep_free)?;
    for folder in &r.watch {
        let scope = Scope::new(folder, reserve)?;
        p.scopes.retain(|s| s.path != scope.path);
        for old in &mut p.scopes {
            if old.volume == scope.volume {
                old.reserve = reserve;
            }
            if old.path.starts_with(&scope.path)
                || scope.path.starts_with(&old.path)
                || (old.volume == scope.volume && old.identity == scope.identity)
            {
                return Err("Monitored folders overlap. Choose separate locations.".into());
            }
        }
        p.scopes.push(scope);
    }
    p.enabled = true;
    p.scheduled = !r.manual;
    p.automatic = r.automatic;
    p.revision = revision();
    Ok(p)
}

fn drive_status(dir: &Path, p: &Policy, notes: &mut Vec<String>) -> Result<Vec<StorageDrive>> {
    let mut drives = BTreeMap::new();
    let commitments = admission::commitments(dir, notes)?;
    for s in &p.scopes {
        let d = drives
            .entry(s.volume.clone())
            .or_insert_with(|| StorageDrive {
                volume: s.volume.clone(),
                reserve: s.reserve,
                reserved: commitments.get(&s.volume).copied().unwrap_or(0),
                ..Default::default()
            });
        d.folders.push(s.path.clone());
        match s.verify() {
            Ok(()) => d.free = local_available_bytes(&s.path),
            Err(e) => notes.push(e),
        }
        d.shortfall = d
            .reserve
            .saturating_add(d.reserved)
            .saturating_sub(d.free.unwrap_or(0));
    }
    Ok(drives.into_values().collect())
}

impl ManagedStore {
    /// Startup is a no-op until background monitoring is explicitly enabled.
    pub fn start_storage_check(&self) {
        if !self.dir.join(SETTINGS).is_file() {
            return;
        }
        let store = self.clone();
        let _ = std::thread::Builder::new()
            .name("storage-startup".into())
            .spawn(move || {
                if policy(&store.dir).is_ok_and(|p| p.enabled && p.scheduled) {
                    let _ = store.protect(&StorageRequest {
                        action: StorageAction::Check,
                        ..Default::default()
                    });
                }
            });
    }

    pub fn protect(&self, request: &StorageRequest) -> Result<StorageReport> {
        let result = self.protect_with(
            request,
            &ProtectionSchedule::new(&self.dir),
            &BTreeMap::new(),
        );
        if request.action == StorageAction::Check
            && !request.dry_run
            && self.dir.join(SETTINGS).is_file()
        {
            let name = "protection-check-error.json";
            if result.is_err() || self.dir.join(name).is_file() {
                let failure = result.as_ref().err().cloned().unwrap_or_default();
                let _ = save(&self.dir, name, &failure);
            }
        }
        result
    }

    fn check_growth(&self, growth: &BTreeMap<String, u64>) -> Result<StorageReport> {
        self.protect_with(
            &StorageRequest {
                action: StorageAction::Check,
                ..Default::default()
            },
            &ProtectionSchedule::new(&self.dir),
            growth,
        )
    }

    fn protect_with(
        &self,
        r: &StorageRequest,
        schedule: &dyn helm_platform::scheduler::ProtectionTask,
        growth: &BTreeMap<String, u64>,
    ) -> Result<StorageReport> {
        use StorageAction::*;
        let dir = &self.dir;
        let editing = matches!(r.action, Configure | Disable | Repair | Cancel);
        let write = editing && !r.dry_run;
        if write && !r.yes {
            return Err("Review the dry run and confirm with --yes.".into());
        }
        let mut p = policy(dir)?;
        let old = p.clone();
        match r.action {
            Configure => p = configure(p, r)?,
            Disable => {
                p.enabled = false;
                p.automatic = false;
                p.scheduled = false;
                p.revision = revision();
            }
            Repair if !p.enabled => {
                return Err("Choose folders and enable protection first.".into())
            }
            Repair if !p.scheduled => {
                return Err("Manual checks selected. Use configure to enable scheduling.".into())
            }
            Repair => p.revision = revision(),
            Cancel => p.revision = revision(),
            _ => {}
        }
        p.removal_pending = !p.scheduled && (old.scheduled || old.removal_pending);
        let install = p.scheduled
            && matches!(r.action, Configure | Repair)
            && (!old.scheduled || !schedule.verified_for(old.worker.as_deref())?);
        if install {
            p.worker = schedule.proposed_worker();
            if old.scheduled && old.worker != p.worker && r.action != Repair {
                return Err("Review the schedule repair before changing installations.".into());
            }
        }
        // Bind the entire proposed scope (including folder identities) to the
        // current policy. A preview never grants rights to a later addition.
        let preview = if editing && r.action != Cancel {
            let mut proposed = p.clone();
            proposed.revision.clear();
            let encoded =
                serde_json::to_vec(&(r.action, &old, &proposed)).map_err(|e| e.to_string())?;
            Some(blake3::hash(&encoded).to_hex().to_string())
        } else {
            None
        };
        if write {
            if matches!(r.action, Configure | Repair) {
                self.config().map_err(|e| e.to_string())?;
            }
            let _guard = self.lock_writer().map_err(|e| e.to_string())?;
            if policy(dir)? != old
                || (r.action != Cancel
                    && r.plan != preview
                    && (r.plan.is_some()
                        || r.action == Repair
                        || (r.action == Configure && (p.automatic || !old.scopes.is_empty()))))
            {
                return Err("Settings changed. Review again.".into());
            }
            if matches!(r.action, Configure | Repair) {
                for s in &p.scopes {
                    s.verify()?;
                    local_available_bytes(&s.path).ok_or("Cannot measure the selected drive.")?;
                }
                admission::commitments(dir, &mut vec![])?;
                read::<History>(dir, HISTORY)?;
            }
            let rollback = install && !old.scheduled && !schedule.verified()?;
            let commit = || {
                if install {
                    schedule.install_verified()?;
                }
                save(dir, SETTINGS, &p)
            };
            if let Err(e) = commit() {
                if rollback {
                    schedule
                        .remove_owned()
                        .map_err(|cleanup| format!("{e}. Schedule rollback failed: {cleanup}"))?;
                }
                return Err(e);
            }
            if p.removal_pending && r.action != Cancel {
                schedule.remove_owned().map_err(|e| {
                    format!(
                        "Automatic cleanup stopped. Retry disable to remove the old schedule. {e}"
                    )
                })?;
                p.removal_pending = false;
                save(dir, SETTINGS, &p)?;
            }
        }
        let mut h = read::<History>(dir, HISTORY)?.unwrap_or_default();
        let mut report = StorageReport {
            plan: if r.dry_run { preview } else { None },
            enabled: p.enabled,
            scheduled_requested: p.scheduled,
            automatic: p.automatic,
            last_check: h.last_check,
            last_recovered: h.last_recovered,
            ..Default::default()
        };
        report.drives = drive_status(dir, &p, &mut report.notes)?;
        report.scheduled = p.scheduled
            && match schedule.verified_for(p.worker.as_deref()) {
                Ok(v) => v,
                Err(e) => {
                    report.notes.push(e);
                    false
                }
            };
        let current = now().timestamp();
        let stale = h.revision != p.revision
            || h.last_check
                .is_none_or(|t| !(0..=900).contains(&current.saturating_sub(t)));
        if h.revision != p.revision {
            report.last_check = None;
        }
        report.health = if p.removal_pending && !r.dry_run {
            "Old schedule remains"
        } else if !p.enabled {
            "Off"
        } else if editing && r.dry_run {
            if p.scheduled {
                "Will check every five minutes"
            } else {
                "Will check manually"
            }
        } else if !p.scheduled {
            "Manual checks only"
        } else if !report.scheduled {
            "Schedule needs repair"
        } else if report.drives.iter().any(|d| d.free.is_none()) {
            "Check monitored folders"
        } else if report.drives.iter().any(|d| d.shortfall > 0) {
            "Below free-space goal"
        } else if stale {
            "Waiting for a successful check"
        } else if p.automatic {
            "Protection active"
        } else {
            "Monitoring only"
        }
        .into();
        if p.automatic {
            report.notes.push("Permanently remove verified idle build intermediates and temporary files from expired sessions. No undo.".into())
        }
        if install && r.dry_run {
            if let Some(worker) = &p.worker {
                report
                    .notes
                    .push(format!("Scheduled checker: {}", worker.display()));
            }
        }
        if r.action == Status {
            if let Some(failure) = read::<String>(dir, "protection-check-error.json")? {
                if !failure.is_empty() && p.enabled {
                    report
                        .notes
                        .push(format!("Last background check failed: {failure}"));
                    if report.scheduled {
                        report.health = "Background check failed".into();
                    }
                }
            }
            reclaim::progress(dir, &mut report)?;
        }
        if editing || r.action == Status {
            return Ok(report);
        }
        if !p.enabled {
            return Err("Enable Developer Storage first.".into());
        }
        let check = r.action == Check;
        let _lock = if check && !r.dry_run {
            Some(reclaim::lock(dir)?)
        } else {
            None
        };
        let mut planned = report.drives.clone();
        for d in &mut planned {
            d.reserved = d
                .reserved
                .saturating_add(growth.get(&d.volume).copied().unwrap_or(0));
        }
        let goals = admission::goals(&planned, &h, now().timestamp());
        let due = check
            && (!goals.is_empty()
                || h.revision != p.revision
                || h.last_attempt
                    .is_none_or(|t| !(0..900).contains(&current.saturating_sub(t))));
        if !check || due {
            let mut candidates = inventory::discover(self, &p, &mut report, r.action == Scan)?;
            let page_size = if r.limit == 0 { 100 } else { r.limit.min(500) };
            if r.action == Clean || (check && p.automatic && report.scheduled && !goals.is_empty())
            {
                candidates.sort_by_key(|c| {
                    (
                        c.proof.is_none(),
                        c.item.kind != "Temporary session",
                        c.proof.as_ref().map(|u| u.newest),
                    )
                });
                let selected = if check {
                    &mut candidates[..]
                } else {
                    let start = r.offset.min(candidates.len());
                    let end = (start + page_size).min(candidates.len());
                    let page = &mut candidates[start..end];
                    report.estimated = page
                        .iter()
                        .filter(|c| c.proof.is_some())
                        .filter_map(|c| c.item.bytes)
                        .sum();
                    page
                };
                reclaim::execute(self, &p, r, selected, &mut report, &goals)?;
            }
            report.total = candidates.len();
            report.items = candidates
                .into_iter()
                .skip(r.offset)
                .take(page_size)
                .map(|c| c.item)
                .collect();
        }
        if check && !r.dry_run {
            h.samples = report
                .drives
                .iter()
                .filter_map(|d| Some((d.volume.clone(), d.free?)))
                .collect();
            if due {
                h.revision = p.revision.clone();
                h.last_attempt = Some(current);
                h.last_check = if h.samples.len() == report.drives.len() && !report.incomplete {
                    Some(current)
                } else {
                    None
                };
            } else if h.last_check.is_some() && h.samples.len() == report.drives.len() {
                h.last_check = Some(current);
            }
            if report.removed > 0 {
                h.last_recovered = Some(report.recovered)
            }
            save(dir, HISTORY, &h)?;
            report.last_check = h.last_check;
        }
        Ok(report)
    }
}
