## ADDED Requirements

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
