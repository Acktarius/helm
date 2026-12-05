## 1. Shared primitives

- [x] 1.1 Move `glob_match` / `BasenameExclusions` from `helm-core::name_filter` into `helm-vfs::name` unchanged and re-point Find's call sites. Verify: `cargo test -p helm-vfs` and `cargo test -p helm-core` with Find's matching and criteria tests unchanged and green.
- [x] 1.2 Extract the streaming SHA-256 hasher from `helm-ops/src/split_combine.rs` into a shared `helm-ops` hashing module, or reuse it if `duplicates-and-checksums` has already extracted it. Split/combine use it unchanged. Verify: `cargo test -p helm-ops` split/combine tests green, plus known-vector tests for the shared module.
- [x] 1.3 Write the ADR (next free number): verify-before-publish via staged read-back, the generic loop for verified or limited items, token-bucket limits on the engine clock, filter syntax shared with Find. Update `docs/adr/README.md`, and add `docs/tech-stack.md` notes that pattern matching and SHA-256 are reused, with no new crate. Verify: the docs link check and ADR index entry exist.

## 2. VFS staged read-back

- [x] 2.1 Add `Capabilities::staged_readback` (default false, path-honest in the mount facade) and `WriteHandle::finish_after_check`. Implement it for `LocalProvider` and the SFTP provider, with poisoned-handle refusal and abandon-on-mismatch. Verify: `cargo test -p helm-vfs` covering default unsupported, match publishes, mismatch leaves the occupant, no staging leftovers, the SFTP fixture, and the mounted facade per path.
- [x] 2.2 Implement FakeVfs staged read-back with a per-instance switch, separate read-back counters, and the corrupt-byte and read-back-error faults. Verify: `cargo test -p helm-testkit`.

## 3. Engine: options, filter, verify, rate limit

- [x] 3.1 Add `TransferOptions` to Copy, Move, CopyTo and MoveTo with validation (pattern caps, limit range) and typed refusals, including `verify_unavailable` at submission. Verify: `cargo test -p helm-ops`, with the existing suites unchanged under default options.
- [x] 3.2 Apply the filter in `plan::scan`: prune excluded folders before listing, keep selected roots, plan folders only for copied content, record `FilterCounts`, and expand filtered moves per file, keeping non-empty source folders. Verify: FakeVfs tests asserting list-call counters (pruned folders never listed), no collision on excluded names, the nothing-matched outcome, and filtered move semantics.
- [x] 3.3 Implement verification in the runner: hash source chunks, use `finish_after_check` read-back, route verified items to the generic loop, check before any overwrite backup, record `verify_mismatch` / `verify_unreadable` failures, offer retry under Ask, and verify before deleting the source in copy-then-delete moves. Verify: FakeVfs fault tests for mismatch on free and occupied destinations, the move source kept, retry success, rename moves not applicable, and an undo receipt that has no effect for failed items.
- [x] 3.4 Implement `RateLimiter` (token bucket with debt) on the engine `Clock`, with job and global buckets, a condvar wait woken by pause, cancel and limit change, segment-debt accounting for fast-path items, the generic loop for items starting under a limit, and `SetJobSpeedLimit`. Verify: stepped-clock unit tests for grants, burst, debt and rate change, and engine tests with a waiter that advances the stepped clock, asserting bytes granted per stepped interval, reproducible wait sequences, shared global budget, minimum wins, cancel and pause during a wait. No wall-clock assertions.
- [x] 3.5 Extend observation with filter counts, verify counts and phase, effective limits and the waiting flag. Throttle waits count as transfer time. Verify: `cargo test -p helm-ops` observation tests, and the progress-emission sequence unchanged for unfiltered, unverified, unlimited fixtures.
- [x] 3.6 Journal the options, limit changes and filter counts behind a format transition, and recover old journals with defaults. Verify: recovery tests for kept options, last-wins limit, an older journal unchanged, an older reader's refusal, a kill during read-back (crash-simulation), and deferred-preparation imports applying the recorded filter.

