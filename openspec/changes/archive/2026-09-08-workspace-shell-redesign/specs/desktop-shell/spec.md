## ADDED Requirements

### Requirement: Main workspace frame matches the approved reference
The desktop SHALL reproduce the app-owned toolbar, pane frame, activity strip and shortcut bar from the approved images under the visual contract. Toolbar groups SHALL expose back/forward/up, Locations, New folder, Quick view, Find files and Settings using existing commands and overlay routes. OS window decorations SHALL remain native; prototype captions and painted window controls MUST NOT ship.

#### Scenario: Both canonical workspace themes match
- **WHEN** the fixture opens in Daylight or Night at the reference frame
- **THEN** every app-owned region passes visual comparison and contains working controls rather than screenshot artwork.

#### Scenario: Toolbar action follows active context
- **WHEN** the right pane is focused and the toolbar's New folder action is confirmed
- **THEN** the registered action creates the directory in the right pane through the existing gateway.

#### Scenario: Overlay entries remain available without the bottom bar
- **WHEN** fn_bar_hidden is true
- **THEN** toolbar Settings, Help/Themes menu and Find remain reachable and open through the shared overlay helper.

### Requirement: New shell controls use the single command gateway
Every new toolbar or activity command activation SHALL go through the existing workspace-wide CoreCommandGateway or its approved job/overlay adapter. Call-site inventory and addressed serialization guarantees SHALL cover the new controls. No local component SHALL own core selection, tab, job or keymap truth.

#### Scenario: Concurrent pane action cannot redirect a toolbar operation
- **WHEN** a toolbar invocation overlaps a pane-context change
- **THEN** the existing serialized gateway preserves the intended operation context and a product test asserts the correct pane's side effect.

## MODIFIED Requirements

### Requirement: The shell renders and applies the function-key bar without owning its domain
The shell SHALL position the function-key bar within the app chrome (below the
progress strip, above the status bar) and SHALL apply the persisted
`ui.fn_bar_hidden` preference to show or hide it, reading it at startup before
first render the same way the persisted split ratio is applied. The shell SHALL
route every fn-bar dispatch through the one workspace-wide `CoreCommandGateway`
and SHALL register those call sites in the command-boundary inventory. The shell
SHALL NOT move file-panel, registry, or keymap domain state into the bar; full accessible command titles and key bindings come from `Query::Commands`, while the typed compact presentation-title map follows desktop-discoverability.

#### Scenario: Bar is hidden when the preference is set
- **WHEN** the shell starts with `ui.fn_bar_hidden = true` in settings
- **THEN** the shell renders no function-key bar and the rest of the chrome lays out as if the bar were absent

#### Scenario: Bar dispatches only through the gateway
- **WHEN** any fn-bar button is activated
- **THEN** the command is dispatched via the `CoreCommandGateway`, and every such call site is present in the command-boundary inventory
