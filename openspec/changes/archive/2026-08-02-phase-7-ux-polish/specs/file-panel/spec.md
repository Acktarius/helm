## ADDED Requirements

### Requirement: The panel distinguishes empty, loading, and failed

The file panel SHALL render three visibly distinct states for a directory
with no rows: still-loading (`WindowResult.complete = false`), empty
(`complete = true` with zero rows), and failed (the window query errored).
The empty state SHALL use the shared empty-state pattern (icon, one-line
title, one-line hint) rather than a bare zero-row listing.

The panel's own long-standing comment flags that a partial listing is
indistinguishable from an empty directory; the wire already carries
`complete`, so rendering it is a presentation fix, not a protocol change.

#### Scenario: Empty directory says so

- **WHEN** a tab's enumeration is complete and contains zero entries
- **THEN** the panel shows the empty-directory state instead of a blank
  listing

#### Scenario: Loading remains distinguishable from empty

- **WHEN** a tab's enumeration is still streaming and no rows have landed
- **THEN** the panel shows the still-reading indicator, not the empty state

#### Scenario: Failure stays loud

- **WHEN** the window query fails
- **THEN** the panel shows the error message, not the empty state
