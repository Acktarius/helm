//! Terminal-outcome reconciliation of the marks an operation was submitted
//! with (`selection-model` / `workspace-session`, change
//! `pane-operation-reconciliation`).
//!
//! Everything here is driven the way a frontend drives it: marks are set with
//! `select.toggle_at` through the command registry, jobs are submitted with
//! `Command::SubmitJob` / `file.copy`, job state is read with `Query::Job`,
//! and the reconciled marks are read back through `Query::ListWindow` — the
//! panel poll that reconciliation actually hangs off. Nothing here reaches
//! into `helm_ops::Engine` after construction.
//!
//! Two deliberate exceptions to "read through the wire", both so a test can
//! observe one thing at a time:
//!
//! - view positions for `select.toggle_at` are read through
//!   [`helm_core::Tab::query_window`] directly, because `Query::ListWindow`
//!   reconciles as a side effect and a test that marked a row through it
//!   could not then prove *when* reconciliation ran;
//! - [`helm_core::Workspace::reconcile_completed_operations`] is called
//!   directly where a test asserts on the report rather than on the marks. It
//!   is the same function the poll calls.
//!
//! **Assert work, not wall-clock** (`AGENTS.md`): nothing sleeps for a fixed
//! duration. A job is held still at a gated write, and every wait is a
//! bounded poll on a condition the code under test is what makes true.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use helm_api::{
    ApiError, Command, ConflictPolicy, ErrorPolicy, JobId, JobInfo, JobState, JobSubmission,
    PaneSide, Query, QueryResult, VPathRepr, WindowResult,
};
use helm_core::{
    build_registry, default_keymap, handle_command, handle_query, Keymap, OperationReconciliation,
    ReconciliationOutcome, Registry, Workspace,
};
use helm_testkit::FakeVfs;
use helm_vfs::{ListOptions, MountTable, VPath, VfsError, VfsProvider};

// ------------------------------------------------------------- fixtures ---

/// The pane the marks live in, and the pane a copy lands in.
const SOURCE_DIR: &str = "/left";
const DEST_DIR: &str = "/right";

fn vp(path: &str) -> VPath {
    VPath::parse(path).expect("valid test path")
}

fn rp(path: &str) -> VPathRepr {
    VPathRepr::from(path)
}

/// `"a.txt"` in the source pane, as the wire spells it.
fn source(name: &str) -> String {
    format!("{SOURCE_DIR}/{name}")
}

fn mounts(vfs: Arc<dyn VfsProvider + Send + Sync>) -> MountTable {
    let mut table = MountTable::new();
    table.mount(VPath::from_segments(Vec::new()), vfs);
    table
}

/// A source pane holding `names`, and an empty destination pane.
fn tree(names: &[&str]) -> Arc<FakeVfs> {
    let mut builder = FakeVfs::builder().dir(SOURCE_DIR).dir(DEST_DIR);
    for (n, name) in names.iter().enumerate() {
        builder = builder.file_with_content(&source(name), payload(n));
    }
    Arc::new(builder.build())
}

/// Distinct content per entry, so a copy that lands the wrong bytes is
/// visible rather than silently equal.
fn payload(n: usize) -> Vec<u8> {
    (0..(8 + n)).map(|i| ((i * 17 + n) % 251) as u8).collect()
}

fn names_in(vfs: &FakeVfs, dir: &str) -> Vec<String> {
    let mut out: Vec<String> = vfs
        .list(&vp(dir), ListOptions::default())
        .expect("list")
        .map(|entry| entry.expect("entry").name.display())
        .collect();
    out.sort();
    out
}

