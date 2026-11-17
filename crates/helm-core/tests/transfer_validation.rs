//! Transfer preflight through the real headless query boundary.
#![allow(clippy::expect_used, clippy::panic)]

use helm_api::Query;
use helm_core::{build_registry, default_keymap, handle_query, PaneSide, Workspace};
use helm_testkit::{FakeVfs, FaultRule, OpKind};
use helm_vfs::{
    Capabilities, FileType, ListOptions, ListingStream, Metadata, VfsError, VfsProvider,
};
use helm_vfs::{MountTable, VPath};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const PAYLOAD: &[u8] = b"payload";

fn path(s: &str) -> VPath {
    VPath::parse(s).expect("fixture path")
}

fn fixture(
    directory: bool,
) -> (
    Workspace,
    Arc<FakeVfs>,
    Arc<helm_ops::Engine>,
    tempfile::TempDir,
) {
    let mut builder = FakeVfs::builder().dir("/src").dir("/out");
    builder = if directory {
        builder
            .dir("/src/tree")
            .file_with_content("/src/tree/leaf", PAYLOAD)
    } else {
        builder.file_with_content("/src/a", PAYLOAD)
    };
    let vfs = Arc::new(builder.build());
    let mut mounts = MountTable::new();
    mounts.mount(VPath::root(), vfs.clone());
    let mut ws = Workspace::new(mounts, path("/src"), path("/out")).expect("workspace");
    while !ws
        .column(PaneSide::Left)
        .active()
        .file()
        .expect("file")
        .session()
        .is_complete()
    {
        std::thread::yield_now();
    }
    ws.select_all().expect("choose source");
    let temp = tempfile::tempdir().expect("queue directory");
    let engine = Arc::new(
        helm_ops::Engine::open_with_provider_identity(
            vfs.clone(),
            helm_ops::ProviderIdentity::new("fake:transfer-validation"),
            helm_ops::Journal::open(temp.path().join("queue.jsonl")).expect("journal"),
            ws.job_event_sink(),
        )
        .expect("engine"),
    );
    ws.attach_engine(engine.clone());
    (ws, vfs, engine, temp)
}

fn query(ws: &mut Workspace, value: Value) -> Value {
    let q: Query = serde_json::from_value(value).expect("production query exists");
    serde_json::to_value(
        handle_query(
            Some(ws),
            &build_registry().expect("registry"),
            &default_keymap().expect("keymap"),
            q,
        )
        .expect("query executes"),
    )
    .expect("wire result")
}

fn draft(ws: &mut Workspace) -> Value {
    query(ws, json!({"PrepareTransfer":{"operation":"Copy"}}))["TransferDraft"].clone()
}

fn validate(ws: &mut Workspace, capture: &Value, destination: &str) -> Value {
    query(
        ws,
        json!({"ValidateTransfer":{"capture":capture,"destination":destination}}),
    )["TransferValidation"]
        .clone()
}

#[test]
fn ux_d6_transfer_capture_survives_a_listing_generation_change() {
    let (mut ws, _, _, _) = fixture(false);
    let d = draft(&mut ws);
    let session = ws
        .column(PaneSide::Left)
        .active()
        .file()
        .expect("file")
        .session();
    let generation = session.generation();
    session.set_sort(helm_core::SortKey::Size, helm_core::SortDirection::Desc);
    assert_ne!(session.generation(), generation);
    assert_eq!(
        validate(&mut ws, &d["capture"], "/out")["refusal"],
        Value::Null
    );
    ws.clear_selection().expect("changed choice");
    assert_eq!(
        validate(&mut ws, &d["capture"], "/out")["refusal"],
        "StaleCapture"
    );
}

