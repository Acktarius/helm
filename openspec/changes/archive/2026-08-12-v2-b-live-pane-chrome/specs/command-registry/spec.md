## ADDED Requirements

### Requirement: Quick-filter entry and application are distinct commands
The registry SHALL enumerate no-argument `ui.quick_filter_open` as a UI entry command and SHALL retain `nav.quick_filter {pattern}` as the functional headless command. Dispatching the entry command MUST NOT invoke the functional command with an empty pattern.

#### Scenario: Entry command is discoverable without mutation
- **WHEN** a caller enumerates and dispatches `ui.quick_filter_open`
- **THEN** it finds a registered no-argument command and dispatch succeeds without changing the filter

#### Scenario: Functional command remains headlessly useful
- **WHEN** a caller dispatches `nav.quick_filter` with a pattern
- **THEN** core commits that pattern through the existing filter semantics
