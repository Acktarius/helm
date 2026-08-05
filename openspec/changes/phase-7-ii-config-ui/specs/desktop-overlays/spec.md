## ADDED Requirements

### Requirement: Config UI overlay

The desktop shell SHALL carry a Config UI overlay alongside the palette, hotlist, history and
locations overlays, honouring the same contract they do: a native modal dialog, dismissal through
the shared close path, and chord suppression while it owns focus.

Chord suppression is named in one shared helper rather than an early return per overlay,
specifically so a missing entry is visible without a DOM. The Config UI SHALL be listed there like
every other overlay.

#### Scenario: The overlay is dismissable by the shared path

- **WHEN** the Config UI overlay is dismissed
- **THEN** it closes through the same dismissal path the other shell overlays use

#### Scenario: Chord suppression names the Config UI

- **WHEN** the shared chord-suppression state reports whether workspace chords must be withheld
- **THEN** an open Config UI is one of the states that withholds them

#### Scenario: Chord capture is not chord resolution

- **WHEN** the Config UI is capturing a chord for a rebind
- **THEN** the captured key event is transcribed without being fed to the chord resolver, so no
  pending-prefix state is created and no command executes
