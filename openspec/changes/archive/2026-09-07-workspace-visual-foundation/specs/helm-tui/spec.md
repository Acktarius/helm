## MODIFIED Requirements

### Requirement: Night Helm identity colors on truecolor terminals
The TUI theme layer SHALL render identity RGB values derived from the finalized workspace-refresh night-helm desktop roles when the persisted theme is night-helm and COLORTERM advertises truecolor or 24bit. It SHALL retain the existing named-terminal-color mapping otherwise and MUST NOT emit unsupported RGB sequences. Theme resolution SHALL continue per frame from the shared settings store. Desktop layout, icon bitmaps and density geometry MUST NOT migrate into terminal rendering.

#### Scenario: Truecolor terminal shows the identity
- **WHEN** COLORTERM=truecolor and theme is night-helm
- **THEN** TUI semantic colors match the finalized refreshed Night RGB roles through a checked mapping.

#### Scenario: Named-color fallback preserved
- **WHEN** COLORTERM is unset and theme is night-helm
- **THEN** TUI styles resolve to the existing named terminal colors, byte-identical to the prior fallback.
