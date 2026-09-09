## ADDED Requirements

### Requirement: Pane completion feedback distinguishes marks from file outcomes

The pane SHALL render core-reconciled marks and cursor, reveal a newly reconciled current item under the existing visibility policy and expose a named Restore previous selection action when available. Retryable or identity-uncertain outcomes SHALL remain discoverable through the existing job surface; the UI MUST NOT imply that an accepted job is already complete or that selection restore is file Undo.

#### Scenario: Copy completion offers selection restore
- **WHEN** a completed copy clears the unchanged source marks
- **THEN** the pane reports the new selection and makes Restore previous selection available without submitting another job

#### Scenario: Failed identity reconciliation stays honest
- **WHEN** a source cannot be safely reselected after refresh
- **THEN** the UI does not mark a guessed replacement and retains access to the job’s failed/skipped source outcome
