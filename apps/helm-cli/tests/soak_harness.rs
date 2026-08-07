//! Integration tests for the `soak` subcommand family (Forge group 2 of
//! `phase-7-soak-release-gate`): outcome model, exit codes, `--check`
//! semantics, the JSONL `--report`, and the guarded fixture root —
//! exercised through the built binary, exactly like `tests/bench.rs` does
//! for `bench`.
//!
//! `copy-tree` (group 3), `watch-storm` (group 4), and `nav-leak` (group 5)
//! are registered now — see `tests/soak_copy_tree.rs`,
//! `tests/soak_watch_storm.rs`, and `tests/soak_nav_leak.rs` for their own
//! coverage; `remote-transfer` (group 6) is not registered yet. This
//! group's own hidden `_selftest` subcommand drives the outcome/report/
//! exit-code plumbing through the real CLI independently of any real
//! scenario. See `src/soak.rs`'s module doc comment.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::Path;
use std::process::{Command, Output};

fn helm_cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_helm-cli"))
}

fn run(args: &[&str]) -> Output {
    helm_cli()
        .args(args)
        .output()
        .expect("helm-cli binary must spawn and run to completion")
}

/// Like [`run`], but with extra environment variables set on the child —
/// e.g. `copy-tree`'s hidden `HELM_SOAK_COPY_TREE_MICRO_ENTRIES` test knob
/// (see `tests/soak_copy_tree.rs`), so a test that only cares about the
/// harness's own PASS/FAIL/NOT-IMPLEMENTED plumbing doesn't pay for a real
/// smoke/full-scale scenario run.
fn run_with_env(args: &[&str], envs: &[(&str, &str)]) -> Output {
    let mut cmd = helm_cli();
    cmd.args(args);
    for (key, value) in envs {
        cmd.env(key, value);
    }
    cmd.output()
        .expect("helm-cli binary must spawn and run to completion")
}

/// Distinct process exit codes the harness promises: 0 PASS, 1 the generic
/// error code (FAIL under `--check`, or a structural "not implemented"),
/// 3 SKIPPED. Pinned here once so every test below reads as "this outcome
/// -> this code" rather than a bare magic number.
const EXIT_PASS: i32 = 0;
const EXIT_FAIL: i32 = 1;
const EXIT_SKIPPED: i32 = 3;

fn exit_code(output: &Output) -> i32 {
    output
        .status
        .code()
        .unwrap_or_else(|| panic!("process must exit with a code, not a signal"))
}

// -- PASS --

#[test]
fn selftest_pass_exits_zero_and_prints_a_report_line() {
    let output = run(&["soak", "_selftest", "--outcome", "pass"]);
    assert_eq!(
        exit_code(&output),
        EXIT_PASS,
        "stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("selftest-metric:") && stdout.contains("OK"),
        "expected an OK report line, got:\n{stdout}"
    );
}

#[test]
fn selftest_pass_exits_zero_even_under_check() {
    let output = run(&["soak", "_selftest", "--outcome", "pass", "--check"]);
    assert_eq!(exit_code(&output), EXIT_PASS);
}

// -- FAIL: `--check` gates whether it fails the process (bench parity) --

#[test]
fn selftest_fail_without_check_still_exits_zero() {
    let output = run(&["soak", "_selftest", "--outcome", "fail"]);
    assert_eq!(
        exit_code(&output),
        EXIT_PASS,
        "a bare FAIL without --check must not fail the process (mirrors `bench` without \
         --check), stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("OVER BUDGET"),
        "the metric must still print its real OVER BUDGET verdict, got:\n{stdout}"
    );
}

#[test]
fn selftest_fail_under_check_exits_fail_code_and_names_the_metric() {
    let output = run(&["soak", "_selftest", "--outcome", "fail", "--check"]);
    assert_eq!(
        exit_code(&output),
        EXIT_FAIL,
        "stdout:\n{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("selftest-metric") && stderr.contains("budget violated"),
        "stderr must name the violated metric with its measured value and budget, got:\n{stderr}"
    );
}

/// Anti-no-op pair: FAIL's exit code must differ from SKIPPED's — proves
/// the two are not accidentally sharing a code.
#[test]
fn fail_and_skipped_exit_codes_are_distinct() {
    let fail = run(&["soak", "_selftest", "--outcome", "fail", "--check"]);
    let skipped = run(&["soak", "_selftest", "--outcome", "skip"]);
    assert_ne!(
        exit_code(&fail),
        exit_code(&skipped),
        "FAIL ({}) and SKIPPED ({}) must use distinct exit codes",
        exit_code(&fail),
        exit_code(&skipped)
    );
}