#[test]
fn transfer_validation_interprets_targets_and_never_submits_or_writes() {
    let (mut ws, vfs, engine, temp) = fixture(false);
    for operation in [
        OpKind::Write,
        OpKind::WriteChunk,
        OpKind::Mkdir,
        OpKind::Delete,
        OpKind::Rename,
        OpKind::NoReplacePublish,
        OpKind::StashUndoBackup,
    ] {
        vfs.schedule(FaultRule::delay(operation, std::time::Duration::ZERO));
    }
    let before_queue = format!("{:?}", engine.queue_summary());
    let before_jobs = format!("{:?}", engine.jobs());
    let before_src = vfs.inspect(&path("/src")).expect("source snapshot");
    let before_out = vfs.inspect(&path("/out")).expect("target snapshot");
    let journal = std::fs::read(temp.path().join("queue.jsonl")).expect("journal bytes");
    let d = draft(&mut ws);
    assert_eq!(d["count"], before_src.published.len() as u64);
    assert_eq!(d["total_bytes"], PAYLOAD.len() as u64);
    assert_eq!(d["destination"], "/out");
    for _ in 0..3 {
        let directory = validate(&mut ws, &d["capture"], "/out");
        assert_eq!(directory["interpretation"], "Directory");
        assert_eq!(directory["refusal"], Value::Null);
        let exact = validate(&mut ws, &d["capture"], "/out/new");
        assert_eq!(exact["interpretation"], "ExactPath");
        assert_eq!(exact["refusal"], Value::Null);
        let absent = validate(&mut ws, &d["capture"], "/missing/");
        assert_eq!(absent["interpretation"], "Directory");
        assert_eq!(absent["refusal"], "MissingDirectory");
        assert_eq!(
            validate(&mut ws, &d["capture"], "/src")["refusal"],
            "SameSource"
        );
        assert_eq!(
            validate(&mut ws, &d["capture"], "/src/a")["refusal"],
            "SameSource"
        );
    }
    assert_eq!(format!("{:?}", engine.queue_summary()), before_queue);
    assert_eq!(format!("{:?}", engine.jobs()), before_jobs);
    assert_eq!(
        vfs.inspect(&path("/src")).expect("source after"),
        before_src
    );
    assert_eq!(
        vfs.inspect(&path("/out")).expect("target after"),
        before_out
    );
    assert_eq!(
        std::fs::read(temp.path().join("queue.jsonl")).expect("journal after"),
        journal
    );
    assert!(
        vfs.fault_reports()
            .iter()
            .all(|report| report.calls_seen == 0),
        "a write-and-abandon probe is forbidden even if snapshots look unchanged: {:?}",
        vfs.fault_reports()
    );
}

#[test]
fn transfer_validation_refuses_descendants_and_stale_or_foreign_captures() {
    let (mut ws, _, _, _) = fixture(true);
    let d = draft(&mut ws);
    assert_eq!(d["total_bytes"], Value::Null, "directory total is unknown");
    assert_eq!(
        validate(&mut ws, &d["capture"], "/src/tree")["refusal"],
        "Descendant"
    );
    assert_eq!(
        validate(&mut ws, &d["capture"], "/src/tree/new")["refusal"],
        "Descendant"
    );
    ws.clear_selection().expect("change chosen set");
    // A fresh capture evicts the old capture; unrelated workspaces never own it.
    let (mut foreign, _, _, _) = fixture(false);
    assert_eq!(
        validate(&mut foreign, &d["capture"], "/out")["refusal"],
        "StaleCapture"
    );
    ws.cursor_first().expect("move source cursor");
    ws.select_all().expect("restore marks changes revision");
    assert_eq!(
        validate(&mut ws, &d["capture"], "/out")["refusal"],
        "StaleCapture"
    );
}

