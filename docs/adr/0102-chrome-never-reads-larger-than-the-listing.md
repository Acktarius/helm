# 0102. Chrome never reads larger than the listing it describes

- **Status**: Accepted
- **Date**: 2026-09-08
- **Area**: Desktop presentation
- **Related**: ADR-0099; ADR-0100; `openspec/changes/archive/2026-09-08-workspace-shell-redesign/`; `design/workspace-refresh/VISUAL-CONTRACT.md`

## Context

ADR-0099 added `--text-chrome` at 16px because the approved images draw chrome
— tabs, column headers, shortcut bar, activity strip — a step **above** the
listing. Measured against the shipped product, the result was inverted: file
names read at 13px (`--text-xs`), the smallest text in the application, while
the pane footer read at 15px (`--text-base`), the largest. A status line
outweighed the filenames it counted.

The reference fits both the row name and the footer at 15px, so the inversion
came from the listing shipping two steps below its fitted size, not from the
footer being wrong. The user reviewed it on the live product and chose to
resolve downward rather than enlarge the listing.

## Decision

No surface that describes or acts on the listing SHALL read larger than the
listing. `--text-chrome` drops from 16px to **14px** — no longer a distinct
step, an alias of `--text-sm` kept as a named role — and the pane footer, the
listing column header and the toolbar labels drop to the listing's own 13px.
Chrome therefore reads at or **below** the content it frames, inverting what the
reference draws.

Band heights come down with the type: tab strip 36→32px, idle activity strip
33→25px, pane footer 36→26px, toolbar band 58→32px. Chrome glyphs SHALL use
`--chrome-icon`, never `--row-icon`: sizing shell glyphs from the listing's icon
axis let an icon-size preference move a shell band.

This is a **user decision, not a measurement**, so the four chrome samples and
the pane-footer sample leave `refreshPresentation.test.ts`'s fitted table rather
than being restated at a size that does not reproduce their measured ink. What
replaces them is the relationship above, asserted as a test.

## Alternatives considered

- **Raise the listing to its fitted 15px** — reference-faithful and fixes the
  inversion, but enlarges the product; the user asked for smaller twice.
- **Split the chrome into two steps**, shrinking only the tabs and shortcut bar
  — rejected: two sizes across one band of chrome reads as a mistake.
- **Set `--text-chrome` to 14px and keep it in the ordering assertion** —
  impossible: it collides with `--text-sm` and inverts against `--text-base`.
- **Chosen** — one shared step at 14px, the roles that describe the listing at
  13px, and the ordering assertion relaxed only for the aliased step.

## Consequences

### Positive
- The content a file manager exists to show is the most readable text in it.
- Roughly 23px of vertical chrome returned to the listing below the panes.
- An icon-size preference can no longer resize shell chrome.

### Negative
- Departs from the approved reference on every chrome region; each is an
  enumerated correction the comparison must cite, not drift.
- `--text-chrome` carries no distinct value now, so a future reader may wonder
  why the role exists. It is kept so the five chrome selectors can move together
  again.

### Neutral
- The listing keeps 13px and the 27px default row pitch from ADR-0100.
- The tab strip, shortcut bar and activity strip stay on the 14px step; only
  the roles that *describe* the listing went to 13px.

## References

- Archive: `openspec/changes/archive/2026-09-08-workspace-shell-redesign/`
- Contract: `design/workspace-refresh/VISUAL-CONTRACT.md`, "User type-size
  correction" and "User type-hierarchy correction", both 2026-09-08
- Guards: `src/styles/refreshPresentation.test.ts` (the relationship
  assertion), `src/shellBandCorrections.test.ts` (band corrections match the
  contract)
- Evidence: `design/workspace-refresh/evidence/workspace-shell-redesign/`
