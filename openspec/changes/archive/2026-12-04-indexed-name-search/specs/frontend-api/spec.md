## ADDED Requirements

### Requirement: Index-assisted find crosses the API as bounded typed data
`helm-api` SHALL add the following, each additive and defaulted so that older payloads read as `off`/walk: an optional `index` field (`FindIndexMode`: `off`, `auto`, `require`) on find criteria and drafts; a per-root `FindSource` (`walk`, or `index` with backend id, freshness, at most 16 omission notes, stale-entry count and limit flag) and a typed fallback reason on `FindQueryInfo` roots and `FindStatus`; a complete-from-index outcome distinct from a complete folder search; `Query::FindIndexStatus { roots, refresh }` returning the probe and per-root coverage for at most 16 roots; and a typed `IndexUnavailable { root, reason }` error. The schema snapshot SHALL be updated deliberately in the same change, and CLI, desktop and TUI consumers SHALL be updated together.

#### Scenario: Snapshot covers the index shapes
- **WHEN** `helm-api` schema snapshot tests run
- **THEN** the new criterion, source, outcome, query and error shapes match the committed snapshot

#### Scenario: Older criteria payload defaults to off
- **WHEN** a criteria payload without `index` is deserialized
- **THEN** the field resolves from the setting at submission and the recorded query reports the resolved mode
