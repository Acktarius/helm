## ADDED Requirements

### Requirement: File commands act on the entries chosen before a rescan

A registered command SHALL resolve its targets only from the enumeration the resolved entry ids belong to.

This governs every command that follows the selection-or-cursor rule `file.copy` establishes:
`file.move`, `file.trash`, `file.delete_permanent`, `file.pack`, `file.rename`, `file.copy_path`
and the multi-rename commands.

A watch `Rescan` keeps the ids of surviving entries (`listing-engine`), so a command dispatched
after a rescan SHALL act on exactly the entries the user's cursor and marks named before it.

Should a tab's cursor and selection ever belong to a superseded enumeration, the command SHALL be
refused with the same typed "nothing chosen" error it raises when nothing is selected and the cursor
rests on no entry, and SHALL submit no job. It MUST NOT resolve such ids against a rebuilt listing,
because `EntryId` is a slot index with no generation tag (ADR-0011). A query that reads the same
cursor entry SHALL report it as absent under the same condition.

#### Scenario: A permanent delete after a rescan deletes the cursor's own entry

- **WHEN** a `Rescan` re-enumerates the active tab's directory after an entry sorting before the
  cursor's was added, and `file.delete_permanent` is dispatched with confirmation
- **THEN** exactly the entry the cursor was on is deleted, and the entry an id reassignment would
  have aliased is still present

#### Scenario: A copy after a rescan copies the selection

- **WHEN** a `Rescan` re-enumerates the active tab's directory and `file.copy` is dispatched with
  marks made before the rescan
- **THEN** exactly the marked files are copied

#### Scenario: The cursor path query and copy_path agree after a rescan

- **WHEN** a `Rescan` re-enumerates the active tab's directory and the pane's cursor path is queried
- **THEN** it names the cursor's own entry, and `file.copy_path` resolves the same entry

## REMOVED Requirements

### Requirement: File commands refuse targets from a superseded enumeration
**Reason**: Its scenarios described a `Rescan` superseding the enumeration, which no longer happens. The guard itself is carried into "File commands act on the entries chosen before a rescan".
**Migration**: None for users: commands after a re-read act on what they chose instead of refusing.
