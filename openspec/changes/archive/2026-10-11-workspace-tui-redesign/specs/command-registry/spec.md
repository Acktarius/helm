## ADDED Requirements

### Requirement: Pane inspection is a named presentation intent
The registry SHALL expose `ui.pane_details_open` with a no-arguments schema,
human-readable title and UI category. The terminal SHALL open its bounded,
read-only pane inspection through the ordinary resolved command path. Headless
execution MAY acknowledge the frontend intent without mutating pane state.
Desktop SHALL refuse this terminal-only presentation with an actionable error.

#### Scenario: Inspection is discoverable and rebindable
- **WHEN** the terminal queries Commands or resolves its inspection binding
- **THEN** the named entry and live binding are returned, and invoking it opens pane details

#### Scenario: Desktop does not claim a presentation it cannot open
- **WHEN** desktop dispatches `ui.pane_details_open`
- **THEN** it returns a typed refusal identifying the terminal-only action

### Requirement: Destructive command schemas accept optional captured ownership
The existing `file.trash` and `file.delete_permanent` entries SHALL advertise optional `capture` ownership alongside `confirmed`. A supplied capture MUST be a valid scope object; null or malformed captures SHALL fail argument validation. Omitting capture SHALL preserve legacy null/empty/confirmed-only behavior. No new destructive command ID, binding or operation engine SHALL be introduced.

#### Scenario: Registered capture is snapshot guarded
- **WHEN** the catalog schema is generated
- **THEN** both destructive entries expose the same bounded Directory/Find ownership union and schema drift fails the existing snapshot

### Requirement: Captured rename resolves the exact addressed source
`file.rename` SHALL accept optional `find_capture` using the existing bounded `ChosenScope` Find variant. Core SHALL validate its pane, tab, live fed overlay and search source, then resolve the immutable captured hit directly, independent of later cursor movement. The new basename SHALL replace only that hit's native last component in its own parent. Directory variants, mixed Directory row identity, malformed supplied captures and stale owners SHALL refuse without a job. Omitted `find_capture` SHALL preserve legacy name-only behavior, including its active-tab destination for fed Find. Existing Directory identity fields SHALL remain compatible and resolve native basenames under the same table lock as generation/source/token validation; display aliases MUST NOT select another source.

#### Scenario: Captured Find rename keeps its original hit
- **WHEN** a client captures a fed Find hit and the cursor later moves within the same live overlay/session
- **THEN** rename acts on the original full native hit in its parent, preserving the other hit and underlying directory selection/bytes

#### Scenario: Replaced Find ownership refuses
- **WHEN** the captured overlay is closed, the session is cancelled/replaced or the owning route/tab/pane changes
- **THEN** captured rename returns typed stale refusal and queues nothing

#### Scenario: Captured native Directory source cannot alias
- **WHEN** a native captured row shares lossy display text with a distinct UTF filename
- **THEN** rename moves only the exact native row and preserves the alias bytes
