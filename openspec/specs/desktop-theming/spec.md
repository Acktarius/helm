# desktop-theming Specification

## Purpose
TBD - created by archiving change phase-7-ux-polish. Update Purpose after archive.

## Requirements

### Requirement: Theme selection by data attribute

The desktop frontend SHALL select its theme from a `data-theme` attribute on
the root element: absent or `"system"` follows `prefers-color-scheme`;
`"dark"`, `"light"`, or `"night-helm"` force that theme regardless of the
media query. All colors SHALL resolve through the existing role tokens —
a theme is a re-picking of role values, never new per-component colors.

#### Scenario: System mode follows the OS

- **WHEN** the persisted theme is `system` and the OS reports a light
  preference
- **THEN** the light theme renders, and it flips if the OS preference
  changes while running

#### Scenario: Explicit theme beats the media query

- **WHEN** the persisted theme is `night-helm` and the OS reports a light
  preference
- **THEN** Night Helm renders

#### Scenario: Persisted theme applies before first render

- **WHEN** the desktop app starts with a persisted non-system theme
- **THEN** the `data-theme` attribute is set before the app mounts, so no
  frame renders in the wrong theme

### Requirement: Night Helm signature theme
tokens.css SHALL ship night-helm and light at the approved workspace refresh values measured from design/workspace-refresh/night-workspace.png and daylight-workspace.png under VISUAL-CONTRACT.md, replacing Mk II palette values as the redesign target. Night SHALL use ink/slate surfaces and bright neutral text; Daylight SHALL use pale chrome and nearly white listings. Both SHALL retain blue selection and distinct brass cursor roles. Explicit and system-mode light declarations SHALL remain identical. Body text SHALL meet 4.5:1; large text and non-text state indicators SHALL meet 3:1. Inactive cursor outlines SHALL meet 3:1 in night-helm and light; existing base-dark exemptions MUST NOT be broadened. Stored IDs, theme-cycle order and defaults SHALL remain unchanged.

#### Scenario: Contrast verified
- **WHEN** the refreshed palette is finalized
- **THEN** every used text/state role pair meets its contrast floor, verified by computation and a screenshot of the running shell.

#### Scenario: Day watch parity
- **WHEN** explicit light and system-mode light blocks are compared
- **THEN** they declare identical properties and values; both render the approved Daylight roles.

#### Scenario: Inactive cursor outline gated
- **WHEN** the contrast gate runs
- **THEN** cursor-outline-inactive against surface-base is enforced at 3:1 in night-helm and light.

#### Scenario: Existing theme choice survives
- **WHEN** an existing settings file selects light, dark, system or night-helm
- **THEN** the same ID and selection remain valid after the redesign without changing the saved default.

### Requirement: Motion budget — chrome yes, rows never

Transitions and animations SHALL appear only on chrome (tab strip, queue
strip, overlays, prompts, progress bar, empty-state entrances), SHALL run
≤200ms with an ease-out curve, and SHALL NOT target `.row` or anything
inside the virtualized window. Every animation SHALL degrade to instant
under `prefers-reduced-motion`.

#### Scenario: No motion on the scroll path

- **WHEN** the stylesheet is inspected
- **THEN** no `transition` or `animation` declaration applies to `.row` or
  its descendants

#### Scenario: Reduced motion is honored

- **WHEN** the OS requests reduced motion
- **THEN** all transitions and animations complete instantly while state
  indicators (progress bar, streaming marker) remain visible

#### Scenario: Scroll performance unaffected

- **WHEN** the `HELM_UI_AUTORUN=1` acceptance run executes after the motion
  pass
- **THEN** frame percentiles are not materially worse than before it

### Requirement: The theme is reachable from the desktop window

Theme selection SHALL be reachable through desktop window input, not only through the headless
surface. A registered theme command with no binding and no picker leaves the desktop unable to
change theme at all, which is the gap this closes.

The applied theme SHALL continue to use the existing data-attribute mechanism, and a selection made
in the window SHALL persist through the same settings store any other surface reads.

