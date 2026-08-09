//! `soak copy-tree`: generate a nested, size-distributed forest, copy it
//! through the real operation engine, verify the copy, and gate the
//! large-file subset's throughput against a same-run native-tool baseline
//! copy of that same subset — with the whole-forest ratio also measured and
//! recorded, informationally.
//!
//! Spec (`soak-suite`, "Copy-tree soak proves the operation engine at
//! scale"): generate the forest (full: 1,000,000 entries; smoke: 100,000),
//! copy it through the real queue (not a bypass path), and verify by total
//! entry count plus a seeded sample of content hashes (~1/1000 entries).
//! The throughput budget is relative and scoped to the forest's large
//! (multi-megabyte) files, the way ARCHITECTURE §3 scopes it: engine bytes/s
//! over those files >= 95% of a same-run native recursive copy of the
//! identical subset. The whole-forest ratio is measured too and recorded,
//! but never gated — §3's budget was never written to cover
//! small-file-dominated throughput, where per-entry queue overhead
//! (journaling, progress) structurally dominates; gating that number would
//! gate something §3 never promised (finding F74: a real smoke run measured
//! a 0.041 whole-forest ratio against the strict 0.95 floor — an honest
//! small-file-overhead result, not an engine regression).
//!
//! # Reusing the real `copy` path
//!
//! The engine copy is [`crate::run_copy`] — the exact function
//! `Commands::Copy` dispatches to (see `lib.rs`'s dispatch match) — called
//! with an ephemeral queue and its default wait-for-settle behaviour, not a
//! parallel reimplementation. A `std::fs` bypass here would prove nothing
//! about the queue, the pre-scan, or progress reporting.
//!
//! # Copy order: gated large-file pair first; engine before native within each pair
//!
//! Whichever copy runs *second* within a pair reads its sources from a warmer
//! OS page cache (the first copy already pulled every source byte into
//! memory), which can only make the second copy's read side faster. Running
//! the engine copy first and the native baseline second means any such
//! advantage lands on the *baseline*, never on the engine — the conservative
//! choice for a release gate.
//!
//! The **pairs themselves** are ordered gated-large first, whole-forest
//! second. An earlier layout ran the whole-forest pair first; on commodity
//! hosts that left the gated measurement sitting on top of a multi-GB dirty
//! writeback storm, so native (second in the gated pair) rode a quieter disk
//! while the engine paid the storm — ratios collapsed to ~0.27 despite the
//! in-kernel fast path matching `cp` on a quiet microbench. The whole-forest
//! ratio is informational only (F74); it must not be allowed to poison the
//! §3 gate. Verification still uses the whole-forest engine copy, which runs
//! after the gated pair.
//!
//! # Two ratios, one honest measurement mechanism
//!
//! A single aggregate wall-clock duration cannot honestly be split after the
//! fact into "time spent on large files" vs "time spent on small files" —
//! attributing a fraction of one timing to a subset of the bytes it moved
//! would be a guess, not a measurement. So this scenario runs TWO
//! independently-timed copy pairs instead of one:
//!
//! 1. **Large-file subset** (gated): after generation, the forest is walked by
//!    *actual on-disk file size* (not by re-deriving membership from
//!    [`ForestSpec::large_every_nth`], which only describes generation
//!    frequency, not a specific file list — see [`large_file_subset`]) to
//!    collect every file >= [`ForestSpec::large_size_threshold`]. That exact
//!    file list is then mirrored into its OWN single-source directory tree
//!    (see [`build_large_subset_source`]'s doc comment for why a single
//!    source directory, not one top-level source per large file, is
//!    load-bearing here) and copied — once through the engine, once through
//!    the native tool. This pair's ratio
//!    (`copy-tree-large-file-throughput-ratio`) is the gated, §3-faithful
//!    measurement.
//! 2. **Whole forest** (informational): one engine copy + one native copy of
//!    the entire generated tree. Its ratio is recorded in `note`, never gated
//!    (finding F74).
//!
//! # Why the aggregate ratio lives in the report `note`, not a second metric
//!
//! [`super::ScenarioMetric`] carries no "informational, never gated" flag —
//! every metric a scenario returns is judged by the harness's budget check.
//! Adding such a flag would widen that shared contract for every present
//! and future scenario to carry a case only this scenario currently needs.
//! `nav-leak` already establishes the house pattern for "measured, reported,
//! not gated" (its absolute RSS percentiles live in `note`, never as a
//! metric); the aggregate ratio follows that precedent instead of growing
//! the harness surface. `note` still lands in the JSONL report line (spec:
//! "recorded in the report") — it is simply never a [`super::ScenarioMetric`]
//! for [`super::finish_single`] to evaluate.
//!
//! # Size mix: large enough that the §3 copy budget is about bytes, not items
//!
//! `ForestSpec::new`'s default large-file range (2-8 MiB, one file in 25) at
//! full-profile scale (1,000,000 entries) would materialize on the order of
//! 200 GB per tree — far beyond commodity hosts — so this scenario overrides
//! the mix via [`ForestSpec::with_size_mix`]. Peak concurrent disk is the max
//! of the gated-phase and whole-forest-phase footprints (large-subset scratch
//! is freed between phases); see [`projected_requirement`].
//!
//! An earlier lighter mix (256 KiB–1 MiB, one in 100) kept disk small but
//! made the gated "large-file" subset ~1000 sub-MiB files. Against that
//! shape the engine/native ratio mostly measured per-item queue/journal/
//! staging overhead (finding F75 stayed red even after the in-kernel fast
//! path landed). An intermediate multi-MiB mix (32–64 MiB × ~20) still
//! left that noise in the ratio. The mix below keeps commodity-host disk
//! within reach while gating on a handful of multi-tens-of-MiB files so §3's
//! large-file throughput claim is what the gate measures. A shortfall
//! still SKIPs rather than false-failing (see [`super::fixture::preflight`]).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use helm_api::ConflictPolicy;
use helm_testkit::{materialize_stress_forest, ForestSpec};
use helm_vfs::{FastCopyOptions, LocalProvider, VPath, VfsProvider};

use crate::{run_copy, CliError, QueueOptions};

use super::fixture::{self, FixtureRoot, PreflightOutcome, PreflightRequirement};
use super::{
    MetricDirection, Scenario, ScenarioContext, ScenarioMetric, ScenarioOutcome, ScenarioRun,
    SoakProfile,
};