/// Block until `predicate` holds, failing rather than hanging. The deadline
/// bounds a *failure*: a passing run leaves as soon as the condition is true.
fn until(what: &str, mut predicate: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !predicate() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

// ----------------------------------------------------------------- wire ---

struct Wire {
    ws: Workspace,
    registry: Registry<Workspace>,
    keymap: Keymap,
}

impl Wire {
    /// A workspace over `vfs` with an engine attached, where the engine drives
    /// `engine_provider` — the same tree, optionally behind a gate or a fault.
    fn open(vfs: &Arc<FakeVfs>, engine_provider: Arc<dyn VfsProvider + Send + Sync>) -> Self {
        let ws = Workspace::new(
            mounts(Arc::clone(vfs) as Arc<dyn VfsProvider + Send + Sync>),
            vp(SOURCE_DIR),
            vp(DEST_DIR),
        )
        .expect("workspace must open");
        let mut wire = Self {
            ws,
            registry: build_registry().expect("registry must build"),
            keymap: default_keymap().expect("shipped default keymap must load"),
        };
        let engine = helm_ops::Engine::new(engine_provider, wire.ws.job_event_sink());
        wire.ws.attach_engine(Arc::new(engine));
        wire
    }

    /// A workspace whose engine drives the very same fake tree.
    fn plain(vfs: &Arc<FakeVfs>) -> Self {
        Self::open(vfs, Arc::clone(vfs) as Arc<dyn VfsProvider + Send + Sync>)
    }

    fn send(&mut self, cmd: Command) -> Result<Option<QueryResult>, ApiError> {
        handle_command(&mut self.ws, &self.registry, cmd)
    }

    fn ask(&mut self, q: Query) -> Result<QueryResult, ApiError> {
        handle_query(Some(&mut self.ws), &self.registry, &self.keymap, q)
    }

    fn execute(&mut self, id: &str, args: serde_json::Value) {
        self.send(Command::Execute {
            id: id.to_owned(),
            args,
        })
        .unwrap_or_else(|error| panic!("{id} must dispatch, got {error:?}"));
    }

    /// The source pane's window WITHOUT going through `Query::ListWindow`, so
    /// reading it never reconciles. See this file's module docs.
    fn peek(&self) -> WindowResult {
        self.ws.column(PaneSide::Left).active().query_window(0, 256)
    }

    /// The source pane's window through the wire — the panel poll, which is
    /// what reconciliation hangs off.
    fn poll(&mut self) -> WindowResult {
        let tab = self.ws.column(PaneSide::Left).active().id();
        match self.ask(Query::ListWindow {
            tab,
            offset: 0,
            len: 256,
        }) {
            Ok(QueryResult::Window(window)) => window,
            other => panic!("Query::ListWindow must answer a window, got {other:?}"),
        }
    }

    /// Wait until the source pane lists exactly `expected` entries.
    fn settle(&mut self, expected: usize) {
        until("the source listing to settle", || {
            self.peek().total == expected as u64
        });
    }

    /// View index of `name` in the source pane, from the current view order.
    fn index_of(&self, name: &str) -> u64 {
        let window = self.peek();
        window
            .rows
            .iter()
            .position(|row| row.name == name)
            .map(|at| at as u64)
            .unwrap_or_else(|| panic!("{name} must be in the source view"))
    }

    /// Mark `name` in the source pane, exactly as a Insert keystroke does.
    fn mark(&mut self, name: &str) {
        let index = self.index_of(name);
        self.execute("select.toggle_at", serde_json::json!({ "index": index }));
    }

    /// Marked names as the panel poll reports them — the product-visible
    /// answer to "what is still selected".
    fn marked_after_poll(&mut self) -> Vec<String> {
        let mut names: Vec<String> = self
            .poll()
            .rows
            .into_iter()
            .filter(|row| row.selected)
            .map(|row| row.name)
            .collect();
        names.sort();
        names
    }

    /// Marked names without polling, so a test can assert on marks at a
    /// moment of its own choosing.
    fn marked_now(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .peek()
            .rows
            .into_iter()
            .filter(|row| row.selected)
            .map(|row| row.name)
            .collect();
        names.sort();
        names
    }

    fn submit(&mut self, submission: JobSubmission, conflict: ConflictPolicy) -> JobId {
        match self.send(Command::SubmitJob {
            submission,
            conflict,
            error: ErrorPolicy::Continue,
        }) {
            Ok(Some(QueryResult::JobQueued(id))) => id,
            other => panic!("SubmitJob must answer with the queued job's id, got {other:?}"),
        }
    }

    /// Copy `names` out of the source pane into the destination pane.
    fn copy(&mut self, names: &[&str], conflict: ConflictPolicy) -> JobId {
        self.submit(
            JobSubmission::Copy {
                sources: names.iter().map(|name| rp(&source(name))).collect(),
                destination: rp(DEST_DIR),
            },
            conflict,
        )
    }

    fn job(&mut self, id: JobId) -> JobInfo {
        match self.ask(Query::Job { job: id }) {
            Ok(QueryResult::Job(Some(info))) => info,
            other => panic!("Query::Job must find {id}, got {other:?}"),
        }
    }

    /// Wait for `id` to reach a terminal state, reading only `Query::Job` so
    /// nothing reconciles while we wait.
    fn wait_terminal(&mut self, id: JobId) -> JobState {
        until("the job to reach a terminal state", || {
            self.job(id).state.is_terminal()
        });
        self.job(id).state
    }

    fn reconcile(&mut self) -> Vec<OperationReconciliation> {
        self.ws.reconcile_completed_operations()
    }
}

/// The one report a test expects, or a failure naming what came instead.
fn only(reports: Vec<OperationReconciliation>) -> OperationReconciliation {
    assert_eq!(
        reports.len(),
        1,
        "exactly one captured operation must reconcile, got {reports:?}"
    );
    reports.into_iter().next().expect("checked above")
}

fn report_for(reports: &[OperationReconciliation], job: JobId) -> &OperationReconciliation {
    reports
        .iter()
        .find(|report| report.job == job)
        .unwrap_or_else(|| panic!("no report for job {job}, got {reports:?}"))
}

// ----------------------------------------------------------------- gate ---

/// Holds the engine's workers at a chosen number of writes, so a test can
/// observe a job mid-flight instead of racing it.
struct Gate {
    state: Mutex<GateState>,
    changed: Condvar,
}

#[derive(Default)]
struct GateState {
    arrivals: u64,
    allow: u64,
    open: bool,
}

impl Gate {
    fn new(allow: u64) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(GateState {
                allow,
                ..GateState::default()
            }),
            changed: Condvar::new(),
        })
    }

    fn arrive(&self) {
        let mut state = self.state.lock().expect("lock");
        state.arrivals += 1;
        self.changed.notify_all();
        while !state.open && state.arrivals > state.allow {
            state = self.changed.wait(state).expect("wait");
        }
    }

    fn arrivals(&self) -> u64 {
        self.state.lock().expect("lock").arrivals
    }

    fn open(&self) {
        self.state.lock().expect("lock").open = true;
        self.changed.notify_all();
    }
}

/// Delegates to a `FakeVfs`, going through the gate once per write and
/// failing the writes a test named.
///
/// Deliberately not `FakeVfs`'s own fault injection: `FakeVfs::check` holds
/// its fault mutex across a hang gate, so any other VFS call while a gate is
/// open — including a test's own assertion — blocks forever.
struct StagedProvider {
    inner: Arc<FakeVfs>,
    gate: Option<Arc<Gate>>,
    fail_writes_to: Vec<String>,
}

