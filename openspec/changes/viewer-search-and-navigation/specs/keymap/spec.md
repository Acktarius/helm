## ADDED Requirements

### Requirement: Ctrl+Shift+F opens quick-view search without displacing Ctrl+F

The shipped default keymap SHALL bind Ctrl+Shift+F to
`view.quick_search_open`. Ctrl+F SHALL remain bound to
`ui.quick_filter_open`, including while quick view is enabled, so the active
pane retains its filter shortcut. The new binding SHALL be snapshot-guarded
and resolvable through core like every other shipped chord.

#### Scenario: Quick-view search chord resolves through core
- **WHEN** Ctrl+Shift+F is resolved against the shipped default keymap
- **THEN** it yields `view.quick_search_open` with no fixed search criteria

#### Scenario: Existing Ctrl+F remains the pane filter
- **WHEN** Ctrl+F is resolved against the same map
- **THEN** it still yields `ui.quick_filter_open` and is not rebound to viewer search

