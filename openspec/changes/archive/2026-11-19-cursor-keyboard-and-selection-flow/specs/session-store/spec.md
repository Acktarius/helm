## ADDED Requirements

### Requirement: Persisted selections are bounded without changing live selection
At most 1,000 selected basenames per tab SHALL be persisted/restored by workspace session capture. A larger live selection SHALL persist no selected names rather than an arbitrary subset; its in-session membership SHALL remain unchanged. Cursor, route, history, sort and hidden-entry settings SHALL still persist. Existing session files SHALL remain readable and restored basenames SHALL remain confined to their saved directory.

#### Scenario: Selection at the bound round-trips
- **WHEN** a tab with 1,000 selected entries is saved and restored
- **THEN** its selected basenames restore under the existing safe-directory rules

#### Scenario: Selection above the bound
- **WHEN** a tab with more than 1,000 selected entries is captured
- **THEN** no selected names are written, capture work does not enumerate the entire set, and the live selection remains intact
