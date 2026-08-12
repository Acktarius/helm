## Context

Helm already exposes the active command registry over `Query::Commands`: every record carries its stable id, title, category, argument schema, and all bindings from the composed live keymap. The command palette and Config UI consume that query, the desktop routes UI-entry commands through one `CoreCommandGateway`, and ADR-0069 requires discoverability chrome to project the registry rather than copy it.

There is no Help command or overlay today. The fn-bar deliberately omits its planned Help item rather than ship a dead control. V2-b also lacks the final paired acceptance workflow that proves its discoverability surfaces compose into a complete daily task.

## Goals / Non-Goals

**Goals:**

- Make F1 a real, rebindable command whose headless execution succeeds and whose desktop effect is a live-keymap reference.
- Let users find commands by title, id, category, or any active chord and see every command, including unbound ones.
- Keep Help read-only, accessible, resilient to empty/error states, and consistent with existing native dialogs.
- Prove the same Help opens from F1, palette, and fn-bar menu and reflects a real Config UI rebind.
- Close V2-b with chained pointer-action and keyboard-only packaged-WebKit workflows that assert domain effects.

**Non-Goals:**

- Executing commands from Help or replacing the command palette.
- Editing bindings inside Help; the existing Config UI owns that workflow.
- Adding a new API query, settings field, dependency, or keymap watcher.
- Treating literal zero-key text entry as pointer acceptance; text fields still accept normal typed input.
- Adding an on-screen keyboard, clipboard automation, or Help to the TUI.

## Decisions

### F1 resolves through a registered UI-entry command

Add `ui.help_open` as a `Category::Ui` NoArgs command with title `Keyboard Help`, default hint/binding F1, and a successful no-op core handler. The desktop routes the successful id to Help through the same post-execute helper used by palette and settings. This keeps rebinding, unbinding, CLI enumeration, P2 behavior, and the one-gateway rule intact.

Direct DOM interception of F1 is rejected because it would keep opening Help after the user rebound F1 and would not exist in core/CLI. Reusing `palette.open` is rejected because one command id cannot select two different overlay effects honestly.

### Help loads once per open and filters the live records locally

Each open issues `Query::Commands { query: null }`. A pure projector applies trimmed, case-insensitive all-token matching across title, id, category, and every binding, then groups the retained records by stable category order without changing registry order inside a group. Empty query shows all records. Unbound commands remain visible with an explicit `Unbound`; alternate chords are all rendered.

Using core's fuzzy query for each keystroke is rejected because it searches title/id, not bindings or category: searching `F5` would fail to find Copy. Growing the API solely for this overlay is unnecessary because the bounded full registry already crosses the wire.

### Help is a reference dialog, not a second palette

Use a native modal `<dialog>` with a labelled, autofocus search input; semantic grouped lists of noninteractive command rows; polite result count; loading, error, and no-results states; and a Close button that remains reachable. Escape and Close converge on one shell close path and restore focus to the active pane's file list. The overlay never imports or invokes command dispatch.

The restrained existing overlay vocabulary and tokens are reused. There is no decorative motion and no row-grid animation. Native dialog containment is preferred over custom trapping.

### Every discoverability entry projects or routes the same command

Add Help to the fn-bar menu, but change the menu model from hardcoded labels to a roster of command ids projected through live `CommandInfo.title`. Settings, Themes, and Help therefore follow ADR-0069 together. Palette already lists the new command automatically. All three entry points route through the existing shell command activation path; Help adds no raw gateway caller.

While Help is open, the shared overlay suppression state prevents workspace chords from reaching core while editable-input routing still permits search text. F1 is not hardcoded as a close action.

### Final V2-b acceptance is two closed product workflows

Create a runtime-random fixture with distinct source/destination directories, names, and bytes. The pointer workflow uses visible pointer surfaces for navigation and action choice; Playwright `fill` supplies required text without shortcut/action keys. The keyboard workflow performs no pointer action. Each chains navigate → filter → select → copy → rename → view → find and asserts landed bytes, source/rename state, visible viewer content, and find navigation/result state.

One chained workflow per input style is preferred over a set of visibility checks because it proves the surfaces compose and would fail against stub handlers. The tests use work/listing/filesystem conditions, not sleeps.

## Risks / Trade-offs

- **A stale registry view after a keymap edit** → Load fresh on each open and prove close → real Config UI rebind → reopen.
- **Search semantics drift from what users see** → Keep matching and projection pure; test title, id, category, alternate chord, case, tokens, and unbound rows.
- **An overlay consumes workspace keys or loses focus** → Extend the shared suppression state and prove editable typing, Escape dismissal, and exact pane-list focus restoration in WebKit.
- **Pointer acceptance quietly uses shortcut keys** → Give the spec an explicit rule: only text-field input may type; every action selection uses visible pointer controls.
- **Long end-to-end workflows become flaky** → Use discriminating isolated fixtures, exact row lookup, queue job identities, and work-based expectations already established by prior V2-b loops.

## Migration Plan

This is additive. Ship the registry/default-keymap command, desktop overlay/routing, docs, and packaged-WebKit proofs together. Rollback removes `ui.help_open`, its F1 binding, the dialog/menu wiring, and the acceptance specs; no persisted data or API schema shape requires migration. User keymap files that mention `ui.help_open` fail as unknown only after such a rollback, matching any removed command id.

## Open Questions

None. Existing ADRs and the V2-b exit contract determine the approach.
