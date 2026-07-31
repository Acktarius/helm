# 0026. Shift+F4 creates an empty file via the engine; Fail on exists; no editor yet

- **Status**: Accepted
- **Date**: 2026-07-31
- **Area**: helm-ops / helm-core / commands
- **Related**: openspec/changes/archive/2026-07-31-phase-3d-shift-f4-new-file/, ADR-0020, ADR-0022, openspec/specs/operation-engine/spec.md

## Context

ARCHITECTURE §7.1 binds `Shift+F4` to “Create new file and edit.” Phase 3’s exit
list needed the create half before an external editor (F4) exists. Other
keystroke file ops submit under `ConflictPolicy::Ask` so the desktop conflict
card can answer; blindly using Ask for create would park on a name that already
exists when the intended MVP behaviour is refuse-without-overwrite.

## Decision

- Empty create is a thin queued job: `JobRequest::CreateFile { path }`, executed
  through `VfsProvider::write` + finish with zero bytes — the mkdir twin, not a
  direct workspace VFS call and not a fake empty copy.
- Register `file.create` (name argument); bind `Shift+F4`; reuse the desktop name
  prompt; `helm-cli new-file` on the same path (P2).
- Desktop/workspace submission for create uses **`ConflictPolicy::Fail`**: an
  existing path fails the item and never opens the conflict card. Other keystroke
  file ops remain Ask.
- This change is **create-only**. Opening an editor after create stays deferred
  with F4 / external-editor work.

## Alternatives considered

- **Create and launch external editor now** — rejected: pulls editor config and
  platform launch into Phase 3 exit; F4 is still unbound.
- **Sync VFS write from the workspace handler** — rejected: skips queue UI /
  journal / CLI parity.
- **Ask / Overwrite for create like copy** — rejected for this slice: create
  means a new name; Fail matches mkdir’s usual “already exists” expectation
  without a conflict dialog for a zero-byte publish.

## Consequences

### Positive

- Phase 3 exit gains Shift+F4 without waiting on the editor.
- Fail-on-exists keeps create from silently clobbering through create-or-replace write.
- Queue visibility matches mkdir and other file ops.

### Negative

- TC muscle memory that expects “create and edit” gets create-only until F4 lands.
- Keystroke ops are no longer uniform on Ask — create is the documented exception.

### Neutral

- Streaming `helm-cli write` remains a separate content path; `new-file` is empty + queued.

## References

- Archive: `openspec/changes/archive/2026-07-31-phase-3d-shift-f4-new-file/`
- Specs: operation-engine, command-registry, keymap, file-panel, helm-cli-ls, queue-ui, frontend-api
- Code: `helm-ops` CreateFile plan/runner; `file.create` / Shift+F4; `helm-cli new-file`
