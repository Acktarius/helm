# 0100. Pane redesign densifies the row grid and splits chrome icons from listing icons

- **Status**: Accepted
- **Date**: 2026-09-07
- **Area**: Desktop presentation
- **Related**: ADR-0099; ADR-0072; ADR-0076; `openspec/changes/archive/2026-09-07-workspace-pane-redesign/`; `design/workspace-refresh/VISUAL-CONTRACT.md`

## Context

ADR-0099 normalized compact/default/comfortable rows to 27/33/39px and left
listing icons on the independent 12/14/20px axis, recording that the approved
workspace images draw file icons at roughly twice that `medium` size. After
the pane chrome landed, the user compared the live product to those images and
judged default icons, listing type and row pitch all too large. ADR-0099 had
already assigned icon-scale resolution to this pane change rather than to the
foundation.

## Decision

Compact/default/comfortable rows SHALL be **22/27/33 CSS pixels**. The three
stored density IDs do not change. Listing icons SHALL be **14/16/20px**
(small/medium/large), still independent of density and still clamped inside
the row. Path-strip glyphs SHALL use a separate **14px `--chrome-icon`**, so
the listing icon-size axis cannot inflate breadcrumbs. Listing type on file
rows SHALL use `--text-xs` (13px).

This **amends** ADR-0099's 27/33/39 grid and 12/14/20 icon axis. Palette,
theme IDs, contrast floors, motion budget and 1:1 reference/CSS mapping stay.
The pictured ~29px file icons remain a documented composition limit, not a
match: closing that gap still collapses `medium` and `large` on the 22px
compact row.

Capacity stays in the footer only. The per-pane filter is a magnifier that
expands a field under the path strip. Network location identity lives on the
first breadcrumb. Those are the approved-image composition for this change,
not a second density decision.

## Alternatives considered

- **Keep ADR-0099's 27/33/39 live defaults** — rejected: the user judged them
  too large against the workspace mockup after pane chrome landed.
- **Scale listing icons to the pictured ~29px** — rejected: that rescale still
  collapses the independent icon-size axis inside compact rows, which
  ADR-0099 already declined to authorize.
- **Leave the filter as a permanent field on the breadcrumb line** — rejected:
  the live strip was too tall and stole path space; the magnifier is the
  recorded correction.

## Consequences

### Positive

Pane geometry is falsifiable against `reference-manifest.json`
`mapping.densityCssPx` (22/27/33) and the `--chrome-icon` / `--row-icon`
split. Breadcrumbs no longer grow when the user picks large listing icons.

### Negative

Live rows and icons are denser than the approved rasters (~33px pictured
rows, ~29px icons). That is an enumerated correction, not a failed match.
Readers who only skim the PNG will see the difference until they read
`VISUAL-CONTRACT.md` § "Pane-redesign density correction".

### Neutral

Toolbar, activity strip and fn-bar remain `workspace-shell-redesign`.
Capacity cache hydration is still ADR-0076; this change only moved the
readout and stopped discovery from probing a cold drive cache.

## References

- [ADR-0099](0099-workspace-refresh-amends-the-identity-palette-and-icon-rules.md)
- [ADR-0076](0076-pane-capacity-is-a-cached-location-projection.md)
- [Visual contract](../../design/workspace-refresh/VISUAL-CONTRACT.md)
- Archive: `openspec/changes/archive/2026-09-07-workspace-pane-redesign/`
- Evidence: `design/workspace-refresh/evidence/workspace-pane-redesign/`