## 4. Core, API and settings

- [ ] 4.1 Add the shared filter text parser (TC form, quotes, folder `\` and `/`) with typed errors, the `ParseTransferFilter` query, and options on core transfer submission paths (dialog confirm, drops, paste, captured destinations). The `transfer.verify` default applies when no choice is given. Verify: `cargo test -p helm-core` parser and submission tests.
- [ ] 4.2 Add `[transfer] verify` and `speed_limit` to the settings store with validation, the example file entry, and core wiring of saved `speed_limit` to the engine's global limiter. Verify: `cargo test -p helm-core` load/save/validation and a running-job global-limit test.
- [ ] 4.3 Add the `helm-api` wire types, command, query, observation fields and error kinds, and update the snapshot deliberately with a version note. Verify: `cargo test -p helm-api`, with the `insta` snapshot reviewed.

## 5. CLI (P2 product loop)

- [ ] 5.1 Add `--filter`, `--include`, `--exclude-files`, `--exclude-folders`, `--match-case`, `--verify`/`--no-verify` and `--speed-limit` to `helm-cli copy/move`, add `helm-cli jobs speed-limit`, and include filter, verify and limit fields in `--json` summaries. `settings set transfer.*` supports `--json` and `--dry-run`. If the general settings `--json`/`--dry-run` follow-up from `docs/settings-ux.md` has not landed, add both for `settings set` here. Verify: `cargo test -p helm-cli` with insta snapshots of the JSON.
- [ ] 5.2 E2E via `helm-cli` against fixture trees, asserting domain side effects: a filtered copy with `node_modules` pruned (destination tree and counts); a verified copy (contents equal, verified count); a verified copy into a read-back-disabled FakeVfs mount refused; a running job's limit lifted through a `helm-cli workspace` session's `SetJobSpeedLimit` command, and a stopped queue's job limit changed via `jobs speed-limit` before recovery; a 4 MiB copy at `1M` taking at least 3 s (lower bound only); and a saved `transfer.speed_limit` (`UpdateSettings` in the session) reaching a running job. Verify: non-soak `helm-cli` integration targets pass.
- [ ] 5.3 Bench check that the unlimited per-chunk limiter cost is negligible: add a `helm-cli bench` comparison row (unlimited vs pre-change baseline) and a verify-on row for visibility. Run the copy-tree soak only if the user requests it. Verify: `helm-cli bench --check` within budget.

## 6. Desktop and TUI

- [ ] 6.1 Desktop: regenerate API types. Add transfer dialog Options (filter field with live interpretation and inline errors, a Verify checkbox showing unavailable reasons and the remote read-back note, a speed-limit field) and a summary that states pre-filter totals. Add Details and history filter, verify and limit presentation, the Details speed-limit control, and a "Copy and move" group in Settings → General with search synonyms and Reset to default. Verify: Vitest unit and DOM tests, the contrast gate, `vite build`, and one Playwright run of the dialog through keyboard only.
- [ ] 6.2 TUI: the same dialog options, Details and history fields, speed-limit control and settings rows. Verify: `cargo test -p helm-tui` render and keyboard tests.

## 7. Docs

- [ ] 7.1 Update `docs/user-guide.md` (filters, verify and what it proves, including the page-cache and SFTP read-back notes, speed limits), `docs/tc-migration.md` ("Only files of this type", Verify and the speed limit mapped to Helm, with differences such as basename-only patterns), `docs/running-helm.md` (CLI flags and `jobs speed-limit`), `docs/agent-settings-guide.md` (`transfer.verify`, `transfer.speed_limit` common requests) and the `docs/settings-ux.md` quick-check row. Mark the gap in `docs/roadmap.md` §8. Verify: workspace clippy (`-D warnings`), `cargo fmt --check`, and non-soak workspace tests pass.