#[test]
fn transfer_validation_many_items_always_need_an_existing_directory() {
    let (mut ws, _, _, _) = fixture(false);
    // Mounting a real fake with two files keeps the chosen set inside Rust.
    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/src")
            .dir("/out")
            .file("/src/a", 11)
            .file("/src/b", 23)
            .build(),
    );
    let mut mounts = MountTable::new();
    mounts.mount(VPath::root(), vfs.clone());
    let mut many = Workspace::new(mounts, path("/src"), path("/out")).expect("many workspace");
    while !many
        .column(PaneSide::Left)
        .active()
        .file()
        .expect("file")
        .session()
        .is_complete()
    {
        std::thread::yield_now();
    }
    many.select_all().expect("choose all");
    let source = vfs.inspect(&path("/src")).expect("fixture entries");
    let d = draft(&mut many);
    assert_eq!(d["count"], source.published.len() as u64);
    assert_eq!(
        d["total_bytes"],
        source
            .published
            .iter()
            .map(|e| e.metadata.size)
            .sum::<u64>()
    );
    let result = validate(&mut many, &d["capture"], "/out/missing");
    assert_eq!(result["interpretation"], "Directory");
    assert_eq!(result["refusal"], "MissingDirectory");
    assert_eq!(
        validate(&mut ws, &d["capture"], "/out")["refusal"],
        "StaleCapture"
    );
}

#[test]
fn transfer_validation_ownership_bounds_and_path_normalization() {
    let (mut ws, _, _, _) = fixture(false);
    let d = draft(&mut ws);
    assert_eq!(
        validate(&mut ws, &d["capture"], "/out/../out/./new")["resolved_destination"],
        "/out/new"
    );
    assert_eq!(
        validate(&mut ws, &d["capture"], "relative")["refusal"],
        "InvalidPath"
    );
    assert_eq!(
        validate(&mut ws, &d["capture"], &"x".repeat(1025))["refusal"],
        "InvalidPath"
    );
    let obsolete =
        ws.prepare_transfer_validation(d["capture"].as_u64().expect("id"), "/out/old".into());
    let busy = validate(&mut ws, &d["capture"], "/out/new");
    assert_eq!(
        busy["refusal"], "Busy",
        "retention alone does not bound in-flight probes"
    );
    let old = obsolete.perform();
    assert_eq!(
        serde_json::to_value(ws.finish_transfer_validation(old)).expect("old result")["refusal"],
        "StaleCapture"
    );
    assert_eq!(
        validate(&mut ws, &d["capture"], "/out/new")["refusal"],
        Value::Null
    );
    let replacement = draft(&mut ws);
    assert_ne!(d["capture"], replacement["capture"]);
    assert_eq!(
        validate(&mut ws, &d["capture"], "/out")["refusal"],
        "StaleCapture"
    );
    query(
        &mut ws,
        json!({"ReleaseTransfer":{"capture":replacement["capture"]}}),
    );
    assert_eq!(
        validate(&mut ws, &replacement["capture"], "/out")["refusal"],
        "StaleCapture"
    );
    assert_eq!(
        validate(&mut ws, &replacement["capture"], &"x".repeat(1025))["destination"],
        ""
    );
}

struct RenameOnlyProvider(Arc<FakeVfs>);
impl VfsProvider for RenameOnlyProvider {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            list: true,
            metadata: true,
            rename: true,
            ..Capabilities::default()
        }
    }
    fn list(&self, p: &VPath, options: ListOptions) -> Result<ListingStream, VfsError> {
        self.0.list(p, options)
    }
    fn metadata(&self, p: &VPath) -> Result<Metadata, VfsError> {
        self.0.metadata(p)
    }
    fn rename(
        &self,
        a: &VPath,
        b: &VPath,
        options: helm_vfs::RenameOptions,
    ) -> Result<(), VfsError> {
        self.0.rename(a, b, options)
    }
}

