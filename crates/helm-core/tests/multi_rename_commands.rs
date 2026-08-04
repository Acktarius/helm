//! `file.multi_rename.*` commands — preview / apply / undo through the registry.
//!
//! Asserts domain side effects on FakeVfs (names present/absent), not that a
//! dispatch merely returned `Ok`. Mirrors `file_commands.rs` Panel harness.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use helm_api::{
    ApiError, ApiErrorKind, Command, JobInfo, JobState, PaneSide, Query, QueryResult, TabId,
    WindowResult,
};
use helm_core::{
    build_registry, default_keymap, handle_command, handle_query, Chord, Keymap, PreviewStatus,
    Registry, Resolution, Workspace,
};
use helm_testkit::FakeVfs;
use helm_vfs::{ListOptions, MountTable, VPath, VfsProvider};
use serde_json::{json, Value};

const LEFT: &str = "/left";
const RIGHT: &str = "/right";

fn vp(path: &str) -> VPath {
    VPath::parse(path).expect("valid test path")
}

fn tree() -> Arc<FakeVfs> {
    Arc::new(
        FakeVfs::builder()
            .dir(LEFT)
            .dir(RIGHT)
            .file_with_content("/left/alpha.txt", b"alpha".to_vec())
            .file_with_content("/left/beta.txt", b"beta".to_vec())
            .file_with_content("/left/gamma.log", b"gamma".to_vec())
            .file_with_content("/right/delta.dat", b"delta".to_vec())
            .build(),
    )
}

fn names(vfs: &FakeVfs, dir: &str) -> BTreeSet<String> {
    vfs.list(&vp(dir), ListOptions::default())
        .expect("list")
        .map(|entry| entry.expect("entry").name.display())
        .collect()
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn until(what: &str, mut predicate: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !predicate() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn settled(info: &JobInfo) -> bool {
    info.state.is_terminal()
        || info.state == JobState::Paused
        || info.state == JobState::AwaitingDecision
}

struct Panel {
    ws: Workspace,
    registry: Registry<Workspace>,
    keymap: Keymap,
    vfs: Arc<FakeVfs>,
}

impl Panel {
    fn open() -> Self {
        let vfs = tree();
        let provider = Arc::clone(&vfs) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), Arc::clone(&provider));

        let mut ws = Workspace::new(table, vp(LEFT), vp(RIGHT)).expect("workspace must open");
        let engine = helm_ops::Engine::new(provider, ws.job_event_sink());
        ws.attach_engine(Arc::new(engine));

        let mut panel = Self {
            ws,
            registry: build_registry().expect("registry must build"),
            keymap: default_keymap().expect("shipped default keymap must load"),
            vfs,
        };
        panel.wait_listed();
        panel
    }

    fn ask(&mut self, query: Query) -> QueryResult {
        handle_query(Some(&mut self.ws), &self.registry, &self.keymap, query)
            .expect("query must answer")
    }

    fn exec(&mut self, id: &str, args: Value) -> Result<(), ApiError> {
        handle_command(
            &mut self.ws,
            &self.registry,
            Command::Execute {
                id: id.to_owned(),
                args,
            },
        )
        .map(|_| ())
    }

    fn tab(&mut self, pane: PaneSide) -> TabId {
        match self.ask(Query::Workspace) {
            QueryResult::Workspace(snapshot) => match pane {
                PaneSide::Left => snapshot.left.active_tab,
                PaneSide::Right => snapshot.right.active_tab,
            },
            other => panic!("expected QueryResult::Workspace, got {other:?}"),
        }
    }

    fn window(&mut self, pane: PaneSide) -> WindowResult {
        let tab = self.tab(pane);
        match self.ask(Query::ListWindow {
            tab,
            offset: 0,
            len: u32::MAX,
        }) {
            QueryResult::Window(window) => window,
            other => panic!("expected QueryResult::Window, got {other:?}"),
        }
    }

    fn wait_listed(&mut self) {
        until("both panes to finish enumerating", || {
            self.window(PaneSide::Left).complete && self.window(PaneSide::Right).complete
        });
    }

    fn focus(&mut self, pane: PaneSide, name: &str) {
        let index = self
            .window(pane)
            .rows
            .iter()
            .position(|row| row.name == name)
            .unwrap_or_else(|| panic!("`{name}` must be visible in the {pane:?} pane"));
        self.exec("cursor.to", json!({ "index": index }))
            .expect("cursor.to must succeed for a visible row");
    }

    fn select(&mut self, pattern: &str) {
        self.exec("select.pattern", json!({ "pattern": pattern }))
            .expect("select.pattern must succeed");
    }

    fn jobs(&mut self) -> Vec<JobInfo> {
        match self.ask(Query::Jobs) {
            QueryResult::Jobs(jobs) => jobs,
            other => panic!("expected QueryResult::Jobs, got {other:?}"),
        }
    }

    fn settle(&mut self) -> Vec<JobInfo> {
        until("every queued job to stop moving on its own", || {
            self.jobs().iter().all(settled)
        });
        self.jobs()
    }

    fn one_completed_job(&mut self, verb: &str) -> JobInfo {
        let jobs = self.settle();
        let matching: Vec<_> = jobs.into_iter().filter(|j| j.verb == verb).collect();
        assert_eq!(
            matching.len(),
            1,
            "exactly one `{verb}` job expected among settled jobs"
        );
        let job = matching.into_iter().next().expect("one job");
        assert_eq!(
            job.state,
            JobState::Completed,
            "`{verb}` must finish cleanly, got {:?}",
            job.state
        );
        job
    }
}

