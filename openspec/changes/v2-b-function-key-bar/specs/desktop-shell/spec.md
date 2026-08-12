## ADDED Requirements

### Requirement: The shell renders and applies the function-key bar without owning its domain
The shell SHALL position the function-key bar within the app chrome (below the
progress strip, above the status bar) and SHALL apply the persisted
`ui.fn_bar_hidden` preference to show or hide it, reading it at startup before
first render the same way the persisted split ratio is applied. The shell SHALL
route every fn-bar dispatch through the one workspace-wide `CoreCommandGateway`
and SHALL register those call sites in the command-boundary inventory. The shell
SHALL NOT move file-panel, registry, or keymap domain state into the bar; button
labels and bindings come from `Query::Commands`.

#### Scenario: Bar is hidden when the preference is set
- **WHEN** the shell starts with `ui.fn_bar_hidden = true` in settings
- **THEN** the shell renders no function-key bar and the rest of the chrome lays out as if the bar were absent

#### Scenario: Bar dispatches only through the gateway
- **WHEN** any fn-bar button is activated
- **THEN** the command is dispatched via the `CoreCommandGateway`, and every such call site is present in the command-boundary inventory
