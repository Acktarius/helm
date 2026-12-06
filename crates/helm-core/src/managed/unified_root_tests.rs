use std::path::Path;

use chrono::DateTime;
use helm_api::{ManagedLeaseState, ManagedRootLayout, ManagedRootMode};
use helm_testkit::FakeVfs;
use helm_vfs::VPath;

use super::config::{Documents, EffectiveRoot};
use super::report;

#[test]
fn fake_vfs_by_kind_root_scans_buckets_skips_symlink_buckets_and_preserves_safety() {
    let path = Path::new(if cfg!(windows) {
        r"C:\managed"
    } else {
        "/managed"
    });
    let root = EffectiveRoot {
        id: "main".into(),
        mode: ManagedRootMode::Allocate,
        path: Some(path.into()),
        kind: None,
        kinds: Some(vec!["all".into()]),
        layout: ManagedRootLayout::ByKind,
        retain_days: None,
        quarantine_days: None,
        auto_quarantine: None,
        auto_purge: None,
    };
    let documents = Documents::default();
    let config = documents.validate(Path::new("/settings")).unwrap();
    let tmp_job_path = serde_json::to_string(&path.join("tmp").join("job-1")).unwrap();
    let fake = FakeVfs::builder()
        .dir("/tmp")
        .dir("/tmp/job-1")
        .file_with_content(
            "/tmp/job-1/.helm-lease.json",
            format!(
                r#"{{"schema":"helm.lease/v1","kind":"tmp","producer":"runner","created":"2026-12-03T08:00:00Z","path":{tmp_job_path}}}"#,
            ),
        )
        .dir("/cache")
        .dir("/cache/cargo-target")
        .file("/cache/cargo-target/a.o", 128)
        .symlink("/evidence", Some(helm_vfs::TargetKind::Dir))
        .dir("/.helm-quarantine")
        .dir("/.helm-quarantine/2026-12-03")
        .build();

    let mut budget = 100;
    let report = report::scan_root(
        &fake,
        &VPath::root(),
        &root,
        &documents,
        &config,
        DateTime::from_timestamp(1_800_000_000, 0).unwrap(),
        &mut budget,
    );
    assert_eq!(report.folders.len(), 3, "folders: {:?}", report.folders);

    let cache_folder = report
        .folders
        .iter()
        .find(|f| f.path.ends_with("cargo-target"))
        .expect("cache bucket child");
    assert_eq!(cache_folder.kind.as_deref(), Some("cache"));
    assert_eq!(cache_folder.state, ManagedLeaseState::Unclassified);

    let tmp_folder = report
        .folders
        .iter()
        .find(|f| f.path.ends_with("job-1"))
        .expect("tmp bucket child");
    assert_eq!(tmp_folder.kind.as_deref(), Some("tmp"));
    assert_eq!(tmp_folder.state, ManagedLeaseState::Bound);

    let link_bucket = report
        .folders
        .iter()
        .find(|f| f.path.ends_with("evidence"))
        .expect("symlink bucket reported as link");
    assert_eq!(link_bucket.state, ManagedLeaseState::Link);
}
