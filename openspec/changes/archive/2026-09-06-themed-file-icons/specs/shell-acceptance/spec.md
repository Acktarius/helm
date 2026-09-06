## ADDED Requirements

### Requirement: Idle query sampling precedes acceptance event injection
The scripted acceptance run SHALL finish its existing idle window-query samples
before starting its own watched-directory probe. The probe SHALL create and
remove the fixed acceptance file during the subsequent scroll/event phase, using
the real filesystem and core event path. The reported event count SHALL include
only invalidations received after that phase begins. Query and frame sample
counts, offsets, pacing, warm-up and performance thresholds SHALL remain unchanged.

#### Scenario: Startup time cannot move the probe into idle sampling
- **WHEN** desktop startup takes longer or shorter on the measured host
- **THEN** the probe starts only after the final idle query completes
- **AND** scrolling still measures frames while real probe events are delivered

#### Scenario: Startup events cannot satisfy event-phase evidence
- **WHEN** invalidations occurred before idle sampling but no event reaches the
  frontend during the scroll/event phase
- **THEN** acceptance fails its event assertion

#### Scenario: Ordinary desktop cannot trigger the probe
- **WHEN** the phase command is called outside the scroll/R2 acceptance mode
- **THEN** it refuses without creating or removing a file
- **AND** callers cannot provide a path or restart the one-shot probe
