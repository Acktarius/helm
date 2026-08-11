## Context

V2-b starts after MVP with a partially landed mouse seam: rows dispatch `cursor.to`/`nav.enter`, and tab close accepts an opaque id, but modifier clicks are discarded, tab labels are inert, and `.panes` is fixed to `1fr 1fr`. Core already owns the active view, enumeration epochs, cursor, selection, opaque tab ids, settings store, and generated transport contract. The desktop must extend those owners rather than mirror them locally.

The change crosses core, API, CLI consumers, settings, SolidJS, and the real-webview harness. It therefore needs an explicit design despite introducing no dependency or new subsystem.

## Goals / Non-Goals

**Goals:**

- Complete Ctrl-click, Shift-click, background-tab activation, and pane resizing as real product paths.
- Keep selection range resolution and tab ownership atomic in core.
- Keep the bridge transport-neutral and the frontend limited to input modifiers and geometry.
- Persist an accessible split ratio in the typed, human-readable settings store.
- Prove domain effects through core queries/settings persistence and presentation/input through Playwright.

**Non-Goals:**

- Column headers, breadcrumbs, locations, quick filter, function bar, context menu, help, or DnD (later V2-b changes).
- Dragging tabs, reordering tabs, more than two panes, per-workspace layout profiles, or OS window-layout persistence.
- Clearing Helm's independent selection channel on an ordinary click.

## Decisions

### 1. Registry commands own modifier selection

Add index-bearing registry commands `select.toggle_at` and `select.range_to`; `select.range_to` carries an `additive` boolean for Ctrl+Shift. Each handler resolves ids and the listing epoch in one listing read, updates the cursor and selection against that epoch, and rejects an out-of-range index without mutation.

- Plain click remains the shipped `cursor.to` behavior.
- Ctrl-click dispatches `select.toggle_at`: toggle the target, preserve other membership, and move the cursor to it.
- Shift-click dispatches `select.range_to { index, additive: false }`: use the pre-command cursor as anchor (or the target when no cursor exists), replace selection among entries in the active view with the inclusive range, preserve selected entries hidden by a filter, and move the cursor.
- Ctrl+Shift dispatches the same command with `additive: true`, adding the inclusive range without clearing visible membership.

This is preferable to a frontend-held range anchor, which would alias after sort/filter/rescan and could direct a later file operation at the wrong entries. Separate command ids keep argument schemas simple and make headless regression scripts explicit.

### 2. `tab.activate { tab }` addresses the opaque id globally

Add `tab.activate` with `TabId` args. Core finds the owning column, makes that tab active, and makes that column the active side in one command. Unknown ids return the existing typed unknown-tab error and leave both panes unchanged. Clicking the active tab is an idempotent success.

The label becomes a native button. The existing close button remains a sibling action inside the tab item and stops propagation, so closing a background tab does not activate it first. This is preferable to repeated `tab.next` calls, whose result depends on a stale frontend index and needlessly changes intermediate state.

### 3. Splitter owns geometry; settings own only the percentage

Render left pane, a native-accessible separator, and right pane explicitly rather than iterating a two-item array. A pure splitter controller converts pointer coordinates to a percentage and clamps it to `25..=75`. During drag the Solid signal updates layout immediately; on pointer-up/cancel, one `UpdateSettings` persists the final integer percentage. ArrowLeft/ArrowRight change it by two percentage points and persist; Home/End choose 25/75; Enter restores 50.

The separator uses `role="separator"`, `aria-orientation="vertical"`, `aria-valuemin/max/now`, an accessible label, `tabIndex=0`, pointer capture, and focus-visible styling. CSS grid columns are `<left>% var(--splitter-width) <right>%`, with container-aware minimum widths as a final presentation guard.

Persisting only at gesture completion avoids I/O on every pointermove. An integer percent is reviewable in TOML, independent of pixels/DPI, deterministic in tests, and adequate for a two-pane tool.

### 4. Extend settings v1 additively

Add optional `[ui].pane_split_percent`, default `50`, validated to `25..=75`. Extend `SettingsSnapshot` and `UpdateSettings` with the field, regenerate TypeScript, update the schema snapshot, and trace CLI/config UI consumers. Version remains 1 because old files omit the field and take the default. `.env.example` is unchanged; this is structured user configuration.

The desktop uses the same boot settings query already required for first-frame theme selection, avoiding a second settings source. A persistence failure keeps the live split for the current process but surfaces the typed error; it must not pretend the write landed.

### 5. Refresh narrowly and prove domain state

The two selection commands join the existing cursor/selection-only refresh classifier; `tab.activate` triggers a workspace refetch. Unit tests cover modifier routing and splitter arithmetic without a DOM. Core tests assert names selected and active tab/side, including rescan/sort/filter races. API and CLI tests cover transport/headless use.

Playwright drives trusted row clicks, tab-label clicks, pointer drag, and separator keys in the real webview. Assertions query core state through the e2e bridge where available and reopen against the same settings file to prove persistence; CSS movement alone is not accepted as the domain proof.

## Risks / Trade-offs

- **[Risk] A rescan lands during a range command and aliases entry ids.** → Resolve range ids and epoch atomically using the listing's existing epoch-aware read shape, then adopt that epoch before storing cursor/selection.
- **[Risk] Double-click produces extra single-click commands.** → Keep the shipped cursor-first activation contract; all participating commands are idempotent for the same row except an explicit Ctrl double-click, which is not assigned a second semantic.
- **[Risk] Nested tab actions activate before close.** → Use sibling native buttons and explicit event propagation tests.
- **[Risk] Pointer capture is uneven in the WebKit test bridge.** → Keep pure geometry tests and a keyboard Playwright path as deterministic accessibility/product evidence; pointer drag remains separately exercised.
- **[Risk] Persisting layout expands shared settings contracts.** → Make the field optional/defaulted, update every generated/snapshot/CLI consumer in the same change, and retain settings version 1.
- **[Trade-off] A 25/75 clamp limits extreme layouts.** → It guarantees both panes remain operational; configurable minimums are not justified for V2-b.

## Migration Plan

1. Land optional settings/API fields and core commands with backward-compatible defaults.
2. Regenerate API TypeScript/snapshots and update CLI consumers before enabling desktop controls.
3. Add desktop routing/components and product-loop tests.
4. Old settings files load at 50%; the first completed resize writes the new field.
5. Rollback is safe: the current serde input structs do not deny unknown fields, so older binaries ignore `pane_split_percent`; add a regression test pinning that compatibility before relying on it.

## Open Questions

None. The standing V2-b design selects the semantics above.
