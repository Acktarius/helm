## ADDED Requirements

### Requirement: Session restore round-trip is product-loop proven

Session restore SHALL be proven by an executable headless product loop:
open a workspace with an injectable session store, mutate panes/tabs/cursor/
selection/history, flush or close, reopen with the same store, and assert
the restored domain state matches. The loop MUST fail if restore is a no-op
(fresh defaults despite a flushed snapshot).

#### Scenario: CLI reopen restores flushed state

- **WHEN** the change's e2e script drives `helm-cli workspace` through
  mutate → flush → reopen against a temp `session.toml`
- **THEN** the script reports success only when restored paths, tabs, active
  side, cursor/selection names, and history stacks match the pre-close state
