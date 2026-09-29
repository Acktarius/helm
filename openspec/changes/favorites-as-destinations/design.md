## Context

The motivation is in proposal.md (Why). This design rests on two contracts that are still in flight. It extends them and does not restate them.

- **8b `workspace-favorites-navigation`** provides:
  - stable favorite IDs and one-level groups;
  - paged `Query::Hotlist`;
  - the combined folder query, with direct-before-fuzzy ranking, a 1,024-byte query limit and 50/200 windows;
  - **pick-only resolution** (task 5.6), which returns a typed destination without touching panes, history, recents or connections;
  - durable remote favorites (saved-connection ID plus a relative folder);
  - the Favorites & folders picker, with its Open menu and scoped binding metadata.
- **`copy-move-dialog`** provides:
  - the `transfer-request` capability: F5/F6 open a pre-flight dialog whose destination is one editable full path. The path's shape decides between rename and into-directory, and the dialog states which interpretation applies before confirmation;
  - a side-effect-free destination validation query;
  - the rule that direct-manipulation routes (drag and drop) keep submitting without the dialog.

What exists in code today:

- **Source capture.** `Query::ExportFiles` freezes a pane's chosen set (the selection, otherwise the fallback row or cursor) into explicit `FileExport` entries. It refuses stale `source_id`/generation, does no metadata I/O, and is bounded by `MAX_FILE_HANDOFF_ENTRIES` = 16,384 and `MAX_FILE_HANDOFF_BYTES` = 8 MiB.
- **Drag and drop has two lanes in `main.tsx`:**
  - `PointerDrag` starts a native OS drag for Local, System and Network rows through `NativeDragController`, and otherwise runs an internal gesture through `createDragDropOrchestrator`, which calls `coreCommands.transfer`.
  - Native events (`over`/`drop`/`leave`/`end`/`error` with window coordinates, `withinHelm`, `shift`/`ctrl` and `paths` on drop) come from `drag_drop/{linux,portable}.rs`.
  - `nativeDropTarget` hit-tests `.pane[data-side]` with `elementFromPoint`, and a native drop calls `ImportFiles`. External drops are always Copy (`move = withinHelm && shift && !ctrl`).
  - GTK completes the drop with `drag_finish(accepted, del = false, …)`. A drop over the toolbar resolves to no target today.
- **Toolbar.** The toolbar Favorites control (`toolbar-hotlist-go`, star, `hotlist.go`) opens today's list picker.
- **Test harness.** The Linux harness drives real GTK drags with XTest (`e2e/helpers/nativeInput.ts`, `nativePointer.py`) and a foreign GTK source (`e2e_drag_source`). A gesture is `begin` → `over` → `drop`/`end` at one target point. Windows OLE and macOS drag code has no automated harness.
- **TUI.** The TUI dispatches `file.copy` on F5 directly. Order 9 gives it the terminal favorites picker and a consistent confirmation-dialog family.

## Goals / Non-Goals

**Goals:**
- Every favorites-as-destination route reaches a job only through a confirmed transfer request.
- A choice only ever fills a destination.
- The count that is confirmed is the count that is submitted.
- Search and hover perform no I/O.
- The shared contracts can be driven headlessly.
- No new store field, setting, operation kind, queue path or dependency.

**Non-Goals:**
- Connecting disconnected remotes from these routes.
- Folder completion in the F5 field.
- Drop targets other than the toolbar control.
- Automated native-drag proof on Windows or macOS.
- A TUI port of the F5 pre-flight if `copy-move-dialog` did not ship one.

## Decisions

### 1. Extend the dependencies' contracts; never fork them

Every behavior is written as an ADDED requirement on the capability that owns it: `transfer-request`, `folder-navigation`, `frontend-api`, `command-registry`, `desktop-overlays`, `file-interchange` and `helm-tui`.

One rule conflicts. `copy-move-dialog` says drops "SHALL continue to submit without opening the transfer request dialog". F1 needs a drop onto a favorite to open the dialog. That rule is not in `openspec/specs/` yet, so it cannot be MODIFIED here. Task 1.1 therefore runs once `copy-move-dialog` has synced and adds a MODIFIED copy of that requirement to this change. The copy scopes it to drops whose target is visible in a pane. The main spec then never holds two contradicting requirements. The copy-move-dialog owner is told of the narrowing.