// -- SKIPPED: unconditional, regardless of `--check` --

#[test]
fn selftest_skip_exits_skipped_code_without_check() {
    let output = run(&["soak", "_selftest", "--outcome", "skip"]);
    assert_eq!(
        exit_code(&output),
        EXIT_SKIPPED,
        "SKIPPED must use its own exit code even without --check, stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.is_empty(),
        "SKIPPED must state its shortfall on stderr"
    );
}

#[test]
fn selftest_skip_exits_skipped_code_under_check_too() {
    let output = run(&["soak", "_selftest", "--outcome", "skip", "--check"]);
    assert_eq!(exit_code(&output), EXIT_SKIPPED);
}

/// Spec: "Skip is not a pass" — SKIPPED must never print a bare PASS-style
/// success line, and stdout must carry no fabricated metric report line
/// (SKIPPED measured nothing).
#[test]
fn selftest_skip_prints_no_metric_line() {
    let output = run(&["soak", "_selftest", "--outcome", "skip"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout.contains("selftest-metric:"),
        "SKIPPED must not print a metric report line (nothing was measured), got:\n{stdout}"
    );
}

// -- Unregistered scenarios fail closed (never SKIPPED, never PASS) --

#[test]
fn unregistered_named_scenario_fails_closed_not_skipped() {
    // `copy-tree` (group 3), `watch-storm` (group 4), and `nav-leak`
    // (group 5) are real now — `remote-transfer` (group 6) is not yet, and
    // stands in for it here; see `tests/soak_copy_tree.rs`/
    // `tests/soak_watch_storm.rs`/`tests/soak_nav_leak.rs` for their own
    // coverage.
    let output = run(&["soak", "remote-transfer"]);
    assert_ne!(
        exit_code(&output),
        EXIT_PASS,
        "an unwired scenario must never exit 0 (never a false PASS)"
    );
    assert_ne!(
        exit_code(&output),
        EXIT_SKIPPED,
        "an unwired scenario is a structural gap, not a precondition skip — must not use the \
         SKIPPED exit code"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("not yet implemented"),
        "stderr must name the scenario as not implemented, got:\n{stderr}"
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout.to_uppercase().contains("PASS"),
        "an unwired scenario must never print a PASS-shaped line, got:\n{stdout}"
    );
}

#[test]
fn unregistered_named_scenario_fails_closed_even_without_check() {
    // Unlike a real FAIL, "not implemented" is unconditional — `--check`
    // is not what makes this fail.
    let with_check = run(&["soak", "remote-transfer", "--check"]);
    let without_check = run(&["soak", "remote-transfer"]);
    assert_ne!(exit_code(&with_check), EXIT_PASS);
    assert_ne!(exit_code(&without_check), EXIT_PASS);
}

// -- `soak all`: never claims a scenario is PASS/SKIPPED when it is simply
// unwired, and fails the process. --

#[test]
fn soak_all_reports_every_scenario_not_implemented_and_fails() {
    // `copy-tree` (group 3), `watch-storm` (group 4), and `nav-leak`
    // (group 5) are real now, so `soak all` (default smoke profile)
    // actually runs them here rather than reporting them NOT IMPLEMENTED.
    // Their own PASS/FAIL/report coverage lives in
    // `tests/soak_copy_tree.rs`/`tests/soak_watch_storm.rs`/
    // `tests/soak_nav_leak.rs`; this test only cares about the harness's
    // NOT-IMPLEMENTED plumbing for the still-unregistered one, so it
    // drives all three real scenarios at their hidden micro/test-only
    // scale — a real smoke-scale run of any of them (100,000 entries; a
    // 20s storm; 1,000 navigations) here would turn this otherwise-instant
    // plumbing test into a multi-minute one inside the default `cargo
    // test` suite (repo precedent: smoke/full-scale work runs as dedicated
    // CI steps, never inside `cargo test --workspace`).
    let output = run_with_env(
        &["soak", "all"],
        &[
            ("HELM_SOAK_COPY_TREE_MICRO_ENTRIES", "300"),
            ("HELM_SOAK_WATCH_STORM_MICRO_STORM_MS", "1200"),
            ("HELM_SOAK_WATCH_STORM_MICRO_SET_SIZE", "5"),
            ("HELM_SOAK_WATCH_STORM_OP_DELAY_MICROS", "60000"),
            ("HELM_SOAK_NAV_LEAK_MICRO_ITERATIONS", "100"),
            ("HELM_SOAK_NAV_LEAK_MICRO_FOREST_ENTRIES", "50"),
        ],
    );
    assert_ne!(exit_code(&output), EXIT_PASS);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("copy-tree:") && !stdout.contains("copy-tree: NOT IMPLEMENTED"),
        "`copy-tree` (group 3) must no longer be NOT IMPLEMENTED, got:\n{stdout}"
    );
    assert!(
        stdout.contains("watch-storm:") && !stdout.contains("watch-storm: NOT IMPLEMENTED"),
        "`watch-storm` (group 4) must no longer be NOT IMPLEMENTED, got:\n{stdout}"
    );
    assert!(
        stdout.contains("nav-leak:") && !stdout.contains("nav-leak: NOT IMPLEMENTED"),
        "`nav-leak` (group 5) must no longer be NOT IMPLEMENTED, got:\n{stdout}"
    );
    let id = "remote-transfer";
    assert!(
        stdout.contains(id) && stdout.contains("NOT IMPLEMENTED"),
        "summary must name `{id}` as NOT IMPLEMENTED, got:\n{stdout}"
    );
    // `_selftest` is hidden harness-only plumbing, not one of the four
    // release-gate scenarios: `all` must never run it.
    assert!(
        !stdout.contains("_selftest"),
        "`soak all` must not run the hidden selftest scenario, got:\n{stdout}"
    );
}

