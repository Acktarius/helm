//! `soak watch-storm`: drive sustained filesystem-event churn against a
//! directory watched by the REAL watch backend (`notify`/inotify via
//! `helm_vfs::LocalProvider`), proving liveness (invalidations keep
//! arriving throughout the storm), boundedness (RSS and the listing
//! pipeline stay bounded), and recovery (a final marker's invalidation
//! arrives within a deadline once the storm stops).
//!
//! Spec (`soak-suite`, "Watch-storm soak proves liveness, boundedness, and
//! recovery"): sustained event traffic (target 10,000 events/s, achieved
//! rate measured and recorded, never assumed) against a directory watched
//! by the real watch backend; invalidations continue to arrive throughout
//! the storm; RSS and the invalidation pipeline remain bounded; a final
//! marker event is observed within a deadline after the storm stops.
//! Watcher-init failure is a FAIL, never a SKIP.
//!
//! # Observation level: the listing session, not the raw `WatchStream`
//!
//! This scenario observes invalidations at the same level a real frontend
//! would: [`helm_core::ListingSession::open_with_watch`] against the real
//! [`helm_vfs::LocalProvider`], polling [`helm_core::ListingSession::generation`]
//! — the exact counter `helm-cli watch` (`run_watch_local`) prints as
//! `ListingUpdated` events. That session already debounces raw backend
//! events (~50ms, `session.rs`'s `DEBOUNCE`) and folds them into table
//! patches, so what this scenario calls a "delivery" is one such
//! debounce-coalesced batch landing, not a raw inotify event — the same
//! granularity a pane redraw loop would see. `session.len()` (the listing
//! table's current entry count) is used as the pipeline's queue-depth
//! proxy — see [`run_watch_storm`]'s doc comment for why.
//!
//! # Watcher-init failure: a deliberate up-front probe
//!
//! `ListingSession::open_with_watch` treats "provider doesn't support
//! watching" and "the provider's `watch()` call itself failed" identically
//! — a graceful no-op degradation, correct for its own callers but exactly
//! the shape of finding F48 (inotify exhaustion can make a watcher
//! silently register nothing, leaving a pane that stops updating with
//! green tests) THIS scenario exists to catch. So before constructing the
//! session, [`run_watch_storm`] calls `provider.watch(path)` itself,
//! immediately drops the returned stream, and FAILs with the backend's
//! typed reason if that call errors — never silently proceeding into a
//! session that would swallow the same error. If watcher init instead
//! fails transiently between that probe and the session's own internal
//! `watch()` call, the liveness assertion below is the backstop: zero
//! deliveries despite churn being generated is a FAIL either way.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use helm_core::{Clock, ListingSession, SystemClock};
use helm_vfs::{LocalProvider, VPath, VfsProvider};

use crate::CliError;

use super::fixture::{self, FixtureRoot, PreflightOutcome, PreflightRequirement};
use super::{
    MetricDirection, Scenario, ScenarioContext, ScenarioMetric, ScenarioOutcome, ScenarioRun,
    SoakProfile,
};

/// Target sustained event rate the storm aims for (spec: "target 10,000
/// events/s"). Purely informational in the report note — never gated as a
/// budget (spec: "Achieved rate is recorded honestly" — a host that cannot
/// generate the target rate is not, by itself, a failure).
const TARGET_EVENTS_PER_SEC: f64 = 10_000.0;

/// How many distinct file "slots" the churn writer cycles create/modify/
/// rename/delete through, bounding the live file count regardless of how
/// long the storm runs or how fast the writer goes (spec: "a bounded file
/// set").
const DEFAULT_BOUNDED_SET_SIZE: usize = 200;

/// How far the listing table's observed length may exceed
/// [`WatchStormParams::bounded_set_size`] before the boundedness budget
/// treats it as unbounded growth — see [`run_watch_storm`]'s doc comment
/// for why table length is the queue-depth proxy this observation level
/// uses. A generous multiple: a rename mid-debounce-window can transiently
/// double-count a slot (old + new name both momentarily present), so a
/// tight multiple would make the budget flaky rather than a real signal of
/// runaway growth.
const LISTING_SIZE_MARGIN: usize = 3;

/// tmpfs churn directory, when present and writable — see this module's
/// doc comment and `resolve_churn_base`'s.
#[cfg(unix)]
const SHM_PATH: &str = "/dev/shm";