impl StagedProvider {
    fn gated(inner: &Arc<FakeVfs>, gate: &Arc<Gate>) -> Arc<dyn VfsProvider + Send + Sync> {
        Arc::new(Self {
            inner: Arc::clone(inner),
            gate: Some(Arc::clone(gate)),
            fail_writes_to: Vec::new(),
        })
    }

    fn failing(inner: &Arc<FakeVfs>, paths: &[&str]) -> Arc<dyn VfsProvider + Send + Sync> {
        Arc::new(Self {
            inner: Arc::clone(inner),
            gate: None,
            fail_writes_to: paths.iter().map(|path| (*path).to_owned()).collect(),
        })
    }
}

impl VfsProvider for StagedProvider {
    fn capabilities(&self) -> helm_vfs::Capabilities {
        self.inner.capabilities()
    }

    fn metadata(&self, path: &VPath) -> Result<helm_vfs::Metadata, VfsError> {
        self.inner.metadata(path)
    }

    fn list(&self, path: &VPath, opts: ListOptions) -> Result<helm_vfs::ListingStream, VfsError> {
        self.inner.list(path, opts)
    }

    fn read(&self, path: &VPath) -> Result<helm_vfs::ReadHandle, VfsError> {
        self.inner.read(path)
    }

    fn write(
        &self,
        path: &VPath,
        opts: helm_vfs::WriteOptions,
    ) -> Result<helm_vfs::WriteHandle, VfsError> {
        if let Some(gate) = self.gate.as_ref() {
            gate.arrive();
        }
        if self.fail_writes_to.iter().any(|bad| *bad == path.display()) {
            return Err(VfsError::Io {
                message: format!("the fixture refuses to write {}", path.display()),
            });
        }
        self.inner.write(path, opts)
    }

    fn mkdir(&self, path: &VPath) -> Result<(), VfsError> {
        self.inner.mkdir(path)
    }

    fn delete(&self, path: &VPath, mode: helm_vfs::DeleteMode) -> Result<(), VfsError> {
        self.inner.delete(path, mode)
    }

    fn rename(
        &self,
        from: &VPath,
        to: &VPath,
        opts: helm_vfs::RenameOptions,
    ) -> Result<(), VfsError> {
        self.inner.rename(from, to, opts)
    }

    fn discard_incomplete(&self, path: &VPath, tag: &helm_vfs::StagingTag) -> Result<(), VfsError> {
        self.inner.discard_incomplete(path, tag)
    }
}

// ------------------------------------------------------------------------ //
//                                 the tests                                 //
// ------------------------------------------------------------------------ //

/// The whole point, in its simplest shape: a copy that succeeds clears the
/// marks of the sources it carried — and *only* those.
///
/// The fixture is discriminating on purpose. Three entries are marked and only
/// two of them are submitted, so an implementation that clears "the selection"
/// on success rather than "the sources this job carried" fails here, and a
/// no-op implementation fails too.
#[test]
fn a_completed_copy_clears_the_marks_of_the_sources_it_carried_and_no_others() {
    let all = ["a.txt", "b.txt", "c.txt"];
    let copied = ["a.txt", "c.txt"];
    let untouched: Vec<String> = all
        .iter()
        .filter(|name| !copied.contains(name))
        .map(|name| (*name).to_owned())
        .collect();

    let vfs = tree(&all);
    let mut wire = Wire::plain(&vfs);
    wire.settle(all.len());
    for name in all {
        wire.mark(name);
    }
    assert_eq!(
        wire.marked_now(),
        all.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>(),
        "the fixture must start with every entry marked"
    );

    let job = wire.copy(&copied, ConflictPolicy::Fail);
    assert_eq!(wire.wait_terminal(job), JobState::Completed);

    assert_eq!(
        wire.marked_after_poll(),
        untouched,
        "only the marks the job carried may clear"
    );
    let landed = names_in(&vfs, DEST_DIR);
    assert_eq!(
        landed,
        copied.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>(),
        "the copy must actually have moved the bytes it cleared marks for"
    );
}

/// The capture records where the cursor was when the operation was accepted —
/// the "cursor/order position" half of the captured intent.
#[test]
fn the_capture_records_the_cursor_position_the_operation_was_submitted_from() {
    let all = ["a.txt", "b.txt", "c.txt"];
    let vfs = tree(&all);
    let mut wire = Wire::plain(&vfs);
    wire.settle(all.len());

    // `select.toggle_at` leaves the cursor on the row it toggled, so the
    // expected position is the marked row's own index — derived, not typed.
    let marked = "b.txt";
    wire.mark(marked);
    let expected = wire.index_of(marked);

    let job = wire.copy(&[marked], ConflictPolicy::Fail);
    assert_eq!(wire.wait_terminal(job), JobState::Completed);

    let report = only(wire.reconcile());
    assert_eq!(report.job, job);
    assert_eq!(
        report.captured_cursor_index,
        Some(expected),
        "the captured intent must carry the cursor position at submission"
    );
}

