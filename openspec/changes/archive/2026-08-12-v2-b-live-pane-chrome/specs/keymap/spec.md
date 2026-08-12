## ADDED Requirements

### Requirement: Ctrl+F opens quick-filter editing
The shipped desktop/default keymap SHALL bind Ctrl+F to `ui.quick_filter_open`. `nav.quick_filter` SHALL have no shipped default chord and SHALL remain dispatchable with explicit pattern arguments.

#### Scenario: Ctrl+F resolves without applying an empty filter
- **WHEN** core resolves Ctrl+F in the default keymap
- **THEN** it resolves to `ui.quick_filter_open` with no arguments rather than `nav.quick_filter`
