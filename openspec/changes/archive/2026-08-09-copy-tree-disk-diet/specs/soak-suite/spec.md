## MODIFIED Requirements

### Requirement: FAIL and SKIPPED are distinct outcomes
Scenario outcomes SHALL be PASS, FAIL, or SKIPPED with distinct process exit codes.
SKIPPED SHALL be used only for unmet preconditions (insufficient disk space or
inodes for the requested scale; platform memory probe unavailable) — never for
assertion or budget violations. `soak all` SHALL exit non-zero on any FAIL and SHALL
list skipped scenarios prominently in its output and report. When a scenario
projects disk or inode need, that projection SHALL mean the peak concurrent
footprint the scenario will hold at once for the requested profile (after any
within-scenario teardown of completed phases), not the lifetime sum of every
scratch tree it creates.

#### Scenario: Disk guard skips rather than false-fails
- **WHEN** the target filesystem lacks twice the projected bytes or inode headroom for the requested profile
- **THEN** the scenario reports SKIPPED with the shortfall stated, using the skip exit code, and creates no partial tree

#### Scenario: Skip is not a pass
- **WHEN** `soak all` completes with one scenario SKIPPED and the rest PASS
- **THEN** the aggregate output states the skip explicitly and the report marks the scenario SKIPPED, not PASS

#### Scenario: Projection is peak concurrent usage
- **WHEN** a scenario tears down completed-phase fixtures before later phases
- **THEN** its preflight projection reflects the peak concurrent bytes/inodes across phases rather than summing footprints that never coexist
