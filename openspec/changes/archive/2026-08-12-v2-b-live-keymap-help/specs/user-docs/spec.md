## ADDED Requirements

### Requirement: User docs explain live Keyboard Help and V2-b input coverage
The user guide and desktop-running documentation SHALL explain that F1 opens a searchable reference generated from the active command registry and keymap, including alternate and unbound commands, and that bindings changed in Settings appear after reopening Help. The V2 plan SHALL mark Help and final pointer and keyboard acceptance complete only after the exact packaged-WebKit product loop passes.

#### Scenario: User finds current shortcuts without static drift
- **WHEN** a user reads the desktop help documentation
- **THEN** it directs them to F1 and states that Help reflects the active keymap rather than a compiled shortcut table

#### Scenario: V2-b status names executed evidence
- **WHEN** the final product loop is green
- **THEN** the V2 plan records the packaged pointer and keyboard workflow outcomes and marks V2-b complete
