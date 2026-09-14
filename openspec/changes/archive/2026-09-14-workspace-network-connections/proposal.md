## Why

Manual setup and saved-connection management use inconsistent forms and conflate connection, opening, saving and credentials. Slow or late results need explicit core-owned attempts so the UI can remain responsive without opening over a tab the user has moved away from.

## What Changes

- Add observable bounded connection attempts with typed stages, deadlines, explicit cancellation/OS-wait abandonment and guarded navigation.
- Reuse one address-first SMB/SFTP editor for Add/Edit, sign-in and server-trust steps; make credential storage opt-in.
- Add a saved-location list/detail manager, explicit Save/Cancel, safe rename/forget, mount selection and busy-disconnect explanation.
- **BREAKING (store format):** migrate nickname-keyed saved records to stable opaque IDs while preserving legacy nickname CLI entry points and credentials.
- Separate connected, opened, saved and keychain-write outcomes; retry only the failed step.
- Prove N06–N12, N15–N16, N18, N20–N21 and integration with N19.

## Capabilities

### New Capabilities

- `connection-attempts`: Core attempt lifecycle, bounded work, cancellation, staged outcomes and safe completion.

### Modified Capabilities

- `connection-manager`: Stable saved IDs, atomic migration, safe record editing and legacy compatibility.
- `desktop-connections`: Unified editor/manager, opt-in credential storage, complete trust prompts and explicit outcomes.
- `assisted-network-mount`: Guarded OS handoff completion and truthful Stop waiting semantics.
- `frontend-api`: Attempt/record queries and commands with secret-free snapshots and typed errors.
- `helm-cli-ls`: Headless attempt/record control and persistence/cancellation product loops.
- `desktop-playwright`: Native setup, prompt, manager and lifecycle acceptance.

## Impact

Touches core connections/workspace, platform mount/credential adapters, SFTP connect wiring, API/schema, CLI, desktop overlays and affected TUI consumers. Preserve current provider ownership, exact SMB identities, host-key mismatch refusal and silent startup policy. No new dependency or credential format is introduced.

Depends on [workspace-network-browser](../2026-09-13-workspace-network-browser/proposal.md) completing and syncing; follows it as order 7 in the [plan](../../../../design/workspace-refresh/PLAN.md). [workspace-network-recovery](../../workspace-network-recovery/proposal.md) consumes these attempts at order 8. Read [NETWORKING.md](../../../../design/workspace-refresh/NETWORKING.md) and its [mockups](../../../../design/workspace-refresh/NETWORK-MOCKUPS.md). Images are proposed references; requirements define truthful states and corrections.

## Non-goals

New protocols, SSH-agent/private-key UI without provider support, native SMB, forced disconnect, automatic discovered-server mounting, transfer retry policy changes and unavailable-tab restore. The next change owns recovery.

## Decision record

This change is recorded as ADR-0113 (docs/adr/0113-saved-connection-records-use-stable-ids.md)
and ADR-0114 (docs/adr/0114-core-owned-bounded-connection-attempts.md).
