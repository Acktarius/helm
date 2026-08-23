## Why

V2-b still lacks its committed in-app drag-and-drop path, so a mouse user cannot copy or move chosen entries between Helm's panes without switching to the function-key bar or keyboard. The feature should reuse Helm's proven copy/move jobs and safety rules instead of creating a second file-operation path.

## What Changes

- Make file rows draggable within the desktop webview and make the opposite pane a clear drop target.
- Route a valid drop through one atomic, workspace-wide gateway unit into the existing `cursor.to` and `file.copy`/`file.move` commands.
- Copy by default or with Ctrl, move with Shift, and preserve core's selection-or-cursor target rule.
- Refuse external, same-pane, stale-row, and changed-tab drops without submitting work.
- Extend `cursor.to` with an optional expected listing generation so a row that reordered during a drag is refused even when its old index remains in range.
- Show the destination pane and Copy/Move effect during a valid drag, then clear that feedback on every end path.
- Add focused frontend contracts and a real packaged-WebKit product loop that proves filesystem effects.
- Keep drag-out-to-OS outside this change, as allowed by V2 decisions D12 and D13.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `file-panel`: rows and panes gain the in-app drag source/target behavior and visible state.
- `desktop-shell`: drag commits are serialized, identity-checked, and dispatched through the single command gateway.
- `desktop-playwright`: the real-webview suite proves cross-pane copy/move outcomes and refused-drop behavior.
- `frontend-api`: `cursor.to` gains a transport-neutral optional generation precondition and a typed mismatch error while old index-only callers remain valid.

## Impact

The desktop frontend gains a small drag-intent model, `FilePanel` event wiring, an atomic gateway operation, shell orchestration, styling, tests, and product-loop documentation. `helm-api` and core gain the optional `cursor.to` generation precondition plus a typed mismatch error; schema snapshots and downstream compatibility checks update in the same change. Core selection semantics, the operation engine, queue UI, command registry, and existing index-only callers remain unchanged; no new dependency is needed.

## Decision record

This change is recorded as ADR-0070 (`docs/adr/0070-view-index-mutations-carry-listing-generation.md`).
