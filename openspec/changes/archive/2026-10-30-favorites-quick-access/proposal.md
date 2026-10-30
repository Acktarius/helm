## Why

After 8b, every route to a saved folder goes through the full Favorites & folders picker. Users who return to the same few folders all day need faster ways in: one click from the toolbar, a glance at the path bar showing whether the current folder is already saved, and a key of their own for a favorite. Decisions 1–6 (FAVORITES.md, September 29) and the follow-on roadmap assign these three to F2.

## What Changes

- The toolbar **Favorites** control becomes a split button. The body keeps its current behavior: `hotlist.go` opens the full picker for the active pane, with the same test ID. The chevron opens a compact **quick menu**. At rest the control looks exactly as it does today: same glyphs, same measured width, no divider. The chevron gets real menu-button semantics and, unlike the decorative chevrons, stays visible at every width stage.
- Core provides the quick-menu model as a new view of 8b's folder query, so the desktop, TUI and helm-cli read the same data:
  - favorites in saved order, shown in one-level group sections, capped at **12** favorite rows;
  - a final **More…** item that opens the picker and states how many favorites are not shown;
  - up to **5** session recents that are not already listed;
  - a reserved **Suggested** section, at most 5 rows, filled only once F5 `folder-suggestions` exists.
- Quick-menu mnemonics are the digits of 8b's quick-key slots (1–9), and a digit reaches its favorite even when that favorite is outside the capped rows. Letters are **not** assigned as mnemonics. They only do standard menu type-ahead, which moves focus and never activates.
- A new discoverable command, `hotlist.quick_menu`, has no default binding. The desktop chevron, the command palette, the TUI and user key bindings all open the menu through it.
- Each pane's chrome shows a **saved-folder indicator** when the current folder is a favorite: a filled star and the favorite's label, shown inside 8b's per-pane star entrance. The entrance's action does not change: it always opens the list and never saves, removes or edits. Core computes the indicator from an in-memory target index, with no I/O, and exposes it in pane chrome observations.
- **Per-favorite key bindings** are keymap data: `hotlist.go` with a stable favorite ID argument. `RebindKey` gains optional arguments, accepted only for commands marked binding-safe (initially `hotlist.go` with exactly `{ id }`). No chords are shipped or reserved.
  - A binding whose favorite has been removed or is unknown keeps its chord, fails with a typed error when pressed, and is flagged in listings. Favorite Undo reconnects it.
  - Keyboard Help, the Settings keymap editor, `helm-cli keymap list` and the TUI show which favorite each chord opens.
  - Before a chord is committed, a conflict audit reports what the chord would displace in the desktop and terminal keymaps, and any overlap with picker-scoped Alt+1…9.
- Two latent bugs are fixed first, each with a regression test. Today the desktop resolver opens the picker for every `hotlist.go` binding, even one that carries an ID. And the toolbar reads its key hint from the first chord in lexicographic order, so a chord such as `Alt+Shift+1` would replace `Ctrl+D` as the Favorites hint.
- There is no **BREAKING** change. Wire additions are optional fields or new variants under the repository's API versioning. `RebindKey` without `args` behaves as it does today.

## Capabilities

### New Capabilities

None. Every concern extends a capability that exists today or that 8b introduces.

### Modified Capabilities

- `folder-navigation` (introduced by 8b; this change only adds requirements): the bounded quick-menu view, section and dedupe order, the digit-slot map, the Suggested slot, and the saved-target lookup for the current folder.
- `command-registry`: `hotlist.quick_menu`; binding-safe argument metadata for `hotlist.go`; picker entrance hints that ignore argument-bearing chords.
- `keymap-customization`: rebinding with validated arguments, behavior for missing or unknown favorites, a conflict audit across desktop and terminal compositions, and headless listing of arguments.
- `frontend-api`: the quick-menu observation, the pane-chrome saved-favorite field, `RebindKey.args`, and additive per-binding argument/target details in `Query::Commands` and `KeymapRebound`.
- `desktop-shell`: the Favorites split button, including rest-state visual contract, width stages, menu-button semantics and test IDs.
- `desktop-overlays`: the quick-menu surface and the favorite shortcut field in 8b's manager.
- `desktop-discoverability`: the saved-folder indicator in the path bar, and Keyboard Help rows for per-favorite bindings.
- `desktop-config-ui`: Keymap section rows for argument-bearing bindings, with their removal and missing-target states.
- `helm-tui`: the quick menu from the shared model, the pane-header indicator, and per-favorite bindings in terminal help. All of it builds on order 9's picker and help presentation.

## Impact

- **Crates:** `helm-core` (folder query quick-menu view, target index, keymap argument validation, binding details, catalog) and `helm-api` (additive wire types, schema/version narrative).
- **Apps:**
  - `helm-cli`: workspace `query favorites-quick-menu`, `keymap set --args`, and argument/target columns in `keymap list` and `commands list`.
  - `helm-desktop` frontend: `Toolbar.tsx` split button, the quick-menu overlay, `keys/resolver.ts` and `overlays/hotlist.ts` args-aware picker routing, pane chrome, `HelpOverlay`, `KeymapSection`, the 8b manager, and base.css width stages.
  - `helm-tui`: quick menu, header indicator, help.
- **Tests and snapshots:** `toolbarWidthAdaptation.source.test.ts`, `foundationCompare.ts` (`toolbar:chevron` note), API schema/insta snapshots, generated TS, catalog snapshot. The default keymap snapshot does not change, because no default chord is added.
- **Docs and config:** user-guide, running-helm, tc-migration (hotlist menu ↔ quick menu), keymap documentation with a `keymap.toml` favorite-binding example, and VISUAL-CONTRACT.md (split-button interaction note).
- **Dependencies:** implementation starts after `workspace-favorites-navigation` (8b) and `workspace-tui-redesign` (order 9) complete and sync. There is no extra dependency. The Suggested section is filled only when F5 `folder-suggestions` lands. This change adds no new crate or package dependency.
- Planning product e2e: `notApplicable` (planning artifacts only). Implementation pending.

## Non-goals

- Changing Ctrl+D, the picker's layout or initial selection, or 8b's quick-key slot domain.
- Letter mnemonics, or saving from the quick menu. Add current stays in the picker and the manager.
- Per-favorite bindings that carry destination modes, pane or tab IDs, names or paths.
- Default or reserved per-favorite chords, and global OS hotkeys.
- F5 ranking, F3 group-as-tabs actions, F1 drop behavior on the button, a permanent favorites strip, and cross-device sync.

## Decision record

This change is recorded as [ADR-0125](../../../../docs/adr/0125-key-bindings-carry-validated-favorite-arguments.md). The quick menu and saved-folder state stay within [ADR-0120](../../../../docs/adr/0120-core-owns-bounded-folder-navigation-and-captured-intents.md).