*Alternative:* MODIFY now against the in-flight text. Rejected: validation and archive would target a requirement that does not exist, and the edit would change another change's in-flight contract.

### 2. Enter always confirms the literal field text

The suggestion list opens only for plain, non-empty text that the shared 8b parser does not classify as an explicit path or a remote address. Because the prefill is always a path, the classic F5 → Enter flow never shows a list.

Keys and choices:
- The list opens with no highlight.
- Down enters the list. Enter on a highlighted row fills the field and returns focus to it.
- Enter with no highlight confirms the literal text (`copy-move-dialog`).
- Escape closes the list first, then the dialog.
- A pointer choice fills the field.

The mode uses direct matches only. Under 8b's fuzzy fallback, a rename such as `report-v2.docx` could match long favorite paths as a scattered subsequence, and a list would then sit on top of a rename.

*Alternative:* highlight the first result, as the picker does. Rejected: Enter would change meaning depending on the collection's contents. A rename to `notes` would become "copy into Notes/" after one more Enter.

*Alternative:* a "Favorites…" button that opens the full picker in pick mode. Deferred: the inline list and F4's `@alias` cover the need.

### 3. A choice writes text, not a hidden binding

Choosing fills the field with the resolved destination text plus the platform separator. `copy-move-dialog`'s own trailing-separator rule then fixes the into-directory interpretation. This holds even if the favorite's folder was deleted: validation refuses the destination instead of reading it as a rename.

After a choice, the text is ordinary text. The user can append `2026/` or a new file name, which gives "rename into a favorite" at no extra cost. The text must be lossless. A path that cannot round-trip through editable text resolves as `not representable` rather than being approximated. The `~` shortening is used for display only and never written into the field.

*Alternative:* a token or chip bound to the favorite ID. Rejected: it creates two sources of truth in one editable field, and the binding goes stale silently after an edit. F4 provides the textual favorite reference (`@alias`).

### 4. Remote favorites are destinations only while mounted

Destination resolution extends pick-only resolution:
- A remote favorite whose saved connection is mounted in this workspace maps, through the connection coordinator's in-memory mount table keyed by saved-connection ID, to that mount's folder, written in the text form a pane path bar accepts. After a reconnect under a changed mount identity, the favorite maps to the new mount.
- An unmounted remote favorite is `not connected`, with the connection's ID and label.
- Forgotten connections and unresolved legacy targets are `needs repair`.

None of these routes connects. Disabled rows say "open it first". 8b's Open → Other pane keeps source focus and selection, so the fallback is: open in the other pane, then press F5.

*Alternative:* "Connect and continue", which runs the shared sign-in, trust and recovery flow and then opens the pre-flight. Deferred (Open Question 1): it stacks connection prompts on a modal and holds a recorded source through an unbounded sign-in, and 8b's pick-only contract forbids connecting.

### 5. The source set is recorded at invocation and frozen

**Picker actions.** A picker action calls `Query::ExportFiles` with the invoking pane's rendered identity at the moment of choice. That pane may be inactive, for example when the picker was opened from the right pane's star.

**Drags.** The source depends on how the drag started:
- A native drag that starts in Helm reuses the export that `drag_prepare` already captured.
- A pointer drag for a non-native provider (SFTP, archive) records its `DragSource` (pane, tab, index, generation) through `ExportFiles` at drop.
- An external drop records its validated OS paths.

