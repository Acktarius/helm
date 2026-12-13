# Archive Unpack Specification (Delta)

## ADDED Requirements

### Requirement: Parallel random-access local ZIP extraction
When unpacking a local random-access `.zip` archive whose planned member paths are unique, `helm-ops` SHALL dispatch member extractions in parallel batches up to the destination provider's `parallel_items()` width using worker-local seekable archive handles, preserving atomic staging, conflict policy, journaling, and undo proofs.

#### Scenario: Multi-file local ZIP unpacks in parallel batches
- **WHEN** a local `.zip` archive with distinct member paths is unpacked to a local destination
- **THEN** member reads and destination writes execute across parallel workers with batched journal checkpoints, while streaming or duplicate-member archives continue to use the sequential `ArchiveWalk` path.
