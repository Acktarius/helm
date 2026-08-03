## ADDED Requirements

### Requirement: Overlay smoke is autorunnable

The desktop acceptance/autorun surface SHALL include a scripted path that
opens the command palette (or hotlist) overlay, performs a pick that has a
domain side effect, prints a machine-readable success/failure token, and
exits without human input.

#### Scenario: Palette or hotlist autorun completes

- **WHEN** the shell is started with the overlays autorun scenario enabled
- **THEN** it opens the overlay, completes the scripted pick, prints a
  success token only if the domain side effect occurred, and exits