#### Scenario: A desktop user can change theme without the CLI

- **WHEN** a theme is chosen from the desktop window
- **THEN** the shell re-renders in that theme and the choice is persisted

#### Scenario: The applied theme still comes from the data attribute

- **WHEN** a theme is applied from the window
- **THEN** it is applied by setting the root theme attribute, not by injecting per-component colours

### Requirement: Identity icon set — Phosphor regular
Inline chrome, provider, empty-state and generic fallback glyphs SHALL use licensed vendored Phosphor regular artwork and semantic role colors. File rows SHALL consume the system-themed artwork and bundled fallback permitted by the completed themed-file-icons change, including native color artwork that does not use currentColor. Components MUST NOT embed ad hoc paths or per-icon literal colors. Existing class names/hooks SHALL be retained where their contract remains unchanged.

#### Scenario: Rows render Phosphor entry glyphs
- **WHEN** themed artwork is pending or unavailable for a directory, file or symlink row
- **THEN** the row renders its appropriate bundled/generic glyph inside the configured clamped icon box without blocking listing.

#### Scenario: One set everywhere
- **WHEN** frontend inline chrome glyph sources are inspected
- **THEN** they resolve through the licensed vendored Phosphor module; file-type artwork enters through the bounded resolver/fallback catalog.

#### Scenario: Native color is retained
- **WHEN** the icon theme resolves a colored type icon
- **THEN** the pane displays that artwork without flattening it to monochrome currentColor.

### Requirement: Row density modes
Following the September 7 2026 pane-redesign correction, the frontend SHALL support compact 22px, default 27px and comfortable 33px rows selected by data-density (absent means default). Density SHALL repick only row geometry; icon size SHALL remain the independent ui.icon_size axis, with small/medium/large 14/16/20px nominal icons clamped within the row. Path-strip glyphs SHALL use a separate chrome-icon token so listing icon size cannot inflate breadcrumbs. The virtualizer SHALL derive height from the token, remeasure on density changes and retain cursor visibility. Persisted density and icon size SHALL apply before first render.

#### Scenario: Density re-picks the row grid
- **WHEN** compact density is selected
- **THEN** rows and virtual window arithmetic use 22px while the independent icon-size choice remains unchanged.

#### Scenario: Runtime density change
- **WHEN** density changes while the shell is running
- **THEN** rows resize without restart and cursor visibility is retained.

#### Scenario: No duplicated row-height constant
- **WHEN** panel source is inspected
- **THEN** row height comes from the shared CSS token rather than a second JS literal.

#### Scenario: Large icons do not grow compact rows
- **WHEN** large icons are selected with compact density
- **THEN** icons clamp inside 22px rows without re-enumeration or column misalignment.

### Requirement: File colour slots are theme roles held to the text contrast floor
`tokens.css` SHALL define one `--file-color-<slot>` role for each of `red`, `orange`, `yellow`, `green`, `teal`, `blue`, `purple`, `pink` and `muted` in every theme block: base dark, Night Helm, and both the explicit and system-mode light declarations, which SHALL remain identical. Slot values SHALL derive from the approved workspace-refresh palette, SHALL remain visually distinct from the cursor and selection roles, and SHALL meet 4.5:1 against `surface-base` and `row-hover` in every theme, enforced by the contrast gate. Components MUST NOT use literal colours for slots. The existing hidden-row opacity treatment and its exemptions SHALL remain unchanged and MUST NOT be broadened.

#### Scenario: Contrast gate covers every slot
- **WHEN** the contrast gate runs
- **THEN** each slot role is checked at 4.5:1 against `surface-base` and `row-hover` in dark, Night Helm and light, and a failing slot fails the gate naming theme, slot, surface and ratio

#### Scenario: Light parity includes slots
- **WHEN** explicit light and system-mode light blocks are compared
- **THEN** they declare identical `--file-color-*` values

#### Scenario: Theme switch recolours without re-query
- **WHEN** the theme changes while coloured rows are displayed
- **THEN** the rows take the new theme's slot values through CSS with no window re-query and no row motion
