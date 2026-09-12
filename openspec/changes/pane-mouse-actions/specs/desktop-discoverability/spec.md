## ADDED Requirements

### Requirement: Pane background exposes a folder-scoped context menu

The desktop SHALL open a folder context menu when the user right-clicks pane background, meaning space that belongs to no file row, including an empty pane.

- **Actions:** its roster SHALL contain only folder actions: Paste, New Folder, New File, Refresh, Sort By and folder Properties. It SHALL NOT contain row actions.
- **Registry:** titles and shortcut hints SHALL come from the current `Query::Commands` result, following the same omission and unbound-hint rules as the file-row menu.
- **Captured folder:** the menu SHALL act on the folder scope captured when it opened, and SHALL re-validate that scope before running any action.
- **Unavailable actions:** an action that cannot run SHALL be shown disabled with a visible reason.
- **Keyboard and dismissal:** the menu SHALL follow the existing context-menu keyboard, viewport and dismissal conventions.

#### Scenario: Background right-click opens folder actions only
- **WHEN** the user right-clicks blank space below the last row while files are marked
- **THEN** a menu opens that offers folder actions for the current folder, no row actions appear, and the marks are unchanged

#### Scenario: Unavailable action explains itself
- **WHEN** a folder action cannot currently run
- **THEN** it is shown disabled with a reason instead of being hidden or failing silently

#### Scenario: Stale folder menu refuses
- **WHEN** the pane navigates after the folder menu opened and an action is then chosen
- **THEN** the action is refused with a visible reason and nothing runs against the new folder
