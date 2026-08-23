## ADDED Requirements

### Requirement: Actual CLI binary proves shared live-chrome contracts
Under `helm-cli workspace --root ...`, the script grammar SHALL add `query pane-chrome <left|right>` and `query connections` alongside existing `query window` and `query locations`. Pane selection SHALL resolve that pane's opaque active tab internally; scripts MUST NOT invent or accept addressed mutations. Integration tests SHALL spawn the actual CLI binary against fixtures and fresh-query after mutations.

#### Scenario: CLI observes pane chrome, window, sort, and filter
- **WHEN** a spawned CLI queries `pane-chrome left`, dispatches sort and functional filter, then freshly queries `pane-chrome left` and `window`
- **THEN** output proves provider/path/core sort/committed filter plus the exact `WindowResult` total and fixture-derived bounded rows

#### Scenario: CLI observes filter entry separately
- **WHEN** the spawned CLI dispatches `ui.quick_filter_open` and fresh-queries pane chrome/window
- **THEN** committed filter, window total, and rows remain unchanged before functional filter dispatch

#### Scenario: CLI observes availability identity
- **WHEN** the spawned CLI runs `query locations` and `query connections`
- **THEN** system/local and mounted/connected availability, disconnected/OS-network Unknown, retained `connected`, and shared `location_id` match the contract

#### Scenario: Exhaustive consumers remain integrated
- **WHEN** `Query::PaneChrome` and `QueryResult::PaneChrome` are added
- **THEN** helm-cli, helm-tui, desktop bridge, and generated TypeScript exhaustive consumers compile and handle them explicitly
