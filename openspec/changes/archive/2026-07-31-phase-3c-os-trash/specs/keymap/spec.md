## REMOVED Requirements

### Requirement: Delete-to-trash chords stay unbound while trash is unimplemented
**Reason:** Platform trash lands in this change; F8/Delete become `file.trash`.

**Migration:** Bind F8 and Delete to `file.trash`; keep Shift+Delete on permanent delete only. Update deviation docs and structural keymap tests.

## ADDED Requirements

### Requirement: Delete-to-trash chords bind recoverable delete
The default keymap SHALL bind `F8` and `Delete` to `file.trash`. Those chords MUST NOT bind to `file.delete_permanent`. Permanent deletion SHALL remain on `Shift+Delete` only.

#### Scenario: F8 and Delete resolve to trash
- **WHEN** `F8` and `Delete` are resolved against the default map
- **THEN** both name `file.trash`

#### Scenario: Permanent delete is not on F8 or Delete
- **WHEN** the default map is enumerated
- **THEN** neither `F8` nor `Delete` names `file.delete_permanent`
