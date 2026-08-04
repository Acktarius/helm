## Context

MVP-PLAN 2B-ii still lists Alt+F1/F2 locations/drive menu UI as deferred.
Core already owns Locations + `locations.list` / `locations.open` (ADR-0032);
desktop overlays for palette/hotlist/history shipped (ADR-0051/0052) with
`panel.drive_menu` intentionally left unwired. `locations.list`'s command
handler discards the `Vec`; helm-cli uses `Workspace::list_locations` for
`query locations`. Desktop has no `Query::Locations` yet.

## Goals / Non-Goals

**Goals:**

- Alt+F1/F2 opens a locations overlay for the bound pane and picking an entry
  navigates via `locations.open`.
- `panel.drive_menu` succeeds as a UI entry-point no-op (ADR-0051).
- Bounded wire query for locations so the shell does not invent a second list.

**Non-Goals:**

- Saved-connection / discovery chrome in the menu.
- TUI locations menu.
- Changing Location identity / OS probe semantics.

## Decisions

1. **No-op `panel.drive_menu`** — attach `PaneArgs` handler returning `Ok(())`
   with no mutation. Rejected: keep fail-closed (forces chord-only UI path);
   make handler return the location list (duplicates Query and breaks discard
   convention).
2. **`Query::Locations`** — add wire `LocationInfo` { id, label, kind, root }
   and `Query`/`QueryResult` variants; dispatch via existing
   `Workspace::list_locations`. Optional later: refresh flag on query — MVP
   can refresh via `locations.list` then query, or a `refresh: bool` on the
   query if cheap. Prefer query-with-optional-refresh to avoid a two-round-trip
   open path. Rejected: frontend-only probe (breaks P2 / ADR-0017).
3. **Pane carry** — extend `FeedOutcome` `executed` to include `pane` when
   args contain `pane` (or pass through args). Overlay stores target pane;
   `locations.open` uses it. Palette confirm without pane → `active_side`.
4. **Overlay chrome** — clone History/Hotlist `<dialog>` pattern; extend
   `shellOverlayForCommand` and `shouldSuppressChords`.
5. **Fail-closed guard** — move CLI `CommandNotWired` integration assertion
   off `panel.drive_menu` onto a still-unwired id (or a dedicated test
   command) so the class of bug stays covered.
6. **ADR-0051 update** — document that `panel.drive_menu` is now in the
   entry-point no-op set.

## Risks / Trade-offs

- [Risk] Exhaustive `Query` matches break → Mitigation: snapshot + regenerate
  TS in same change; note **BREAKING** in proposal.
- [Risk] Headless `exec panel.drive_menu` reports success with no UI →
  Mitigation: document as UI entry-point (same as palette).
- [Risk] Wrong pane if args dropped → Mitigation: unit tests for Alt+F1/F2
  arg carry; product loop asserts left vs right path.
- [Trade-off] Query refresh vs always-stale list → optional refresh on open
  (call `list_locations(true)` behind query) keeps one round trip.

## Migration Plan

No data migration. Land API + core noop first, then desktop overlay, then
retire fail-closed tests and update docs. Rollback = revert change.

## Open Questions

None — Option B locked in brainstorm.
