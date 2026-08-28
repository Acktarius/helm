## ADDED Requirements

### Requirement: Desktop exposes undo in the global activity row
The desktop SHALL place one quiet counter-clockwise-arrow undo button at the
right edge of the global queue activity strip, above the function-key bar and
outside both panes. It SHALL use Helm's vendored regular Phosphor icon and
existing design tokens, and SHALL dispatch `file.undo` through the shared
command route.

#### Scenario: Icon is visibly global
- **WHEN** the two-pane shell renders with or without the function-key bar
- **THEN** the undo button remains beside queue progress and is not contained by either pane

#### Scenario: Pointer activation uses the registered command
- **WHEN** a ready undo button is activated
- **THEN** the desktop dispatches `file.undo` and the resulting reverse job appears in the queue surface

### Requirement: Undo button states are honest and accessible
The button SHALL derive readiness, operation label, and disabled reason from
`Query::Undo`. It SHALL remain keyboard-focusable with `aria-disabled` when
unavailable so its hover/focus tooltip and accessible label can explain the
reason. A ready label SHALL include `Undo <operation> (Ctrl+Z)`. Activation
while unavailable MUST submit no command.

#### Scenario: No action explains disabled state
- **WHEN** the undo query reports Empty
- **THEN** the focusable button is aria-disabled, explains that there is nothing to undo, and dispatches nothing

#### Scenario: Ready copy names shortcut
- **WHEN** the undo query reports a ready copy
- **THEN** the button's accessible label and tooltip contain `Undo Copy (Ctrl+Z)`

#### Scenario: Busy queue blocks activation
- **WHEN** the undo query reports Busy
- **THEN** the button explains that file work must finish and activation submits no undo command
