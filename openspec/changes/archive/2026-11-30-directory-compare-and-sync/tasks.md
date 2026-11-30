## 1. Stage 1 — In-pane Compare Directories (`Shift+F2`)

- [x] 1.1 Implement `panel.compare_dirs` in `helm-core`, bind `Shift+F2` in `default.toml`, and update command/keymap snapshots; verify with `FakeVfs` unit tests covering unique, newer, equal, unknown-mtime, and `..` exclusion.

  The native Windows product loop passed with `cargo test -p helm-cli --test compare_dirs_product_loop --jobs 2 -- --test-threads=2 --nocapture`. The exact comparison marked `left-only.txt` and `new-left.txt` on the left, and `new-right.txt` and `right-only.txt` on the right. A two-second tolerance removed the right pane's `new-right.txt` mark.

## 2. Stage 2 — Compare by Content (`DiffSession`)

- [x] 2.1 Implement streaming chunked byte-compare and bounded text line-diff engine in `helm-core` with cancellation, `ignore_whitespace`, `ignore_case`, and hunk indexing; verify with `cargo test -p helm-core diff` including large-binary streaming and hostile non-UTF-8 inputs.

  The Windows core tests verified bounded reads over a 34 MiB binary fixture, exact offsets for an unequal tail, text encoding and work limits, cancellation during a blocked provider read, and retained progress after a read error.

- [x] 2.2 Wire `compare.files` command, `Query::DiffWindow`, and `helm-api` snapshots; verify `cargo test -p helm-api` and `helm-cli diff` end-to-end integration tests across local and archive files.

  The Windows product loop passed with `cargo test -p helm-cli --test file_diff_product_loop --jobs 2 -- --test-threads=2`. The executable returned aligned local text and hunk targets, applied whitespace and case options across a ZIP member and a local file, and reported exact binary offsets for changed and missing bytes. The API and command registry snapshots passed with updates disabled after regeneration. Desktop type generation and type checking passed.

  Final review caught a display-name collision that could compare the wrong file. Native Windows regression tests proved that cursor and selection inputs keep their original names, a restart keeps the same paths, and an outdated comparison ID is refused. The CLI compared the intended file when a second file had the same display name. Desktop and terminal option changes now refer to the current session. All four final Forge end-to-end steps passed.

## 3. Stage 3 — Synchronize Directories (`SyncSession`)

- [x] 3.1 Implement read-only recursive `SyncSession` walker with bounded progress, cancellation, metadata vs streaming content comparison, and explicit `Unreadable` / `TypeConflict` states; verify with `FakeVfs` and fault-injection tests in `helm-core`.

  Native Windows `FakeVfs` coverage verified wildcard traversal, matching sizes with different bytes, type conflicts, a blocked directory read, cancellation, and the result-window and entry limits.

- [x] 3.2 Implement `SyncPlanPreview` (`plan_digest`, counts, bytes, partial-scan delete barrier) and `sync.apply` dispatching queued `helm-ops` jobs; verify with `FakeVfs` tests that stale digests and partial-scan deletions are refused.

  Grok approved the corrections in `ce44ce7e`. Ten plan tests and four CLI tests passed on Windows. A mirror containing an NTFS junction refused approval and preserved the target. Queued changes recheck the reviewed identities, the digest includes the permanent-deletion count, and partial failures report the completed jobs and provider error. Native Linux bind mounts remain unverified.

  Forge recorded the native test failures before implementation and the passing `directory_sync_plan` tests. Changed directions and changed filesystem facts invalidate approval. An unreadable, cancelled, or truncated scan cannot authorize asymmetric deletion.

- [x] 3.3 Add `helm-cli sync compare` and `helm-cli sync apply --plan-digest`; verify headless product loop in `cargo test -p helm-cli`.

  The native Windows product loop passed with `cargo test -p helm-cli --test directory_sync_product_loop --jobs 2 -- --test-threads=2`. Separate CLI invocations copied and replaced exact fixture bytes, refused changed files and directions, and preserved skipped or uninspected files. A complete mirror removed only the reviewed files and empty directories.

## 4. Desktop, TUI, and docs

- [x] 4.1 Regenerate desktop API types and build the side-by-side Diff overlay (text/hex, hunk navigation, options) and Synchronize Directories modal (filter buttons, direction overrides, explicit preview step); verify Vitest tests, contrast gate, row-motion gate, and `vite build`.

  Windows Vitest exercised both rendered overlays, including hunk navigation, retry of the same hex window, cancellation, session replacement, a row override, and approval of the latest displayed digest. All 4,618 Vitest tests passed on the final layout with a 20-second per-test timeout. Type checking, Vite build, contrast, row-motion, icon-clamp, and text-fit passed.

  The Windows WebView2 run against the integrated safety revision opened both commands through the keyboard palette. Both text and hex columns fit the normal viewport, and Escape restored pane focus. The preview showed one copy and one permanent deletion. The disposable trees stayed unchanged before approval and contained the exact approved changes afterward. The Linux WebKitGTK Playwright spec was collected but was not run on Windows.
- [x] 4.2 Add TUI Diff screen and Synchronize Directories screen over the same core queries; verify `cargo test -p helm-tui`.

  The native Windows terminal fixture opened both screens through Commands, rendered aligned text and hex bytes, and restored browse mode on Escape. It copied exact bytes only after a fresh preview and approval. A second preview identified a permanent deletion and left the file intact when dismissed. The full package passed on the staged rerun. An existing Favorites identity assertion failed once in the first full run and passed when retried alone.
- [x] 4.3 Update `docs/tc-migration.md`, `docs/user-guide.md`, and `docs/roadmap.md` (R6); verify workspace clippy, `cargo fmt --check`, and non-soak workspace tests pass.

  The three guides are updated. Workspace Clippy passed with warnings denied. The Windows command-line length limit required splitting rustfmt by target, and every batch passed.

  The staged native Windows non-soak run covered all nine workspace packages and all 460 non-soak integration targets. It recorded 6,617 passes, 18 failures, and 31 tests marked ignored by the harness across 60 batches. The eight CLI comparison and sync product tests passed. Older binaries reproduced the same-path retry, pane-chrome response, Favorites landing, empty-list selection, editor, and rename failures. The older CLI already emitted the SFTP flags missing from the help snapshot. The layering audit flagged the small-file benchmark's reference-count clone. Three Project Places cases passed on isolated retries.

  The coordinator rebuilt the remaining Favorites cases from the exact starting commit, `bf2370aa`, and reproduced the same failures. The follow-up restored the newest-file landing and corrected fixtures for parent rows, background discovery, rename identity, editor settings, and CLI and desktop contracts. The full set of 13 failing targets passed on Windows after the fixes, with 313 tests and no failures. Forge accepted this retry against the recorded non-soak workspace run. Both small-file benchmark regression tests passed, and Clippy and rustfmt passed for the changed code.

  All four checks in `forge e2e run` passed on the feature branch, covering pane selection, file comparison, reviewed synchronization, and approval from the terminal.
