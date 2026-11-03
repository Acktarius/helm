## ADDED Requirements

### Requirement: The pane renders the parent entry and activates it as navigation
The panel SHALL render the parent entry as the first row of a non-root
directory, drawn with the reference's up-arrow glyph in the icon column and
`..` as its name, with the Ext, Size and Modified columns empty so it does not
read like a directory whose size has not been computed. It SHALL carry no
selection checkbox. Activating it — by Enter, by double-click, or by whatever
route activates any other row — SHALL navigate to the parent directory, the
same operation `nav.parent` performs, dispatched through the one command
gateway. The cursor SHALL be able to rest on it, so keyboard navigation reaches
it exactly as it reaches content rows. The panel SHALL identify it by the wire
flag, never by its name.

#### Scenario: Clicking or pressing Enter goes up one level
- **WHEN** the cursor is on the parent entry and the user presses Enter, or double-clicks the row
- **THEN** the pane navigates to the parent directory through the existing gateway, identically to invoking `nav.parent`

#### Scenario: Keyboard reaches it like any other row
- **WHEN** the cursor is on the first content row and the user presses Up
- **THEN** the cursor moves onto the parent entry rather than stopping at the top of the content

#### Scenario: Entering a folder starts on the parent entry
- **WHEN** the user enters a non-root directory
- **THEN** once its listing settles the cursor rests on the parent entry, as in Total Commander; in a root directory it rests on the first content row

#### Scenario: It is drawn as navigation, not as a directory
- **WHEN** a non-root directory is rendered
- **THEN** the first row shows the up-arrow glyph and `..` with empty Ext, Size and Modified cells and no selection checkbox

### Requirement: The parent entry is never a target
The panel SHALL exclude the parent entry from every operation that acts on
entries. It SHALL NOT be selectable individually, SHALL NOT be included by
select-all or by a range selection that spans it, SHALL NOT be a drag source,
and SHALL NOT be a target of any file operation. The pane footer's item count
and selected-size totals SHALL exclude it. Find results SHALL NOT contain it:
`find-files` embeds the same window shape, and a hit is a path the walk found.

#### Scenario: Select-all leaves it out
- **WHEN** the user invokes select-all in a non-root directory
- **THEN** every content entry is selected and the parent entry is not, and the footer's count reflects the content entries only

#### Scenario: A range selection spanning it skips it
- **WHEN** the user extends a selection from the parent entry's position across content rows
- **THEN** the resulting selection contains content entries only

#### Scenario: A file operation cannot address it
- **WHEN** a file operation is invoked with the cursor on the parent entry and nothing selected
- **THEN** the operation does not run against the parent directory and the user is told there is nothing to act on

#### Scenario: Find results carry no parent entry
- **WHEN** a find session returns hits
- **THEN** no returned row reports the parent-entry flag
