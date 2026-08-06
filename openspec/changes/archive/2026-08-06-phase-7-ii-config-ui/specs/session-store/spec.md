## ADDED Requirements

### Requirement: A persisted tab records its sort and hidden-entry visibility

The session store SHALL persist, per tab, the sort key and direction and whether hidden entries are
shown, and SHALL apply them when that tab is restored.

This is what makes "a restored tab keeps the state it was saved with" true rather than vacuous:
without these fields a restored tab has nothing to restore from and silently reverts to the table
default, so a configured panel default appears to work once and then breaks on the next start.

Applying them on restore SHALL NOT change the rule that configured defaults apply to tabs being
*created* and never retroactively to a tab already open.

#### Scenario: A tab's sort survives a restart

- **WHEN** a tab's sort is changed, the session is saved, and the session is restored
- **THEN** that tab is sorted the way it was saved, even when the configured default differs

#### Scenario: A tab's hidden-entry visibility survives a restart

- **WHEN** hidden entries are shown in a tab, the session is saved, and the session is restored
- **THEN** that tab still shows hidden entries

#### Scenario: An older session file still loads

- **WHEN** a session file written before these fields existed is loaded
- **THEN** loading succeeds and those tabs take the ordinary defaults

#### Scenario: Restoring does not resort an already-open tab

- **WHEN** a session is restored while the configured default sort differs from a restored tab's
  saved sort
- **THEN** the restored tab keeps its saved sort
