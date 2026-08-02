## Why

Phase 6 MVP requires **F4** to open the user's configured external editor.
Internal editing is post-MVP; Shift+F4 already creates empty files (ADR-0026)
but left F4 unbound. Operators need a headless, P2-proven path from cursor
file → OS path → spawn editor, with a clear refusal for remote/archive paths.

## What Changes

- Add **external editor** capability: resolve editor (`VISUAL` then `EDITOR`),
  map VPath → OS path via `to_os_path`, spawn detached process.
- Register command **`file.edit`**; default keymap **`F4`**.
- Typed errors: editor not configured; path has no OS mapping (remote/archive);
  directories refused; spawn failures.
- Injectable `helm-platform` launcher port + Fake for tests; e2e with a fake
  editor script that records argv.
- `helm-cli` one-shot + workspace `exec`; docs; ADR at archive.

**Not in this change:** internal editor, Shift+F4 create+edit, temp materialize
for remotes, desktop/TUI chrome, blocking wait-for-editor.

## Capabilities

### New Capabilities

- `external-editor`: Resolve configured editor, launch on local OS paths,
  refuse non-local / directories with typed errors; Fake + CLI product loop.

### Modified Capabilities

- `command-registry`: Register `file.edit` (optional path; default cursor).
- `keymap`: Bind `F4` → `file.edit` (Shift+F4 remains `file.create`).
- `helm-cli-ls`: One-shot `edit` subcommand exercising the real stack.

## Impact

- **Crates:** `helm-platform` (EditorLauncher), `helm-core` (command/handler),
  `helm-cli` (+ tests/e2e), docs / MVP-PLAN Phase 6d.
- **Downstream:** frontends later dispatch `file.edit` / F4; P2 done via CLI.
- **Deps:** none new — `std::process::Command` behind the platform port.

## Decision record

This change is recorded as ADR-0044
(`docs/adr/0044-external-editor-platform-port.md`) — F4 / `file.edit` opens
the configured external editor through an injectable platform launcher;
`VISUAL` then `EDITOR`; local `to_os_path` only; remotes/archives refuse with
an action hint; no internal editing.
