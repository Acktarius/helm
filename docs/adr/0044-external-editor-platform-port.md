# 0044. F4 opens external editor via platform port; local OS paths only

- **Status**: Accepted
- **Date**: 2026-08-02
- **Area**: helm-platform / helm-core / helm-cli / Phase 6 external editor
- **Related**: openspec/changes/archive/2026-08-02-phase-6-external-editor/,
  ADR-0026, MVP-PLAN Phase 6 slice 6d
- **Amended by**: [ADR-0191](0191-tracked-remote-and-archive-edit-sessions.md)

## Context

ARCHITECTURE §7.1 binds F4 to “Edit file.” MVP defers an internal editor;
ADR-0026 shipped Shift+F4 create-only and left F4 unbound. Operators need a
P2-proven path: configured editor → local OS path → detached spawn, without
pretending remotes/archives are editable in-place.

## Decision

- **Command / keymap:** `file.edit` bound to `F4`. Optional path; default
  active-pane cursor. `Shift+F4` remains `file.create` (create-only).
- **Editor resolve:** `VISUAL` then `EDITOR`. Missing → typed
  `EditorNotConfigured`. Structured settings UI deferred to Phase 7.
- **Platform port:** injectable `EditorLauncher` (`OsEditorLauncher` /
  `FakeEditor`) in `helm-platform`; core never calls `std::process` directly.
  Detached spawn; do not wait for editor exit.
- **Path gate:** `VfsProvider::to_os_path` — local only. Unsupported
  (remote/archive) → typed error with action hint (use local path / copy
  out). Directories refused. No temp materialize in this slice.
- **Ship CLI/core** (`helm-cli edit` + e2e stub script); desktop/TUI chrome
  deferred.

## Alternatives considered

- **Ad-hoc `Command::spawn` in core** — rejected: skips Fake inject / P4
  platform seam (Trash pattern).
- **Temp-materialize remotes then edit** — rejected for this slice; prefer
  typed Unsupported + hint.
- **Internal editor on F4** — post-MVP; contradicts Phase 6 scope.

## Consequences

### Positive

- TC muscle memory for F4; clear env contract; CI via Fake + stub EDITOR.
- Remotes fail closed instead of surprising half-open temp files.

### Negative

- Editor value treated as program path (no full shell parsing) until Phase 7.
- Shift+F4 still does not open the editor after create.

### Neutral

- ADR-0026’s “no editor yet” is superseded for F4; create-only Shift+F4 stands.

## References

- Code: `helm-platform` `editor`; `helm-core` `workspace/edit.rs` /
  `file.edit`; default keymap `F4`; `helm-cli edit`
- Product loop:
  `openspec/changes/archive/2026-08-02-phase-6-external-editor/scripts/e2e-external-editor.sh`
