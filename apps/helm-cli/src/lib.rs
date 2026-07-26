//! Helm headless CLI — `ls`/`sort`/`filter`/`watch` through api → core → a
//! real local directory by default, or a FakeVfs fixture behind
//! `dev-fixtures` (Task 6.1 for `ls`; Tasks 6.2/6.3 for `sort`/`filter`/`watch`).
//!
//! `bench` (Task 6.4) runs the Phase-1 budget-enforcement suite
//! (`enumerate`/`re-sort`/`filter-keystroke`, docs/ARCHITECTURE.md §3)
//! against a `helm_testkit::materialize_stress_tree` fixture and prints one
//! stable, greppable line per metric (see `BenchMeasurement::report_line`);
//! `--check` fails the process if any measurement exceeds its budget scaled
//! by `HELM_BENCH_MULTIPLIER`, judging the minimum of
//! `BENCH_CHECK_SAMPLES` samples rather than a single timing.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand, ValueEnum};
use helm_api::{Event, SortKey as ApiSortKey, WindowResult};
#[cfg(feature = "dev-fixtures")]
use helm_core::list_window;
use helm_core::{ListingSession, SystemClock};
use helm_vfs::{MountTable, VPath, VfsProvider};
use thiserror::Error;

/// Errors from CLI argument handling and the ls stack.
#[derive(Debug, Error)]
pub enum CliError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("fixture error: {0}")]
    Fixture(String),
    #[error("invalid path: {0}")]
    Path(String),
    #[error(transparent)]
    Core(#[from] helm_core::CoreError),
    #[error("{0}")]
    Msg(String),
}

/// Bounded cap on how long `ls`'s real-directory mode waits for the
/// [`ListingSession`] to finish enumerating before printing whatever window
/// was requested — real disks (unlike the in-memory `FakeVfs`) can genuinely
/// take a while, but a CLI invocation must never hang indefinitely.
const SESSION_COMPLETE_TIMEOUT: Duration = Duration::from_secs(30);

/// Helm CLI.
#[derive(Debug, Parser)]
#[command(name = "helm-cli", about = "Helm headless CLI client")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

/// Sort key accepted by `helm-cli sort --key`.
///
/// A CLI-local mirror of [`helm_api::SortKey`] (see [`ApiSortKey`]) so `clap`
/// gets a proper `ValueEnum` (typed parsing, `--help` lists valid values,
/// invalid input is a clap-level error) without helm-api taking on a `clap`
/// dependency. `clap::ValueEnum`'s default rendering lowercases each variant
/// name, giving exactly the `name|ext|size|mtime` CLI surface the task brief
/// specifies.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliSortKey {
    Name,
    Ext,
    Size,
    Mtime,
}

impl From<CliSortKey> for ApiSortKey {
    fn from(key: CliSortKey) -> Self {
        match key {
            CliSortKey::Name => ApiSortKey::Name,
            CliSortKey::Ext => ApiSortKey::Ext,
            CliSortKey::Size => ApiSortKey::Size,
            CliSortKey::Mtime => ApiSortKey::Mtime,
        }
    }
}

/// VFS provider accepted by `helm-cli ls --provider`.
///
/// A `ValueEnum` (fix-round brief finding 7), not a free `String`: an
/// invalid `--key` was already a clap-level error listing valid choices in
/// `--help` ([`CliSortKey`]), while an invalid `--provider` was only a
/// runtime [`CliError::Msg`] documented in prose and never tested —
/// inconsistent surface for two flags with the same "typed choice" shape.
///
/// Both variants exist unconditionally (not `#[cfg]`-gated), regardless of
/// the `dev-fixtures` feature: [`run_ls`] is what enforces "`--provider
/// fake` requires the `dev-fixtures` feature", not this enum. That keeps a
/// build without the feature parsing `--provider fake` as valid clap input
/// and reporting the exact same typed runtime error as before, rather than
/// clap rejecting it earlier with a generic "invalid value" message that
/// would silently change behavior across feature configurations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CliProvider {
    Local,
    Fake,
}

