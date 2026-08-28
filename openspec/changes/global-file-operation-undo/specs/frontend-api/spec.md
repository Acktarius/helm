## ADDED Requirements

### Requirement: Global undo status is bounded and frontend-neutral
The API SHALL expose one `UndoInfo` value containing state (`Empty`, `Busy`,
`Ready`, or `Unavailable`), source job id when present, operation label when
present, and a short disabled reason when not ready. The query MUST NOT expose
pane ownership or an unbounded receipt/effect list.

#### Scenario: Ready status names the action
- **WHEN** a reversible copy owns the idle global slot
- **THEN** the undo query reports Ready, the copy label, and its source job id

#### Scenario: Active queue reports busy
- **WHEN** a mutating job is active while a receipt exists
- **THEN** the undo query reports Busy with an actionable wait reason and does not expose it as invokable

### Requirement: Undo refusals are typed
The API SHALL distinguish an empty/spent slot, busy queue, unsupported inverse,
and stale/colliding filesystem state. Each error SHALL carry an actionable
reason without requiring a frontend to parse display text.

#### Scenario: Changed output returns stale state
- **WHEN** undo detects that a produced output no longer matches its proof
- **THEN** command execution fails with the typed stale-state kind and identifies the affected path

### Requirement: Job invalidation refreshes undo status
Frontends SHALL treat `JobUpdated` as invalidation for both job queries and the
global undo query. Undo status MUST be re-queried rather than derived from
event payloads.

#### Scenario: Completion arms the icon from a query
- **WHEN** `JobUpdated` follows completion of a reversible job
- **THEN** the frontend re-queries undo status and renders readiness from that result
