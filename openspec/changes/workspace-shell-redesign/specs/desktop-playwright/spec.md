## ADDED Requirements

### Requirement: Workspace redesign is accepted visually and through real workflows
The existing Linux real-Tauri/WebKitGTK suite SHALL capture all canonical views and required supplemental states from VISUAL-CONTRACT.md using the current exact instrumented build. It SHALL retain region-by-region comparisons against immutable concept hashes and record accepted-render goldens only after fidelity acceptance. Full acceptance SHALL also execute pointer-only and keyboard-only navigation, filter, selection, copy, settings and queue workflows against isolated fixtures and assert actual file/stored-state outcomes.

#### Scenario: A complete redesign has visual and functional evidence
- **WHEN** the final shell change is marked complete
- **THEN** Daylight, Night and Settings-in-context have passing region verdicts and the real workflows have matching file/settings outcomes.

#### Scenario: Stale binary cannot produce acceptance
- **WHEN** the selected desktop binary lacks the current built frontend
- **THEN** the acceptance run fails before approving screenshots.

#### Scenario: Native platform coverage remains honest
- **WHEN** Linux was run but Windows/macOS runtime access is unavailable
- **THEN** the report states Linux runtime results and separately identifies unverified target-platform runtime checks.

## MODIFIED Requirements

### Requirement: Real WebKit proves the function-key bar
The real-webview Playwright suite SHALL cover the function-key bar through the
product: that it renders buttons with live key-caps sourced from the registry,
that clicking a file-command button fires the mapped core command (observed via
its effect, not a mock), that the relocated toolbar Settings menu opens the routed
overlays even with the bottom bar hidden, and that hiding the bar persists across a restart. Buttons SHALL be
located by stable test-ids.

#### Scenario: Bar renders live key-caps
- **WHEN** the desktop boots with the default keymap
- **THEN** the fn-bar shows buttons whose key-caps match the live bindings (e.g. `F5`, `Delete` when bound, `Ctrl+P`)

#### Scenario: Clicking a button fires the core command
- **WHEN** the test focuses a pane and clicks the F3 (`view.open`) button
- **THEN** the viewer surface opens, proving the core command was dispatched

#### Scenario: Menu button opens a routed overlay
- **WHEN** the test activates the relocated toolbar menu button and chooses Settings
- **THEN** the Settings overlay opens through the same routing the palette uses

#### Scenario: Hidden state persists across restart
- **WHEN** the test hides the fn-bar and restarts the desktop
- **THEN** the bar is absent on the next launch, reflecting the persisted `ui.fn_bar_hidden`
