## Why

The current queue hides running work below old history, drops useful controls when a second operation starts, and lacks per-operation tracks and inspectable long-transfer progress. Users need to see what is happening now and which file is being transferred without scrolling through past work.

## What Changes

- Replace the blended queue percentage with individually addressed single/two-operation bands and a named featured operation plus state counts for larger queues; retain Queue access and global Undo.
- Open an active-first drawer with separate newest-first History, stable ordering, per-job progress, fixed action columns and visible unresolved issues.
- Add a transfer-details dialog with source/destination, separate overall/current-file progress, measured speed, approximate remaining time, elapsed time and bounded Files/Issues views.
- Extend core-owned operation observation and the shared API with truthful phase/units, paths, timing and paged file outcomes; never fabricate missing data in the frontend.
- Preserve pause, cancellation, conflicts, recovery, existing progress emission budgets and keyboard workflows across desktop, CLI and TUI consumers.
- Add headless file-outcome proof and real-webview functional/visual acceptance for the four operation views.

## Capabilities

### New Capabilities

None; extend the existing domain capabilities.

### Modified Capabilities

- `queue-ui`: Adaptive operation band, active/history separation, individual tracks/actions, detail dialog and authoritative refresh behavior.
- `operation-engine`: Bounded transfer observation, file outcomes, timing and queue/history ordering without changing execution or recovery semantics.
- `frontend-api`: Typed detail/window queries and acknowledgement, explicit unknown/expired states, compatibility and schema coverage.
- `helm-cli-ls`: Headless access to the new observation contracts and tests asserting real file outcomes.
- `desktop-playwright`: Real queue/detail interactions and operation-specific visual acceptance.

## Impact

Touches helm-ops, helm-core dispatch, helm-api/schema/generated bindings, helm-cli, desktop queue/overlays/styles and affected TUI consumers, tests, specs and user/developer documentation. No new dependency, daemon, setting, environment variable, theme default or listing-density change is planned. Keep existing query/command shapes working through additive APIs; update exhaustive consumers and snapshots together.

Depends on `workspace-shell-redesign` finishing and syncing its queue-ui requirement before this change is implemented or archived. This follow-on replaces the shell's aggregate-only multiple-job presentation; it does not reopen its completed tasks. Read [delivery order](../../../../design/workspace-refresh/PLAN.md), [operations design and four mockups](../../../../design/workspace-refresh/OPERATIONS.md), and [visual contract](../../../../design/workspace-refresh/VISUAL-CONTRACT.md). New mockups remain proposed references; this planning request does not assert exact-image approval or runtime completion.

## Non-goals

Downstream [workspace-network-recovery](../2026-09-19-workspace-network-recovery/proposal.md)
will consume this queue/detail observation for provider-owned retry and location
links, after the [network browser](../2026-09-13-workspace-network-browser/proposal.md) and
[connections](../2026-09-14-workspace-network-connections/proposal.md) changes. Those changes
own the new network behavior; this change's 31 tasks and execution scope remain
unchanged.

Queue reordering, new retry/run-now commands, global pause/cancel, retention preferences, speed graphs, changes to conflict/undo safety, unrelated shell/pane redesign and new test infrastructure. Detailed progress is required scope, not a deferrable cosmetic enhancement.

## Decision record

This change is recorded as ADR-0105 (`docs/adr/0105-engine-owned-transfer-observation.md`).
