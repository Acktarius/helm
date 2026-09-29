## ADDED Requirements

### Requirement: Favorites import applies as one append-only transaction
Applying an import preview SHALL run as one transaction of the favorites store's cross-process read/validate/mutate/publish cycle. The transaction SHALL carry the store revision the preview was computed against. It SHALL fail with a typed revision conflict, writing nothing, if the stored revision differs. It SHALL append only the selected new favorites after existing favorites in source order, and only the groups they need after existing groups. It SHALL NOT edit, reorder, regroup or remove an existing favorite or group. It SHALL NOT assign an alias or quick-key slot that another record holds when the lock is acquired. The complete resulting document SHALL be validated against the store's limits before publication. Any failure SHALL leave the durable and live collections unchanged, with no partial import. Success SHALL publish one new revision and record one bounded Undo entry. That Undo entry, checked against the resulting revision, SHALL remove exactly the favorites and groups the import created and SHALL report a conflict instead of reverting intervening edits.

#### Scenario: Stale preview cannot apply
- **WHEN** another process adds a favorite after a preview was computed and the preview is then applied
- **THEN** apply returns a revision conflict, the store keeps the other process's favorite, and no imported favorite is written

#### Scenario: Import is all or nothing
- **WHEN** writing the store fails partway through applying 300 selected candidates
- **THEN** a fresh load returns the exact pre-import collection and the result is a typed I/O error

#### Scenario: One Undo removes the whole import
- **WHEN** an import creates 40 favorites and 3 groups and Undo is requested before any other change
- **THEN** exactly those 40 favorites and 3 groups are removed, and every earlier favorite keeps its ID, order and group

#### Scenario: Undo after an edit refuses
- **WHEN** a user renames an imported favorite after the import and then requests the import's Undo
- **THEN** Undo reports a revision conflict and the store keeps both the import and the rename
