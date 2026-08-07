# shell-acceptance — delta for phase-7-iii-deferred-chrome

## ADDED Requirements

### Requirement: The four 7-iii surfaces are autorunnable
The desktop shell SHALL provide unattended autorun modes proving each new surface —
viewer, find panel, multi-rename dialog, and connection manager — end to end against a
fixture: drive the real command path, exercise the surface's primary loop, and report a
distinct success token. Success SHALL be derived from a fresh core re-query after the
driven actions, never from in-process UI state alone. Each mode SHALL exit non-zero
with a diagnostic when its assertions fail.

#### Scenario: Viewer autorun completes
- **WHEN** the shell launches with the viewer autorun mode against a fixture file
- **THEN** it opens the viewer via the real F3 command path, reads windows through the wire query, switches mode, closes, and prints the viewer success token

#### Scenario: Find autorun completes
- **WHEN** the shell launches with the find autorun mode against a fixture tree
- **THEN** it starts a find, polls to completion, jumps to a hit, verifies the pane cursor via a fresh query, and prints the find success token

#### Scenario: Multi-rename autorun completes
- **WHEN** the shell launches with the multi-rename autorun mode against a fixture selection
- **THEN** it previews, applies, waits for the job, verifies renamed entries via a fresh listing query, undoes, and prints the multi-rename success token

#### Scenario: Connections autorun completes
- **WHEN** the shell launches with the connections autorun mode
- **THEN** it saves, lists, and deletes a connection through the real dispatch path, exercises the TOFU prompt path structurally, verifies state via fresh queries, and prints the connections success token

### Requirement: UI performance is gated relatively against a recorded baseline
The repository SHALL carry a committed performance baseline recorded from the
acceptance autorun on a named host, including that host's provenance. CI SHALL compare
each acceptance run's reported percentiles against the baseline and fail when a
percentile regresses beyond a declared tolerance. This relative gate SHALL NOT replace
or alter the absolute-budget gate, which remains enforced only where timing is declared
trustworthy.

#### Scenario: Regression beyond tolerance fails CI
- **WHEN** an acceptance run reports a p95 frame or roundtrip time worse than the recorded baseline by more than the declared tolerance
- **THEN** the comparison fails the CI job and names the metric, baseline, observed value, and tolerance

#### Scenario: Baseline records its provenance
- **WHEN** the baseline file is read
- **THEN** it states the host it was recorded on and that its numbers come from a software rasteriser, so they are not mistaken for hardware evidence

#### Scenario: Absolute gate unchanged
- **WHEN** the relative comparison passes but the host has not declared trusted timing
- **THEN** absolute frame budgets remain reported-not-enforced, exactly as before this change

### Requirement: Viewer scrolling is measured from day one
The acceptance instrumentation SHALL include a viewer-scroll segment that reports frame
percentiles while scrolling a large fixture file through the viewer's windowed read
path, and the segment's results SHALL participate in the relative baseline comparison.

#### Scenario: Viewer scroll percentiles reported
- **WHEN** the viewer autorun mode runs its scroll segment on the large fixture
- **THEN** frame percentiles for the segment appear in the machine-readable result line and are compared against the baseline
