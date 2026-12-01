## ADDED Requirements

### Requirement: Desktop Find dialog exposes Search archives and archive coverage
The desktop Find Files dialog SHALL expose a "Search archives" checkbox bound to `FindCriteria.search_archives`, and when archive search ran with skipped, encrypted, corrupt, or truncated archives, the dialog and results summary SHALL display the truthful archive coverage notice.

#### Scenario: Search archives toggle persists in reusable criteria
- **WHEN** the user enables "Search archives", hides the Find dialog with `Esc`, and reopens it with `Alt+F7`
- **THEN** the "Search archives" state and its archive coverage summary are preserved from core
