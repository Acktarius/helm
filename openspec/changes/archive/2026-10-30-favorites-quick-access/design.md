## Context

See proposal.md for motivation. The original baseline below was recorded September 29, 2026. **October 28 reconciliation:** 8b (`workspace-favorites-navigation`), order 9 (`workspace-tui-redesign`) and F1 (`favorites-as-destinations`) are now archived and synced into main specs. The [source contract inventory](../../../../design/workspace-refresh/evidence/favorites-quick-access/README.md) supersedes the historical “today” descriptions where they differ. It records actual names, ordering, pane entrance, mode bindings, API compatibility and F1 timing. New F2 wire names remain provisional until task 1.2.

**Toolbar today.** `apps/helm-desktop/frontend/src/toolbar/Toolbar.tsx` renders Favorites with the generic `GroupButton` helper: one `<button>` containing the star icon, the word and a `caretDown` glyph with class `toolbar__caret`. It dispatches `hotlist.go`, which the resolver turns into `needsHotlist` and so opens the picker.

`toolbarWidthAdaptation.source.test.ts` rebuilds the toolbar's minimum width from the live CSS and component source:

- It counts `<GroupButton`.
- It expects exactly two `class="toolbar__group-button"` button tags.
- It requires every `caretDown` to carry `toolbar__caret`.

`base.css` hides labels at `max-width: 52rem` and every `.toolbar__caret` at `max-width: 24rem`. The recorded floors are 359px with glyphs and chevrons, and 269px with glyphs alone. `.toolbar__group-button` uses `padding: var(--space-1) var(--space-2)` (4px/8px), `gap: var(--space-1)` (4px) and a 14px `--chrome-icon`.

`foundationCompare.ts` discloses `toolbar:chevron`: the caret is kept because the approved reference draws it, and removing it would change the measured width. VISUAL-CONTRACT.md's September 29 correction swapped only the label; the geometry is unchanged. `Toolbar.keyCapFor(id)` reads `CommandInfo.bindings[0]`, and that list is sorted lexicographically.

**Keymap today.** The data model already supports arguments per binding. `default.toml` binds `Alt+F1` and `Alt+F2` to `panel.drive_menu` with `args = { pane = … }`. `resolve::Binding { command, args: Value }` carries arguments through resolution. The user `keymap.toml` goes through the same loader, which treats `args` as opaque: it checks the command ID, not the argument shape.

What is missing is the write path and the display:

- `Command::RebindKey { chord, command }` has no arguments. `dispatch.rs` writes `args: Null` and refuses commands whose arguments cannot deserialize from `null`.
- The Settings `KeymapSection` and `helm-cli keymap set <chord> <command>` both use `RebindKey`, so neither can create an argument-bearing binding.
- `CommandInfo.bindings: Vec<String>` lists chords without arguments, so Help and Settings cannot tell `Alt+F1` from `Alt+F2`, or one favorite chord from another.
- The desktop resolver's `requiresHotlistPicker(id)` returns true for any `hotlist.go`, whatever its arguments. A favorite chord would therefore open the picker.
- The terminal variant binds `F2` to `queue.panel_open`. Because `keymap.toml` is shared, a user binding can displace a terminal-only command that a desktop-only check would miss.

**Path bar today.** `FilePanel.tsx` `panel__chrome` contains, in order, the drive menu, the find badge, the breadcrumb `nav` and the filter toggle. A `file-pane` container query adapts it at 30rem. 8b adds the per-pane star-and-chevron entrance here and requires that it always opens the list.

**8b provides:**
- stable favorite IDs, one-level groups with their own order, unique quick-key slots 1–9, and Alt+1…9 scoped to the picker;
- the core folder query (favorites, 200 session recents, open tabs), typed-target dedupe, activation by captured pane/tab and mode, and pick-only resolution;
- the manager, and `navigation.record_recent_folders`.

**Order 9 provides** the TUI picker, menus and Keyboard Help presentation.

## Goals / Non-Goals

**Goals:**
- One-click and one-key access with no change to the approved rest-state toolbar.
- One core-owned quick-menu model shared by desktop, TUI and CLI.
- Saved state visible in each pane without weakening 8b's "star always opens the list" rule.
- Per-favorite shortcuts as ordinary keymap data, validated, audited, listed and reversible.

