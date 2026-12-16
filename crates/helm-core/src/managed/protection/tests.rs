use super::*;
use helm_platform::scheduler::ProtectionTask;
use std::cell::Cell;

#[test]
fn preview_never_authorizes_unseen_pages() {
    let tmp = tempfile::tempdir().unwrap();
    let store = ManagedStore::at(tmp.path().join("config"));
    let root = tmp.path().join("projects");
    let first = helm_testkit::storage::cargo_session(&root.join("a"), 1, false).unwrap();
    let second = helm_testkit::storage::cargo_session(&root.join("b"), 1, false).unwrap();
    store
        .protect(&StorageRequest {
            action: StorageAction::Configure,
            watch: vec![root],
            manual: true,
            yes: true,
            keep_free: "1M".into(),
            ..Default::default()
        })
        .unwrap();
    let mut request = StorageRequest {
        action: StorageAction::Clean,
        limit: 1,
        ..Default::default()
    };
    let preview = store.protect(&request).unwrap();
    assert_eq!(preview.estimated, 16, "{preview:?}");
    assert!(preview.items[0].eligible);
    request.plan = preview.plan;
    request.yes = true;
    assert_eq!(store.protect(&request).unwrap().removed, 4);
    assert_ne!(first.exists(), second.exists());
}

#[test]
fn completion_evidence_is_tied_to_the_exact_owner_and_folder() {
    use super::super::lease::{Lease, FILE_NAME};
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("session");
    fs::create_dir(&path).unwrap();
    let start = std::time::SystemTime::now();
    let mut lease = Lease::for_session(
        path.display().to_string(),
        "tmp".into(),
        None,
        "s1".into(),
        "exec",
        now(),
        Some((123, start)),
    )
    .unwrap();
    let file = path.join(FILE_NAME);
    fs::write(&file, lease.encode().unwrap()).unwrap();
    let original = session_key(&path).unwrap();
    assert_eq!(session_key(&path).as_ref(), Some(&original));
    let reused = Lease::for_session(
        path.display().to_string(),
        "tmp".into(),
        None,
        "s1".into(),
        "exec",
        lease.created,
        Some((123, start + std::time::Duration::from_secs(5))),
    )
    .unwrap();
    fs::write(&file, reused.encode().unwrap()).unwrap();
    assert_ne!(session_key(&path).as_ref(), Some(&original));
    lease
        .record_supervision_lost("unobserved children".into(), Some(0))
        .unwrap();
    fs::write(&file, lease.encode().unwrap()).unwrap();
    assert!(session_key(&path).is_none());
}

#[cfg(windows)]
#[test]
fn confirmed_completion_recovers_in_place_before_cold_build_output() {
    use super::super::lease::{Lease, FILE_NAME};
    use std::time::{Duration, SystemTime};
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("config");
    let store = ManagedStore::at(dir.clone());
    let root = temp.path().join("projects");
    let sessions = root.join("sessions");
    let path = sessions.join("temporary");
    fs::create_dir_all(&path).unwrap();
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("managed.toml"),
        "version=1\n[[root]]\nid='run'\nmode='allocate'\nkind='tmp'\nretain_days=1\n",
    )
    .unwrap();
    fs::write(
        dir.join("managed.local.toml"),
        format!("version=1\n[paths]\nrun='{}'\n", sessions.display()),
    )
    .unwrap();
    store
        .protect(&StorageRequest {
            action: StorageAction::Configure,
            watch: vec![root.clone()],
            manual: true,
            yes: true,
            keep_free: "1M".into(),
            ..Default::default()
        })
        .unwrap();
    let old = SystemTime::now() - Duration::from_secs(3 * 86400);
    let lease = Lease::for_session(
        path.display().to_string(),
        "tmp".into(),
        None,
        "s1".into(),
        "exec",
        old.into(),
        Some((123, old)),
    )
    .unwrap();
    let lease_file = path.join(FILE_NAME);
    let original = lease.encode().unwrap();
    fs::write(&lease_file, &original).unwrap();
    let tmp = path.join("data.tmp");
    fs::write(&tmp, "temp").unwrap();
    fs::File::options()
        .write(true)
        .open(&tmp)
        .unwrap()
        .set_modified(old)
        .unwrap();
    let build = helm_testkit::storage::cargo_session(&root.join("a"), 1, false).unwrap();
    fs::create_dir(root.join("sccache")).unwrap();
    let preview = || {
        store
            .protect(&StorageRequest {
                action: StorageAction::Clean,
                dry_run: true,
                ..Default::default()
            })
            .unwrap()
    };
    assert_eq!(preview().estimated, 16);
    let key = session_key(&path).unwrap();
    assert!(record_completion(&dir, &key, 0));
    assert_eq!(
        preview().estimated,
        16,
        "keep period applies after completion"
    );
    save(
        &dir,
        &key,
        &Completion {
            ended: now().timestamp() - 2 * 86400,
            exit_code: 0,
        },
    )
    .unwrap();
    for _ in 0..2 {
        let plan = preview();
        assert_eq!(plan.estimated, 20, "{plan:?}");
        assert_eq!(plan.items[0].path, path);
        assert_eq!(plan.items[1].path, build);
        assert!(plan
            .items
            .iter()
            .any(|i| i.kind == "sccache" && !i.eligible));
    }
    assert_eq!(fs::read(&lease_file).unwrap(), original);
}

