## MODIFIED Requirements

### Requirement: Night Helm signature theme

`tokens.css` SHALL ship the `night-helm` theme at its Mk II values (ADR-0072,
`design/identity/DECISION.md`): deep navy surfaces with a brass accent per the
winning candidate in `design/identity/candidates.mjs`. The `light` theme SHALL
be re-picked as the identity's "day watch" companion — navy-tinted paper
surfaces with the brass accent deepened for light backgrounds — declared
identically in both its declaration sites (the explicit
`:root[data-theme="light"]` block and the system-mode media query). Body text
SHALL hold ≥4.5:1 contrast against its surface; large text and non-text state
indicators ≥3:1. The inactive-pane cursor outline SHALL meet the ≥3:1
indicator floor in both `night-helm` and the re-picked `light` theme, enforced
by the contrast gate (the base dark theme's pre-existing exemption is
unchanged).

#### Scenario: Contrast verified

- **WHEN** the Night Helm Mk II palette is finalized
- **THEN** every text role against every surface it renders on meets the
  contrast floor, verified by computation and a screenshot of the running
  shell

#### Scenario: Day watch parity

- **WHEN** the explicit light block and the system-mode light block are
  compared
- **THEN** they declare identical properties and values, verified by the
  contrast gate's parity check

#### Scenario: Inactive cursor outline gated

- **WHEN** the contrast gate runs
- **THEN** `--cursor-outline-inactive` against `--surface-base` is enforced at
  ≥3:1 for the `night-helm` and `light` themes

## ADDED Requirements

### Requirement: Identity icon set — Phosphor regular

Every inline icon the desktop shell renders (entry glyphs, empty states,
provider glyphs, chrome buttons) SHALL come from the vendored Phosphor regular
set (MIT, license text vendored with the assets). Icons SHALL render via
`currentColor` so role tokens recolor them, SHALL keep the existing class
names and test hooks, and no component SHALL introduce per-icon colors.

#### Scenario: Rows render Phosphor entry glyphs

- **WHEN** a directory, file, and symlink row render
- **THEN** each shows its Phosphor glyph at the `--row-icon` size, colored by
  its entry role token

#### Scenario: One set everywhere

- **WHEN** the frontend source is searched for inline SVG path data
- **THEN** every icon resolves through the vendored Phosphor module — no
  hand-drawn path data remains in components

### Requirement: Row density modes

The frontend SHALL support three row densities — `compact` (18 px rows,
12 px icons), `default` (22 px / 14 px), `comfortable` (26 px / 16 px) —
selected by a `data-density` attribute on the root element (absent means
`default`) that re-picks the `--row-height` and `--row-icon` tokens. The
virtualized panel SHALL compute its window from the token value, not from a
duplicated constant, and SHALL re-measure when density changes at runtime.
The persisted `ui.density` setting SHALL apply before first render, like the
theme.

#### Scenario: Density re-picks the row grid

- **WHEN** `data-density="compact"` is set on the root
- **THEN** rows lay out at 18 px with 12 px icons and the virtual window
  arithmetic uses 18 px

#### Scenario: Runtime density change

- **WHEN** the density setting changes while the shell is running
- **THEN** the listing re-renders at the new row height without a restart and
  scroll position stays on the cursor row

#### Scenario: No duplicated row-height constant

- **WHEN** the panel source is inspected
- **THEN** the virtualizer's row height comes from the `--row-height` token
  (one definition), not a JS literal that must match it