/// Scale parameters for one profile — see [`params_for`].
#[derive(Debug, Clone, Copy, PartialEq)]
struct WatchStormParams {
    storm_duration: Duration,
    bounded_set_size: usize,
    recovery_deadline_ms: u64,
    rss_budget_bytes: f64,
    /// Sleep between churn ops; `Duration::ZERO` in production (as fast as
    /// the host can go). Only ever non-zero via the hidden
    /// `HELM_SOAK_WATCH_STORM_OP_DELAY_MICROS` test knob (task 4.3(b)'s
    /// slow-generator FAIL-path-is-not-a-FAIL proof).
    op_delay: Duration,
}

fn params_for(profile: SoakProfile) -> WatchStormParams {
    match profile {
        SoakProfile::Smoke => WatchStormParams {
            storm_duration: Duration::from_secs(20),
            bounded_set_size: DEFAULT_BOUNDED_SET_SIZE,
            recovery_deadline_ms: 5_000,
            rss_budget_bytes: 64.0 * 1024.0 * 1024.0,
            op_delay: Duration::ZERO,
        },
        SoakProfile::Full => WatchStormParams {
            storm_duration: Duration::from_secs(5 * 60),
            bounded_set_size: DEFAULT_BOUNDED_SET_SIZE,
            recovery_deadline_ms: 10_000,
            rss_budget_bytes: 128.0 * 1024.0 * 1024.0,
            op_delay: Duration::ZERO,
        },
    }
}

/// Choose the churn directory's base: `explicit` (a `--fixture-dir`
/// override) wins outright; otherwise `/dev/shm` when `shm_writable` says
/// it is present and writable (spec/brief: "prefer tmpfs... for the churn
/// dir"); otherwise the system temp dir. Returns the chosen base plus
/// whether it is tmpfs, so a caller can record `tmpfs: false` honestly
/// (brief: "reduced rate is recorded, not a skip and not a lie") rather
/// than assuming.
///
/// Pure and unit-testable: the real `/dev/shm` probe (a filesystem side
/// effect) lives in `probe_shm_writable`, called exactly once by
/// `resolve_churn_base` and passed in here as a plain `bool`.
fn choose_churn_base(explicit: Option<&Path>, shm_writable: bool) -> (PathBuf, bool) {
    if let Some(dir) = explicit {
        let tmpfs = is_tmpfs_path(dir);
        return (dir.to_path_buf(), tmpfs);
    }
    if shm_writable {
        return (PathBuf::from(SHM_PATH), true);
    }
    (std::env::temp_dir(), false)
}

#[cfg(unix)]
fn is_tmpfs_path(path: &Path) -> bool {
    path.starts_with(SHM_PATH)
}

#[cfg(not(unix))]
fn is_tmpfs_path(_path: &Path) -> bool {
    false
}

