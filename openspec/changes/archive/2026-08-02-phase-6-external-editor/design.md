## Context

ARCHITECTURE §7.1 binds F4 to “Edit file.” MVP-PLAN Phase 6 ships external
editor only (no internal edit). ADR-0026 deferred editor config and platform
launch. Closest seams: `Trash` injectable port, `view.open` / `file.create`
command wiring, `VfsProvider::to_os_path` (LocalProvider OK; archive/remote
→ `VfsError::Unsupported`).

## Goals / Non-Goals

**Goals:**

- F4 / `file.edit` opens the configured external editor on the cursor (or
  explicit) **file** when it has a local OS path.
- Editor resolution: `VISUAL` then `EDITOR` (structured config deferred to
  Phase 7 settings UI unless a trivial optional env override is already
  patterned — prefer env for this slice).
- Non-local / archive: typed Unsupported-class error with action hint (use a
  local path / copy out); no temp materialize.
- Detached spawn; Fake launcher + e2e stub script for CI.
- helm-cli product loop (P2).

**Non-Goals:**

- Internal editor; create-and-edit on Shift+F4; waiting for editor exit;
  remote temp checkout; GUI settings panel; desktop pane chrome.

## Decisions

1. **Command id `file.edit`** — pairs with `file.create`; TC “edit file.”
   Alternative `edit.open` rejected as a new namespace without benefit.

2. **Platform `EditorLauncher` trait** (mirror `Trash`) — `launch(editor:
   &Path, file: &Path) -> Result<(), EditorError>` or
   `launch(cmdline: &str, file: &Path)`. Real impl parses editor as program
   (+ optional simple argv); Fake records calls. Core never calls
   `std::process` directly.

3. **Resolution order** — `VISUAL`, then `EDITOR`. Empty/missing →
   `EditorNotConfigured` with hint. No structured TOML in this slice (Phase 7).

4. **Path gate** — `to_os_path`; on `Unsupported` map to domain error with hint
   that remotes/archives cannot be opened in an external OS editor. Directories
   refused before spawn.

5. **Detached spawn** — do not wait; success means process started. Spawn
   failures (ENOENT) are typed errors.

6. **CLI** — `helm-cli edit <path>` one-shot; workspace `exec file.edit`.
   Injection: env `EDITOR`/`VISUAL` pointing at stub, or CLI flag for Fake if
   trash-style flag already exists pattern — prefer env + real Os launcher for
   e2e authenticity with stub script.

## Risks / Trade-offs

- [EDITOR is a shell string] → Mitigation: treat as program path for MVP
  (no full shell); document that `editor --flag` may need Phase 7; Fake tests
  use a single executable path.
- [GUI editors vs terminal EDITOR] → Prefer VISUAL first (file-manager UX).
- [Detached orphans] → Acceptable for F4; same as TC.

## Migration Plan

Ship unbound → bound F4; no data migration. Rollback = unbind + remove command
(no persisted state).

## Open Questions

None — approvals waived; env-only config confirmed for this slice.
