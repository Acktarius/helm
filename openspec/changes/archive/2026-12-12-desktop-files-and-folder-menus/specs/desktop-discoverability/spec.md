## MODIFIED Requirements

### Requirement: Pane background exposes a folder-scoped context menu

The desktop SHALL open a folder context menu when the user right-clicks pane background, meaning space that belongs to no file row, including an empty pane. The pane’s folder actions button and right-clicks on the current breadcrumb or footer SHALL open the same menu.

- **Actions:** its roster SHALL contain only folder actions: Paste, New Folder, New File, Add Favorite, Refresh, Sort By and folder Properties. It SHALL NOT contain row actions.
- **Registry:** titles and shortcut hints SHALL come from the current `Query::Commands` result, following the same omission and unbound-hint rules as the file-row menu.
- **Captured folder:** the menu SHALL act on the folder scope captured when it opened, and SHALL re-validate that scope before running any action.
- **Unavailable actions:** an action the desktop already knows cannot run when the menu opens — for example Paste while the clipboard is busy — SHALL be shown disabled with a visible reason. An action whose failure is only knowable once attempted SHALL stay enabled and report that failure through the normal error path, matching the file-row menu.
- **Keyboard and dismissal:** the menu SHALL follow the existing context-menu keyboard, viewport and dismissal conventions.

#### Scenario: Background right-click opens folder actions only
- **WHEN** the user right-clicks blank space below the last row while files are marked
- **THEN** a menu opens that offers folder actions for the current folder, no row actions appear, and the marks are unchanged

#### Scenario: Unavailable action explains itself
- **WHEN** a folder action is already known to be unavailable as the menu opens
- **THEN** it is shown disabled with a reason instead of being hidden or failing silently

#### Scenario: Stale folder menu refuses
- **WHEN** the pane navigates after the folder menu opened and an action is then chosen
- **THEN** the action is refused with a visible reason and nothing runs against the new folder

#### Scenario: A full pane has no blank space
- **WHEN** a user opens folder actions from a full inactive pane
- **THEN** the pane becomes active and the captured folder menu opens without changing the cursor or marks
