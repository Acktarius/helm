## ADDED Requirements

### Requirement: Location menu exposes manual network setup

The pane-anchored Locations menu SHALL include a visible, keyboard-reachable **Add
network location** action. Activating it SHALL close the menu, open the unified
SFTP/SMB dialog, and MUST NOT navigate either pane or start discovery.

#### Scenario: Add action opens setup without pane movement
- **WHEN** the user activates **Add network location** from either pane's Locations menu
- **THEN** the menu closes, the unified dialog opens, and both pane paths remain unchanged

#### Scenario: Add action is reachable after list rows
- **WHEN** a keyboard user tabs through an open Locations menu
- **THEN** the native **Add network location** button is reachable without entering either location listbox