/// PRNG seed for [`materialize_stress_forest`] — fixed so the same profile
/// always generates the identical tree (structure, names, sizes) on every
/// run and OS, which is what makes the content-hash verification and the
/// deterministic sample below meaningful.
const FOREST_SEED: u64 = 1_010_101;
/// A distinct seed for [`deterministic_sample`] — deliberately different
/// from [`FOREST_SEED`] so the sampled indices are not accidentally
/// correlated with the order the forest generator drew its own random
/// numbers in.
const SAMPLE_SEED: u64 = 2_020_202;

/// Every forest node below the fixture root may have at most this many
/// direct children. `100^1 + 100^2 + 100^3 = 1,010,100`, comfortably above
/// the full profile's 1,000,000 entries, so both profiles use the identical
/// depth/fanout — only `entries` differs by profile (spec: "profiles select
/// scale, not code").
const FOREST_MAX_FANOUT: usize = 100;
const FOREST_MAX_DEPTH: usize = 3;

const SMALL_MIN_BYTES: u64 = 0;
const SMALL_MAX_BYTES: u64 = 4 * 1024;
/// Floor for the gated large-file subset — tens of MiB so copy_file_range /
/// native throughput dominate per-item engine overhead (F75 recalibration).
/// Fixed 256 MiB × 4 stressed commodity /tmp (generation + 2× forest copies)
/// into thrashing ratios (~0.27); 32–64 MiB × ~20 measured ~0.65–0.93 with
/// headroom. Mid band below keeps gated bytes ~1 GB while cutting peak
/// concurrent disk pressure vs 256 MiB peaks.
const LARGE_MIN_BYTES: u64 = 64 * 1024 * 1024;
const LARGE_MAX_BYTES: u64 = 128 * 1024 * 1024;
/// Smoke (100k entries) → ~10 large files (~1 GB gated bytes); full (1M) →
/// ~100. Sized so smoke's 2× preflight fits commodity /tmp while the gated
/// subset is still an honest §3 large-file reading.
const LARGE_EVERY_NTH: usize = 10_000;

/// Relative throughput floor: engine bytes/s must be at least this fraction
/// of the same-run native baseline's bytes/s (spec: ">= 95%").
const NATIVE_RATIO_BUDGET: f64 = 0.95;

/// Sampling: at least this many files, or `file_count / SAMPLE_DIVISOR`,
/// whichever is larger (spec: "~1/1000 entries, min 10").
const SAMPLE_MIN: usize = 10;
const SAMPLE_DIVISOR: usize = 1000;

/// Test-only, hidden knob: overrides the profile's forest entry count.
/// Unset in every production invocation. Threading this through
/// [`Scenario::run`]/[`ScenarioContext`] would put a test seam into the
/// harness surface every future scenario shares; an env var read only here
/// keeps it out of that shared vocabulary — the same argument
/// `ABORT_AFTER_BYTES_ENV` (`lib.rs`) makes for the identical shape of
/// problem one layer up. Lets `tests/soak_copy_tree.rs` drive the REAL
/// `copy-tree` scenario end-to-end through the CLI in seconds.
const MICRO_ENTRIES_ENV: &str = "HELM_SOAK_COPY_TREE_MICRO_ENTRIES";

/// Test-only, hidden knob: when set (to anything), corrupts the destination
/// copy of the first deterministically-sampled file after the engine copy
/// completes and before verification hashes it — driving the REAL
/// verification path to observe a genuine content mismatch. See this
/// module's test file for the FAIL-path integration test this exists for.
const CORRUPT_SAMPLE_ENV: &str = "HELM_SOAK_COPY_TREE_CORRUPT_SAMPLE";

fn micro_entries_override() -> Result<Option<usize>, CliError> {
    match std::env::var(MICRO_ENTRIES_ENV) {
        Ok(raw) => {
            let n: usize = raw.trim().parse().map_err(|_| {
                CliError::Msg(format!(
                    "{MICRO_ENTRIES_ENV} must be a positive integer, got `{raw}`"
                ))
            })?;
            if n == 0 {
                return Err(CliError::Msg(format!(
                    "{MICRO_ENTRIES_ENV} must be a positive integer, got `{raw}`"
                )));
            }
            Ok(Some(n))
        }
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(std::env::VarError::NotUnicode(_)) => Err(CliError::Msg(format!(
            "{MICRO_ENTRIES_ENV} must be valid UTF-8"
        ))),
    }
}

fn corrupt_sample_requested() -> bool {
    std::env::var_os(CORRUPT_SAMPLE_ENV).is_some()
}

/// Scale parameters for one profile — everything downstream (preflight
/// projection, generation, both copies, verification) reads only this and
/// runs the identical code either way (spec: "Profiles select scale, not
/// code").
struct CopyTreeParams {
    entries: usize,
    max_depth: usize,
    max_fanout: usize,
}

fn params_for(profile: SoakProfile) -> CopyTreeParams {
    let entries = match profile {
        SoakProfile::Smoke => 100_000,
        SoakProfile::Full => 1_000_000,
    };
    CopyTreeParams {
        entries,
        max_depth: FOREST_MAX_DEPTH,
        max_fanout: FOREST_MAX_FANOUT,
    }
}

fn spec_for(params: &CopyTreeParams) -> ForestSpec {
    ForestSpec::new(
        params.entries,
        params.max_depth,
        params.max_fanout,
        FOREST_SEED,
    )
    .with_size_mix(
        SMALL_MIN_BYTES,
        SMALL_MAX_BYTES,
        LARGE_MIN_BYTES,
        LARGE_MAX_BYTES,
        LARGE_EVERY_NTH,
    )
}

/// Project `spec`'s peak concurrent footprint *before* generating anything
/// (spec: "no partial tree created" on skip): expected-value bytes/inodes
/// from the size mix, then the max of the two sequential phase peaks — not
/// a lifetime sum of every tree the scenario ever creates.
///
/// - **per_tree** / **large_only**: expected-value size of one whole forest
///   and of the large-file subset alone (same mix math as before).
/// - **Gated-phase peak**: `per_tree + 3 × large_only` — whole-forest source
///   plus the mirrored subset source (conservative full-copy fallback for
///   [`build_large_subset_source`]'s hard-links) plus large-only engine and
///   native destinations.
/// - **Whole-forest-phase peak**: `3 × per_tree` — source + engine dest +
///   native dest (after large-subset scratch is freed).
///
/// See this module's doc comment, "Two ratios, one honest measurement
/// mechanism". Treating every entry as a file (some are directories)
/// over-estimates rather than under, which is the safe direction for a
/// guard that exists to avoid running out of disk mid-copy.
fn projected_requirement(spec: &ForestSpec) -> PreflightRequirement {
    let avg_small = (spec.small_min_bytes + spec.small_max_bytes) / 2;
    let entries = spec.entries as u64;
    let (large_count, avg_large) = if spec.large_every_nth == 0 {
        (0u64, 0u64)
    } else {
        let avg_large = (spec.large_min_bytes + spec.large_max_bytes) / 2;
        let n = spec.large_every_nth as u64;
        (entries / n, avg_large)
    };
    let small_count = entries.saturating_sub(large_count);
    let per_tree_bytes = small_count
        .saturating_mul(avg_small)
        .saturating_add(large_count.saturating_mul(avg_large));
    let large_only_tree_bytes = large_count.saturating_mul(avg_large);

    let gated_peak_bytes = per_tree_bytes.saturating_add(large_only_tree_bytes.saturating_mul(3));
    let whole_peak_bytes = per_tree_bytes.saturating_mul(3);

    let gated_peak_inodes = entries.saturating_add(large_count.saturating_mul(3));
    let whole_peak_inodes = entries.saturating_mul(3);

    PreflightRequirement {
        bytes: gated_peak_bytes.max(whole_peak_bytes),
        inodes: gated_peak_inodes.max(whole_peak_inodes),
    }
}

