## Why

The November 17 desktop audit found that a 135k-file transfer spends 1.5 seconds checking the dialog and another 2 seconds confirming it. Folder refreshes also invalidate an otherwise unchanged choice. Phase 2 makes the handoff prompt while preserving exact source identity and durable queue acceptance.

## What Changes

- Keep transfer captures valid across unrelated listing updates, while refusing changed selections, cursor identities, tabs, folders and mount routing.
- Validate shared source/destination folder evidence once, retaining conservative checks for nested mounts, aliases and cross-provider transfers.
- Reuse the current successful destination validation at confirmation; prepare request encoding and bounded reconciliation before confirmation.
- Accept a durable request promptly, then scan and journal its execution plan in the existing job worker, visible as Preparing.
- Measure dialog readiness and Enter-to-close/job visibility in the real Windows release app with 135k selected files.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `workspace-session`: refresh-stable transfer captures, folder-group validation and revision-fenced confirmation reuse.
- `queue-persistence`: prepared request encoding must preserve durable acceptance and worker-side planning.
- `vfs-provider`: native names retain shared immutable storage while preserving exact bytes and value semantics.
- `transfer-request`: opening a request does not refresh unchanged panes.

## Impact

Core transfer/session/reconciliation, VFS routing, operation submission/journal, desktop bridge and headless CLI consumers. The public API is unchanged. Journal format 7 adds compact shared-parent intents with a lazy, durable version declaration; existing formats remain readable and ordinary request shapes stay compatible. No dependency change. Engine throughput/progress, keyboard/cursor work and audit phases 3–6 remain separate.

## Decision record

This change is recorded as [ADR-0141](../../../../docs/adr/0141-accepted-transfers-commit-compact-intent.md): accepted transfers commit a compact intent before acknowledgement.