struct SharedNamespaceProvider {
    inner: Arc<FakeVfs>,
    namespace: Option<&'static str>,
}
impl VfsProvider for SharedNamespaceProvider {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            metadata_no_follow: false,
            read_bounded_no_follow: false,
            ..self.inner.capabilities()
        }
    }
    fn stable_undo_identity(&self) -> Option<String> {
        self.namespace.map(str::to_owned)
    }
    fn list(&self, p: &VPath, options: ListOptions) -> Result<ListingStream, VfsError> {
        self.inner.list(p, options)
    }
    fn metadata(&self, p: &VPath) -> Result<Metadata, VfsError> {
        self.inner.metadata(p)
    }
}

#[test]
fn transfer_validation_distinct_provider_handles_do_not_prove_disjoint_storage() {
    for (source_namespace, target_namespace, expected) in [
        (None, None, "IdentityUnavailable"),
        (
            Some("fake:source"),
            Some("fake:target"),
            "IdentityUnavailable",
        ),
        (Some("fake:shared"), Some("fake:shared"), "Descendant"),
    ] {
        let inner = Arc::new(
            FakeVfs::builder()
                .dir("/src")
                .dir("/src/tree")
                .dir("/out")
                .build(),
        );
        let mut mounts = MountTable::new();
        mounts.mount(
            path("/left"),
            Arc::new(SharedNamespaceProvider {
                inner: inner.clone(),
                namespace: source_namespace,
            }),
        );
        mounts.mount(
            path("/right"),
            Arc::new(SharedNamespaceProvider {
                inner,
                namespace: target_namespace,
            }),
        );
        let mut ws = Workspace::new(mounts, path("/left/src"), path("/right/out"))
            .expect("shared alias workspace");
        while !ws
            .column(PaneSide::Left)
            .active()
            .file()
            .expect("file")
            .session()
            .is_complete()
        {
            std::thread::yield_now();
        }
        ws.select_all().expect("choose directory");
        let d = draft(&mut ws);
        assert_eq!(
            validate(&mut ws, &d["capture"], "/right/src/tree")["refusal"],
            expected,
            "separate handles can expose the very same directory tree"
        );
    }
}

#[test]
fn transfer_validation_move_uses_real_rename_capabilities_and_cross_provider_fallback_rules() {
    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/src")
            .dir("/src/tree")
            .file("/src/tree/leaf", 7)
            .dir("/out")
            .build(),
    );
    let mut mounts = MountTable::new();
    mounts.mount(VPath::root(), Arc::new(RenameOnlyProvider(vfs.clone())));
    let mut ws = Workspace::new(mounts, path("/src"), path("/out")).expect("rename-only workspace");
    while !ws
        .column(PaneSide::Left)
        .active()
        .file()
        .expect("file")
        .session()
        .is_complete()
    {
        std::thread::yield_now();
    }
    ws.select_all().expect("choose directory");
    let d =
        query(&mut ws, json!({"PrepareTransfer":{"operation":"Move"}}))["TransferDraft"].clone();
    let proposed = validate(&mut ws, &d["capture"], "/out");
    // This is an actual supported Engine move, not an imagined flag combination.
    let queue = tempfile::tempdir().expect("queue");
    let engine = helm_ops::Engine::open_with_provider_identity(
        ws.vfs_provider(),
        helm_ops::ProviderIdentity::new("fake:rename-only"),
        helm_ops::Journal::open(queue.path().join("queue.jsonl")).expect("journal"),
        ws.job_event_sink(),
    )
    .expect("engine");
    let job = engine
        .submit(helm_ops::JobSpec::new(
            helm_ops::JobRequest::Move {
                sources: vec![path("/src/tree")],
                destination: path("/out"),
            },
            helm_api::ConflictPolicy::Fail,
        ))
        .expect("move");
    assert_eq!(engine.wait(job), Some(helm_api::JobState::Completed));
    assert!(vfs.metadata(&path("/out/tree/leaf")).is_ok());
    assert!(vfs.metadata(&path("/src/tree")).is_err());
    assert_eq!(
        proposed["refusal"],
        Value::Null,
        "preflight must accept the move the real engine can complete"
    );

    let mut mounts = MountTable::new();
    mounts.mount(
        path("/src"),
        Arc::new(RenameOnlyProvider(Arc::new(
            FakeVfs::builder().file("/a", 3).build(),
        ))),
    );
    mounts.mount(path("/out"), Arc::new(FakeVfs::builder().dir("/").build()));
    let mut ws =
        Workspace::new(mounts, path("/src"), path("/out")).expect("cross-provider workspace");
    while !ws
        .column(PaneSide::Left)
        .active()
        .file()
        .expect("file")
        .session()
        .is_complete()
    {
        std::thread::yield_now();
    }
    ws.select_all().expect("source");
    let d =
        query(&mut ws, json!({"PrepareTransfer":{"operation":"Move"}}))["TransferDraft"].clone();
    assert_eq!(
        validate(&mut ws, &d["capture"], "/out")["refusal"],
        "UnsupportedSource",
        "cross-provider move needs copy/delete fallback"
    );
}