**Non-Goals:**
- Changing the picker, 8b's store schema, the quick-key domain or Ctrl+D.
- Letter accelerators.
- Default chords.
- Destination modes inside bindings.
- F5 ranking.
- Converting Locations or any other toolbar group into a split button.

## Decisions

### 1. Split the existing button without changing its rest-state pixels

The Favorites `GroupButton` becomes a split component: a `role="group"` named "Favorites" that holds two native buttons. The padding is split so the total geometry is unchanged:

- **Body:** left padding 8px, star, 4px gap, word, then 2px right padding.
- **Chevron:** 2px left padding, caret, 8px right padding.

The 4px gap between the word and the caret becomes 2+2. At the labelled stage both halves together measure exactly the old button's width. With labels hidden they measure 48px, which is 8+14+2 plus 2+14+8.

At rest nothing else changes: there is no divider and the glyphs and color are the same. Hover, focus-visible and `aria-expanded="true"` highlight only the half they apply to, with inner corners squared. That per-half highlight is the only new visual, and it appears only on interaction.

The chevron is now a control, not decoration. So it drops `toolbar__caret` and takes a modifier class that the 24rem rule does not hide. The narrowest-stage floor becomes 269 + 18 = 287px, well under the 384px breakpoint. The chevron's 24px-wide half on the 32px toolbar band meets the 24×24 CSS px minimum target size.

The width model test gains a split-button term. It asserts that the split halves' paddings sum to the `GroupButton` formula at each stage, and it updates the labelled-button tag count from two to three plus the Settings button. The `toolbar:chevron` note in `foundationCompare.ts` is updated to say that Favorites' caret now opens the quick menu with the same geometry.

The body keeps `toolbar-hotlist-go`. The chevron gets `toolbar-hotlist-quick-menu`.

**Keyboard.** The body and the chevron are separate Tab stops, in that order.

- The body handles Enter and Space and opens the picker.
- The chevron handles Enter, Space and ArrowDown, which open the menu on its first item, and ArrowUp, which opens it on its last item. It claims these keys so they never reach `routeKeyDown`.

**Alternatives considered:**
- Keep one button and open the menu with Alt+ArrowDown. Rejected: pointer users could not reach the menu, and Alt+Down is already used for history.
- Add a separate "Favorites menu" button. Rejected: it changes the approved composition and every width floor.
- Have the body open the quick menu. Rejected: it would change shipped behavior, the `toolbar-active-context` product test and 8b's retargeting.

### 2. The quick menu is a core view of 8b's folder query

Core computes the quick menu for an explicit captured pane/tab. It reuses 8b's typed-target equality and direct favorite-ID/typed-target activation and pick-only resolution, and reads only in-memory store, recent and tab state. Its grouped projection has its own duplicate winner; it does not pretend that winner is a Browse search-result identity.

**Reconciled shared seam (October 28).** The shipped `FolderSearchWindow` picker uses global saved record order and source/group badges, rather than typed group sections. F1 already consumes 50-row `HotlistWindow` pages in global saved record order, with inline cached transfer destinations. Share a narrow core favorite-record projection (stable identity, group metadata, saved ordinal, typed target, display and current cached availability), then retain separate adapters: existing picker/search order; F1's paged saved destinations; and F2's grouped 12-favorite navigation view with recent/suggested rows. Never replace F1 pages with F2's cap or add per-row bridge queries. Preserve F1's captured source, 600 ms continuous-hover spring, private first-page preparation without early publication, stable-ID re-resolution and confirmed non-deleting handshake. The inventory identifies duplicate-target count semantics and valid omitted-target routing shapes for task 1.2 to freeze; shared helper/API names are provisional.

**Order:**
1. Ungrouped favorites, with no header.
2. Groups in saved group order, each with its records in saved record order.
3. Recent.
4. Suggested.
5. More….

The favorites cap of **12** applies to that flattened favorite sequence. Recent holds at most **5** entries, excludes displayed favorites and the captured tab's current folder, and is absent when recording is disabled. Suggested holds at most **5** rows and is empty until F5 supplies a source. F2 defines only its position, bound and dedupe priority: favorites, then recent, then suggested.

