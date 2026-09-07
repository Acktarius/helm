# 0099. Workspace refresh amends the identity palette and icon rules

- **Status**: Accepted
- **Date**: 2026-09-06
- **Area**: Platform, desktop, TUI
- **Related**: ADR-0072; ADR-0049; ADR-0050; ADR-0098; `openspec/changes/workspace-visual-foundation/`; `design/workspace-refresh/VISUAL-CONTRACT.md`

## Context

The user approved three workspace images (Daylight, Night, Appearance) on
2026-09-06 and requires an exact visual match, not an inspired-by
reinterpretation. ADR-0072's Night Helm Mk II palette, its "all icons
monochrome Phosphor" rule and its compact 18 / default 22 / comfortable 26 px
row grid no longer describe that approved target.

## Decision

Daylight (`light`) and Night Helm (`night-helm`) token values in `tokens.css`
are **measured** from the approved rasters under `VISUAL-CONTRACT.md`, not
picked, with a tested tolerance of 3/255 sRGB per channel against the sampled
region. New semantic roles carry the approved surfaces that Mk II's role set
had no name for: `--action` / `--action-hover` / `--action-ink` /
`--action-track` (the blue "what an action does" channel — primary fills,
function-key caps, progress — deliberately separate from brass, which stays
"where the keyboard is"); `--accent-edge` (the brass active-pane/tab edge, a
non-text 3:1 indicator, split from the 4.5:1 text `--accent` because one role
cannot hold both floors in Daylight); `--row-divider` (the hairline between
rows, quieter than `--border-subtle`); `--shadow-dialog` (the measured dialog
elevation). Folder colour moves to the icon — `--entry-dir` — and row names
render in `--text-primary`, matching the approved listing.

This **supersedes** ADR-0072's row-icon clause: rows now show themed-file-icons'
native system artwork with the bundled Phosphor-derived fallback (ADR-0096,
ADR-0098), not monochrome-only glyphs. Chrome icons (toolbar, tabs, controls)
**retain** ADR-0072's Phosphor regular set unchanged. Density **supersedes**
ADR-0072's 18/22/26px grid with the user-approved normalization to compact
27 / default 33 / comfortable 39px, resolving measured inconsistent source row
pitches; the three stored density IDs are unchanged, and icon size stays the
independent 12/14/20px axis ADR-0072 and the themed-file-icons work established.

Contrast floors are **retained**, not relaxed. Three Daylight roles needed the
smallest correction that clears their floor, approved by the user in
`VISUAL-CONTRACT.md`: `--accent` and `--accent-hover` darkened for 4.5:1 text
contrast, `--cursor-outline` darkened for the 3:1 indicator floor, and
`--accent-edge` darkened the same way. A further three corrections — Daylight
`--danger`, Night Helm `--danger`, and Night Helm `--action` — needed their own
smallest correction against an already-gated pair. These fell outside the
user's September 6 enumerated set, so they were presented separately with their
measured-vs-shipped ratios and signed off on September 7 (`VISUAL-CONTRACT.md`
§ "User sign-off on the further contrast corrections"); all six are now
enumerated approvals. All values and the contrast math they clear are recorded
as comments beside each role in `tokens.css`.

ADR-0072's explicit/system light theme parity, its theme-cycle order and
shipped default, ADR-0049's `data-theme` attribute-before-first-render rule,
and ADR-0050's "no row motion" gate are retained unchanged. The TUI's
`night-helm` truecolor roles derive from the same finalized desktop tokens by
a checked equivalence (task 3.4): each truecolor role's sRGB must equal the
corresponding `tokens.css` role, converted, so the terminal cannot silently
drift from the desktop identity it names.

## Alternatives considered

- **Keep Mk II and treat the images as inspiration** — rejected: the user
  requires an exact visual match, not a mood board.
- **Re-scale the reference to the existing 18/22/26px grid** — rejected by the
  user's recorded September 6 choice for the measured 27/33/39px grid instead.
- **One brass role for both text and the pane/tab edge** — rejected: Daylight
  cannot hold a single brass value at both the 4.5:1 text floor and the 3:1
  non-text floor at once; a second role (`--accent-edge`) was necessary.

## Consequences

### Positive

Palette and geometry values are now falsifiable against the approved rasters
rather than picked by eye — `refreshTokens.test.ts` and `densityTokens.test.ts`
fail if a value drifts from its measurement or the recorded grid. The
action/accent split gives dependent changes 2–4 a stable vocabulary for "what
an action does" versus "where the keyboard is" instead of overloading brass.
The TUI equivalence check means the terminal identity cannot go stale the next
time desktop tokens move.

### Negative

Six Daylight/Night roles now carry a corrected, not measured, value — a
reader who only skims the raster will see a small mismatch until they read the
recorded contrast math. Composition work in changes 2–4 must adopt the new
roles rather than reusing `--accent` for actions.

### Neutral

This ADR records the foundation's token and identity decision only; pane,
settings and shell composition are owned by the dependent workspace-refresh
changes and are not evaluated here. Regression goldens are recorded only after
the full redesign is accepted, not against this change alone. Host icon-theme
differences for row artwork remain disclosed per ADR-0098, not hidden by this
amendment.

## References

- [ADR-0072](0072-night-helm-mk2-identity-with-phosphor-icons.md)
- [ADR-0049](0049-theme-data-attribute-before-first-render.md)
- [ADR-0050](0050-motion-budget-chrome-never-rows.md)
- [ADR-0098](0098-cache-name-derived-themed-icons-off-listing.md)
- [Change proposal](../../openspec/changes/workspace-visual-foundation/proposal.md)
- [Visual contract](../../design/workspace-refresh/VISUAL-CONTRACT.md)