#[derive(Default)]
struct Schedule {
    active: Cell<bool>,
    fail: Cell<bool>,
    refuse_removal: Cell<bool>,
}
impl ProtectionTask for Schedule {
    fn verified(&self) -> Result<bool> {
        Ok(self.active.get())
    }
    fn install_verified(&self) -> Result<()> {
        self.active.set(true);
        if self.fail.get() {
            return Err("verification failed".into());
        }
        Ok(())
    }
    fn remove_owned(&self) -> Result<()> {
        if self.refuse_removal.get() {
            return Err("scheduler offline".into());
        }
        self.active.set(false);
        Ok(())
    }
}

#[test]
fn failed_enable_rolls_back_and_missing_task_suspends_cleanup() {
    use StorageAction::*;
    let tmp = tempfile::tempdir().unwrap();
    let store = ManagedStore::at(tmp.path().join("config"));
    let root = tmp.path().join("projects");
    fs::create_dir(&root).unwrap();
    let schedule = Schedule::default();
    let ask = |action| {
        let mut req = StorageRequest {
            action,
            automatic: true,
            watch: vec![root.clone()],
            keep_free: "999999G".into(),
            dry_run: true,
            ..Default::default()
        };
        if matches!(action, Configure | Repair | Disable) {
            req.plan = store.protect_with(&req, &schedule, &BTreeMap::new())?.plan;
        }
        req.dry_run = false;
        req.yes = true;
        store.protect_with(&req, &schedule, &BTreeMap::new())
    };
    schedule.fail.set(true);
    assert!(ask(Configure).is_err());
    assert!(!ask(Status).unwrap().enabled);
    assert!(!schedule.active.get());
    schedule.fail.set(false);
    assert!(ask(Configure).unwrap().scheduled);
    schedule.active.set(false);
    assert_eq!(ask(Status).unwrap().health, "Schedule needs repair");
    let path = helm_testkit::storage::cargo_session(&root, 260, false).unwrap();
    assert_eq!(ask(Check).unwrap().removed, 0);
    assert!(path.exists());
    assert!(ask(Repair).unwrap().scheduled);
    let lock = reclaim::lock(&store.dir).unwrap();
    assert!(ask(Check).is_err());
    drop(lock);
    let result = ask(Check).unwrap();
    assert_eq!(result.removed, 263, "{result:?}");
    assert!(result.drives[0].shortfall > 0);
    assert!(!path.exists());
    schedule.refuse_removal.set(true);
    assert!(ask(Disable).is_err());
    let off = ask(Status).unwrap();
    assert!(!off.enabled && !off.automatic);
    assert_eq!(off.health, "Old schedule remains");
    schedule.refuse_removal.set(false);
    assert!(!ask(Disable).unwrap().enabled);
    assert!(!schedule.active.get());
}

#[test]
fn incomplete_scans_are_visible_without_repeating_every_healthy_check() {
    let tmp = tempfile::tempdir().unwrap();
    let store = ManagedStore::at(tmp.path().join("config"));
    let root = tmp.path().join("projects");
    fs::create_dir_all(root.join("a/b/c/d/e/f/g/h/i/j/k/l/m")).unwrap();
    let ask = |action| {
        store
            .protect(&StorageRequest {
                action,
                manual: true,
                watch: vec![root.clone()],
                keep_free: "1M".into(),
                yes: true,
                ..Default::default()
            })
            .unwrap()
    };
    ask(StorageAction::Configure);
    let lock = reclaim::lock(&store.dir).unwrap();
    assert!(store
        .protect(&StorageRequest {
            action: StorageAction::Check,
            ..Default::default()
        })
        .is_err());
    assert!(ask(StorageAction::Status)
        .notes
        .iter()
        .any(|note| note.contains("Last background check failed")));
    drop(lock);
    assert!(ask(StorageAction::Check).incomplete);
    assert!(!ask(StorageAction::Status)
        .notes
        .iter()
        .any(|note| note.contains("Last background check failed")));
    fs::create_dir(root.join("node_modules")).unwrap();
    assert_eq!(ask(StorageAction::Check).total, 0);
    assert!(ask(StorageAction::Status).last_check.is_none());
    assert_eq!(ask(StorageAction::Scan).total, 1);
    fs::rename(&root, tmp.path().join("old")).unwrap();
    fs::create_dir(&root).unwrap();
    assert!(ask(StorageAction::Scan).incomplete);
    assert!(ask(StorageAction::Status).drives[0].free.is_none());
}
