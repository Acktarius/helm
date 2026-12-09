## ADDED Requirements

### Requirement: Engine persists multi-step undo/redo stacks and sweeps evicted backups
The operation engine journal SHALL durably persist bounded undo and redo stacks, migrate existing single-slot v1 undo records seamlessly on open, and reclaim unreferenced evicted backup files on eviction and startup without affecting active or recovered jobs.

#### Scenario: Existing single-slot journal upgrades cleanly
- **WHEN** an engine opens a pre-existing v1 journal holding one ready undo slot
- **THEN** that slot loads as a 1-entry undo stack ready for `file.undo`
