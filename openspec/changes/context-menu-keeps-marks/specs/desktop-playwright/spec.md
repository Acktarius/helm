## ADDED Requirements

### Requirement: Real WebKit proves right-click keeps marks
The real-webview Playwright suite SHALL mark fixture rows, right-click a different unmarked row, run a menu action, and prove through observable product effects that the action targeted only the right-clicked row and that the marked rows remain marked while the right-clicked row never shows as marked.

#### Scenario: Right-click on an unmarked row leaves marks alone
- **WHEN** Playwright marks two fixture rows, right-clicks a third unmarked row and activates a row action
- **THEN** the action's effect concerns only the third row, the two rows still render as marked, and the third row does not render as marked
