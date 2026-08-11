## ADDED Requirements

### Requirement: Playwright covers real pointer and splitter interactions
The Linux real-webview suite SHALL drive row modifier clicks, background-tab activation, tab close propagation, pointer splitter drag, and keyboard splitter resize against a running desktop process. Tests SHALL assert core or persisted state for domain claims and DOM geometry/accessibility for presentation claims.

#### Scenario: Modifier clicks reach core state
- **WHEN** Playwright Ctrl-clicks and Shift-clicks fixture rows
- **THEN** a fresh core query reports the expected cursor and selected rows

#### Scenario: Tab close remains independent
- **WHEN** Playwright closes a background tab
- **THEN** the tab disappears while the prior active tab and pane remain active

#### Scenario: Splitter supports pointer and keyboard
- **WHEN** Playwright drags the separator and then resizes it with the keyboard
- **THEN** pane geometry and the separator's accessible current value change within bounds
