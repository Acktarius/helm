## ADDED Requirements

### Requirement: Viewer commands are registered
The command registry SHALL include `view.open`, `view.close`, and
`view.set_mode` (and `view.goto` when implemented) with human-readable titles,
categories, and schemars-backed argument schemas. Viewer behaviour MUST be
reachable only through these registered commands.

#### Scenario: view.open is invokable by id
- **WHEN** `view.open` is dispatched with a valid path argument (or resolves
  the active cursor file)
- **THEN** a viewer session becomes active for that path

#### Scenario: view.close is invokable by id
- **WHEN** `view.close` is dispatched with an active viewer
- **THEN** the viewer session is cleared
