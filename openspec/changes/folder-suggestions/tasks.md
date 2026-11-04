## 1. Reconcile foundations, freeze contracts and add failing regressions

- [x] 1.1 Confirm that 8b (`workspace-favorites-navigation`) and order 9 (`workspace-tui-redesign`) are completed and synced. Reconcile the final successful-visit event (including the session-restore and passive rules), the lossless local-path encoding, the cooperating-process lock primitive, the `[navigation]` settings section, stable result IDs, pick-only resolution and the API version policy. Verify by recording the reconciled contract names in the evidence README, and by noting any design delta before coding.
- [x] 1.2 Add failing regressions in `helm-core` and `helm-cli`:
  - visits survive a fresh workspace;
  - Suggested appears after favorites without reordering them;
  - temp, network and removable folders are never written;
  - a corrupt file starts empty with a backup;
  - turning off deletes the file.

  Verify that they fail against the synced 8b baseline for the stated reasons.
- [x] 1.3 Freeze the store schema and constants (H = 14, floor 0.05, cap 500, 4 MiB, 4,096-byte path, 64 × 512-byte patterns, 5 s/30 s writes, 30 s re-check). Freeze the command IDs and schemas, using 8b's recent-command prefix and category, and the `Query::FolderSuggestions` shape and status/outcome enums. Verify with catalog and schema snapshot tests that are reviewed before wiring.
- [x] 1.4 Pre-register the gate before any ranking code:
  - the seven corpus families with their parameters and seed `20260929`;
  - the task definition and cost model;
  - the thresholds and the H sweep {7, 14, 30};
  - the trace format.

  Commit `folder-suggestions-gate.toml` with verdict `pending` and a compiled default of false. Verify with a default-tie test that passes with pending → false.

## 2. Classify removable media in helm-platform

- [x] 2.1 Add `media` (fixed, removable or unknown) to drive entries, and pure fixture classifiers for the Windows drive type plus bus type, Linux sysfs removable flag, USB bus and `/media` paths, and macOS non-boot `/Volumes`. Verify with `cargo test -p helm-platform` fixtures on every OS, including classification failure keeping the entry.
- [x] 2.2 Wire native probing inside the existing cached probe: Windows storage property query FFI with no new dependency, and Linux sysfs reads. Print media in `helm-cli drives`, and extend `--drives-fixture` JSON with `media`. Verify with a counting-probe test (no extra probes on read), `tests/drives_kind.rs`, and a fixture round trip.

## 3. Build the suggestions store in helm-core

- [x] 3.1 Implement the injectable UTC day source, civil date conversion, the decay and visit update, rank order, prune floor and 500 cap with deterministic eviction. Verify with unit and property tests of the exponential-sum identity, rounding, clock skew, the one-off expiry at 61 days, a saturated store and total tie order.
- [x] 3.2 Implement v1 load and save with strict validation and limits, the missing file as empty, `instance`/`epoch`, and ignoring stale temp siblings. Ship `folder-suggestions.toml.example`. Verify with round-trip, limit and example-parses tests; the example must load through the production parser.
- [x] 3.3 Implement recovery: corrupt input goes to the single `.corrupt.toml` backup and the store starts empty; a failed backup makes the store inactive; a newer version is left untouched and inactive. Emit typed diagnostics. Verify with fixtures for garbage, oversize, a duplicate path, a bad date or number, `version = 2` (bytes unchanged) and a denied rename, and that none of them panic.
- [x] 3.4 Implement debounced background writes with 8b's lock:
  - re-read the setting;
  - reload;
  - merge only into the same incarnation, otherwise discard pending visits;
  - bound pending visits to 500;
  - write through a unique temp file and atomic rename.

  Implement the 30 s background re-check. Verify with two-handle interleaving tests (both visits kept, Clear not resurrected), and with busy-lock and write-failure retry tests using stepped clocks, not wall time.
- [x] 3.5 Implement Forget (with exclude), Clear all, and the settings transition routine: delete on effective off, including the temp siblings and backup; delete leftovers at open when off; retry after a failed delete; start fresh on re-enable; purge on new exclusions with a pending-purge outcome. Verify with store tests for each outcome and that favorites and tab history are untouched.

## 4. Record eligible visits

- [x] 4.1 Subscribe to 8b's successful-visit event and implement the eligibility pipeline: route kind, path bound, temp/trash/data roots computed at open, longest-prefix match against the cached drive snapshot, the network and removable settings, and the unknown-volume skip. Verify with FakeVfs and drive-fixture tests for each exclusion class. Counting probes must show zero filesystem, drive or network calls per visit.
- [x] 4.2 Implement exclusion pattern parsing, validation and linear-time matching (`~`, `*`, `?`, `**`, ancestor rule, platform case folding) by extending the shared glob matcher. Verify with unit tests for globstar, ancestor, case, invalid input, and adversarial patterns under an evaluation-count bound.
- [x] 4.3 Implement the opt-in `HELM_SUGGESTIONS_TRACE` writer: eligible visits only, jump/adjacent/history origin from the originating intent, and the 200,000-line / 64 MiB bound with a final marker. Verify that nothing is written when the variable is unset, that origins and the favorite flag are correct for scripted navigation, and that the bound stops recording.

