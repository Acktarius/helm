## ADDED Requirements

### Requirement: Operation completion reconciles only its unchanged source selection

Accepted operations SHALL capture source membership and selection/context revisions in core. Marks SHALL remain while work is queued or running. At terminal Copy reconciliation, successfully copied source marks SHALL clear only while the originating selection/context is unchanged; failed, skipped and unprocessed sources SHALL remain marked where identity is valid. Move/Delete SHALL remove completed absent sources without erasing unrelated/newer marks. Reconciliation MUST NOT reuse EntryIds across epochs or infer object continuity solely from a basename. After normal epoch clearing, any operation-specific restoration SHALL resolve fresh verified identities; uncertain sources SHALL remain unmarked with their retryable outcome visible.

#### Scenario: Successful copy clears its marks
- **WHEN** a two-item copy completes with no intervening selection/context change
- **THEN** both copied source marks clear only after success

#### Scenario: Partial copy retains retryable sources
- **WHEN** one selected item succeeds and another fails or is skipped
- **THEN** only the successful source is cleared and verified remaining sources stay marked

#### Scenario: Newer input wins
- **WHEN** the user changes marks while a job runs or another job already reconciles a newer revision
- **THEN** completion does not overwrite that newer selection

#### Scenario: Replaced source is not restored
- **WHEN** a rescan assigns new IDs and an old failed source is replaced by a different object with the same name
- **THEN** the replacement is not automatically selected and the retryable outcome remains available

### Requirement: Previous copy selection can be explicitly restored

Core SHALL retain at most one previous completed-copy selection per tab and expose a Restore previous selection command. It SHALL replace marks only on explicit invocation and only with surviving verified sources from the still-valid source context. Navigation or generic refresh SHALL invalidate the snapshot; unavailable or ambiguous snapshots SHALL refuse with a reason. This command SHALL NOT mutate files or change global Undo history.

#### Scenario: Restore after successful copy
- **WHEN** copy clears unchanged source marks and Restore previous selection is invoked in the same valid view
- **THEN** the surviving copied source set is selected again without any file job

#### Scenario: Restore cannot select replacements
- **WHEN** navigation, generic rescan or source replacement invalidates the saved set
- **THEN** restore is unavailable or refuses rather than applying old EntryIds

#### Scenario: Source replacement before completion reconciliation
- **WHEN** Copy completes and a captured source is replaced within the same epoch before completion reconciliation, even with identical displayed metadata
- **THEN** Restore admits only surviving sources whose submission-time row identity still matches, never the replacement

#### Scenario: Latest Copy has no surviving restore sources
- **WHEN** a later Copy's proven sources no longer have valid original identities at completion reconciliation
- **THEN** its empty restore snapshot replaces any older Copy snapshot, so Restore cannot resurrect an unrelated earlier set