fn sr_args(search: &str, replace: &str) -> Value {
    json!({
        "search": search,
        "replace": replace,
    })
}

/// Apply renames two selected files; names change on the VFS.
#[test]
fn apply_renames_selection_as_one_multi_rename_job() {
    let mut panel = Panel::open();
    panel.select("*.txt");

    panel
        .exec("file.multi_rename.apply", sr_args(".txt", ".bak"))
        .expect("apply must dispatch");
    panel.one_completed_job("multi-rename");

    assert_eq!(
        names(&panel.vfs, LEFT),
        set(&["alpha.bak", "beta.bak", "gamma.log"]),
        "both selected .txt files must land under the replace destinations"
    );
}

/// Undo after a clean apply restores original basenames.
#[test]
fn multi_rename_undo_restores_original_names() {
    let mut panel = Panel::open();
    panel.select("*.txt");

    panel
        .exec("file.multi_rename.apply", sr_args(".txt", ".bak"))
        .expect("apply");
    panel.one_completed_job("multi-rename");

    panel
        .exec("file.multi_rename.undo", Value::Null)
        .expect("undo must dispatch");
    // Two multi-rename jobs: apply + undo. Wait for the latest to complete.
    until("undo multi-rename to complete", || {
        panel
            .jobs()
            .iter()
            .filter(|j| j.verb == "multi-rename")
            .count()
            == 2
            && panel
                .jobs()
                .iter()
                .filter(|j| j.verb == "multi-rename")
                .all(|j| j.state == JobState::Completed)
    });

    assert_eq!(
        names(&panel.vfs, LEFT),
        set(&["alpha.txt", "beta.txt", "gamma.log"]),
        "undo must restore the original basenames"
    );
}

/// Preview computes rows and must not write.
#[test]
fn multi_rename_preview_returns_rows_without_writing() {
    let mut panel = Panel::open();
    panel.select("*.txt");
    let before = names(&panel.vfs, LEFT);

    panel
        .exec("file.multi_rename.preview", sr_args(".txt", ".bak"))
        .expect("preview must dispatch");

    assert!(
        panel.jobs().is_empty(),
        "preview must not submit a job, got {:?}",
        panel.jobs()
    );
    assert_eq!(
        names(&panel.vfs, LEFT),
        before,
        "preview must not mutate the filesystem"
    );

    let rows = panel
        .ws
        .multi_rename_preview()
        .expect("preview must store rows on the workspace");
    assert_eq!(rows.len(), 2, "two selected .txt files");
    for row in rows {
        assert!(
            row.source.ends_with(".txt"),
            "source should be a selected basename, got {}",
            row.source
        );
        assert!(
            row.destination.ends_with(".bak"),
            "destination should apply replace, got {}",
            row.destination
        );
        assert_eq!(row.status, PreviewStatus::Ok);
    }
}

/// Apply refuses Collision and submits nothing.
#[test]
fn multi_rename_apply_refuses_collision_without_submitting() {
    let mut panel = Panel::open();
    // Rename alpha.txt → gamma.log, which already exists as a non-participant.
    panel.focus(PaneSide::Left, "alpha.txt");

    let err = panel
        .exec("file.multi_rename.apply", sr_args("alpha.txt", "gamma.log"))
        .expect_err("collision must refuse");
    assert_eq!(
        err.kind,
        ApiErrorKind::MultiRenameCollision,
        "typed collision error, got {err:?}"
    );
    assert!(
        panel.jobs().is_empty(),
        "refused apply must queue nothing, got {:?}",
        panel.jobs()
    );
    assert_eq!(
        names(&panel.vfs, LEFT),
        set(&["alpha.txt", "beta.txt", "gamma.log"]),
        "filesystem must be untouched"
    );
}

/// Undo with no armed slot fails closed.
#[test]
fn multi_rename_undo_without_prior_apply_fails_closed() {
    let mut panel = Panel::open();
    let err = panel
        .exec("file.multi_rename.undo", Value::Null)
        .expect_err("undo without slot must fail");
    assert_eq!(
        err.kind,
        ApiErrorKind::MultiRenameNoUndo,
        "typed no-undo error, got {err:?}"
    );
    assert!(panel.jobs().is_empty());
}

/// Multi-rename commands are discoverable in the catalog.
#[test]
fn multi_rename_commands_are_discoverable() {
    let registry = build_registry().expect("registry");
    let ids: BTreeSet<&str> = registry.enumerate().iter().map(|m| m.id.as_str()).collect();
    for expected in [
        "file.multi_rename.preview",
        "file.multi_rename.apply",
        "file.multi_rename.undo",
    ] {
        assert!(
            ids.contains(expected),
            "missing required command id `{expected}`"
        );
    }
}

/// keymap: Ctrl+M → file.multi_rename.preview
#[test]
fn ctrl_m_resolves_to_multi_rename_preview() {
    let keymap = default_keymap().expect("load");
    let chord: Chord = "Ctrl+M".parse().expect("parse Ctrl+M");
    match keymap.resolver().feed(chord) {
        Resolution::Command { id, .. } => {
            assert_eq!(
                id, "file.multi_rename.preview",
                "Ctrl+M must bind multi-rename preview"
            );
        }
        other => panic!("expected Resolution::Command, got {other:?}"),
    }
}