/// Top-level subcommands.
#[derive(Debug, Subcommand)]
pub enum Commands {
    /// List a bounded window of directory rows via the real core stack.
    Ls {
        /// OS path to list (real local-disk mode). Ignored for `--provider fake`.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// VFS provider: `local` (default, a real local directory) or `fake`
        /// (requires the `dev-fixtures` feature and `--fixture`).
        #[arg(long, default_value = "local")]
        provider: CliProvider,
        /// Path to a FakeVfs TOML fixture (required for `--provider fake`).
        #[arg(long)]
        fixture: Option<PathBuf>,
        /// Window offset into the stable listing.
        #[arg(long, default_value_t = 0)]
        offset: u64,
        /// Maximum number of rows to return.
        #[arg(long, default_value_t = 50)]
        len: u32,
    },
    /// Re-sort a real local directory (`SetSort` + `ListWindow`) and print
    /// the resulting bounded window of rows.
    Sort {
        /// OS path to list.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Sort key.
        #[arg(long)]
        key: CliSortKey,
        /// Sort descending instead of the default ascending.
        #[arg(long)]
        desc: bool,
        /// Window offset into the stable listing.
        #[arg(long, default_value_t = 0)]
        offset: u64,
        /// Maximum number of rows to return.
        #[arg(long, default_value_t = 50)]
        len: u32,
    },
    /// Filter a real local directory (`SetFilter` + `ListWindow`) and print
    /// the resulting bounded window of rows.
    Filter {
        /// OS path to list.
        ///
        /// Deliberately NO `#[arg(default_value = ".")]` here, unlike
        /// `Ls`/`Sort`/`Watch` (fix-round brief finding 8 nit): `Filter` has
        /// a second positional (`pattern`, required, no default), and clap
        /// rejects an optional positional at a lower index than a required
        /// one at parse-build time (a hard `debug_assert!` panic on every
        /// invocation, not a graceful clap error) — verified locally.
        /// Making `path` consistent with the others here would require
        /// either reordering the positionals (`filter <pattern> [path]`,
        /// a bigger surface change than this nit asks for) or giving
        /// `pattern` a default too (changing its semantics, since an empty
        /// pattern already means "clear filter" at the engine layer).
        /// Neither is a "cheap" fix, so `path` stays required here.
        path: PathBuf,
        /// Filter pattern: case-insensitive substring match, or a whole-name
        /// glob (`*`/`?`) if the pattern contains either wildcard character.
        pattern: String,
        /// Window offset into the stable listing.
        #[arg(long, default_value_t = 0)]
        offset: u64,
        /// Maximum number of rows to return.
        #[arg(long, default_value_t = 50)]
        len: u32,
    },
    /// Watch a real local directory, printing each `ListingUpdated`
    /// (`generation`/`total`) event on its own line as it arrives.
    Watch {
        /// OS path to watch.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Exit 0 after printing this many events. Omit to run until killed.
        #[arg(long)]
        take: Option<u64>,
    },
    /// Run the Phase-1 budget-enforcement bench suite (enumerate/re-sort/
    /// filter-keystroke, docs/ARCHITECTURE.md §3) against a generated
    /// stress tree and print measured times; `--check` fails the process if
    /// any measurement exceeds its budget (scaled by `HELM_BENCH_MULTIPLIER`).
    Bench {
        /// Exit non-zero, naming every violated budget, if any measurement
        /// exceeds its (multiplier-scaled) budget. Also takes several
        /// samples per metric and judges the fastest, so one noisy run
        /// cannot redden the gate. Without this flag, `bench` takes a single
        /// sample, always exits 0, and just prints.
        #[arg(long)]
        check: bool,
        /// Stress-tree entry count. Default `100_000` is the canonical
        /// Phase-1 scale CI enforces — this flag is a testing/exploration
        /// knob for fast iteration on a small tree, not a way to weaken the
        /// budget gate; CI always runs the default.
        #[arg(long, default_value_t = 100_000)]
        entries: usize,
    },
}

/// Run the CLI with process args; write listing rows to stdout.
pub fn run_main() -> Result<(), CliError> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Ls {
            path,
            provider,
            fixture,
            offset,
            len,
        } => {
            let out = run_ls(provider, &path, fixture.as_deref(), offset, len)?;
            print!("{out}");
            Ok(())
        }
        Commands::Sort {
            path,
            key,
            desc,
            offset,
            len,
        } => {
            let out = run_sort_local(&path, key, desc, offset, len)?;
            print!("{out}");
            Ok(())
        }
        Commands::Filter {
            path,
            pattern,
            offset,
            len,
        } => {
            let out = run_filter_local(&path, &pattern, offset, len)?;
            print!("{out}");
            Ok(())
        }
        Commands::Watch { path, take } => run_watch_local(&path, take),
        Commands::Bench { check, entries } => run_bench(check, entries),
    }
}

/// Dispatch `ls` for the given provider (library entry for tests and main).
pub fn run_ls(
    provider: CliProvider,
    path: &Path,
    #[cfg_attr(not(feature = "dev-fixtures"), allow(unused_variables))] fixture: Option<&Path>,
    offset: u64,
    len: u32,
) -> Result<String, CliError> {
    match provider {
        #[cfg(feature = "dev-fixtures")]
        CliProvider::Fake => {
            let fixture = fixture.ok_or_else(|| {
                CliError::Msg("`--provider fake` requires `--fixture <toml>`".into())
            })?;
            run_ls_fake(fixture, offset, len)
        }
        #[cfg(not(feature = "dev-fixtures"))]
        CliProvider::Fake => Err(CliError::Msg(
            "`--provider fake` requires the `dev-fixtures` feature".into(),
        )),
        CliProvider::Local => run_ls_local(path, offset, len),
    }
}