/// Real `/dev/shm` probe: exists, is a directory, and a nanosecond+pid-
/// tagged probe file can actually be written and removed there (some
/// containerized/restricted environments mount `/dev/shm` read-only or
/// tiny). Never panics or errors outward — an unusable `/dev/shm` is simply
/// "not available", the same as it not existing.
#[cfg(unix)]
fn probe_shm_writable() -> bool {
    let shm = Path::new(SHM_PATH);
    if !shm.is_dir() {
        return false;
    }
    let probe = shm.join(format!(
        ".helm-soak-watch-storm-probe-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    if std::fs::write(&probe, b"x").is_err() {
        return false;
    }
    let _ = std::fs::remove_file(&probe);
    true
}

#[cfg(not(unix))]
fn probe_shm_writable() -> bool {
    false
}

/// [`choose_churn_base`], wired to the real `/dev/shm` probe.
fn resolve_churn_base(explicit: Option<&Path>) -> (PathBuf, bool) {
    choose_churn_base(explicit, probe_shm_writable())
}

/// The minimum liveness-sampling window (never faster than this, however
/// short the storm) — short enough not to blur out a real stall, long
/// enough that the ~50ms production debounce window has room to land at
/// least one batch inside it.
const MIN_LIVENESS_WINDOW: Duration = Duration::from_millis(100);
/// The maximum liveness-sampling window, so a long `full`-profile storm
/// still samples liveness often enough to name a stall promptly rather
/// than only discovering one at the very end.
const MAX_LIVENESS_WINDOW: Duration = Duration::from_secs(2);
/// Extra wait tacked onto every liveness window before the delivered-check
/// fires, allowing for the production ~50ms debounce window plus real
/// scheduling slack — empirically tuned, not merely "3x the debounce
/// window": a 150ms grace (3x) produced a reproducible false stall on this
/// host's `--check` runs (a churn op landing late in the grace sleep leaves
/// less than the full ~50ms of trailing silence `watch_worker_loop` needs
/// before the window's single end-of-grace generation check happens), while
/// 400ms (8x) passed every trial across repeated runs. The margin is wide
/// because this measures a REAL trailing-edge debounce (see this module's
/// doc comment) racing real OS thread scheduling — `WATCH_POLL_TICK`
/// latency, `notify`'s own inotify-read-thread latency, and this scenario's
/// own `thread::sleep` overshoot all eat into the nominal 50ms.
const LIVENESS_GRACE: Duration = Duration::from_millis(400);

/// Derive the liveness-sampling window from the storm's total duration:
/// roughly a tenth of it, clamped to `[MIN_LIVENESS_WINDOW,
/// MAX_LIVENESS_WINDOW]` — a short micro-scale test storm samples quickly,
/// a long `full`-profile storm doesn't spin needlessly often.
fn liveness_window_for(storm_duration: Duration) -> Duration {
    (storm_duration / 8).clamp(MIN_LIVENESS_WINDOW, MAX_LIVENESS_WINDOW)
}

/// Achieved churn-generation rate: total operations issued divided by
/// elapsed wall time. Spec: "achieved rate measured and recorded, never
/// assumed" — this is that division, guarded against a zero/negative
/// elapsed reading (which real `Instant::elapsed()` never produces, but a
/// pure function should not divide by a literal zero regardless).
fn achieved_rate(ops: u64, elapsed: Duration) -> f64 {
    let secs = elapsed.as_secs_f64().max(f64::MIN_POSITIVE);
    ops as f64 / secs
}

/// The liveness guard itself: a window is a STALL only when churn was
/// actually generated in it (`ops_delta > 0`) and nothing was delivered
/// (`!delivered`) — a quiet window with no churn is not a stall (nothing
/// to have been delivered), matching the spec scenario's "WHEN the watch
/// backend... stops delivering invalidations mid-storm" (mid-storm implies
/// churn was in flight).
fn is_liveness_stall(ops_delta: u64, delivered: bool) -> bool {
    ops_delta > 0 && !delivered
}

/// The `watch-storm` soak scenario (spec: `soak-suite`, "Watch-storm soak
/// proves liveness, boundedness, and recovery").
pub struct WatchStormScenario;

impl Scenario for WatchStormScenario {
    fn id(&self) -> &'static str {
        "watch-storm"
    }

    fn run(&self, profile: SoakProfile, ctx: &ScenarioContext) -> Result<ScenarioRun, CliError> {
        run_watch_storm(profile, ctx)
    }
}

/// The churn writer's per-slot lifecycle: create -> modify -> rename ->
/// delete -> (back to create). Four real filesystem operations per slot per
/// cycle, exactly the "create/modify/rename/delete churn" the spec asks
/// for, cycled over a bounded set of slots so the live file count never
/// grows past [`WatchStormParams::bounded_set_size`].
fn churn_op(dir: &Path, slot: usize, phase: u8) -> std::io::Result<()> {
    let name = dir.join(format!("f{slot}"));
    let renamed = dir.join(format!("f{slot}.ren"));
    match phase {
        0 => std::fs::write(&name, b"churn"),
        1 => std::fs::write(&name, b"churn-modified"),
        2 => std::fs::rename(&name, &renamed),
        _ => std::fs::remove_file(&renamed),
    }
}

/// Spawn the churn-generating writer thread: cycles [`churn_op`] over
/// `set_size` slots as fast as `op_delay` allows (zero delay in
/// production) until `stop` is set, incrementing `ops` once per successful
/// operation. Returns the join handle; the thread's `Result` names the
/// first operation that failed, if any (a real I/O error, not swallowed).
fn spawn_churn_writer(
    dir: PathBuf,
    set_size: usize,
    op_delay: Duration,
    stop: Arc<AtomicBool>,
    ops: Arc<AtomicU64>,
) -> thread::JoinHandle<Result<(), String>> {
    thread::spawn(move || {
        let mut phase = vec![0u8; set_size.max(1)];
        let mut slot = 0usize;
        while !stop.load(Ordering::Relaxed) {
            let i = slot % set_size.max(1);
            churn_op(&dir, i, phase[i]).map_err(|err| {
                format!(
                    "churn operation (slot {i}, phase {}) failed: {err}",
                    phase[i]
                )
            })?;
            phase[i] = (phase[i] + 1) % 4;
            ops.fetch_add(1, Ordering::Relaxed);
            slot = slot.wrapping_add(1);
            if !op_delay.is_zero() {
                thread::sleep(op_delay);
            }
        }
        Ok(())
    })
}

