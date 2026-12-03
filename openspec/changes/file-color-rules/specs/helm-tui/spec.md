## ADDED Requirements

### Requirement: Terminal rows render file colour slots
The TUI SHALL colour a row's name and extension text from its core-reported `file_color` slot, using the same precedence as the desktop: selection text, then Git ignored dimming when enabled, then the slot, then the kind default. On truecolor terminals with an explicit theme, slots SHALL map to RGB values derived from that theme's desktop slot roles through a checked mapping. Otherwise, including the system theme, slots SHALL map to named terminal colours (`red`→red, `orange`→light red, `yellow`→yellow, `green`→green, `teal`→cyan, `blue`→blue, `purple`→magenta, `pink`→light magenta, `muted`→dark gray) and MUST NOT emit RGB sequences. When colour output is unavailable, rows SHALL render without slot colours, and cursor and selection SHALL keep their existing non-colour markers. The TUI SHALL honour `file_colors_recheck_at` with at most one pending re-query per pane, and SHALL NOT evaluate rules itself.

#### Scenario: Named fallback without truecolor
- **WHEN** COLORTERM is unset and a row reports slot `teal`
- **THEN** its name renders in the named cyan colour with no RGB sequence

#### Scenario: Selection outranks the slot
- **WHEN** a coloured row is selected
- **THEN** it renders in the selection style and its slot colour returns when deselected

### Requirement: Terminal Settings edits file colour rules through core
TUI Settings SHALL provide a File colours screen that lists rules in order with name, slot and condition summary. It SHALL support enable/disable, reorder, delete, add and edit through a keyboard form whose fields match the desktop, and it SHALL show core validation messages with their fix. A preview SHALL colour the active pane's visible rows from the draft, and saving SHALL be explicit with truthful saved, failed and conflict states and a reload action. A load failure SHALL be shown without blocking browse and without overwriting the file unless the user explicitly replaces it.

#### Scenario: Terminal edit persists for every surface
- **WHEN** the user adds a rule in terminal Settings and saving succeeds
- **THEN** `helm-cli colors list` reports the same rule at the same position, and the terminal panes re-query their windows

#### Scenario: Validation shown in the terminal form
- **WHEN** the user enters an unknown slot or an empty size range
- **THEN** the form shows the core message and fix, and nothing is written
