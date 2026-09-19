## Why

A missing network location can redirect a restored tab to Home, while an interrupted transfer and its pane need different recovery actions. Preserve the user's remote destination and explain what can actually recover without promising unsupported SMB resume.

## What Changes

- Add an unavailable remote route that retains endpoint, relative path and bounded last-loaded state while disabling unsafe file actions.
- **BREAKING (restore behavior):** keep unavailable remote tabs instead of silently redirecting them to a local root; retain local/corrupt-path fallback and fail closed on remote/local collisions.
- Restore usable local tabs promptly and observe silent opted-in reconnects before publishing live remote listings.
- Expose existing SFTP retry stages and Stop retrying through one provider-owned recovery path; SMB remount remains explicit.
- Connect authoritative provider/job recovery observations to operations bands/details and location-scoped failure messages.
- Group startup issues without erasing individual reasons; retain exact disconnect/forget semantics.
- Prove N13–N14 plus startup, deliberate disconnect, denied-folder, failed-restore and job-state variants.

## Capabilities

### New Capabilities

- `remote-recovery`: Unavailable pane intent, safe recovery actions and provider-specific interruption semantics.

### Modified Capabilities

- `workspace-session`: Nonblocking local restore and preserved unavailable remote routes.
- `connection-manager`: Silent startup scheduling and per-location restore coordination.
- `desktop-shell`: Prompt local availability and structured bounded startup/restore diagnostics.
- `desktop-connections`: Grouped dismissible startup summary and per-location recovery entry.
- `remote-connect`: Observable SFTP retries and cancellation without a second retry loop.
- `operation-engine`: Bounded provider-recovery observation without changing write safety.
- `queue-ui`: Truthful Waiting/Needs attention integration with operation details.
- `frontend-api`: Recovery snapshots and addressed controls, with schema/consumer coverage.
- `helm-cli-ls`: Headless restore, collision, retry and byte-outcome acceptance.
- `desktop-playwright`: Native interruption, unavailable-route and startup acceptance.

## Impact

Touches core restore/locations, SFTP connection handle, operation observation, desktop startup bridge/panes/queue, API, CLI and TUI. Reuses session route encoding from browser and attempts from connections. No new provider, daemon, dependency or blanket transfer-resume feature.

Depends on [workspace-network-connections](../workspace-network-connections/proposal.md) completing and syncing, transitively browser, shell and operations. Order 8 in the [plan](../../../design/workspace-refresh/PLAN.md). Read [network design](../../../design/workspace-refresh/NETWORKING.md), [N13–N14](../../../design/workspace-refresh/NETWORK-MOCKUPS.md) and [operations design](../../../design/workspace-refresh/OPERATIONS.md). This is planned implementation, not evidence that recovery has shipped.

## Decision record

This change is recorded as ADR-0115 (docs/adr/0115-reconnect-before-live-remote-listing.md).

## Non-goals

Unproven SMB offset resume, automatic restart of writes, new retry schedules, a network-specific job queue, cloud/offline file synchronization and new test infrastructure. Existing SFTP byte-exact reconnect guarantees and global Undo safety remain mandatory.
