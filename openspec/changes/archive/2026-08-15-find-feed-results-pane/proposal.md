# find-feed-results-pane

## Why

User feedback on the redesigned find dialog: (1) feed-to-listbox only ticked
same-directory hits — invisible and far from Total Commander's "feed results
into the panel" loop; (2) results rows could present hits better; (3) big-tree
searches need live progress; (4) content search was undiscoverable.

## What Changes

- **Feed-to-listbox v2 (ADR-0074):** `find.feed_to_listbox` now puts the
  active tab into a **find-results pane mode** — a flat virtual listing of all
  hits served through the ordinary `Query::ListWindow` path, overlaying the
  tab's real directory session (which stays alive underneath). Cursor movement,
  click-to-set, `chosen_paths`/`cursor_path`, and `nav.enter` resolve against
  the hit table; any navigation exits back to the directory. Selection and
  sort/filter are no-ops over the overlay so the listing beneath is never
  contaminated; a fed tab persists as its real directory.
- **Pane badge:** `PaneChromeSnapshot`/`TabSnapshot` gain `listing_kind`
  (`directory` | `find_results`) and `find_results` (root, pattern, hit
  total). The desktop pane header renders an accent "Find results" chip with
  the query summary so a fed pane is unmistakable.
- **Live progress:** the walk reports the directory it is currently listing;
  `FindResult.current_dir` carries it and the desktop footer shows
  `Searching… N hits · M scanned · /current/dir` (leading-ellipsis, one line).
- **Results polish:** hit rows show the parent path relative to the search
  root and highlight the matched text in the name (substring patterns).
- **Content-search visibility:** dialog hint and content-field placeholder
  name the capability explicitly.

**Not in this change:** selection inside a fed pane (cursor-only v1),
sort/filter of find results, per-tab find sessions, feeding into a specific
(non-active) pane.

## Capabilities

### Modified Capabilities

- `find-files`: feed semantics, `current_dir` progress.
- `desktop-find`: badge, feed flow, results polish, progress footer.
- `selection-model`: the feed-into-selection requirement is removed (feed no
  longer touches the selection).
- `helm-tui`: feed action outcome wording (fed pane shows hits, not a
  same-directory selection).

## Impact

- **API**: `ListingKind`, `FindResultsInfo`, `PaneChromeSnapshot.listing_kind`
  + `find_results`, `TabSnapshot.listing_kind`, `FindResult.current_dir` — all
  serde-defaulted/backward compatible; insta schema snapshot updated
  deliberately (+83/−2 lines).
- **Code**: `crates/helm-core` (tab/find/cursor/navigation/selection/chrome/
  dispatch), `crates/helm-api`, `apps/helm-desktop/frontend` (badge, overlay
  polish, controller), `apps/helm-tui` (feed e2e semantics),
  `apps/helm-cli` (feed e2e).
- **Specs**: `find-files`, `desktop-find`, `selection-model`, `helm-tui`.

## Decision record

ADR-0074 (`docs/adr/0074-find-results-pane-mode.md`) records the architectural
decision: find results overlay a tab as a pane mode (extending ADR-0041's
window-contract precedent) rather than an enum on `Tab.session`. The badge,
progress, and polish work follows the Night Helm Mk II identity (ADR-0072)
without new direction.
