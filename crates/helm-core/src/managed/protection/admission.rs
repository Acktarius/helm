use super::*;
use helm_platform::managed_exec::{
    ExecRequest, ManagedExecRunner, OsManagedExecRunner, Supervision,
};
use std::ffi::OsString;

const REQUESTS: &str = "protection-jobs.json";

#[derive(Serialize, Deserialize)]
struct Reservation {
    id: String,
    pid: u32,
    started: Option<std::time::SystemTime>,
    bytes: BTreeMap<String, u64>,
    lost: bool,
}

fn jobs(dir: &Path) -> Result<Vec<Reservation>> {
    Ok(read(dir, REQUESTS)?.unwrap_or_default())
}

pub(super) fn live_job(dir: &Path, volume: &str) -> Result<bool> {
    Ok(jobs(dir)?.iter().any(|j| {
        j.bytes.contains_key(volume)
            && !j.lost
            && j.started.is_some()
            && helm_platform::process_identity::start_time(j.pid) == j.started
    }))
}

pub(super) fn commitments(dir: &Path, notes: &mut Vec<String>) -> Result<BTreeMap<String, u64>> {
    let mut total = BTreeMap::<String, u64>::new();
    for job in jobs(dir)? {
        if job.lost
            || job.started.is_none()
            || helm_platform::process_identity::start_time(job.pid) != job.started
        {
            notes.push(format!("Job {} needs review. Confirm its children have stopped, then use managed protect release --job {} --dry-run.",job.id,job.id));
        }
        for (volume, bytes) in job.bytes {
            let value = total.entry(volume).or_default();
            *value = value.saturating_add(bytes);
        }
    }
    Ok(total)
}

pub(super) fn goals(
    drives: &[StorageDrive],
    history: &History,
    time: i64,
) -> BTreeMap<String, u64> {
    let mut result = BTreeMap::new();
    for d in drives {
        let Some(free) = d.free else { continue };
        let recent = history
            .last_check
            .and_then(|t| time.checked_sub(t))
            .filter(|&v| v > 0 && v <= 900);
        let predicted = match (recent, history.samples.get(&d.volume)) {
            (Some(dt), Some(previous)) => {
                previous.saturating_sub(free).saturating_mul(300) / (dt as u64)
            }
            _ => 0,
        };
        let floor = d.reserve.saturating_add(d.reserved);
        if free < floor.saturating_add(predicted) {
            result.insert(
                d.volume.clone(),
                floor.saturating_add(predicted.max((d.reserve / 10).min(1 << 30))),
            );
        }
    }
    result
}

fn deficit(drives: &[StorageDrive], growth: &BTreeMap<String, u64>) -> Result<u64> {
    let mut missing = 0u64;
    for (volume, bytes) in growth {
        let d = drives
            .iter()
            .find(|d| &d.volume == volume)
            .ok_or("Select a monitored drive.")?;
        let free = d.free.ok_or("Cannot measure free space.")?;
        missing = missing.saturating_add(
            d.reserve
                .saturating_add(d.reserved)
                .saturating_add(*bytes)
                .saturating_sub(free),
        );
    }
    Ok(missing)
}

impl ManagedStore {
    /// Only the exact abandoned reservation may be released, and only after
    /// independent confirmation that no unsupervised children remain.
    pub fn release_reservation(&self, id: &str, apply: bool) -> Result<BTreeMap<String, u64>> {
        let _guard = if apply {
            Some(self.lock_writer().map_err(|e| e.to_string())?)
        } else {
            None
        };
        let mut records = jobs(&self.dir)?;
        let index = records
            .iter()
            .position(|job| job.id == id)
            .ok_or("Unknown job. Refresh status.")?;
        let job = records.remove(index);
        if !job.lost
            && job.started.is_some()
            && helm_platform::process_identity::start_time(job.pid) == job.started
        {
            return Err("The job is still running.".into());
        }
        if apply {
            save(&self.dir, REQUESTS, &records)?;
        }
        Ok(job.bytes)
    }

