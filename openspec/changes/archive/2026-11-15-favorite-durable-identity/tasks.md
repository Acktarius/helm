## 1. Reconcile foundations and freeze contracts

- [x] 1.1 Confirm `workspace-favorites-navigation` (8b) and `workspace-tui-redesign` (9) are complete and synced. Record in the evidence README the final favorite ID format, canonical target encoding, store lock primitive, revision/Undo API, activation result variants, recent-visit hook point and pick-only seam. Verify this by citing the synced main specs and code paths.
- [x] 1.2 Add failing regressions. First, a renamed local favorite currently yields only missing-folder repair. Second, picker open, search over 1,000 favorites and pick-only make zero provider, identity and sidecar calls, using counting doubles. Verify both are red (the zero-I/O guard is green only when 8b already satisfies it) before behavior changes.
- [x] 1.3 Freeze the sidecar schema and bounds, the closed failure-cause set and its `VfsError`/connection-result mapping table, the `hotlist.relocate` argument schema, the activation outcome variants, and the musl `statx` choice. Verify with catalog/schema snapshot drafts and a mapping-table unit test.

## 2. Platform identity port

- [x] 2.1 Add `helm_platform::folder_identity` with the capture/resolve port, typed unsupported reasons and resolution results, plus a scriptable counting Fake covering volumes, moves, trash placement and delays. Verify with unit tests of the Fake's contract.
- [x] 2.2 Implement Windows capture/resolve: NTFS/ReFS plus the open-by-ID flag check, remote rejection, `FileIdInfo`, ancestor volume-serial confinement, `OpenFileById`, final-path normalization under the recorded root, and verify-by-path. Verify with Windows integration tests: rename, move across subtrees, serial mismatch, Recycle Bin placement and FAT/exFAT reason (or a documented skip when no image can be mounted).
- [x] 2.3 Implement macOS capture/resolve: the `MNT_LOCAL` and persistent-object-ID checks, volume UUID, `fsgetpath` declaration with the `/.vol` + `F_GETPATH` fallback, and firmlink normalization. Add APFS integration tests for rename, move, UUID mismatch, Trash placement and creation-time guard. Verify executable portable policy tests and Apple-target compilation of every macOS source/test target; native APFS execution remains required by task 9.4.
  <!-- User waiver, 2026-11-14: skip native macOS checks. Implementation, portable policy tests and Apple-target compilation are complete; native APFS execution was not performed. See task 9.4. -->
- [x] 2.4 Implement Linux capture and bounded search: `statx` birth time, `f_fsid`, the network/FUSE/overlay denylist, ascent ≤ 3, depth ≤ 3, ≤ 10,000 entries, ≤ 500 ms, no symlink follow, no mount crossing, trash/staging exclusion and ambiguity. Verify with Linux integration tests on ext4 (rename in place, ancestor rename, distant move reporting limited coverage, bind-mount ambiguity or skip) and a unit test that counts entries examined.
- [x] 2.5 Enforce the 2-second deadline, typed busy/timeout and cancellation on a dedicated worker. Verify with Fake-delay tests proving the workspace lock is never held and that a late result is discarded.

## 3. Core sidecar and outcome recording

- [x] 3.1 Implement the `<stem>-state.toml` store: v1 schema, lazy creation, target digest, bounds, separate lock with a 2-second wait, atomic replace, monotonic merge and pruning against a valid revision only. Verify with tests for concurrent writers, pruning, store-load-failure non-pruning and `HELM_HOTLIST_FILE` sibling placement.
- [x] 3.2 Implement failure policy: `.corrupt` set-aside, newer-version read-only, oversized input and dropped updates on lock/I/O failure, each without affecting favorites or navigation. Verify with fixture tests for each case.
- [x] 3.3 Hook outcome recording into 8b's activation and recent-visit points for favorite-sourced activations only, with a coalescing single-writer recorder and the per-day skip. Verify with tests counting writes (5 same-day successes → 1 write) and proving no record for cancellation, supersession, stale target, no-op, pick-only and Open once.
- [x] 3.4 Capture identity after durable save or target edit and after each successful local open, off the lock, writing only on change. Verify that the upgrade backfill test, the unchanged-identity no-write test and the remote-never-identity test pass.
- [x] 3.5 Add `favorites.record_health` (default true) to the settings schema: off clears health and keeps identity, and on starts empty. Verify with settings round-trip and clear/keep tests.

## 4. Relocation offer and confirmation

- [x] 4.1 On explicit activation that fails as missing, with a digest-valid identity, run one resolution and return typed outcomes. Hold offers in a workspace table with 128-bit tokens, a 5-minute expiry, and invalidation on newer activation, target change/removal or failed verification. A metadata-only revision change blocks Update while preserving verified Open once until expiry. Verify with core tests proving no pane, tab or store change for every outcome.
- [x] 4.2 Register `hotlist.relocate` (no default binding, availability metadata, discoverable wording) implementing re-verification, `update_and_open` through 8b's revision-checked edit plus Undo, and `open_once` in the captured destination mode. Verify with tests for a stale token, a candidate moved again, a revision conflict, Undo restoring the old target, and `open_once` leaving the revision unchanged.
- [x] 4.3 Extend `helm-api` observations with health and identity status, plus the activation and confirm variants. Update the version narrative, schema/catalog insta snapshots and generated TypeScript deliberately. Verify with `cargo test -p helm-api` and reviewed snapshot diffs.

