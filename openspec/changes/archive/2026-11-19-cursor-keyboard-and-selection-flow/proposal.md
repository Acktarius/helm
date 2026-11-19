## Why

Phase 4 of the November 17 UX audit covers cursor continuity, keyboard access to filtered files, type-to-jump, and selection responsiveness. Current code still has absent initial cursors, an empty state that hides the parent row, filter keys trapped in the input, and per-command session capture proportional to the full selection.

## What Changes

- Give file tabs a useful initial/restore cursor, allow early core landing, and preserve newer user input.
- Follow successful rename and new-folder creation safely; make successful-copy selection clearing consistent beyond the existing capture limit.
- Retain `..` in empty non-root folders and make Enter/Down from the quick filter reach its first result.
- Add configurable type-to-jump, defaulting to plain typing as selected by the user. Keep filtering, marks and preview-content search separate.
- Add bounded visual feedback for cursor/selection input without allowing previews to authorize file operations.
- Materialize session snapshots when writing rather than per input, keep debounce workers bounded, and persist no more than 1,000 selected names per tab.

## Capabilities

### New Capabilities

- `quick-search`: Core-owned per-tab filename prefix search, portable commands and frontend input routing.

### Modified Capabilities

- `workspace-session`: Initial/restore/operation cursor landing and deferred session capture.
- `selection-model`: Consistent completed-operation clearing and bounded transient input feedback.
- `file-panel`: Parent row in empty folders, quick-filter exit keys, cursor and mark presentation.
- `session-store`: Bounded persisted selection intent and compatible restoration.
- `settings-store`: Typed type-to-jump mode with a plain-typing default.
- `frontend-api`: Bounded quick-search and selection-feedback facts/commands where needed.
- `keymap`: Type-to-jump routing and clearly named preview-content search.
- `vfs-provider`: Optional operation-scoped identity observations.
- `operation-engine`: Bounded runtime arrival evidence separate from undo.
- `listing-engine`: Off-lock, guarded arrival identity enrichment.

## Impact

Core workspace/listing/operation reconciliation, session capture, typed settings and public API; desktop and TUI input/presentation; CLI product loops; targeted regression tests and native Windows evidence. Preserve ADR-0144's complete initial desktop reveal and ADR-0143's cached refresh. No new dependencies or file operations against the audit source.

## Decision record

- [ADR-0145: List input feedback is bounded and core-authoritative](../../../../docs/adr/0145-list-input-feedback-is-bounded-and-core-authoritative.md)
- [ADR-0146: Materialize bounded session intent at write time](../../../../docs/adr/0146-materialize-bounded-session-intent-at-write-time.md)
- [ADR-0147: Observe operation arrivals off the listing path](../../../../docs/adr/0147-observe-operation-arrivals-off-the-listing-path.md)
