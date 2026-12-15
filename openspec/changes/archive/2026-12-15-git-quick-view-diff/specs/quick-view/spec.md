## ADDED Requirements

### Requirement: Quick View can preview a Git diff

When Git integration is enabled and the cursor is on a changed file in a local Git worktree, Quick View SHALL offer a diff mode showing the staged or unstaged diff, chosen by the user. Moving the cursor SHALL cancel outstanding diff work as for other previews. Files without changes SHALL show the normal preview.

#### Scenario: Toggle to diff mode

- **WHEN** Quick View is on a modified file and the user selects the unstaged diff mode
- **THEN** the inactive pane shows the diff windows for that file instead of its content

#### Scenario: Git disabled

- **WHEN** Git integration is disabled
- **THEN** the diff mode is unavailable and Quick View shows the normal preview
