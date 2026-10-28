## Why

After 8b a favorite can take a pane to a folder, but copying into that folder still means opening it in the other pane first and pressing F5. The September 29 decisions make a saved place usable wherever a path is accepted, starting with copy and move destinations. They also require that choosing a favorite only fills the destination: every transfer still passes the pre-flight confirmation that `copy-move-dialog` adds.

## What Changes

The three entrances below are listed in order of value. Implementation delivers and proves them in that order.

- **F5/F6 destination field suggests favorites.** When the user types plain text (not a path) in the pre-flight destination field, a list of matching favorites appears. Results come from 8b's folder query in a destination mode that searches favorites only, uses direct matches only (no fuzzy fallback), returns at most 20 rows and does no I/O. Choosing a suggestion calls 8b's pick-only resolution and fills the field with the folder's exact path plus a trailing separator. It confirms nothing. Enter still confirms exactly the text in the field, so the orthodox F5-then-Enter flow and rename-on-copy stay as they are. Remote favorites that are not connected, favorites that need repair, and paths that cannot be written as text appear as unavailable, each with its reason.
- **Picker "Copy selection here…" / "Move selection here…"** are added to the Favorites & folders picker's Open menu for every folder result. Inside the picker, F5 and F6 are scoped shortcuts for these actions. Each action records the invoking pane's chosen set at that moment (the existing bounded, stale-checked export: selection first, otherwise the cursor row). It then opens the same pre-flight dialog, prefilled with that destination and naming the source pane. An empty or untransferable chosen set disables the action and shows the reason. A stale capture is refused and the picker stays open. Cancelling the pre-flight returns to the picker with its query and selection intact.
- **Drop onto the toolbar Favorites button.** Holding a drag over the button for 600 ms opens a drop menu of favorites in saved order, with one-level groups as sections, paged through bounded windows. Dropping on an available entry opens the same pre-flight for the dropped items: Copy by default, Move with Shift for drags that start in Helm, always Copy for external drops. Dropping exactly one folder on the button itself (not on an entry) offers to save it as a favorite through 8b's Add. Hovering never navigates a pane. The OS drag handshake is always completed as a non-deleting copy handoff, so a cancelled pre-flight cannot make the source application delete anything.
- **No route starts a transfer without the pre-flight confirmation.** This narrows `copy-move-dialog`'s rule that direct-manipulation routes submit without the dialog. Drops onto a favorite are the one exception. Drops onto panes and folder rows keep submitting directly.
- **Everything can be driven headlessly.** Destination suggestions, destination resolution, source capture, and the split between prepare and confirm can all be driven through `helm-cli workspace` (`query-api` / `command`), with assertions on real destination bytes and on the absence of any job before confirmation.
- `@alias` syntax in the same destination field belongs to `favorite-alias-paths` (F4). That change extends this field and does not change the suggestion rules defined here.

## Capabilities

### New Capabilities

None. Each concern extends a capability that exists today or that a dependency introduces.

### Modified Capabilities

- `transfer-request` (introduced by `copy-move-dialog`): favorite suggestions in the destination field that only fill the field; requests opened from a folder destination with a recorded source set; drops onto a favorite open the request, which narrows the direct-drop rule.
- `folder-navigation` (introduced by 8b): destination-mode search and destination resolution with typed availability for local, connected remote, disconnected remote and repair-needed favorites, all with no I/O.
- `frontend-api`: destination-mode query and resolution shapes, a recorded source set on a confirmed request, and Add from an explicitly dropped folder; typed errors; snapshots.
- `command-registry`: picker-scoped Copy/Move-here actions and their F5/F6 hints come from shared scoped binding metadata. No new global chord is added.
- `desktop-overlays`: picker Copy/Move selection here actions; the toolbar Favorites drop menu and the offer to save a dropped folder; focus/Escape return paths; native acceptance.
- `file-interchange`: favorites as a drop target for Helm drags and external OS drags; a non-deleting copy handshake; hovering never navigates a pane.
- `helm-tui`: the terminal favorites picker offers confirmed Copy/Move selection here. The terminal destination suggests favorites wherever it has an editable destination.

## Impact

- **Rust:** `helm-core` gets folder-query destination mode, destination resolution and Add-from-dropped-folder validation. `helm-api` gets typed shapes, the schema snapshot and generated TypeScript. Existing `Query::ExportFiles` capture and `copy-move-dialog` submission are reused, with no new operation kind or queue path.
- **Desktop:** the transfer request overlay gets destination suggestions. `HotlistOverlay` (8b's picker) gets the Open-menu actions. `toolbar/Toolbar.tsx` becomes a drop target and gets the drop menu. `main.tsx` changes native and pointer drop hit-testing (`nativeDropTarget`, `PointerDrag`, `NativeDragController`) so a drop onto a favorite opens a request instead of calling `ImportFiles`.
- **CLI / TUI:** `helm-cli workspace` product loops. The terminal picker action, plus terminal field suggestions where the terminal has an editable destination.
- **Docs and config:** `docs/user-guide.md`, `docs/running-helm.md`, `docs/tc-migration.md`, Keyboard Help, API snapshots. No store schema, setting or config example changes.
- **Dependencies:** implementation starts after 8b (`workspace-favorites-navigation`) and order 9 (`workspace-tui-redesign`) complete and sync, **and after `copy-move-dialog` completes and syncs**. No new crate or npm dependency.
- **Harness:** the Linux X11/XTest native drag harness (`e2e/helpers/nativeInput.ts`, `nativePointer.py`, `e2e_drag_source`) needs one small extension, a drag gesture that pauses at a point and then moves on. Native drag on Windows and macOS remains unproven by automation and is recorded as a manual check.
- Planning product e2e: `notApplicable`, because this change produces planning artifacts only. Implementation is pending.

## Non-goals

- Starting any transfer from a favorite without the pre-flight confirmation.
- `@alias` paths (F4); the split button and quick menu (F2); suggested folders (F5).
- Folder completion for typed paths in the F5/F6 field.
- Connecting to a disconnected remote favorite from the pre-flight dialog or the drop menu.
- Drop targets on the pane path-bar stars, Locations or the picker.
- A setting to skip the pre-flight.
- Changing how drops onto panes or folder rows behave.

## Decision record

This change is recorded as [ADR-0124](../../../../docs/adr/0124-favorite-destinations-confirm-recorded-sources.md), amending ADR-0123's direct-drop scope and extending ADR-0096's separation between native acknowledgement and completed transfer.

