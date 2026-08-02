## ADDED Requirements

### Requirement: Multi-rename commands are registered
The command registry SHALL contain stable ids `file.multi_rename.preview`,
`file.multi_rename.apply`, and `file.multi_rename.undo`. Preview and apply
MUST accept rule arguments (search/replace, counter start/step/width, case).
Behaviour MUST match the `multi-rename` capability (preview without writes;
apply submits one MultiRename job; undo submits the reverse job).

#### Scenario: Multi-rename commands are discoverable
- **WHEN** the registry is enumerated and searched for multi_rename
- **THEN** preview, apply, and undo commands are offered

#### Scenario: Preview is invokable by id
- **WHEN** `file.multi_rename.preview` is dispatched with valid rules and a
  non-empty selection
- **THEN** a preview payload is returned and no MultiRename job is submitted

#### Scenario: Apply submits a MultiRename job
- **WHEN** `file.multi_rename.apply` is dispatched with valid non-colliding
  rules and a non-empty selection
- **THEN** exactly one MultiRename job is submitted
