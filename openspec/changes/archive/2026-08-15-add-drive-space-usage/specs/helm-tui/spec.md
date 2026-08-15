## ADDED Requirements

### Requirement: The TUI exposes the shared locations picker

The TUI SHALL open a bounded locations picker after the layered keymap resolves `panel.drive_menu`, using the command's pane argument as the target. Rows MUST come from `Query::Locations`, show location kind, root, and honest capacity text, and support arrow-key selection, Enter to dispatch `locations.open`, and Escape to return without navigation. Known capacity SHALL state available and total space; absent capacity SHALL be shown as unknown. The TUI MUST NOT enumerate drives or calculate capacity itself.

#### Scenario: Alt+F1 opens queried left-pane locations
- **WHEN** Alt+F1 resolves to `panel.drive_menu` with `pane=left`
- **THEN** the TUI shows bounded `Query::Locations` rows targeted at the left pane

#### Scenario: Capacity text comes from wire bytes
- **WHEN** a queried location has known total and available bytes
- **THEN** the row shows both values in human-readable capacity text

#### Scenario: Enter opens selected location
- **WHEN** the user selects a location and presses Enter
- **THEN** `locations.open` runs with that location id and the stored target pane, then normal browse resumes

#### Scenario: Escape cancels picker
- **WHEN** the locations picker owns input and the user presses Escape
- **THEN** normal browse resumes without a location-open command
