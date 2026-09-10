## MODIFIED Requirements

### Requirement: The mouse places the cursor
A plain single click on a row SHALL dispatch `cursor.to` with that row's view index; when the click lands in the inactive pane, the shell SHALL switch the active pane first because the index-addressed command acts on core's active pane. A Ctrl-click SHALL dispatch core's toggle-at-index selection command. A Shift-click SHALL dispatch core's inclusive range-to-index command, with Ctrl+Shift requesting additive range behavior. A double-click SHALL dispatch shared `file.activate` with the clicked row’s source identity, generation and view index so core validates the target and places its cursor coherently. It SHALL activate that one item exactly once, independent of marked batch sources. Checkbox, menu and active editor events SHALL NOT also activate the row.

Pointer hover alone MUST remain visually passive: it SHALL NOT add a row highlight or change the core cursor, selection, or active pane. Keyboard navigation MUST continue to show one unambiguous core cursor while the pointer remains over any row.

The frontend MUST forward the index and modifier intent but MUST NOT hold a range anchor, entry identity, cursor, selection, or input-modality state locally. Row DOM nodes SHALL be position-keyed, so a re-fetched window updates row contents without re-creating the nodes.

#### Scenario: Hover then keyboard navigation keeps one cursor
- **WHEN** the pointer remains over a non-cursor row and the user navigates with Arrow Up or Arrow Down
- **THEN** only the core-reported cursor row is visually marked as the cursor and the hovered row receives no separate highlight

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

#### Scenario: Double-click opens an ordinary file once
- **WHEN** an ordinary local file is double-clicked while other files are marked
- **THEN** only the clicked file is handed to its associated application once and unrelated marks remain

#### Scenario: Double-click launches a runnable file once
- **WHEN** a runnable file is double-clicked
- **THEN** shared activation launches that target once using platform rules
