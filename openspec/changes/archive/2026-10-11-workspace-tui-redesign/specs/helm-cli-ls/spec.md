## ADDED Requirements

### Requirement: Typed workspace commands support live job observation
The CLI workspace SHALL support additive `command-nowait <JSON Command>` using the same typed dispatch, output and error handling as `command`. It SHALL skip only queue settling and listing waiting, allowing bounded `query-api` observations while a job runs or awaits a decision. Existing `command` SHALL retain its settling/refusal behavior and queue resolve grammar SHALL remain unchanged.

#### Scenario: Actual binary drives stale and fresh observed resolution
- **WHEN** one live workspace submits Ask work through command-nowait and queries the parked Job generation
- **THEN** a later stale expected generation refuses with unchanged destination bytes; a separate fresh-resolution loop stays alive to terminal completion and proves exact renamed/source/existing bytes

#### Scenario: Invalid typed input remains an error
- **WHEN** command or command-nowait receives malformed JSON
- **THEN** it refuses with the same typed-command parse error, and no job starts