/// Partial outcomes: only the source with an explicit `Succeeded` row loses
/// its mark. A failure and a skip are retryable and stay marked.
#[test]
fn a_partial_copy_keeps_the_failed_and_skipped_sources_marked() {
    let all = ["boom.txt", "dupe.txt", "ok.txt"];
    let mut builder = FakeVfs::builder().dir(SOURCE_DIR).dir(DEST_DIR);
    for (n, name) in all.iter().enumerate() {
        builder = builder.file_with_content(&source(name), payload(n));
    }
    // Already at the destination, so `ConflictPolicy::Skip` skips it.
    builder = builder.file_with_content(&format!("{DEST_DIR}/dupe.txt"), payload(99));
    let vfs = Arc::new(builder.build());

    let engine_provider = StagedProvider::failing(&vfs, &[&format!("{DEST_DIR}/boom.txt")]);
    let mut wire = Wire::open(&vfs, engine_provider);
    wire.settle(all.len());
    for name in all {
        wire.mark(name);
    }

    let job = wire.copy(&all, ConflictPolicy::Skip);
    let state = wire.wait_terminal(job);
    assert_eq!(
        state,
        JobState::CompletedWithErrors,
        "the fixture must produce one real failure alongside the skip"
    );

    let still_marked = wire.marked_after_poll();
    let expected: Vec<String> = all
        .iter()
        .filter(|name| **name != "ok.txt")
        .map(|name| (*name).to_owned())
        .collect();
    assert_eq!(
        still_marked, expected,
        "a failed and a skipped source stay marked; only the succeeded one clears"
    );
}

/// Cancellation: sources the job never reached have no outcome row at all,
/// and "no row" is not proof of success.
#[test]
fn a_cancelled_copy_keeps_the_marks_of_sources_it_never_reached() {
    let all = ["a.txt", "b.txt", "c.txt"];
    let vfs = tree(&all);
    let gate = Gate::new(1);
    let mut wire = Wire::open(&vfs, StagedProvider::gated(&vfs, &gate));
    wire.settle(all.len());
    for name in all {
        wire.mark(name);
    }

    let job = wire.copy(&all, ConflictPolicy::Fail);
    // The first write went through; the second is held at the gate. Waiting
    // on the job's own item count (not on the gate alone) is what makes "one
    // item really settled" a fact.
    until("the first item to settle behind the gate", || {
        gate.arrivals() >= 2 && wire.job(job).progress.items_done >= 1
    });

    wire.send(Command::CancelJob { job })
        .expect("cancel must be accepted");
    gate.open();
    assert_eq!(wire.wait_terminal(job), JobState::Cancelled);

    let still_marked = wire.marked_after_poll();
    assert!(
        !still_marked.contains(&"a.txt".to_owned()),
        "the source that finished before the cancel is proven succeeded, got {still_marked:?}"
    );
    assert!(
        still_marked.contains(&"c.txt".to_owned()),
        "a source the cancelled job never reached has no outcome row and stays marked, got \
         {still_marked:?}"
    );
    assert!(
        !names_in(&vfs, DEST_DIR).contains(&"c.txt".to_owned()),
        "the fixture must really have left the last source uncopied"
    );
}

/// Marks belong to the user until the job is terminal: a queued or running
/// job reconciles nothing.
#[test]
fn marks_are_untouched_while_the_job_is_still_running() {
    let all = ["a.txt", "b.txt"];
    let vfs = tree(&all);
    let gate = Gate::new(0);
    let mut wire = Wire::open(&vfs, StagedProvider::gated(&vfs, &gate));
    wire.settle(all.len());
    for name in all {
        wire.mark(name);
    }
    let before = wire.marked_now();

    let job = wire.copy(&all, ConflictPolicy::Fail);
    until("the job to start running", || gate.arrivals() >= 1);

    assert!(
        wire.reconcile().is_empty(),
        "a job that has not settled must reconcile nothing"
    );
    assert_eq!(
        wire.marked_after_poll(),
        before,
        "a running job must leave every mark exactly as the user left it"
    );

    gate.open();
    assert_eq!(wire.wait_terminal(job), JobState::Completed);
}

/// Newer user input wins: marks changed while the job ran are not overwritten
/// by its completion, and the outcome is still reported.
#[test]
fn a_selection_change_while_the_job_runs_beats_its_completion() {
    let all = ["a.txt", "b.txt", "c.txt"];
    let carried = ["a.txt", "b.txt"];
    let vfs = tree(&all);
    let gate = Gate::new(0);
    let mut wire = Wire::open(&vfs, StagedProvider::gated(&vfs, &gate));
    wire.settle(all.len());
    for name in carried {
        wire.mark(name);
    }

    let job = wire.copy(&carried, ConflictPolicy::Fail);
    until("the job to start running", || gate.arrivals() >= 1);

    // The user changes their mind mid-job.
    wire.mark("c.txt");
    let after_user_input = wire.marked_now();

    gate.open();
    assert_eq!(wire.wait_terminal(job), JobState::Completed);

    let report = only(wire.reconcile());
    assert_eq!(
        report.outcome,
        ReconciliationOutcome::SupersededBySelection,
        "a job whose captured selection revision moved on must not apply"
    );
    assert_eq!(
        report.succeeded,
        carried.len() as u64,
        "the outcome is still reported even though nothing is applied"
    );
    assert_eq!(report.cleared, 0, "a superseded job clears no mark");
    assert_eq!(
        wire.marked_after_poll(),
        after_user_input,
        "the user's newer marks survive the job's completion untouched"
    );
}

