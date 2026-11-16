## ADDED Requirements

### Requirement: Favorites manager offers an import and export wizard
The desktop favorites manager SHALL provide Import… and Export… actions. Import SHALL let the user choose a source. Explorer Quick Access SHALL appear only on Windows. File sources SHALL take a path field with bounded local path completion and a "Use selected file" action that takes the file under the active pane's cursor or selection. Default configuration locations for the chosen source MAY be suggested only when the user opens that source, and SHALL NOT be read before the user confirms. The wizard SHALL ask for an encoding or variable values only when the preview reports them as needed. It SHALL show the preview through bounded windows, grouped by status, with counts, proposed group, label, target, quick-key slot and notes per candidate. Checkboxes SHALL exist only for selectable candidates. Import SHALL apply the current selection against the preview's store revision. Success SHALL show the number of favorites imported, with Undo. A revision conflict SHALL recompute the preview and keep the user's selections for candidates that are still selectable. Export SHALL let the user choose a format and destination path, and SHALL confirm before overwriting an existing file. After export it SHALL show what was dropped. Wizard errors SHALL appear next to their field or action and SHALL keep the user's inputs. Workspace chords SHALL NOT run behind the wizard, and Escape SHALL close it and return focus to the manager.

#### Scenario: Total Commander import with Undo
- **WHEN** the user imports a TC `wincmd.ini` fixture, deselects one new candidate and confirms
- **THEN** the manager lists the imported favorites in source order under their flattened groups, the deselected folder is absent, and Undo removes every imported favorite

#### Scenario: Explorer candidates start unselected
- **WHEN** the Explorer Quick Access source is previewed on Windows
- **THEN** every candidate shows that Windows does not report its pin state and none is selected until the user selects it

#### Scenario: Conflict keeps the user's choices
- **WHEN** another process changes favorites between preview and Import
- **THEN** the wizard reports the change, shows a recomputed preview with earlier selections kept where still valid, and imports nothing until the user confirms again
