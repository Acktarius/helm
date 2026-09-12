## ADDED Requirements

### Requirement: Folder Properties targets the captured folder

When Properties is invoked from a pane's folder context rather than from the chosen set, Helm SHALL target the captured folder itself.

- **Routing:** it SHALL apply the same system-dialog-or-fallback routing rules to that single folder.
- **Marks:** it SHALL NOT include, replace or clear marked files.
- **Staleness:** if the captured folder is stale when Properties runs, because the tab, directory or listing source changed, Helm SHALL refuse with a reason instead of opening Properties for whatever the pane now shows.

#### Scenario: Marks do not redirect folder Properties
- **WHEN** files are marked and Properties is chosen from the pane background menu
- **THEN** the Properties request names the current folder, and the marks remain unchanged

#### Scenario: Stale folder Properties refuses
- **WHEN** the pane navigates to another directory between opening the background menu and choosing Properties
- **THEN** no Properties dialog opens for either directory, and a stale-context reason is shown