**Frozen in task 1.2.** Grouping precedes typed-target dedupe, which precedes the cap; the first record in that sequence supplies its ID/name/group/slot. The view's `favorites_total`, `favorites_shown` and `favorites_omitted` count unique destinations in this projection, so More reports actual omitted rows. Raw stored-record count remains the existing `HotlistWindow.total`. All raw slot assignments survive independently of dedupe/cap. Existing Browse global-first winners and F1 raw global 50-record pages are unchanged. Exact typed shapes, discriminating duplicate example and reviewed proposed snapshot differences are in [the contract freeze](../../../../design/workspace-refresh/evidence/favorites-quick-access/contract-freeze.md).

Suggested comes after Recent so that F5's arrival never moves rows users have already learned.

**Size.** The result is bounded at 22 item rows, plus headers limited to the number of displayed group sections and the More entry. With 28px rows and 24px headers, the pre-F5 worst case with three group headers is about 17×28 + 4×24 + 28 ≈ 600px. That fits a 1024×768 window below the 32px toolbar without scrolling. Larger cases scroll inside the menu.

**Why 12.** It is enough for a typical set of daily folders and keeps the menu within 768px. Larger collections belong to search, reached through More….

**Alternative considered:** compose the menu in each frontend from paged `Query::Hotlist` plus recents. Rejected under P1 and P2: it duplicates the dedupe, section and cap rules in the desktop and the TUI, and helm-cli could not prove it.

### 3. Mnemonics are slot digits only; letters do type-ahead

The view returns the complete slot map, at most nine entries, alongside the rows. In the menu, bare digits 1–9 activate the slot's favorite even when it lies beyond the cap. That matches 8b's rule that a quick key names a fixed ID and never a position.

Other printable characters use standard menu type-ahead: they move focus to the next label starting with that character and never activate. Digits are excluded from type-ahead, so a label such as "2026 reports" is reached with the arrow keys.

**Alternatives considered:**
- TC-style stored `&` letter accelerators. Rejected: they need a new field in the v2 store plus a conflict domain, which would reopen 8b.
- Letters derived automatically from labels. Rejected: they shift whenever entries or labels change, breaking the muscle-memory promise.

### 4. The menu command, capture and activation reuse 8b

`hotlist.quick_menu` is registered with no default chord in any layer, so the default keymap snapshot does not change. Ctrl+D stays the picker (8b).

The desktop chevron captures the active pane at invocation. When the command runs from the palette or a user binding, the menu anchors under the active pane's header. Favorite rows and all slots activate by current cached favorite ID; Recent rows activate by their observed typed target, always with the original `FolderOpenContext`. `store_revision` describes the view and is not an activation precondition. Removed IDs return typed not-found; closed/replaced captured tabs or route-generation changes return typed stale-target. New-tab and other-pane hints consume the existing composition-specific `FolderPickerBindings` metadata; F2 adds no mode-rebinding feature. F1's Copy/Move actions remain separately rebindable. More… opens the picker for the same capture, with the All filter and an empty query.

The menu is a snapshot taken at open and does not re-render under the pointer. Activating a result whose favorite has disappeared returns 8b's typed not-found or stale-target error, which is shown inline. While the menu is open, the overlay suppression state includes it, so no workspace chord executes. Geometry and dismissal reuse the file context-menu conventions: viewport clamp, outside press, Escape, and focus return.

**Alternative considered:** a default chord such as Alt+Shift+D. Rejected: it would be a TC deviation with no demonstrated need (P3), and users can bind the command themselves.

### 5. The saved-folder indicator is presentation of 8b's entrance, not a new control

Core keeps an index from typed target to favorite IDs, in saved order, rebuilt once per store revision. That is O(n) over at most 10,000 records. Each pane-chrome observation then does an O(1) lookup, with no I/O, no canonicalization and no display-text comparison.

Remote panes match only when the route carries a durable saved-connection ID plus a provider-relative path. Virtual routes and find results never match. A failed store reports unavailable, never "not saved".

The desktop renders this state inside 8b's star entrance. The rules that reconcile it with 8b's "always opens the list" requirement:

