## Why

Phase 6 exit still lists Space-computed directory sizes and “open terminal here”
as unfinished. Dir-size compute/cache already lives in core (`select.toggle_size`),
but lacks a helm-cli product loop and Phase 6 documentation. Opening a platform
terminal in the active pane’s local directory has no command, launcher, or P2 path.

## What Changes

- Prove and document **directory size on Space**: keep `select.toggle_size`;
  cancellable async walk; size cached on the listing row; helm-cli e2e.
- Add **open terminal here**: `shell.open_terminal`, injectable
  `TerminalLauncher` in `helm-platform`, local `to_os_path` only, typed refuse
  for non-local; default binding `F9`; helm-cli + e2e.
- Update MVP-PLAN Phase 6 (6a–6f shipped, exit met headlessly).

**Not in this change:** desktop/TUI chrome, embedded terminal panel, remote
materialize-then-shell, separate size-without-toggle command (`view.dir_size`).

## Capabilities

### New Capabilities

- `open-terminal`: Spawn a platform terminal/shell with cwd = active pane
  directory when that path has a local OS mapping; refuse non-local with typed
  error; Fake + CLI product loop.

### Modified Capabilities

- `selection-model`: Clarify that completed directory sizes are cached on the
  listing (`Row.size`) for the current enumeration and are queryable (product-
  loop obligation). Existing Space/async/cancel requirements remain.
- `command-registry`: Register `shell.open_terminal`.
- `keymap`: Bind `F9` → `shell.open_terminal` (Space remains `select.toggle_size`).
- `helm-cli-ls`: One-shot / workspace paths for dir-size proof and open-terminal.

## Impact

- **Crates:** `helm-platform` (TerminalLauncher), `helm-core` (command/handler/
  keymap), `helm-cli` (+ tests/e2e), docs / MVP-PLAN Phase 6.
- **Downstream:** frontends later dispatch `shell.open_terminal` / F9; P2 via CLI.
- **Deps:** none new — `std::process::Command` behind the platform port.

## Decision record

- ADR: [`docs/adr/0046-terminal-launcher-platform-port.md`](../../../../docs/adr/0046-terminal-launcher-platform-port.md)
