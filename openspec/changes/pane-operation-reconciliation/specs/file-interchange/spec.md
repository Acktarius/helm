## ADDED Requirements

### Requirement: Pending cut is visible without becoming selection state

Native Copy/Cut staging SHALL retain file marks. While Helm can identify its owned Cut offer, the source rows SHALL show a pending-cut state distinct from selection, including an accessible description. Completed moved sources SHALL lose that state; outstanding sources SHALL remain identifiable until the offer is replaced or cleared. Re-pasting an accepted Cut SHALL refer to its existing job, never submit a second destructive move. Completion MUST NOT overwrite a newer clipboard owner; clipboard clearing SHALL retain the existing atomic-ownership restriction.

#### Scenario: Cut does not delete or clear marks
- **WHEN** the user cuts marked files but has not pasted
- **THEN** sources remain on disk, marks remain and pending-cut state is visible

#### Scenario: Partial move is not resubmitted
- **WHEN** a pasted Cut partially succeeds and the user pastes the same offer again
- **THEN** the original job is referenced and outstanding sources remain distinguishable without another move

#### Scenario: New owner survives
- **WHEN** another application replaces the clipboard before the move finishes
- **THEN** completion leaves that replacement untouched

#### Scenario: Unpasted cut loses ownership
- **WHEN** another application replaces an owned Cut offer before Paste
- **THEN** ownership observation removes the old pending-cut indication without requiring a job to run

#### Scenario: Older observation cannot clear a newer cut
- **WHEN** an asynchronous write failure or ownership check finishes after a newer Cut has been staged
- **THEN** the old result cannot clear the newer core offer or its pending-cut indication

#### Scenario: Recycled row is not pending cut
- **WHEN** a staged source disappears and an unrelated entry reuses its listing slot within the same enumeration
- **THEN** the unrelated entry neither renders pending-cut nor becomes a source of the old offer's operation capture

#### Scenario: Partial Cut settles independently of marks and cursor
- **WHEN** a staged Cut is pasted after its marks are cleared and the cursor moves elsewhere, and the move partially succeeds before source watch events arrive
- **THEN** the proven successful sources lose pending-cut state while skipped sources retain it, independently of the current selection and cursor
