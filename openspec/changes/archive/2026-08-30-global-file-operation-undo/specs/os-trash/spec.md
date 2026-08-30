## ADDED Requirements

### Requirement: Trash reports exact restore capability
The portable trash port SHALL return either a versioned exact restore receipt
or a successful-but-not-restorable reason for each moved item. A receipt SHALL
identify the platform trash item and original path without relying on filename
recency. OS-specific receipt representation MUST remain inside
`helm-platform`.

#### Scenario: Restorable trash returns identity
- **WHEN** the platform can enumerate and restore the exact item it moved
- **THEN** trash success includes a receipt that resolves back to that item after restart

#### Scenario: Platform limitation does not fake identity
- **WHEN** the platform moves an item to trash but cannot identify it for programmatic restore
- **THEN** trash succeeds with a non-restorable reason and no guessed receipt

### Requirement: Restore refuses collisions and twins
The trash port SHALL restore only the item named by its receipt and SHALL
refuse when the original path is occupied, the receipt is missing/stale, or
multiple trash items cannot be distinguished. Refusal MUST leave the
occupying path untouched.

#### Scenario: Occupied original path blocks restore
- **WHEN** a new file exists at a receipt's original path
- **THEN** restore returns a typed collision and neither the new file nor the trash item is removed