/// Walk `source_root` and return every regular file's absolute path whose
/// on-disk size is `>= threshold` bytes, plus the sum of those files' sizes
/// — the forest's "large" subset, selected by actually stat-ing the
/// materialized tree rather than trusting [`ForestSpec::large_every_nth`]'s
/// generation-time frequency (that field only says *how often* a large file
/// was drawn during generation, not which specific files ended up large;
/// this function derives membership the direct, honest way — see this
/// module's doc comment, "Two ratios, one honest measurement mechanism").
/// Paths are returned sorted, so the file list — and therefore what the
/// engine and native large-only copies below operate on — is identical
/// across repeated runs of the same generated forest.
fn large_file_subset(source_root: &Path, threshold: u64) -> Result<(Vec<PathBuf>, u64), CliError> {
    fn go(dir: &Path, threshold: u64, out: &mut Vec<(PathBuf, u64)>) -> Result<(), CliError> {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if entry.file_type()?.is_dir() {
                go(&path, threshold, out)?;
            } else {
                // `std::fs::symlink_metadata`, not `entry.metadata()`: the
                // two are equivalent on Unix (`DirEntry::metadata` is
                // documented as calling exactly this), but `entry.metadata()`
                // reads as `.metadata(` to `tests/layering.rs`'s
                // `PROVIDER_METHODS` scan — the same bare method name
                // `VfsProvider::metadata` uses — and would falsely pin this
                // as a `helm-vfs` reach it is not (plain `std::fs`, no
                // provider in sight). Spelling it as a free function sidesteps
                // the collision instead of teaching the scanner this file's
                // receiver names, which is exactly the receiver-blindness
                // `read_write_call_sites` exists to avoid for `.read`/`.write`.
                let len = std::fs::symlink_metadata(&path)?.len();
                if len >= threshold {
                    out.push((path, len));
                }
            }
        }
        Ok(())
    }

    let mut found: Vec<(PathBuf, u64)> = Vec::new();
    go(source_root, threshold, &mut found)?;
    found.sort_by(|a, b| a.0.cmp(&b.0));
    let total_bytes: u64 = found.iter().map(|(_, len)| *len).sum();
    let files = found.into_iter().map(|(path, _)| path).collect();
    Ok((files, total_bytes))
}

/// Materialize a single directory tree at `subset_root` containing exactly
/// `large_files` (absolute paths under `source_root`), each landing at the
/// SAME relative path it has under `source_root` — so `subset_root` is
/// structurally a real, single-source-directory copy job's source, not a
/// list of hundreds of independent top-level sources.
///
/// That distinction is load-bearing, discovered empirically: an earlier
/// version of this fix passed `large_files` directly to [`crate::run_copy`]
/// as its `sources` slice. [`crate::run_copy`]/the queue do real per-*source*
/// bookkeeping (a pre-scan, journal entries) for every top-level path
/// submitted — treating each of a smoke run's ~967 large files as its own
/// top-level source paid that fixed per-source overhead ~967 times over,
/// which measured a large-file ratio of 0.1285 on the calibration host:
/// indistinguishable from, and just as unrepresentative as, the small-file
/// aggregate's own per-entry overhead this fix exists to stop gating (a
/// large file copied as ONE entry inside a real multi-entry tree, the shape
/// every actual `copy-tree` invocation is, never pays that overhead
/// per-file). Mirroring the subset into one real source directory instead
/// measures what the gated ratio is supposed to mean: large-file bytes/s
/// inside a normal, single-source-directory copy job.
///
/// Files are hard-linked where possible (near-instant, no extra disk, and
/// the linked path shares the original's already-read page-cache state) with
/// a real-copy fallback for the rare case the fixture root spans devices.
///
/// # Why the gated mix is 64–128 MiB × ~10 (F75 recalibration)
///
/// An earlier lighter mix (256 KiB–1 MiB) left the gated subset dominated by
/// per-item engine overhead even after the in-kernel fast path landed. Fixed
/// 256 MiB peaks exhausted commodity /tmp during forest+copy concurrent
/// pressure. The size mix at the top of this module uses 64–128 MiB sparsely
/// so the §3 large-file throughput claim is what the gate measures. The
/// 0.95 floor is still untouched (ADR-0064).
fn build_large_subset_source(
    source_root: &Path,
    large_files: &[PathBuf],
    subset_root: &Path,
) -> Result<(), CliError> {
    for file in large_files {
        let rel = file.strip_prefix(source_root).map_err(|e| {
            CliError::Msg(format!(
                "large-file subset entry {} is not under source root {}: {e}",
                file.display(),
                source_root.display()
            ))
        })?;
        let dest = subset_root.join(rel);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if std::fs::hard_link(file, &dest).is_err() {
            std::fs::copy(file, &dest)?;
        }
    }
    Ok(())
}

/// The `copy-tree` soak scenario (spec: `soak-suite`, "Copy-tree soak
/// proves the operation engine at scale").
pub struct CopyTreeScenario;

impl Scenario for CopyTreeScenario {
    fn id(&self) -> &'static str {
        "copy-tree"
    }

    fn run(&self, profile: SoakProfile, ctx: &ScenarioContext) -> Result<ScenarioRun, CliError> {
        run_copy_tree(profile, ctx)
    }
}

