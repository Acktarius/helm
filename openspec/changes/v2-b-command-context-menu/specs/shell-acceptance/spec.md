## ADDED Requirements

### Requirement: Acceptance proves context action command ordering
The desktop acceptance surface SHALL offer a bounded context-menu mode that uses a
fixture workspace and production shell orchestration to place a non-cursor row and run
at least one context action. Success MUST be based on the observed core cursor and
command effect or dispatch order, not on a frontend-only flag or printed placeholder.

#### Scenario: Acceptance targets before dispatch
- **WHEN** the context-menu acceptance mode selects an action for a non-cursor fixture row
- **THEN** it reports success only after proving the row became the core cursor before the action ran
