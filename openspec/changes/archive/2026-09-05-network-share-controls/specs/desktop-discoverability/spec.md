## MODIFIED Requirements

### Requirement: Location menu exposes manual network setup

The pane-anchored Locations menu SHALL include a visible, keyboard-reachable **Connect to server** action. Activating it SHALL close the menu, open the unified
SFTP/SMB dialog, and MUST NOT navigate either pane or start discovery.

#### Scenario: Add action opens setup without pane movement
- **WHEN** the user activates **Connect to server** from either pane's Locations menu
- **THEN** the menu closes, the unified dialog opens, and both pane paths remain unchanged

#### Scenario: Add action is reachable after list rows
- **WHEN** a keyboard user tabs through an open Locations menu
- **THEN** the native **Connect to server** button is reachable without entering the location rows
