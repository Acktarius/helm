## Why

Coding agents never write to the managed folder. A live check on 2026-12-08 inside T3 Code → Claude Code found the default `TEMP`, no managed variables, no `helm-cli` on PATH, and PowerShell started with `-NoProfile`, so shell-profile hooks never run. Agent harnesses (T3 Code, Claude Code, Codex, Cursor) only inherit the environment of the program that started them, which on Windows comes from the user environment. Setting up a managed location must wire these tools automatically, and existing setups need a way to repair that wiring.

## What Changes

- **User environment:** with *Auto-configure tools*, Helm writes the stable cache variables of enabled tool profiles (sccache, npm, pnpm, pip, uv, Go, Gradle, Playwright — every profile value that uses only `{caches}` or `{scratch}`) to the persistent user environment: `HKCU\Environment` on Windows (exact backup and restore, change broadcast) and `~/.config/environment.d/50-helm-managed.conf` on Linux. macOS reports this item as unsupported. Per-worktree values (`CARGO_TARGET_DIR`) and per-session values never go there. This supersedes the rejection of `HKCU\Environment` writes in the unified-root design.
- **System-wide temp (opt-in, off by default):** `TEMP`/`TMP` in the user environment point to `<tmp location>/user-temp`, a pinned folder Helm never cleans inside.
- **Claude Code hook:** one marked `SessionStart` entry in `~/.claude/settings.json` appends `helm-cli managed env --shell bash --producer claude-code --pid ${CLAUDE_PID:-$PPID}` output to `CLAUDE_ENV_FILE`, so the Bash tool gets its own session temp folder and per-worktree build folder. Other hooks in the file stay untouched.
- **Shell hooks fixed:** hooks call `helm-cli` by its absolute path (fallback: PATH); a new `powershell` kind covers Windows PowerShell 5.1; the Documents folder comes from the Windows known-folder API; setup installs hooks only for installed shells.
- **Session reuse:** `managed env` returns the inherited session when `HELM_SESSION_ID`/`HELM_SESSION_DIR` name an open session, instead of creating a new folder each time.
- **Status, repair, remove:** `helm-cli managed wiring status|repair|remove [--dry-run] [--system-temp on|off] --json`. Status checks every item (user environment, each shell hook, Claude Code hook, folders, `helm-cli` path), shows what the current process sees, and on Windows starts `powershell -NoProfile -NonInteractive` with a freshly built user environment to show what a newly started agent will see.
- **Setup applies wiring:** adding a location with *Auto-configure tools* (desktop wizard or `config add-location --auto-configure-tools`) previews and applies the wiring; the wizard has a checkbox per item.
- **Repair button:** desktop Settings → Managed Folders gets a *Tool wiring* card (status table, *Repair wiring*, *Remove all wiring*, *Check again*) in place of the *External shell hook* card; the TUI's managed settings get the same status and actions.
- **Test seam:** `HELM_WIRING_SANDBOX=<dir>` routes every wiring store (user environment, profiles, Claude settings) to files under that folder.

## Capabilities

### New Capabilities

- `managed-tool-wiring`: Persistent user environment for stable tool variables, the opt-in system-wide temp folder, the Claude Code session hook, and status / repair / remove across CLI, desktop and TUI, including setup integration.

### Modified Capabilities

- `managed-sessions`: `managed env` reuses an inherited open session; the shell hook gains Windows PowerShell 5.1, the known-folder Documents path and an absolute `helm-cli` path.

## Impact

- `crates/helm-platform`: new `user_env`, `claude_hook`, `fresh_env` modules; `shell_hook` changes; `windows-sys` gains `Win32_System_Registry` and `Win32_System_Environment` features (`userenv` for `CreateEnvironmentBlock`).
- `crates/helm-core/src/managed`: new `wiring` module, `wiring.local.json` state beside `managed.local.toml`, session reuse in `sessions.rs`, add-location applies wiring.
- `crates/helm-api`: `ManagedWiring` command and report types (snapshot update).
- `apps/helm-cli`, `apps/helm-desktop` (Settings card, wizard), `apps/helm-tui` (managed settings).
- Docs: `managed-session-setup.md`, `user-guide.md`, `running-helm.md`, `agent-settings-guide.md`, `.env.example`, new ADR superseding the unified-root HKCU rejection.
- Writes outside Helm's own files (registry, shell profiles, `~/.claude/settings.json`): every write is previewed, marker- or backup-tracked and reversible.

## Decision record

[ADR-0185](../../../../docs/adr/0185-wire-agents-through-the-user-environment.md): agents and outside terminals are wired through the user environment (stable cache variables), one marked Claude Code SessionStart hook and shell-profile blocks, with every outside write recorded and reversible; the system-wide temp folder stays opt-in. Supersedes the `HKCU\Environment` rejection in ADR-0182.
