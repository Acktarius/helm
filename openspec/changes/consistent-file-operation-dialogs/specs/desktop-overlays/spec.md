## ADDED Requirements

### Requirement: Consistent file operation dialogs
The desktop SHALL show file operation argument prompts as centered modal dialogs above the workspace. They SHALL share a heading, legible controls, visible keyboard focus and grouped actions with transfer and delete dialogs. Running operations SHALL remain in the activity area.

#### Scenario: Preserve the listing
- **WHEN** a user opens a new file, folder, archive, link, attribute, split, combine or pattern prompt
- **THEN** the listings retain their dimensions and Escape cancels the prompt without dispatching the operation

#### Scenario: Review the output
- **WHEN** a user edits an archive name, changes its format or edits a single link name
- **THEN** the preview reflects the resulting name in the destination folder
- **AND** the source selection or link target stays distinguishable from the output

#### Scenario: Inspect options on a short screen
- **WHEN** the user reveals archive options on a short screen
- **THEN** the controls and confirmation remain reachable by keyboard without horizontal scrolling