/// The other half of "newer input wins": the user changed the *view* rather
/// than the marks. Moving the cursor is enough — nothing before this change
/// had a signal for it (`selection_revision` covers only marks, and the
/// listing generation also bumps on background watch traffic).
#[test]
fn moving_the_cursor_while_the_job_runs_beats_its_completion() {
    let all = ["a.txt", "b.txt", "c.txt"];
    let carried = ["a.txt"];
    let vfs = tree(&all);
    let gate = Gate::new(0);
    let mut wire = Wire::open(&vfs, StagedProvider::gated(&vfs, &gate));
    wire.settle(all.len());
    for name in carried {
        wire.mark(name);
    }
    let before = wire.marked_now();

    let job = wire.copy(&carried, ConflictPolicy::Fail);
    until("the job to start running", || gate.arrivals() >= 1);

    // No mark changes here at all — only the cursor moves.
    wire.execute("cursor.down", serde_json::Value::Null);

    gate.open();
    assert_eq!(wire.wait_terminal(job), JobState::Completed);

    let report = only(wire.reconcile());
    assert_eq!(
        report.outcome,
        ReconciliationOutcome::SupersededByContext,
        "a cursor move is the user's context moving on"
    );
    assert_eq!(report.succeeded, carried.len() as u64);
    assert_eq!(report.cleared, 0);
    assert_eq!(
        wire.marked_after_poll(),
        before,
        "the marks the user left stay exactly as they were"
    );
}

/// The same guard, reached through a sort/filter change rather than the
/// cursor — the other two things design decision 4 calls "the user's context".
#[test]
fn changing_the_filter_while_the_job_runs_beats_its_completion() {
    let all = ["a.txt", "b.txt"];
    let carried = ["a.txt"];
    let vfs = tree(&all);
    let gate = Gate::new(0);
    let mut wire = Wire::open(&vfs, StagedProvider::gated(&vfs, &gate));
    wire.settle(all.len());
    for name in carried {
        wire.mark(name);
    }

    let job = wire.copy(&carried, ConflictPolicy::Fail);
    until("the job to start running", || gate.arrivals() >= 1);

    // A pattern every fixture entry matches, so the rows stay visible and the
    // only thing that changed is the user's view of them.
    wire.execute("nav.quick_filter", serde_json::json!({ "pattern": ".txt" }));

    gate.open();
    assert_eq!(wire.wait_terminal(job), JobState::Completed);

    assert_eq!(
        only(wire.reconcile()).outcome,
        ReconciliationOutcome::SupersededByContext,
        "a filter change is the user's context moving on"
    );
    assert_eq!(
        wire.marked_after_poll(),
        carried.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>(),
        "the marks the user left stay exactly as they were"
    );
}

/// The re-sort half of the same rule: every row the user was looking at moved,
/// so the captured view is no longer the one in front of them.
#[test]
fn re_sorting_while_the_job_runs_beats_its_completion() {
    let all = ["a.txt", "b.txt"];
    let carried = ["a.txt"];
    let vfs = tree(&all);
    let gate = Gate::new(0);
    let mut wire = Wire::open(&vfs, StagedProvider::gated(&vfs, &gate));
    wire.settle(all.len());
    for name in carried {
        wire.mark(name);
    }

    let job = wire.copy(&carried, ConflictPolicy::Fail);
    until("the job to start running", || gate.arrivals() >= 1);

    wire.execute(
        "view.sort",
        serde_json::json!({ "key": "Size", "direction": "Desc" }),
    );

    gate.open();
    assert_eq!(wire.wait_terminal(job), JobState::Completed);

    assert_eq!(
        only(wire.reconcile()).outcome,
        ReconciliationOutcome::SupersededByContext,
        "a re-sort is the user's context moving on"
    );
    assert_eq!(
        wire.marked_after_poll(),
        carried.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>(),
        "the marks the user left stay exactly as they were"
    );
}

/// Two jobs reconciling: the one whose captured revisions went stale must not
/// undo the newer one's work.
#[test]
fn a_stale_job_cannot_erase_the_marks_a_newer_job_left_alone() {
    let all = ["a.txt", "b.txt", "c.txt"];
    let first = ["a.txt", "b.txt"];
    let second = ["c.txt"];
    let vfs = tree(&all);
    let mut wire = Wire::plain(&vfs);
    wire.settle(all.len());
    for name in first {
        wire.mark(name);
    }

    let older = wire.copy(&first, ConflictPolicy::Fail);
    assert_eq!(wire.wait_terminal(older), JobState::Completed);

    // The user marks another entry — this is what makes the older capture
    // stale — and submits a second job while the first has still not
    // reconciled.
    wire.mark("c.txt");
    let newer = wire.copy(&second, ConflictPolicy::Fail);
    assert_eq!(wire.wait_terminal(newer), JobState::Completed);

    let reports = wire.reconcile();
    assert_eq!(
        reports.len(),
        2,
        "both captures must report, got {reports:?}"
    );
    assert_eq!(
        report_for(&reports, older).outcome,
        ReconciliationOutcome::SupersededBySelection,
        "the older job's captured selection revision no longer matches"
    );
    assert_eq!(report_for(&reports, older).cleared, 0);
    assert_eq!(
        report_for(&reports, newer).outcome,
        ReconciliationOutcome::Applied,
        "the newer job's capture still matches, so it applies"
    );
    assert_eq!(report_for(&reports, newer).cleared, second.len() as u64);

    let expected: Vec<String> = first.iter().map(|name| (*name).to_owned()).collect();
    assert_eq!(
        wire.marked_after_poll(),
        expected,
        "the stale job must not erase the marks the newer job deliberately left"
    );
}

