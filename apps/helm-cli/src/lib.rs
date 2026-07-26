//! Helm headless CLI — the P2 proof that every headless-core capability is
//! reachable and assertable from the command line (`docs/ARCHITECTURE.md`
//! founding principle P2).
//!
//! `ls`/`sort`/`filter`/`watch` (Task 6.1-6.3) open a real local directory
//! through a genuine [`helm_core::Workspace`] and drive it exclusively via
//! [`helm_core::dispatch::handle_command`]/[`handle_query`] — the same
//! surface a real frontend uses (Task 8's debt repayment: group 7 had
//! temporarily moved these onto a bare `ListingSession` to keep the
//! workspace compiling while `Workspace` didn't exist as a dispatch context
//! yet; see [`open_workspace_at`]'s doc comment). `ls --provider fake`
//! (behind `dev-fixtures`) is the one deliberate exception — it predates
//! `Workspace`/`TabId` addressing entirely and stays on the one-shot
//! [`list_window`] free function; see [`run_ls_fake`]'s doc comment.
//!
//! `workspace --root <DIR>` (Task 8.1-8.3) is the stateful counterpart: it
//! opens one real [`helm_core::Workspace`] and reads newline-delimited
//! `exec`/`query` directives from stdin against it, so multi-step scenarios
//! (navigate, open a second tab, select, re-sort) are scriptable from a
//! shell — see [`run_workspace`].
//!
//! `keymap resolve` (Task 8.4) and `commands list` (Task 8.5) prove the
//! keymap and registry layers headless; `drives` proves platform drive
//! enumeration headless. Neither has a wire-level `Query`/`Command`
//! representation at all (chord resolution and fuzzy registry search are
//! both absent from `helm-api`'s `Query` enum, and drive enumeration
//! predates `helm-api` entirely) — see their `run_*` functions' doc
//! comments for exactly what they call instead and why.
//!
//! `bench` (Task 6.4) runs the Phase-1 budget-enforcement suite
//! (`enumerate`/`re-sort`/`filter-keystroke`, docs/ARCHITECTURE.md §3)
//! against a `helm_testkit::materialize_stress_tree` fixture and prints one
//! stable, greppable line per metric (see `BenchMeasurement::report_line`);
//! `--check` fails the process if any measurement exceeds its budget scaled
//! by `HELM_BENCH_MULTIPLIER`, judging the minimum of
//! `BENCH_CHECK_SAMPLES` samples rather than a single timing. It stays on
//! the bare `ListingSession`/engine-level sort-key primitives on purpose —
//! it measures the engine's raw cost, not the CLI's wiring — so it is
//! deliberately out of Task 8's dispatch-routing scope.

use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
#[cfg(feature = "dev-fixtures")]
use std::sync::Arc;
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand, ValueEnum};
use helm_api::{
    ApiError, ChordResolution, Command, Event, PaneSide, Query, QueryResult,
    SortDirection as ApiSortDirection, SortKey as ApiSortKey, TabId, WindowResult,
};
#[cfg(feature = "dev-fixtures")]
use helm_core::list_window;
#[cfg(feature = "dev-fixtures")]
use helm_core::ListingSession;
use helm_core::{
    build_registry, default_keymap, handle_command, handle_query, to_api_event, Keymap, Registry,
    Workspace,
};
#[cfg(feature = "dev-fixtures")]
use helm_vfs::VfsProvider;
use helm_vfs::{MountTable, VPath};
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
    /// Open one real [`helm_core::Workspace`] rooted at `--root` (both
    /// panes) and drive it with newline-delimited `exec`/`query` directives
    /// read from stdin — see [`run_workspace`] for the directive grammar.
    Workspace {
        /// OS path both panes' initial tab open at.
        #[arg(long)]
        root: PathBuf,
    },
    /// Keymap operations (Task 8.4).
    Keymap {
        #[command(subcommand)]
        action: KeymapAction,
    },
    /// Command registry operations (Task 8.5).
    #[command(name = "commands")]
    CommandsCmd {
        #[command(subcommand)]
        action: CommandsAction,
    },
    /// Enumerate mounted drives/mount roots via `helm-platform`.
    Drives,
}

