# hotlist-store Specification

## Purpose
Persist ordered directory favorites with stable identity, typed targets, recoverable migration and serialized revision-checked metadata transactions.
## Requirements
### Requirement: Hotlist entries use a versioned typed TOML store
The core SHALL own an injectable `HotlistStore` whose default path is `data_dir()/hotlist.toml`. The v2 document SHALL preserve ordered favorite records with stable IDs, labels, typed targets, optional group IDs, aliases and quick-key slots, ordered one-level groups, and a store revision. Labels SHALL be allowed to repeat; IDs, assigned aliases and assigned slots MUST be unique in their respective domains. A missing file SHALL load empty without creating a file. A missing version SHALL mean legacy v1. V1 validation SHALL continue to reject duplicate names; v2 SHALL reject duplicate IDs, invalid references/targets, malformed TOML, unknown fields and unsupported versions through typed errors, never an empty replacement list.

The store SHALL enforce limits of 10,000 favorites, 256 groups, 256 UTF-8 bytes per label/group name, 64 bytes per alias, 64 KiB per encoded target and 16 MiB per file. Exceeding limits SHALL preserve the original file and return a typed limit error. Paths SHALL retain lossless core identity independently of display text.

#### Scenario: Missing file is a fresh hotlist
- **WHEN** the configured hotlist path does not exist
- **THEN** loading succeeds with zero entries and does not create the file

#### Scenario: Ordered entries round trip
- **WHEN** favorites with stable IDs and duplicate labels are saved and loaded through a fresh store handle
- **THEN** their IDs, labels, typed targets, order, groups, aliases and quick keys are preserved exactly

#### Scenario: Invalid documents fail loud
- **WHEN** a document has an unsupported version, malformed or unknown field, invalid reference/target, duplicate ID/alias/slot, or a duplicate name in v1
- **THEN** loading returns the corresponding typed error and does not substitute an empty list

#### Scenario: Excess input is not truncated
- **WHEN** a load or mutation exceeds a documented bound
- **THEN** the store reports the limit and preserves all previously valid durable and live data

### Requirement: Hotlist updates are immediate and atomic
Mutations SHALL serialize the complete reload/validate/mutate/publish transaction across cooperating processes, use unique temporary siblings and atomic replacement, and publish live state only after durable success. Explicit edits/removal/reorder/Undo SHALL carry an expected store revision and reject stale revisions. Lock waits SHALL be bounded and SHALL NOT hold the workspace critical lock. A failed write SHALL leave the prior target intact; loads SHALL ignore stale temporary siblings.

Add SHALL append a new stable record for a new typed target even if its label already exists. Adding an already-saved target SHALL return its first existing record in saved order without overwriting or duplicating it. ID-addressed edit SHALL retain that record's position unless a separate reorder is requested. Remove SHALL affect only shortcut metadata. A last-mutation Undo token SHALL be bounded and revision-checked, never overwrite intervening edits, and never mutate files at a favorite target.

#### Scenario: ID-addressed editing retains order
- **WHEN** an existing favorite is edited by its stable ID without a reorder request
- **THEN** its metadata changes in place and its saved list position remains unchanged

#### Scenario: Same name saves distinct folders
- **WHEN** folders `/client-a/src` and `/client-b/src` are added with label `src`
- **THEN** both survive in order with distinct IDs and neither path replaces the other

#### Scenario: Repeated add reveals an existing favorite
- **WHEN** an already-saved typed target is added again
- **THEN** the first matching saved record is returned without changing its label, order or target

#### Scenario: Failed save preserves old data
- **WHEN** a mutation cannot write or replace the document
- **THEN** it returns a typed I/O error and a fresh load still returns the prior complete entries

#### Scenario: Stale temporary file is not data
- **WHEN** stale temporary siblings exist beside a valid or missing target
- **THEN** load reads only the target and transactions use their own temporary files safely

#### Scenario: Concurrent saves do not lose entries
- **WHEN** two cooperating workspace processes add distinct targets concurrently
- **THEN** successful transactions retain both additions and a process with a stale edit revision receives a conflict instead of overwriting them

#### Scenario: Undo refuses intervening changes
- **WHEN** a favorite is removed and the store changes before its Undo is requested
- **THEN** Undo reports a revision conflict and preserves the newer store

### Requirement: The store ships a reviewable example
The core crate SHALL include a checked example document matching the current schema and the loader SHALL remain dependency-free beyond the repository's existing serde, TOML, and platform path stack.

#### Scenario: Example parses as current schema
- **WHEN** the checked hotlist example is loaded by the production parser
- **THEN** it succeeds and contains the documented ordered entries

### Requirement: Legacy favorites migrate recoverably
Loading an accepted v1 store SHALL migrate once under the transaction lock, retain a recoverable exclusive pre-migration backup before publication, and preserve every name, path and order while assigning durable stable IDs. A versionless document SHALL use v1 rules. Same-target legacy aliases SHALL remain preserved. Remote or virtual legacy targets without an unambiguous durable identity SHALL remain unresolved repairable entries. Failure to create a backup or publish v2 SHALL preserve v1 and return an actionable typed error. The documented rollback SHALL require explicit backup restoration and explain that post-migration changes would be lost.

#### Scenario: Versionless store survives fresh-process migration
- **WHEN** a versionless valid v1 file is loaded and the application is restarted after migration
- **THEN** all entries retain original names/paths/order, assigned IDs remain stable and the original backup is available

#### Scenario: Ambiguous remote migration never guesses
- **WHEN** a legacy target cannot be mapped unambiguously to a saved connection and relative path
- **THEN** migration retains its original target as needing repair without selecting a similar host or dropping the entry

#### Scenario: Backup failure prevents partial migration
- **WHEN** the pre-migration backup cannot be created
- **THEN** the original v1 file remains intact, no v2 success is reported and browsing remains available with a diagnostic

### Requirement: Favorite organization changes metadata only
The store SHALL support label/target/alias/quick-key editing, record reordering, one-level group creation/rename/reorder/removal and moving records between groups. Removing a group SHALL move its entries to Ungrouped without deleting them. Alias comparisons SHALL follow the documented Unicode lowercase rule; quick-key slots SHALL be unique integers from 1 to 9. Invalid fields or conflicts SHALL leave the durable and live collection unchanged.

#### Scenario: Group removal retains its folders
- **WHEN** a group with saved favorites is removed
- **THEN** its favorites move to Ungrouped with identities and targets preserved and no filesystem mutation occurs

#### Scenario: Alias conflict is not a rename
- **WHEN** an edit assigns an alias or quick-key slot already owned by another record
- **THEN** it fails with a typed field conflict and neither favorite changes

### Requirement: External changes refresh cached favorites safely
The core SHALL invalidate and refresh cached favorite observations when external store changes are detected without loading the file for every search. Refresh errors SHALL preserve last valid observations and actionable diagnostics; mutation SHALL remain unavailable until a valid revision is loaded. Pending editor drafts SHALL retain their original expected revision.

#### Scenario: Another process edits an open favorite
- **WHEN** another process saves a new store revision while an editor has an older draft
- **THEN** observations expose the new revision, the draft remains available, and saving it reports a conflict instead of silently overwriting the external edit
