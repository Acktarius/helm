## Why

F8 and Delete must mean recoverable delete to a Total Commander user. Permanent
delete already ships as Shift+Delete through the engine, but those chords stay
unbound by contract until `helm-platform` can move paths into the OS trash.
Phase 3C closes that gap so the Phase 3 exit (F5–F8) is reachable without an
in-Helm trash browser.

## What Changes

- Add a portable **`Trash`** API in `helm-platform` (Linux / Windows / macOS +
  injectable fake for tests).
- Add a thin **`JobRequest::Trash`** (and wire submission) so each selected path
  becomes one plan item that calls platform trash — visible in the queue UI,
  never routed through `VfsProvider::delete`.
- Register **`file.trash`**, bind **F8** and **Delete**; keep
  `file.delete_permanent` on Shift+Delete.
- Add **`helm-cli trash`** (and workspace chord) on the same job path (P2).
- When trash is unavailable or refused: **fail the item** with an actionable
  error — never fall through to permanent delete.
- Flip keymap / command-registry / file-panel / queue-ui requirements that
  currently forbid trash-shaped commands and bindings.

**Explicitly not in this change:** in-Helm trash pane / trash-as-VFS-mount /
restore UI; provider fast paths; Shift+F4 new file; auto-fallback to permanent
delete.

## Capabilities

### New Capabilities
- `os-trash`: platform trash port, thin trash job, `file.trash` command + F8/Delete
  bindings, CLI trash driver, fail-closed when OS trash cannot accept a path.

### Modified Capabilities
- `keymap`: bind F8 and Delete to `file.trash`; remove “unbound until trash” guard.
- `command-registry`: register `file.trash`; remove “no trash command” requirement.
- `file-panel`: F8/Delete reach the engine as trash once platform trash exists.
- `queue-ui`: document trash as a queue-visible file op alongside permanent delete.
- `frontend-api`: add trash job submission shape if the wire enums grow.
- `operation-engine`: accept and execute `JobRequest::Trash` via platform (not VFS delete).

## Impact

- **Crates:** `helm-platform` (Trash trait + backends + FakeTrash); `helm-ops`
  (trash job / plan / runner); `helm-api` / `helm-core` (command, keymap, dispatch);
  possibly mount→OS path resolution helpers.
- **Apps:** `helm-cli trash`; desktop inherits F8/Delete via keymap (no new chrome).
- **Tests:** FakeTrash recoverability; registry/keymap flips; CLI product loop.
- **Docs:** `docs/running-helm.md`, `docs/MVP-PLAN.md` Phase 3 trash status.

## Decision record

This change is recorded as ADR-0025 (docs/adr/0025-recoverable-delete-is-os-trash-via-platform.md).
