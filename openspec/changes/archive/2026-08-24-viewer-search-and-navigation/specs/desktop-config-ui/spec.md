## ADDED Requirements

### Requirement: Config UI edits both viewer Wrap defaults honestly

The desktop Config UI's Tools section SHALL expose separate keyboard-operable
controls for F3 Wrap and Quick View Wrap, initialized from
`Query::Settings`. Each change SHALL write through the typed settings command
and re-read stored state before presenting success. A refused write SHALL keep
the prior displayed value and show the core-produced reason.

#### Scenario: Keyboard user saves distinct Wrap defaults
- **WHEN** a keyboard user enables F3 Wrap and leaves Quick View Wrap disabled
- **THEN** both controls remain reachable and the stored settings report true and false respectively

#### Scenario: Refused Wrap write is not presented as saved
- **WHEN** the settings store refuses a Wrap update
- **THEN** the control returns to the prior stored state and the Config UI shows the typed failure reason