1. Click, Enter and Space always open the picker for that pane, and never save, remove, edit or toggle.
2. The picker keeps 8b's normal first-eligible-result selection and its own "Current folder saved · Edit" line. F2 adds no preselection.
3. No focus stop is added, and the Tab order is unchanged.
4. Only the content changes: an outline star when the folder is unsaved, and a filled star plus the label, truncated at 12rem, when it is saved. The label hides below the 30rem pane container threshold.
5. The accessible name keeps "Favorites for left pane" or "Favorites for right pane" and appends the state. The tooltip lists the full label, the group, up to 3 further matching labels and a count of any others.
6. The entrance updates on navigation and store revision, with no animation.

**Alternatives considered:**
- A separate passive chip. Rejected: it would be a dead click target and would put two stars side by side.
- A clickable chip that opens Edit. Rejected: it adds exactly the state-dependent action 8b forbids.
- Preselecting the saved favorite in the picker. Rejected: it changes 8b's selection rule, and Enter would then be a no-op.

### 6. Per-favorite bindings: minimal extension of the existing keymap write path

The TOML model does not change. A binding looks like this:

```toml
[[binding]]
chord = "Alt+Shift+H"
command = "hotlist.go"
args = { id = "<stable favorite id from hotlist.toml>" }
```

What changes:

- **`RebindKey` gains `args: Option<Value>`.** It is serde-defaulted, so existing clients are unaffected. With `None`, the current null-only path applies unchanged.
- **Catalog metadata marks binding-safe argument shapes.** The only one is `hotlist.go` with exactly `{ id }`. `name`, paths, modes, and pane or tab IDs are refused, because a binding must survive renames, and captured tab IDs are not durable.
- **Rebind-time validation** checks that the ID exists in the loaded store. It refuses an unavailable store, and it refuses chords that lack Ctrl, Alt or Meta unless they are function keys. This keeps typing, type-ahead and core navigation keys intact.
- **The loader keeps `args` opaque.** Keymap composition must not depend on the hotlist store loading. A hand-edited argument-bearing binding that is not binding-safe still loads, is flagged "unsupported arguments" in listings, and is validated by the command's own schema at dispatch.
- **Picker routing becomes argument-aware.** The registered `HotlistGoCommandArgs` contract accepts null or the existing `HotlistGoArgs` object. Desktop/TUI validate the entire raw argument value before routing only legitimate omitted-target requests (including `{}`) to the picker; malformed types/unknown fields never become pickers because an ID/name is absent. Ordinary name/context/mode command uses remain valid; persistent binding-safe arguments remain exactly `{id}`. The per-favorite target pane is the active pane's active tab, resolved once at dispatch, using 8b's omitted-capture semantics.

**Alternatives considered:**
- Auto-binding quick-key slots globally, such as Ctrl+Alt+1…9. Rejected: that is a global chord reservation.
- Storing shortcuts in `hotlist.toml`. Rejected: it creates a second source of key truth that layering, reset, unbind, Help and the terminal variant would not see.
- Synthetic per-favorite command IDs such as `hotlist.go.<id>`. Rejected: the registry would become data-dependent, destabilizing catalog snapshots and Help's unique-ID contract.

### 7. Missing favorites keep their chord and fail truthfully

The favorites store and `keymap.toml` stay independent. Removing a favorite never edits `keymap.toml`, so a cross-store transaction is never needed and Undo, which restores the same ID, reconnects the chord for free.

A binding whose ID is absent keeps its chord, so a lower layer is never silently revived. Pressing it returns a typed favorite-not-found error that names the chord, shown in the existing pane failure notice with an Open Favorites action. It does not navigate and does not open the picker.

