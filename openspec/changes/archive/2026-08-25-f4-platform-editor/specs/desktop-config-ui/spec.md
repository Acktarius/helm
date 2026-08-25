## MODIFIED Requirements

### Requirement: Settings are editable and reflect what was stored

The Config UI SHALL let a user edit the editor, viewer, panel and safety
settings, writing each through the same typed update path any other surface
uses. After a write the UI SHALL show the value the store actually holds, so a
value the store refused can never be displayed as saved. The editor control
MUST explain that an empty value resolves `VISUAL`, then `EDITOR`, then the
supported-platform default.

#### Scenario: A setting round-trips

- **WHEN** a setting is changed in the Config UI and the overlay is reopened
- **THEN** the new value is shown, and it is the value on disk

#### Scenario: A refused value is not shown as saved

- **WHEN** a value the settings store refuses is submitted
- **THEN** the refusal is surfaced and the displayed value remains the stored one

#### Scenario: Empty editor explains automatic fallback

- **WHEN** the stored editor value is empty and the Tools section is shown
- **THEN** the control explains the environment and platform fallback rather
  than presenting the editor as unconfigured
