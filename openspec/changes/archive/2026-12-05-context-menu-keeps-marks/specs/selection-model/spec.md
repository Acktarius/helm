## MODIFIED Requirements

### Requirement: Context selection matches the pointed target

Opening an item context menu SHALL resolve the target under a coherent source identity/generation snapshot in core and SHALL NOT change any mark, including hidden marks. A pointer invocation SHALL place the cursor on the pointed row. When the pointed row is marked, the menu's actions SHALL act on every mark. When the pointed row is unmarked, the menu's actions SHALL act on that row alone while the marks stay as they were. A keyboard invocation SHALL act on the marks when any exist, otherwise on the cursor row. The action scope SHALL be captured and displayed before execution, and a dialog opened from the menu SHALL keep the target it captured after the menu closes. The single-row target SHALL end when the menu closes, by an action or a dismissal; afterwards commands act on the marks again. A stale target or changed selection/context while the menu is open SHALL close or refuse the action without submitting work. Synthetic parent rows SHALL expose only applicable navigation/folder actions, SHALL never become marked and SHALL leave the marks unchanged.

#### Scenario: Marked target retains the batch
- **WHEN** alpha and charlie are marked and charlie is right-clicked
- **THEN** the menu identifies two selected items and Copy acts on exactly alpha and charlie

#### Scenario: Unmarked target becomes the sole target
- **WHEN** alpha and a filtered-out charlie are marked and unmarked echo is right-clicked and Copy is chosen
- **THEN** the menu identifies echo, Copy affects echo alone, and alpha and charlie stay marked while echo is not marked

#### Scenario: Dismissing the menu leaves the selection as it was
- **WHEN** alpha and charlie are marked, unmarked echo is right-clicked and the menu is dismissed with Esc
- **THEN** alpha and charlie are still marked, echo is not, the cursor is on echo, and a following Copy acts on alpha and charlie

#### Scenario: Dialog keeps the pointed row
- **WHEN** alpha is marked, unmarked echo is right-clicked, a dialog-backed action is chosen and the dialog is confirmed after the menu closed
- **THEN** the action affects echo alone and alpha stays marked

#### Scenario: Keyboard menu acts on the marks
- **WHEN** alpha and charlie are marked, the cursor is on unmarked echo and the keyboard context menu opens
- **THEN** the menu identifies two selected items and Copy acts on alpha and charlie

#### Scenario: Parent row leaves marks alone
- **WHEN** alpha is marked and the synthetic parent row is right-clicked
- **THEN** alpha stays marked and only navigation/folder actions are offered

#### Scenario: Stale menu cannot operate on replacement
- **WHEN** the listing session, target or selection changes before the menu action is chosen
- **THEN** the old action closes or refuses without affecting the replacement or newer selected set