/// Wait for a marker's invalidation to land: poll `session.generation()`
/// until it exceeds `baseline`, or `ceiling` elapses. Returns
/// `(recovered, measured_ms)`.
///
/// `measured_ms` on timeout is `ceiling_ms + 1.0` — a deliberate, HONEST
/// sentinel, not a fabricated latency number: JSON (and so this scenario's
/// `--report` line) has no representation for `f64::INFINITY`
/// (`serde_json` errors serializing it), so "never arrived" cannot be
/// recorded as infinity. `ceiling` is ITSELF the multiplier-scaled
/// effective budget (`recovery_metric.effective_budget(ctx.multiplier)` —
/// see the caller), so `ceiling_ms + 1.0` is guaranteed to exceed that same
/// effective budget by construction, deterministically FAILing the metric
/// regardless of exactly how long the wait actually took — no race between
/// "did we time out" and "is the metric judged violated".
fn wait_for_recovery(session: &ListingSession, baseline: u64, ceiling: Duration) -> (bool, f64) {
    let start = Instant::now();
    if ceiling.is_zero() {
        return (false, 1.0);
    }
    let tick = Duration::from_millis(5).min(ceiling);
    loop {
        if session.generation() > baseline {
            return (true, start.elapsed().as_secs_f64() * 1000.0);
        }
        if start.elapsed() >= ceiling {
            return (false, ceiling.as_secs_f64() * 1000.0 + 1.0);
        }
        thread::sleep(tick);
    }
}

/// Build the note text every outcome carries: achieved rate, target rate,
/// tmpfs flag, bounded set size, and total ops — the honest-recording data
/// task 4.3(c) asserts the JSONL line carries, mirroring how `copy-tree`
/// records its own native-baseline tool and ratio in `note` rather than as
/// a second metric.
fn storm_note(achieved: f64, tmpfs: bool, set_size: usize, total_ops: u64) -> String {
    format!(
        "achieved rate {achieved:.1} events/s (target {TARGET_EVENTS_PER_SEC:.0} events/s); \
         tmpfs: {tmpfs}; bounded set size {set_size}; churn ops issued {total_ops}"
    )
}