/// Resolve `os_path` to a [`VPath`] via the platform [`MountTable`], open a
/// [`ListingSession`] against the resolved [`LocalProvider`](helm_vfs::LocalProvider),
/// and wait (bounded) for enumeration to complete.
///
/// Shared plumbing for every real-local-disk subcommand (`ls`/`sort`/
/// `filter`, Tasks 6.1/6.2) — each dispatches its own `Command`/`Query`
/// against the returned session.
///
/// `os_path` may be relative — resolved via [`std::fs::canonicalize`] first,
/// matching the shell's usual "relative to cwd" expectation for an
/// `ls`-style tool. See [`resolve_local_path`]'s doc comment for why
/// canonicalization (not a purely lexical resolution) is required here.
fn open_local_session(os_path: &Path) -> Result<ListingSession, CliError> {
    let (provider, relative) = resolve_local_path(os_path)?;
    let session = ListingSession::open(provider, relative)?;
    wait_for_session_complete(&session)?;
    Ok(session)
}

/// Resolve `os_path` to its [`VfsProvider`] and mount-relative [`VPath`] via
/// the platform [`MountTable`] — the first half of `open_local_session`,
/// factored out separately because `watch` (Task 6.3) needs the resolved
/// pieces to call [`ListingSession::open_with_watch`] instead of
/// [`ListingSession::open`].
///
/// Uses [`std::fs::canonicalize`], not `std::path::absolute` (fix-round
/// brief finding 3): `std::path::absolute` is purely lexical — it does not
/// collapse `.`/`..` components — so `os_path` values like `..` survived it
/// unchanged and were then rejected by [`VPath::from_os_path`] (which
/// requires a normalized path, no `.`/`..` components), making `helm-cli ls
/// ..`/`sort ..`/`watch ..` fail even though `.` and `./x` worked.
/// `canonicalize` touches the filesystem (`os_path` must exist) and also
/// resolves symlinks in the path — deliberate at this layer: a symlinked
/// directory argument resolves to its real target, which also matters for
/// `watch` (`crates/helm-vfs/src/local.rs`'s `child_vpath` rejects watch
/// events whose parent isn't byte-identical to the resolved directory, so
/// e.g. macOS's `/var/folders` → `/private/var/folders` mount-point symlink
/// would otherwise degrade every watch event to a full `Rescan`). On
/// Windows, `canonicalize` returns a verbatim `\\?\C:\…` path, which
/// [`VPath::from_os_path`] already handles (its `VerbatimDisk` prefix maps
/// to the same drive-letter segment as a plain `C:\…` path). The panel's own
/// symlink presentation (as opposed to this layer's resolution target) is
/// Phase 2's concern, not this function's.
///
/// Known Windows limitation: `canonicalize` on a *mapped network drive* can
/// return a `\\?\UNC\server\share\…` path, which [`VPath::from_os_path`]
/// rejects (it has no UNC mapping yet) — so `helm-cli ls Z:\foo` on a mapped
/// drive fails where the old lexical resolution happened to work. `subst`
/// drives are unaffected (they canonicalize to the real local path). UNC
/// support belongs with whatever Phase 2 item owns `from_os_path`'s UNC gap;
/// GitHub-hosted runners have no mapped drives, so CI cannot surface this.
fn resolve_local_path(
    os_path: &Path,
) -> Result<(Arc<dyn VfsProvider + Send + Sync>, VPath), CliError> {
    // Name the offending path in the error: a typo'd argument is this CLI's
    // most common failure, and a bare `io::Error` ("No such file or
    // directory") carries no path at all.
    let canonical = std::fs::canonicalize(os_path)
        .map_err(|e| CliError::Path(format!("{}: {e}", os_path.display())))?;
    let vpath = VPath::from_os_path(&canonical).map_err(|e| CliError::Path(e.to_string()))?;

    let mount_table = MountTable::platform_local();
    mount_table
        .resolve(&vpath)
        .map_err(|e| CliError::Path(e.to_string()))
}

