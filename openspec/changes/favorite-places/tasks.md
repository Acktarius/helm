## 1. Reconcile foundations and freeze contracts

- [x] 1.1 Confirm `workspace-favorites-navigation` (8b) and `workspace-tui-redesign` (9) are complete and synced into `openspec/specs/`. Reconcile the final v2 TOML layout, typed targets, group IDs, activation modes, the same-folder rule, pick-only resolution, the connection coordinator, the Undo command and the TUI picker surfaces against design.md. Verify with a short reconciliation note in the evidence folder listing each changed assumption.
- [x] 1.2 Record current view behavior as regression tests. Navigation resets the view to engine defaults. `[panel]` defaults apply only on tab creation. Restore reapplies the saved sort and hidden visibility but not the filter. Add failing tests for pair activation, group tabs, preset arrival, the newest-file landing and v3 selection. Verify the new tests fail for the stated reason in `cargo test -p helm-core`.
- [x] 1.3 Freeze command IDs and argument schemas: `hotlist.add` pair capture and explicit targets; `hotlist.go` `pair_mode`, `swap` and `side`; the open-group and Undo-open IDs; preset edit fields. Freeze the outcome and error enums and the v3 field layout. Verify with catalog and schema snapshots reviewed with `cargo insta review`.

## 2. Store: pairs, presets and on-demand v3

- [x] 2.1 Test first, then implement pair records (two typed sides, same-pair reveal, side-named validation, no unresolved sides) and per-target presets (sort together with direction, filter of 1–256 bytes with no control characters, show or hide, `newest-file`, empty preset collapses to none). Verify with round-trip and invalid-input tests through fresh store handles.
- [x] 2.2 Implement the lowest-version writer (v2 when there are no places, v3 otherwise) with an exclusive `hotlist.toml.v2-backup` before the first v3 publish under 8b's transaction lock. Implement the return to v2 when the last pair or preset is removed. Reject v2 documents that contain place fields and versions above 3. Verify with tests for ordinary edits staying v2, the upgrade with a backup, the untouched existing backup, backup failure preserving v2, and the downgrade write.
- [x] 2.3 Ship v2 and v3 sections in `crates/helm-core/hotlist.toml.example` and the schema docs, covering bounds, on-demand v3 and both downgrade paths. Verify with a test that loads both example documents through the store.

## 3. Core activation, presets and Undo open

- [x] 3.1 Implement two-phase pair activation through 8b's shared open path, in new-tabs mode with same-pane reuse, current-tabs mode and swap. Dropped sessions must cancel on validation failure, and remote sides are accepted into loading or recovery. Verify with FakeVfs tests for untouched prior tabs and marks, repeated activation reusing tabs, swap not changing the record, a missing local side changing nothing and starting zero connection attempts, and per-side outcomes.
- [x] 3.2 Implement Open group as tabs: saved order, pairs skipped, the 16-tab cap with typed `GroupExceedsTabLimit` and `accept_truncation`, same-pane reuse, skipped failing entries with no empty tabs, the first entry made active, and one attempt per saved connection. Verify with tests for order, reuse, a 20-entry group refused and then truncated to 16 plus a remainder of 4, a missing entry, and connection attempts counted per connection ID.
- [x] 3.3 Implement arrival presets. Apply the setters after `apply_configured_panel_defaults` and before the tab is installed. Reapply in place for same-folder and reused tabs. Keep the preset intent for remote sides until the first successful install in the unchanged tab. Verify with tests for first-window order, filter and hidden rows, preset overriding configured defaults, the not-sticky regression (subfolder, Back, typed path), restore not reapplying, and selection preserved on reapply.
- [x] 3.4 Implement the `PendingCursor::NewestFile` landing: one pass over the settled view, folders and missing mtimes excluded, ties to the earlier view index, `FirstRow` fallback, no override of a user-placed cursor, and clearing on navigation, failure or cancel. Verify with tests including a comparison counter and zero provider calls.
- [x] 3.5 Implement the Undo-open receipt: the latest pair or group only, at most 18 tab records, session memory only, per-effect generation checks, the last tab kept, pending attempts cancelled on close, and a typed nothing-to-undo result. Verify with tests for a lossless revert, a changed tab kept and reported, a gone tab, and global file Undo status unchanged.
- [x] 3.6 Extend folder search and pick-only resolution. Pairs match on label, alias, group and both sides' path segments, are identified by record ID and are not merged with folder results. Groups report their eligible count. Pick-only requires `side` and ignores presets. Verify with tests for the `import photos` query matching once, distinct folder and pair results, typed side-required errors, zero provider calls, and unchanged workspace state.

## 4. API, registry and CLI product loop

