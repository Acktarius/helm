## ADDED Requirements

### Requirement: Real WebKit proves live-keymap Help
The Linux real-webview suite SHALL open Keyboard Help in the exact packaged release process and prove it is a complete, searchable projection of the active command registry. The suite MUST use production chords and visible controls, MUST NOT call application internals, and SHALL prove a binding changed through the real Config UI appears after Help is reopened.

#### Scenario: F1 exposes complete live bindings
- **WHEN** the suite focuses a pane, presses F1, and compares Help with the command palette or registry surface
- **THEN** every command is represented, `F5` search finds Copy, alternate chords and `Unbound` are honest, and the search field is focused

#### Scenario: Real rebind updates Help
- **WHEN** the suite rebinds a suitable command through the Config UI and reopens Help
- **THEN** searching the new chord shows that command and the old chord is no longer presented for it

#### Scenario: Escape restores the exact pane
- **WHEN** Help is dismissed with Escape after opening from a pane list
- **THEN** the dialog is absent and that originating list owns focus

### Requirement: V2-b daily workflow is accepted through pointer and keyboard paths
The packaged-WebKit suite SHALL run two isolated chained workflows covering navigate → filter → select → copy → rename → view → find. In the pointer workflow, every navigation and action choice MUST use a visible pointer surface; text entry MAY use normal field input but no shortcut or action key. In the keyboard workflow, no pointer action is permitted. Each workflow SHALL assert durable filesystem bytes and visible viewer and find outcomes rather than only control visibility.

#### Scenario: Pointer-driven workflow completes
- **WHEN** the suite uses rows, filters, context actions, function-key controls, prompts, viewer controls, and find controls without shortcut or action keys
- **THEN** the selected fixture is copied to the navigated destination, renamed as intended, viewed with matching content, and found through visible results

#### Scenario: Keyboard-only workflow completes
- **WHEN** the suite performs the same workflow using only focus, chords, navigation keys, and typed field input
- **THEN** the isolated fixture reaches the same durable and visible outcomes without a pointer action

#### Scenario: Discoverability surfaces cover every command
- **WHEN** the final V2-b suite compares registered commands with palette and Help entries and exercises fn-bar and context surfaces
- **THEN** every registered command is discoverable through at least palette and Help while common file actions remain reachable through their additional mouse surfaces
