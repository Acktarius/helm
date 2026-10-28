## 1. Reconcile dependencies and freeze contracts

- [x] 1.1 Confirm that 8b (`workspace-favorites-navigation`), order 9 (`workspace-tui-redesign`) and `copy-move-dialog` are complete and synced. Record their final contracts in this change's design notes, specifically:
  - pick-only resolution and its typed errors;
  - the folder-query parameters;
  - the scoped binding metadata;
  - `copy-move-dialog`'s submission shape, validation query and error policy;
  - whether the terminal has an editable destination.

  Verify by opening each synced main spec: `folder-navigation`, `transfer-request` and `helm-tui`.
- [x] 1.2 Add a `## MODIFIED Requirements` copy of the synced `transfer-request` requirement "Routes other than the function keys keep their existing behaviour" to `specs/transfer-request/spec.md`. The copy scopes the direct-submit rule to drops whose target is visible in a pane, so it no longer contradicts the ADDED favorite-drop requirement. Verify with `openspec validate favorites-as-destinations --strict`.
- [x] 1.3 Freeze the destination-mode parameters, the destination-resolution result and availability shape, and the optional recorded-source field on the confirmed submission (VPath entries from `Query::ExportFiles`). Add no field if `copy-move-dialog` already carries a recorded source set. Verify by writing the frozen shapes to the design notes before any wiring.
- [x] 1.4 Add failing regressions for:
  - a drop over the toolbar Favorites control, which today resolves to no target;
  - a picker opened from the inactive pane, whose Copy source must be that pane;
  - a rename text such as `report-v2.docx`, which must never be replaced by a suggestion.

  Verify that the regressions fail for the stated reason.
- [x] 1.5 Inventory the Linux native harness. Specify the one extension it needs: a gesture that begins, pauses over waypoint A for a set time, moves to waypoint B, then drops or ends, in `nativeInput.ts`/`nativePointer.py`/`drag.ts`. List everything it cannot prove (Windows OLE, macOS) before building anything. Verify that the list is recorded in the evidence README.

## 2. Core destination mode and resolution

- [x] 2.1 Test first, then implement, the folder-query destination mode:
  - favorites only, across all groups;
  - direct matches only, with no fuzzy fallback;
  - windows of at most 20 and query text of at most 1,024 bytes;
  - a path-input marker for explicit paths and remote addresses;
  - identification of superseded generations.

  Verify with `cargo test -p helm-core`, including the match for favorite 999 of 1,000 and counted provider calls equal to zero.
- [x] 2.2 Test first, then implement, destination resolution on top of pick-only resolution:
  - exact lossless text with the platform separator;
  - a mounted remote mapped through the in-memory mount table, including after a reconnect with a changed mount identity;
  - not connected, needs repair, not representable and unsupported.

  Verify with core tests asserting that panes, tabs, selections, history, recents and connections are unchanged and that there are no provider calls or connection attempts.

## 3. Recorded sources, submission and dropped-folder Add

- [x] 3.1 Record picker and drop sources through `Query::ExportFiles` (or the `drag_prepare` export), or validated dropped OS paths. Enforce the 16,384-entry and 8 MiB bounds with a typed limit error. Verify with core tests for an inactive-pane source, a stale identity refusal, a set that is empty or only the synthetic parent, and zero metadata I/O.
- [x] 3.2 Carry the recorded set through `copy-move-dialog`'s confirmed submission, with the optional field if 1.3 froze one. Verify with tests that a job transfers exactly the recorded entries when the source listing changed after recording, and that conflict `Ask`, the error policy and undo behave exactly as they do for F5/F6.
- [x] 3.3 Implement Add for exactly one dropped folder:
  - a Helm row's kind is read from its listed row, with no I/O;
  - an external path gets one metadata read off the workspace lock;
  - then the 8b Add rules apply: existing-target reveal, remote save-connection, unsupported refusal.

  Verify with tests for a file, several paths, a missing path and unchanged store revisions on refusal.

## 4. API, snapshots and the headless product loop

