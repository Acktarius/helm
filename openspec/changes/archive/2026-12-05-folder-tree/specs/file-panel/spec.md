## ADDED Requirements

### Requirement: A tab can show the folder tree in place of its file list
`tree.pane_toggle` SHALL switch the active tab to an in-pane tree rooted where its breadcrumb trail starts and revealing the tab's folder, and switch it back. The tab's folder route, history, cursor, selection and listing session SHALL be kept unchanged while the tree is shown, and leaving tree mode SHALL show the same listing without reading it again. The panel SHALL show a clear in-pane tree indicator and the target of `Enter` (the other pane). `tree.pane_toggle` SHALL be refused with a typed reason while the tab shows Find results or Branch View. In-pane tree mode SHALL NOT be saved in the session; a restored tab shows its file list. While the active pane's active tab shows an in-pane tree, that tree SHALL hold keyboard focus, so keys never act on the hidden file list: activating the pane or tab focuses it, `tree.focus` focuses it, and `tree.unfocus` from it (`Esc`, `Tab`) SHALL make the other pane active instead of handing keys to the hidden list.

#### Scenario: Toggle keeps the tab's state
- **WHEN** the left tab is in `/proj` with two selected files, `Ctrl+F8` is pressed twice
- **THEN** the tab shows its file list for `/proj` again with the same cursor and two selected files, and no new list call is made for `/proj`

#### Scenario: Keys never reach a hidden file list
- **WHEN** the left tab shows an in-pane tree with two selected files behind it, `Tab` is pressed, then the left pane is made active again and `F5` is pressed
- **THEN** `Tab` makes the right pane active, re-activating the left pane focuses its in-pane tree, and `F5` is refused with the tree-focus reason without queuing a job

#### Scenario: Enter opens in the other pane
- **WHEN** the left tab shows an in-pane tree and `Enter` is pressed on `/proj/docs`
- **THEN** the right pane opens `/proj/docs` and the left tab stays in tree mode

#### Scenario: Find results are not discarded
- **WHEN** the active tab shows Find results and `Ctrl+F8` is pressed
- **THEN** the command is refused with a typed reason and the Find results remain
