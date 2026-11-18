## 1. Baseline and contracts

- [x] 1.1 Measure native CLI copy and Skip All on the audited dataset; preserve executable and exact output/content verification.
- [x] 1.2 Verify the fresh single-thread robocopy reference and record provenance, metrics and ranked bottlenecks.

## 2. Engine and persistence

- [x] 2.1 Add failing stepped-clock small-file timing tests, then implement bounded job-wide byte/file rates; retain pause, conflict, stall and rename regressions.
- [x] 2.2 Separate skipped byte work from transferred bytes, recover known facts and preserve unknown legacy facts; verify replay and API snapshots.
- [x] 2.3 Batch safe non-mutating skips and journal writes; verify fresh-collision fallback, cancellation, sync failure, torn-tail recovery and bounded work.
- [x] 2.4 Remove measured execution overhead without weakening mutation fences; verify parallel stop, recovery and Undo suites plus native throughput.

## 3. Consumers and performance gate

- [x] 3.1 Update core/API bindings, CLI, desktop and TUI for the new facts; verify scoped tests and type checks.
- [x] 3.2 Show useful small-file details, source parent and truthful skipped history; fix initial history paging and verify presentation regressions.
- [x] 3.3 Add the named CLI small-file benchmark and documented budget; verify output and budget checking through the real entry point.

## 4. Acceptance and finish

- [x] 4.1 Alternate native before/after/reference runs on the audited dataset, verify exact output and record minimum/median/range and skip improvement.
- [x] 4.2 Verify desktop progress and Skip All through the existing native harness; record the explicit product-loop outcome and limits.
- [x] 4.3 Run scoped tests, lint/format and OpenSpec validation; inspect downstream consumers and retain explicit pre-existing findings.
- [ ] 4.4 Record evidence and reviewed implementation, complete the implementation tasks and commit the coherent change; do not push.

After implementation is complete, follow AGENTS.md to archive the change, perform ADR judgment and commit the archive.
