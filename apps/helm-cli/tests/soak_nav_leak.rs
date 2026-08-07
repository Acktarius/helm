//! Integration tests for `soak nav-leak` (Forge group 5 of
//! `phase-7-soak-release-gate`): the third real soak scenario, exercised
//! through the built binary exactly like `tests/soak_copy_tree.rs` and
//! `tests/soak_watch_storm.rs` do for their own scenarios.
//!
//! Every test here drives the REAL scenario — a real, watch-driven
//! `helm_core::Workspace`, real `Command::Navigate` dispatch through
//! `helm_core::handle_command`, and a real `helm_testkit::current_rss_bytes`
//! probe — at hidden, test-only "micro" scale
//! (`HELM_SOAK_NAV_LEAK_MICRO_*`) so this runs in seconds instead of at
//! smoke/full scale. No test here ever passes `--profile full`, or drives
//! `--profile smoke`'s real 1,000-navigation scale — see
//! `src/soak/nav_leak.rs`'s module doc comment for why the hidden env
//! knobs exist instead of CLI flags.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::process::{Command, Output};

fn helm_cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_helm-cli"))
}

/// Enough navigations for `SAMPLE_INTERVAL`'s fixed 20-navigation cadence
/// to yield a real handful of post-warm-up samples (warm-up = first 20%):
/// 500 iterations / 20 = 25 samples, warm-up boundary at iteration 100
/// discards the first 5, leaving 20 for the linear fit.
const MICRO_ITERATIONS: &str = "500";
/// Small enough that repeatedly re-listing it thousands of times across a
/// handful of tests stays fast, big enough to be a genuinely nested,
/// multi-entry directory (not just the small/medium dirs).
const MICRO_FOREST_ENTRIES: &str = "80";

/// Real per-navigation bookkeeping (each `Command::Navigate` pushes tab
/// history and spawns a fresh event-pump thread for the new session — see
/// `helm_core::workspace::navigation::navigate_tab`) is not perfectly
/// zero-cost, and at a 500-navigation micro scale that shows up as real,
/// honest RSS growth measured empirically at ~25% of RSS-at-warm-up-end —
/// far from the smoke/full budget's reference-hardware calibration (the
/// exact same reasoning `soak_copy_tree.rs`'s `LOOSENED_MULTIPLIER`
/// documents for its own micro run). `10` (a 100%-of-warm-up-end effective
/// budget) sits with a wide safety margin above that ~25% natural floor
/// while staying far below the ~238% ratio the retention-hook test below
/// measures (empirically) with a genuine per-navigation leak — comfortable
/// separation on both sides, unlike `soak_copy_tree.rs`'s 1000x (which
/// exists for a queue-overhead-dominated timing this ratio metric does not
/// share).
const LOOSENED_MULTIPLIER: &str = "10";

const EXIT_PASS: i32 = 0;
const EXIT_FAIL: i32 = 1;
const EXIT_SKIPPED: i32 = 3;

fn exit_code(output: &Output) -> i32 {
    output
        .status
        .code()
        .unwrap_or_else(|| panic!("process must exit with a code, not a signal"))
}

fn base_envs() -> Vec<(&'static str, &'static str)> {
    vec![
        ("HELM_SOAK_NAV_LEAK_MICRO_ITERATIONS", MICRO_ITERATIONS),
        (
            "HELM_SOAK_NAV_LEAK_MICRO_FOREST_ENTRIES",
            MICRO_FOREST_ENTRIES,
        ),
    ]
}

// -- (c) happy micro run: PASS, JSONL line carries percentiles + slope --

