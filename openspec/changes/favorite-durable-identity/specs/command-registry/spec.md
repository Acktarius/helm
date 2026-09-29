## ADDED Requirements

### Requirement: Relocation confirmation is a shared command
The registry SHALL expose `hotlist.relocate` with a frozen argument schema: favorite ID, relocation token, choice, and expected favorites revision. It SHALL have no default key binding. It SHALL be available only while its workspace holds an unexpired relocation offer for that favorite, and availability metadata SHALL explain why it is unavailable otherwise. It SHALL be discoverable with favorites, moved, renamed and relocate wording. Every frontend and the CLI SHALL confirm relocation through this command's shared dispatch.

#### Scenario: No pending offer
- **WHEN** `hotlist.relocate` is dispatched for a favorite that has no unexpired offer
- **THEN** it returns typed unavailability and changes neither the store nor any pane

#### Scenario: Headless confirmation
- **WHEN** the CLI dispatches `hotlist.relocate` with a valid token and the update-and-open choice
- **THEN** the favorite's target changes through the revision-checked edit, and the captured tab lists the new folder