Listings mark each binding as missing, needs-repair (8b's repair flow runs on press) or unavailable (store failed). The manager's removal feedback names the affected chords.

**Alternatives considered:**
- Deleting bindings automatically on removal. Rejected: Undo could not restore them, it needs two-store atomicity, and it would make surprising edits to user config.
- Falling through to a lower layer. Rejected: the chord would silently change meaning.

### 8. The conflict audit is a read-only preview over both compositions

A new preview query takes a chord and a proposed binding and returns:

- what the chord reaches in the desktop composition (default → preset → user);
- what it reaches in the terminal composition (default → preset → terminal → user);
- a shorter bound prefix, if any, that would make the chord unreachable (existing refusal);
- overlap with picker-scoped Alt+1…9 when the slot belongs to another favorite;
- a warning when the chord appears in a documented per-host table of OS-intercepted chords. Examples are Alt+F4, Alt+Tab and Ctrl+Alt+Del on Windows, and Cmd+Q, Cmd+Tab and Cmd+Space on macOS. The Linux table is limited to what the desktop environment documents.

GUI frontends require confirmation when the preview is non-empty. `RebindKey` carries no UI-confirmation token; normal typed argument/chord/prefix/store/ID validation still applies. It reports displacement with arguments and targets in the active composition. helm-cli gains `keymap preview`, while `keymap set` keeps its scripting behavior. Slot-overlap preview uses each composition's live picker metadata (desktop Alt+digit, terminal Ctrl+digit), including hidden or duplicate assigned IDs. The typed host input is advisory and reserves no chord family.

No chord family is reserved.

### 9. Listings gain per-chord details; the key hint uses argument-free chords

`CommandInfo` keeps every chord in `bindings: Vec<String>` and adds `binding_details: Vec<CommandBindingDetail>`, where `target` is the resolved favorite name and ID, missing, needs-repair, unavailable or unsupported user arguments. It is computed by core from the composed keymap and the in-memory favorites cache. Runtime chords live in `HotlistEntry.bindings`, `FolderSearchRow.bindings` and quick-menu rows, never in persisted `FavoriteRecord`. Picker hints use only null-argument details; a legitimate hand-edited `{}` invocation can open the picker without being advertised as parameter-free.

Shortcut hints for opening the picker take the first argument-free chord, which fixes the `bindings[0]` lexicographic bug.

Presentation:
- **Help:** keeps one row per command. The first 8 favorite chords appear inline, the rest under Details, and search matches favorite labels.
- **Settings Keymap:** lists and removes favorite chords, and re-captures a chord for the same ID. New favorite shortcuts are created from the manager, which knows which favorite is meant.
- **helm-cli:** `keymap list` and `commands list` print the arguments and target columns.

**Alternative considered:** dropping argument-bearing chords from `bindings`. Rejected: it breaks the "every chord" contract and hides `Alt+F1` and `Alt+F2` today.

### 10. The TUI gets the same model, consistent with order 9

Order 9 owns the terminal picker, menus and help. F2 adds three consumers to them:

- the quick menu opened by `hotlist.quick_menu` from Ctrl+P or a user binding, with no default chord, anchored at the active pane header, built from the same core view and using order 9's menu conventions;
- the saved-folder marker in the pane header, with the label hidden before path text when narrow;
- favorite chords, with targets and terminal-displacement state, in terminal Keyboard Help.

Per-favorite chords work in the TUI because both frontends compose the same `keymap.toml`.

**Alternatives considered:**
- No TUI menu. Rejected: the command would do nothing in a frontend, which breaks parity, and P2 requires every capability to be drivable.
- A default TUI chord. Rejected under P3.

### 11. Additive wire, deliberate snapshots

The wire changes are:
- a new quick-menu query;
- a new binding-preview query;
- an optional `args` field on `RebindKey`;
- an optional `binding_chord` on `Execute` for the actual resolved sequence, preserving typed error kind/ID while core attributes the chord; ordinary old Execute requests omit it;
- additive fields on `CommandInfo`, `KeymapRebound` and the pane-chrome observation;
- a new command ID in the catalog.

Schema and insta snapshots, generated TypeScript, CLI grammar and exhaustive TUI matches are updated together under the repository's existing v2 API narrative. Task 1.2 freezes `Query::FolderQuickMenu`, `Query::BindingPreview`, `CommandInfo.binding_args_schema`, `CommandInfo.binding_details`, `PaneChromeSnapshot.saved_folder` and the related exact shapes in [contract-freeze.md](../../../../design/workspace-refresh/evidence/favorites-quick-access/contract-freeze.md). Its proposed snapshots are documentation expectations, not generated or implemented output. One-shot CLI listing/preview/rebind must load a standalone favorite cache once and use shared core binding logic without opening provider listings merely to validate an ID. Source currently lacks Meta chord grammar/transcription; satisfying the approved Meta guard requires an explicit additive implementation, with existing non-Meta strings/defaults preserved.

## Risks / Trade-offs

- [Split is invisible at rest] → Per-half hover and focus states, a distinct tooltip and accessible name for the chevron, Help and user-guide text, and captured interaction-state evidence for user review.
- [Hover state is not in the approved reference] → Record it in VISUAL-CONTRACT.md as an interaction state of the September 29 correction. The rest-state comparison stays binding.
- [Extra Tab stop changes toolbar focus order] → Update `shellFocusOrder.source.test.ts` deliberately: body, then chevron.
- [Filled star read as a toggle, as in browsers] → The action is invariant and tested, the tooltip says "opens Favorites", and the picker immediately shows "Current folder saved · Edit".
- [Shared `keymap.toml` breaks a terminal-only binding] → The dual-composition preview, plus terminal help marking displaced or undeliverable chords.
- [Dangling bindings accumulate after removals or imports] → Missing state in every listing, a one-click Remove shortcut, and F9 imports never carrying bindings.
- [Hand-edited unsupported arguments] → Flagged in listings, validated at dispatch with a typed error, and never silently rerouted to the picker.
- [F1's shipped spring-open drop menu shares favorite projection] → Use the reconciled common core projection with distinct F1 paged-50 and F2 capped-12 navigation adapters (task 1.1 inventory); retain F1 source/timing/confirmation contracts. F2 keeps group headers non-actionable, leaving room for F3 group actions.
- [Index memory] → At most 10,000 records; the index is rebuilt only on store revision and never on search or pane query.

## Migration Plan

1. Land after 8b and order 9 sync, and reconcile names. There is no store migration: `hotlist.toml` is unchanged. The keymap document keeps its format and opaque optional `args`, while the chord grammar gains Meta support. Existing non-Meta chords and defaults keep their canonical strings.
2. Deliver the core view, index, binding validation, preview and listing with CLI proof. Then deliver the desktop split button, menu, entrance state, Help, Settings and manager. Then the TUI consumers.
3. **Rollback.** Before downgrading, use this build's `helm-cli keymap reset --chord <chord>` to remove each favorite shortcut, especially Meta sequences, and any override naming the new `hotlist.quick_menu` command. Older loaders accept opaque arguments on chords they already parse, but this does not guarantee favorite dispatch: the measured predecessor desktop opens its picker for targeted `hotlist.go`, and other entry points may refuse the arguments. Older parsers reject Meta sequences, and older catalogs reject the new command ID; either may make the complete user layer unavailable. Their CLI cannot reliably reset an entry its loader or chord parser rejects. If already downgraded, return to this build to reset those entries, or back up and edit the overrides file before reopening the older build. The toolbar reverts to a single button; the favorite store needs no rollback.

## Open Questions

- The exact OS-intercepted chord tables for each desktop host (WebView2 on Windows, WKWebView on macOS, WebKitGTK on Linux) are confirmed during the native audit in task 5.4. They affect only warning text, not refusals.

## Verification

- **Core:** tests for the section and cap order, dedupe priority, slot-map completeness beyond the cap, current-folder exclusion, the disabled-recents and failed-store states, zero provider calls, the saved-target index across revisions and case-sensitive providers, the binding-safe policy, rebind validation and chord guardrails, missing and unavailable targets, preview over both compositions, and details in `Query::Commands`.
- **helm-cli product loops:**
  - query the quick menu and pane chrome after navigation;
  - `keymap set --args`, then list, preview, remove the favorite, list again, Undo the removal and press the chord in a workspace session, asserting the destination listing;
  - reset the chord.
- **Desktop source/unit tests:**
  - the width model, including the 287px floor;
  - split-button tag and class structure;
  - resolver routing that depends on arguments;
  - key-hint selection with a lexicographically earlier favorite chord.
- **Native acceptance:** chevron by mouse and by keyboard; digits, type-ahead and More…; entrance state and the invariant action; Help and Settings rows; the manager shortcut with its displacement confirmation. Visual captures cover rest-state toolbar equality and the hover, narrow and enlarged states.
- **TUI:** PTY and cell snapshots for the menu, the header marker and help.
- **Latency:** warm quick-menu open is measured against the proposed 100 ms p95 and the view update against 50 ms, with 1,000 favorites on recorded hardware. These are targets, not gates.