/// `helm-cli keymap` subcommands.
#[derive(Debug, Subcommand)]
pub enum KeymapAction {
    /// Resolve one chord against the shipped default keymap and print the
    /// resolved command id — `"no binding"` (exit 0, not an error) if the
    /// chord isn't bound to anything.
    Resolve {
        /// A chord string in [`Chord`]'s grammar, e.g. `"Ctrl+PgUp"`.
        chord: String,
    },
}

/// `helm-cli commands` subcommands.
#[derive(Debug, Subcommand)]
pub enum CommandsAction {
    /// List every registered command's id and current binding(s),
    /// optionally narrowed by a fuzzy subsequence query.
    List {
        /// Fuzzy subsequence query over command ids/titles (see
        /// `helm_core::Registry::fuzzy_match`). Omitted (or empty) lists
        /// the whole registry.
        #[arg(long)]
        query: Option<String>,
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
        Commands::Workspace { root } => {
            let stdin = io::stdin();
            run_workspace(&root, stdin.lock())
        }
        Commands::Keymap {
            action: KeymapAction::Resolve { chord },
        } => {
            let out = run_keymap_resolve(&chord)?;
            print!("{out}");
            Ok(())
        }
        Commands::CommandsCmd {
            action: CommandsAction::List { query },
        } => {
            let out = run_commands_list(query.as_deref())?;
            print!("{out}");
            Ok(())
        }
        Commands::Drives => {
            let out = run_drives()?;
            print!("{out}");
            Ok(())
        }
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

/// Resolve `os_path` to its full logical [`VPath`] — [`std::fs::canonicalize`]
/// first, then [`VPath::from_os_path`]. Shared by every real-local-disk
/// entry point in this module.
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
fn canonicalize_to_vpath(os_path: &Path) -> Result<VPath, CliError> {
    // Name the offending path in the error: a typo'd argument is this CLI's
    // most common failure, and a bare `io::Error` ("No such file or
    // directory") carries no path at all.
    let canonical = std::fs::canonicalize(os_path)
        .map_err(|e| CliError::Path(format!("{}: {e}", os_path.display())))?;
    VPath::from_os_path(&canonical).map_err(|e| CliError::Path(e.to_string()))
}

/// Resolve `os_path` to its [`VfsProvider`] and mount-relative [`VPath`] via
/// the platform [`MountTable`] — [`canonicalize_to_vpath`] plus
/// [`MountTable::resolve`]. The one remaining caller is `bench` (Task 6.4,
/// `#[cfg(feature = "dev-fixtures")]` — hence this function is too), which
/// measures the engine's raw enumerate/re-sort/filter cost against a bare
/// [`ListingSession`] on purpose (see this module's doc comment); every
/// other real-local-disk entry point goes through [`open_workspace_pair`]
/// instead, since `helm_core::dispatch` addresses a directory by `TabId`,
/// not by a resolved provider.
#[cfg(feature = "dev-fixtures")]
fn resolve_local_path(
    os_path: &Path,
) -> Result<(Arc<dyn VfsProvider + Send + Sync>, VPath), CliError> {
    let vpath = canonicalize_to_vpath(os_path)?;
    let mount_table = MountTable::platform_local();
    mount_table
        .resolve(&vpath)
        .map_err(|e| CliError::Path(e.to_string()))
}

/// Open a real, watch-driven [`Workspace`] with both panes' initial tab at
/// `os_path`, plus a freshly built [`Registry<Workspace>`] — the shared
/// construction every `helm_core::dispatch`-backed subcommand in this module
/// starts from.
///
/// Both panes open at the SAME path: [`Workspace`] has no single-pane
/// constructor (`docs/ARCHITECTURE.md`'s workspace-session spec fixes
/// "exactly two columns" as an invariant), and every entry point that calls
/// this only ever addresses the LEFT pane's tab — see [`open_workspace_at`].
/// This is a real, honest limitation of driving a single-directory command
/// through `Workspace`, not a stub: the right pane's tab is a second,
/// genuinely live session (its own enumeration, its own watcher) that
/// happens to go unaddressed — see [`active_tab_id`]'s doc comment for the
/// concrete cost this has for `watch`.
/// Bundles the two dispatch-context values every `handle_command`/
/// `handle_query` call in this module needs alongside a `&(mut) Workspace`
/// (or, for the two workspace-optional queries, alongside nothing at all):
/// the command registry and the active keymap. One struct instead of two
/// separate parameters threaded through every helper below, and the one
/// place `Query::Commands`/`Query::ResolveChord` — which need neither a
/// workspace nor an OS path — build what they need without opening one.
struct DispatchContext {
    registry: Registry<Workspace>,
    keymap: Keymap,
}

impl DispatchContext {
    /// A fresh registry ([`build_registry`]) and the shipped default keymap
    /// ([`default_keymap`]) — cheap, in-memory, no I/O beyond parsing the
    /// embedded default-keymap TOML.
    fn new() -> Result<Self, CliError> {
        Ok(Self {
            registry: build_registry()?,
            keymap: default_keymap()?,
        })
    }
}

fn open_workspace_pair(os_path: &Path) -> Result<(Workspace, DispatchContext), CliError> {
    let vpath = canonicalize_to_vpath(os_path)?;
    let mounts = MountTable::platform_local();
    let ws = Workspace::new(mounts, vpath.clone(), vpath)?;
    let ctx = DispatchContext::new()?;
    Ok((ws, ctx))
}

/// Every currently open tab's window, addressed by [`TabId`] via
/// `Query::ListWindow` (`offset: 0, len: 0` — the same short-circuit
/// [`crate::dispatch::tab_snapshot`](helm_core) uses internally to get a
/// cheap `total` without materializing rows), across BOTH pane columns via
/// `Query::Workspace` — the shared read [`wait_workspace_ready`] polls.
fn all_tab_windows(ws: &Workspace, ctx: &DispatchContext) -> Result<Vec<WindowResult>, CliError> {
    let snapshot = match handle_query(Some(ws), &ctx.registry, &ctx.keymap, Query::Workspace)
        .map_err(|e| CliError::Msg(describe_api_error(&e)))?
    {
        QueryResult::Workspace(snapshot) => snapshot,
        other => unreachable!(
            "Query::Workspace always answers with QueryResult::Workspace, got {other:?}"
        ),
    };
    snapshot
        .left
        .tabs
        .iter()
        .chain(snapshot.right.tabs.iter())
        .map(|tab_snapshot| {
            match handle_query(
                Some(ws),
                &ctx.registry,
                &ctx.keymap,
                Query::ListWindow {
                    tab: tab_snapshot.tab,
                    offset: 0,
                    len: 0,
                },
            )
            .map_err(|e| CliError::Msg(describe_api_error(&e)))?
            {
                QueryResult::Window(window) => Ok(window),
                other => {
                    unreachable!(
                        "Query::ListWindow always answers with QueryResult::Window, got {other:?}"
                    )
                }
            }
        })
        .collect()
}

/// Poll every currently open tab (both columns) until [`WindowResult::complete`]
/// is `true` for all of them, or [`SESSION_COMPLETE_TIMEOUT`] elapses.
///
/// Task 8 follow-up: this used to reach directly into
/// `Workspace`/`PaneColumn`/`Tab`/`ListingSession::is_complete` because
/// `WindowResult` carried no completion flag at all — a real hazard for any
/// OTHER (non-CLI, remote) frontend, since `ListingSession` is an in-process
/// handle a socket-based consumer has no way to reach (ADR-0004). Now that
/// `WindowResult::complete` exists on the wire, this polls it through
/// [`all_tab_windows`] — `handle_query` and nothing else, same as every
/// other read in this module.
fn wait_workspace_ready(ws: &Workspace, ctx: &DispatchContext) -> Result<(), CliError> {
    let deadline = Instant::now() + SESSION_COMPLETE_TIMEOUT;
    let spin_until = Instant::now() + WAIT_SPIN_WINDOW;
    loop {
        if all_tab_windows(ws, ctx)?.iter().all(|w| w.complete) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(CliError::Msg(format!(
                "timed out after {SESSION_COMPLETE_TIMEOUT:?} waiting for the workspace's listings to complete"
            )));
        }
        if Instant::now() < spin_until {
            std::thread::yield_now();
        } else {
            std::thread::sleep(WAIT_SLEEP_TICK);
        }
    }
}

/// Look up `pane`'s currently active tab id through `Query::Workspace` — the
/// one piece of workspace state every subsequent `Query::ListWindow`/
/// `Command::Execute` call in this module needs, resolved the same way a
/// real frontend would resolve it (never `ws.column(pane).active().id()`
/// directly).
///
/// `watch` is the one caller that pays a real cost for this design: it only
/// ever wants the LEFT pane's tab, but `open_workspace_pair` had to open a
/// RIGHT pane too (see that function's doc comment), so a second,
/// unaddressed watcher runs for the process's whole lifetime, watching the
/// exact same directory, purely to satisfy `Workspace`'s two-column
/// invariant — a finding about the boundary, not a bug: there is no
/// single-pane `Workspace` constructor to ask for instead.
fn active_tab_id(ws: &Workspace, ctx: &DispatchContext, pane: PaneSide) -> Result<TabId, CliError> {
    let result = handle_query(Some(ws), &ctx.registry, &ctx.keymap, Query::Workspace)
        .map_err(|e| CliError::Msg(describe_api_error(&e)))?;
    match result {
        QueryResult::Workspace(snapshot) => Ok(match pane {
            PaneSide::Left => snapshot.left.active_tab,
            PaneSide::Right => snapshot.right.active_tab,
        }),
        other => unreachable!(
            "Query::Workspace always answers with QueryResult::Workspace, got {other:?}"
        ),
    }
}

/// [`open_workspace_pair`] plus a bounded wait for both initial tabs to
/// finish enumerating plus the left pane's resolved [`TabId`] — what every
/// one-shot `ls`/`sort`/`filter` entry point needs before it can print a
/// deterministic window.
fn open_workspace_at(os_path: &Path) -> Result<(Workspace, DispatchContext, TabId), CliError> {
    let (ws, ctx) = open_workspace_pair(os_path)?;
    wait_workspace_ready(&ws, &ctx)?;
    let tab_id = active_tab_id(&ws, &ctx, PaneSide::Left)?;
    Ok((ws, ctx, tab_id))
}

/// Render an [`ApiError`] for stderr: `kind`, `target` (if any), `reason`,
/// and `action` (if any) — the point of `docs/ARCHITECTURE.md` §8.5 (Task
/// 7.5) is that a dispatch failure is actionable, not an opaque string; this
/// is the first production caller that surfaces all four fields to a human.
fn describe_api_error(err: &ApiError) -> String {
    let mut msg = format!("{:?}", err.kind);
    if let Some(target) = &err.target {
        msg.push_str(&format!(" `{target}`"));
    }
    msg.push_str(&format!(": {}", err.reason));
    if let Some(action) = &err.action {
        msg.push_str(&format!(" (hint: {action})"));
    }
    msg
}

/// Query `tab`'s bounded window through `helm_core::dispatch::handle_query`
/// (`Query::ListWindow`) and format the rows — the tail shared by
/// `ls`/`sort`/`filter`'s real-local-disk mode.
///
/// Task 8's debt repayment: group 7 re-addressed `helm_api::Query::ListWindow`
/// by `TabId` and moved `handle_query`/`handle_command` onto a
/// `helm_core::Workspace`, but this CLI's `ls`/`sort`/`filter` predated
/// `Workspace` entirely and kept calling `session.query_window` directly to
/// stay compiling — the entire dispatch surface had zero production callers
/// as a result. This function is what closes that gap: every caller now
/// goes through the real wire API, `Workspace` and all.
fn query_window_output(
    ws: &Workspace,
    ctx: &DispatchContext,
    tab: TabId,
    offset: u64,
    len: u32,
) -> Result<String, CliError> {
    let result = handle_query(
        Some(ws),
        &ctx.registry,
        &ctx.keymap,
        Query::ListWindow { tab, offset, len },
    )
    .map_err(|e| CliError::Msg(describe_api_error(&e)))?;
    match result {
        QueryResult::Window(window) => Ok(format_window(&window)),
        other => {
            unreachable!("Query::ListWindow always answers with QueryResult::Window, got {other:?}")
        }
    }
}

/// List a real local directory: open a [`Workspace`] on it
/// ([`open_workspace_at`]), then query its bounded window through
/// `handle_query` and format the rows exactly like fixture mode.
pub fn run_ls_local(os_path: &Path, offset: u64, len: u32) -> Result<String, CliError> {
    let (ws, ctx, tab_id) = open_workspace_at(os_path)?;
    query_window_output(&ws, &ctx, tab_id, offset, len)
}

/// Re-sort a real local directory: open a [`Workspace`] on it, dispatch
/// `Command::SetSort` through `handle_command`, then query its bounded
/// window and format the rows.
pub fn run_sort_local(
    os_path: &Path,
    key: CliSortKey,
    desc: bool,
    offset: u64,
    len: u32,
) -> Result<String, CliError> {
    let (mut ws, ctx, tab_id) = open_workspace_at(os_path)?;
    let direction = if desc {
        ApiSortDirection::Desc
    } else {
        ApiSortDirection::Asc
    };
    handle_command(
        &mut ws,
        &ctx.registry,
        Command::SetSort {
            key: ApiSortKey::from(key),
            direction,
        },
    )
    .map_err(|e| CliError::Msg(describe_api_error(&e)))?;
    query_window_output(&ws, &ctx, tab_id, offset, len)
}

/// Filter a real local directory: open a [`Workspace`] on it, dispatch
/// `Command::SetFilter` through `handle_command`, then query its bounded
/// window and format the rows.
pub fn run_filter_local(
    os_path: &Path,
    pattern: &str,
    offset: u64,
    len: u32,
) -> Result<String, CliError> {
    let (mut ws, ctx, tab_id) = open_workspace_at(os_path)?;
    handle_command(
        &mut ws,
        &ctx.registry,
        Command::SetFilter {
            pattern: pattern.to_string(),
        },
    )
    .map_err(|e| CliError::Msg(describe_api_error(&e)))?;
    query_window_output(&ws, &ctx, tab_id, offset, len)
}

/// Watch a real local directory: open a [`Workspace`] on it
/// ([`open_workspace_pair`]) and print each [`ListingUpdated`](helm_core::ListingUpdated)
/// event received on `ws.events()` for the LEFT pane's tab, mapped through
/// [`to_api_event`] onto the wire-level [`Event::ListingUpdated`].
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
/// Task 8's debt repayment: this used to tag every event with a fabricated
/// `(PaneSide::Left, TabId::new(0))` purely to satisfy `to_api_event`'s wire
/// shape — a real hazard, since `TabId(0)` is a value a real `Workspace`
/// can genuinely mint, so a fabricated one was indistinguishable from a live
/// tab. `ws.events()` now yields REAL `TaggedEvent`s from a real `Workspace`;
/// this filters that stream down to the left pane's own tab (see
/// [`active_tab_id`]'s doc comment for why a right-pane watcher exists at
/// all here) instead of fabricating anything.
pub fn run_watch_local(os_path: &Path, take: Option<u64>) -> Result<(), CliError> {
    let (ws, ctx) = open_workspace_pair(os_path)?;
    let target_tab = active_tab_id(&ws, &ctx, PaneSide::Left)?;
    let events = ws.events();

    let mut printed: u64 = 0;
    loop {
        if take.is_some_and(|limit| printed >= limit) {
            return Ok(());
        }
        let Ok(tagged) = events.recv() else {
            // Sender-side disconnect: every tab's session (and its worker
            // threads) would have to be dropped for that, which can't
            // happen while `ws` is still alive in this stack frame — kept
            // as a graceful exit rather than a panic regardless, since a
            // channel's `Err` should never crash a caller.
            return Ok(());
        };
        if tagged.side != PaneSide::Left || tagged.tab != target_tab {
            // The right pane's own (unaddressed, but genuinely live) watcher
            // on the same directory — see `active_tab_id`'s doc comment.
            continue;
        }
        // Exhaustive `match`, not `if let` (fix-round brief finding 8):
        // `to_api_event` only ever produces `Some(ListingUpdated)` for a
        // `Listing` event today, so an `if let` silently drops anything else
        // without incrementing `printed` — harmless while that holds, but a
        // future second variant would turn `--take N` into a silent hang
        // instead of a compile error demanding this match be updated.
        match to_api_event(tagged) {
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

/// One line of a `helm-cli workspace` scripted session — see [`run_workspace`].
#[derive(Debug, Clone, PartialEq)]
enum Directive {
    /// `exec <command-id>` / `exec <command-id> <json>`: dispatch a
    /// registered command through `Command::Execute`.
    Exec { id: String, args: serde_json::Value },
    /// `query window <pane>`: print the pane's active tab's window, one
    /// entry name per line.
    QueryWindow { pane: PaneSide },
    /// `query selection <pane>`: print `selection: <name> <name> …` (sorted)
    /// or `selection: (none)`.
    QuerySelection { pane: PaneSide },
    /// `query cursor <pane>`: print `cursor: <name>` or `cursor: (none)`.
    QueryCursor { pane: PaneSide },
}

fn parse_pane(text: &str) -> Result<PaneSide, CliError> {
    match text {
        "left" => Ok(PaneSide::Left),
        "right" => Ok(PaneSide::Right),
        other => Err(CliError::Msg(format!(
            "unknown pane `{other}` (expected `left` or `right`)"
        ))),
    }
}

/// Parse one non-empty, already-trimmed stdin line of a `helm-cli workspace`
/// session into a [`Directive`] — see [`run_workspace`] for the grammar.
fn parse_directive(line: &str) -> Result<Directive, CliError> {
    let mut head = line.splitn(2, char::is_whitespace);
    let keyword = head.next().unwrap_or("");
    let rest = head.next().unwrap_or("").trim();
    match keyword {
        "exec" => {
            let mut it = rest.splitn(2, char::is_whitespace);
            let id = it.next().unwrap_or("").trim().to_string();
            if id.is_empty() {
                return Err(CliError::Msg(format!(
                    "malformed `exec` directive (no command id): {line:?}"
                )));
            }
            let json_text = it.next().unwrap_or("").trim();
            let args = if json_text.is_empty() {
                serde_json::Value::Null
            } else {
                serde_json::from_str(json_text).map_err(|e| {
                    CliError::Msg(format!(
                        "invalid JSON args for `{id}`: {e} (got `{json_text}`)"
                    ))
                })?
            };
            Ok(Directive::Exec { id, args })
        }
        "query" => {
            let mut it = rest.splitn(2, char::is_whitespace);
            let sub = it.next().unwrap_or("");
            let pane = parse_pane(it.next().unwrap_or("").trim())?;
            match sub {
                "window" => Ok(Directive::QueryWindow { pane }),
                "selection" => Ok(Directive::QuerySelection { pane }),
                "cursor" => Ok(Directive::QueryCursor { pane }),
                other => Err(CliError::Msg(format!(
                    "unknown query `{other}` (expected `window`, `selection`, or `cursor`)"
                ))),
            }
        }
        other => Err(CliError::Msg(format!(
            "unknown directive `{other}` (expected `exec` or `query`): {line:?}"
        ))),
    }
}

/// `tab`'s window through `Query::ListWindow`, resolved via
/// [`active_tab_id`] first — the shared read every `query` directive in
/// [`run_workspace`] builds on.
fn window_for_pane(
    ws: &Workspace,
    ctx: &DispatchContext,
    pane: PaneSide,
) -> Result<WindowResult, CliError> {
    let tab = active_tab_id(ws, ctx, pane)?;
    let result = handle_query(
        Some(ws),
        &ctx.registry,
        &ctx.keymap,
        Query::ListWindow {
            tab,
            offset: 0,
            len: u32::MAX,
        },
    )
    .map_err(|e| CliError::Msg(describe_api_error(&e)))?;
    match result {
        QueryResult::Window(window) => Ok(window),
        other => {
            unreachable!("Query::ListWindow always answers with QueryResult::Window, got {other:?}")
        }
    }
}

/// Run a scripted `helm-cli workspace --root <DIR>` session (Tasks 8.1-8.3):
/// open one real [`Workspace`] with both panes' initial tab at `root`, then
/// read newline-delimited directives from `input` against it, one line at a
/// time, printing as each query runs:
///
/// - `exec <command-id>` / `exec <command-id> <json>` — dispatch a
///   registered command through `Command::Execute`. On success, waits
///   (bounded) for every currently open tab to finish enumerating before the
///   next directive runs, so a `query` right after (e.g. after `nav.enter`
///   or `tab.new`) never races a still-landing enumeration.
/// - `query window <pane>` — one entry name per line (the existing `ls`
///   format).
/// - `query selection <pane>` — `selection: <name> <name> …` sorted, or
///   `selection: (none)`.
/// - `query cursor <pane>` — `cursor: <name>`, or `cursor: (none)` when
///   absent (unset, or filtered out of the active view).
///
/// Every directive goes through `helm_core::dispatch` (`Command::Execute`,
/// `Query::Workspace`, `Query::ListWindow`) — see [`active_tab_id`] for why
/// even a per-pane "the active tab" lookup is resolved through
/// `Query::Workspace` rather than reaching into `Workspace` internals. A
/// failing directive (an unknown command id, an unwired command, an
/// out-of-range `cursor.to`, …) stops the session immediately and returns
/// the [`describe_api_error`]-formatted [`ApiError`] as this process's
/// error — exit non-zero, naming the offending target.
pub fn run_workspace(root: &Path, input: impl BufRead) -> Result<(), CliError> {
    let (mut ws, ctx) = open_workspace_pair(root)?;
    wait_workspace_ready(&ws, &ctx)?;

    for line in input.lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        match parse_directive(trimmed)? {
            Directive::Exec { id, args } => {
                handle_command(&mut ws, &ctx.registry, Command::Execute { id, args })
                    .map_err(|e| CliError::Msg(describe_api_error(&e)))?;
                wait_workspace_ready(&ws, &ctx)?;
            }
            Directive::QueryWindow { pane } => {
                let window = window_for_pane(&ws, &ctx, pane)?;
                print!("{}", format_window(&window));
            }
            Directive::QuerySelection { pane } => {
                let window = window_for_pane(&ws, &ctx, pane)?;
                let mut names: Vec<&str> = window
                    .rows
                    .iter()
                    .filter(|row| row.selected)
                    .map(|row| row.name.as_str())
                    .collect();
                names.sort_unstable();
                if names.is_empty() {
                    println!("selection: (none)");
                } else {
                    println!("selection: {}", names.join(" "));
                }
            }
            Directive::QueryCursor { pane } => {
                let window = window_for_pane(&ws, &ctx, pane)?;
                let name = window
                    .cursor_index
                    .and_then(|idx| window.rows.get(idx as usize))
                    .map(|row| row.name.as_str());
                match name {
                    Some(name) => println!("cursor: {name}"),
                    None => println!("cursor: (none)"),
                }
            }
        }
    }
    Ok(())
}

/// Resolve one chord against the shipped default keymap and print the
/// resolved command id (Task 8.4) — `"no binding"` for an unbound chord
/// (never an error: the keymap spec is explicit that an unbound chord
/// "returns no command and raises no error") and `"pending"` for a chord
/// that is a proper prefix of a longer binding (the shipped default map has
/// none today, but the shape is handled rather than assumed away).
///
/// Boundary-review follow-up: `Query::ResolveChord` now exists on the wire
/// specifically because chord resolution had none — `helm-api`'s `Query`
/// enum had no keymap-related variant at all, so the keymap spec's "a
/// frontend forwards keys, it MUST NOT map them to behavior itself" rule
/// couldn't actually be obeyed over a real transport (there was no query TO
/// ask). This now dispatches through `handle_query` with `workspace: None`
/// — chord resolution depends only on the active keymap, not any open
/// directory — sending a length-1 `sequence` (this subcommand only ever
/// resolves one chord at a time; `Query::ResolveChord` itself accepts a
/// growing sequence for multi-key prefix chords, see its doc comment).
pub fn run_keymap_resolve(chord_text: &str) -> Result<String, CliError> {
    let ctx = DispatchContext::new()?;
    let result = handle_query(
        None,
        &ctx.registry,
        &ctx.keymap,
        Query::ResolveChord {
            sequence: vec![chord_text.to_string()],
        },
    )
    .map_err(|e| CliError::Msg(describe_api_error(&e)))?;
    let resolution = match result {
        QueryResult::ChordResolution(resolution) => resolution,
        other => unreachable!(
            "Query::ResolveChord always answers with QueryResult::ChordResolution, got {other:?}"
        ),
    };
    let line = match resolution {
        ChordResolution::Command { id, .. } => id,
        ChordResolution::Pending => "pending".to_string(),
        ChordResolution::Unbound => "no binding".to_string(),
    };
    Ok(format!("{line}\n"))
}

/// List every registered command's id and current binding(s), optionally
/// narrowed by a fuzzy subsequence query (Task 8.5).
///
/// Boundary-review follow-up: `Query::Commands` now carries the fuzzy
/// `query` itself (there was no wire representation for "narrow the
/// registry by this subsequence" at all before) AND `handle_query` accepts
/// `workspace: None` for it (registry metadata has nothing to do with any
/// open directory, so this subcommand never fabricates a throwaway,
/// directory-watching `Workspace` just to satisfy an unrelated parameter).
///
/// A second, later follow-up closed the remaining gap: [`CommandInfo::bindings`]
/// now carries EVERY chord a command is bound at (not a single catalog
/// hint), so this function renders the wire response directly and touches
/// `ctx.keymap` for NOTHING — it exists solely to satisfy `handle_query`'s
/// required parameter (unused by the `Commands` arm), passed straight
/// through without this function ever calling `Keymap::bindings` itself.
/// That is the check that proves the gap is closed: a remote frontend with
/// no local `Keymap` to cross-reference gets the exact same answer this CLI
/// prints, from the exact same wire payload.
pub fn run_commands_list(query: Option<&str>) -> Result<String, CliError> {
    let ctx = DispatchContext::new()?;

    let result = handle_query(
        None,
        &ctx.registry,
        &ctx.keymap,
        Query::Commands {
            query: query.map(str::to_owned),
        },
    )
    .map_err(|e| CliError::Msg(describe_api_error(&e)))?;
    let metas = match result {
        QueryResult::Commands(metas) => metas,
        other => {
            unreachable!("Query::Commands always answers with QueryResult::Commands, got {other:?}")
        }
    };

    let mut out = String::new();
    for meta in metas {
        if meta.bindings.is_empty() {
            out.push_str(&format!("{} (unbound)\n", meta.id));
        } else {
            out.push_str(&format!("{} {}\n", meta.id, meta.bindings.join(" ")));
        }
    }
    Ok(out)
}

/// Enumerate mounted drives/mount roots via `helm-platform`, one root per
/// line.
///
/// Predates `helm-api` entirely — there is no wire-level drives/mounts
/// concept (`Query` has no such variant), and `MountTable` (the `helm-vfs`
/// type the real local-disk `ls`/`sort`/`filter`/`watch` resolve paths
/// through) exposes no public enumeration of its own mounts, only
/// `resolve`. `helm_platform::drives::DriveCache` is the actual source of
/// truth `MountTable::platform_local` itself builds from, so this calls it
/// directly rather than inventing a resolve-every-plausible-root workaround
/// through `MountTable`.
pub fn run_drives() -> Result<String, CliError> {
    let snapshot = helm_platform::drives::DriveCache::native().read();
    let mut out = String::new();
    for entry in &snapshot.entries {
        out.push_str(&entry.root.display().to_string());
        out.push('\n');
    }
    for err in &snapshot.errors {
        // Degrades rather than fails the process (`DriveSnapshot`'s own
        // contract: a single unqueryable candidate must not discard the
        // ones that did enumerate) — still surfaced, not silently dropped.
        eprintln!("warning: {err}");
    }
    Ok(out)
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
///
/// `#[cfg(feature = "dev-fixtures")]`: boundary-review follow-up moved
/// `ls`/`sort`/`filter`/`workspace`'s readiness wait onto
/// [`WindowResult::complete`] (via [`wait_workspace_ready`]) instead of this
/// bare-`ListingSession` poll, so `bench` (also `dev-fixtures`-gated) is now
/// this function's only remaining caller — it measures the engine's raw
/// enumerate cost directly against a `ListingSession`, deliberately outside
/// `Workspace`/dispatch (see this module's doc comment).
#[cfg(feature = "dev-fixtures")]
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
