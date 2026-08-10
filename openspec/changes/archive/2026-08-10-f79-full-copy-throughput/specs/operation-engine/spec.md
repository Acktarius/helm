## ADDED Requirements

### Requirement: Fast-path copy ceremony must not break the large-file gate
When a copy item successfully uses provider fast copy, the operation engine SHALL NOT
impose additional per-item or per-segment userspace ceremony that
causes full-profile `soak copy-tree` large-file throughput to fall below the
0.95 native ratio on the calibration host. Pause, cancel, progress reporting,
and silent single fallback on typed fast-copy failure SHALL remain as already
required.

#### Scenario: Successful fast path stays within the soak large-file budget
- **WHEN** full-profile soak copy-tree measures the gated large-file ratio on
  the calibration host after this change and items took the fast path
- **THEN** the ratio is at least 0.95 at multiplier 1.0

#### Scenario: Fallback and cancel contracts unchanged
- **WHEN** fast copy returns the typed fallback signal, or cancel arrives
  mid-segment
- **THEN** singular silent fallback and segment-bounded cancel semantics still
  hold
