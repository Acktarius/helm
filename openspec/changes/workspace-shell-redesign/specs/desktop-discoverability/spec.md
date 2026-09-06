## MODIFIED Requirements

### Requirement: Function-key bar is a live, hideable, active-pane surface
Desktop SHALL render a single global function-key bar along the bottom of the
shell that acts on the active pane. The bar SHALL present one accessible button
per command in the ordered roster: `view.open`, `file.edit`, `file.copy`,
`file.move`, `file.mkdir`, `file.trash`, `shell.open_terminal`, `palette.open`.
The visible compact titles SHALL be View, Edit, Copy, Move, New folder, Delete,
Terminal and Commands from a typed presentation map keyed by those command IDs.
Full accessible titles and tooltips SHALL include the live `Query::Commands`
registry title, and key-caps SHALL come only from its current bindings. For trash,
Delete SHALL be preferred when bound; otherwise another actual binding or an
empty cap SHALL be shown. The redesign MUST NOT change or remove F8, Delete,
Alt+F7 or any existing core chord. Find SHALL remain available in the toolbar;
the former bottom menu SHALL relocate to the toolbar's Settings control.
The bar SHALL be hideable
via the persisted `ui.fn_bar_hidden` preference. Every button SHALL dispatch
through the one workspace-wide `CoreCommandGateway`; the bar SHALL hold no
file-panel or registry domain state.

#### Scenario: Buttons carry live titles and key-caps
- **WHEN** the fn-bar renders with the default keymap loaded
- **THEN** each button shows its compact presentation title and a live binding cap, with the full registry title available accessibly; Find remains in the toolbar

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
The former fn-bar menu, relocated to the toolbar's Settings control, SHALL open Settings, Keyboard Help, and Themes through the same overlay routing helper the command palette uses, so an overlay-opening command behaves identically whether invoked from the palette, toolbar or fn-bar. The menu SHALL use an ordered command-id roster and derive each visible title from the live `Query::Commands` result rather than hardcoded labels. The `palette.open` button and menu items SHALL route through that helper rather than a bare command execute.

#### Scenario: Menu opens Settings like the palette does
- **WHEN** the user activates the menu button and chooses Settings
- **THEN** the same Settings overlay opens that the palette's Settings entry opens, via the shared routing helper

#### Scenario: Menu opens live Help
- **WHEN** the user chooses Keyboard Help from the relocated toolbar menu
- **THEN** the same Help dialog opens as the active keymap's `ui.help_open` command and its label comes from the live registry

#### Scenario: Palette button opens the palette overlay
- **WHEN** the user clicks the Ctrl+P (`palette.open`) button
- **THEN** the command palette overlay opens through the routing helper, not a bare command execute
