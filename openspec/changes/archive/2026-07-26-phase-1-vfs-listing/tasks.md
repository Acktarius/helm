## 1. helm-vfs — finalized types

- [x] 1.1 Add `VfsName` (OsString-backed): ordering, `as_os_str()` exact round-trip, lossy `display()`; unit + property tests
- [x] 1.2 Convert `VPath` segments to `VfsName`; keep UTF-8 `parse`/`display` round-trip property; add `from_os_path` + `push` with non-UTF-8 preservation tests (incl. Windows drive mapping `C:\foo` → `/C/foo`)
- [x] 1.3 Expand `Metadata`: `FileType { File, Dir, Symlink { target } }` (broken links representable), `is_hidden`; update `DirEntry.name` to `VfsName`; fix all in-workspace consumers
- [x] 1.4 Rebuild `WatchStream` as channel-backed (blocking `recv` + `try_recv`) with cancellation guard; tests for empty/try_recv/guard-drop
- [x] 1.5 Add `MountTable` with longest-prefix resolution → `(provider, relative VPath)`; typed error on no match; tests for longest-prefix and root-mount cases

## 2. helm-testkit — harness upgrade

- [x] 2.1 Upgrade `FakeVfs` to `VfsName` names (builder accepts non-UTF-8 on any host OS); keep TOML loader and fault injection green
- [x] 2.2 Add scripted watch streams to `FakeVfs` (enqueue Created/Modified/Deleted/Rescan, bursts, drops)
- [x] 2.3 Add deterministic test clock utility for debounce testing (paused/steppable)
- [x] 2.4 Add hostile-filename fixture library with per-OS applicability flags (normalization pairs, emoji, newlines, trailing dots/spaces, reserved Windows names, case collisions, non-UTF-8 bytes), usable against FakeVfs and real temp dirs
- [x] 2.5 Extend the 100k-entry stress fixture generator to emit real temp-dir trees for benches

## 3. Local disk provider (helm_vfs::local)