- [x] 4.1 Add the destination-search, resolution, recorded-source and dropped-folder shapes to `helm-api`, with typed errors and `NoWorkspace`. Regenerate the schema snapshot and the TypeScript bindings. Update the exhaustive CLI and TUI consumers. Verify with `cargo test -p helm-api` and a reviewed `cargo insta` diff.
- [x] 4.2 Drive the product loop through `helm-cli workspace` with `query-api` and `command`:
  - resolve a favorite;
  - record the left pane's chosen set;
  - assert that the queue is empty;
  - submit the confirmed request;
  - assert the recorded bytes in the favorite's folder and the source intact (copy) or absent (move).

  Verify with a `cargo test -p helm-cli` integration target.
- [x] 4.3 Extend the CLI loop to:
  - an SFTP-fixture favorite, connected and disconnected;
  - a favorite that needs repair;
  - a stale capture, the handoff limit, and a dropped-file Add refusal.

  Verify by asserting typed results and unchanged queue, store and connection state.

## 5. Desktop destination field

- [x] 5.1 Add favorite suggestions to the transfer request's destination field:
  - suggestions only for plain text;
  - no initial highlight;
  - Down moves into the list, and Enter on a highlighted row or a pointer choice fills the field without confirming;
  - Enter with no highlight confirms the literal text;
  - Escape closes the list before the dialog;
  - unavailable rows show their reason;
  - stale replies are ignored.

  Verify with frontend unit tests for each key path and for the rename regression from 1.4.
- [x] 5.2 Show label, distinguishing path, group and availability in bounded rows (8 visible, window of 20, total/more). Keep the combobox/listbox semantics and the screen-reader announcement. Verify with frontend tests, and check that the dialog states the into-directory interpretation after a choice.

## 6. Desktop picker actions

- [x] 6.1 Add Copy selection here… and Move selection here… to the Open menu for every folder result:
  - each action names the source pane;
  - it is disabled with its reason for an empty set or an unavailable destination, including "open it first" for disconnected remotes.

  Verify with frontend tests driven by an inactive-pane invocation.
- [x] 6.2 Wire the picker-scoped F5/F6 defaults from the shared binding metadata:
  - the keys are consumed so the webview never reloads;
  - live hints appear in the Open menu and Keyboard Help;
  - rebinding is honored;
  - global F5/F6 are unchanged when the picker is closed.

  Verify with a keymap conflict-audit test and a source test.
- [x] 6.3 Stack the request above the suspended picker:
  - cancelling returns to the picker with its query and selection;
  - confirming closes both and focuses the invoking pane;
  - repeated activation opens one request;
  - a refused capture keeps the picker open.

  Verify with frontend lifecycle tests.

## 7. Desktop drop menu, handshake and save offer

- [x] 7.1 Add a pure drop-target module for the `data-favorite-drop` control and `data-favorite-entry` IDs, used by both `nativeDropTarget` and the `PointerDrag` target resolution. Implement:
  - the 600 ms elapsed-time spring;
  - the 400 ms close grace;
  - 24 px edge auto-scroll;
  - closing on drop, end, cancel and error.

  Verify with unit tests on a stepped clock, including a pass that crosses the control in under 600 ms.
- [x] 7.2 Render the drop menu from 8b's paged `Query::Hotlist`:
  - saved order, with non-droppable group headings;
  - pages of 50;
  - window clamping;
  - availability and the `Copy to <label>…`/`Move to <label>…` feedback;
  - an empty-collection hint;
  - no pane navigation.

  Verify with frontend tests and counted provider calls of zero.
- [x] 7.3 On a drop on an entry:
  - record the source (the Helm export, the pointer `DragSource` via `ExportFiles`, or external paths);
  - finish the OS handshake immediately as an accepted, non-deleting copy;
  - open the transfer request (Copy, or Move for a Helm Shift-drop) instead of calling `importFiles`.

  Verify with unit tests on the handshake arguments and on refusal for unavailable entries and invalid data.
