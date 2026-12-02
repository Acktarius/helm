# 0025. Recoverable delete is OS trash via platform; never VFS delete

- **Status**: Accepted — **partially superseded by ADR-0029** for `to_os_path` Unsupported and [ADR-0160](0160-let-windows-request-consent-for-recycling.md) for Windows recycling and refusal guidance
- **Date**: 2026-07-31
- **Area**: helm-platform / helm-ops / commands
- **Related**: openspec/changes/archive/2026-07-31-phase-3c-os-trash/, ADR-0020, ADR-0021, ADR-0029, openspec/specs/os-trash/spec.md, openspec/specs/operation-engine/spec.md

## Context

Total Commander binds F8/Delete to *delete to the recycle bin*. Permanent delete
already shipped as Shift+Delete through `VfsProvider::delete`. Binding F8/Delete
to that path would invert TC meaning irreversibly. Recoverable delete is an OS
facility (freedesktop Trash / Recycle Bin / macOS Trash) that ARCHITECTURE §5.5
places in `helm-platform`, outside the VFS trait.

## Decision

- `helm-platform` owns a portable `Trash` port (`move_to_trash`). Production uses
  OS backends (via the `trash` crate); tests inject `FakeTrash`.
- The operation engine accepts a thin `JobRequest::Trash`: one plan item per
  target, resolve VPath → OS path, call the trash port. After a **successful**
  OS-path resolve, trash items MUST NOT call `VfsProvider::delete`. Permanent
  delete remains VFS-only for Shift+Delete.
- Refusal **after** OS-path resolve (unsupported volume, permission, missing
  trash) fails the **item** with an actionable message that names Shift+Delete —
  never falls through to permanent delete.
- When `to_os_path` itself is **Unsupported** (archives, FakeVfs), see
  **ADR-0029**: trash may delete via the provider so F8 is not a dead chord.
- Register `file.trash`; bind F8 and Delete to it. Shift+Delete stays
  `file.delete_permanent` only. `helm-cli trash` drives the same job path (P2).
- No in-Helm trash pane / trash-as-VFS-mount in this decision.

## Alternatives considered

- **Shell/CLI call platform trash directly** — rejected: no queue visibility; breaks P2
  parity with other file ops.
- **Fake in-tree `.Trash` via VFS** — rejected: not OS-recoverable; misleads users.
- **Bind F8/Delete to permanent delete until trash exists** — rejected: TC semantics
  make that a one-way mistake.
- **Auto-fallback to `VfsProvider::delete` on trash refusal** — rejected: silent
  data loss relative to user expectation of recoverability.

## Consequences

### Positive
- F8/Delete mean recoverable delete; Shift+Delete stays the explicit permanent path.
- Trash jobs appear in the ordinary queue UI with the same pause/cancel model.
- Fail-closed refuses keep permanent delete an intentional second action.

### Negative
- Network / unsupported volumes surface item failures until messaging softens.
- Engine needs an injectable trash port and OS-path resolution
  (`VfsProvider::to_os_path`) — a deliberate exception to “all mutation through VFS”.
- FakeTrash is the CI gate for recoverability; real OS trash is smoke-tested.

### Neutral
- Provider fast paths and Shift+F4 remain deferred and orthogonal.
- In-Helm restore / trash browser stays a future product decision.

## References

- Archive: `openspec/changes/archive/2026-07-31-phase-3c-os-trash/`
- Specs: `openspec/specs/os-trash/spec.md`, `openspec/specs/operation-engine/spec.md`,
  `openspec/specs/keymap/spec.md`, `openspec/specs/command-registry/spec.md`
- Code: `crates/helm-platform/src/trash.rs`, `crates/helm-ops/src/{job,plan,runner}.rs`,
  `apps/helm-cli` `trash` subcommand
