# 0026. Second frontend is in-process helm-tui over the same core

- **Status**: Accepted
- **Date**: 2026-07-31
- **Area**: apps/helm-tui / keymap / P2
- **Related**: openspec/changes/archive/2026-07-31-phase-3-5-helm-tui-skeleton/, ADR-0017, ADR-0019, ADR-0023, openspec/specs/helm-tui/spec.md, openspec/specs/keymap/spec.md

## Context

Phase 3½ needs a second real frontend so P2 is not desktop-only: Helm must run in
a plain terminal (including over ssh) against the same `Workspace` and operation
engine. Terminals steal or cannot deliver some TC chords; bindings are data in
core, so the fix is a **variant map**, not a second resolution algorithm in the
frontend.

## Decision

- `helm-tui` is a thin ratatui/crossterm shell: open/attach mirrors the desktop
  (`HELM_QUEUE_DIR` / platform default queue, journal open, attach engine,
  **no** auto-resume). Browse failure must never require a successful attach.
- Rows, cursor, and selection come from core queries (`ListWindow` / Workspace);
  the TUI holds viewport scroll geometry only.
- Ship `terminal.toml` + `default_keymap_with_terminal()` in `helm-core`:
  `Keymap::layered(default, variant)`. F3–F8, Tab, Enter, Backspace stay on the
  base map; the variant only adds terminal-safe alternates.
- Name prompt and conflict banner are UI modes that still dispatch ordinary
  `Execute` / `ResolveConflict` commands — no parallel write path.
- ssh for this phase means “run the binary on the remote host’s local FS,” not
  Phase 5 remotes.

## Alternatives considered

- **Browse-only skeleton** — rejected: Phase 3½ exit needs F5–F8 through the queue.
- **Extract shared shell crate now** — deferred: thin duplication of open/attach is
  cheaper than a premature shared layer.
- **Hard-code terminal chords in the TUI** — rejected: violates ADR-0017 / keymap-as-data.
- **Separate SFTP-aware TUI** — out of scope (Phase 5).

## Consequences

### Positive
- Second frontend proves P2 without a display.
- Terminal chord gaps are data diffs, reviewable like the default map.
- Queue/file-ops parity with desktop/CLI stays one engine path.

### Negative / follow-up
- Open/attach logic is duplicated with desktop until a shared helper is justified.
- Viewer, palette, hotlist, and themes remain deferred.
- Some desktop-only chords still have no terminal alternate (e.g. Alt+F1 vs Ctrl+D).

## References

- `docs/ARCHITECTURE.md` §7.2 (terminal keymap variant)
- `docs/MVP-PLAN.md` Phase 3½
- `docs/running-helm.md` § The terminal shell (`helm-tui`)