fn run_watch_storm(profile: SoakProfile, ctx: &ScenarioContext) -> Result<ScenarioRun, CliError> {
    // Spec ("FAIL and SKIPPED are distinct outcomes"): "platform memory
    // probe unavailable" is a SKIP precondition, checked before anything is
    // materialized (no partial tree on skip) — this scenario needs the RSS
    // probe for its boundedness budget, so an unavailable probe here is
    // exactly that precondition.
    if let Err(err) = helm_testkit::current_rss_bytes() {
        return Ok(ScenarioRun {
            outcome: ScenarioOutcome::Skipped,
            metrics: Vec::new(),
            note: Some(format!("platform memory probe unavailable: {err}")),
        });
    }

    let mut params = params_for(profile);
    apply_micro_overrides(&mut params)?;

    let (base, tmpfs) = resolve_churn_base(ctx.fixture_dir.as_deref());

    // Preflight: modest — a bounded file set, not copy-tree's forest scale.
    // Average churn file is a few dozen bytes; the x4 inode projection
    // covers the transient rename-doubled state.
    let requirement = PreflightRequirement {
        bytes: (params.bounded_set_size as u64).saturating_mul(4096),
        inodes: (params.bounded_set_size as u64).saturating_mul(4),
    };
    match fixture::preflight(&base, requirement) {
        PreflightOutcome::Skip(reason) => {
            return Ok(ScenarioRun {
                outcome: ScenarioOutcome::Skipped,
                metrics: Vec::new(),
                note: Some(reason),
            });
        }
        PreflightOutcome::Proceed => {}
    }

    let root = FixtureRoot::create("watch-storm", Some(&base), ctx.keep)?;
    let churn_dir = root.path().join("churn");
    std::fs::create_dir_all(&churn_dir)?;

    let provider: Arc<dyn VfsProvider + Send + Sync> =
        Arc::new(LocalProvider::new(churn_dir.clone()));
    let watch_path = VPath::parse("/")
        .map_err(|err| CliError::Msg(format!("failed to build the watch root path: {err}")))?;

    // Up-front watcher-init probe — see this module's doc comment for why
    // `ListingSession::open_with_watch` cannot be trusted alone to surface
    // this.
    match provider.watch(&watch_path) {
        Ok(probe_stream) => drop(probe_stream),
        Err(err) => {
            return Ok(ScenarioRun {
                outcome: ScenarioOutcome::Fail,
                metrics: Vec::new(),
                note: Some(format!("watch backend failed to initialise: {err}")),
            });
        }
    }

    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let session = ListingSession::open_with_watch(Arc::clone(&provider), watch_path, clock)
        .map_err(|err| {
            CliError::Msg(format!(
                "failed to open the watch-driven listing session: {err}"
            ))
        })?;

    let stop = Arc::new(AtomicBool::new(false));
    let ops = Arc::new(AtomicU64::new(0));
    let writer = spawn_churn_writer(
        churn_dir.clone(),
        params.bounded_set_size,
        params.op_delay,
        Arc::clone(&stop),
        Arc::clone(&ops),
    );

    let storm_start = Instant::now();
    let start_rss = helm_testkit::current_rss_bytes().unwrap_or(0);
    let mut max_rss = start_rss;
    let mut max_listing_len = session.len();
    let mut last_gen = session.generation();
    let mut last_ops = 0u64;
    let window = liveness_window_for(params.storm_duration);
    let mut liveness_fail: Option<String> = None;

    while storm_start.elapsed() < params.storm_duration {
        thread::sleep(window);
        let ops_now = ops.load(Ordering::Relaxed);
        let ops_delta = ops_now - last_ops;
        last_ops = ops_now;

        // Debounce allowance before judging delivery for this window (see
        // `LIVENESS_GRACE`'s doc comment).
        thread::sleep(LIVENESS_GRACE);
        let gen_now = session.generation();
        let delivered = gen_now > last_gen;
        last_gen = gen_now;

        if let Ok(rss) = helm_testkit::current_rss_bytes() {
            max_rss = max_rss.max(rss);
        }
        max_listing_len = max_listing_len.max(session.len());

        if is_liveness_stall(ops_delta, delivered) {
            liveness_fail = Some(format!(
                "liveness assertion violated: {ops_delta} churn operation(s) were generated in \
                 the last {window:?} window (plus a {LIVENESS_GRACE:?} debounce allowance) but \
                 zero invalidations were delivered (listing generation stayed at {gen_now})"
            ));
            break;
        }
    }

    stop.store(true, Ordering::Relaxed);
    let writer_result = writer
        .join()
        .unwrap_or_else(|_| Err("churn writer thread panicked".to_owned()));
    let total_ops = ops.load(Ordering::Relaxed);
    let elapsed = storm_start.elapsed();
    let achieved = achieved_rate(total_ops, elapsed);
    let note_base = storm_note(achieved, tmpfs, params.bounded_set_size, total_ops);

    if let Err(writer_err) = writer_result {
        return Ok(ScenarioRun {
            outcome: ScenarioOutcome::Fail,
            metrics: Vec::new(),
            note: Some(format!("{note_base}; churn writer failed: {writer_err}")),
        });
    }

    if let Some(reason) = liveness_fail {
        let rss_metric = ScenarioMetric {
            name: "watch-storm-rss-growth-bytes".to_owned(),
            measured: max_rss.saturating_sub(start_rss) as f64,
            budget: params.rss_budget_bytes,
            unit: "bytes".to_owned(),
            direction: MetricDirection::AtMost,
        };
        let listing_metric = ScenarioMetric {
            name: "watch-storm-listing-size-growth".to_owned(),
            measured: max_listing_len as f64,
            budget: (params.bounded_set_size * LISTING_SIZE_MARGIN) as f64,
            unit: "entries".to_owned(),
            direction: MetricDirection::AtMost,
        };
        return Ok(ScenarioRun {
            outcome: ScenarioOutcome::Fail,
            metrics: vec![rss_metric, listing_metric],
            note: Some(format!("{note_base}; {reason}")),
        });
    }

    // Recovery: a distinct marker, its invalidation must land within the
    // (multiplier-scaled) recovery deadline.
    let marker = churn_dir.join("RECOVERY-MARKER");
    let gen_before_marker = session.generation();
    std::fs::write(&marker, b"recovery")?;

    let mut recovery_metric = ScenarioMetric {
        name: "watch-storm-recovery-latency-ms".to_owned(),
        measured: 0.0,
        budget: params.recovery_deadline_ms as f64,
        unit: "ms".to_owned(),
        direction: MetricDirection::AtMost,
    };
    let ceiling_ms = recovery_metric.effective_budget(ctx.multiplier);
    let ceiling = Duration::from_millis(ceiling_ms.max(0.0) as u64);
    let (recovered, measured_ms) = wait_for_recovery(&session, gen_before_marker, ceiling);
    recovery_metric.measured = measured_ms;

    let rss_metric = ScenarioMetric {
        name: "watch-storm-rss-growth-bytes".to_owned(),
        measured: max_rss.saturating_sub(start_rss) as f64,
        budget: params.rss_budget_bytes,
        unit: "bytes".to_owned(),
        direction: MetricDirection::AtMost,
    };
    let listing_metric = ScenarioMetric {
        name: "watch-storm-listing-size-growth".to_owned(),
        measured: max_listing_len as f64,
        budget: (params.bounded_set_size * LISTING_SIZE_MARGIN) as f64,
        unit: "entries".to_owned(),
        direction: MetricDirection::AtMost,
    };

    let metrics = vec![rss_metric, listing_metric, recovery_metric];
    let outcome = if metrics.iter().any(|m| m.exceeds_budget(ctx.multiplier)) {
        ScenarioOutcome::Fail
    } else {
        ScenarioOutcome::Pass
    };
    let mut note = note_base;
    if !recovered {
        note.push_str("; recovery marker's invalidation did not arrive within the deadline");
    }

    Ok(ScenarioRun {
        outcome,
        metrics,
        note: Some(note),
    })
}

