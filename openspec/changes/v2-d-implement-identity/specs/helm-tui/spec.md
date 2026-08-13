## ADDED Requirements

### Requirement: Night Helm identity colors on truecolor terminals

When the persisted theme resolves to `night-helm` and the terminal advertises
truecolor support (`COLORTERM` of `truecolor` or `24bit`), the TUI theme layer
SHALL render the identity's RGB values derived from the Mk II dark tokens
(navy surfaces, brass accent, sky-blue directories). On terminals without the
advertisement it SHALL keep the existing named-terminal-color mapping, so the
TUI never emits RGB sequences a terminal did not claim to support. The theme
SHALL continue to resolve per frame from the same settings store as the
desktop.

#### Scenario: Truecolor terminal shows the identity

- **WHEN** `COLORTERM=truecolor` and the theme is `night-helm`
- **THEN** the TUI styles resolve to the Mk II RGB palette

#### Scenario: Named-color fallback preserved

- **WHEN** `COLORTERM` is unset and the theme is `night-helm`
- **THEN** the TUI styles resolve to the existing named terminal colors,
  byte-identical to today's mapping