/// The hidden selftest subcommand must not appear in `soak`'s own help
/// listing.
#[test]
fn selftest_subcommand_is_hidden_from_help() {
    let output = run(&["soak", "--help"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout.contains("_selftest"),
        "`_selftest` must be hidden from `soak --help`, got:\n{stdout}"
    );
    for id in [
        "copy-tree",
        "watch-storm",
        "nav-leak",
        "remote-transfer",
        "all",
    ] {
        assert!(
            stdout.contains(id),
            "`soak --help` must still list the real `{id}` subcommand, got:\n{stdout}"
        );
    }
}

// -- `--report`: appends a parseable JSONL line with provenance --

#[test]
fn report_flag_appends_a_parseable_line_with_expected_fields() {
    let dir = tempfile::tempdir().expect("tempdir must succeed");
    let report_path = dir.path().join("soak-report.jsonl");

    let output = run(&[
        "soak",
        "_selftest",
        "--outcome",
        "pass",
        "--report",
        report_path.to_str().expect("utf8 path"),
    ]);
    assert_eq!(exit_code(&output), EXIT_PASS, "stderr: {:?}", output.stderr);

    let contents = std::fs::read_to_string(&report_path).expect("report file must exist");
    let lines: Vec<&str> = contents.lines().collect();
    assert_eq!(
        lines.len(),
        1,
        "one run must append exactly one line, got:\n{contents}"
    );

    let parsed: serde_json::Value =
        serde_json::from_str(lines[0]).expect("the appended line must parse as JSON");
    assert_eq!(parsed["scenario"], "_selftest");
    assert_eq!(parsed["profile"], "smoke");
    assert_eq!(parsed["outcome"], "pass");
    assert!(
        parsed["metrics"].as_array().is_some_and(|m| !m.is_empty()),
        "metrics must be a non-empty array, got: {parsed}"
    );
    let provenance = &parsed["provenance"];
    for field in ["hostname", "os", "rustc_version", "git_commit"] {
        assert!(
            provenance.get(field).is_some_and(|v| v.is_string()),
            "provenance must carry a string `{field}`, got: {provenance}"
        );
    }
}

/// Two runs against the same `--report` path must accumulate, not
/// overwrite — through the real CLI, not only the unit-level append test.
#[test]
fn report_flag_accumulates_across_repeated_runs() {
    let dir = tempfile::tempdir().expect("tempdir must succeed");
    let report_path = dir.path().join("soak-report.jsonl");
    let report_arg = report_path.to_str().expect("utf8 path");

    for outcome in ["pass", "skip"] {
        run(&[
            "soak",
            "_selftest",
            "--outcome",
            outcome,
            "--report",
            report_arg,
        ]);
    }

    let contents = std::fs::read_to_string(&report_path).expect("report file must exist");
    let lines: Vec<&str> = contents.lines().collect();
    assert_eq!(
        lines.len(),
        2,
        "two runs must accumulate to two lines, got:\n{contents}"
    );
    let first: serde_json::Value = serde_json::from_str(lines[0]).expect("line 1 parses");
    let second: serde_json::Value = serde_json::from_str(lines[1]).expect("line 2 parses");
    assert_eq!(first["outcome"], "pass");
    assert_eq!(second["outcome"], "skipped");
}

// -- Guarded fixture root: `--keep` retains, its absence removes --

fn retained_entries(dir: &Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(dir)
        .expect("fixture-dir must be readable")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("helm-soak-_selftest"))
        })
        .collect()
}