**Guarantees.** Recording does no I/O. The dialog's count comes from the recorded set, and confirmation submits exactly that set. A stale capture is refused before any dialog opens. Items that disappear later go through the job's normal per-item outcomes (`copy-move-dialog`'s failure decisions).

*Alternative:* resolve the chosen set at confirmation behind a generation check. Rejected on two grounds:
- The listing generation advances on every landed batch, sort or rescan, so a harmless watch event would refuse a valid request.
- An inactive-pane source would need a new addressed variant of `file.copy`.

*Trade-off:* a set larger than 16,384 entries or 8 MiB is refused on these routes with a typed limit error that points to F5/F6. F5/F6 themselves are not affected.

### 6. Submission reuses copy-move-dialog's confirmed request

Validation (`copy-move-dialog`'s query) runs against the recorded set and the edited destination. Confirmation goes through `copy-move-dialog`'s submission. If that submission can only express "the active pane's chosen set", F1 adds one optional recorded-source field. The field carries the export's entries as VPaths, not OS strings, so remote and archive sources keep working.

No new operation kind, queue path or undo rule is added. The conflict policy stays `Ask`, and the error policy is whatever `copy-move-dialog` chose for F5/F6.

*Alternative:* a dedicated `TransferToFavorite` command. Rejected for the same reason in-app drag rejected `TransferBetweenTabs`: it would duplicate destination rules and create a second file-operation contract.

### 7. Drop menu: shell-owned hit-testing and timers over 8b's paged favorites

A pure module, alongside `dragDrop.ts`, resolves the drop target from `data-favorite-drop="control"` and `data-favorite-entry="<id>"`. Both lanes use it: `nativeDropTarget` and the target argument of `PointerDrag.move` and `PointerDrag.up`.

Timings:

| Behavior | Value |
| --- | --- |
| Spring open after continuous hover | 600 ms of elapsed time, not a count of motion events. GTK emits motion only on movement; OLE `DragOver` repeats. |
| Close grace after the pointer leaves the control and the menu | 400 ms |
| Edge auto-scroll zone | 24 px |
| Auto-scroll speed | one row per 100 ms |
| Page size | 50 favorites per `Query::Hotlist` page, loaded on scroll |

Placement and contents:
- The menu is placed with the shell overlay's anchoring and is clamped to the window.
- Groups are non-droppable section headings. There are no submenus, because one level of groups means no second spring level.
- Availability comes from the destination resolution records and needs no I/O.

Drop outcomes:
- A drop on an entry records the source (Decision 5) and opens the request. It never calls `importFiles`.
- A drop on the control is Decision 9.
- Feedback reads `Copy to <label>…` or `Move to <label>…` and reuses `DropTargetFeedback`'s truthful-target pattern.

*Alternative:* open the menu as soon as the pointer enters the control. Rejected: a drag crossing the toolbar toward the other pane would flash menus over its target.

*Alternative:* after a drop on the control, open the full picker. Rejected: the native drag loop has ended by then, so the user would need a second interaction to type. The picker actions already cover keyboard users.

### 8. The OS handshake completes at drop as a non-deleting copy

The source application may be blocked in its drag loop (on Windows, `DoDragDrop` is modal), so the handshake cannot wait for a dialog. When a drop lands on an available entry, Helm finishes it immediately:
- GTK: `drag_finish(true, del = false)`.
- Windows and macOS: a copy effect.

This holds even for a Helm Shift-drop, whose Move is Helm's own job after confirmation. An unavailable entry or invalid data finishes the handshake with accepted = false.

A cancelled pre-flight therefore cannot cause any source application to delete its items, and external drops stay Copy under the existing file-interchange rule.

*Alternative:* report the eventual effect after confirmation. Rejected: this is impossible without blocking the source's loop for as long as the dialog stays open.

### 9. Dropping a folder on the control offers to save it

The offer appears only for exactly one folder:
- A Helm row's kind comes from its listed row, with no I/O.
- An external path gets one metadata read off the workspace lock, with a pending indicator after 500 ms and a cancel option.

Saving uses 8b's Add for an explicit folder, which includes revealing an already-saved folder, the unsaved-remote save-connection flow, and refusing unsupported routes such as archive members. The offer places focus on Save. Saved/Edit/Undo feedback appears only after persistence succeeds.

*Alternative:* save silently and offer Undo. Rejected: the control is also the spring target, so a drop that misses an entry by a few pixels would add a favorite. The offer costs one Enter.

*Alternative:* accept several folders at once. Deferred to import-style work (F9).

### 10. Picker actions for every folder result, with scoped F5/F6

The Open menu gains Copy selection here… and Move selection here… for every folder result, because pick-only resolves favorites, recents, open-tab folders and explicit paths identically. Restricting the actions to favorites would add a rule with no safety value.

F5/F6 are picker-scoped defaults taken from 8b's scoped binding metadata. The mnemonic is "copy to here". The handler must consume the keys so the webview never reloads on F5. The keys are conflict-audited, and the visible menu items remain whatever the bindings are.

The request opens stacked above the suspended picker, following 8b's nested-Escape ownership. Cancelling returns focus to the picker with its query and selection. Confirming closes both surfaces and focuses the invoking pane.

*Alternative:* close the picker first. Rejected: correcting a wrong favorite would mean pressing Ctrl+D again and retyping, because 8b resets the filter on each fresh invocation.

### 11. TUI and CLI consume the same core seams

**TUI.** The order 9 terminal picker gains both actions, with terminal-safe hints from the shared metadata. They open a terminal confirmation from order 9's dialog family, showing the operation, source pane, recorded count and destination. Field suggestions are wired only if task 1.1 finds that `copy-move-dialog` gave the terminal an editable destination. Otherwise this is recorded as not applicable and not built here. Drag and drop does not apply to a terminal.

**CLI.** The CLI proves each seam through `helm-cli workspace`:
- `query-api` for destination search, destination resolution and `ExportFiles`;
- `command` for submission and dropped-folder Add;
- `query` for the queue.

It asserts that no job exists before confirmation and that bytes land after it. There is no new CLI grammar. `@alias` CLI path arguments belong to F4.

## Risks / Trade-offs

- [Two dependency contracts are still in flight: 8b pick-only and copy-move-dialog submission] → Task 1.1 freezes both before any code. F1 adds only destination mode, destination resolution and one optional recorded-source field.
- [The main spec could contradict itself on direct drops] → The MODIFIED conversion in task 1.1, and a note to the copy-move-dialog owner.
- [Native drag on Windows and macOS is not automated, and Windows is the primary development platform] → Hit-testing, the spring state and the handshake choice are pure modules with stepped-clock unit tests. Linux XTest proves real GTK behavior. A recorded manual Windows check (build, date, steps, outcome) gates archiving the drop-menu slice.
- [A remote mount path goes stale between choice and confirmation] → `copy-move-dialog` validation refuses at confirmation, and the field stays editable.
- [Recorded items change before confirmation] → The job's per-item outcomes and failure decisions report them. Nothing is skipped silently.
- [Scoped F5/F6 could collide with bindings or reload the webview] → Shared conflict audit, consumed keys, a source test and a native check. The menu items always remain.
- [A spring menu could hide the pane the user is aiming for] → The 600 ms dwell, anchoring under the toolbar, clamping to the window, and closing on leave after the 400 ms grace.
- [Selections over the handoff bound are refused on these routes] → A typed limit error that names F5/F6. No silent truncation.

## Migration Plan

1. Wait for 8b, order 9 and `copy-move-dialog` to complete and sync. Reconcile their final contracts (task 1). Add the MODIFIED direct-drop narrowing.
2. Ship the core modes and resolution, the API shapes, the snapshot, generated TypeScript, CLI loops and the TUI together. Everything is additive. No persisted data or store schema changes, and no setting is added.
3. Ship the desktop surfaces in value order: field, then picker, then drop menu. The Windows manual check gates the drop-menu slice.
4. Rollback: remove the entrances and the optional fields. Nothing persisted depends on them.

## Open Questions

1. Should a later change add "Connect and continue" for disconnected remote favorites (Decision 4)? This is a product call. Adding it later extends `desktop-overlays` and changes none of these contracts.
2. Should field suggestions later include session recents, and F5 Suggested once it exists? Measure after release. The query's source filter makes this a data change, not a new contract.

## Verification

- **Core tests.**
  - Destination mode: whole-collection coverage, direct matches only, the path-input marker, the 20-row limit error and superseded generations.
  - Resolution: local text plus separator, mount mapping before and after reconnect, not connected, needs repair and not representable.
  - Side effects: counted provider calls are zero, and panes, tabs, selections, history, recents and connections are unchanged.
- **API.** Snapshot and generated TypeScript updated. Exhaustive CLI and TUI consumers handle the new shapes.
- **CLI.** Prepare leaves the queue empty. Confirm lands the recorded bytes in local and SFTP-fixture favorites. Refusals are covered for stale capture, empty set, handoff limit and dropped files.
- **Frontend unit tests.**
  - Field keys: literal Enter, Down, fill, nested Escape, stale replies.
  - Drop-target resolution and the spring and close timers, on a stepped clock.
  - The handshake is accepted as copy with no delete.
  - Picker stacking and focus return.
- **Native Linux e2e** (desktop-overlays acceptance) with the extended waypoint gesture. **Manual Windows check** recorded under `design/workspace-refresh/evidence/favorites-as-destinations/`.
- **Budgets**, measured on recorded hardware with 1,000 favorites and never asserted in `cargo test`:
  - destination-mode warm p95 under 50 ms (8b's search target);
  - first drop-menu page rendered within 100 ms of the spring firing.
