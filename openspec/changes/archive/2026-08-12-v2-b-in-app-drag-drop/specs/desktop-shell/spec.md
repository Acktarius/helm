## ADDED Requirements

### Requirement: Cross-pane drops commit as one identity-checked command unit
The desktop shell SHALL route an accepted in-app drop through the single workspace-wide `CoreCommandGateway`. The gateway SHALL serialize source-tab activation, source and destination identity confirmation, generation-checked source cursor placement, and the existing `file.copy` or `file.move` command as one unit that no independent command can enter between.

The shell MUST capture the source pane, source opaque tab id, rendered view index, rendered listing generation, destination pane, and destination opaque tab id. It MUST refuse the operation before cursor placement or job submission when either captured tab is no longer the active tab of its captured pane. A source index from a changed listing generation MUST be refused by core rather than redirected to another row, including when the index remains in range.

#### Scenario: Valid drop preserves command order
- **WHEN** both captured tabs remain current at commit time
- **THEN** the gateway confirms them and sends `tab.activate`, generation-checked `cursor.to`, and exactly one of `file.copy` or `file.move` in that order without interleaving

#### Scenario: Destination tab changed during the drag
- **WHEN** the destination pane's active tab differs from the captured destination tab at commit time
- **THEN** the gateway reports a stale outcome and sends neither cursor placement nor a file-operation command

#### Scenario: Source listing changed during the drag
- **WHEN** the source tab's generation differs from the rendered generation captured at drag start, even though the captured index remains in range
- **THEN** core refuses `cursor.to` with a typed generation-mismatch error and no copy or move job is submitted

#### Scenario: Gateway remains usable after refusal
- **WHEN** a drag unit is refused or fails
- **THEN** the gateway clears that unit from its queue and a later ordinary product command can execute