#[test]
fn micro_nav_leak_passes_and_report_carries_percentiles_and_proves_navigation_happened() {
    let dir = tempfile::tempdir().expect("tempdir must succeed");
    let report_path = dir.path().join("report.jsonl");

    let mut cmd = helm_cli();
    cmd.args([
        "soak",
        "nav-leak",
        "--check",
        "--report",
        report_path.to_str().expect("utf8 path"),
    ]);
    for (key, value) in base_envs() {
        cmd.env(key, value);
    }
    cmd.env("HELM_SOAK_MULTIPLIER", LOOSENED_MULTIPLIER);
    let output = cmd
        .output()
        .expect("helm-cli binary must spawn and run to completion");

    assert_eq!(
        exit_code(&output),
        EXIT_PASS,
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("nav-leak-rss-growth-ratio"),
        "report line must name the growth-ratio metric, got:\n{stdout}"
    );

    let contents = std::fs::read_to_string(&report_path).expect("report file must exist");
    let lines: Vec<&str> = contents.lines().collect();
    assert_eq!(
        lines.len(),
        1,
        "one run must append exactly one line, got:\n{contents}"
    );
    let parsed: serde_json::Value =
        serde_json::from_str(lines[0]).expect("the appended line must parse as JSON");
    assert_eq!(parsed["scenario"], "nav-leak");
    assert_eq!(parsed["outcome"], "pass");

    let note = parsed["note"]
        .as_str()
        .expect("a PASS run must still carry a note");
    assert!(
        note.contains("fitted slope"),
        "report note must carry the fitted slope, got: {note}"
    );
    assert!(
        note.contains("warm-up"),
        "report note must carry the warm-up window, got: {note}"
    );
    for expected in ["p50", "p95", "max"] {
        assert!(
            note.contains(expected),
            "report note must carry absolute RSS percentile `{expected}`, got: {note}"
        );
    }

    // -- anti-no-op proof: the workspace's REAL active-tab state moved. --
    //
    // A navigation loop that silently no-op'd (e.g. a swallowed
    // `Command::Navigate` error) would leave the workspace's active tab
    // sitting at its ORIGINAL open path (the fixture root itself, which
    // this scenario never round-robins to) rather than one of the
    // round-robin fixture directories it actually names below.
    assert!(
        note.contains("final navigated path"),
        "report note must name the final navigated path, got: {note}"
    );
    let final_path = note
        .split("final navigated path `")
        .nth(1)
        .and_then(|rest| rest.split('`').next())
        .expect("note must carry a parseable final navigated path");
    assert!(
        final_path.ends_with("/small-0")
            || final_path.ends_with("/small-1")
            || final_path.ends_with("/small-2")
            || final_path.ends_with("/medium")
            || final_path.ends_with("/forest"),
        "final navigated path must be one of the round-robin fixture directories, not the \
         fixture root itself, got: {final_path}"
    );

    let metrics = parsed["metrics"]
        .as_array()
        .expect("metrics must be an array");
    assert_eq!(
        metrics.len(),
        1,
        "nav-leak reports exactly one gated metric (the growth ratio), got: {parsed}"
    );
    assert_eq!(metrics[0]["name"], "nav-leak-rss-growth-ratio");
}

// -- (a) retention hook: FAIL naming the fitted numbers, non-zero under --check --

#[test]
fn retention_hook_forces_a_genuine_slope_fail_naming_fitted_numbers() {
    let mut cmd = helm_cli();
    cmd.args(["soak", "nav-leak", "--check"]);
    for (key, value) in base_envs() {
        cmd.env(key, value);
    }
    // 512KiB retained per navigation, 500 navigations -> ~256MB retained by
    // the end of the run, dwarfing any plausible baseline process RSS and
    // any per-navigation bookkeeping noise (the exact concern
    // `LOOSENED_MULTIPLIER` exists to absorb in the PASS test above) — this
    // must FAIL even at a generously loosened multiplier.
    cmd.env("HELM_SOAK_NAV_LEAK_RETENTION_HOOK_BYTES", "524288");
    cmd.env("HELM_SOAK_MULTIPLIER", LOOSENED_MULTIPLIER);
    let output = cmd
        .output()
        .expect("helm-cli binary must spawn and run to completion");

    assert_eq!(
        exit_code(&output),
        EXIT_FAIL,
        "a genuine per-navigation memory leak must fail the process under --check even at a \
         {LOOSENED_MULTIPLIER}x-loosened budget, stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("nav-leak-rss-growth-ratio") && stderr.contains("budget violated"),
        "stderr must name the violated growth-ratio metric, got:\n{stderr}"
    );

    // The note (always printed on FAIL too, via the harness's `finish_
    // single`) must name the fitted slope and the projected-growth
    // percentage the brief requires, in addition to the ratio itself
    // stderr already names above.
    assert!(
        stderr.contains("soak nav-leak:") && stderr.contains("fitted slope"),
        "stderr must name the fitted slope, got:\n{stderr}"
    );
    let slope: f64 = stderr
        .split("fitted slope ")
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .and_then(|num| num.parse().ok())
        .expect("stderr must carry a parseable fitted-slope number");
    assert!(
        slope > 0.0,
        "a genuine retention leak must fit a strictly positive slope, got {slope}"
    );
    assert!(
        stderr.contains("projected growth"),
        "stderr must name the projected growth, got:\n{stderr}"
    );
}

