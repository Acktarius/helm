## ADDED Requirements

### Requirement: Pane inspection is a named presentation intent
The registry SHALL expose `ui.pane_details_open` with a no-arguments schema,
human-readable title and UI category. The terminal SHALL open its bounded,
read-only pane inspection through the ordinary resolved command path. Headless
execution MAY acknowledge the frontend intent without mutating pane state.
Desktop SHALL refuse this terminal-only presentation with an actionable error.

#### Scenario: Inspection is discoverable and rebindable
- **WHEN** the terminal queries Commands or resolves its inspection binding
- **THEN** the named entry and live binding are returned, and invoking it opens pane details

#### Scenario: Desktop does not claim a presentation it cannot open
- **WHEN** desktop dispatches `ui.pane_details_open`
- **THEN** it returns a typed refusal identifying the terminal-only action