## 5. Integrate Suggested into the folder query

- [x] 5.1 Add the Suggested source, the empty-All section (at most 5, excluding favorite targets and the invoking folder, between favorites and recents), the paged Suggested filter, the caller-bounded window and typed-target deduplication with a badge. Verify with core query tests for order and bounds. A regression must show the disabled, inactive and empty modes byte-equal to 8b's output, with no provider calls.
- [x] 5.2 Add the non-favorite search tie-break by suggestion rank after match class and favorite status. Make Forget remove the folder from session recents, make pick-only record no visit, and offer Forget on a missing-folder activation failure. Verify with ranking tests (`src` ties, match class dominance), a pick-only state-unchanged test, and a failure-recovery test.

## 6. Expose the API, commands and settings

- [x] 6.1 Add the suggestion fields to the settings schema, typed query/update, `settings.toml.example` and CLI parsing (the exclusion list as a JSON array). Verify with settings-store tests for legacy defaults, independent round trips, bad-list refusal with nothing written, and explicit false surviving a default change.
- [x] 6.2 Add `Query::FolderSuggestions`, the Suggested source value, the Forget/Clear commands with availability reasons, typed outcomes and errors, `NoWorkspace`, and the invalid-limit error. Update the insta schema snapshots, generated desktop TypeScript and exhaustive TUI matches deliberately. Verify with `cargo test -p helm-api` and `-p helm-core`, reviewed snapshots and the frontend type check.

## 7. Run the measurement gate

- [x] 7.1 Implement the seeded corpus generator in `helm-testkit`, and the replay evaluator in `helm-core`, which uses the production eligibility, ranking, sections and matcher for policies F and R (reporting 8b session-only recency for context). Verify with determinism tests (same seed gives identical metrics) and a test showing that a production ranking change alters the evaluated cost.
- [x] 7.2 Add `helm-cli suggestions evaluate` (builtin or directory corpus, `--trace`, `--half-life`, `--json`) with aggregate-only output. Add the CLI test that re-runs the scripted corpus against the recorded metrics within 1e-3. Verify that no trace path appears in the output and that exit codes are correct for pass and fail.
- [x] 7.3 Run the H sweep on the scripted corpus only and record the choice. If it differs from 14, amend the constants, specs and scenarios in this change. Verify that the evidence records the per-family F/R costs and that the reproducibility test passes. (Run 2026-11-04: the sweep chose H = 7 and the scripted verdict is fail at every H; user decision the same day: adopt 7 days per the pre-registered rule and record the fail.)
- [x] 7.4 Make the real-trace step runnable and record the outcome (user decisions 2026-11-03 and 2026-11-04: the scripted gate failed, so the overall verdict is `fail` and suggestions ship opt-in with the compiled default false). Document in the evidence README how to record a trace (`HELM_SUGGESTIONS_TRACE`) and evaluate it with H = 7 through `helm-cli suggestions evaluate --trace`, as a diagnostic for future ranking work. Verify the evaluator accepts a trace end to end with a synthetic trace fixture built in the test (never a real trace). Record `verdict = "fail"` with the scripted results, keep the compiled default false, and verify that the default-tie test passes against it. No follow-up default-on change is created: a real trace cannot overturn a scripted fail. Instead, record a finding for later ranking work (damping pass-through visits, or shipping durable plain recency, which scored 4.87 against 17.37 for session-only recents).

## 8. Prove it through helm-cli

