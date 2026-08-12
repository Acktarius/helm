## ADDED Requirements

### Requirement: Function-key-bar acceptance observes domain effects
Acceptance for the function-key bar SHALL observe durable product effects, not
presentation-only DOM changes. It SHALL prove that a bar button dispatches the
mapped core command (observed through the resulting core/session state or opened
surface) and that toggling visibility persists the `ui.fn_bar_hidden` setting
across a restart.

#### Scenario: Button dispatch is observed as a core effect
- **WHEN** acceptance clicks a file-command button on the fn-bar
- **THEN** the corresponding core command's effect is observed (opened surface or changed core state), not merely a style change

#### Scenario: Hidden preference is a durable, observed effect
- **WHEN** acceptance hides the bar and reloads settings
- **THEN** the persisted `ui.fn_bar_hidden = true` is observed in the settings store, and the bar is absent on relaunch
