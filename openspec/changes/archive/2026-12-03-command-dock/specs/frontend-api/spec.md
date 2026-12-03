## ADDED Requirements

### Requirement: The wire carries the command dock surface
`helm-api` SHALL carry, transport-neutrally, the dock's commands:
submit a line for a pane (with an optional destructive confirmation), submit a
line to the external terminal, stop a run, forget a history entry, and clear
history. It SHALL also carry these queries: dock state for a pane (prompt folder
display, local-or-not, resolved shell and grammar, current run summary), insert
text (name, path, or folder) for a pane, the bounded list of recent runs, a
bounded output window for a run (offset and limit, lines with stream marker,
dropped-earlier flag), history for a pane (prefix and limit), and completion for
a line and caret. Submitting a line SHALL return a typed outcome: run started
(run id), navigated (new pane path), palette handoff (query text), or empty.
Refusals SHALL be typed wire errors: confirmation required (matched pattern),
no local folder, shell not found, too many runs, and not found.

#### Scenario: Submit returns a run id over the wire
- **WHEN** a client sends the submit command for a local pane with `git status`
- **THEN** the response is the run-started outcome carrying a run id that the runs query lists

#### Scenario: Confirmation refusal is data
- **WHEN** a client submits `rm -rf build` without confirmation
- **THEN** the response is a typed confirmation-required error carrying the matched pattern, not free text only

### Requirement: Run events are invalidation-shaped
The API SHALL emit a run-updated event carrying only the run id and a monotonic
generation whenever a run's state or output changes. Output-change events SHALL
be coalesced to at most one per run per 100 ms. A state change (started,
exited, stopped, failed) SHALL always be emitted, never coalesced away. Consumers
re-query the runs list or output window to catch up.

#### Scenario: Exit is always notified
- **WHEN** a run prints a line and exits within the same 100 ms interval
- **THEN** a run-updated event is emitted after the exit, and a runs query issued after it reports the exit code

### Requirement: The command dock API addition is snapshot-guarded
The `helm-api` JSON Schema snapshot SHALL include the dock commands, queries,
outcomes, errors and event. The generated desktop frontend types SHALL be
refreshed from that snapshot in the same change. Any unreviewed difference
between the Rust API, the committed schema and the generated frontend types MUST
fail their existing gates.

#### Scenario: Dock shapes appear in every contract
- **WHEN** the API snapshot and generated desktop types are inspected
- **THEN** both contain the dock submit command, run-updated event and output window query with the same shapes
