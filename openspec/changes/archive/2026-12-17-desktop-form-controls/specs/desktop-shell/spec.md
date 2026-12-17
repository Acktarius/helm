## ADDED Requirements

### Requirement: Shared desktop form controls

Desktop forms SHALL share Find's theme-aware field edges, surfaces, caret, single-select chevron and thin blue focus indicator. Compound fields SHALL show one focus indicator. Validation, keyboard behavior, compact control layouts and active pane cues SHALL remain distinct. Forced colors SHALL allow the system to draw the select arrow and focus indicator.

#### Scenario: Move through Copy with the keyboard
- **WHEN** focus moves from Destination through Filter and Verify copies to Speed limit
- **THEN** each control shows the shared focus treatment and the dropdown retains a visible arrow

#### Scenario: Invalid field in a dialog
- **WHEN** a field marked invalid has keyboard focus
- **THEN** the error border and the focus indicator are both visible