/// Outcome rows name the *destination*, never the source. This is the case
/// that only passes when the capture carried the source→destination pairing
/// itself: an implementation that looked a row up by the source's name finds
/// nothing here and clears no mark.
#[test]
fn a_destination_named_differently_from_its_source_still_clears_that_source() {
    let all = ["keep.txt", "old.txt"];
    let vfs = tree(&all);
    let mut wire = Wire::plain(&vfs);
    wire.settle(all.len());
    for name in all {
        wire.mark(name);
    }

    let renamed = source("renamed.txt");
    let job = wire.submit(
        JobSubmission::Rename {
            from: rp(&source("old.txt")),
            to: rp(&renamed),
        },
        ConflictPolicy::Fail,
    );
    assert_eq!(wire.wait_terminal(job), JobState::Completed);

    let report = only(wire.reconcile());
    assert_eq!(
        report.outcome,
        ReconciliationOutcome::Applied,
        "nothing about the capture went stale"
    );
    assert_eq!(
        report.succeeded, 1,
        "the renamed source is proven succeeded through its captured destination"
    );
    assert_eq!(
        report.cleared, 1,
        "matching outcome rows by source name would clear nothing here"
    );
    assert_eq!(report.retained, 0);
    assert_eq!(
        wire.marked_now(),
        vec!["keep.txt".to_owned()],
        "the source that was not part of the job keeps its mark"
    );
}

/// Move: the source is gone from the pane when the job finishes, and its mark
/// goes with it. Asserted on the report rather than on the rows, because the
/// row itself has left the listing by then.
#[test]
fn a_completed_move_clears_the_mark_of_the_source_it_moved() {
    let all = ["a.txt", "b.txt"];
    let moved = ["a.txt"];
    let vfs = tree(&all);
    let mut wire = Wire::plain(&vfs);
    wire.settle(all.len());
    for name in all {
        wire.mark(name);
    }

    let job = wire.submit(
        JobSubmission::Move {
            sources: moved.iter().map(|name| rp(&source(name))).collect(),
            destination: rp(DEST_DIR),
        },
        ConflictPolicy::Fail,
    );
    assert_eq!(wire.wait_terminal(job), JobState::Completed);

    let report = only(wire.reconcile());
    assert_eq!(report.outcome, ReconciliationOutcome::Applied);
    assert_eq!(report.succeeded, moved.len() as u64);
    assert_eq!(report.cleared, moved.len() as u64);
    assert_eq!(
        names_in(&vfs, DEST_DIR),
        moved.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>(),
        "the fixture must really have moved the file it cleared the mark for"
    );
}

/// Delete: the "destination" of a removal is the path it removed, so the same
/// pairing answers it. The entry that was not part of the job keeps its mark.
#[test]
fn a_completed_delete_clears_the_mark_of_the_entry_it_removed() {
    let all = ["a.txt", "b.txt"];
    let removed = ["a.txt"];
    let vfs = tree(&all);
    let mut wire = Wire::plain(&vfs);
    wire.settle(all.len());
    for name in all {
        wire.mark(name);
    }

    let job = wire.submit(
        JobSubmission::Delete {
            targets: removed.iter().map(|name| rp(&source(name))).collect(),
            recursive: false,
        },
        ConflictPolicy::Fail,
    );
    assert_eq!(wire.wait_terminal(job), JobState::Completed);

    let report = only(wire.reconcile());
    assert_eq!(report.outcome, ReconciliationOutcome::Applied);
    assert_eq!(report.succeeded, removed.len() as u64);
    assert_eq!(report.cleared, removed.len() as u64);

    let survivors: Vec<String> = all
        .iter()
        .filter(|name| !removed.contains(name))
        .map(|name| (*name).to_owned())
        .collect();
    assert_eq!(
        names_in(&vfs, SOURCE_DIR),
        survivors,
        "the fixture must really have removed the entry it cleared the mark for"
    );
}

/// A rescan between capture and completion kills the captured ids. Normal
/// epoch clearing still happens; reconciliation adds nothing back, so a
/// same-name replacement is never silently re-marked.
#[test]
fn a_rescan_between_capture_and_completion_leaves_the_replacement_unmarked() {
    let all = ["a.txt", "b.txt"];
    let vfs = tree(&all);
    let gate = Gate::new(0);
    let script = vfs.watch_script(&vp(SOURCE_DIR));
    let mut wire = Wire::open(&vfs, StagedProvider::gated(&vfs, &gate));
    wire.settle(all.len());
    for name in all {
        wire.mark(name);
    }

    let job = wire.copy(&all, ConflictPolicy::Fail);
    until("the job to start running", || gate.arrivals() >= 1);

    let epoch_before = wire
        .ws
        .column(PaneSide::Left)
        .active()
        .session()
        .enumeration_epoch();
    script.emit(helm_vfs::WatchEvent {
        path: vp(SOURCE_DIR),
        kind: helm_vfs::WatchEventKind::Rescan,
    });
    until("the rescan to land", || {
        wire.ws
            .column(PaneSide::Left)
            .active()
            .session()
            .enumeration_epoch()
            > epoch_before
    });

    gate.open();
    assert_eq!(wire.wait_terminal(job), JobState::Completed);

    let report = only(wire.reconcile());
    assert_eq!(
        report.outcome,
        ReconciliationOutcome::SupersededByEpoch,
        "captured EntryIds from a superseded enumeration must never be reused"
    );
    assert_eq!(report.cleared, 0);
    assert!(
        wire.marked_after_poll().is_empty(),
        "the rescan cleared the marks and reconciliation must not invent new ones"
    );
}

