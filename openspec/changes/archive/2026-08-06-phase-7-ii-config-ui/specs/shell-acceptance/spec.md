## ADDED Requirements

### Requirement: Config UI smoke is autorunnable

The shell SHALL carry an autorun mode that drives the Config UI against a real window and reports a
machine-readable result, in the same shape as the existing intro, overlays, locations-menu and
theme-cycle modes.

The capabilities behind this surface are already proven headless; what this mode proves is that a
person at the window can reach them.

#### Scenario: The autorun mode reports a result

- **WHEN** the shell is started in the Config UI autorun mode
- **THEN** it opens the Config UI, exercises it, and reports a machine-readable success or failure
  token

#### Scenario: The mode fails when the surface is unreachable

- **WHEN** the Config UI cannot be opened or its controls cannot be driven
- **THEN** the autorun reports failure rather than exiting successfully

### Requirement: Playwright covers the paths that were broken

The Playwright suite SHALL cover the three desktop capabilities this slice makes reachable: the
theme becoming selectable from the window, a chord being rebound and reported, and the
permanent-delete chord producing a confirmation prompt rather than doing nothing.

These three are named because each was a live defect before this slice: the theme had no picker,
rebinds were refused for want of an attached store, and the permanent-delete chord was dead in the
window.

#### Scenario: Theme selection is covered

- **WHEN** the suite selects a theme in the Config UI
- **THEN** it asserts the shell reflects that theme

#### Scenario: Rebinding is covered

- **WHEN** the suite rebinds a chord through the Config UI
- **THEN** it asserts the new binding is reported and reflected in the listing

#### Scenario: The delete confirmation is covered

- **WHEN** the suite presses the permanent-delete chord with confirmation at its default
- **THEN** it asserts a prompt appears and that dismissing it leaves the target in place
