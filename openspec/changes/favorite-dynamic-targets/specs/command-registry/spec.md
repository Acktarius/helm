## ADDED Requirements

### Requirement: Dynamic favorites use the shared favorite commands
The registry SHALL extend the favorite add and edit argument schemas with the local and remote template target variants and a native-variable choice that defaults to convert. It SHALL extend `hotlist.go` with an optional expected resolved destination. It SHALL register one create-missing-folder command that requires explicit confirmation, reusing the existing confirmation-required refusal. Availability metadata SHALL report missing-folder creation as unavailable for remote targets, missing base folders, `{newest:…}` results and more than 8 missing segments. Command IDs and argument schemas SHALL be frozen with catalog snapshots before frontend wiring. Catalog labels SHALL be discoverable with "dynamic", "template", "date folder" and "environment variable" wording. This change SHALL add no global default binding, and no binding SHALL carry the creation confirmation. Picker-scoped actions such as Show target SHALL derive from shared scoped binding metadata. Per-favorite bindings that open a favorite by ID SHALL resolve dynamic favorites through the same activation.

#### Scenario: Headless create requires confirmation
- **WHEN** CLI dispatches create-missing-folder without the confirmation flag
- **THEN** the registry returns confirmation-required naming the full path and no folder operation is queued

#### Scenario: Template favorite is added headlessly
- **WHEN** CLI adds a favorite with a local template target
- **THEN** a fresh store load returns the canonical template and a later `hotlist.go` by its ID opens the resolved folder

#### Scenario: No new global chord
- **WHEN** the default keymap is audited after this change
- **THEN** no new global binding exists and existing Total Commander defaults are unchanged
