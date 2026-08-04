## MODIFIED Requirements

### Requirement: Shell opens overlays for UI entry-point commands

The desktop shell SHALL open the corresponding overlay after a successful
execute of `palette.open`, `nav.history_list`, or `panel.drive_menu`. After a
name-needed outcome for `hotlist.go`, the shell SHALL open the hotlist picker
rather than the generic name prompt. For `panel.drive_menu`, the shell MUST
use the execute `pane` argument when present (Alt+F1 left / Alt+F2 right) and
MUST fall back to the workspace `active_side` when pane is omitted.

#### Scenario: Successful palette.open opens palette UI

- **WHEN** `palette.open` executes successfully in the desktop shell
- **THEN** the command palette overlay is shown

#### Scenario: hotlist.go name-needed opens hotlist picker

- **WHEN** the shell would otherwise prompt for a name for `hotlist.go`
- **THEN** it shows the hotlist overlay instead of the generic name prompt

#### Scenario: Successful panel.drive_menu opens locations UI

- **WHEN** `panel.drive_menu` executes successfully with `pane=right`
- **THEN** the locations overlay is shown targeting the right pane