- [x] 7.4 On a drop on the control:
  - offer to save exactly one folder, with focus on Save, through the Add from 3.3;
  - show the pending indicator after 500 ms;
  - show Saved/Edit/Undo only after persistence;
  - otherwise show the drop-target guidance.

  Verify with frontend tests for a folder, files, several items and cancel.

## 8. TUI consumer

- [x] 8.1 Add Copy/Move selection here to the order 9 terminal picker, with terminal-safe hints from the shared metadata. The actions open a terminal confirmation (operation, source pane, recorded count, destination), Enter confirms and Escape returns to the picker. Verify with a release-binary TUI test asserting the bytes in the favorite's folder, and with a test that Escape creates no job.
- [x] 8.2 If 1.1 found an editable terminal destination, wire favorite suggestions with the same fill-only and literal-Enter rules. Otherwise record the gap as not applicable in the evidence README. Verify with a TUI test, or with the recorded note.

## 9. Native and visual acceptance

- [x] 9.1 Implement the waypoint gesture from 1.5 in the Linux harness. Verify it with a harness self-test that holds over the Favorites control and reaches the drop-menu feedback without filesystem shortcuts.
- [x] 9.2 Extend the Linux real-webview suite to cover:
  - field choice then confirm;
  - literal Enter;
  - picker Copy and Move with cancellation back to the picker;
  - a Helm drag held over the control, then dropped on an entry, then confirmed;
  - an external drop from `e2e_drag_source`, then confirmed and then cancelled with the source intact;
  - the save offer followed by a restart.

  Verify by asserting bytes, source presence, queue job counts and persisted favorites.
- [x] 9.3 Run and record a manual native-drag check on Windows (build, date, steps, outcome), and on macOS if one is available, covering spring, drop, cancel, Shift-move and the save offer. Verify that the record exists under `design/workspace-refresh/evidence/favorites-as-destinations/`, with platforms that were not checked named as unverified.
- [x] 9.4 Capture the destination field list, the picker Open menu with the stacked request, the drop menu and the save offer, in Daylight and Night at 1280×800 and 1024×768. Obtain visual acceptance before creating any golden. Verify that the captures and their provenance are in the evidence folder.

## 10. Docs and discoverability

- [x] 10.1 Update the documentation:
  - `docs/user-guide.md`: Favorites as destinations, picker actions, the drop menu and the save offer;
  - `docs/running-helm.md`: the CLI directives from 4.2;
  - `docs/tc-migration.md`: the F5 field suggestions compared with the TC hotlist;
  - Keyboard Help: picker-scoped F5/F6.

  Note that `@alias` in the field arrives with F4. Verify with the docs source tests and a link check.
- [x] 10.2 Confirm that no store schema, setting or config example changed, and state this in the evidence README. Verify with `git diff` on `hotlist.toml.example` and the settings examples.

## 11. Verify and finish

- [x] 11.1 Run the affected scoped tests:
  - `cargo test -p helm-core -p helm-api -p helm-tui`;
  - `cargo test -p helm-cli --lib` and the affected non-soak CLI targets;
  - the frontend unit tests and build;
  - `cargo clippy` on the touched crates with `-D warnings`;
  - `cargo fmt --check`.

  Account separately for any failures that already existed. Verify that all of them are green.
- [x] 11.2 Measure, on recorded hardware with 1,000 favorites:
  - destination-mode warm p95 against the 50 ms target;
  - the first drop-menu page against the 100 ms target after the spring fires.

  Verify that the results are recorded in the evidence folder and that no existing P1 gate changed.
- [x] 11.3 Write the evidence README for this change: headless and native outcomes, platform limits, the manual Windows record and the TUI applicability. Verify that it links every artifact.
- [ ] 11.4 Review the whole change, fix the findings and commit the implementation. Verify the group review records and implementation commit before the final integration review.

## Finish after implementation acceptance

Archive only after every implementation task, product loop, visual check and final review has passed. Then run the archive-to-adr judgment: consider an ADR or amendment for the rule that destination routes always confirm and the non-deleting drop handshake. Verify the archive commit. These finishing steps remain required after the implementation checklist; archival is not a prerequisite to its own acceptance gate.
