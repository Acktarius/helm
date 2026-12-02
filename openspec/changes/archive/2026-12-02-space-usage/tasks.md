## 0. Baseline (before any code)

- [x] 0.1 Record a baseline run of `helm-cli bench --check` for the listing benches; save the output in the change folder as `bench-baseline.txt`. Verify: the file exists and the gates pass on unchanged `master`.

## 1. Pane seams (each with a failing test first)

- [x] 1.1 Fix `size_cmp` so directories without a computed total sort after computed ones, in both directions. Verify: a new `listing.rs` test (a 5 MB and a 1 KB computed directory, plus an uncomputed one with raw size 4096) fails first, then passes. The existing sort tests and the 100k re-sort bench stay green.
- [x] 1.2 Add `DirectorySizeHandle::apply_many(&[(VfsName, u64)])`: one lock, one view rebuild, epoch-guarded like `apply`. Verify: unit tests show 500 sizes land with exactly one rebuild (counted), a Rescan between minting and applying discards the batch, and unknown names are skipped.
- [x] 1.3 Add the optional `known_dir_size` lookup to `ListingSession`, consulted only for directory entries on batch insert, targeted insert and Rescan rebuild. Verify:
  - tests show seeded rows report `dir_size_computed = true` after enumeration, after Rescan and after a watch re-insert;
  - with the lookup unset, a counter shows zero calls;
  - `keeps_computed_dir_size` behaviour is unchanged.
- [x] 1.4 Generalise the pre-patch watch observer slot: move the `.helm` / `places.toml` filter into the project-places closure, and let `Workspace` compose project places with an optional usage hook. Verify: the existing project-places watch tests pass unchanged, and a new test shows the observer runs before the patch is applied.

## 2. Usage core (`helm-core/src/usage/`)

- [x] 2.1 Build the retained tree: arena-packed names, directory-only records, roll-up on completion, `MAX_DIR_RECORDS` with `detail_not_retained`. Verify:
  - unit tests for roll-up, the `incomplete` propagation and the record limit, using a small test-only limit;
  - a test that asserts the record count never exceeds the limit while the root total stays exact.
- [x] 2.2 Write the two-worker scanner: LIFO work stack, `ListOptions { max_workers: Some(0) }`, symlink and other-volume exclusion, cancellation checks. Verify:
  - a `proptest` over generated `FakeVfs` trees in which every `done` total equals an independent recursive sum;
  - tests for an unreadable subtree (ancestors `incomplete`), a symlinked directory (`excluded`, never listed) and cancellation (finished branches stay `done`);
  - a counted maximum of 2 concurrent `list` calls.
- [x] 2.3 Add a coalesced flusher: `apply_many` to the registered open listings and `SpaceUsageChanged { generation }` on `global_sender`, at most every 250 ms plus a final flush. Verify: under the stepped test clock, 10 000 completions within one second produce at most 4 events plus the final one.
- [x] 2.4 Implement subtree rescan with generations and an ancestor difference. Verify: tests for a growth of exactly 100 bytes propagated to the ancestors, and for a late older-generation result that cannot clear a newer `stale` mark.
- [x] 2.5 Add the usage watch hook: exact subtraction for a deleted `done` directory; `stale` for creates, file modifications, other deletes and `Rescan`; directory `Modified` ignored. Verify: one unit test per rule, including the Windows echo case, where a directory `Modified` with nothing else changed marks nothing.

## 3. Workspace wiring and commands

- [x] 3.1 Register `select.calculate_all_dir_sizes` and the palette-only `select.clear_dir_sizes` in the command catalog and dispatch. Implement start, rescan-inside-tree, replace-outside-tree and clear. Refuse non-local providers, find results and unavailable tabs with a typed error. Verify:
  - workspace tests for each path;
  - a test that selection, cursor and sort are unchanged after a full scan;
  - a test that the command returns while the provider blocks.
- [x] 3.2 Install the `known_dir_size` lookup and register open listings, both at `navigate_tab` and for already open tabs when a scan starts; unregister on navigation away. Verify:
  - after a scan completes, navigating into `/r/a` and back issues no provider `list` for anything under `/r/a`, beyond the pane's own listings (counted);
  - navigating away does not cancel the scan.
