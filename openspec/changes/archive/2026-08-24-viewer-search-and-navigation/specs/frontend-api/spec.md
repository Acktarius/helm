## ADDED Requirements

### Requirement: Viewer search and navigation cross the wire as bounded typed data

The API SHALL expose registered viewer-search command arguments with a typed
target (`view` or `quick-view`) and SHALL add optional search/navigation state
to the existing bounded `ViewResult`. Search state SHALL carry criteria,
direction, phase, byte progress, wrap status, at most one active match, and an
optional typed failure. Navigation state SHALL carry a monotonic revision and
zero-based target line. Text windows SHALL carry match spans only for their
returned lines. The public schema snapshot SHALL guard every additive shape.

#### Scenario: Searching state serializes without rows or full-file data
- **WHEN** a viewer search is still scanning and a bounded view query is issued
- **THEN** the result reports typed searching progress beside the requested window and carries no unbounded match collection

#### Scenario: Found state names one match and window spans
- **WHEN** search has landed a match and the caller queries a text window covering its line
- **THEN** the result names the active match and includes bounded match spans for occurrences in that returned window

#### Scenario: Stale generations are absent from a replacement session
- **WHEN** a viewer session or search generation is replaced before an older worker settles
- **THEN** subsequent wire results expose only the replacement session's state

#### Scenario: Schema snapshot covers the additions
- **WHEN** the public API schema snapshot is generated
- **THEN** it includes viewer targets, search commands, search phases, match/navigation DTOs, errors, and both Wrap settings