struct CountingProvider {
    inner: FakeVfs,
    metadata_calls: AtomicUsize,
    alias: bool,
}
impl VfsProvider for CountingProvider {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            metadata_no_follow: false,
            read_bounded_no_follow: false,
            ..self.inner.capabilities()
        }
    }
    fn list(&self, p: &VPath, options: ListOptions) -> Result<ListingStream, VfsError> {
        self.inner.list(p, options)
    }
    fn metadata(&self, p: &VPath) -> Result<Metadata, VfsError> {
        self.metadata_calls.fetch_add(1, Ordering::Relaxed);
        let mut m = self.inner.metadata(p)?;
        if self.alias && p == &path("/out/alias") {
            m.file_type = FileType::Symlink { target: None };
        }
        if self.alias && p == &path("/out/known") {
            m.file_type = FileType::Symlink {
                target: Some(helm_vfs::TargetKind::Dir),
            };
        }
        Ok(m)
    }
}

#[test]
fn transfer_validation_provider_work_does_not_grow_with_large_chosen_set() {
    let mut builder = FakeVfs::builder().dir("/src").dir("/out");
    for i in 0..2000 {
        builder = builder.file(&format!("/src/item{i}"), i);
    }
    let provider = Arc::new(CountingProvider {
        inner: builder.build(),
        metadata_calls: AtomicUsize::new(0),
        alias: false,
    });
    let mut mounts = MountTable::new();
    mounts.mount(VPath::root(), provider.clone());
    let mut ws = Workspace::new(mounts, path("/src"), path("/out")).expect("large workspace");
    while !ws
        .column(PaneSide::Left)
        .active()
        .file()
        .expect("file")
        .session()
        .is_complete()
    {
        std::thread::yield_now();
    }
    ws.select_all().expect("large chosen set");
    let d = draft(&mut ws);
    provider.metadata_calls.store(0, Ordering::Relaxed);
    for _ in 0..3 {
        assert_eq!(
            validate(&mut ws, &d["capture"], "/out")["refusal"],
            Value::Null
        );
    }
    let calls = provider.metadata_calls.load(Ordering::Relaxed);
    assert!(calls <= 30, "three shallow preflights must use bounded shared-folder evidence, got {calls} metadata calls");
}

