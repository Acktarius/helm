## ADDED Requirements

### Requirement: The viewer opens at the configured default mode

When `view.open` is dispatched without an explicit mode, the viewer SHALL open
in the configured default mode. An explicit mode on the command SHALL always
win over the configuration, so a caller that asks for hex gets hex regardless
of the setting.

The configurable set is `auto`, `text`, and `hex`. Image is a detection
outcome rather than a preference, so it is not a configurable default.

#### Scenario: The configured mode applies when none is supplied

- **WHEN** the default mode is configured as hex and `view.open` is dispatched
  with no mode
- **THEN** the session opens in hex mode

#### Scenario: An explicit mode wins over the configuration

- **WHEN** the default mode is configured as hex and `view.open` is dispatched
  asking for text
- **THEN** the session opens in text mode

#### Scenario: Absent configuration keeps automatic detection

- **WHEN** no default mode is configured and `view.open` is dispatched with no
  mode
- **THEN** the session resolves its mode by detection, as it did before this
  change

#### Scenario: Mode switching is unaffected

- **WHEN** a session opened at the configured default is switched to another
  mode
- **THEN** the switch takes effect for that session and the configured default
  is unchanged
