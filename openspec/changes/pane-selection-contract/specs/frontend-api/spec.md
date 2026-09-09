## ADDED Requirements

### Requirement: Selection summaries and action intents cross as bounded data

The API SHALL expose a transport-neutral per-tab selection summary containing selected count, hidden-selected count, known bytes, unknown-size count and a coherent selection revision without returning a full selected-entry list. Pointer/context and keyboard-range intents SHALL validate originating tab/source identity and applicable generation before resolving indices. Unknown or stale references SHALL return typed refusals. Shared schema snapshots and CLI, desktop and TUI consumers SHALL agree on the added contract; existing PaneChrome exclusion of listing totals SHALL remain intact.

#### Scenario: Bounded summary at large scale
- **WHEN** a client requests the summary for 10,000 marks
- **THEN** the response contains bounded aggregate fields, not 10,000 names or IDs

#### Scenario: Old source cannot select a new row
- **WHEN** an index intent references a replaced listing with the same directory and numeric generation
- **THEN** the command refuses and leaves selection unchanged
