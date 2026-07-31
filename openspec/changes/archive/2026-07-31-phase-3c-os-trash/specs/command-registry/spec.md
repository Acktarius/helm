## REMOVED Requirements

### Requirement: A trash command is absent until trash exists
**Reason:** Platform trash and `file.trash` ship in this change.

**Migration:** Register `file.trash`; keep `file.delete_permanent` explicitly permanent in id and title; remove “no trash in palette” tests.

## ADDED Requirements

### Requirement: Trash is a registered recoverable-delete command
The command registry SHALL contain a stable `file.trash` command that submits a trash job for the current selection. Its identity (id and title) MUST NOT claim the deletion is permanent.

#### Scenario: Trash is discoverable
- **WHEN** the registry is enumerated and searched for trash
- **THEN** `file.trash` is offered

#### Scenario: Permanent delete remains explicitly permanent
- **WHEN** `file.delete_permanent` is inspected
- **THEN** its id and title still state that the deletion is permanent