- [ ] 4.1 Add the wire types: record kind, per-target preset, per-side and per-entry outcomes, the not-attempted count, the receipt flag and the typed errors. Follow 8b's API version narrative and regenerate TypeScript. Verify that the `helm-api` schema snapshots change deliberately and that `cargo test -p helm-api` passes.
- [ ] 4.2 Register the place commands with availability. Add both panes is unavailable on a non-durable route, open group is unavailable for an empty group, and Undo open is unavailable without a receipt. Add discoverable wording and no default bindings. Verify with catalog snapshots, availability tests, and a keymap test showing Ctrl+Z and Ctrl+D unchanged.
- [ ] 4.3 Update the CLI grammar and output: `query hotlist` JSON records with `kind`, sides and presets, and documented `exec` examples for every place action. Verify with `cargo test -p helm-cli --lib` and the affected non-soak CLI integration target.
- [ ] 4.4 Build a CLI product loop with `helm-cli workspace --root … --hotlist-store …`. Add a pair from both panes, set a preset, activate the pair (new tabs, current tabs, swapped), open a 3-entry group and an oversized group, and run Undo open. Assert on `query-api` Workspace tab strips with sort and filter, `query window` rows, `query cursor`, and store version headers across a fresh process. Do not assert on printed success strings alone.
- [ ] 4.5 Add remote CLI and SFTP-fixture loops. A pair whose remote side fails after acceptance keeps the local side open, and a retry reaches the deep folder. A pair with a forgotten connection changes nothing. Group entries on one connection make one attempt. Verify the exact fixture listings and attempt counts.

## 5. Desktop

- [ ] 5.1 Extend the Favorites picker: pair rows with Left and Right targets and preset summaries; Open, Open in current tabs and Open swapped; group Open-as-tabs with the eligible count and a truncation confirmation above 16; Add both panes as pair; accessible names for kind, sides and presets. Verify with component tests and the gateway argument tests.
- [ ] 5.2 Extend the manager: Folder or Pair kind, left and right targets with Swap sides, a per-target View preset section, 8b's Save/Cancel, draft protection, revision conflicts and field-local errors. Verify that component tests keep a draft after an invalid filter or a failed save.
- [ ] 5.3 Add outcome feedback for failed, skipped, pending and reused results, and Undo open. On a synchronous pair failure, keep the picker and query and name the side. Verify with component tests and a gateway test that runs Undo open.
- [ ] 5.4 Add native acceptance through the existing desktop harness (Playwright on Linux, the CDP route on Windows where recorded). Cover pair activation from the toolbar and the keyboard, group tabs, a newest-file preset after restart, and Undo open. Assert active tab paths, listings, the prior tabs and marks, sort and filter chrome, and the cursor. Record platform coverage honestly.

## 6. TUI

- [ ] 6.1 Extend the order-9 terminal picker and manager with pair rows, their three actions, group tabs with confirmation, Add both panes, preset fields and Undo open feedback, all through shared commands with visible hints that work in every terminal. Verify with cell or style snapshots, including a narrow resize that keeps the selected pair and its detail view.
- [ ] 6.2 Extend the real-binary PTY loop: add a pair from both panes, set a newest-file preset, restart, open the pair, open a group, and run Undo open. Assert the target listings, tab strips, cursor and persisted records.

## 7. Documentation and examples

- [ ] 7.1 Update `docs/user-guide.md`, `docs/running-helm.md` (CLI grammar, `query hotlist` records, v3 and downgrade), `docs/tc-migration.md` (TC second-pane target to pair and Open swapped), the Keyboard Help and command catalog text, and the FAVORITES.md roadmap status. Verify that the documented CLI examples match the 4.4 loop transcript.

## 8. Verify and finish

- [ ] 8.1 Run `cargo test -p helm-core -p helm-api -p helm-tui`, `cargo test -p helm-cli --lib` plus the affected non-soak CLI targets, `cargo clippy` with `-D warnings` for touched crates, `cargo fmt --check`, and the desktop frontend type check, lint and tests. Account for pre-existing failures separately.
- [ ] 8.2 Measure the newest-file landing walltime at 100,000 entries with `helm-cli bench` against the 30 ms target, and record the hardware. Confirm zero provider calls for warm search with pairs present. Leave existing P1 gates unchanged.
- [ ] 8.3 Record the CLI, native desktop and PTY evidence and platform limits under `design/workspace-refresh/evidence/favorite-places/`. Verify that each spec scenario is mapped to a test or evidence item.
- [ ] 8.4 Review the change, fix findings, commit, then archive with `openspec archive favorite-places --yes` after every task passes. Run the archive-to-adr judgment: an ADR or amendment is likely for on-demand store versioning and place-activation semantics. Commit the archive.
