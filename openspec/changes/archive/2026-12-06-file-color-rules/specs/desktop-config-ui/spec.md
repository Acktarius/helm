## MODIFIED Requirements

### Requirement: A Config UI overlay presents settings in named sections

The desktop shell SHALL provide a modal Config UI overlay presenting the user-configurable
surface in named sections — appearance, file colours, keymap, tools, version control, and general behavior. It SHALL follow the
shell's established overlay contract: a native modal dialog, dismissable by the same path every
other overlay uses, and it SHALL suppress workspace chords while open so a keystroke aimed at the
dialog cannot also drive the panes.

#### Scenario: The overlay opens and closes

- **WHEN** the Config UI is opened and then dismissed
- **THEN** it is modal while open, and after dismissal the workspace regains keyboard focus with
  no pending chord state left behind

#### Scenario: Sections are reachable

- **WHEN** the Config UI is open
- **THEN** each section can be selected, and selecting one shows that section's controls without
  closing the overlay

#### Scenario: Workspace chords do not leak while it is open

- **WHEN** a chord bound to a workspace command is pressed while the Config UI is open
- **THEN** that command does not execute

#### Scenario: File colours is a named section

- **WHEN** the Config UI is open
- **THEN** a File colours section is listed and selecting it shows the rule list without closing the overlay

### Requirement: Settings search navigates to existing controls
The sidebar search SHALL match existing setting labels and descriptive keywords case-insensitively across every section, including File colours. Results SHALL name their setting and section, support keyboard navigation, and select/mount/focus the destination control on activation. File colours SHALL be findable by its label, the plain synonyms "colour", "color", "highlight" and "colour by file type", and its store id `file-colors`. Search MUST NOT read or index stored private values, execute a workspace command, arm key capture or replace the Keymap command filter. Empty queries SHALL restore normal section navigation; no matches SHALL show a clear no-results message.

#### Scenario: Search reaches a setting by keyboard
- **WHEN** a user searches for icon size and activates its result
- **THEN** Appearance opens and the icon-size choice group receives visible focus without changing its value.

#### Scenario: Search reaches file colours by a synonym
- **WHEN** a user searches for "highlight" and activates the File colours result
- **THEN** the File colours section opens with focus on its rule list

#### Scenario: No result has a recovery path
- **WHEN** a search has no matching label or keyword
- **THEN** the UI shows no results and clearing the query restores the normal section view.

#### Scenario: Escape is handled locally first
- **WHEN** Escape is pressed with a nonempty settings query
- **THEN** the query clears without a workspace action; subsequent normal dismissal uses the modal lifecycle.

## ADDED Requirements

### Requirement: File colour rules are editable, reorderable and previewed in Settings
The File colours section SHALL list rules in evaluation order with a colour swatch, the rule name, a plain-words summary of its conditions and an on/off switch. It SHALL let the user add, edit, duplicate, delete and reorder rules with the keyboard alone (move up/down controls with accessible names). The edit form SHALL use plain labels (for example "Names or patterns", "Modified within", "Larger than"), offer only valid palette slots by name with a swatch, and state when an attribute is unknown on this platform. It SHALL show core validation as the user types: the message names the problem and a fix, and the form cannot save what core would reject. A live preview SHALL colour the active pane's currently visible rows through `FileColorPreview`, falling back to the synthetic Appearance sample when no pane window is available. Saving SHALL be explicit, SHALL show saved only after the store confirms, and SHALL keep the user's edits with the typed reason on failure or conflict, offering Reload from file. With no rules, the section SHALL explain the feature in one sentence and offer Add suggested rules from the example set. It SHALL offer Reset to default (no rules) after confirmation. When the stored file failed to load, the section SHALL show the error and refuse to overwrite the file unless the user chooses Replace with my edits.

#### Scenario: Reorder changes the winning rule in the preview
- **WHEN** the user moves a "Large files" rule above an "Archives" rule with the keyboard while a large zip is visible in the active pane
- **THEN** the preview colours that zip with the Large files slot before anything is saved

#### Scenario: Invalid input explains the fix
- **WHEN** the user types `10s` into "Modified within"
- **THEN** the field shows that the minimum is 1 minute with an example, and Save is unavailable until it is fixed

#### Scenario: Save failure keeps edits
- **WHEN** saving fails because the file changed on disk
- **THEN** the section keeps the unsaved edits, states the conflict, and offers Reload from file without claiming success

#### Scenario: Empty state offers suggested rules
- **WHEN** no rules exist and the user chooses Add suggested rules
- **THEN** the example rules appear as unsaved edits with a live preview, and nothing is written until Save
