## ADDED Requirements

### Requirement: Transfer captures survive unrelated listing updates
An open scoped transfer SHALL remain current when a listing batch, watch update, rescan preserving chosen identities, sort or filter only changes the listing generation. The capture SHALL still refuse changed pane/tab/source/epoch, changed selection revision, changed cursor identity when the cursor is chosen, or changed mount routing. A removed or replaced chosen identity MUST NOT silently target its replacement.

#### Scenario: Refresh changes the view but not the chosen sources
- **WHEN** an unrelated entry changes after a transfer capture and the chosen identities remain unchanged
- **THEN** destination validation and confirmation still use the captured sources

#### Scenario: Choice or routing changes
- **WHEN** the selection, chosen cursor identity, source location or mount routing changes after capture
- **THEN** confirmation refuses the stale capture and queues nothing

### Requirement: Transfer validation shares proven folder evidence
For a scoped multi-source transfer within one uniformly routed provider into a disjoint uniformly routed directory, validation SHALL resolve/project shared folder evidence a bounded number of times independent of source count. Nested mounts, exact targets, aliases and unproven cross-provider geometry SHALL retain their safety checks. Source names SHALL retain native identity without presentation-only Row allocations.

#### Scenario: Large flat selection shares evidence
- **WHEN** one folder's selected file count increases and the destination stays a disjoint folder of the same provider
- **THEN** projection work for validation stays bounded and the transfer remains valid

#### Scenario: A nested mount cannot inherit its parent's proof
- **WHEN** a selected child or destination lies under a nested mount
- **THEN** validation uses its actual provider and refuses unsupported or stale routing

### Requirement: Confirmation consumes the current preview once
For a scoped directory transfer with proven shared-folder geometry, confirmation of a successful current preview SHALL reuse its destination observation and prepared request, fenced by capture, destination text, alias identity and validation revision. Recorded paths, exact targets, nested routing and unproven cross-provider storage SHALL retain a fresh confirmation check. Confirmation SHALL submit at most one durable job and release the capture after success. A caller without a matching preview SHALL still validate. Preparation after acceptance SHALL be represented by the job, allowing the desktop dialog to close as soon as the job id arrives.

#### Scenario: Enter after successful preview
- **WHEN** the user confirms the unchanged successful preview of a scoped directory transfer with shared-folder proof
- **THEN** no second provider validation occurs and exactly one accepted job is returned

#### Scenario: Recorded sources retain fresh kind checks
- **WHEN** a recorded source has a successful preview and is then confirmed
- **THEN** confirmation probes again so a replacement directory cannot inherit an earlier file's storage-identity exemption

#### Scenario: An edited destination cannot reuse a previous preview
- **WHEN** confirmation names text different from the last validated destination
- **THEN** the earlier prepared request is not submitted and the current destination is validated

#### Scenario: Preparation continues after dialog closure
- **WHEN** a confirmed job still needs to scan its sources
- **THEN** it is observable as Preparing and the dialog closes on receipt of its id
