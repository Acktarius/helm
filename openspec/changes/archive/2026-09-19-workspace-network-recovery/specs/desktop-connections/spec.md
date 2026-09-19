## MODIFIED Requirements

### Requirement: Auto-reconnect failure reports in product language and can be dismissed
A saved connection flagged for auto-reconnect that fails at startup SHALL be
reported to the user in product language, naming the connection and what went
wrong. Multiple startup issues SHALL produce one count-based status notice with actions to open Saved connections and dismiss for the current launch. The manager SHALL retain each affected record's reason and next action. Dismissal SHALL hide only the summary, not per-record state or diagnostics.

It MUST NOT be presented as a permanent diagnostic line. The current form —
`auto-reconnect failed nickname=<name>: <reason>` — reads as internal logging,
names its own field, offers no action, and cannot be cleared, so a single failed
reconnect leaves a red line in the status bar for the rest of the session.

A failure whose cause the user can act on SHALL say so. A missing credential in
particular is a normal state after a fresh install or a cleared keychain, not a
fault, and SHALL read as an invitation to connect rather than as an error.

#### Scenario: Failure names the connection without internal field syntax
- **WHEN** an auto-reconnect attempt fails for a saved connection
- **THEN** the record's reported message names that connection and the reason in product language, and contains no `nickname=` or equivalent field syntax

#### Scenario: The report can be dismissed
- **WHEN** an auto-reconnect failure is being shown and the user dismisses it
- **THEN** it is removed and does not reappear for that startup

#### Scenario: Connections can be opened from the notice
- **WHEN** an auto-reconnect notice is shown and the user activates Saved connections
- **THEN** the existing Connections surface opens without automatically retrying the failed connection

#### Scenario: Dismissal does not erase diagnostics
- **WHEN** the status-bar notice is dismissed and the user opens Settings General
- **THEN** the startup connection reason remains available there

#### Scenario: A missing credential is not an error
- **WHEN** auto-reconnect fails because no credential is stored for the account
- **THEN** the report describes the connection as needing credentials rather than as a failure
