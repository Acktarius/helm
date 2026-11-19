## ADDED Requirements

### Requirement: Delete confirmation action navigation

Trash and permanent-delete confirmations SHALL support Left/Right navigation
through their enabled action buttons in display order, wrapping at either end.
From initial dialog or target-list focus, navigation SHALL start relative to
the default Delete action. Moving focus SHALL perform no file operation and
SHALL NOT reach workspace shortcuts. Enter on a focused button SHALL activate
that action exactly once. Tab, Escape cancellation and vertical target-list
scrolling SHALL retain their native behavior.

#### Scenario: F8 reaches permanent delete and Cancel by arrow

- **WHEN** a trash confirmation opens and the user presses Left twice
- **THEN** focus moves first to Delete permanently and then to Cancel, with no
  job submitted or target changed
- **AND** Enter on Cancel dismisses the prompt without deleting anything

#### Scenario: Arrow-selected destructive action matches Enter

- **WHEN** the user chooses an action with Left/Right and presses Enter
- **THEN** only that action runs, with the same target and staleness protection
  as clicking its button

#### Scenario: Permanent-delete prompt has only its own actions

- **WHEN** a permanent-delete confirmation opens and the user uses Left/Right
- **THEN** focus cycles only between Cancel and Delete
