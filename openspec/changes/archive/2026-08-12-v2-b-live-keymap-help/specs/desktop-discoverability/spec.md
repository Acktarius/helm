## ADDED Requirements

### Requirement: Keyboard Help projects the complete live keymap
The desktop SHALL render a dedicated read-only Keyboard Help dialog from a fresh full `Query::Commands` result on every open. It MUST show every command's live title, stable id, category, and every active binding; commands with no binding SHALL remain visible as `Unbound`. It MUST NOT execute commands or contain a separately authored command/binding catalog.

#### Scenario: Every registered command is represented
- **WHEN** Help opens with the active registry loaded
- **THEN** its command id set equals the registry's command id set and every row displays the current bindings or `Unbound`

#### Scenario: Reopened Help reflects a real rebind
- **WHEN** the user changes a binding through the Config UI, closes it, and reopens Help
- **THEN** Help displays the new chord and no longer teaches the displaced mapping

### Requirement: Help search matches what the reference displays
The Help search SHALL apply case-insensitive, trimmed, all-token matching across command title, id, category, and every current binding. An empty query SHALL show all commands in deterministic registry order within stable category groups. The dialog SHALL expose a labelled search field, polite result count, semantic group/list structure, explicit loading/error/no-results states, and an always-reachable Close control.

#### Scenario: A live chord finds its command
- **WHEN** the user searches for `F5` or an alternate chord such as `Ctrl+PgUp`
- **THEN** Help shows each command carrying that live binding even though bindings are not part of core's title/id fuzzy query

#### Scenario: Multiple tokens narrow across fields
- **WHEN** the user enters multiple tokens that occur across a command's title, id, category, or bindings
- **THEN** the command remains only when every token matches at least one displayed field

#### Scenario: No matches remain operable
- **WHEN** no command matches the search
- **THEN** Help announces zero results and the user can still clear search or close the dialog

## MODIFIED Requirements

### Requirement: Function-key bar menu opens routed overlays
The fn-bar's right-end menu button SHALL open Settings, Keyboard Help, and Themes through the same overlay routing helper the command palette uses, so an overlay-opening command behaves identically whether invoked from the palette or the fn-bar. The menu SHALL use an ordered command-id roster and derive each visible title from the live `Query::Commands` result rather than hardcoded labels. The `palette.open` button and menu items SHALL route through that helper rather than a bare command execute.

#### Scenario: Menu opens Settings like the palette does
- **WHEN** the user activates the menu button and chooses Settings
- **THEN** the same Settings overlay opens that the palette's Settings entry opens, via the shared routing helper

#### Scenario: Menu opens live Help
- **WHEN** the user chooses Keyboard Help from the fn-bar menu
- **THEN** the same Help dialog opens as the active keymap's `ui.help_open` command and its label comes from the live registry

#### Scenario: Palette button opens the palette overlay
- **WHEN** the user clicks the Ctrl+P (`palette.open`) button
- **THEN** the command palette overlay opens through the routing helper, not a bare command execute