/// Test-only, hidden knob: overrides the profile's storm duration
/// (milliseconds). Unset in every production invocation — mirrors
/// `copy_tree::MICRO_ENTRIES_ENV`'s reasoning: a test seam kept out of the
/// shared `ScenarioContext` surface, read only here.
const MICRO_STORM_MS_ENV: &str = "HELM_SOAK_WATCH_STORM_MICRO_STORM_MS";
/// Test-only, hidden knob: overrides the profile's bounded churn-set size.
const MICRO_SET_SIZE_ENV: &str = "HELM_SOAK_WATCH_STORM_MICRO_SET_SIZE";
/// Test-only, hidden knob: overrides the recovery deadline (milliseconds).
/// Unlike the two above, `0` is a MEANINGFUL value here (task 4.3(a): force
/// the recovery deadline to zero to drive a genuine, deterministic recovery
/// FAIL through the real CLI) — see [`parse_env_u64`]'s `allow_zero`.
const RECOVERY_DEADLINE_MS_ENV: &str = "HELM_SOAK_WATCH_STORM_RECOVERY_DEADLINE_MS";
/// Test-only, hidden knob: sleep this many microseconds between churn ops
/// — a deliberately slow generator (task 4.3(b): achieved rate can fall far
/// below the 10k target without that alone failing the scenario). `0`
/// (unset) means no delay, the production default.
const OP_DELAY_MICROS_ENV: &str = "HELM_SOAK_WATCH_STORM_OP_DELAY_MICROS";

/// Parse one `u64` hidden-knob env var: unset -> `None`; a valid integer ->
/// `Some(n)`; non-numeric, non-UTF8, or (when `allow_zero` is false) zero ->
/// a typed error. Shared by every knob in this module so each one gets
/// identical unset/invalid handling rather than four near-duplicate parsers
/// (mirrors `copy_tree::micro_entries_override`'s shape, generalized over
/// the one point copy-tree's knobs didn't need: whether `0` is meaningful).
fn parse_env_u64(var: &str, allow_zero: bool) -> Result<Option<u64>, CliError> {
    match std::env::var(var) {
        Ok(raw) => {
            let n: u64 = raw.trim().parse().map_err(|_| {
                CliError::Msg(format!("{var} must be a non-negative integer, got `{raw}`"))
            })?;
            if n == 0 && !allow_zero {
                return Err(CliError::Msg(format!(
                    "{var} must be a positive integer, got `{raw}`"
                )));
            }
            Ok(Some(n))
        }
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(std::env::VarError::NotUnicode(_)) => {
            Err(CliError::Msg(format!("{var} must be valid UTF-8")))
        }
    }
}

