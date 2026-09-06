## ADDED Requirements

### Requirement: Icon size is editable from the Config UI
The Config UI's appearance section SHALL present an icon-size control alongside
the existing density control, showing the stored value, writing the chosen value
through the same settings path as every other field, and reporting a refused
value rather than appearing to succeed. The control SHALL carry an accessible
label naming what it changes, SHALL be reachable and operable by keyboard, and
its effect SHALL be visible in the panes without restarting the application.

#### Scenario: The control reflects what is stored
- **WHEN** the Config UI is opened with a non-default icon size stored
- **THEN** the icon-size control shows that stored value rather than the shipped
  default

#### Scenario: Choosing a size applies live and persists
- **WHEN** a user chooses a different icon size
- **THEN** the panes render at the new size immediately, and the value survives
  reopening the application

#### Scenario: Density and icon size are separately settable
- **WHEN** a user changes density and icon size in either order
- **THEN** both controls retain their own chosen values and neither resets or
  overrides the other

#### Scenario: A refused value is shown as refused
- **WHEN** a settings write for the icon size is refused
- **THEN** the Config UI surfaces the failure and continues to show the stored
  value, rather than displaying the rejected choice as if it had been saved