- [x] 3.1 `LocalProvider::new(root)` + streaming `list` via `read_dir` (metadata from dir entry) + `metadata`; capabilities; temp-dir trait tests
- [x] 3.2 Symlink handling: `symlink_metadata` semantics, target-kind resolution, broken links don't fail enumeration; per-OS tests
- [x] 3.3 Hidden flag mapping (dotfiles on Unix, FILE_ATTRIBUTE_HIDDEN on Windows)
- [x] 3.4 Hostile-filename round-trip on real FS (fixture suite) + Windows long-path (`\\?\`) support for `list`/`metadata`
- [x] 3.5 `watch` via `notify`: per-directory non-recursive, event mapping (ambiguous/overflow → Rescan), cancellation guard drops watcher; timeout-bounded real-FS tests

## 4. Listing engine (helm-core) — columnar rebuild

- [x] 4.1 Columnar `ListingTable`: name arena (raw OS bytes + cached display + cached casefold), size/mtime/flags columns, stable `EntryId` + free list; rebuild `query_window` over a view; port existing tests
- [x] 4.2 Sort views: permutation vec; keys name/ext/size/mtime asc/desc; stable, dirs-first, natural case-insensitive ordering; unit + property tests (totality, stability, dirs-first)
- [x] 4.3 Filter views: case-insensitive substring over casefold cache, glob when `*`/`?` present; incremental narrowing on append, recompute on shrink; property test filter ⊆ listing
- [x] 4.4 Streaming enumeration session: worker thread pulls `ListingStream` in batches; partial results + generation bumps; queries never block on I/O; FakeVfs latency-injection test
- [x] 4.5 Watch integration: worker thread + debounce under deterministic clock; in-place binary-search patches with full-resort fallback threshold; `Rescan` → re-enumeration; scripted-watch tests for coalescing and in-place insert
- [x] 4.6 Generation counter + `ListingUpdated` emission wired through the engine session API

## 5. helm-api v1

- [x] 5.1 `Row` gains `is_symlink`/`is_hidden`; `WindowResult` gains `generation`; update snapshot in same commit; serde tests
- [x] 5.2 Add `Command::SetSort { key, direction }`, `Command::SetFilter { pattern }`, `Event::ListingUpdated { generation, total }`; dispatch into engine session; API-level test that SetSort/SetFilter affect ListWindow

## 6. helm-cli — headless surface

- [x] 6.1 `ls` real local-disk mode via `from_os_path` + MountTable local mount (fixture mode retained behind `dev-fixtures`); integration test on temp dir
- [x] 6.2 `sort` and `filter` subcommands dispatching SetSort/SetFilter + ListWindow; integration tests
- [x] 6.3 `watch` subcommand printing `ListingUpdated` events with `--take N`; integration test creating a file and asserting one event
- [x] 6.4 `bench` subcommand: enumerate-100k / re-sort-100k / filter-keystroke with `--check` enforcing budget × `HELM_BENCH_MULTIPLIER` (exit non-zero naming the violated budget); test with artificially low multiplier

## 7. Enumeration performance — added after §6, when the bench first ran against real disk

Added mid-change, not part of the original plan. Task 6.4's `bench` subcommand
(the first time the engine was measured through the real `LocalProvider`
instead of the Vec-backed `FakeVfs`) showed enumeration is **quadratic**:
release-build measurements of 500/1k/2k/4k entries took 68 ms / 376 ms /
1378 ms / 6571 ms — 4× the entries for ~17× the time, extrapolating to roughly
an hour for the 100k directory whose budget is 150 ms. Diagnosis:
`ListingStream`'s `Iterator` impl never forwards `size_hint`, so it always
reports `(0, None)`; `fill_batch` batches only while `size_hint().0 > 0`, so
every batch is exactly one entry, and each one triggers a full `rebuild_view()`
re-sort of everything accumulated so far. No test caught it because the batch
size was never asserted and no test enumerated enough entries for the quadratic
to show.

- [x] 7.1 Forward `size_hint` through `ListingStream`; make `fill_batch`'s batching independent of `size_hint` (time-bounded flush, so a slow provider still yields partial results promptly); regression test asserting landed-batch count grows as ⌈n / BATCH_SIZE⌉ rather than one batch per entry (an absolute cap at a fixed n, since idle flushes may legitimately split a batch)
- [x] 7.2 Incremental sorted-view maintenance during enumeration: merge each landed batch into the existing sorted view instead of re-sorting the accumulation per batch; property test that the merged view equals a full re-sort
- [x] 7.3 Parallelise the per-entry metadata call in `LocalProvider::list` (the ~138 ms `lstat` floor at 100k that alone exceeds the 150 ms budget); enumeration order and every existing provider guarantee unchanged
- [x] 7.4 Batch the session's enumeration pipeline hand-off (the pump→batcher channel currently moves one entry at a time; measured as the binding constraint once the provider was parallelised)
- [x] 7.5 Precomputed natural-order-preserving byte key for name sorting (re-sort measures 48–55 ms against a 50 ms budget — no headroom), with property tests proving key ordering ≡ `natural_cmp`
- [x] 7.6 Re-measure 1k/10k/100k enumerate + re-sort + filter on reference hardware against §3; record in `docs/benchmarks.md`; then judge whether any §3 budget needs to change (deferred decision — no §3 edit before this data exists). **Verdict: all three budgets stand** — met with 2.5×/2.8×/6.9× headroom, so §3 is unchanged

## 8. Budgets, CI, and baseline

- [x] 8.1 Criterion benches for enumerate/sort/filter mirroring the `bench` suite
- [x] 8.2 CI: bench gate job running `helm-cli bench --check` with `HELM_BENCH_MULTIPLIER`; real-FS hostile matrix wired into the 3-OS test job
- [x] 8.3 Calibrate strict budgets on reference hardware; record results + multiplier in `docs/benchmarks.md` (done together with 7.6 — same measurement run)
- [x] 8.4 `cargo-mutants` baseline for `helm-core`/`helm-vfs`: run, record counts, triage survivors (test/delete/documented deferral) in a committed doc
- [x] 8.5 Forge runtime integrity: `spine.json` rows (ls/sort/filter/watch/bench → runtime owners) + `e2e.json` steps through `helm-cli` on a real temp dir; `forge e2e run` green (8/8 steps, incl. a real notify-driven watch event and a forced budget breach proving the gate is live)
