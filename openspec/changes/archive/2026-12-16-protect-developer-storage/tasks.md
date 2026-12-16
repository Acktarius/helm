## 1. Contracts and regression fixtures

- [x] 1.1 Reproduce the zero-byte total in `managed_product_loop` with a single candidate beyond the size budget. Verify the current CLI fails the pending-total assertion before changing it.
- [x] 1.2 Add testkit fixtures for changing free space, stable volume identities, mixed build output and uncertain owners. Verify deterministic transitions with a stepped clock and no host settings changes.
- [x] 1.3 Define additive protection settings, reports, action previews, jobs and health in `helm-api`. Review snapshots and verify existing managed commands and saved plans still deserialize unchanged.
- [x] 1.4 Implement versioned local settings, example data, shared descriptions and validation. Test invalid scopes, drive replacement, malformed sizes, default-off permissions, dry runs and legacy configuration loading.

## 2. In-place discovery and coverage

- [x] 2.1 Share bounded discovery and resumable sizing between intake and protection. Verify the regression from 1.1 passes, aliases and hard links do not inflate recovery estimates, and cancelled scans remain partial.
- [x] 2.2 Identify per-worktree Cargo intermediates and actual cache paths in both project and managed directories. Test a profile-free shell, two output trees, a live executable and a referenced hook binary.
- [x] 2.3 Classify temporary and test output using ownership and completion evidence. Verify pinned shared temp, mixed content and unknown files are excluded.
- [x] 2.4 Reconcile supervised session completion. Test active descendants, launcher exit, PID reuse, lost supervision, missing end records and idempotent recovery.
- [x] 2.5 Extend protection-only project rules to monitored paths. Test malformed rules, tracked files, nested exclusions, links and volume escapes with no mutation.
- [x] 2.6 Expose `managed protect status` and `scan` with paged JSON and text summaries. Verify a scan creates no leases, redirects or project files and reports unsupported coverage.

## 3. Safe reclamation

- [x] 3.1 Build the eligibility and priority policy using shared safety checks. Verify idle verified output is selected before cache excess and missing checks, active jobs, Git work, pins, keep periods and unknown contents block removal.
- [x] 3.2 Implement revision-bound previews and explicit manual confirmation in `managed protect clean`. Test expiry, path swaps, new writes, revocation and rejection of legacy plans.
- [x] 3.3 Add bounded, identity-checked in-place deletion through platform and operation workers. Verify a tree larger than 200,000 entries completes in batches without moving it or holding the settings writer lock across deletion.
- [x] 3.4 Journal partial progress and expose cancellation and recovery. Interrupt a batch, replace its target and verify the replacement survives, stale consent fails and completed removals are never offered for undo.
- [x] 3.5 Report logical estimates, removal outcomes and observed free-space change separately. Test hard links, open handles and concurrent writers that leave the reserve unmet.

## 4. Space checks and participating jobs

- [x] 4.1 Implement per-volume pressure decisions, projected growth and recovery margin. Verify healthy checks avoid full walks, rapid growth triggers early action and an exhausted policy reports the deficit.
- [x] 4.2 Coordinate reservations across processes with stable ordering. Test simultaneous 6 GiB requests against 23 GiB free and a 15 GiB reserve, volume aliases, multi-drive rollback and ambiguous orphan records.
- [x] 4.3 Add `managed protect run` using existing supervision without environment injection. Test unchanged paths, held launch, retry, cancellation, child failure, release and exit-code propagation.
- [x] 4.4 Add independent user scheduler definitions and `managed protect check`. Verify the five-minute cadence, overlapping runs, stale command detection, startup and job checks against isolated scheduler fixtures.
- [x] 4.5 Implement `configure`, `repair` and `disable` with JSON previews. Simulate installation failure, stale results and a disable during cleanup. Verify no partial enablement or changes to the old daily job.

## 5. Tool coverage and migration

- [x] 5.1 Add sccache detection and scoped budget support. Verify no change to cache location and review-only fallback when native maintenance cannot be safely confined.
- [x] 5.2 Cover npm, pnpm, pip and uv caches with per-tool fixtures. Verify supported actions respect scope and consent and unavailable tools never trigger generic deletion.
- [x] 5.3 Surface installed dependencies, worktrees, Docker and WSL consumption for review. Test inaccessible storage and confirm no automatic prune, worktree removal or virtual disk modification.
- [x] 5.4 Offer a separate routing removal preview through existing wiring ownership records. Verify in the wiring sandbox that modified values, other hooks, redirects during upgrade and all existing files survive unless a specific owned setting was approved for removal.

## 6. Desktop and terminal

- [x] 6.1 Add shared commands, Tools and Settings entries and keyboard-first enablement. Verify desktop DOM and TUI tests complete setup with no managed location, hooks or destination.
- [x] 6.2 Show live per-drive health, pending totals, commitments, review, recovery, repair and Operations progress. Verify a missing task is visible without restarting and manual permanent removal requires confirmation.
- [x] 6.3 Retain Advanced location, wiring, Scan & Move and quarantine paths. Run existing managed settings, undo and navigation tests and verify settings search still opens each editor.

