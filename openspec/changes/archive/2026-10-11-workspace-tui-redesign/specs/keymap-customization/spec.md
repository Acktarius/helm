## ADDED Requirements

### Requirement: Terminal consumes and recomposes its resolved keymap store
The terminal SHALL resolve `HELM_KEYMAP_FILE` or the platform-default user keymap
once, compose from that shared store and attach it for mutations. It SHALL
compose successful rebind, unbind, reset and preset edits into the running
resolver and Commands/hints without requiring a restart. An explicit malformed
or unreadable file SHALL report its path and diagnostic rather than consume an
ambient store; a resolvable malformed store SHALL remain resettable.

#### Scenario: Isolated startup reads its configured override
- **WHEN** the terminal starts with a distinctive binding in `HELM_KEYMAP_FILE`
- **THEN** the actual chord resolver and pane action follow that binding

#### Scenario: Explicit mask and reset affect the running process
- **WHEN** the terminal masks its inspection chord and then resets that override
- **THEN** the mask removes the entry binding and hint, and reset restores them without restarting

### Requirement: CLI keymap reads can select terminal composition
`helm-cli keymap resolve`, `keymap list` and `keymap set` SHALL accept an optional
`--terminal` selector that includes the terminal variant before shared user overrides.
Existing flags, default non-terminal composition and output formats SHALL remain
compatible. Set/unset/reset SHALL continue to mutate only the isolated override
document, not a flattened composed map.

#### Scenario: Headless terminal override lifecycle
- **WHEN** CLI reads the terminal default, rebinds, masks, resets and reads after each write
- **THEN** the real Commands/ResolveChord results follow each persisted effect and the non-terminal F12 default remains unbound

### Requirement: Mutation validation uses the workspace composition variant
Core SHALL own an explicit process-local Base or Terminal workspace variant,
defaulting to Base. Terminal startup and CLI's terminal selector SHALL opt into
Terminal. Rebind displacement and prefix reachability SHALL use that same
default/preset/variant/user composition. The typed command signature and wire
API SHALL remain unchanged; frontend code SHALL NOT invent displaced IDs.

#### Scenario: Terminal rebind reports actual displaced intent
- **WHEN** F12 is rebound in a Terminal workspace with no user override
- **THEN** the result identifies `ui.pane_details_open` as displaced

#### Scenario: Terminal exact prefix refuses unreachable sequence
- **WHEN** a Terminal workspace binds `F12, Ctrl+U` while F12 already resolves
- **THEN** core refuses the sequence with its shadowing command and writes no override

#### Scenario: Base callers keep their existing validation
- **WHEN** desktop or CLI without `--terminal` creates a workspace
- **THEN** validation uses Base and F12 contributes no terminal displacement
