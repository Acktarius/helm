## ADDED Requirements

### Requirement: Quick-search and selection-feedback observations remain bounded
The public API SHALL expose shared filename-search commands and bounded per-tab search/selection-anchor facts needed by desktop and TUI. New observation fields SHALL be additive and compatible with older payloads. Search, cursor and mark effects SHALL be reachable through the headless CLI; no observation SHALL contain a full listing or full selected-name set merely for frontend prediction.

#### Scenario: Shared commands produce observable domain effects
- **WHEN** a headless client submits filename-search text or cycles a match
- **THEN** a bounded window reports the resulting cursor and search state, with marks/filter unchanged

#### Scenario: Legacy payloads and bounds
- **WHEN** a client reads an older payload or a large selected directory
- **THEN** missing new fields decode compatibly and window payloads remain bounded
