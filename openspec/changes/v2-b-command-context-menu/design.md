## Context

The V2-b branch already has core-owned pointer selection, a live command query,
one workspace-wide `CoreCommandGateway`, shared overlay routing, name prompts, and
a real-WebKit desktop harness. A row context menu can therefore be a projection and
entry point; it must not become a new command-policy layer or hold a shadow cursor.

The file list is virtualized inside an overflow scroller. A popup rendered inside that
scroller can be clipped, and a right-click can target a row that is not the current core
cursor. Both constraints shape the implementation.

## Goals / Non-Goals

**Goals:**

- Make common row actions discoverable from pointer and keyboard.
- Derive labels and shortcut hints from the live command registry.
- Guarantee the chosen row becomes the core cursor before any action executes.
- Reuse existing prompts, overlays, command serialization, refresh, and errors.
- Meet native menu accessibility, focus, and viewport behavior in real WebKit.

**Non-Goals:**

- General command enablement, plugin-provided menu sections, user-customizable menu
  order, an OS-native shell menu, or drag and drop.
- New core/API commands, key bindings, dependencies, or frontend-owned selection.

## Decisions

### D1 — Fixed roster, live records

The desktop owns an ordered list of existing row-action command ids and separators.
A pure projector joins that list with `Query::Commands`, yielding the registry title
and every current binding. Missing commands are omitted and unbound commands show no
shortcut. Showing the whole File category was rejected because it includes creation,
bulk, and argument-heavy actions that are not row context actions. A new contextual
core query was rejected because the core exposes no general enablement model and this
slice does not need one.

### D2 — Cursor placement and action share the gateway order

The row `contextmenu` handler prevents the browser menu and requests the same existing
row pointer route used by primary click, with no selection modifiers. The shell awaits
that gateway-queued cursor placement before publishing the menu state. Item activation
then uses the shell's existing command-id entry point, so prompts, overlay routing,
refresh classification, quick-view invalidation, and errors remain shared.

Shift+F10 targets the core cursor already represented by `aria-activedescendant`; it
does not invent a row index from DOM focus. Opening is refused while there is no current
row.

### D3 — Portal popup with measured viewport clamping

The component renders through Solid's `Portal` into the document body and uses fixed
coordinates. A pure geometry helper clamps the measured menu rectangle to a small
viewport inset and flips left/up naturally through clamping. Position is recalculated
after mount and on viewport resize; scrolling or changing pane/tab closes the menu.

### D4 — Native menu interaction contract

The popup uses `role=menu`; items use `role=menuitem`; separators are semantic. On open,
the first item receives focus. Arrow Up/Down wrap, Home/End jump, Enter/Space activate,
and Escape closes and returns focus to the originating listbox. Outside pointer press
and focus leaving the popup close it. Only file-row context events are suppressed.

### D5 — Product evidence crosses the real seams

Pure tests cover roster projection, geometry, and keyboard indexing. Frontend source
and orchestration tests guard the one-gateway route and cursor-before-open order. A
desktop acceptance mode observes the dispatched core commands. A dedicated Playwright
spec drives the real webview, right-clicks a non-cursor row, invokes View, observes the
viewer, and proves a prompt-backed file action plus keyboard/focus behavior. The Forge
product loop builds assets and the e2e desktop binary before running that spec.

## Risks / Trade-offs

- **[Risk] An action runs against the old cursor** → Do not publish open state until
  cursor placement resolves; acceptance asserts command order and the WebKit fixture
  targets a non-cursor row.
- **[Risk] The popup is clipped or off-screen** → Render through a portal and test the
  pure clamping helper at all viewport edges.
- **[Risk] A command needs arguments** → Reuse the existing shell entry point and name
  prompts; do not call the gateway directly from the component.
- **[Risk] Registry changes leave a dead item** → Omit missing commands and prove the
  projection with incomplete fixtures.
- **[Trade-off] No contextual disabled state** → Core has no such contract. Commands
  retain their typed refusal/error behavior instead of the frontend guessing.

## Migration Plan

This is additive UI. Rolling back removes the component, model, styles, tests, and
call-site inventory entries; no persisted data or API migration exists.

## Open Questions

None. The user authorized recommended choices unless V2 scope or architecture changes.
