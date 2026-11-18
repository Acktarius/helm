## ADDED Requirements

### Requirement: Transfer measurement scopes follow serving routes
Providers SHALL expose a process-local measurement scope without filesystem I/O. A routing provider SHALL include its routing revision and serving provider's scope, including nested routing. Ordinary files served by the same unchanged route SHALL share a scope. These scopes SHALL NOT authorize mutations, recovery or Undo.

#### Scenario: Route changes invalidate old samples
- **WHEN** a mount is added, removed or changed beneath a routing provider
- **THEN** transfer measurement observes a changed scope and does not reuse the earlier route's interval

#### Scenario: Measuring a route does not probe storage
- **WHEN** scopes are read for two children of the same unchanged serving route
- **THEN** the scopes agree and no metadata, read or write operation runs
