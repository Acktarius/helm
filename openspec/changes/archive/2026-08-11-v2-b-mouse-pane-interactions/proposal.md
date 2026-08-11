## Why

V2-b begins by completing the desktop's basic pointer affordances: row click and tab closing have landed, but modifier selection, clicking a background tab, and resizing the two panes still have no product path. Shipping these together gives mouse users a coherent panel interaction model while keeping cursor, selection, and tab identity in core.

## What Changes

- Add an atomic core command for Ctrl-click toggle and Shift-click inclusive-range selection by active-view index, preserving Helm's separate cursor and selection channels.
- Add a command that activates an opaque tab id and its owning pane, then make tab labels clickable without interfering with close buttons.
- Replace the fixed 50/50 desktop layout with an accessible pointer-draggable and keyboard-adjustable splitter.
- Persist the split ratio as an optional, typed v1 UI setting with a default of 50%, clamped to keep both panes usable.
- Add real-webview regression coverage for modifier selection, tab activation/close propagation, pointer drag, keyboard resize, and restart persistence.

## Capabilities

### New Capabilities
- `desktop-discoverability`: Desktop-only interaction and discoverability chrome shared across the V2-b sequence, beginning with the dual-pane splitter contract.

### Modified Capabilities
- `selection-model`: Selection gains atomic toggle-at-index and range-to-index behavior over one active-view epoch.
- `workspace-session`: Tabs become directly activatable by opaque id, including a tab in the inactive pane.
- `file-panel`: Rows forward click modifiers and tab labels become actionable while still rendering core-owned cursor and selection.
- `desktop-shell`: The shell persists and applies an accessible pane split without taking ownership of file-panel domain state.
- `settings-store`: The versioned TOML schema gains an optional, defaulted pane split percentage.
- `frontend-api`: Settings and registry-dispatched interaction additions remain transport-neutral and snapshot-guarded.
- `desktop-playwright`: The real-webview harness covers modifier clicks, tab activation, and splitter input.
- `shell-acceptance`: Product-loop evidence observes core selection/tab state and persisted split state, not only DOM styling.

## Impact

Touches `helm-core` selection/tab commands and settings, `helm-api` settings shapes and schema snapshot, CLI settings consumers, the desktop generated API/bridge consumer, SolidJS pane/tab rendering and CSS, Playwright/autorun acceptance, examples, documentation, and the listed OpenSpec capabilities. No dependency is added and no filesystem operation semantics change.

No ADR — non-architectural change
