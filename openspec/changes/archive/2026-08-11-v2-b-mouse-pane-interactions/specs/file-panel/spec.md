## MODIFIED Requirements

### Requirement: The mouse places the cursor
A plain single click on a row SHALL dispatch `cursor.to` with that row's view index; when the click lands in the inactive pane, the shell SHALL switch the active pane first because the index-addressed command acts on core's active pane. A Ctrl-click SHALL dispatch core's toggle-at-index selection command. A Shift-click SHALL dispatch core's inclusive range-to-index command, with Ctrl+Shift requesting additive range behavior. A double-click SHALL place the cursor and then dispatch `nav.enter`.

The frontend MUST forward the index and modifier intent but MUST NOT hold a range anchor, entry identity, cursor, or selection locally. Row DOM nodes SHALL be position-keyed, so a re-fetched window updates row contents without re-creating the nodes.

#### Scenario: Click places the cursor
- **WHEN** the user clicks a row in the active pane without a selection modifier
- **THEN** the cursor lands on that row and existing selection membership is unchanged

#### Scenario: Click in the inactive pane switches first
- **WHEN** the user clicks a row in the inactive pane
- **THEN** that pane becomes active before the corresponding cursor or selection command runs

#### Scenario: Ctrl-click toggles through core
- **WHEN** the user Ctrl-clicks a visible row
- **THEN** core reports the row's toggled selection state and the cursor on that row

#### Scenario: Shift-click selects through core
- **WHEN** the user Shift-clicks a visible row with a resolvable cursor anchor
- **THEN** core reports the inclusive range selected and the cursor on the clicked row

#### Scenario: Double-click enters the directory
- **WHEN** the user double-clicks a directory row
- **THEN** the pane navigates into it and the cursor lands on its first row

## ADDED Requirements

### Requirement: Tab labels activate opaque tabs
Each rendered tab label SHALL be an actionable native control that dispatches direct activation with the tab's opaque id. Its close action SHALL remain separately named and MUST NOT activate the tab before closing it.

#### Scenario: Click activates a background tab
- **WHEN** the user clicks a background tab label
- **THEN** core reports that tab and its owning pane active

#### Scenario: Close does not activate first
- **WHEN** the user clicks the close control on a background tab
- **THEN** that tab closes without first changing the active tab or active pane
