## ADDED Requirements

### Requirement: Ctrl+H toggles hidden entries

The default keymap SHALL bind the chord `Ctrl+H` to the `panel.toggle_hidden`
command id. This is a Total Commander-authentic addition to the shipped map,
not a deviation, so it needs no entry in the deliberate-deviations table — but
it does change the snapshot-guarded default map, so the binding snapshot and
the `docs/ARCHITECTURE.md` §7.1 table SHALL be updated deliberately alongside
it.

#### Scenario: Ctrl+H resolves to panel.toggle_hidden

- **WHEN** the chord `Ctrl+H` is resolved against the default keymap
- **THEN** the resolution yields command id `panel.toggle_hidden`

#### Scenario: The default map still resolves its existing chords

- **WHEN** the chords the compatibility contract names are resolved against
  the default keymap
- **THEN** each still yields the command id it yielded before this change
