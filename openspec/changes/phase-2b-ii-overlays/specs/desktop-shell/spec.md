## ADDED Requirements

### Requirement: Shell opens overlays for UI entry-point commands

After a successful execute of `palette.open` or `nav.history_list`, the
desktop shell SHALL open the corresponding overlay. After a name-needed
outcome for `hotlist.go`, the shell SHALL open the hotlist picker rather than
the generic name prompt.

#### Scenario: Successful palette.open opens palette UI

- **WHEN** `palette.open` executes successfully in the desktop shell
- **THEN** the command palette overlay is shown

#### Scenario: hotlist.go name-needed opens hotlist picker

- **WHEN** the shell would otherwise prompt for a name for `hotlist.go`
- **THEN** it shows the hotlist overlay instead of the generic name prompt
