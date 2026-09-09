## ADDED Requirements

### Requirement: Enter activates the current pane item

The default pane Enter binding SHALL dispatch `file.activate` for the current row. Explicit navigation-only bindings, including Ctrl+PageDown, SHALL retain `nav.enter` semantics. Text inputs, dialogs, viewers and rename editors that own Enter SHALL consume it without also activating a pane item. User keymap overrides SHALL remain authoritative.

#### Scenario: Enter and double-click agree
- **WHEN** the same ordinary file is current and Enter is pressed in pane context
- **THEN** the same single-target activation used by double-click runs once

#### Scenario: Editor owns Enter
- **WHEN** Enter is pressed while a filename editor owns input
- **THEN** only the edit action runs and no file activation occurs
