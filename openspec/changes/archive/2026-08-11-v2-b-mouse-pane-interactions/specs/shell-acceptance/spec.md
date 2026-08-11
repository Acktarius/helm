## ADDED Requirements

### Requirement: Mouse and splitter acceptance observes durable product effects
The V2-b mouse-interaction product loop SHALL execute through the shipping desktop bridge and SHALL not treat handler invocation or CSS class changes as proof. Selection and tab activation MUST be verified by fresh core queries; split persistence MUST be verified from the settings store or a restarted shell.

#### Scenario: Mouse selection is product-loop proven
- **WHEN** the acceptance run applies Ctrl-click and Shift-click to fixture rows
- **THEN** fresh listing queries report exactly the expected selected rows and cursor

#### Scenario: Tab activation is product-loop proven
- **WHEN** the acceptance run clicks a background tab in the other pane
- **THEN** a fresh Workspace query reports that tab and pane active

#### Scenario: Split persistence is product-loop proven
- **WHEN** the acceptance run completes a resize and restarts with the same settings file
- **THEN** the restarted separator reports the stored split rather than the default
