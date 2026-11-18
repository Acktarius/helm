## ADDED Requirements

### Requirement: Manual refresh keeps known rows without retaining old action authority
Manual same-folder refresh using the same resolved provider instance and provider-relative path SHALL retain known listing rows during its replacement read while preserving the existing new-source boundary, selection/cursor reset and unchanged history stacks. Captured actions from the previous source SHALL remain stale even when numeric cached entry ids survive. Local route preflight failures SHALL leave the previous tab context untouched.

#### Scenario: A refresh is still reading
- **WHEN** a settled directory is explicitly refreshed and the new provider read is blocked
- **THEN** known rows are visible immediately, the listing reports pending completion, and its source identity differs from the superseded listing

#### Scenario: An uncached folder is opened
- **WHEN** navigation opens a different directory
- **THEN** its rows stream normally and rows from the previous directory are never shown as that destination

#### Scenario: A location is remounted
- **WHEN** the resolved provider instance changes before refresh
- **THEN** the replacement source starts without cached rows from the former provider and streams the new provider's contents