/// Anti-no-op pair: the identical micro run WITHOUT the retention hook must
/// PASS — proves the FAIL above comes from the hook actually leaking, not
/// from the scenario being unconditionally broken.
#[test]
fn without_the_retention_hook_the_same_micro_run_passes() {
    let mut cmd = helm_cli();
    cmd.args(["soak", "nav-leak", "--check"]);
    for (key, value) in base_envs() {
        cmd.env(key, value);
    }
    cmd.env("HELM_SOAK_MULTIPLIER", LOOSENED_MULTIPLIER);
    cmd.env_remove("HELM_SOAK_NAV_LEAK_RETENTION_HOOK_BYTES");
    let output = cmd
        .output()
        .expect("helm-cli binary must spawn and run to completion");
    assert_eq!(
        exit_code(&output),
        EXIT_PASS,
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

// -- (b) forced probe-unavailable: SKIPPED exit code --

/// `HELM_SOAK_NAV_LEAK_FORCE_PROBE_UNAVAILABLE` is a test-only override (see
/// `src/soak/nav_leak.rs`'s doc comment on the env var): the real RSS probe
/// works on the platform this suite runs on (Linux/macOS/Windows all have a
/// real `current_rss_bytes` implementation), so this is the only way to
/// drive the scenario's SKIPPED precondition path through the real CLI.
#[test]
fn forced_probe_unavailable_skips_with_the_skipped_exit_code() {
    let mut cmd = helm_cli();
    cmd.args(["soak", "nav-leak"]);
    for (key, value) in base_envs() {
        cmd.env(key, value);
    }
    cmd.env("HELM_SOAK_NAV_LEAK_FORCE_PROBE_UNAVAILABLE", "1");
    let output = cmd
        .output()
        .expect("helm-cli binary must spawn and run to completion");

    assert_eq!(
        exit_code(&output),
        EXIT_SKIPPED,
        "a forced-unavailable probe must SKIP, never silently pass, stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("memory probe unavailable"),
        "stderr must state the shortfall, got:\n{stderr}"
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout.to_uppercase().contains("PASS"),
        "SKIPPED must never print a PASS-shaped line, got:\n{stdout}"
    );
    assert!(
        !stdout.contains("nav-leak-rss-growth-ratio"),
        "SKIPPED must not print a metric report line (nothing was measured), got:\n{stdout}"
    );
}

/// Anti-no-op pair: the identical micro run WITHOUT the forced-unavailable
/// override must not SKIP — proves the SKIP above comes from the override,
/// not from the scenario always skipping.
#[test]
fn without_the_forced_override_the_same_micro_run_does_not_skip() {
    let mut cmd = helm_cli();
    cmd.args(["soak", "nav-leak"]);
    for (key, value) in base_envs() {
        cmd.env(key, value);
    }
    cmd.env_remove("HELM_SOAK_NAV_LEAK_FORCE_PROBE_UNAVAILABLE");
    let output = cmd
        .output()
        .expect("helm-cli binary must spawn and run to completion");
    assert_ne!(
        exit_code(&output),
        EXIT_SKIPPED,
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