#[test]
fn transfer_validation_unknown_symlink_and_alias_ancestors_are_refused() {
    let provider = Arc::new(CountingProvider {
        inner: FakeVfs::builder()
            .dir("/src")
            .file("/src/a", 3)
            .dir("/out")
            .dir("/out/alias")
            .dir("/out/alias/nested")
            .dir("/out/known")
            .build(),
        metadata_calls: AtomicUsize::new(0),
        alias: true,
    });
    let mut mounts = MountTable::new();
    mounts.mount(VPath::root(), provider);
    let mut ws = Workspace::new(mounts, path("/src"), path("/out")).expect("alias workspace");
    while !ws
        .column(PaneSide::Left)
        .active()
        .file()
        .expect("file")
        .session()
        .is_complete()
    {
        std::thread::yield_now();
    }
    ws.select_all().expect("choose source");
    let d = draft(&mut ws);
    assert_eq!(
        validate(&mut ws, &d["capture"], "/out/alias")["refusal"],
        "UnsupportedDirectoryAlias"
    );
    assert_eq!(
        validate(&mut ws, &d["capture"], "/out/alias/nested")["refusal"],
        "UnsupportedDirectoryAlias"
    );
    let known = validate(&mut ws, &d["capture"], "/out/known");
    assert_eq!(known["interpretation"], "Directory");
    assert_eq!(known["refusal"], "UnsupportedDirectoryAlias");
}

#[test]
fn transfer_validation_nested_mount_rerouting_invalidates_capture_and_inflight_result() {
    let (mut ws, _, _, _) = fixture(false);
    let d = draft(&mut ws);
    let nested = Arc::new(FakeVfs::builder().dir("/").build());
    ws.mounted_provider().mount(path("/src/a"), nested.clone());
    assert_eq!(
        validate(&mut ws, &d["capture"], "/out")["refusal"],
        "StaleCapture"
    );

    let (mut ws, _, _, _) = fixture(false);
    let d = draft(&mut ws);
    let prepared =
        ws.prepare_transfer_validation(d["capture"].as_u64().expect("capture id"), "/out".into());
    let outcome = prepared.perform();
    ws.mounted_provider().mount(path("/src/a"), nested);
    assert_eq!(
        serde_json::to_value(ws.finish_transfer_validation(outcome)).expect("result")["refusal"],
        "StaleCapture"
    );
}

struct InsensitiveProvider(FakeVfs);
impl VfsProvider for InsensitiveProvider {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            metadata_no_follow: false,
            read_bounded_no_follow: false,
            ..self.0.capabilities()
        }
    }
    fn list(&self, p: &VPath, options: ListOptions) -> Result<ListingStream, VfsError> {
        self.0
            .list(&path(&p.display().to_ascii_lowercase()), options)
    }
    fn metadata(&self, p: &VPath) -> Result<Metadata, VfsError> {
        self.0.metadata(&path(&p.display().to_ascii_lowercase()))
    }
    fn case_insensitive_names(&self, _: &VPath) -> bool {
        true
    }
}

#[test]
fn transfer_validation_case_aliases_obey_the_selected_provider() {
    let mut mounts = MountTable::new();
    mounts.mount(
        VPath::root(),
        Arc::new(InsensitiveProvider(
            FakeVfs::builder()
                .dir("/src")
                .dir("/src/tree")
                .dir("/out")
                .build(),
        )),
    );
    let mut ws = Workspace::new(mounts, path("/src"), path("/out")).expect("insensitive workspace");
    while !ws
        .column(PaneSide::Left)
        .active()
        .file()
        .expect("file")
        .session()
        .is_complete()
    {
        std::thread::yield_now();
    }
    ws.select_all().expect("choose directory");
    let d = draft(&mut ws);
    assert_eq!(
        validate(&mut ws, &d["capture"], "/SRC/TREE/new")["refusal"],
        "Descendant"
    );
    assert_eq!(
        validate(&mut ws, &d["capture"], "/SRC")["refusal"],
        "SameSource"
    );
}