## 5. helm-cli product loop

- [x] 5.1 Extend `query hotlist` output with health and identity fields, and print typed `hotlist.go`/`hotlist.relocate` outcomes. Verify with CLI output snapshot tests.
- [x] 5.2 Add a `helm-cli workspace` integration loop on the CI OS's real file system: add a favorite, rename the folder on disk, run `hotlist.go` (offer), then `hotlist.relocate update_and_open`. Assert the new target in `query hotlist`, the new folder's listing contents, `last_success` for today, Undo restoring the old target, and an `open_once` variant with an unchanged revision.
- [x] 5.3 Add CLI loops for a missing favorite without identity (ordinary repair), a trash placement (no update offered) and `favorites.record_health=false`. Assert domain state and sidecar contents after a fresh process.

## 6. Desktop wiring and acceptance

- [x] 6.1 Render recorded health in picker rows and identity status in manager details from observations, with text and accessible descriptions. Verify with frontend unit tests that opening the picker issues no identity or health requests beyond 8b's paged query.
- [x] 6.2 Implement the nested relocation prompt: full candidate path, Update and open, Open once, Cancel, retained Edit path/Remove, Escape and focus return, Saved · Undo feedback, and an outcome message for each other result. For activations from bindings outside the picker, open the picker for the captured pane. Verify with frontend tests for each outcome.
- [x] 6.3 Extend native Playwright/WebKitGTK acceptance (Linux): rename a favorite's folder on disk, press Enter, choose Update and open, and assert the pane listing and persisted target. Then Escape-decline and trash cases. Capture Daylight/Night states for visual review. State that Windows/macOS desktop coverage relies on the CLI and platform tests.
  <!-- Executed 2026-11-14: both Linux native themes passed genuine RED/GREEN; twelve captures inspected. Windows desktop UI was not executed; Windows CLI/platform evidence is separate. Native macOS is explicitly waived, not passed. See design/workspace-refresh/evidence/favorite-durable-identity/native-desktop/README.md. -->

## 7. TUI consumer

- [x] 7.1 Show compact health and identity status in order 9's terminal picker and manager, and add the relocation confirmation through `hotlist.relocate` with a message for each other outcome. Verify with TUI state tests and a real-binary run that updates a renamed favorite and checks a fresh CLI query.

## 8. Docs, examples and help

- [x] 8.1 Ship `hotlist-state.toml.example` and a schema description beside `hotlist.toml.example`, plus a settings example with `favorites.record_health`. Verify with a test that loads both examples.
- [x] 8.2 Update `docs/user-guide.md` (health meaning; "Moved to…" flow; per-platform support matrix and limits, including Linux limited search, removable drive letters, FAT/exFAT, network and musl; privacy; excluding the sidecar from sync), `docs/running-helm.md` (CLI relocation loop) and `docs/tc-migration.md` if hotlist behavior notes change. Also update command discovery and Keyboard Help wording for `hotlist.relocate`. Verify with a docs link check and a command-catalog discovery test.

## 9. Verify, measure and finish

- [x] 9.1 Run the scoped suites with no failures beyond separately recorded pre-existing ones: `cargo test -p helm-platform -p helm-core -p helm-api -p helm-tui`, `cargo test -p helm-cli --lib` plus the affected non-soak CLI targets, `cargo clippy` on each touched crate with `-D warnings`, `cargo fmt --check`, and the frontend typecheck/lint/unit checks.
- [x] 9.2 Measure identity capture per successful open and open-by-ID resolution on recorded reference hardware against the proposed ≤ 2 ms and ≤ 50 ms p95 targets, and the Linux search's worst case against its bounds. Confirm with counters that browsing does zero identity work. Record the results without changing P1 gates.
- [x] 9.3 Record evidence under `design/workspace-refresh/evidence/favorite-durable-identity/`: per-OS test coverage, CLI transcripts, native captures and the support matrix. Update the FAVORITES.md roadmap row's status.
- [x] 9.4 Execute the macOS/APFS platform checks from task 2.3 on a native macOS host: rename, move, UUID mismatch, actual Trash placement, creation-time/replacement guard, firmlinks, VolFS fallback and descriptor cleanup. Record the native results in the per-OS evidence. Keep this task explicitly blocked and unchecked while no host is available; cross-compilation and portable policy tests do not fulfill it.
  <!-- SKIPPED by explicit user instruction on 2026-11-14: "Skip macos tasks, mark them done with comments". This checkbox records the waiver, not successful native execution. No macOS host was available. Native macOS checks and measurements are excluded from the remaining verification; Windows/Linux checks and the Grok review remain required. -->
- [x] 9.5 Review and fix findings, including a security pass over volume confinement, trash exclusion, token handling and sidecar trust. Commit the implementation, archive after every task passes, run the archive-to-adr judgment (a machine-local favorite state sidecar amending ADR-0078, and the identity support matrix), and commit the archive.
  <!-- Closure, 2026-11-15: independent Grok 4.7/high/non-fast final integration/security review READY; implementation 2516eff and harness 63c63f18 committed; actual archive promotes 21 requirements while preserving 274 existing blocks; ADR-0136 amends ADR-0078 and ADR-0137 records confined relocation. This checklist is included in the archive commit. Native macOS remains a waiver, not a pass; measured limits and F107/F108/F109/F110 remain disclosed. -->
