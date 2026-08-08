# local-provider Specification (delta)

## ADDED Requirements

### Requirement: Local fast copy via platform mechanisms
`LocalProvider` SHALL implement the fast-copy operation using in-kernel platform
mechanisms — `copy_file_range` on Linux (attempting reflink first on capable
same-filesystem targets), `clonefile`/`copyfile` on macOS, `CopyFileExW` on
Windows — executed in bounded segments into the staged artefact, and SHALL report
which mechanism ran so measurements can name it. Cross-device conditions (EXDEV)
and any runtime fast-path failure surface as a typed fallback signal, not as an
item error.

#### Scenario: Same-filesystem copy uses the kernel path
- **WHEN** a large file is fast-copied within one local filesystem
- **THEN** the copy completes via the platform mechanism into the staged artefact and the mechanism used is reported

#### Scenario: Cross-device falls back without error
- **WHEN** a fast copy hits a cross-device boundary (EXDEV) mid-negotiation
- **THEN** the operation reports the typed fallback signal and no error is recorded against the item