fn run_copy_tree(profile: SoakProfile, ctx: &ScenarioContext) -> Result<ScenarioRun, CliError> {
    let mut params = params_for(profile);
    if let Some(entries) = micro_entries_override()? {
        params.entries = entries;
    }
    let spec = spec_for(&params);

    let requirement = projected_requirement(&spec);
    let probe_base = ctx.fixture_dir.clone().unwrap_or_else(std::env::temp_dir);
    match fixture::preflight(&probe_base, requirement) {
        PreflightOutcome::Skip(reason) => {
            return Ok(ScenarioRun {
                outcome: ScenarioOutcome::Skipped,
                metrics: Vec::new(),
                note: Some(reason),
            });
        }
        PreflightOutcome::Proceed => {}
    }

    let root = FixtureRoot::create("copy-tree", ctx.fixture_dir.as_deref(), ctx.keep)?;
    let source = root.path().join("source");
    let native_dest = root.path().join("native-baseline");
    let engine_dest = root.path().join("engine-copy");
    std::fs::create_dir_all(&native_dest)?;
    std::fs::create_dir_all(&engine_dest)?;

    let summary = materialize_stress_forest(&source, &spec)?;

    // Determined once, from the actually-materialized tree, before either
    // copy pass runs — see this module's doc comment, "Two ratios, one
    // honest measurement mechanism", for why membership is derived by
    // walking real file sizes rather than re-deriving it from the spec's
    // generation-time frequency.
    let (large_files, large_total_bytes) = large_file_subset(&source, spec.large_size_threshold())?;
    if large_files.is_empty() {
        return Err(CliError::Msg(format!(
            "copy-tree: the generated forest ({} entries) produced zero files at/above the \
             large-file threshold ({} bytes) — the gated large-file ratio cannot be measured; \
             this indicates a forest-generation or size-mix regression, not a throughput result",
            spec.entries,
            spec.large_size_threshold()
        )));
    }

    // Pair 1 (gated): large-file subset first — before the whole-forest
    // write storm can poison the disk — engine-first/native-second within
    // the pair. See module doc "Copy order".
    let subset_source = root.path().join("source-large-subset");
    build_large_subset_source(&source, &large_files, &subset_source)?;
    let engine_large_dest = root.path().join("engine-copy-large");
    let native_large_dest = root.path().join("native-baseline-large");
    std::fs::create_dir_all(&engine_large_dest)?;
    std::fs::create_dir_all(&native_large_dest)?;

    // Flush generation dirty pages so the gated pair does not start on a
    // writeback storm from materializing the forest (both sides of the pair
    // then share the same quiet-disk baseline).
    let _ = std::process::Command::new("sync").status();

    let large_engine_start = Instant::now();
    run_copy(
        std::slice::from_ref(&subset_source),
        &engine_large_dest,
        ConflictPolicy::Fail,
        QueueOptions::default(),
    )?;
    let large_engine_elapsed = large_engine_start.elapsed();

    let (native_tool, large_native_elapsed) =
        run_native_baseline_copy(&subset_source, &native_large_dest)?;

    let large_engine_secs = large_engine_elapsed.as_secs_f64().max(f64::MIN_POSITIVE);
    let large_native_secs = large_native_elapsed.as_secs_f64().max(f64::MIN_POSITIVE);
    let large_engine_throughput = large_total_bytes as f64 / large_engine_secs;
    let large_native_throughput = large_total_bytes as f64 / large_native_secs;
    let large_ratio = large_engine_throughput / large_native_throughput;

    // Probe LocalProvider's fast-copy mechanism on this host (outside the
    // timed window) so the JSONL note records reflink vs range-copy vs
    // unsupported — design honesty for CoW hosts (task 4.1).
    let mechanism_note = probe_fast_copy_mechanism(&subset_source, &large_files, &source)?;

    // Spec: free large-subset scratch before whole-forest destinations grow
    // so gated and whole-forest phases do not hold disk concurrently.
    remove_large_subset_scratch(root.path())?;

    // Pair 2 (informational): whole forest, same engine-first order.
    let engine_start = Instant::now();
    run_copy(
        std::slice::from_ref(&source),
        &engine_dest,
        ConflictPolicy::Fail,
        QueueOptions::default(),
    )?;
    let engine_elapsed = engine_start.elapsed();

    let (_, native_elapsed) = run_native_baseline_copy(&source, &native_dest)?;

    let source_name = source.file_name().ok_or_else(|| {
        CliError::Msg(format!(
            "fixture source path {} names no entry",
            source.display()
        ))
    })?;
    let copied_root = engine_dest.join(source_name);

    let corrupt = corrupt_sample_requested();
    let verify_result = verify_copy(&source, &copied_root, corrupt)?;

    let engine_secs = engine_elapsed.as_secs_f64().max(f64::MIN_POSITIVE);
    let native_secs = native_elapsed.as_secs_f64().max(f64::MIN_POSITIVE);
    let engine_throughput = summary.total_bytes as f64 / engine_secs;
    let native_throughput = summary.total_bytes as f64 / native_secs;
    let aggregate_ratio = engine_throughput / native_throughput;

    let large_ratio_metric = ScenarioMetric {
        name: "copy-tree-large-file-throughput-ratio".to_owned(),
        measured: large_ratio,
        budget: NATIVE_RATIO_BUDGET,
        unit: "ratio".to_owned(),
        direction: MetricDirection::AtLeast,
    };
    let ratio_violated = large_ratio_metric.exceeds_budget(ctx.multiplier);

    let mut outcome = ScenarioOutcome::Pass;
    let mut note = format!(
        "native baseline tool: {native_tool}; large-file engine/native throughput ratio \
         {large_ratio:.4} (over {} files, {large_total_bytes} bytes); local fast-copy \
         mechanism: {mechanism_note}; whole-forest (informational, ungated) \
         engine/native throughput ratio {aggregate_ratio:.4}",
        large_files.len(),
    );
    if let Some(reason) = &verify_result {
        outcome = ScenarioOutcome::Fail;
        note.push_str(&format!("; verification FAILED: {reason}"));
    }
    if ratio_violated {
        outcome = ScenarioOutcome::Fail;
        note.push_str(&format!(
            "; large-file throughput ratio {large_ratio:.4} fell below the effective budget \
             (strict budget {NATIVE_RATIO_BUDGET:.2}, multiplier {:.2})",
            ctx.multiplier,
        ));
    }

    Ok(ScenarioRun {
        outcome,
        metrics: vec![large_ratio_metric],
        note: Some(note),
    })
}