/// Query `session`'s bounded window directly and format the rows — the tail
/// shared by `ls`/`sort`/`filter`'s real-local-disk mode.
///
/// Group 7 re-addressed `helm_api::Query::ListWindow` by `TabId` and moved
/// `helm_core::dispatch::handle_query`/`handle_command` onto a
/// `helm_core::Workspace` — this CLI tracer bullet predates `Workspace`
/// entirely (it drives a bare [`ListingSession`], one directory, no tabs),
/// so there is no `TabId` to address a wire-level `Query::ListWindow` with
/// here. Calling `session.query_window` directly (the same method the new
/// dispatch surface itself calls, one layer down) keeps this command
/// working without inventing a placeholder workspace — group 8 replaces
/// this whole tracer-bullet path with real `Workspace`-backed subcommands.
fn query_window_output(
    session: &ListingSession,
    offset: u64,
    len: u32,
) -> Result<String, CliError> {
    let window = session.query_window(offset, len);
    Ok(format_window(&window))
}

/// List a real local directory: reuse `open_local_session`, then query its
/// bounded window and format the rows exactly like fixture mode.
pub fn run_ls_local(os_path: &Path, offset: u64, len: u32) -> Result<String, CliError> {
    let session = open_local_session(os_path)?;
    query_window_output(&session, offset, len)
}

/// Map the CLI's `--key`/`--desc` flags onto the engine's own sort enums —
/// see [`query_window_output`]'s doc comment for why this goes straight to
/// `helm_core::{SortKey, SortDirection}` rather than through
/// `helm_api::Command::SetSort` + `helm_core::dispatch::handle_command`
/// (which now takes a `Workspace`, not a bare `ListingSession`).
fn to_core_sort(key: CliSortKey, desc: bool) -> (helm_core::SortKey, helm_core::SortDirection) {
    let core_key = match ApiSortKey::from(key) {
        ApiSortKey::Name => helm_core::SortKey::Name,
        ApiSortKey::Ext => helm_core::SortKey::Ext,
        ApiSortKey::Size => helm_core::SortKey::Size,
        ApiSortKey::Mtime => helm_core::SortKey::Mtime,
    };
    let core_direction = if desc {
        helm_core::SortDirection::Desc
    } else {
        helm_core::SortDirection::Asc
    };
    (core_key, core_direction)
}

/// Re-sort a real local directory: reuse `open_local_session`, re-sort the
/// session directly (see [`query_window_output`]'s doc comment), then query
/// its bounded window and format the rows.
pub fn run_sort_local(
    os_path: &Path,
    key: CliSortKey,
    desc: bool,
    offset: u64,
    len: u32,
) -> Result<String, CliError> {
    let session = open_local_session(os_path)?;
    let (core_key, core_direction) = to_core_sort(key, desc);
    session.set_sort(core_key, core_direction);
    query_window_output(&session, offset, len)
}

/// Filter a real local directory: reuse `open_local_session`, filter the
/// session directly (see [`query_window_output`]'s doc comment), then query
/// its bounded window and format the rows.
pub fn run_filter_local(
    os_path: &Path,
    pattern: &str,
    offset: u64,
    len: u32,
) -> Result<String, CliError> {
    let session = open_local_session(os_path)?;
    session.set_filter(pattern);
    query_window_output(&session, offset, len)
}

