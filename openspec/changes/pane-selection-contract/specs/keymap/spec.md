## ADDED Requirements

### Requirement: Default Shift navigation extends file selection

The default keymap SHALL bind Shift+Up/Down/PageUp/PageDown/Home/End and their Ctrl+Shift additive variants to core range commands in pane context. Text inputs and viewers that own those keys SHALL retain their own input behavior. Existing Insert, Space, pattern, Ctrl+A and user override semantics SHALL remain available.

#### Scenario: Default map drives ranges
- **WHEN** the default map resolves Shift+PageDown in a focused pane
- **THEN** core receives anchored page-range intent with the current viewport capacity

#### Scenario: Text input owns the key
- **WHEN** Shift+Home is pressed in an editing input
- **THEN** text is selected in that input and no file-selection command is dispatched
