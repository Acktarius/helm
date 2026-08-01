## ADDED Requirements

### Requirement: Locations list and open are registered commands
The command registry SHALL contain stable `locations.list` and `locations.open` commands. `locations.open` MUST require a location id argument. Listing MAY accept an optional refresh flag (or a separate refresh command) so callers can force a re-probe.

#### Scenario: List is discoverable
- **WHEN** the registry is enumerated and searched for locations
- **THEN** `locations.list` is offered

#### Scenario: Open without id is rejected
- **WHEN** `locations.open` is dispatched without a location id
- **THEN** argument validation returns a typed error and no navigation occurs

### Requirement: Drive menu is not permanently unwired
The product path for Alt+F1/F2 SHALL use `locations.list` / `locations.open` (frontend-rendered menu). `panel.drive_menu` MUST NOT remain the only documented drive-menu entry while permanently returning `CommandNotWired` with no locations alternative — either it is wired to the locations workflow or docs/tests treat `locations.*` as the drive-menu contract and stop requiring fail-closed forever for drive selection.

#### Scenario: Locations open is wired
- **WHEN** `locations.open` is dispatched with a valid id against a workspace
- **THEN** it does not return `CommandNotWired`