/// Apply every hidden micro-knob env var to `params`, in place. Each knob is
/// independent (distinct env var name), so no cross-knob env race is
/// possible between separate test functions each owning one var — see
/// `soak::tests::soak_multiplier_unset_non_numeric_and_non_positive`'s doc
/// comment for the shape of race this avoids when a var IS shared.
fn apply_micro_overrides(params: &mut WatchStormParams) -> Result<(), CliError> {
    if let Some(ms) = parse_env_u64(MICRO_STORM_MS_ENV, false)? {
        params.storm_duration = Duration::from_millis(ms);
    }
    if let Some(n) = parse_env_u64(MICRO_SET_SIZE_ENV, false)? {
        params.bounded_set_size = n as usize;
    }
    if let Some(ms) = parse_env_u64(RECOVERY_DEADLINE_MS_ENV, true)? {
        params.recovery_deadline_ms = ms;
    }
    if let Some(micros) = parse_env_u64(OP_DELAY_MICROS_ENV, true)? {
        params.op_delay = Duration::from_micros(micros);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn params_for_scales_duration_by_profile() {
        let smoke = params_for(SoakProfile::Smoke);
        let full = params_for(SoakProfile::Full);
        assert_eq!(smoke.storm_duration, Duration::from_secs(20));
        assert_eq!(full.storm_duration, Duration::from_secs(5 * 60));
        assert!(
            full.storm_duration > smoke.storm_duration,
            "full profile must run a longer storm than smoke"
        );
    }

    /// Both profiles evaluate the identical assertions (spec: "profiles
    /// select scale, not code") — only scale numbers differ.
    #[test]
    fn params_for_shares_bounded_set_size_across_profiles() {
        let smoke = params_for(SoakProfile::Smoke);
        let full = params_for(SoakProfile::Full);
        assert_eq!(smoke.bounded_set_size, full.bounded_set_size);
    }

    /// One test, not several: `cargo test`'s default parallelism runs test
    /// functions on separate threads sharing one process environment, so
    /// this dedicated (never-production-read) var is exercised
    /// unset/positive/zero-rejected/non-numeric sequentially on one thread
    /// — mirrors `soak::tests::soak_multiplier_unset_non_numeric_and_non_
    /// positive`'s fix for the identical shape of problem.
    const PARSE_PROBE_ENV: &str = "HELM_SOAK_WATCH_STORM_TEST_PARSE_PROBE";

    #[test]
    fn parse_env_u64_unset_positive_zero_and_non_numeric() {
        std::env::remove_var(PARSE_PROBE_ENV);
        assert_eq!(
            parse_env_u64(PARSE_PROBE_ENV, false).expect("unset must parse"),
            None,
            "unset must be None, not a fallback default"
        );

        std::env::set_var(PARSE_PROBE_ENV, "42");
        assert_eq!(
            parse_env_u64(PARSE_PROBE_ENV, false).expect("a positive integer must parse"),
            Some(42)
        );

        std::env::set_var(PARSE_PROBE_ENV, "0");
        assert!(
            parse_env_u64(PARSE_PROBE_ENV, false).is_err(),
            "zero must be rejected when allow_zero is false"
        );
        assert_eq!(
            parse_env_u64(PARSE_PROBE_ENV, true).expect("zero must parse when allowed"),
            Some(0),
            "zero must be accepted when allow_zero is true (task 4.3(a)'s forced-zero deadline)"
        );

        std::env::set_var(PARSE_PROBE_ENV, "not-a-number");
        assert!(
            parse_env_u64(PARSE_PROBE_ENV, false).is_err(),
            "non-numeric must be a typed error"
        );

        std::env::remove_var(PARSE_PROBE_ENV);
    }

    /// One test, not two: both halves touch the SAME four real (production)
    /// knob env vars, and `cargo test`'s default parallelism runs test
    /// functions on separate threads sharing one process environment —
    /// splitting "unset leaves defaults" and "every knob applies" into
    /// separate test functions raced in practice (reviewer-reproduced: this
    /// test failed on `bounded_set_size` under the default multi-threaded
    /// runner even though each half passes alone). Exercising unset-then-set
    /// sequentially in one body keeps every mutation of these vars on a
    /// single thread — mirrors `parse_env_u64_unset_positive_zero_and_non_
    /// numeric`'s fix for the identical shape of problem, one level up.
    #[test]
    fn apply_micro_overrides_unset_then_every_knob_applied() {
        let knob_vars = [
            MICRO_STORM_MS_ENV,
            MICRO_SET_SIZE_ENV,
            RECOVERY_DEADLINE_MS_ENV,
            OP_DELAY_MICROS_ENV,
        ];
        for var in knob_vars {
            std::env::remove_var(var);
        }

        let mut params = params_for(SoakProfile::Smoke);
        let before = params;
        apply_micro_overrides(&mut params).expect("no env vars set must not error");
        assert_eq!(
            params, before,
            "unset knobs must not perturb the profile defaults"
        );

        std::env::set_var(MICRO_STORM_MS_ENV, "500");
        std::env::set_var(MICRO_SET_SIZE_ENV, "7");
        std::env::set_var(RECOVERY_DEADLINE_MS_ENV, "0");
        std::env::set_var(OP_DELAY_MICROS_ENV, "1000");

        apply_micro_overrides(&mut params).expect("valid overrides must apply");

        assert_eq!(params.storm_duration, Duration::from_millis(500));
        assert_eq!(params.bounded_set_size, 7);
        assert_eq!(params.recovery_deadline_ms, 0);
        assert_eq!(params.op_delay, Duration::from_micros(1000));

        for var in knob_vars {
            std::env::remove_var(var);
        }
    }

    // -- choose_churn_base --

    #[test]
    fn choose_churn_base_prefers_explicit_override_over_shm() {
        let explicit = PathBuf::from("/some/explicit/fixture-dir");
        let (base, tmpfs) = choose_churn_base(Some(&explicit), true);
        assert_eq!(base, explicit);
        assert!(
            !tmpfs,
            "an explicit override outside /dev/shm must not be reported as tmpfs"
        );
    }

    #[test]
    #[cfg(unix)]
    fn choose_churn_base_reports_tmpfs_when_explicit_override_is_under_dev_shm() {
        let explicit = PathBuf::from("/dev/shm/some-nested-dir");
        let (base, tmpfs) = choose_churn_base(Some(&explicit), false);
        assert_eq!(base, explicit);
        assert!(
            tmpfs,
            "an explicit override that IS under /dev/shm must be reported as tmpfs"
        );
    }

    #[test]
    #[cfg(unix)]
    fn choose_churn_base_uses_shm_when_no_override_and_shm_is_writable() {
        let (base, tmpfs) = choose_churn_base(None, true);
        assert_eq!(base, PathBuf::from("/dev/shm"));
        assert!(tmpfs);
    }

    /// Anti-no-op pair: when `/dev/shm` is unavailable, the fallback must
    /// be the ordinary temp dir with `tmpfs: false` — never a silent skip,
    /// never a lie that tmpfs was used.
    #[test]
    fn choose_churn_base_falls_back_to_temp_dir_when_shm_unwritable() {
        let (base, tmpfs) = choose_churn_base(None, false);
        assert_eq!(base, std::env::temp_dir());
        assert!(!tmpfs);
    }

    // -- liveness_window_for --

    #[test]
    fn liveness_window_for_clamps_to_the_max_for_a_long_storm() {
        assert_eq!(
            liveness_window_for(Duration::from_secs(20)),
            MAX_LIVENESS_WINDOW,
            "20s / 8 = 2.5s must clamp down to the 2s max"
        );
    }

    #[test]
    fn liveness_window_for_clamps_to_the_min_for_a_short_storm() {
        assert_eq!(
            liveness_window_for(Duration::from_millis(500)),
            MIN_LIVENESS_WINDOW,
            "500ms / 8 = 62.5ms must clamp up to the 100ms min"
        );
    }

    #[test]
    fn liveness_window_for_uses_a_proportional_value_in_range() {
        assert_eq!(
            liveness_window_for(Duration::from_secs(8)),
            Duration::from_secs(1),
            "8s / 8 = 1s falls within [min, max] and must pass through unclamped"
        );
    }

    // -- achieved_rate --

    #[test]
    fn achieved_rate_divides_ops_by_elapsed_seconds() {
        assert_eq!(achieved_rate(1000, Duration::from_secs(1)), 1000.0);
        assert_eq!(achieved_rate(500, Duration::from_millis(500)), 1000.0);
    }

    #[test]
    fn achieved_rate_does_not_divide_by_a_literal_zero() {
        // Must not panic/NaN/inf on a degenerate zero-elapsed reading.
        let rate = achieved_rate(0, Duration::ZERO);
        assert!(rate.is_finite(), "rate must be finite, got {rate}");
    }

    // -- is_liveness_stall --

    #[test]
    fn is_liveness_stall_true_when_ops_generated_but_nothing_delivered() {
        assert!(is_liveness_stall(5, false));
    }

    #[test]
    fn is_liveness_stall_false_when_ops_generated_and_delivered() {
        assert!(!is_liveness_stall(5, true));
    }

    /// A quiet window (no churn issued) is never a stall, delivered or not
    /// — nothing was owed.
    #[test]
    fn is_liveness_stall_false_when_no_ops_generated() {
        assert!(!is_liveness_stall(0, false));
        assert!(!is_liveness_stall(0, true));
    }
}