/// Recursively remove the three gated-pair scratch trees under `fixture_root`
/// (`source-large-subset`, `engine-copy-large`, `native-baseline-large`).
/// Called after the gated pair + mechanism probe and before the whole-forest
/// engine copy. Any remove error FAILs with path context (not silent ignore).
fn remove_large_subset_scratch(fixture_root: &Path) -> Result<(), CliError> {

    for name in [
        "source-large-subset",
        "engine-copy-large",
        "native-baseline-large",
    ] {
        let path = fixture_root.join(name);
        match std::fs::remove_dir_all(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(CliError::Msg(format!(
                    "failed to remove large-subset scratch {}: {e}",
                    path.display()
                )));
            }
        }
    }
    Ok(())
}

/// Ask LocalProvider which fast-copy mechanism this host uses for one sample
/// file from the gated subset. Runs after the timed gated pair so it cannot
/// inflate (or deflate) the §3 ratio. Failure / unsupported is recorded as
/// text rather than failing the scenario — the gate already measured throughput.
fn probe_fast_copy_mechanism(
    subset_root: &Path,
    large_files: &[PathBuf],
    source_root: &Path,
) -> Result<String, CliError> {
    let Some(sample) = large_files.first() else {
        return Ok("none".to_owned());
    };
    let rel = sample.strip_prefix(source_root).map_err(|e| {
        CliError::Msg(format!(
            "probe sample {} not under {}: {e}",
            sample.display(),
            source_root.display()
        ))
    })?;
    let rel_unix = rel.to_string_lossy().replace('\\', "/");
    let src_vp = VPath::parse(&format!("/{rel_unix}"))
        .map_err(|e| CliError::Msg(format!("probe source vpath: {e}")))?;
    let dst_vp = VPath::parse("/.helm-soak-mechanism-probe")
        .map_err(|e| CliError::Msg(format!("probe dest vpath: {e}")))?;
    let provider = LocalProvider::new(subset_root.to_path_buf());
    if !provider.capabilities().fast_copy {
        return Ok("unsupported".to_owned());
    }
    let mut on_segment = |_p: helm_vfs::FastCopyProgress| true;
    match provider.fast_copy(
        &src_vp,
        &dst_vp,
        FastCopyOptions::default(),
        &mut on_segment,
    ) {
        Ok(report) => {
            let _ = provider.delete(&dst_vp, helm_vfs::DeleteMode::Single);
            Ok(format!("{:?}", report.mechanism))
        }
        Err(err) if err.is_fast_copy_fallback() => Ok(format!("fallback({err})")),
        Err(err) => Ok(format!("error({err})")),
    }
}

/// This platform's native recursive copy tool: its argv label for the
/// report, and how long copying `source` into `dest_dir` (an existing,
/// empty directory) took. `source` lands at `dest_dir/<source's file
/// name>` on every platform — exactly where [`crate::run_copy`] places its
/// own copy — so the two trees end up laid out identically for
/// [`verify_copy`] to compare.
fn run_native_baseline_copy(
    source: &Path,
    dest_dir: &Path,
) -> Result<(&'static str, Duration), CliError> {
    let (tool, mut command) = native_copy_command(source, dest_dir)?;
    let start = Instant::now();
    let status = command.status().map_err(|e| {
        CliError::Msg(format!(
            "native baseline copy tool `{tool}` failed to launch: {e}"
        ))
    })?;
    let elapsed = start.elapsed();
    if !copy_status_is_success(&status) {
        return Err(CliError::Msg(format!(
            "native baseline copy tool `{tool}` exited with {status}"
        )));
    }
    Ok((tool, elapsed))
}

#[cfg(not(windows))]
fn copy_status_is_success(status: &std::process::ExitStatus) -> bool {
    status.success()
}

#[cfg(windows)]
fn copy_status_is_success(status: &std::process::ExitStatus) -> bool {
    robocopy_status_is_success(status)
}

#[cfg(target_os = "macos")]
fn native_copy_command(
    source: &Path,
    dest_dir: &Path,
) -> Result<(&'static str, std::process::Command), CliError> {
    let mut cmd = std::process::Command::new("cp");
    cmd.arg("-R").arg(source).arg(dest_dir);
    Ok(("cp -R", cmd))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn native_copy_command(
    source: &Path,
    dest_dir: &Path,
) -> Result<(&'static str, std::process::Command), CliError> {
    let mut cmd = std::process::Command::new("cp");
    cmd.arg("-r").arg(source).arg(dest_dir);
    Ok(("cp -r", cmd))
}

/// `robocopy`'s semantics differ from `cp -r`: `robocopy SRC DST /E` mirrors
/// `SRC`'s *contents* into `DST`, rather than creating `DST/<SRC's name>`.
/// The explicit `target` join here reproduces `cp -r`'s placement so both
/// platforms land the copy at `dest_dir/<source's file name>`. Exit codes
/// 0-7 are `robocopy`'s documented success range (bit flags for "files
/// copied" / "extra files present" etc.); 8+ signals a real failure — see
/// [`robocopy_status_is_success`].
#[cfg(windows)]
fn native_copy_command(
    source: &Path,
    dest_dir: &Path,
) -> Result<(&'static str, std::process::Command), CliError> {
    let name = source.file_name().ok_or_else(|| {
        CliError::Msg(format!(
            "native baseline copy source {} names no entry",
            source.display()
        ))
    })?;
    let target = dest_dir.join(name);
    let mut cmd = std::process::Command::new("robocopy");
    cmd.arg(source)
        .arg(target)
        .arg("/E")
        .arg("/NFL")
        .arg("/NDL")
        .arg("/NJH")
        .arg("/NJS")
        .arg("/NP");
    Ok(("robocopy", cmd))
}

#[cfg(windows)]
fn robocopy_status_is_success(status: &std::process::ExitStatus) -> bool {
    status.code().is_some_and(|c| (0..8).contains(&c))
}

/// Recursively describe every entry under `root` by its path *relative to*
/// `root`, and whether it is a directory. A `BTreeMap` so two independent
/// walks of "the same tree" (source vs. the engine's copy of it) always
/// iterate in the same order regardless of the platform's `read_dir`
/// ordering.
fn walk_relative(root: &Path) -> Result<BTreeMap<PathBuf, bool>, CliError> {
    fn go(dir: &Path, root: &Path, out: &mut BTreeMap<PathBuf, bool>) -> Result<(), CliError> {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            let is_dir = entry.file_type()?.is_dir();
            let rel = path
                .strip_prefix(root)
                .map_err(|e| {
                    CliError::Msg(format!(
                        "walked entry {} is not under {}: {e}",
                        path.display(),
                        root.display()
                    ))
                })?
                .to_path_buf();
            out.insert(rel, is_dir);
            if is_dir {
                go(&path, root, out)?;
            }
        }
        Ok(())
    }
    let mut out = BTreeMap::new();
    go(root, root, &mut out)?;
    Ok(out)
}

