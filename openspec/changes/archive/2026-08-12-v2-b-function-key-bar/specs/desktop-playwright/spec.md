## ADDED Requirements

### Requirement: Real WebKit proves the function-key bar
The real-webview Playwright suite SHALL cover the function-key bar through the
product: that it renders buttons with live key-caps sourced from the registry,
that clicking a file-command button fires the mapped core command (observed via
its effect, not a mock), that the right-end menu button opens the routed
overlays, and that hiding the bar persists across a restart. Buttons SHALL be
located by stable test-ids.

#### Scenario: Bar renders live key-caps
- **WHEN** the desktop boots with the default keymap
- **THEN** the fn-bar shows buttons whose key-caps match the live bindings (e.g. `F5`, `Alt+F7`, `Ctrl+P`)

#### Scenario: Clicking a button fires the core command
- **WHEN** the test focuses a pane and clicks the F3 (`view.open`) button
- **THEN** the viewer surface opens, proving the core command was dispatched

#### Scenario: Menu button opens a routed overlay
- **WHEN** the test activates the menu button and chooses Settings
- **THEN** the Settings overlay opens through the same routing the palette uses

#### Scenario: Hidden state persists across restart
- **WHEN** the test hides the fn-bar and restarts the desktop
- **THEN** the bar is absent on the next launch, reflecting the persisted `ui.fn_bar_hidden`