/// Watch a real local directory: open a session with watch enabled
/// ([`ListingSession::open_with_watch`], real [`SystemClock`]) and print
/// each [`ListingUpdated`](helm_core::ListingUpdated) event received on
/// [`ListingSession::events`], mapped through [`helm_core::to_api_event`]
/// onto the wire-level [`Event::ListingUpdated`].
///
/// Output format (one line per event, stable and test-friendly):
/// `ListingUpdated generation=<g> total=<t>`, flushed immediately after each
/// line so a caller reading incrementally (or a test polling process output)
/// never waits on stdout buffering.
///
/// Events fire for enumeration batches too, not just watch-driven changes
/// (per `ListingSession`'s "partial results are also listing updates"
/// design) — `--take N` counts every printed event, enumeration-phase or
/// watch-phase alike; see `tests/watch.rs` for how callers account for that.
///
/// `take`: exit `Ok(())` (process exit 0) after printing this many events.
/// `None` runs until the event channel disconnects or the process is killed
/// — callers that want a bounded run (all current tests) must pass
/// `Some(_)`.
///
/// Group 7 tagged every wire [`Event`] with the [`PaneSide`]/[`TabId`] it
/// originated from ([`helm_core::to_api_event`] now takes a
/// [`helm_core::TaggedEvent`], not a bare `ListingUpdated`) — this tracer
/// bullet drives a bare [`ListingSession`] with no workspace/pane/tab of its
/// own (see [`query_window_output`]'s doc comment), so it tags every event
/// with a fixed placeholder `(PaneSide::Left, TabId::new(0))` purely to
/// satisfy the wire shape. Group 8's real `watch` subcommand, built on a
/// `Workspace`, reports the tab's real identity instead.
pub fn run_watch_local(os_path: &Path, take: Option<u64>) -> Result<(), CliError> {
    let (provider, relative) = resolve_local_path(os_path)?;
    let session = ListingSession::open_with_watch(provider, relative, Arc::new(SystemClock))?;
    let events = session.events();

    let mut printed: u64 = 0;
    loop {
        if take.is_some_and(|limit| printed >= limit) {
            return Ok(());
        }
        let Ok(update) = events.recv() else {
            // Sender-side disconnect: the session (and its worker threads)
            // would have to be dropped for that, which can't happen while
            // `session` is still alive in this stack frame — kept as a
            // graceful exit rather than a panic regardless, since a
            // channel's `Err` should never crash a caller.
            return Ok(());
        };
        let tagged = helm_core::TaggedEvent {
            side: helm_api::PaneSide::Left,
            tab: helm_api::TabId::new(0),
            event: helm_core::WorkspaceEvent::Listing(update),
        };
        // Exhaustive `match`, not `if let` (fix-round brief finding 8):
        // `helm_core::to_api_event` only ever produces `Some(ListingUpdated)`
        // for a `Listing` event today, so an `if let` silently drops anything
        // else without incrementing `printed` — harmless while that holds,
        // but a future second variant would turn `--take N` into a silent
        // hang instead of a compile error demanding this match be updated.
        match helm_core::to_api_event(tagged) {
            Some(Event::ListingUpdated {
                generation, total, ..
            }) => {
                println!("ListingUpdated generation={generation} total={total}");
                io::stdout().flush()?;
                printed += 1;
            }
            Some(Event::ListingInvalidated { .. }) => {
                // Not produced by `to_api_event` for a `Listing` event
                // today; matched explicitly so a future change that made it
                // reachable here is a compile error, not a silent drop.
            }
            None => {
                // `to_api_event` returns `None` for a `WorkspaceEvent` kind
                // with no wire representation — currently none exist
                // (`WorkspaceEvent` has exactly one variant, `Listing`,
                // which always maps to `Some`), so this arm is unreachable
                // today, but kept (rather than an `unreachable!()`, which
                // this crate's no-panic-in-production discipline forbids
                // anyway) so a future non-wire-mappable `WorkspaceEvent`
                // variant degrades to "not counted as printed" instead of a
                // silent match-arm gap.
            }
        }
    }
}

/// Env var scaling every strict §3 budget for `bench --check` (default
/// `1.0`; ≈3 on shared CI runners per design decision 8) — see
/// [`bench_multiplier`].
///
/// `#[cfg(feature = "dev-fixtures")]` (fix-round brief finding 6): `bench`
/// itself only exists behind that feature (see [`run_bench`]'s two
/// definitions below), so without it this constant — and every other
/// bench-only item in this section — is otherwise dead code, which
/// `cargo build -p helm-cli --no-default-features` warned on before this
/// gate existed.
#[cfg(feature = "dev-fixtures")]
const BENCH_MULTIPLIER_ENV: &str = "HELM_BENCH_MULTIPLIER";

/// Strict Phase-1 budgets (docs/ARCHITECTURE.md §3, "warm" numbers) that
/// `helm-cli bench` measures against, before `HELM_BENCH_MULTIPLIER` scaling.
#[cfg(feature = "dev-fixtures")]
const BENCH_BUDGET_ENUMERATE: Duration = Duration::from_millis(150);
#[cfg(feature = "dev-fixtures")]
const BENCH_BUDGET_RESORT: Duration = Duration::from_millis(50);
#[cfg(feature = "dev-fixtures")]
const BENCH_BUDGET_FILTER: Duration = Duration::from_millis(30);

/// One measured metric from the `bench` suite: an id (`enumerate`/
/// `re-sort`/`filter-keystroke`), how long it took, and the strict budget it
/// is judged against (before `HELM_BENCH_MULTIPLIER` scaling).
#[cfg(feature = "dev-fixtures")]
struct BenchMeasurement {
    id: &'static str,
    elapsed: Duration,
    strict_budget: Duration,
}

#[cfg(feature = "dev-fixtures")]
impl BenchMeasurement {
    fn effective_budget(&self, multiplier: f64) -> Duration {
        self.strict_budget.mul_f64(multiplier)
    }

    fn exceeds_budget(&self, multiplier: f64) -> bool {
        self.elapsed > self.effective_budget(multiplier)
    }

