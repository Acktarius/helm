## Why

Phase 3’s exit checklist still includes **Shift+F4 new file**. Copy/move/rename/mkdir/trash/permanent-delete are live; creating an empty file beside the cursor is the last TC file-op gap before Phase 3 can close without waiting on an external editor.

## What Changes

- Add a thin **`JobRequest::CreateFile { path }`** (and wire submission) that publishes an empty file through `VfsProvider::write`, failing if the path already exists.
- Register **`file.create`** (name argument, mkdir-shaped), bind **`Shift+F4`**, wire the workspace handler.
- Reuse the desktop **name prompt** for `file.create`.
- Add **`helm-cli new-file`** on the same queued path (P2).
- Update keymap / command-registry / file-panel / operation-engine / frontend-api / helm-cli requirements accordingly.

**Explicitly not in this change:** F4 / external editor / “create and edit”; Ask/Overwrite conflict flows for create; provider fast paths; TUI.

## Capabilities

### New Capabilities

_(none — create-file is an engine/command extension, not a new platform port.)_

### Modified Capabilities

- `operation-engine`: accept and execute create-empty-file jobs through VFS write.
- `frontend-api`: create-file job submission shape, snapshot-guarded.
- `command-registry`: register `file.create`.
- `keymap`: bind `Shift+F4` to `file.create`.
- `file-panel`: Shift+F4 reaches the engine via name prompt + `file.create`.
- `helm-cli-ls`: `new-file` subcommand through the operation engine.
- `queue-ui`: create-file is queue-visible; collisions fail (no Ask park) by policy.

## Impact

- **Crates:** `helm-ops` (job/plan/runner/journal), `helm-api` / `helm-core` (command, keymap, dispatch, workspace handler).
- **Apps:** `helm-cli new-file`; desktop name-prompt gate for `file.create`.
- **Tests:** engine collide/settle; keymap/registry snapshots; CLI product loop; desktop F7-parity test for Shift+F4.
- **Docs:** `docs/running-helm.md`, `docs/MVP-PLAN.md` Phase 3 Shift+F4 status.

## Decision record

This change is recorded as ADR-0026 (docs/adr/0026-shift-f4-creates-empty-file-fail-on-exists.md).