    /// Reserve all requested volumes in one transaction. No lock spans the command.
    pub fn protected_run(
        &self,
        volumes: &[PathBuf],
        growth: &[String],
        argv: &[OsString],
        wait_seconds: u64,
    ) -> Result<i32> {
        let (program, args) = argv.split_first().ok_or("Supply a command after --.")?;
        if volumes.is_empty() || volumes.len() != growth.len() {
            return Err("Give one --growth per --volume.".into());
        }
        let mut bytes = BTreeMap::<String, u64>::new();
        for (path, text) in volumes.iter().zip(growth) {
            check_path(path)?;
            let n = bytes.entry(key(path)?.0).or_default();
            *n = n.checked_add(size(text)?).ok_or("Growth is too large.")?;
        }
        let id = revision();
        let pid = std::process::id();
        // Job checks are advisory. A concurrent scan must neither veto a
        // fitting job nor change the scheduled worker's failure record.
        let _ = self.check_growth(&BTreeMap::new());
        let reserve = || -> Result<u64> {
            let _guard = self.lock_writer().map_err(|e| e.to_string())?;
            let p = policy(&self.dir)?;
            if !p.enabled {
                return Err("Protection is disabled.".into());
            }
            let current = drive_status(&self.dir, &p, &mut vec![])?;
            let missing = deficit(&current, &bytes)?;
            if missing == 0 {
                let mut all = jobs(&self.dir)?;
                all.push(Reservation {
                    id: id.clone(),
                    pid,
                    started: helm_platform::process_identity::start_time(pid),
                    bytes: bytes.clone(),
                    lost: false,
                });
                save(&self.dir, REQUESTS, &all)?;
            }
            Ok(missing)
        };
        let mut missing = reserve()?;
        if missing > 0 {
            let start = std::time::Instant::now();
            let wait = std::time::Duration::from_secs(wait_seconds);
            // Retry a skipped recovery check while waiting, but avoid repeated
            // scans after a successful check. Only reserve() may admit the job.
            let mut recovery_error = self.check_growth(&bytes).err();
            loop {
                missing = reserve()?;
                if missing == 0 {
                    break;
                }
                let remaining = wait.saturating_sub(start.elapsed());
                if remaining.is_zero() {
                    let detail = recovery_error
                        .map(|error| format!(" {error}"))
                        .unwrap_or_default();
                    return Err(format!(
                        "Job held. Space shortfall of {missing} bytes. Free space and retry, or cancel.{detail}"
                    ));
                }
                std::thread::sleep(remaining.min(std::time::Duration::from_secs(5)));
                if recovery_error.is_some() {
                    recovery_error = self.check_growth(&bytes).err();
                }
            }
        }
        let outcome = OsManagedExecRunner.run(&ExecRequest {
            program,
            args,
            env: &BTreeMap::new(),
            cwd: None,
            session_dir: &self.dir,
        });
        let lost = matches!(&outcome,Ok(o) if matches!(o.supervision,Supervision::Lost(_)));
        {
            let _guard = self.lock_writer().map_err(|e| e.to_string())?;
            let mut all = jobs(&self.dir)?;
            if lost {
                if let Some(record) = all.iter_mut().find(|j| j.id == id) {
                    record.lost = true;
                }
            } else {
                all.retain(|j| j.id != id);
            }
            save(&self.dir, REQUESTS, &all)?;
        }
        let _ = self.check_growth(&BTreeMap::new());
        let result = outcome.map_err(|e| e.to_string())?;
        if let Supervision::Lost(reason) = result.supervision {
            return Err(format!("Reservation retained: {reason}"));
        }
        Ok(result.exit_code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn orphan_is_held_until_review_and_live_owner_cannot_be_released() {
        let tmp = tempfile::tempdir().unwrap();
        let store = ManagedStore::at(tmp.path());
        let pid = std::process::id();
        let job = |id: &str, lost: bool| Reservation {
            id: id.into(),
            pid,
            started: helm_platform::process_identity::start_time(pid),
            bytes: BTreeMap::from([("a".into(), 10)]),
            lost,
        };
        save(
            tmp.path(),
            REQUESTS,
            &[job("old", true), job("current", false)],
        )
        .unwrap();
        assert_eq!(store.release_reservation("old", false).unwrap()["a"], 10);
        assert_eq!(commitments(tmp.path(), &mut vec![]).unwrap()["a"], 20);
        assert!(store.release_reservation("current", true).is_err());
        store.release_reservation("old", true).unwrap();
        assert_eq!(commitments(tmp.path(), &mut vec![]).unwrap()["a"], 10);
    }
    #[test]
    fn concurrent_requests_share_the_physical_volume() {
        let gib = 1 << 30;
        let mut d = StorageDrive {
            volume: "a".into(),
            reserve: 15 * gib,
            free: Some(23 * gib),
            ..Default::default()
        };
        let mut request = BTreeMap::from([("a".into(), 6 * gib)]);
        assert_eq!(deficit(&[d.clone()], &request), Ok(0));
        d.reserved = 6 * gib;
        assert_eq!(deficit(&[d.clone()], &request), Ok(4 * gib));
        request.insert("b".into(), gib);
        assert!(deficit(&[d], &request).is_err());
    }
    #[test]
    fn pressure_is_early_and_per_volume() {
        let mut drive = helm_testkit::storage::Drive::new("a", 26);
        assert!(drive.owner_start.is_none());
        let history = History {
            last_check: Some(drive.step(100, 26)),
            samples: BTreeMap::from([(drive.identity.clone(), drive.free)]),
            ..Default::default()
        };
        let time = drive.step(60, 23);
        let d = StorageDrive {
            volume: drive.identity.clone(),
            reserve: 15,
            free: Some(drive.free),
            ..Default::default()
        };
        assert_eq!(goals(std::slice::from_ref(&d), &history, time)["a"], 30);
        assert!(goals(&[d], &history, drive.step(1840, 23)).is_empty());
    }
}
