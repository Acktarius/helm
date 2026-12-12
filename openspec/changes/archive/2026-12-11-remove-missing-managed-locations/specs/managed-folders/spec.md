## ADDED Requirements

### Requirement: Remove missing managed locations together

Helm SHALL offer a dry run and one confirmed configuration edit to forget missing locations without modifying folder contents. The desktop SHALL list the affected paths before confirmation. The write SHALL recheck the reviewed identifiers and paths under the settings writer lock and reject a changed set.

#### Scenario: Missing temporary folders

- **WHEN** a user confirms removal of multiple missing folders with accessible parents
- **THEN** Helm removes their saved roots and local mappings together and preserves existing folders

#### Scenario: Unavailable or protected paths

- **WHEN** a location has no mapping, an unavailable parent or a reference from session settings
- **THEN** Helm excludes it from bulk removal

#### Scenario: A folder returns

- **WHEN** a reviewed folder exists again before confirmation
- **THEN** Helm rejects the outdated review without writing
