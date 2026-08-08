# workspace-session Specification (delta)

## MODIFIED Requirements

### Requirement: Per-tab directory history
Each tab SHALL maintain its own back/forward directory history. Navigating pushes the previous path onto the back stack and clears the forward stack; going back moves the current path to the forward stack. Each stack SHALL be bounded: when a push would exceed the bound, the oldest entry is dropped. The bound exists because an unbounded stack is a memory leak proportional to navigation count (finding F76, measured by the nav-leak soak scenario at ~6-7KB retained per navigation including session-persist amplification); it SHALL be large enough that no interactive back/forward workflow observes the truncation.

#### Scenario: Back returns to the previous directory
- **WHEN** a tab navigates `/a` → `/b` → back
- **THEN** the tab reports `/a` and `/b` is available on the forward stack

#### Scenario: New navigation clears forward history
- **WHEN** a tab goes back and then navigates to a different path
- **THEN** the forward stack is empty

#### Scenario: History is bounded
- **WHEN** a tab navigates more times than the history bound
- **THEN** the back stack holds exactly the bound's most recent entries, the oldest having been dropped, and memory attributable to history does not grow further with continued navigation
