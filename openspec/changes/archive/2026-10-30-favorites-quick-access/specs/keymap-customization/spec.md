## ADDED Requirements

### Requirement: Rebinding can carry validated arguments for binding-safe commands
The rebinding command SHALL accept optional arguments. Without arguments it SHALL behave exactly as before. With arguments, it SHALL accept them only for commands whose catalog metadata marks those arguments binding-safe, validate them against that shape, and persist the binding with its arguments in the user overrides file, where they survive restart and compose above every shipped layer. For `hotlist.go`, the favorite ID SHALL name a favorite in the loaded store at rebind time; an unknown ID or an unavailable store SHALL be refused with a typed error and no override written. A favorite binding's initial chord SHALL include Ctrl, Alt or Meta, or be a function key; subsequent strokes SHALL retain the existing sequence grammar after that safe prefix. Unmodified printable characters, and editing or navigation keys, SHALL be refused as the initial chord with a typed invalid-chord error. Unbinding and resetting SHALL treat argument-bearing bindings like any other chord.

#### Scenario: Favorite binding persists across restart
- **WHEN** `Alt+Shift+H` is bound to `hotlist.go` with favorite `Helm`'s ID and the application restarts
- **THEN** the chord resolves to `hotlist.go` with that ID, and pressing it opens `Helm` in the active pane's active tab

#### Scenario: Unknown favorite is refused at rebind time
- **WHEN** a favorite binding names an ID that is not in the loaded store
- **THEN** a typed unknown-favorite error is returned and the overrides file is unchanged

#### Scenario: Bare key is refused for a favorite
- **WHEN** a favorite binding is requested for the chord `H` or `Enter`
- **THEN** a typed invalid-chord error explains that favorite shortcuts need a modifier or a function key, and nothing is written

#### Scenario: Removing the shortcut restores the lower layer
- **WHEN** the user bound `F2` to a favorite and later resets that chord
- **THEN** the favorite binding is removed and `F2` resolves to whatever the shipped, preset or terminal layer supplies

### Requirement: Bindings to missing favorites stay bound and fail truthfully
Removing, migrating or failing to load a favorite SHALL NOT edit the user keymap overrides. A loaded binding whose favorite ID is not in the current store SHALL keep its chord: it SHALL NOT fall through to a lower layer's binding and SHALL NOT open the picker. Pressing it SHALL return a typed favorite-not-found error that names the chord, with no navigation. Listings SHALL mark such bindings as missing. When the store is unavailable, listings SHALL mark them as unavailable instead of missing. When a favorite needs repair, pressing its binding SHALL enter the same repair flow as activating that favorite elsewhere. Undoing a favorite's removal restores the same ID, so its binding SHALL work again without any keymap change.

#### Scenario: Removed favorite does not redirect the chord
- **WHEN** a favorite with a bound chord is removed and the chord is pressed
- **THEN** a typed favorite-not-found error names the chord, no pane navigates, no picker opens and no lower-layer command runs

#### Scenario: Undo reconnects the binding
- **WHEN** that favorite's removal is undone against the expected revision and the chord is pressed again
- **THEN** it opens the restored favorite

#### Scenario: Store failure is not reported as missing
- **WHEN** the favorites store fails to load
- **THEN** keymap listings mark favorite bindings unavailable with the store diagnostic, not missing

### Requirement: Favorite binding changes pass a conflict audit before commit
Before committing a favorite binding, core SHALL provide a read-only preview that reports: the commands and arguments the chord currently reaches in the desktop composition (shipped, then preset, then user) and in the terminal composition (shipped, then preset, then terminal, then user); any shorter bound prefix that would make the chord unreachable; and any overlap with that composition's live picker-scoped quick keys that belong to a different favorite (currently desktop `Alt+1`…`Alt+9`, terminal `Ctrl+1`…`Ctrl+9`). Frontends SHALL show a non-empty preview and require explicit confirmation before dispatching the rebind. A chord that the desktop host documents as intercepted by the operating system SHALL produce a warning in the preview. No chord family SHALL be reserved for favorites.

#### Scenario: Displacing a Total Commander default requires confirmation
- **WHEN** the user captures `Ctrl+F` for a favorite
- **THEN** the preview names quick filter as displaced in both compositions, and nothing is written until the user confirms

#### Scenario: Terminal-only displacement is visible
- **WHEN** the user captures `F2` for a favorite
- **THEN** the preview reports no desktop displacement but reports the terminal queue-panel binding as displaced

#### Scenario: Quick-key overlap is flagged
- **WHEN** the user captures `Alt+2` for favorite A while favorite B holds quick-key slot 2
- **THEN** the preview warns that inside the picker `Alt+2` opens B, while elsewhere it opens A

### Requirement: Argument-bearing bindings are listed and drivable headless
helm-cli SHALL be able to rebind with arguments, preview a favorite binding's conflicts, and list every binding with its arguments and resolved target. A favorite binding SHALL list with its label and ID, or with its missing or unavailable state. The listing SHALL be generated from the keymap in effect. A rebind that displaces another argument-bearing binding SHALL report the displaced command together with its arguments.

#### Scenario: CLI drives a favorite binding lifecycle
- **WHEN** helm-cli sets a favorite binding, lists the keymap, removes the favorite, lists again and resets the chord
- **THEN** the first listing shows the chord against `hotlist.go` with the favorite's label, the second marks it missing, and after the reset the chord resolves to its lower-layer binding or to nothing

#### Scenario: Displaced favorite binding is identified
- **WHEN** a chord bound to favorite A is rebound to favorite B
- **THEN** the rebind reports `hotlist.go` with favorite A's ID and label as displaced
