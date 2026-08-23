## ADDED Requirements

### Requirement: Function-key bar is a live, hideable, active-pane surface
Desktop SHALL render a single global function-key bar along the bottom of the
shell that acts on the active pane. The bar SHALL present one accessible button
per command in a fixed roster — F3 `view.open`, F4 `file.edit`, F5 `file.copy`,
F6 `file.move`, F7 `file.mkdir`, F8 `file.trash`, F9 `shell.open_terminal`,
Alt+F7 `find.start`, Ctrl+P `palette.open` — plus a right-end menu button.
Each button's visible label and key-cap SHALL be derived from the live
`Query::Commands` result (`title` and current `bindings`), never from hardcoded
text, so the bar cannot drift from the loaded keymap. The bar SHALL be hideable
via the persisted `ui.fn_bar_hidden` preference. Every button SHALL dispatch
through the one workspace-wide `CoreCommandGateway`; the bar SHALL hold no
file-panel or registry domain state.

#### Scenario: Buttons carry live titles and key-caps
- **WHEN** the fn-bar renders with the default keymap loaded
- **THEN** each button shows the command's registry `title` and its live binding key-cap (e.g. `F5` for `file.copy`, `Alt+F7` for `find.start`)

#### Scenario: A file-command button acts on the active pane
- **WHEN** the user focuses a pane and clicks the F5 (`file.copy`) button
- **THEN** the `file.copy` command is dispatched through the gateway against that active pane, identical to pressing F5

#### Scenario: Rebound key updates the cap without code change
- **WHEN** the loaded keymap binds a listed command to a different chord
- **THEN** the button's key-cap reflects that live binding rather than a compiled-in default

#### Scenario: Unbound command still renders and dispatches
- **WHEN** a listed command has no binding in the loaded keymap
- **THEN** its button renders the title with an empty key-cap and still dispatches the command by id on click

### Requirement: Function-key bar menu opens routed overlays
The fn-bar's right-end menu button SHALL open Settings, Help, and Themes through
the same overlay routing helper the command palette uses, so an overlay-opening
command behaves identically whether invoked from the palette or the fn-bar. The
`palette.open` button and menu items SHALL route through that helper rather than
a bare execute.

#### Scenario: Menu opens Settings like the palette does
- **WHEN** the user activates the menu button and chooses Settings
- **THEN** the same Settings overlay opens that the palette's Settings entry opens, via the shared routing helper

#### Scenario: Palette button opens the palette overlay
- **WHEN** the user clicks the Ctrl+P (`palette.open`) button
- **THEN** the command palette overlay opens through the routing helper, not a bare command execute
