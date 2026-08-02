## ADDED Requirements

### Requirement: Ctrl+M opens multi-rename preview
The default keymap SHALL bind the chord `Ctrl+M` to the
`file.multi_rename.preview` command id so the Total Commander multi-rename
tool entry point is headless-resolvable.

#### Scenario: Ctrl+M resolves to file.multi_rename.preview
- **WHEN** the chord `Ctrl+M` is resolved against the default keymap
- **THEN** the resolution yields command id `file.multi_rename.preview`
