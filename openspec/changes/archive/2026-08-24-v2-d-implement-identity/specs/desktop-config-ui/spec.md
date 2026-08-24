## ADDED Requirements

### Requirement: Density is selectable from the desktop window

The Config UI's appearance section SHALL let a user select among the three
row densities and apply the choice immediately, without a restart. The
selection SHALL persist through the settings store, so it survives a restart,
and SHALL be the same stored value any other surface reads.

#### Scenario: Selecting a density applies it immediately

- **WHEN** a density is selected in the Config UI
- **THEN** the listing re-renders at that density without a restart

#### Scenario: The selection survives a restart

- **WHEN** a density is selected and the shell is restarted
- **THEN** it starts at the selected density

#### Scenario: The picker reflects the stored value

- **WHEN** the Config UI is opened after the density was changed by any other
  means
- **THEN** the picker shows the stored density rather than a stale default
