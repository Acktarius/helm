## MODIFIED Requirements

### Requirement: Archive parser fuzz smoke in CI
CI SHALL run a bounded fuzz smoke (or equivalent corpus replay) against the zip, tar, and 7z archive parsers so malformed inputs are exercised continuously. The job MUST fail if a fuzz target panics or hits a sanitizer-detectable crash on the checked-in corpus / short fuzz budget. A longer nightly fuzz run MAY exist but the PR (or main CI) gate MUST include at least the bounded smoke. Rar fuzz MAY be limited to feature-enabled jobs and MUST NOT be required on the default (no-`unrar`) CI matrix.

#### Scenario: Corpus replay or short fuzz is wired
- **WHEN** CI runs the archive fuzz smoke job
- **THEN** the zip, tar, and 7z targets execute against the in-repo corpus (or a documented short fuzz budget) without panic

#### Scenario: Panic on corpus fails the job
- **WHEN** a checked-in corpus input causes the parser target to panic
- **THEN** the CI job fails
