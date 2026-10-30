## ADDED Requirements

### Requirement: The Favorites quick menu is a discoverable command without a default binding
The registry SHALL register a Favorites quick-menu command (`hotlist.quick_menu`, exact ID frozen with the catalog snapshot) in the hotlist category, discoverable through favorites, bookmarks, hotlist and quick-menu wording. It SHALL ship with no default chord in the default, preset or terminal keymaps. Frontends SHALL open their quick-menu presentation for the active pane when it executes; helm-cli SHALL expose the same model through a query rather than a presentation. The default keymap snapshot SHALL remain unchanged.

#### Scenario: Palette finds the quick menu
- **WHEN** the command palette is searched for `bookmarks menu`
- **THEN** the Favorites quick-menu command is listed with no shortcut shown

#### Scenario: No default chord is added
- **WHEN** the shipped default, vanilla-tc and terminal keymaps are composed after this change
- **THEN** their bindings equal the pre-change snapshots and no chord resolves to the quick-menu command

### Requirement: Commands declare which arguments a key binding may carry
Catalog metadata SHALL state, per command, whether user key bindings may carry arguments and which argument shape is binding-safe. `hotlist.go` SHALL be binding-safe with exactly one argument, a stable favorite ID. Name, path, destination-mode, pane and tab arguments SHALL NOT be accepted in a `hotlist.go` binding. Commands that are not marked binding-safe SHALL keep today's argument-free binding rule. The metadata SHALL appear in the catalog snapshot.

#### Scenario: Favorite ID binding is accepted
- **WHEN** a binding for `hotlist.go` carries only a well-formed favorite ID
- **THEN** the registry validates it as binding-safe

#### Scenario: Name-addressed binding is refused
- **WHEN** a binding for `hotlist.go` carries a favorite name or an explicit path
- **THEN** validation fails with a typed invalid-arguments error naming the rejected field

#### Scenario: Other commands keep argument-free rebinding
- **WHEN** a binding with arguments is requested for a command that is not marked binding-safe
- **THEN** it is refused with a typed invalid-arguments error, and argument-free rebinding of that command behaves as before

### Requirement: Picker entrance hints ignore argument-bearing chords
Every surface that shows the shortcut for opening the Favorites picker (toolbar tooltip and accessible name, palette row hint, pane entrance tooltip, TUI hints) SHALL derive it from the argument-free bindings of `hotlist.go`. A chord that carries a favorite ID SHALL NOT be presented as the picker's shortcut. When no argument-free binding exists, the surface SHALL show no shortcut.

#### Scenario: A favorite chord does not replace Ctrl+D in the hint
- **WHEN** `Alt+Shift+1` is bound to `hotlist.go` for one favorite and `Ctrl+D` remains the picker binding
- **THEN** the toolbar Favorites tooltip and the palette hint still show `Ctrl+D`