    /// Stable, greppable, single-line, parseable report of this measurement:
    ///
    /// ```text
    /// enumerate: 123.456 ms (budget 150.000 ms x 3.00 = 450.000 ms) OK
    /// ```
    ///
    /// The token right after `"<id>: "` is always the measured milliseconds
    /// as a plain decimal — the one field meant for machine parsing; the
    /// rest is human-readable context. (The format is unchanged by the
    /// min-of-N sampling [`run_bench`] does under `--check`: that changes
    /// which timing lands in `elapsed`, not how it is rendered.) Ends in
    /// `OK` or `OVER BUDGET`
    /// regardless of `--check` (`--check` only decides whether an `OVER
    /// BUDGET` line also fails the process — see [`run_bench`]).
    fn report_line(&self, multiplier: f64) -> String {
        let measured_ms = self.elapsed.as_secs_f64() * 1000.0;
        let strict_ms = self.strict_budget.as_secs_f64() * 1000.0;
        let effective_ms = self.effective_budget(multiplier).as_secs_f64() * 1000.0;
        let verdict = if self.exceeds_budget(multiplier) {
            "OVER BUDGET"
        } else {
            "OK"
        };
        format!(
            "{id}: {measured_ms:.3} ms (budget {strict_ms:.3} ms x {multiplier:.2} = {effective_ms:.3} ms) {verdict}",
            id = self.id,
        )
    }

    /// stderr line for a violated budget under `--check` — names the metric
    /// and both numbers, as the spec scenario requires.
    fn violation_line(&self, multiplier: f64) -> String {
        let measured_ms = self.elapsed.as_secs_f64() * 1000.0;
        let effective_ms = self.effective_budget(multiplier).as_secs_f64() * 1000.0;
        format!(
            "budget violated: `{id}` measured {measured_ms:.3} ms, exceeding the effective budget {effective_ms:.3} ms (strict budget x {multiplier:.2})",
            id = self.id,
        )
    }
}

/// Parse [`BENCH_MULTIPLIER_ENV`] (default `1.0` when unset); non-numeric or
/// `<= 0` is a typed error, per the `--check` semantics in the task spec.
#[cfg(feature = "dev-fixtures")]
fn bench_multiplier() -> Result<f64, CliError> {
    let raw = match std::env::var(BENCH_MULTIPLIER_ENV) {
        Ok(raw) => raw,
        Err(std::env::VarError::NotPresent) => return Ok(1.0),
        Err(std::env::VarError::NotUnicode(_)) => {
            return Err(CliError::Msg(format!(
                "{BENCH_MULTIPLIER_ENV} must be valid UTF-8"
            )));
        }
    };
    let multiplier: f64 = raw.trim().parse().map_err(|_| {
        CliError::Msg(format!(
            "{BENCH_MULTIPLIER_ENV} must be a positive number, got `{raw}`"
        ))
    })?;
    if !multiplier.is_finite() || multiplier <= 0.0 {
        return Err(CliError::Msg(format!(
            "{BENCH_MULTIPLIER_ENV} must be a positive number, got `{raw}`"
        )));
    }
    Ok(multiplier)
}

/// How many times `bench --check` measures each metric before judging it,
/// taking the MINIMUM of the samples (see [`run_bench`]).
///
/// Final-review finding 4: a single sample is not a trustworthy input to a
/// gate. `docs/benchmarks.md` records a 7.6x swing (141 ms vs 1070 ms) for
/// the identical workload on the same machine — larger than the 3x
/// `HELM_BENCH_MULTIPLIER` CI applies to absorb runner noise — and states
/// that absolute timings "are only trustworthy as a minimum-of-N". The
/// minimum, not the mean or median, because every source of error here is
/// additive (scheduler preemption, a competing build, page-cache misses,
/// CPU frequency scaling): the fastest observed run is the closest estimate
/// of the work's real cost, so noise can only ever make the gate more
/// lenient, never spuriously red.
///
/// 3, not more: each sample re-runs a full 100k-entry enumeration, so the
/// gate's own wall-clock scales linearly with this number, and 3 already
/// makes a single unlucky sample non-fatal. The expensive part (materializing
/// the stress tree) is done ONCE, outside the sampling loop.
#[cfg(feature = "dev-fixtures")]
const BENCH_CHECK_SAMPLES: usize = 3;

