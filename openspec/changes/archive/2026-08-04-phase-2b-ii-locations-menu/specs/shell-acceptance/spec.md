## ADDED Requirements

### Requirement: Locations menu smoke is autorunnable

The desktop acceptance/autorun surface SHALL include a scripted path that
opens the locations overlay (via `panel.drive_menu` or equivalent), picks a
known location from an injectable drives fixture when needed, asserts the
target pane path changed, prints a machine-readable success/failure token,
and exits without human input.

#### Scenario: Locations autorun completes

- **WHEN** the shell is started with the locations-menu autorun scenario
  enabled
- **THEN** it opens the overlay, completes the scripted pick, prints a
  success token only if the pane navigated to the chosen location root, and
  exits
