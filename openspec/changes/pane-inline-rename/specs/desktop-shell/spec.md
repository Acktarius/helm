## MODIFIED Requirements

### Requirement: Context actions use the shell's single command route
The desktop shell SHALL place the target row cursor through the existing pointer route
before publishing context-menu state. It MUST activate a chosen context action through
the same shell command-id entry point used by the command palette and function-key bar,
including inline single-rename editing and existing prompt, overlay, refresh, quick-view, and error behavior. The menu
component MUST NOT send bridge commands directly or hold cursor/selection state.

#### Scenario: Rename action reuses shell handling
- **WHEN** the user chooses Rename from the context menu
- **THEN** the inline filename editor opens for the captured item and submission dispatches through the one workspace command gateway

#### Scenario: Overlay action reuses shell routing
- **WHEN** the user chooses View from the context menu
- **THEN** the viewer opens through the shared post-execute overlay routing path

#### Scenario: Cursor placement precedes action
- **WHEN** a context action is chosen for a non-cursor row
- **THEN** the gateway observes cursor placement before the chosen action and no frontend shadow cursor is consulted
