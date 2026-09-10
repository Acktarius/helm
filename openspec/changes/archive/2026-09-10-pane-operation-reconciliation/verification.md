# Operation reconciliation verification

Final verification passed after both final-review corrections on 2026-09-10. All 19 tasks are complete; known unrelated issues and platform limits are explicit below.

## Scope and production paths

| Requirement | Production path | Evidence |
| --- | --- | --- |
| Clear only proven Copy sources and preserve newer input | Core captures source rows before accepted jobs and reconciles terminal file outcomes against selection/context revisions | CLI operation reconciliation; deterministic core races; native partial Copy and newer-input flows |
| Explicit selection restore | Shared `select.restore_previous` command uses one verified snapshot per tab; desktop context menu exposes core availability | Core restore tests; CLI restore; native restore checks unchanged files and queue |
| Nearby removal cursor and verified rename | Core compares captured row stamps/context and optional provider object identity; listing workers supply metadata | Core operation tests, local/FakeVfs identity tests; CLI Move/Delete/Rename; native Move/Trash/Rename/Undo |
| Pending Cut is distinct from marks | Core stages stamped sources and decorates bounded row windows; desktop and TUI render distinct state | Core pending-cut and slot-reuse regressions; CLI partial Cut; native Cut/Paste |
| Ownership cannot clear a newer Cut | Native publication returns its own evidence; revision-checked observations dispatch an offer-scoped command through the bridge | Platform ownership tests; core scoped-loss tests; native GTK tests; observer/controller tests |
| Visible completion feedback | Workspace query reconciles before snapshot; desktop refreshes visible windows after terminal jobs and clipboard actions | Task 3.9 Workspace/overlapping-response regressions, menu lifecycle native red/green, and seven-flow acceptance |

## Identity and platform limits

Local Unix rename continuity uses device, inode and birth timestamp from existing
worker metadata. Providers without that evidence decline identity continuity.
Generic rescan epochs invalidate old row IDs and saved selection; the change does
not infer identity from names or restore old IDs across an epoch.

Linux clipboard ownership is exercised with a real GTK peer on isolated display
`:94`. Windows and macOS platform adapters cross-compile; neither has native
runtime acceptance here. macOS retains consumed clipboard content because it
cannot atomically check ownership and clear it.

## API and consumers

The optional `FileExport.cut_offer` field is omitted for ordinary exports and
Copy. Existing JSON without it remains readable; the optional scoped cleanup
argument preserves legacy explicit unscoped callers. Schema snapshots and desktop
types are updated together. This requires no stored-data migration or wire-version
bump. Rust struct constructors do require the new fields; workspace consumers
are updated together. No crate publication/version bump is part of this change;
a separate published release must account for that source compatibility break. CLI and TUI consume core row/cursor/restore state; neither invents a second
operation reconciliation model.

## Executed verification

Completed on the settled production tree:

| Check | Result |
| --- | --- |
| `cargo test --workspace --exclude helm-cli --no-fail-fast -- --test-threads=1` | Exit 0; 2,969 passed, 13 ignored across 141 result blocks |
| `cargo test -p helm-cli --lib` | Exit 0; 169 passed |
| Frontend `npx vitest run --maxWorkers=2` followed by contrast, row-motion and icon-clamp scripts | Exit 0; 2,470 tests in 280 files; all 98 gated contrast checks, row-motion and icon-clamp checks pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | Exit 0 |
| Affected-package `cargo fmt --check` | Exit 0; full-workspace exception below |

`cargo build -p helm-desktop --features e2e-testing --release` exited 0.
`forge e2e run --session 20260910T065327Z-pane-operation-reconciliation-7a9501`
then exited 0: all seven real native flows, nine CLI domain-outcome tests, and
all three deterministic core suites passed (49 operation, 12 pending-Cut, 12 Restore tests). The native binary SHA256 is
`3e3216983fe270458e55f9afed564d83afa5209542e97c30c033299a59380973`.

Durable logs, per-flow JSON, screenshots and the byte-identical official Forge
result are in `docs/reports/pane-audit-2026-09-09/verification/operation-reconciliation/`.
The native report records packaged asset hashes and repeat commands.

## Product loop

Copy/Move/Delete/Rename change real fixture bytes and core pane state through the
CLI. Native flows use real XTest input and read-only DOM inspection, then compare
filesystem and queue hashes. Restore proves that marks change while files and
queue do not. New input during a parked job wins over later completion. Native
startup initially failed because Xephyr had stopped; the existing display setup
was restarted and all unchanged steps rerun successfully.

## Final-review corrections

The first final review refused completion despite green native examples. R1 now
captures source row/stamp identity under the submission listing lock and validates
it under the same lock as completion mark mutation. A replacement before first
reconciliation cannot enter Restore; an empty latest Copy snapshot retires an
older snapshot. R2 includes independently captured Cut destinations in partial
outcome proof, even after marks and cursor move away and while watch events wait.
Three exact assertion-red/green regressions prove these cases; independent task
reviews approve both fixes. Evidence and the initial rejected final review are
preserved in the audit report directory. The final independent full-session re-review returned READY after this renewed
workspace and native verification; its report is preserved as FINAL-REVIEW.md
in the audit evidence directory.

## Review and workflow

All behavior tasks and group integrations have independent approvals. The final
full-session review is recorded in the Forge session. The optional vendor OpenSpec
verify skill is absent, so no replacement sweep was invented. Strict OpenSpec
validation passes; six additive requirements across five capabilities have no
heading collisions with their main specs.

## Existing unrelated failures

`cargo fmt --check` reports only pre-existing formatting drift in
`crates/helm-ops/tests/file_outcome_bytes.rs`; this change does not edit that file.
Affected-package formatting passes. CLI soak tests are excluded by repository
policy. The known real-connections-store CLI test and unrelated archived-path
screenshot test were not part of this scoped CLI/native run.

F157 records an unchanged Find-jump race (related to F84): a listing can finish
between a failed basename lookup and the completion check. It failed one broad
run after passing earlier runs. Single-thread verification does not fix that
race; the assertion remains unchanged and the focused follow-up is recorded.

F155 records pre-existing unversioned queue-cache response ordering. The new pane
refresh hook uses its own addressed Job response, so that cache cannot suppress
terminal pane refresh. F156 records the existing shared generated permission file
between default and e2e builds; final verification serializes default checks,
then the e2e build, then native execution.

An initial broad build exhausted disk space and interrupted checks. Cleaning only
the generated development cache recovered 58 GB. Subsequent Rust checks used
`CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
CARGO_BUILD_JOBS=2`; this changes build footprint, not product features. Interrupted
results are not counted as passes.
