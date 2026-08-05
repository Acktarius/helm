## ADDED Requirements

### Requirement: New tabs adopt the configured default sort and hidden-entry visibility

A newly created tab SHALL adopt the configured default sort key and direction,
and the configured hidden-entry visibility, rather than a hardcoded default.
A tab restored from the session store SHALL keep the state it was saved with:
the configured defaults apply to tabs being created, not to tabs being
restored, so restoring a session never silently rewrites the view the user left.

#### Scenario: A new tab opens at the configured sort

- **WHEN** a default sort key and direction are configured and a new tab is
  opened
- **THEN** that tab's listing is ordered by the configured key and direction

#### Scenario: A new tab honours configured hidden-entry visibility

- **WHEN** hidden-entry visibility is configured on and a new tab is opened
- **THEN** that tab's listing includes hidden entries

#### Scenario: A restored tab keeps its saved view

- **WHEN** a session is restored whose saved tab used a sort different from
  the configured default
- **THEN** the restored tab keeps its saved sort

#### Scenario: Absent configuration keeps today's behavior

- **WHEN** no default sort is configured and a new tab is opened
- **THEN** the tab opens at the same default ordering it used before this
  change
