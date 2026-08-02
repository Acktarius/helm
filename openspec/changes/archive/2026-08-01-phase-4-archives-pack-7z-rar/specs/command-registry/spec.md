## ADDED Requirements

### Requirement: Pack is a registered NameArgs command
The command registry SHALL contain a stable `file.pack` command that submits a pack job for a caller-supplied archive file name relative to the other pane’s current directory. Its argument schema MUST require a non-empty name. Sources MUST follow the same selection-or-cursor rule as `file.copy`.

#### Scenario: Pack is discoverable
- **WHEN** the registry is enumerated and searched for pack
- **THEN** `file.pack` is offered

#### Scenario: Missing name is rejected
- **WHEN** `file.pack` is dispatched without a name
- **THEN** argument validation returns a typed error and no job is submitted
