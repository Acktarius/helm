## ADDED Requirements

### Requirement: A tab can show the folder tree in place of its file list
`tree.pane_toggle` SHALL switch the active tab to an in-pane tree rooted where its breadcrumb trail starts and revealing the tab's folder, and switch it back. The tab's folder route, history, cursor, selection and listing session SHALL be kept unchanged while the tree is shown, and leaving tree mode SHALL show the same listing without reading it again. The panel SHALL show a clear in-pane tree indicator and the target of `Enter` (the other pane). `tree.pane_toggle` SHALL be refused with a typed reason while the tab shows Find results or Branch View. In-pane tree mode SHALL NOT be saved in the session; a restored tab shows its file list.

#### Scenario: Toggle keeps the tab's state
- **WHEN** the left tab is in `/proj` with two selected files, `Ctrl+F8` is pressed twice
- **THEN** the tab shows its file list for `/proj` again with the same cursor and two selected files, and no new list call is made for `/proj`

#### Scenario: Enter opens in the other pane
- **WHEN** the left tab shows an in-pane tree and `Enter` is pressed on `/proj/docs`
- **THEN** the right pane opens `/proj/docs` and the left tab stays in tree mode

#### Scenario: Find results are not discarded
- **WHEN** the active tab shows Find results and `Ctrl+F8` is pressed
- **THEN** the command is refused with a typed reason and the Find results remain