## 7. Product verification and documentation

- [x] 7.1 Exercise the real CLI against isolated disposable fixtures from a profile-free shell. Verify the free-space goal with controlled capacity, safe deletion, held job admission and unchanged active, pinned and unknown files. Record the e2e outcome here.
- [x] 7.2 Exercise the WebView2 and terminal harnesses for keyboard setup, broken schedule, review and cancellation. Record outcomes and any platform evidence gaps here.
- [x] 7.3 Benchmark Windows scans and deletion on representative disposable trees, including time to first reclaimed bytes and concurrent command responsiveness. Record results in the benchmark guide and guard traversal work counts in tests.
- [x] 7.4 Update the settings and agent guides, managed session setup, user guide, command help and configuration examples. Verify documented JSON and dry-run examples and describe upgrade, rollback and external-writer limits.
- [x] 7.5 Run scoped integration suites, API snapshot checks, formatting, Clippy and strict OpenSpec validation. Record pass or failure and platform coverage before archiving.

## Verification on Windows

- **CLI product loop (7.1)** — Passed. The three Forge steps in `e2e.json` ran from a profile-free shell with a disposable configuration. The CLI enrolled a folder without writing routing settings, removed all 303 reviewed files, then stopped another run at 256 of 2,503 files. A replacement tree survived reuse of the cancelled plan. The 58 managed integration tests also passed, including an oversized job held before launch, release after child failure, two independent Cargo targets, a live compiler lock, preserved executables, Git exclusions, pins, mixed contents, legacy quarantine and undo. Controlled free-space samples exercise the 23/15/6 GiB concurrent admission case in core. The host volume was never filled for a test.
- **Large tree (3.3, 7.3)** — The Windows CLI benchmark removed 200,003 disposable files in place. See the benchmark guide for timing and measured free-space change. The operations worker test verified the same count in batches no larger than 256 and termination on a failed batch.
- **Scheduler (4.4)** — Native XML tests verified five-minute cadence, distinct daily and protection tasks, original worker path and stale path detection. Isolated core and CLI fixtures covered overlap, missing schedule, failed setup, repair, failed removal and background error reporting. No real scheduled task was installed or changed.
- **Desktop and terminal (7.2)** — Passed on Windows. The native WebView2 keyboard journey used a fresh profile and built desktop and CLI executables. It enabled manual monitoring without a managed location, blocked an empty deletion, cancelled review, detected a missing schedule in the open settings panel, then exercised the existing Advanced settings, quarantine and undo path. The 21 terminal tests covered opening Developer Storage, setup, repair preview, confirmation and cancellation. The desktop DOM suite also exercised Stop during a pending deletion.
- **Frontend checks** — TypeScript, Vite and 136 focused tests passed. The full Vitest run exposed a stale navigation label and command inventory, plus three tests run outside their fixture directory. All 50 tests in those five files passed after correction. Five other assertions also failed on unchanged base f0487b2c (split operation title, toolbar dismissal, file-row hover, preview number styling and transfer footer). Those unrelated failures remain.
- **Core** — All 83 managed tests passed, including repeated reconciliation with a matching supervision receipt, keep periods, owner identity changes, lost supervision, expired temporary output ahead of cold compiler data, and cache exclusion. The supervisor tests cover successful exits and lost supervision. A process disappearing without evidence never authorizes deletion.
- **Release checks (7.5)** — Scoped Windows Rust suites, the helm-api public schema and compatibility tests, workspace rustfmt, workspace Clippy with all targets and warnings denied, strict OpenSpec validation and the Forge product loop passed. The UI baseline exceptions above are separate from the scoped results.
- **Broader Rust checks** — The first workspace run caught a missing registry snapshot entry for `managed.storage`. The updated snapshot passed. The archive navigation, VCS and CLI ignore cases passed when repeated outside the Git checkout. After Cargo stopped at the first failing suite, the remaining CLI tests and non-soak workspace test binaries ran separately. Ten failures outside Developer Storage remained on isolated retries. They concern serialization of empty pinned commands, two binding metadata checks, the system menu, Find scope, CLI provider inventory, a VFS worker count and three operations tests covering conflict order, path negotiation and journal batching. No separate Rust baseline build was run. The full workspace is not green.
- **Concurrent admission (4.3)** — A real CLI regression failed with a held check lock before the fix. After the fix all 11 protection cases passed. A fitting job launched under that lock, an oversized job reported its deficit, and neither wrote a background error. In a separate process test, two jobs each requested 67% of measured capacity without filling the disk. Exactly one ran, the other reported a shortfall, and a waiting job started after release. The final reservation total was zero.
- **Scope** — Tool caches without a verified scoped maintenance operation remain review-only. A missing session end without matching supervisor evidence also remains review-only. No Linux or macOS execution evidence was collected.
