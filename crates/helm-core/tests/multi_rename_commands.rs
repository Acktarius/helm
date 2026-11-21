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
    UndoInfo, UndoState, WindowResult,
};
use helm_core::{
    build_registry, default_keymap, handle_command, handle_query, Chord, Keymap, PreviewStatus,
    Registry, Resolution, Workspace,
};
use helm_testkit::{FakeVfs, FaultRule, OpKind};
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
    _journal_dir: tempfile::TempDir,
}

impl Panel {
    fn open() -> Self {
        Self::open_with_identity(true)
    }

    fn open_without_provider_identity() -> Self {
        Self::open_with_identity(false)
    }

    fn open_with_identity(configured: bool) -> Self {
        let vfs = tree();
        let provider = Arc::clone(&vfs) as Arc<dyn VfsProvider + Send + Sync>;
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), Arc::clone(&provider));

        let mut ws = Workspace::new(table, vp(LEFT), vp(RIGHT)).expect("workspace must open");
        let journal_dir = tempfile::tempdir().expect("journal directory");
        let journal =
            helm_ops::Journal::open(journal_dir.path().join("queue.jsonl")).expect("journal opens");
        let engine = if configured {
            helm_ops::Engine::open_with_provider_identity(
                provider,
                helm_ops::ProviderIdentity::new("fake:multi-rename-command"),
                journal,
                ws.job_event_sink(),
            )
        } else {
            helm_ops::Engine::open(provider, journal, ws.job_event_sink())
        }
        .expect("engine opens");
        ws.attach_engine(Arc::new(engine));

        let mut panel = Self {
            ws,
            registry: build_registry().expect("registry must build"),
            keymap: default_keymap().expect("shipped default keymap must load"),
            vfs,
            _journal_dir: journal_dir,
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
                binding_chord: None,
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

    fn undo_info(&mut self) -> UndoInfo {
        match self.ask(Query::Undo) {
            QueryResult::Undo(info) => info,
            other => panic!("expected QueryResult::Undo, got {other:?}"),
        }
    }

    fn undo_state(&mut self) -> UndoState {
        self.undo_info().state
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
    until("global multi-rename receipt to become ready", || {
        panel.undo_state() == UndoState::Ready
    });

    assert_eq!(
        names(&panel.vfs, LEFT),
        set(&["alpha.bak", "beta.bak", "gamma.log"]),
        "both selected .txt files must land under the replace destinations"
    );
}

/// UX-10: multi-rename over fed find results renames every hit in its own
/// folder — a hit from the other pane's folder must not be moved into the
/// fed tab's folder — and two hits with the same new name in different
/// folders do not collide.
#[test]
fn multi_rename_of_fed_find_results_renames_each_hit_in_its_own_folder() {
    let mut panel = Panel::open();
    panel
        .exec("find.start", json!({ "name": "*.*", "root": "/" }))
        .expect("find.start");
    until("the search to finish", || {
        panel.ws.find_session().is_some_and(|s| s.is_complete())
    });
    panel
        .exec("find.feed_to_listbox", Value::Null)
        .expect("feed");
    panel.exec("select.all", Value::Null).expect("select.all");

    panel
        .exec("file.multi_rename.apply", sr_args(".", "_x."))
        .expect("apply must dispatch");
    panel.one_completed_job("multi-rename");

    assert_eq!(
        names(&panel.vfs, LEFT),
        set(&["alpha_x.txt", "beta_x.txt", "gamma_x.log"]),
    );
    assert_eq!(
        names(&panel.vfs, RIGHT),
        set(&["delta_x.dat"]),
        "the /right hit must be renamed where it is, not moved to /left"
    );
}

/// Global undo after a clean apply restores original basenames.
#[test]
fn global_undo_restores_multi_rename_original_names() {
    let mut panel = Panel::open();
    panel.select("*.txt");

    panel
        .exec("file.multi_rename.apply", sr_args(".txt", ".bak"))
        .expect("apply");
    panel.one_completed_job("multi-rename");
    until("global multi-rename receipt to become ready", || {
        panel.undo_state() == UndoState::Ready
    });

    panel
        .exec("file.undo", Value::Null)
        .expect("undo must dispatch");
    // One ordinary apply plus one ordinary engine-owned reverse job.
    until("undo multi-rename to complete", || {
        panel
            .jobs()
            .iter()
            .any(|job| job.verb == "undo" && job.state == JobState::Completed)
    });

    assert_eq!(
        names(&panel.vfs, LEFT),
        set(&["alpha.txt", "beta.txt", "gamma.log"]),
        "undo must restore the original basenames"
    );
}

/// The compatibility alias submits the same engine-owned reverse job when the
/// global slot still belongs to this multi-rename apply.
#[test]
fn multi_rename_undo_alias_uses_matching_global_slot() {
    let mut panel = Panel::open();
    panel.select("*.txt");

    panel
        .exec("file.multi_rename.apply", sr_args(".txt", ".bak"))
        .expect("apply");
    let apply = panel.one_completed_job("multi-rename");
    until("global multi-rename receipt to become ready", || {
        let undo = panel.undo_info();
        undo.state == UndoState::Ready && undo.source_job_id == Some(apply.id)
    });

    panel
        .exec("file.multi_rename.undo", Value::Null)
        .expect("matching alias must dispatch global undo");
    panel.one_completed_job("undo");

    assert_eq!(
        names(&panel.vfs, LEFT),
        set(&["alpha.txt", "beta.txt", "gamma.log"]),
        "the alias must restore names through the engine reverse job"
    );

    let jobs_before = panel.jobs().len();
    let spent = panel
        .exec("file.multi_rename.undo", Value::Null)
        .expect_err("a spent global slot must not submit another reverse job");
    assert_eq!(spent.kind, ApiErrorKind::MultiRenameNoUndo);
    assert_eq!(panel.jobs().len(), jobs_before);
}

/// A newer operation owns the one global slot. The compatibility alias must
/// not reach around it to a private multi-rename inverse.
#[test]
fn newer_create_blocks_multi_rename_alias_without_undoing_either_operation() {
    let mut panel = Panel::open();
    panel.select("*.txt");

    panel
        .exec("file.multi_rename.apply", sr_args(".txt", ".bak"))
        .expect("apply");
    let apply = panel.one_completed_job("multi-rename");
    until("multi-rename receipt to become ready", || {
        panel.undo_info().source_job_id == Some(apply.id)
    });

    panel
        .exec("file.create", json!({ "name": "newer.txt" }))
        .expect("newer create must dispatch");
    let newer = panel.one_completed_job("create-file");
    until("newer operation to own the global slot", || {
        let undo = panel.undo_info();
        undo.state == UndoState::Ready && undo.source_job_id == Some(newer.id)
    });
    let jobs_before = panel.jobs().len();

    let err = panel
        .exec("file.multi_rename.undo", Value::Null)
        .expect_err("alias must refuse a non-multi-rename global owner");
    assert_eq!(err.kind, ApiErrorKind::UndoUnsupported, "got {err:?}");
    assert_eq!(
        panel.jobs().len(),
        jobs_before,
        "refusal must queue nothing"
    );
    assert_eq!(
        names(&panel.vfs, LEFT),
        set(&["alpha.bak", "beta.bak", "gamma.log", "newer.txt"]),
        "neither the older rename nor the newer create may be undone"
    );
}

/// An active mutating job masks the global slot. The alias must preserve that
/// Busy state instead of consulting old multi-rename metadata.
#[test]
fn active_job_makes_multi_rename_alias_typed_busy() {
    let mut panel = Panel::open();
    panel.select("*.txt");
    panel
        .exec("file.multi_rename.apply", sr_args(".txt", ".bak"))
        .expect("apply");
    panel.one_completed_job("multi-rename");
    until("multi-rename receipt to become ready", || {
        panel.undo_state() == UndoState::Ready
    });

    let (rule, gate) = FaultRule::hang(OpKind::Write);
    panel.vfs.schedule(rule.on_path(&vp("/left/blocked.txt")));
    panel
        .exec("file.create", json!({ "name": "blocked.txt" }))
        .expect("create must queue");
    assert!(
        gate.wait_until_entered(Duration::from_secs(5)),
        "create must reach the write boundary"
    );

    let err = panel
        .exec("file.multi_rename.undo", Value::Null)
        .expect_err("alias must refuse while file work is active");
    assert_eq!(err.kind, ApiErrorKind::UndoBusy, "got {err:?}");
    assert!(!panel.jobs().iter().any(|job| job.verb == "undo"));

    gate.release();
    panel.one_completed_job("create-file");
}

/// Without the stable provider identity required by semantic relocation
/// receipts, the matching operation is visible but cannot be claimed safe.
#[test]
fn unavailable_multi_rename_alias_is_typed_unsupported() {
    let mut panel = Panel::open_without_provider_identity();
    panel.select("*.txt");
    panel
        .exec("file.multi_rename.apply", sr_args(".txt", ".bak"))
        .expect("apply");
    panel.one_completed_job("multi-rename");
    until("multi-rename barrier to become visible", || {
        panel.undo_state() == UndoState::Unavailable
    });

    let err = panel
        .exec("file.multi_rename.undo", Value::Null)
        .expect_err("unsafe multi-rename inverse must fail closed");
    assert_eq!(err.kind, ApiErrorKind::UndoUnsupported, "got {err:?}");
    assert!(!panel.jobs().iter().any(|job| job.verb == "undo"));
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