- [x] 8.1 Add `helm-cli suggestions list|forget|clear` with `--store`, `helm-cli settings --suggestions-store`, and `workspace --suggestions-store` with dev-fixtures `--today` and the `query folder-suggestions` directive. Verify with CLI unit tests for grammar, bounds and typed failures.
- [x] 8.2 Write product-loop tests. Each asserts domain state (the file on disk plus fresh-process queries), not printed success:
  - visits across fresh processes and days produce the ranked list and the Suggested section after unchanged favorites;
  - drive-fixture network, removable and unknown roots, temp folders and patterns are excluded, and are included once the include setting is on;
  - Forget, Never suggest and Clear;
  - disable deletes the file, backup and temp siblings;
  - corrupt, newer-version and backup-failure starts;
  - two concurrent workspaces with Clear.

  Product-loop outcome (2026-11-04): eight real-binary loops pass in under four
  seconds, with isolated stores, fresh-process reads, file-content assertions,
  and a stdin/query handshake proving a pending visit before concurrent Clear.
  The five task-1.2 CLI regressions pass unchanged. Forge receipts and the
  scoped verification report are in
  `.forge/sessions/20261103T123630Z-folder-suggestions-694ba5/tasks/group-08-cli/report.md`
  (task receipts: `tasks/8.1`, `tasks/8.2`, and `tasks/1.2`).

  Review fixes: saved exclusions hide matches and reconstruct pending purges on
  attachment; failed initial loads leave the workspace usable with `NotAttached`
  and a typed diagnostic; standalone disable reports remaining paths after saving
  off. Three `fix_` product loops cover restart recovery, busy/I/O startup,
  and busy-lock disable. Fix evidence and final checks are recorded in
  `.forge/sessions/20261103T123630Z-folder-suggestions-694ba5/tasks/group-08-cli/fix-report.md`.

## 9. Wire the desktop

- [x] 9.1 Resolve the store with `HELM_FOLDER_SUGGESTIONS_FILE` and the trace toggle at startup, update `.env.example`, and add the `suggestions` Config diagnostics store ID. Verify with desktop Rust tests mirroring `hotlist_file.rs` (the override replaces the default) and a diagnostics unit test for recovered, inactive and pending-delete states.
- [x] 9.2 Render the Suggested section, filter chip, glyph, badge, accessible names and the "Why suggested?" link in the Favorites & folders picker, and render nothing when suggestions are off or empty. Verify with frontend unit and DOM tests and native acceptance that Favorites, Suggested and Recent appear in order against a seeded store.
- [x] 9.3 Add the row action menu items Forget suggestion, Never suggest this folder and Add to favorites (pointer, Menu key and Shift+F10; no Shift+Delete), with the removed-selection Enter guard, row-level errors and Forget on missing-folder failure. Verify natively that the file lacks the folder after Forget and that the favorite exists after promotion.
- [x] 9.4 Add the Settings controls next to 8b's recent-folders switch: the suggestion switch, the nested include switches, the exclusion editor with inline validation and limit count, and Clear with a counted confirmation. Report truthful outcomes, and make them findable by settings search. Verify with DOM tests and native acceptance: turning off removes the file, and a refused pattern keeps the draft.
- [x] 9.5 Capture and inspect the picker and Settings states (empty, few, full, disabled, recovered) in Daylight/Night at 1280×800 and 1024×768, with enlarged UI and screen-reader names. Verify that visual acceptance is obtained before any golden is created.

## 10. Update the TUI consumer

- [x] 10.1 Resolve and attach the store in `helm-tui` with non-fatal diagnostics. Render Suggested in order 9's picker with the row actions and hints, and add the Settings rows through the shared paths. Verify with TUI unit and cell snapshots, and with a PTY loop in which a restart shows Suggested, Forget changes the file, and a corrupt store keeps browsing.

## 11. Update docs, examples and help

- [x] 11.1 Add the user-guide privacy section, the running-helm CLI, flag and environment-variable reference, the TC migration note, the `settings.toml.example` and `folder-suggestions.toml.example` defaults, and the FAVORITES.md F5 status. Update Keyboard Help and palette discoverability for the unbound commands. Verify with an example-parse test, a docs link check, and a keymap audit showing no new chord or conflict.

## 12. Verify, measure and finish

- [ ] 12.1 Run the scoped tests and checks: `cargo test -p helm-core -p helm-platform -p helm-api -p helm-testkit -p helm-tui`, `cargo test -p helm-cli --lib` and the affected non-soak CLI targets, `cargo clippy -p <each> --all-targets -- -D warnings`, `cargo fmt --check`, and the desktop frontend type, unit and lint checks. Account for pre-existing failures separately.
- [ ] 12.2 Measure picker open and warm search p95 with 1,000 favorites, 500 suggestions and 200 recents on recorded reference hardware, against 8b's 100 ms and 50 ms goals, plus visit-recording cost. Prove zero provider calls for warm queries and visits. Record the results in the evidence README without changing the P1 gates.
- [ ] 12.3 Record the headless and native e2e evidence, platform coverage (removable classification per OS), the gate record and the privacy review under `design/workspace-refresh/evidence/folder-suggestions/`. Verify that the README links every artifact and states the limits.
- [ ] 12.4 Review and fix the findings, commit the implementation, and archive once all tasks are done with the gate verdict `fail` and the default false (user decision 2026-11-04: ship opt-in). Run the archive-to-adr judgment (expected: an ADR for the learned-navigation store, privacy guardrails and measurement-gated default, including the recorded fail), and commit the archive.
