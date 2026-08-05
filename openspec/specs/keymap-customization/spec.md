# keymap-customization Specification

## Purpose
Owns user-authored keybinding changes: the override file, how it layers over the shipped map,
the preset overlay, and the commands that edit it. `keymap` owns the shipped Total Commander
map and chord resolution; this capability owns everything a *user* changes about it, so that
rebinding never requires a code change and the shipped map stays snapshot-guarded (P3).
## Requirements
### Requirement: User keybinding overrides persist in their own file

Helm SHALL persist user keybinding overrides in a TOML file named
`keymap.toml` at the platform data directory (the same root `settings.toml`
and `connections.toml` use), in the same `[[binding]]` format the shipped
keymap uses. Overrides SHALL be stored as overrides, never as a flattened copy
of the effective map, so that a binding the user did not touch continues to
follow the shipped default when that default changes.

A missing file SHALL NOT be an error — it means the user has no overrides.
Saves SHALL be atomic, so an interrupted write leaves the previous complete
file or the new one, never a partial one.

#### Scenario: Missing override file yields the shipped map

- **WHEN** no `keymap.toml` exists and the keymap is loaded
- **THEN** loading succeeds and every chord resolves exactly as the shipped
  default map resolves it

#### Scenario: Overrides survive a restart

- **WHEN** a chord is rebound and the process exits and reloads the keymap
- **THEN** the chord still resolves to the rebound command

#### Scenario: Only overrides are written

- **WHEN** one chord is rebound and `keymap.toml` is inspected
- **THEN** the file contains a binding for that chord and does not enumerate
  the bindings the user never changed

#### Scenario: Crash-safe save

- **WHEN** a save of the override file is interrupted
- **THEN** the previous complete file or the new complete file is on disk,
  never a partial one

### Requirement: User overrides resolve above every shipped layer

Keymap resolution SHALL compose layers in the order shipped default, then the
selected preset, then the frontend's variant layer, then the user's overrides,
with each later layer winning ties. A user override SHALL therefore beat a
preset binding and a terminal-variant binding for the same chord.

#### Scenario: User override beats the shipped default

- **WHEN** the user binds a chord that the shipped default binds to a
  different command
- **THEN** resolving that chord yields the user's command

#### Scenario: User override beats the selected preset

- **WHEN** a preset is active and the user binds a chord the preset also binds
- **THEN** resolving that chord yields the user's command

#### Scenario: Untouched chords keep resolving through the base layers

- **WHEN** the user has overridden one chord and a different chord is resolved
- **THEN** that other chord resolves through the shipped default exactly as
  before

### Requirement: A malformed override file fails loudly

Loading a malformed `keymap.toml` SHALL fail with a typed, actionable error
naming the offending binding — an unparseable chord, or a binding to a command
id that is not registered — rather than being silently ignored or silently
dropping the offending entry. Bindings that are silently discarded read to the
user as Helm forgetting their configuration.

#### Scenario: Unparseable chord is rejected

- **WHEN** `keymap.toml` contains a binding whose chord cannot be parsed
- **THEN** loading fails with an error identifying the chord

#### Scenario: Binding to an unknown command is rejected

- **WHEN** `keymap.toml` binds a chord to a command id that is not registered
- **THEN** loading fails with an error naming the offending binding and the
  unknown command id

#### Scenario: Recovery does not require editing the file by hand

- **WHEN** the override file is malformed
- **THEN** the reset capability remains usable without first loading that file

### Requirement: Rebinding is a command that reports what it displaced

The system SHALL provide a command that binds a chord to a registered command
id, writing the result into the user's overrides. Binding a chord that is
already bound SHALL succeed rather than be refused, and the command SHALL
answer with the command ids that chord no longer reaches, so a caller can tell
the user what was displaced.

Deliberately moving a binding is the ordinary case; refusing it would make the
ordinary case a two-step operation.

#### Scenario: Rebinding an unused chord displaces nothing

- **WHEN** a chord with no existing binding is bound to a registered command
- **THEN** the command succeeds, the chord resolves to that command, and the
  reported displaced set is empty

#### Scenario: Rebinding an occupied chord reports the displacement

- **WHEN** a chord already bound to one command is bound to a different one
- **THEN** the command succeeds, the chord resolves to the new command, and
  the previously bound command id is reported as displaced

#### Scenario: An invalid chord earns a typed refusal

- **WHEN** a rebind is requested with a chord string that cannot be parsed
- **THEN** a typed error naming the chord is returned and no override is
  written

#### Scenario: An unknown command id earns a typed refusal

- **WHEN** a rebind is requested for a command id that is not registered
- **THEN** a typed error naming the command id is returned and no override is
  written

### Requirement: A chord can be unbound and overrides can be reset

The system SHALL provide a command that unbinds a chord, masking a binding
that a lower layer supplies, and a command that resets overrides — either one
named chord or all of them. An unbind SHALL persist, so that a masked chord
stays unbound across a restart rather than reverting to the shipped binding.

#### Scenario: Unbinding masks a shipped binding

- **WHEN** a chord bound by the shipped default map is unbound
- **THEN** resolving that chord yields no command and raises no error

#### Scenario: A mask survives a restart

- **WHEN** a chord is unbound and the keymap is reloaded in a new process
- **THEN** the chord still resolves to no command

#### Scenario: Resetting one chord restores its shipped binding

- **WHEN** a rebound chord is reset
- **THEN** it resolves to the command the shipped default binds it to

#### Scenario: Resetting everything clears all overrides

- **WHEN** reset is requested with no chord named
- **THEN** every chord resolves as it does with no override file present

### Requirement: A keymap preset is selectable and persisted

The system SHALL ship two selectable presets: `helm-default`, the shipped
Total Commander-compatible map including Helm's documented deviations, and
`vanilla-tc`, which restores the deviated chords to their Total Commander
meanings. The selection SHALL persist in the settings store and apply on the
next load.

Presets SHALL be data files layered like any other layer, not code branches.

#### Scenario: The default preset changes nothing

- **WHEN** the preset is `helm-default`
- **THEN** every chord resolves exactly as the shipped default map resolves it

#### Scenario: The vanilla preset restores the deviated chords

- **WHEN** the preset is `vanilla-tc`
- **THEN** the chords Helm documents as deviations resolve to their Total
  Commander commands instead of Helm's

#### Scenario: The selection persists

- **WHEN** a preset is selected and the keymap is reloaded in a new process
- **THEN** that preset is still in effect

#### Scenario: An unknown preset name is refused

- **WHEN** a preset is selected by a name that does not ship
- **THEN** a typed error naming the unknown preset is returned and the
  previous selection is unchanged

### Requirement: Keymap customization is drivable headless

Every keymap capability above SHALL be reachable through `helm-cli` without a
running desktop shell: listing every command with its live chords, rebinding,
unbinding, resetting, and selecting a preset. The listing SHALL be generated
from the keymap actually in effect, so it cannot drift from the bindings it
documents.

#### Scenario: The CLI lists commands with their live bindings

- **WHEN** `helm-cli` lists the keymap after a chord has been rebound
- **THEN** the listing shows the rebound chord against its command, not the
  shipped default

#### Scenario: The CLI drives the full override lifecycle

- **WHEN** `helm-cli` rebinds a chord, resolves it, resets it, and resolves it
  again
- **THEN** the first resolution yields the rebound command and the second
  yields the shipped default's command

