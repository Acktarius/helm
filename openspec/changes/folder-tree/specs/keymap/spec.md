## ADDED Requirements

### Requirement: Folder tree chords ship in the default keymap
The default keymap SHALL bind, in pane scope, `Ctrl+F8` to `tree.pane_toggle`, `Ctrl+Shift+F8` to `tree.panel_cycle` and `Alt+F10` to `tree.focus`, matching Total Commander's tree chords. All three SHALL be covered by the default keymap snapshot.

#### Scenario: Tree chords resolve in pane scope
- **WHEN** `Ctrl+F8`, `Ctrl+Shift+F8` and `Alt+F10` are resolved against the default keymap in pane scope
- **THEN** they yield `tree.pane_toggle`, `tree.panel_cycle` and `tree.focus`

### Requirement: Tree focus has its own data-driven key scope
While a folder tree has keyboard focus, core SHALL resolve chords in a tree scope before pane scope. The default tree scope SHALL bind `Up`, `Down`, `Home`, `End`, `PgUp` and `PgDn` to `tree.cursor` with the matching move; `Right` to `tree.expand`; `Left` to `tree.collapse`; `Enter` to `tree.open {"target":"default"}`; `Shift+Enter` to `tree.open {"target":"other"}`; `Ctrl+R` to `tree.reload`; and `Esc` and `Tab` to `tree.unfocus`. Chords not bound in tree scope SHALL fall through to pane scope except file-operation commands, which SHALL be refused in tree focus with a typed reason that says to open the folder in a pane. Tree-scope bindings SHALL be keymap data, overridable by user keymaps, and covered by the default keymap snapshot.

#### Scenario: Enter in tree focus opens, not activates
- **WHEN** a tree has focus and `Enter` is resolved
- **THEN** it yields `tree.open` with `{"target":"default"}`, not `file.activate`

#### Scenario: F5 in tree focus is refused
- **WHEN** a tree has focus and `F5` is dispatched
- **THEN** no job is queued and the typed refusal says to open the folder in a pane

#### Scenario: Pane chords still work from the tree
- **WHEN** a tree has focus and `Ctrl+Shift+F8` is pressed
- **THEN** it resolves through pane scope to `tree.panel_cycle`