/// One full pass of the three budgeted measurements against an
/// already-materialized stress tree, returned in the fixed order
/// `[enumerate, re-sort, filter-keystroke]`.
///
/// Split out of [`run_bench`] so the sampling loop can repeat exactly the
/// measured window and nothing else — fixture materialization and the warm-up
/// pass stay outside it.
#[cfg(feature = "dev-fixtures")]
fn measure_bench_sample(
    provider: &Arc<dyn VfsProvider + Send + Sync>,
    relative: &VPath,
) -> Result<[Duration; 3], CliError> {
    let enumerate_start = Instant::now();
    let session = ListingSession::open(Arc::clone(provider), relative.clone())?;
    wait_for_session_complete(&session)?;
    let enumerate = enumerate_start.elapsed();

    // Name+Desc, not Ext/Size/Mtime: `materialize_stress_tree`'s fixture is
    // uniform in size (0 bytes) and extension (`.dat`), so sorting by either
    // would tie-break straight back to name-ascending — i.e. the *current*
    // default order, an anti-no-op violation in disguise. Reversing the one
    // column that actually varies (name) guarantees a genuinely different
    // final order while still measuring a full `rebuild_view`.
    //
    // Calls `session.set_sort` directly rather than
    // `helm_api::Command::SetSort` + `helm_core::dispatch::handle_command`
    // (group 7 moved that onto a `Workspace`, which this bare-session bench
    // has none of — see `query_window_output`'s doc comment for the same
    // reasoning): `handle_command`'s `SetSort` arm does nothing more than
    // this same call, so the measured cost is identical either way.
    let resort_start = Instant::now();
    session.set_sort(helm_core::SortKey::Name, helm_core::SortDirection::Desc);
    let resort = resort_start.elapsed();

    // Matches exactly the first stress-tree entry's name (see
    // `materialize_stress_tree`'s `stress_{i:06}.dat` naming) — a genuine
    // subset match (1 of `entries`, guaranteed regardless of scale) rather
    // than a pattern that happens to match everything, so this exercises
    // the same narrowing work a real type-to-filter keystroke would.
    let filter_start = Instant::now();
    session.set_filter("stress_000000");
    let filter = filter_start.elapsed();

    Ok([enumerate, resort, filter])
}

/// Run `helm-cli bench`: materialize a stress tree of `entries` files, run
/// the three Phase-1 budget measurements against it (module docs), print one
/// stable `BenchMeasurement::report_line` per metric, and — with `check`
/// — return an error naming every metric that exceeded its
/// `HELM_BENCH_MULTIPLIER`-scaled budget.
///
/// Sampling: with `check`, each metric is measured `BENCH_CHECK_SAMPLES`
/// times and the MINIMUM is both reported and judged (see that constant for
/// why). Without `check` — the exploratory mode, where there is no pass/fail
/// verdict to protect — a single sample is taken, exactly as before. Either
/// way the output format is unchanged: one `BenchMeasurement::report_line`
/// per metric, whose millisecond token is now "the fastest of N" rather than
/// "the one and only".
#[cfg(feature = "dev-fixtures")]
pub fn run_bench(check: bool, entries: usize) -> Result<(), CliError> {
    let multiplier = bench_multiplier()?;
    if cfg!(debug_assertions) {
        eprintln!("note: this is a debug build; the numbers below are not budget-meaningful");
    }

    let dir = tempfile::tempdir()?;
    helm_testkit::materialize_stress_tree(dir.path(), entries)?;
    let (provider, relative) = resolve_local_path(dir.path())?;

    // Untimed warm-up pass: budgets are "warm" (docs/ARCHITECTURE.md §3), so
    // prime the OS cache before the timed enumerate below.
    {
        let warm = ListingSession::open(Arc::clone(&provider), relative.clone())?;
        wait_for_session_complete(&warm)?;
    }

    let samples = if check { BENCH_CHECK_SAMPLES } else { 1 };
    // `Duration::MAX` as the identity for `min`, so the loop needs no
    // special-casing of the first iteration; `samples >= 1` always, so it is
    // never the value actually reported.
    let mut best = [Duration::MAX; 3];
    for _ in 0..samples {
        let sample = measure_bench_sample(&provider, &relative)?;
        for (slot, measured) in best.iter_mut().zip(sample) {
            *slot = (*slot).min(measured);
        }
    }

    let measurements = [
        BenchMeasurement {
            id: "enumerate",
            elapsed: best[0],
            strict_budget: BENCH_BUDGET_ENUMERATE,
        },
        BenchMeasurement {
            id: "re-sort",
            elapsed: best[1],
            strict_budget: BENCH_BUDGET_RESORT,
        },
        BenchMeasurement {
            id: "filter-keystroke",
            elapsed: best[2],
            strict_budget: BENCH_BUDGET_FILTER,
        },
    ];
    for m in &measurements {
        println!("{}", m.report_line(multiplier));
    }

    if check {
        let violations: Vec<&BenchMeasurement> = measurements
            .iter()
            .filter(|m| m.exceeds_budget(multiplier))
            .collect();
        if !violations.is_empty() {
            for v in &violations {
                eprintln!("{}", v.violation_line(multiplier));
            }
            return Err(CliError::Msg(format!(
                "{} of {} budgets exceeded",
                violations.len(),
                measurements.len()
            )));
        }
    }
    Ok(())
}