#[test]
fn transfer_validation_native_geometry_is_provider_owned() {
    let (mut ws, _, _, _) = fixture(false);
    let d = draft(&mut ws);
    assert_eq!(
        validate(&mut ws, &d["capture"], "/out/valid:leaf")["refusal"],
        Value::Null
    );
    if cfg!(windows) {
        ws.mounted_provider()
            .mount(path("/C"), Arc::new(FakeVfs::builder().dir("/out").build()));
        let windows = draft(&mut ws);
        assert_eq!(
            validate(&mut ws, &windows["capture"], "c:\\out\\folder\\..\\new")
                ["resolved_destination"],
            "/C/out/new"
        );
        assert_eq!(
            validate(&mut ws, &windows["capture"], "C:\\..\\escape")["refusal"],
            "InvalidPath"
        );
        assert_eq!(
            validate(&mut ws, &windows["capture"], "C:relative")["refusal"],
            "InvalidPath"
        );
        let missing = validate(&mut ws, &windows["capture"], "C:\\missing\\");
        assert_eq!(missing["interpretation"], "Directory");
        assert_eq!(missing["refusal"], "MissingDirectory");
    }

    let temp = tempfile::tempdir().expect("owned native fixture");
    std::fs::create_dir(temp.path().join("src")).expect("source dir");
    std::fs::create_dir(temp.path().join("out")).expect("target dir");
    std::fs::write(temp.path().join("src/a"), PAYLOAD).expect("source payload");
    let mut mounts = MountTable::new();
    mounts.mount(
        VPath::root(),
        Arc::new(helm_vfs::LocalProvider::new(temp.path().to_owned())),
    );
    let mut native = Workspace::new(mounts, path("/src"), path("/out")).expect("native workspace");
    while !native
        .column(PaneSide::Left)
        .active()
        .file()
        .expect("file")
        .session()
        .is_complete()
    {
        std::thread::yield_now();
    }
    native.select_all().expect("source");
    let d = draft(&mut native);
    assert_eq!(
        validate(&mut native, &d["capture"], "/out/new")["refusal"],
        Value::Null
    );
    assert_eq!(
        validate(&mut native, &d["capture"], "/src")["refusal"],
        "SameSource"
    );
    if cfg!(windows) {
        assert_eq!(
            validate(&mut native, &d["capture"], "/out/bad?leaf")["refusal"],
            "InvalidPath"
        );
    }
    assert!(
        !temp.path().join("out/new").exists(),
        "preflight must never publish a native target"
    );
}

#[test]
fn transfer_validation_raw_source_names_do_not_turn_into_lossy_decoys() {
    #[cfg(windows)]
    let raw = {
        use std::os::windows::ffi::OsStringExt;
        std::ffi::OsString::from_wide(&[b'a' as u16, 0xd800])
    };
    #[cfg(unix)]
    let raw = {
        use std::os::unix::ffi::OsStringExt;
        std::ffi::OsString::from_vec(vec![b'a', 0xff])
    };
    let display = raw.to_string_lossy().to_string();
    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/src")
            .dir("/out")
            .file_named("/src", raw.clone(), 5)
            .file_named("/src", display.clone(), 9)
            .build(),
    );
    let mut mounts = MountTable::new();
    mounts.mount(VPath::root(), vfs.clone());
    let mut ws = Workspace::new(mounts, path("/src"), path("/out")).expect("raw workspace");
    while !ws
        .column(PaneSide::Left)
        .active()
        .file()
        .expect("file")
        .session()
        .is_complete()
    {
        std::thread::yield_now();
    }
    let entries = vfs
        .inspect(&path("/src"))
        .expect("raw source entries")
        .published;
    let raw_index = entries
        .iter()
        .position(|e| e.name.as_os_str() == raw.as_os_str())
        .expect("raw identity exists");
    // Both display names collide; stable listing order follows fixture order.
    let parent = u64::from(
        ws.column(PaneSide::Left)
            .active()
            .file()
            .expect("file")
            .query_window(0, 1)
            .has_parent_entry,
    );
    ws.cursor_to(raw_index as u64 + parent)
        .expect("choose raw source");
    let d = draft(&mut ws);
    assert_eq!(d["total_bytes"], entries[raw_index].metadata.size);
    assert_eq!(
        validate(&mut ws, &d["capture"], &format!("/src/{display}"))["refusal"],
        Value::Null,
        "a different entry with the same display string is not the captured source"
    );
}
