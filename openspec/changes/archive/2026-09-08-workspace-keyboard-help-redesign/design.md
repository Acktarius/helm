## Context

HelpOverlay currently loads a fresh full registry, projects category groups and
searches title/ID/category/bindings. Its dense rows expose technical metadata by
default. The shell already owns Help suppression and pane focus restoration;
Keymap already supports filtering, capture, persistence and conflict reporting.
[SETTINGS-HELP.md](../../../../design/workspace-refresh/SETTINGS-HELP.md) and K01–K12
supply the proposed behavior and composition. Follow the menu change to avoid
simultaneous edits to shared overlay routing.

## Goals / Non-Goals

**Goals:** find/learn any live shortcut, browse fixed categories, recover from
loading failures, inspect IDs on demand and customize an exact command safely.

**Non-Goals:** a second command catalogue, command execution from Help, changes to
bindings/presets/defaults, core category rewrites or replacement of Keymap editing.

## Decisions

1. Extend the pure Help projection rather than using core fuzzy search, which
   does not search all binding fields. Load every command once per open/retry,
   derive presentation categories, filters and counts locally; command lists are
   metadata, not full filesystem listings. Preserve AND-token search and normalize
   chord spacing. No backend search endpoint or dependency is needed.
2. Fixed presentation order: All commands, Files, Navigation, Panes, Selection,
   Tabs & history, Locations, Interface. Map File→Files, Panel→Panes,
   Cursor/Selection→Selection, Tabs/History→Tabs & history, Hotlist→Locations,
   Palette/Ui→Interface; Navigation retains its name. Override `connections.*`
   into Locations first. Preserve registry order within source groups, deduplicate
   by stable ID, and expose unknown categories in fallback groups. Never promote
   the selected category to the top.
3. Search, category and Without shortcuts intersect. Derive each category's
   count after search/unassigned filtering, before restricting to the selected
   category. Empty query/all category/no checkbox returns the complete unique ID
   set. Clear search changes query only; Reset filters clears all restrictions.
4. Use grouped semantic lists with real disclosure buttons, not listbox options
   containing buttons. Each row shows all chords or ordinary No shortcut text.
   Details reveal ID/raw category and a customization action without executing
   that row's command. Do not attach a description unless maintained copy exists.
5. Keep a single shell-owned overlay context: origin, Help filters, optional
   target command ID. Close Help before Settings opens; Keymap targets the ID
   after its registry loads. Back to Keyboard Help waits for existing writes,
   preserves filters, reloads the full registry and focuses the originating
   disclosure if visible, otherwise search. Done from Settings ends the round
   trip and restores origin. No nested modal or intermediate pane focus.
6. Explicit load states distinguish loading/error/empty-registry/no-matches.
   Disable search/categories/customization when no registry is usable. Disabled
   inputs have no focus ring; on initial loading focus Done, then search after
   success only if the user has not moved focus. Retry/Reload retain focus safely;
   stale completions cannot update a newer request or a dismissed dialog.
7. Keep header/footer visible and scroll only results. Below 1000px replace
   sidebar with a labelled category selector; wrap action names and alternative
   chords. Use existing tokens and motion rules in all supported themes.

## Risks / Trade-offs

- Presentation grouping can hide entries → fixture asserting exact registry ID
  set, unknown-category fallback and `connections.*` precedence without duplicates.
- Help-to-Keymap could teach stale bindings → fresh query on return and a real
  override/restore loop asserted through GUI and CLI, never static sample keys.
- Handoff target might disappear → show Command no longer available in Keymap,
  disable command actions and offer Back; never select a different command silently.
- Keyboard suppression can leak during handoff → one owner transitions atomically,
  with regressions for search/capture/Escape and unchanged pane state.
- Mockups are approximate → verify real Daylight/Night, Dark/System, narrow/short
  and 200% text views in existing tooling; no invented shortcut/count authority.

## Migration Plan

No persisted preferences or API schema migration. Implement the pure projection
and tests, then Help presentation/lifecycle, then Keymap entry/return context.
Run the combined real toolbar → Help → Keymap → Help loop after menu completion.
Rollback restores the previous Help presentation without changing saved bindings.
Archive only after every implementation task and product check passes.

## Open Questions

Visual approval of the new references is pending. Existing preset/capture/conflict
and save behavior stays authoritative; implementers must not add a Save flow just
because this handoff exists. Native responsive/contrast measurements remain work.
