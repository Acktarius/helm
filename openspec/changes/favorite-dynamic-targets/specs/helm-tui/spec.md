## ADDED Requirements

### Requirement: Terminal favorites present dynamic targets through shared contracts
The terminal Favorites & folders picker and manager SHALL show dynamic favorites with their canonical template and a dynamic marker. The selected row SHALL show the no-I/O resolved path. File-system favorites SHALL resolve only through an explicit show-target action or activation, and a pending resolution SHALL be cancellable. Enter SHALL send the displayed expected destination, and a resolution-changed result SHALL be reported without navigating. Typed errors SHALL be shown in text. Creatable missing folders SHALL be confirmed through the TUI's name prompt and confirmation path. That path SHALL dispatch the confirmed create-missing-folder command, and cancellation SHALL create nothing. The manager SHALL support the Dynamic target type with native-variable conversion and typed validation errors. The TUI SHALL NOT parse templates or resolve targets itself.

#### Scenario: Terminal shows the resolved date folder
- **WHEN** a date-template favorite is selected in the terminal picker
- **THEN** its resolved path is visible before Enter and Enter opens that folder

#### Scenario: Terminal create requires the prompt
- **WHEN** a creatable missing templated folder is reported and the user answers no at the confirmation prompt
- **THEN** no folder is created and the pane is unchanged
