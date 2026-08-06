## ADDED Requirements

### Requirement: File commands refuse targets from a superseded enumeration

A registered command SHALL resolve its targets only from the enumeration the resolved entry ids belong to.

This governs every command that follows the selection-or-cursor rule `file.copy` establishes:
`file.move`, `file.trash`, `file.delete_permanent`, `file.pack`, `file.rename`, `file.copy_path`
and the multi-rename commands.

When the active tab's cursor and selection belong to an enumeration that a `Rescan` has superseded,
the command SHALL be refused with the same typed "nothing chosen" error it already raises when
nothing is selected and the cursor rests on no entry, and SHALL submit no job. It MUST NOT resolve
the ids against the rebuilt listing, because `EntryId` is a slot index with no generation tag and a
superseded id names whatever entry now occupies that slot (ADR-0011).

Refusing is required rather than preferred: the alternative is a destructive command acting on a
file the user never chose, and `file.delete_permanent` is recursive and unrecoverable.

A query that reads the same cursor entry SHALL report it as absent under the same condition, so a
read and a command can never disagree about which entry the cursor is on.

#### Scenario: A permanent delete after a rescan is refused rather than deleting an aliased entry

- **WHEN** a `Rescan` re-enumerates the active tab's directory such that the entry id the cursor held
  now names a different file, and `file.delete_permanent` is dispatched before any cursor or
  selection command has run
- **THEN** the command is refused with the "nothing chosen" error, no job is submitted, and the file
  now occupying that entry id is still present on disk

#### Scenario: A copy after a rescan resolves no sources

- **WHEN** a `Rescan` re-enumerates the active tab's directory and `file.copy` is dispatched with a
  selection captured before the rescan
- **THEN** the command is refused and no job is submitted

#### Scenario: The cursor path query reports absence rather than an aliased path

- **WHEN** a `Rescan` re-enumerates the active tab's directory and the pane's cursor path is queried
  before any cursor command has run
- **THEN** no path is reported, rather than the path of the entry now occupying the superseded id

#### Scenario: A moved cursor makes the pane usable again

- **WHEN** a cursor command runs after such a `Rescan` and lands the cursor on an entry
- **THEN** a file command dispatched afterwards resolves that entry normally and submits its job
