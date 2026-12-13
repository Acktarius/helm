# Local Provider Specification (Delta)

## ADDED Requirements

### Requirement: Concurrent leaf mutations under shared/exclusive namespace lock
`LocalProvider` MUST allow concurrent execution of non-backup leaf mutations (`fast_copy` publish, `write` publish, `delete(Single)`, `delete(EmptyDirectory)`, `mkdir`, `discard_incomplete`) across parallel worker threads under a shared namespace lock, while serializing every undo-backup transition (`stash`, `restore`, `discard`, `delete_if_proof_matches`, `relocate_if_identity_matches`), `delete(Recursive)`, and `rename` under an exclusive namespace lock across threads and processes.

#### Scenario: Parallel leaf deletes and copies do not serialize on an exclusive mutex
- **WHEN** multiple worker threads delete distinct leaf files or publish distinct staged copies concurrently
- **THEN** they acquire the shared lock concurrently without blocking each other, while any concurrent exclusive backup or rename operation waits for active shared holders and reports contention.