/// The source set stays in core. Nothing a frontend can ask for exports it,
/// and the bounded report names counts, not paths.
#[test]
fn the_report_carries_counts_rather_than_the_captured_source_set() {
    let all = ["a.txt", "b.txt"];
    let vfs = tree(&all);
    let mut wire = Wire::plain(&vfs);
    wire.settle(all.len());
    for name in all {
        wire.mark(name);
    }

    let job = wire.copy(&all, ConflictPolicy::Fail);
    assert_eq!(wire.wait_terminal(job), JobState::Completed);

    let report = only(wire.reconcile());
    assert_eq!(report.succeeded + report.retained, all.len() as u64);
    assert_eq!(report.cleared, all.len() as u64);

    // A second reconciliation has nothing left to say: the capture is dropped
    // with the job it belonged to, so it can never be replayed onto a later
    // selection.
    assert!(
        wire.reconcile().is_empty(),
        "a reconciled capture must not survive to run again"
    );
}

// ------------------------------------------------------------------------ //
//                 fix round 1 — directory sources and residue              //
// ------------------------------------------------------------------------ //

/// A source pane holding `files` plus one directory `dir` containing
/// `children`, and an empty destination pane.
fn tree_with_directory(files: &[&str], dir: &str, children: &[&str]) -> Arc<FakeVfs> {
    let mut builder = FakeVfs::builder()
        .dir(SOURCE_DIR)
        .dir(DEST_DIR)
        .dir(&source(dir));
    for (n, name) in files.iter().enumerate() {
        builder = builder.file_with_content(&source(name), payload(n));
    }
    for (n, name) in children.iter().enumerate() {
        builder = builder.file_with_content(&format!("{SOURCE_DIR}/{dir}/{name}"), payload(n + 40));
    }
    Arc::new(builder.build())
}

/// The blocker from fix round 1: a marked **directory** is the most common
/// thing a user marks, and the engine emits no per-file outcome row for any
/// directory-shaped plan item — so a per-row proof can never reach one.
///
/// A job that finished *provably clean* proves the whole captured set at
/// once, directories included. Without that second proof path this test fails
/// with `photos` still marked after a completed copy.
#[test]
fn a_clean_copy_clears_a_marked_directorys_mark() {
    let files = ["loose.txt"];
    let dir = "photos";
    let children = ["p0.bin", "p1.bin"];
    let vfs = tree_with_directory(&files, dir, &children);
    let mut wire = Wire::plain(&vfs);
    wire.settle(files.len() + 1);
    wire.mark(dir);
    wire.mark(files[0]);

    let job = wire.submit(
        JobSubmission::Copy {
            sources: vec![rp(&source(dir)), rp(&source(files[0]))],
            destination: rp(DEST_DIR),
        },
        ConflictPolicy::Fail,
    );
    assert_eq!(wire.wait_terminal(job), JobState::Completed);

    assert!(
        wire.marked_after_poll().is_empty(),
        "a clean copy proves every source it carried, directories included"
    );
    let mut landed = names_in(&vfs, &format!("{DEST_DIR}/{dir}"));
    landed.sort();
    assert_eq!(
        landed,
        children.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>(),
        "the fixture must really have copied the directory it cleared the mark for"
    );
}

/// The other half of the same rule: once the job did **not** finish clean the
/// whole-job proof is off, and a directory falls back to the per-row proof —
/// which can never reach it. Its mark stays; a marked *file* that really did
/// get a `Succeeded` row in the same job still clears.
#[test]
fn a_directory_source_keeps_its_mark_when_the_job_did_not_finish_clean() {
    let files = ["ok.txt"];
    let dir = "photos";
    let children = ["p0.bin", "p1.bin"];
    let vfs = tree_with_directory(&files, dir, &children);
    // One child of the directory refuses to be written, so the job settles
    // `CompletedWithErrors` — a completion, but not a clean one.
    let engine_provider =
        StagedProvider::failing(&vfs, &[&format!("{DEST_DIR}/{dir}/{}", children[1])]);
    let mut wire = Wire::open(&vfs, engine_provider);
    wire.settle(files.len() + 1);
    wire.mark(dir);
    wire.mark(files[0]);

    let job = wire.submit(
        JobSubmission::Copy {
            sources: vec![rp(&source(dir)), rp(&source(files[0]))],
            destination: rp(DEST_DIR),
        },
        ConflictPolicy::Fail,
    );
    assert_eq!(
        wire.wait_terminal(job),
        JobState::CompletedWithErrors,
        "the fixture must produce a real failure inside the copied directory"
    );

    assert_eq!(
        wire.marked_after_poll(),
        vec![dir.to_owned()],
        "the directory is unprovable once the job is not clean, but the file that \
         got its own Succeeded row still clears"
    );
}

