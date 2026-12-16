## ADDED Requirements

### Requirement: Disk protection works without routing

Enabling, checking, repairing or disabling Developer Storage SHALL NOT invoke wiring repair, install or remove hooks, allocate a managed temporary folder, change cache paths or write `TEMP`, `TMP`, `TMPDIR` or tool environment values. Hook status SHALL be separate from protection health. Explicit legacy wiring commands and the Advanced location wizard SHALL retain their opt-in behaviour.

#### Scenario: New machine
- **WHEN** a user protects a drive with no shell or agent integrations
- **THEN** scheduled discovery and approved recovery work in a profile-free environment and no new redirect appears

#### Scenario: Existing machine
- **WHEN** an upgrade detects existing shell hooks, Claude Code integration and redirected temp
- **THEN** the protection preview shows those settings without changing them or treating their presence as proof of cleanup

### Requirement: Retiring optional routing is separate and reversible

Helm SHALL offer a separate preview and confirmation to remove selected Helm-owned hooks or restore previous environment values. It SHALL preserve user edits, explain conflicts and restart needs and leave files in place. A pinned shared temp folder and its contents SHALL remain protected.

#### Scenario: User changed a variable
- **WHEN** a user confirms removal after changing one of the recorded cache variables
- **THEN** Helm preserves the changed value, removes only selected unchanged Helm-owned settings and reports any applications that need restarting
