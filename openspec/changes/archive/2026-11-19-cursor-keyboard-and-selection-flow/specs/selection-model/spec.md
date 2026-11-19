## ADDED Requirements

### Requirement: Clean full-selection operations reconcile consistently at any selection size
A clean successfully completed copy of a captured whole selection SHALL clear its proven source marks independent of the bounded per-item reconciliation window. This SHALL require proof that the job captured that exact selection revision and listing context. Newer user selection/context changes SHALL win. Partial, skipped, failed or cancelled work SHALL clear only individually proven captured sources and SHALL NOT infer complete success from a count alone.

#### Scenario: Large clean copy clears its captured marks
- **WHEN** a copy of the complete selected source set succeeds beyond the per-item capture bound
- **THEN** its unchanged originating selection clears just as a small clean selection does

#### Scenario: Newer selection and incomplete outcomes remain protected
- **WHEN** the user changes selection while work runs or the job skips/fails/cancels
- **THEN** no aggregate clearing removes unproven or newer marks