#[test]
fn keep_retains_the_fixture_root_and_prints_its_path() {
    let dir = tempfile::tempdir().expect("tempdir must succeed");

    let output = run(&[
        "soak",
        "_selftest",
        "--outcome",
        "pass",
        "--keep",
        "--fixture-dir",
        dir.path().to_str().expect("utf8 path"),
    ]);
    assert_eq!(exit_code(&output), EXIT_PASS);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("retain"),
        "stderr must state the fixture was retained, got:\n{stderr}"
    );

    let entries = retained_entries(dir.path());
    assert_eq!(
        entries.len(),
        1,
        "--keep must leave exactly one retained fixture root behind, found: {entries:?}"
    );
    assert!(
        entries[0].join("selftest-marker").exists(),
        "the retained root must still contain the marker file the selftest wrote"
    );
}

/// Anti-no-op pair with the test above: the same command without `--keep`
/// must leave nothing behind.
#[test]
fn without_keep_the_fixture_root_is_removed() {
    let dir = tempfile::tempdir().expect("tempdir must succeed");

    let output = run(&[
        "soak",
        "_selftest",
        "--outcome",
        "pass",
        "--fixture-dir",
        dir.path().to_str().expect("utf8 path"),
    ]);
    assert_eq!(exit_code(&output), EXIT_PASS);

    let entries = retained_entries(dir.path());
    assert!(
        entries.is_empty(),
        "without --keep, no fixture root should remain, found: {entries:?}"
    );
}

// -- `HELM_SOAK_MULTIPLIER`: validated the same way `HELM_BENCH_MULTIPLIER` is --

#[test]
fn invalid_multiplier_exits_non_zero_with_stderr_message() {
    let output = helm_cli()
        .args(["soak", "_selftest", "--outcome", "pass"])
        .env("HELM_SOAK_MULTIPLIER", "not-a-number")
        .output()
        .expect("helm-cli binary must spawn and run to completion");
    assert_ne!(exit_code(&output), EXIT_PASS);
    assert!(!output.stderr.is_empty(), "expected an error message");
}

/// Spec: "Multiplier applied and recorded" — `HELM_SOAK_MULTIPLIER=3` must
/// both widen the effective budget in the printed report line (budget
/// comparisons use 3x the strict budget) AND be the value the JSONL
/// report records — proved through the real CLI, not just the `--report`
/// writer's own unit test (which never touches the env var).
#[test]
fn multiplier_is_recorded_and_applied() {
    let dir = tempfile::tempdir().expect("tempdir must succeed");
    let report_path = dir.path().join("soak-report.jsonl");

    let output = helm_cli()
        .args([
            "soak",
            "_selftest",
            "--outcome",
            "pass",
            "--report",
            report_path.to_str().expect("utf8 path"),
        ])
        .env("HELM_SOAK_MULTIPLIER", "3")
        .output()
        .expect("helm-cli binary must spawn and run to completion");
    assert_eq!(exit_code(&output), EXIT_PASS, "stderr: {:?}", output.stderr);

    // selftest's PASS metric is budget 10 — effective budget must be 3x
    // that (30.000), not the strict 10.000, in the printed report line.
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("x 3.00 = 30.000"),
        "report line must show the 3x-scaled effective budget, got:\n{stdout}"
    );

    let contents = std::fs::read_to_string(&report_path).expect("report file must exist");
    let parsed: serde_json::Value =
        serde_json::from_str(contents.lines().next().expect("one line")).expect("parses");
    let metric_multiplier = parsed["metrics"][0]["multiplier"]
        .as_f64()
        .expect("metric must carry a numeric multiplier");
    assert_eq!(
        metric_multiplier, 3.0,
        "the JSONL report must record the applied multiplier, got: {parsed}"
    );
}

/// Anti-no-op pair: the default multiplier (env unset) must NOT be 3 —
/// otherwise the test above could pass for a harness that ignores the env
/// var entirely and hardcodes 3.
#[test]
fn multiplier_defaults_to_one_without_the_env_var() {
    let output = run(&["soak", "_selftest", "--outcome", "pass"]);
    assert_eq!(exit_code(&output), EXIT_PASS);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("x 1.00 = 10.000"),
        "with no HELM_SOAK_MULTIPLIER set, the effective budget must equal the strict budget, \
         got:\n{stdout}"
    );
}
