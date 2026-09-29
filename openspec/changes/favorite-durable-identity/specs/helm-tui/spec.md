## ADDED Requirements

### Requirement: Terminal favorites show health and confirm relocation through core
The terminal Favorites picker and manager SHALL render the shared recorded health and identity status in compact text that does not rely on color alone. When an explicit open returns a relocation offer, the TUI SHALL show the full candidate path with Update and open, Open once and Cancel, and SHALL confirm through `hotlist.relocate`. Every other resolution outcome SHALL be shown with its own message and no update action. The TUI SHALL NOT probe folders, capture identities or maintain its own health records.

#### Scenario: Terminal relocation uses the shared command
- **WHEN** a missing favorite with a renamed folder is opened in the TUI and Update and open is chosen
- **THEN** the shared command updates the favorite, the addressed pane lists the new folder, and a fresh CLI query shows the same target

#### Scenario: Terminal health is text
- **WHEN** a favorite's latest recorded outcome is a failure
- **THEN** its row shows the cause and day in text rather than only a color change
