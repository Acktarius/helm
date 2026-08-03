## ADDED Requirements

### Requirement: The shell restores and persists the session store

The desktop shell SHALL resolve and attach the platform `session.toml`
store when opening the workspace (injectable/resolvable like settings). A
resolve failure MUST NOT abort startup: the shell SHALL open on defaults and
surface the reason. On successful attach, open SHALL restore from the store.
On shutdown / orderly close, the shell SHALL flush the session store when
one is attached.

#### Scenario: Restart restores last panes

- **WHEN** the shell previously flushed a session with distinct left and
  right paths and is started again with that store available
- **THEN** the workspace panes open at those restored paths (or the safe
  root for any unreachable tab)

#### Scenario: Missing session store still starts

- **WHEN** no `session.toml` exists at open
- **THEN** the shell starts with default dual-pane roots and no fatal error