/// Retention residue: a job larger than the engine's per-job outcome cap that
/// did **not** finish clean can only prove the sources whose rows survived
/// eviction. An evicted row reads as `Expired`, which is the retention limit
/// talking, not an outcome — so that source keeps its mark.
#[test]
fn a_job_whose_rows_expired_keeps_those_marks() {
    // Enough filler items to push the earliest rows out of the per-job ring.
    // Derived from the engine's own published cap, never typed here.
    let filler = (helm_ops::MAX_FILE_OUTCOMES_PER_JOB as usize) + 64;
    let mut builder = FakeVfs::builder()
        .dir(SOURCE_DIR)
        .dir(DEST_DIR)
        .dir(&source("bulk"));
    builder = builder
        .file_with_content(&source("early.txt"), payload(1))
        .file_with_content(&source("late.txt"), payload(2))
        .file_with_content(&source("boom.txt"), payload(3));
    for n in 0..filler {
        builder = builder.file_with_content(&format!("{SOURCE_DIR}/bulk/f{n:05}.bin"), vec![7u8]);
    }
    let vfs = Arc::new(builder.build());

    // `boom.txt` fails, so the job settles `CompletedWithErrors` and the
    // whole-job proof is off — leaving only the per-row proof, which is what
    // retention erodes.
    let engine_provider = StagedProvider::failing(&vfs, &[&format!("{DEST_DIR}/boom.txt")]);
    let mut wire = Wire::open(&vfs, engine_provider);
    // bulk/ + the three files.
    wire.settle(4);
    for name in ["early.txt", "late.txt", "boom.txt"] {
        wire.mark(name);
    }

    // Order matters and is the whole fixture: `early.txt` is planned first,
    // so its row is the first evicted once the ring overflows; `late.txt` is
    // planned after every filler, so its row survives.
    let mut sources = vec![rp(&source("early.txt"))];
    sources.extend((0..filler).map(|n| rp(&format!("{SOURCE_DIR}/bulk/f{n:05}.bin"))));
    sources.push(rp(&source("late.txt")));
    sources.push(rp(&source("boom.txt")));
    let planned_rows = sources.len() as u64;
    assert!(
        planned_rows > helm_ops::MAX_FILE_OUTCOMES_PER_JOB,
        "the fixture must actually overflow the engine's per-job outcome ring"
    );

    let job = wire.submit(
        JobSubmission::Copy {
            sources,
            destination: rp(DEST_DIR),
        },
        ConflictPolicy::Fail,
    );
    assert_eq!(wire.wait_terminal(job), JobState::CompletedWithErrors);

    let still_marked = wire.marked_after_poll();
    assert!(
        still_marked.contains(&"early.txt".to_owned()),
        "a source whose row was evicted is not proven succeeded and keeps its mark, got \
         {still_marked:?}"
    );
    assert!(
        !still_marked.contains(&"late.txt".to_owned()),
        "a source whose row survived retention still clears, got {still_marked:?}"
    );
    assert!(
        still_marked.contains(&"boom.txt".to_owned()),
        "the source that failed keeps its mark, got {still_marked:?}"
    );
    assert!(
        names_in(&vfs, DEST_DIR).contains(&"early.txt".to_owned()),
        "the fixture must really have copied the file whose mark stayed — the mark \
         stays because nothing PROVES it, not because it failed"
    );
}

/// A request may legally name the same source twice. The report counts marks,
/// not list entries, so one mark cleared reads as one.
#[test]
fn a_source_named_twice_counts_as_one_mark() {
    let all = ["a.txt"];
    let vfs = tree(&all);
    let mut wire = Wire::plain(&vfs);
    wire.settle(all.len());
    wire.mark(all[0]);

    // The second copy of the same source collides with the first, which also
    // keeps the job off the clean-job proof path and forces the per-row
    // proof — where a duplicate would otherwise be counted twice.
    let job = wire.submit(
        JobSubmission::Copy {
            sources: vec![rp(&source(all[0])), rp(&source(all[0]))],
            destination: rp(DEST_DIR),
        },
        ConflictPolicy::Skip,
    );
    let state = wire.wait_terminal(job);
    assert!(
        !state.is_clean_success(),
        "the fixture must not finish clean, or the per-row proof never runs; got {state:?}"
    );
    assert!(
        names_in(&vfs, DEST_DIR).contains(&all[0].to_owned()),
        "the first of the two identical sources must really have landed"
    );

    let report = only(wire.reconcile());
    assert_eq!(
        report.succeeded, 1,
        "one marked entry named twice is still one mark"
    );
    assert_eq!(report.cleared, 1, "and clearing it counts once");
    assert_eq!(report.retained, 0);
}

/// The contract the whole-job proof rests on, pinned here so a change to it
/// in `helm-ops` breaks loudly: a job that merely **skipped** something is
/// not a clean success. Nothing failed in this fixture — one destination was
/// already occupied and `Skip` left it alone — and the job still settles
/// away from `Completed`.
///
/// That is what lets `whole_job_proven` be a state check: a skipped source
/// was never attempted, so it must not be proven, and the state alone says
/// so. Its mark stays; the source that really was copied clears.
#[test]
fn a_job_that_skipped_something_is_not_a_clean_success() {
    let all = ["dupe.txt", "fresh.txt"];
    let mut builder = FakeVfs::builder().dir(SOURCE_DIR).dir(DEST_DIR);
    for (n, name) in all.iter().enumerate() {
        builder = builder.file_with_content(&source(name), payload(n));
    }
    // Already at the destination, so `Skip` leaves it alone. Nothing fails.
    builder = builder.file_with_content(&format!("{DEST_DIR}/dupe.txt"), payload(9));
    let vfs = Arc::new(builder.build());

    let mut wire = Wire::plain(&vfs);
    wire.settle(all.len());
    for name in all {
        wire.mark(name);
    }

    let job = wire.copy(&all, ConflictPolicy::Skip);
    let state = wire.wait_terminal(job);
    assert!(
        state.is_terminal(),
        "the fixture must settle; got {state:?}"
    );
    assert!(
        !state.is_clean_success(),
        "a skip alone must keep the job off the clean-success state — the whole-job \
         proof relies on exactly this; got {state:?}"
    );

    assert_eq!(
        wire.marked_after_poll(),
        vec!["dupe.txt".to_owned()],
        "the skipped source keeps its mark; the one that really copied clears"
    );
}
