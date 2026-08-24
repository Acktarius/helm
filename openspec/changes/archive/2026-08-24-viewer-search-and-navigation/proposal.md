## Why

The shared F3/Ctrl+Q preview now scrolls large files well, but it still cannot
find text or jump to a line. Adding those controls while the new shared viewer
code is fresh completes the daily file-inspection workflow without giving up
bounded reads or headless parity.

## What Changes

- Add cancellable, background literal-text search to both core viewer
  sessions, with optional case matching, next/previous navigation, one-time
  boundary wrap, honest progress/no-match/error states, and stale-result
  rejection.
- Add a one-based goto-line command for either F3 or quick view while keeping
  the existing scripting `view.goto` command compatible.
- Extend bounded viewer API results with search and navigation state plus
  window-local match spans; expose all new commands through `helm-cli`.
- Add one shared desktop search/goto bar and match rendering to both preview
  mounts. F3 uses Ctrl+F; quick view uses Ctrl+Shift+F so Ctrl+F remains the
  active pane filter. Ctrl+G opens goto-line on both.
- Persist line wrapping separately for F3 and Ctrl+Q through typed settings,
  CLI settings, the desktop Config UI, and each surface's live Wrap control.
- Add core/CLI and real-webview product loops proving search, navigation,
  key ownership, bounded reads, and saved wrap choices.

## Capabilities

### New Capabilities

_None — this extends the existing viewer, settings, command, keymap, and
desktop contracts._

### Modified Capabilities

- `internal-viewer`: viewer sessions gain bounded background text search,
  match navigation, target-line state, and goto-line behavior.
- `frontend-api`: viewer search/navigation state and commands cross the typed,
  snapshot-guarded wire contract.
- `command-registry`: search, next, previous, clear, goto-line, and the desktop
  quick-view search entry point are registered and wired.
- `keymap`: Ctrl+Shift+F resolves to the quick-view search entry command while
  the existing Ctrl+F quick-filter binding remains unchanged.
- `desktop-viewer`: F3 and Ctrl+Q share search/goto presentation, highlighting,
  navigation, polling, and focus behavior.
- `settings-store`: separate F3 and quick-view wrapping choices persist as
  optional v1 fields with absent-means-false compatibility and headless control.
- `desktop-config-ui`: the Tools settings surface exposes and honestly saves
  both viewer wrap defaults.

## Impact

- `crates/helm-core`: viewer search worker/state, workspace target routing,
  command schemas/handlers, typed settings, and FakeVfs tests.
- `crates/helm-api`: additive DTO/query/error/settings fields and schema
  snapshot updates.
- `apps/helm-cli`: workspace command/query formatting, settings fields, and a
  fixture product loop for both viewer targets.
- `apps/helm-desktop/frontend`: generated API types, shared preview controller
  and renderer, F3/quick-view shortcut routing, Config UI controls, unit tests,
  and Playwright acceptance.
- `docs/` and OpenSpec specs: command, settings, viewer, and usage contracts.
- No new runtime dependency is planned.

## Decision record

This change is recorded as ADR-0080
(`docs/adr/0080-viewer-search-is-bounded-session-state.md`).