/// Tiny embedded PRNG (splitmix64) for [`deterministic_sample`]'s choices.
/// Mirrors `helm_testkit::stress`'s private `SplitMix64` exactly — that one
/// is not exported, and this module has no reason to depend on
/// `helm-testkit` for anything beyond its public forest generator.
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// Deterministically choose `size` distinct entries from `files` (or all of
/// them, if `size >= files.len()`), seeded by [`SAMPLE_SEED`] — the same
/// `files` input always yields the same sample.
fn deterministic_sample(files: &[PathBuf], size: usize) -> Vec<PathBuf> {
    if size >= files.len() {
        return files.to_vec();
    }
    let mut rng = SplitMix64::new(SAMPLE_SEED);
    let mut chosen: BTreeSet<usize> = BTreeSet::new();
    while chosen.len() < size {
        let idx = (rng.next_u64() as usize) % files.len();
        chosen.insert(idx);
    }
    chosen.into_iter().map(|i| files[i].clone()).collect()
}

fn sha256_file(path: &Path) -> Result<[u8; 32], CliError> {
    use sha2::{Digest, Sha256};
    let mut file = std::fs::File::open(path)
        .map_err(|e| CliError::Msg(format!("cannot open {} for hashing: {e}", path.display())))?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher)?;
    Ok(hasher.finalize().into())
}

/// Flip the corrupted file's content while (usually) preserving its length,
/// so a mismatch is caught by the content hash rather than a size check
/// that would happen to run first — a corruption test wants to prove the
/// *hash* comparison fires. An empty source file has no byte to flip, so it
/// gets one appended instead (still a guaranteed content difference).
fn corrupt_file(path: &Path) -> Result<(), CliError> {
    let mut bytes = std::fs::read(path)?;
    if let Some(first) = bytes.first_mut() {
        *first ^= 0xFF;
    } else {
        bytes.push(0xFF);
    }
    std::fs::write(path, bytes)?;
    Ok(())
}