- [x] 3.3 Build the `UsageWindow` decoration in `Workspace::query_list_window`: aligned rows, shares in basis points against the folder total (hidden and filtered entries included), absent shares for unknown, `incomplete` or zero totals, `approximate` when stale, none for find results. Verify:
  - unit tests for alignment, the share of a 40 GiB file in a 100 GiB folder (4 000 bps), the filtered-denominator case and the no-share cases;
  - a test that an idle workspace makes zero usage lookups across navigation, watch batches and window queries.

## 4. API and keymap

- [x] 4.1 Add the `UsageWindow`, `UsageEntry`, `UsageState` and `UsageRunState` types, `WindowResult.usage` (serde default, skipped when `None`) and `Event::SpaceUsageChanged`. Verify: `cargo test -p helm-api` with the schema snapshot deliberately updated, plus a serde round trip in which an older payload without `usage` still deserialises.
- [x] 4.2 Bind `Alt+Shift+Enter` to `select.calculate_all_dir_sizes` in `default.toml`, check `vanilla-tc.toml` and the terminal variant for conflicts, and update the default-bindings and registry snapshots. Verify: `cargo test -p helm-core keymap` and the `command` tests.

## 5. Headless product loop (P2)

- [x] 5.1 Make the scan reachable through `helm-cli workspace`: `exec select.calculate_all_dir_sizes`, a wait for the scan to finish, and `query window` printing `usage`. Add `apps/helm-cli/tests/space_usage.rs`, which uses a real temporary-directory tree to start a scan, wait, enter a subfolder, query, go back and clear. It asserts totals derived from the fixture file lengths, the 1-of-N progress counts, and that the decoration is absent after clearing. Verify: `cargo test -p helm-cli --test space_usage`.

## 6. Frontends

- [x] 6.1 Desktop: render Size column states (spinner with bytes so far, `≥` incomplete, `~` approximate, excluded), a share bar on file and folder rows, and the footer "n / m folders · scanned hh:mm". Re-query the window on `SpaceUsageChanged` and forward `Alt+Shift+Enter`. Verify: Vitest tests for each state's formatting and the share bar, the contrast gate, and `vite build`.
- [x] 6.2 TUI: the same states in text, a share bar when the Size column is wide enough, the footer, and chord handling. Verify: `cargo test -p helm-tui` render tests for each state at narrow and wide widths.

## 7. Overhead and performance gates

- [x] 7.1 Re-run `helm-cli bench --check` and compare with `bench-baseline.txt`. Verify: no listing, sort, filter or watch bench regresses beyond its gate.
- [x] 7.2 Add a `helm-cli bench` scenario for a wide (10 000 subfolders) and a deep (1 deep branch) local tree that reports scan time and peak retained records. Record the results in `docs/benchmarks.md`. Verify: the scenario runs, and the record limit holds. Only change `WORKERS` if the numbers justify it.

## 8. Docs, ADR and the `tc-daily-ergonomics` handoff

- [x] 8.1 Remove the `select.calculate_all_dir_sizes` requirement, the `Alt+Shift+Enter` binding and the related tasks and risks from `openspec/changes/tc-daily-ergonomics`, with a pointer to `space-usage`. Done during planning. Verify: `openspec validate tc-daily-ergonomics --strict` and `openspec validate space-usage --strict` both pass.
- [x] 8.2 Update `docs/user-guide.md` (space usage: how to start, read, drill down, rescan and clear, and its limits) and `docs/tc-migration.md` (`Alt+Shift+Enter`). Verify: the docs build or link check used by `user-docs` passes.
- [x] 8.3 Final verification: `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace --exclude helm-cli`; `cargo test -p helm-cli --lib`; `cargo test -p helm-cli --test space_usage --test dir_size`. Run all of them with `--jobs 2` and `--test-threads=2`. Verify: everything is green; record e2e as `helm-cli` product loop (5.1) with the desktop Playwright suite marked `notApplicable` unless a panel test is added.