#[cfg(not(feature = "dev-fixtures"))]
pub fn run_bench(_check: bool, _entries: usize) -> Result<(), CliError> {
    Err(CliError::Msg(
        "`bench` requires the `dev-fixtures` feature".into(),
    ))
}

/// Initial busy-spin window for [`wait_for_session_complete`]'s hybrid poll
/// (fix-round brief finding 5). Short enough that it can never meaningfully
/// add to a slow real-directory wait, long enough to catch an
/// already-or-near-instantly-complete session (an empty directory — e.g.
/// `bench --entries 0` — or any small real one on the `ls`/`sort`/`filter`
/// hot path) without ever paying a coarser sleep tick for it.
const WAIT_SPIN_WINDOW: Duration = Duration::from_millis(2);

/// Sleep granularity once [`WAIT_SPIN_WINDOW`] elapses. Deliberately 1 ms,
/// not the previous flat 5 ms: on Windows, whose default timer resolution is
/// ~15.6 ms, `thread::sleep` rounds up to that tick regardless of the
/// requested duration, so a coarser poll interval risks costing a large
/// fraction of a tight §3 budget (e.g. "re-sort < 50 ms") in pure wait
/// overhead on every single invocation, for zero benefit once the spin
/// window has already caught the fast case.
const WAIT_SLEEP_TICK: Duration = Duration::from_millis(1);

/// Poll [`ListingSession::is_complete`] until it reports `true` or
/// [`SESSION_COMPLETE_TIMEOUT`] elapses, without ever blocking on provider
/// I/O directly (`is_complete` only reads an atomic flag) — see that
/// constant's doc comment for why a cap exists at all.
///
/// Hybrid two-regime poll (fix-round brief finding 5), not a single
/// fixed-interval sleep: this helper sits on every `ls`/`sort`/`filter`
/// invocation's hot path, and `bench --entries 0` measured it as
/// essentially the ENTIRE reported "enumerate" time for an empty directory —
/// a flat sleep-based poll's own granularity was dominating the
/// measurement, not real work. For the first [`WAIT_SPIN_WINDOW`],
/// [`std::thread::yield_now`] re-checks as fast as the scheduler allows (no
/// sleep-tick cost for the common fast case); after that window, this falls
/// back to [`WAIT_SLEEP_TICK`] sleeps so a genuinely slow provider doesn't
/// burn a CPU core for the whole wait — this is NOT a busy-spin for the
/// entire duration, only for the short initial window.
fn wait_for_session_complete(session: &ListingSession) -> Result<(), CliError> {
    let deadline = Instant::now() + SESSION_COMPLETE_TIMEOUT;
    let spin_until = Instant::now() + WAIT_SPIN_WINDOW;
    while !session.is_complete() {
        if Instant::now() >= deadline {
            return Err(CliError::Msg(format!(
                "timed out after {SESSION_COMPLETE_TIMEOUT:?} waiting for the directory listing to complete"
            )));
        }
        if Instant::now() < spin_until {
            std::thread::yield_now();
        } else {
            std::thread::sleep(WAIT_SLEEP_TICK);
        }
    }
    Ok(())
}

/// Load `fixture` into a `FakeVfs` and list its root through
/// [`helm_core::list_window`], format rows.
///
/// Calls the one-shot [`list_window`] free function directly rather than
/// building a wire-level `Query::ListWindow` (group 7 re-addressed that by
/// `TabId`, which a bare `FakeVfs` fixture with no `Workspace` has none of
/// — see [`query_window_output`]'s doc comment for the same reasoning).
#[cfg(feature = "dev-fixtures")]
pub fn run_ls_fake(fixture: &Path, offset: u64, len: u32) -> Result<String, CliError> {
    use helm_testkit::FakeVfs;

    let toml_src = std::fs::read_to_string(fixture)?;
    let vfs = FakeVfs::from_toml(&toml_src).map_err(|e| CliError::Fixture(e.to_string()))?;
    let root = VPath::parse("/").map_err(|e| CliError::Path(e.to_string()))?;

    let window = list_window(&vfs, &root, offset, len)?;
    Ok(format_window(&window))
}

#[cfg(not(feature = "dev-fixtures"))]
pub fn run_ls_fake(_fixture: &Path, _offset: u64, _len: u32) -> Result<String, CliError> {
    Err(CliError::Msg(
        "`run_ls_fake` requires the `dev-fixtures` feature".into(),
    ))
}

fn format_window(window: &WindowResult) -> String {
    let mut out = String::new();
    for row in &window.rows {
        out.push_str(&row.name);
        out.push('\n');
    }
    out
}
