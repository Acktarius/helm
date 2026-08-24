## ADDED Requirements

### Requirement: Viewer search and line navigation are registered and wired

The command registry SHALL enumerate wired commands `view.search`,
`view.search_next`, `view.search_previous`, `view.search_clear`, and
`view.goto_line` with typed argument schemas. Viewer-target omission SHALL
default to F3 where the command permits omission. Dispatching each command
MUST invoke the named target session's real search/navigation behavior; no
registered command may succeed without changing or validating domain state.

#### Scenario: Search commands are discoverable
- **WHEN** commands are enumerated or fuzzy-matched for viewer search
- **THEN** all viewer search/navigation command ids appear with their typed schemas

#### Scenario: Target routes to the requested session
- **WHEN** the same valid search is dispatched once to view and once to quick-view while both sessions exist
- **THEN** each session owns independent criteria, progress, and active-match state

#### Scenario: Malformed criteria fail before work starts
- **WHEN** `view.search` receives an empty or multiline needle or an unknown target
- **THEN** typed argument/domain validation refuses it and no worker starts

### Requirement: Quick-view search has a validated desktop entry command

The registry SHALL enumerate `view.quick_search_open` and the core handler
SHALL succeed only when quick view is enabled with a text session. The desktop
MAY focus its quick-view search control only after successful dispatch.

#### Scenario: Entry succeeds for a text quick-view session
- **WHEN** quick view is enabled on a readable text file and `view.quick_search_open` is dispatched
- **THEN** core validates the live target and the desktop may open and focus search

#### Scenario: Entry fails without a searchable target
- **WHEN** quick view is disabled, points at a directory, or resolved to a non-text mode
- **THEN** dispatch returns the corresponding typed reason and the desktop does not claim search opened

