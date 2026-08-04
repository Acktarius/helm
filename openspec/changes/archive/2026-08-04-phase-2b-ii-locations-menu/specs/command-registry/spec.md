## MODIFIED Requirements

### Requirement: Drive menu is not permanently unwired

The product path for Alt+F1/F2 SHALL use a frontend-rendered locations menu
fed by `Query::Locations` (or equivalent list) and `locations.open`.
`panel.drive_menu` SHALL be wired as a successful UI entry-point no-op so the
desktop can open that menu after execute; it MUST NOT remain permanently
`CommandNotWired`.

#### Scenario: Locations open is wired

- **WHEN** `locations.open` is dispatched with a valid id against a workspace
- **THEN** it does not return `CommandNotWired`

#### Scenario: panel.drive_menu is wired as entry-point

- **WHEN** `panel.drive_menu` is dispatched with a valid pane on a live
  workspace
- **THEN** it does not return `CommandNotWired`