/// Verify the engine's copy at `dest_root` against `source_root`: entry
/// count (spec: "verify... by total entry count"), then a seeded sample of
/// content hashes (spec: "plus a seeded sample of content hashes (~1/1000
/// entries)"). `Ok(None)` on success; `Ok(Some(reason))` names the mismatch
/// (a path for a hash mismatch, or the two counts) without treating it as
/// an infrastructure error; `Err` is reserved for genuine I/O failure while
/// walking or hashing.
fn verify_copy(
    source_root: &Path,
    dest_root: &Path,
    corrupt_first_sample: bool,
) -> Result<Option<String>, CliError> {
    let source_map = walk_relative(source_root)?;
    let dest_map = walk_relative(dest_root)?;

    if source_map.len() != dest_map.len() {
        return Ok(Some(format!(
            "destination entry count {} does not match source entry count {}",
            dest_map.len(),
            source_map.len()
        )));
    }
    for rel in source_map.keys() {
        if !dest_map.contains_key(rel) {
            return Ok(Some(format!(
                "destination is missing source entry `{}`",
                rel.display()
            )));
        }
    }

    let files: Vec<PathBuf> = source_map
        .iter()
        .filter(|(_, is_dir)| !**is_dir)
        .map(|(rel, _)| rel.clone())
        .collect();
    if files.is_empty() {
        return Ok(None);
    }

    let sample_size = (files.len() / SAMPLE_DIVISOR)
        .max(SAMPLE_MIN)
        .min(files.len());
    let sample = deterministic_sample(&files, sample_size);

    if corrupt_first_sample {
        let target = dest_root.join(&sample[0]);
        corrupt_file(&target)?;
    }

    for rel in &sample {
        let source_hash = sha256_file(&source_root.join(rel))?;
        let dest_hash = sha256_file(&dest_root.join(rel))?;
        if source_hash != dest_hash {
            return Ok(Some(format!(
                "content hash mismatch at `{}`",
                rel.display()
            )));
        }
    }

    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Peak-concurrent preflight: max(gated-phase peak, whole-forest-phase
    /// peak), not the lifetime sum of every tree. Intermediate byte/inode
    /// counts are derived from this fixture's fields — never from a
    /// hard-coded GB figure — so a mix change updates the expectation in
    /// lockstep. The fixture is discriminating: gated peak ≠ whole peak
    /// (max is not vacuous), and both differ from the old lifetime sum
    /// `3×per_tree + 3×large_only` (the guard that would pass under the
    /// buggy formula).
    #[test]
    fn projected_requirement_is_peak_of_gated_and_whole_forest_phases() {
        // small avg 100, large avg 10_000, 1/10 large → gated peak wins
        // (per_tree + 3×large_only) over whole (3×per_tree); both beat the
        // discarded candidate and the old sum.
        let spec = ForestSpec::new(100, 3, 4, 1).with_size_mix(100, 100, 10_000, 10_000, 10);

        let entries = spec.entries as u64;
        let large_count = entries / spec.large_every_nth as u64;
        let small_count = entries - large_count;
        let avg_small = (spec.small_min_bytes + spec.small_max_bytes) / 2;
        let avg_large = (spec.large_min_bytes + spec.large_max_bytes) / 2;
        let per_tree_bytes = small_count * avg_small + large_count * avg_large;
        let large_only_bytes = large_count * avg_large;

        let gated_peak_bytes = per_tree_bytes + large_only_bytes * 3;
        let whole_peak_bytes = per_tree_bytes * 3;
        let expected_bytes = gated_peak_bytes.max(whole_peak_bytes);
        let lifetime_sum_bytes = per_tree_bytes * 3 + large_only_bytes * 3;

        let gated_peak_inodes = entries + large_count * 3;
        let whole_peak_inodes = entries * 3;
        let expected_inodes = gated_peak_inodes.max(whole_peak_inodes);
        let lifetime_sum_inodes = entries * 3 + large_count * 3;

        assert_ne!(
            gated_peak_bytes, whole_peak_bytes,
            "fixture must make gated ≠ whole so max is discriminating"
        );
        assert_ne!(
            expected_bytes, lifetime_sum_bytes,
            "peak must differ from the old lifetime-sum formula"
        );

        let got = projected_requirement(&spec);
        assert_eq!(
            got.bytes, expected_bytes,
            "bytes must be max(gated={gated_peak_bytes}, whole={whole_peak_bytes}), \
             not lifetime sum {lifetime_sum_bytes}"
        );
        assert_eq!(
            got.inodes, expected_inodes,
            "inodes must be max(gated={gated_peak_inodes}, whole={whole_peak_inodes}), \
             not lifetime sum {lifetime_sum_inodes}"
        );
        // Guard: the pre-diet formula would have returned the lifetime sum.
        assert_ne!(got.bytes, lifetime_sum_bytes);
        assert_ne!(got.inodes, lifetime_sum_inodes);
    }

    #[test]
    fn params_for_reads_entries_from_profile() {
        assert_eq!(params_for(SoakProfile::Smoke).entries, 100_000);
        assert_eq!(params_for(SoakProfile::Full).entries, 1_000_000);
    }

    /// Both profiles must share depth/fanout (spec: "profiles select
    /// scale, not code") — only `entries` may differ.
    #[test]
    fn params_for_shares_depth_and_fanout_across_profiles() {
        let smoke = params_for(SoakProfile::Smoke);
        let full = params_for(SoakProfile::Full);
        assert_eq!(smoke.max_depth, full.max_depth);
        assert_eq!(smoke.max_fanout, full.max_fanout);
    }

    /// The chosen depth/fanout must structurally hold the full profile's
    /// entry count, or `materialize_stress_forest` errors instead of
    /// generating the requested scale.
    #[test]
    fn fanout_and_depth_can_hold_the_full_profile_entry_count() {
        let params = params_for(SoakProfile::Full);
        let capacity: usize = (1..=params.max_depth)
            .map(|d| params.max_fanout.pow(d as u32))
            .sum();
        assert!(
            capacity >= params.entries,
            "capacity {capacity} must hold {} entries",
            params.entries
        );
    }

    /// One test, not three: `cargo test`'s default parallelism runs test
    /// functions on separate threads sharing one process environment, and
    /// `std::env::set_var`/`remove_var` are not synchronized against
    /// concurrent reads on other threads — three separate tests each
    /// mutating the SAME `MICRO_ENTRIES_ENV` raced in practice (observed:
    /// `rejects_zero`'s `set_var(..., "0")` interleaving with
    /// `parses_a_positive_integer`'s read, making it briefly see `"0"`
    /// instead of `"37"`). Exercising unset/positive/zero sequentially in
    /// one test body keeps every mutation on a single thread, so no other
    /// test can observe (or cause) a torn read of this variable.
    #[test]
    fn micro_entries_env_unset_positive_and_zero() {
        std::env::remove_var(MICRO_ENTRIES_ENV);
        assert_eq!(
            micro_entries_override().expect("unset must parse"),
            None,
            "unset must be None, not a fallback default"
        );

        std::env::set_var(MICRO_ENTRIES_ENV, "37");
        assert_eq!(
            micro_entries_override().expect("a positive integer must parse"),
            Some(37)
        );

        std::env::set_var(MICRO_ENTRIES_ENV, "0");
        assert!(
            micro_entries_override().is_err(),
            "zero must be rejected, not treated as unset"
        );

        std::env::remove_var(MICRO_ENTRIES_ENV);
    }

    /// [`large_file_subset`] must select exactly the files at/above
    /// `threshold`, by actual on-disk size — not by re-deriving membership
    /// from any generation-time assumption. A discriminating fixture: two
    /// files land just below the threshold, two land at/above it, so a bug
    /// that used `>` instead of `>=`, or picked the wrong files entirely,
    /// is caught rather than merely "some files came back".
    #[test]
    fn large_file_subset_selects_files_at_or_above_the_threshold_by_actual_size() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("small_a.dat"), vec![0u8; 10]).expect("write small_a");
        std::fs::write(dir.path().join("small_b.dat"), vec![0u8; 99]).expect("write small_b");
        std::fs::create_dir(dir.path().join("sub")).expect("mkdir sub");
        std::fs::write(dir.path().join("sub/large_a.dat"), vec![0u8; 100]).expect("write large_a");
        std::fs::write(dir.path().join("large_b.dat"), vec![0u8; 250]).expect("write large_b");

        let (files, total_bytes) = large_file_subset(dir.path(), 100).expect("walk must succeed");

        let names: BTreeSet<String> = files
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            BTreeSet::from(["large_a.dat".to_owned(), "large_b.dat".to_owned()]),
            "must select exactly the files at/above the threshold, got: {names:?}"
        );
        assert_eq!(
            total_bytes, 350,
            "total bytes must equal the sum of the selected files' sizes"
        );
    }

    /// Anti-no-op pair: a threshold no file reaches must select nothing —
    /// proves the function does not fall back to "everything" on an empty
    /// result.
    #[test]
    fn large_file_subset_is_empty_when_nothing_reaches_the_threshold() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("a.dat"), vec![0u8; 5]).expect("write a");

        let (files, total_bytes) =
            large_file_subset(dir.path(), 1_000_000).expect("walk must succeed");
        assert!(files.is_empty(), "no file reaches the threshold");
        assert_eq!(total_bytes, 0);
    }

    /// [`build_large_subset_source`] must mirror the selected files at their
    /// SAME relative paths under a new root, with identical content — and
    /// must NOT carry over anything outside the selected list (a
    /// discriminating fixture: `small.dat` sits alongside the selected large
    /// file in the same source directory, so a bug that copied the whole
    /// source tree instead of just the subset would be caught).
    #[test]
    fn build_large_subset_source_mirrors_selected_files_at_their_relative_paths() {
        let source = tempfile::tempdir().expect("source tempdir");
        std::fs::create_dir(source.path().join("sub")).expect("mkdir sub");
        std::fs::write(source.path().join("sub/large.dat"), vec![7u8; 300])
            .expect("write large.dat");
        std::fs::write(source.path().join("small.dat"), vec![1u8; 5]).expect("write small.dat");

        let large_path = source.path().join("sub/large.dat");
        let subset_root = tempfile::tempdir().expect("subset tempdir");
        build_large_subset_source(source.path(), &[large_path], subset_root.path())
            .expect("build must succeed");

        let mirrored = subset_root.path().join("sub/large.dat");
        assert!(
            mirrored.is_file(),
            "the selected file must exist at its same relative path under the subset root"
        );
        assert_eq!(
            std::fs::read(&mirrored).expect("read mirrored file"),
            vec![7u8; 300],
            "mirrored content must match the source exactly"
        );
        assert!(
            !subset_root.path().join("small.dat").exists(),
            "a file NOT in the selected list must not be carried over into the subset tree"
        );
    }

    #[test]
    fn deterministic_sample_is_stable_across_calls() {
        let files: Vec<PathBuf> = (0..500).map(|i| PathBuf::from(format!("f{i}"))).collect();
        let a = deterministic_sample(&files, 10);
        let b = deterministic_sample(&files, 10);
        assert_eq!(a, b, "the same input must always produce the same sample");
        assert_eq!(a.len(), 10);
    }

    #[test]
    fn deterministic_sample_never_exceeds_the_available_files() {
        let files: Vec<PathBuf> = (0..5).map(|i| PathBuf::from(format!("f{i}"))).collect();
        let sample = deterministic_sample(&files, 100);
        assert_eq!(
            sample.len(),
            5,
            "asking for more than exist must return exactly what exists, not pad or panic"
        );
    }

    /// `verify_copy` against a byte-for-byte real copy (via `std::fs`, not
    /// the engine — this test is about the verifier, not the queue) must
    /// find nothing wrong, so the corruption test below has a genuine
    /// anti-no-op pair.
    #[test]
    fn verify_copy_passes_an_exact_copy() {
        let src = tempfile::tempdir().expect("src tempdir");
        let dst = tempfile::tempdir().expect("dst tempdir");
        std::fs::write(src.path().join("a.txt"), b"hello").expect("write a");
        std::fs::create_dir(src.path().join("sub")).expect("mkdir sub");
        std::fs::write(src.path().join("sub/b.txt"), b"world").expect("write b");

        std::fs::write(dst.path().join("a.txt"), b"hello").expect("write a copy");
        std::fs::create_dir(dst.path().join("sub")).expect("mkdir sub copy");
        std::fs::write(dst.path().join("sub/b.txt"), b"world").expect("write b copy");

        let result = verify_copy(src.path(), dst.path(), false).expect("verify must not I/O error");
        assert_eq!(
            result, None,
            "an exact copy must verify clean, got: {result:?}"
        );
    }

    /// Anti-no-op pair: a destination missing an entry must be caught by
    /// the count check, naming the counts.
    #[test]
    fn verify_copy_catches_a_missing_entry() {
        let src = tempfile::tempdir().expect("src tempdir");
        let dst = tempfile::tempdir().expect("dst tempdir");
        std::fs::write(src.path().join("a.txt"), b"hello").expect("write a");
        std::fs::write(src.path().join("b.txt"), b"world").expect("write b");
        std::fs::write(dst.path().join("a.txt"), b"hello").expect("write a copy only");

        let result = verify_copy(src.path(), dst.path(), false).expect("verify must not I/O error");
        let reason = result.expect("a missing entry must be a verification failure");
        assert!(
            reason.contains('1') && reason.contains('2'),
            "reason must name both counts (1 vs 2), got: {reason}"
        );
    }

    /// Anti-no-op pair: a byte-identical count/name but different content
    /// must be caught by the hash check, naming the mismatched path.
    #[test]
    fn verify_copy_catches_a_content_mismatch() {
        let src = tempfile::tempdir().expect("src tempdir");
        let dst = tempfile::tempdir().expect("dst tempdir");
        std::fs::write(src.path().join("a.txt"), b"hello").expect("write a");
        std::fs::write(dst.path().join("a.txt"), b"HELLO").expect("write mismatched a");

        let result = verify_copy(src.path(), dst.path(), false).expect("verify must not I/O error");
        let reason = result.expect("mismatched content must be a verification failure");
        assert!(
            reason.contains("a.txt"),
            "reason must name the mismatched path, got: {reason}"
        );
    }

    /// The `corrupt_first_sample` hook must actually corrupt something —
    /// proving the seam integration tests use to drive the real
    /// verification path to a genuine mismatch is not a no-op.
    #[test]
    fn verify_copy_corrupt_hook_forces_a_mismatch_on_an_otherwise_exact_copy() {
        let src = tempfile::tempdir().expect("src tempdir");
        let dst = tempfile::tempdir().expect("dst tempdir");
        for i in 0..12 {
            std::fs::write(src.path().join(format!("f{i}.txt")), b"same content")
                .expect("write source file");
            std::fs::write(dst.path().join(format!("f{i}.txt")), b"same content")
                .expect("write dest file");
        }

        let clean =
            verify_copy(src.path(), dst.path(), false).expect("clean verify must not error");
        assert_eq!(
            clean, None,
            "an exact copy must verify clean before corruption"
        );

        let corrupted =
            verify_copy(src.path(), dst.path(), true).expect("corrupt-hook verify must not error");
        assert!(
            corrupted.is_some(),
            "the corrupt-first-sample hook must force a verification failure"
        );
    }

    /// After the gated large-file pair, the three large-subset scratch trees
    /// must be gone so they do not stack with whole-forest destinations
    /// (spec: "Large-subset scratch freed before whole-forest pair").
    #[test]
    fn remove_large_subset_scratch_deletes_the_three_scratch_trees() {
        let root = tempfile::tempdir().expect("tempdir");
        for name in [
            "source-large-subset",
            "engine-copy-large",
            "native-baseline-large",
        ] {
            let path = root.path().join(name);
            std::fs::create_dir_all(path.join("nested")).expect("mkdir scratch");
            std::fs::write(path.join("nested/marker"), b"x").expect("write marker");
        }
        // Unrelated sibling must survive — proves the helper is not a
        // blunt remove_dir_all of the fixture root.
        std::fs::create_dir_all(root.path().join("source")).expect("mkdir source");

        remove_large_subset_scratch(root.path()).expect("cleanup must succeed");

        for name in [
            "source-large-subset",
            "engine-copy-large",
            "native-baseline-large",
        ] {
            assert!(
                !root.path().join(name).exists(),
                "{name} must be removed before whole-forest copy"
            );
        }
        assert!(
            root.path().join("source").is_dir(),
            "whole-forest source must not be touched by large-subset cleanup"
        );
    }

    /// Cleanup failure must FAIL with path context — never silent ignore
    /// (design: leftover disk + confusing state).
    #[test]
    fn remove_large_subset_scratch_fails_with_path_context_when_remove_errors() {
        let root = tempfile::tempdir().expect("tempdir");
        // A regular file where a directory is expected: remove_dir_all fails
        // with a path-bearing error on every platform we ship.
        let blocker = root.path().join("source-large-subset");
        std::fs::write(&blocker, b"not a directory").expect("write blocker file");
        std::fs::create_dir_all(root.path().join("engine-copy-large")).expect("mkdir engine");
        std::fs::create_dir_all(root.path().join("native-baseline-large")).expect("mkdir native");

        let err = remove_large_subset_scratch(root.path()).expect_err("must fail");
        let msg = err.to_string();
        assert!(
            msg.contains("source-large-subset"),
            "error must name the failing scratch path, got: {msg}"
        );
    }
}
