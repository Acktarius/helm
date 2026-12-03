# 0046. Open-terminal uses a platform TerminalLauncher port

- **Status**: Accepted
- **Date**: 2026-08-02
- **Area**: helm-platform / helm-core
- **Related**: openspec/changes/archive/2026-08-02-phase-6-dir-sizes-terminal/, ADR-0044

## Context

Phase 6 needs “open terminal here” (TC F9-adjacent). External editor already
uses an injectable `EditorLauncher` (ADR-0044). Dir sizes already live on
`select.toggle_size` / Space.

## Decision

- Add `TerminalLauncher` in `helm-platform` (`OsTerminalLauncher` + `FakeTerminal`).
- Resolve the saved `tools.terminal` executable, then `HELM_TERMINAL`, then the
  platform default. The Tools preference was added on 2026-12-03. Windows
  defaults to Command Prompt. An unresolved program returns a typed error.
- Core command `shell.open_terminal` (keymap `F9`) maps the active pane through
  `to_os_path` and launches without waiting; remotes/archives refused.
- Keep `Space` → `select.toggle_size` for async directory size (no new binding).

## Alternatives considered

- **Reuse EditorLauncher** — rejected: different argv/cwd semantics and env vars.
- **Always require HELM_TERMINAL** — rejected: bad UX; default then env override.

## Consequences

### Positive
- CI can stub the terminal; production uses OS defaults.
- Same local-only boundary as F4 edit.

### Negative
- Non-local panes cannot open a terminal without copy-out (intentional).

## References

- Archive: `openspec/changes/archive/2026-08-02-phase-6-dir-sizes-terminal/`
