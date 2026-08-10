## ADDED Requirements

### Requirement: Full-profile large-file fast copy meets the soak ratio
On the calibration host, `LocalProvider` fast copy SHALL achieve a large-file
engine/native throughput ratio of at least 0.95 for same-filesystem large
files (the soak gated mix: tens-of-MiB and above) when measured by
`soak copy-tree --profile full --check` at multiplier 1.0, without lowering
that budget and without abandoning staged-artefact publish or
segment-bounded cancel checks. Mechanism reporting (e.g. `CopyFileRange`)
SHALL remain accurate.

#### Scenario: Full-profile gated ratio is green on calibration host
- **WHEN** `helm-cli soak copy-tree --profile full --check` runs on the
  calibration host with sufficient disk after this change
- **THEN** the gated large-file throughput ratio is at least 0.95 and the
  scenario outcome is pass (not fail on that metric)

#### Scenario: Staged publish and cancel bounds still hold
- **WHEN** a large local fast copy is cancelled mid-segment or completes
  normally
- **THEN** incomplete bytes are never published at the destination path and
  cancel still returns within the segment-bounded delay
