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

`tokens.css` SHALL ship a `night-helm` theme: deep navy surfaces with a
brass accent, per the approved mockup in `design/signature-theme/`. Body
text SHALL hold ≥4.5:1 contrast against its surface; large text and non-text
state indicators ≥3:1.

#### Scenario: Contrast verified

- **WHEN** the Night Helm palette is finalized
- **THEN** every text role against every surface it renders on meets the
  contrast floor, verified by computation and a screenshot of the running
  shell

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

