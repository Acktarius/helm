# fake-vfs-harness Specification (delta)

## ADDED Requirements

### Requirement: Stress forest generator
`helm-testkit` SHALL provide a stress forest generator materializing a nested
directory tree from a spec (total entry count, depth, fanout, seeded size
distribution mixing mostly-small files with occasional multi-megabyte ones),
deterministic for a given seed. The existing flat generator
(`materialize_stress_tree`) SHALL remain unchanged so bench calibration stays
comparable.

#### Scenario: Deterministic forest from a seed
- **WHEN** the same forest spec and seed are materialized twice
- **THEN** both trees have identical structure, names, and file sizes

#### Scenario: Spec controls scale and shape
- **WHEN** a spec requests N entries with depth D and fanout F
- **THEN** the materialized tree contains exactly N entries nested no deeper than D with directory fanout bounded by F

### Requirement: Process memory probe
`helm-testkit` SHALL provide a process RSS probe usable from soak scenarios:
reading `/proc/self/status` on Linux and the platform equivalents on macOS and
Windows, returning a typed unavailable error where no mechanism exists rather than
a fabricated value.

#### Scenario: Probe returns plausible RSS
- **WHEN** the probe is read twice around a large deliberate allocation held live
- **THEN** both reads succeed on supported platforms and the second exceeds the first

#### Scenario: Unavailable probe is typed
- **WHEN** no supported mechanism exists on the host
- **THEN** the probe returns a typed unavailable error, never a default or zero value
