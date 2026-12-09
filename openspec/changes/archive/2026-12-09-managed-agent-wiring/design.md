## Context

Managed sessions reach tools through three paths today: Helm-launched terminals and the Command Dock (`sessions.auto_env`), an opt-in shell-profile hook, and hand-written agent hook examples. None reaches agent harnesses in practice:

- Agents start shells without profiles (Claude Code's PowerShell tool runs `powershell.exe -NoProfile -NonInteractive`).
- The `pwsh` hook targets the PowerShell 7 profile; agents on Windows use Windows PowerShell 5.1.
- The hook calls `helm-cli` from PATH and hides failures; `helm-cli` is usually not on PATH.
- Codex `SessionStart` hooks only add context; Cursor `sessionStart` env reaches later hooks only. Neither can set variables for tool commands.
- Claude Code's `SessionStart` hook can write `CLAUDE_ENV_FILE`; its Bash tool sources it, but on Windows its PowerShell tool drops any value containing `/` or `\` (Claude Code hooks docs, v2.1.296+).

The one layer every harness inherits is the environment of its launcher, which on Windows is built from `HKCU\Environment`.

## Goals / Non-Goals

**Goals:**
- A managed location set up with *Auto-configure tools* makes every agent harness write caches into the managed folder after the harness restarts.
- Claude Code's Bash tool gets a per-session temp folder and per-worktree build folder.
- One status check tells the user exactly what a newly started agent will see; one repair action fixes existing setups; one remove action undoes everything.

**Non-Goals:**
- Per-session temp folders for Codex, Cursor or Claude Code's PowerShell tool (their hooks cannot deliver path values).
- Shipping `helm-cli` in the MSI (follow-up).
- Changing PATH.
- macOS persistent user environment.

## Decisions

### 1. Stable variables go to the user environment

A variable is *stable* when its profile template uses only `{caches}` or `{scratch}` (no `{tmp}`, `{repo}`, `{worktree_hash}`). Stable variables of enabled profiles are expanded against `sessions.caches` / `sessions.scratch` and written to the user environment. `CARGO_TARGET_DIR` and session variables stay out.

- **Windows:** `HKCU\Environment` via `RegSetValueExW` (`REG_SZ`), then `SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, "Environment")`. Before the first write of a name Helm records the previous value and type (`REG_SZ`/`REG_EXPAND_SZ`/absent) in `wiring.local.json`.
- **Linux:** a Helm-owned `~/.config/environment.d/50-helm-managed.conf` (`NAME=value` lines); the whole file is Helm's.
- **macOS:** item reported `unsupported` with the shell hook as the fix.

**Supersedes** the unified-root design's rejection of `HKCU\Environment` writes. Its reasons are answered: per-worktree values are excluded, writes are recorded and reversible, and remove restores the previous values.

**Alternative rejected:** Claude Code `env` in `settings.json` — covers one harness only; the user environment covers all of them.

### 2. Ownership and removal

`wiring.local.json` (machine-local, beside `managed.local.toml`) records: user-env names Helm wrote with the value written and the backup; shell profiles and the Claude settings file Helm touched; the system-temp choice. Remove restores a backup only when the current value still equals what Helm wrote; a changed value is reported as `conflict` and left alone. Repair is idempotent: items already correct are reported `ok` and not rewritten. When the managed config no longer yields a value (location removed, profile disabled), repair removes that owned value.

### 3. System-wide temp (opt-in)

`--system-temp on` adds `TEMP` and `TMP` = `<sessions.root location>/tmp/user-temp` (bucket path per layout) to the stable set, creates the folder, and writes a lease with `pinned: true`, producer `helm-wiring`. Helm never plans the folder or its contents for cleanup. The UI and CLI help warn that programs cannot write temp files when that drive is missing at sign-in. Status flags a missing folder as `missing`.

### 4. Claude Code hook

One entry in `~/.claude/settings.json` under `hooks.SessionStart`:

```json
{ "hooks": [ { "type": "command", "shell": "bash", "timeout": 15,
  "statusMessage": "Helm managed folders",
  "command": "\"<abs helm-cli>\" managed env --shell bash --producer claude-code --pid \"${CLAUDE_PID:-$PPID}\" --repo \"${CLAUDE_PROJECT_DIR:-$PWD}\" >> \"$CLAUDE_ENV_FILE\" 2>/dev/null || true" } ] }
```

The entry is identified by `statusMessage == "Helm managed folders"`. Install replaces Helm's entry or appends it; remove deletes only it (and an emptied `SessionStart` array). Other keys and hooks keep their values; the file is rewritten with serde_json's default sorted keys and 2-space indentation (Claude Code writes sorted keys). Malformed JSON, a symlink or a non-object root refuses with a fix. `managed env --shell bash` already prints `export NAME='value'` lines, which Claude Code accepts as plain assignments.

### 5. Shell hooks

- New `ShellHookKind::WindowsPowerShell` → `<Documents>\WindowsPowerShell\Microsoft.PowerShell_profile.ps1`; `Pwsh` → `<Documents>\PowerShell\…`. Documents comes from `SHGetKnownFolderPath(FOLDERID_Documents)`.
- `render_block` takes the resolved `helm-cli` path: the hook tests that path first and falls back to `helm-cli` on PATH.
- Setup and repair install for installed shells only: Windows PowerShell (always on Windows), PowerShell 7 when `pwsh` is found on PATH, bash when `~/.bashrc` exists or bash is found.

### 6. Session reuse

When its environment has `HELM_SESSION_ID` and `HELM_SESSION_DIR`, the CLI first calls `ManagedStore::reuse_session` with them (a separate entry point, so the `ManagedFolderCommand::Env` shape that existing tests build stays unchanged). The status, repair and remove operations are one read-style `Query::ManagedWiring` for the same reason. Core reuses the session when the folder's lease exists, its `session` equals the id, and `ended` is unset; it re-expands profile variables for the requested repo and creates nothing. Otherwise it creates a session as before.

### 7. Status and the fresh-environment probe

`managed wiring status` returns one row per item: `id`, plain label, `state` (`ok`, `missing`, `stale`, `conflict`, `unsupported`, `off`), `target` (registry key, file path), `detail` and `fix`. For each stable variable it reports three values: expected, persisted (user environment), and current process. A persisted-but-not-current value says "restart programs started before the change (for example T3 Code)". Running status from inside an agent therefore shows what that agent sees.

On Windows, `fresh_env::probe(names)` builds a new environment with `CreateEnvironmentBlock(token, FALSE)` (what Explorer gives a newly started program), starts `powershell.exe -NoProfile -NonInteractive -Command` with that block, and reads the named variables. Elsewhere the probe reports `unsupported` and status relies on the store comparison. Status never creates sessions or writes files.

### 8. Stores and the sandbox seam

Core takes a `WiringStores` bundle of trait objects (`UserEnvStore`, `ShellProfileStore`, `ClaudeSettingsStore`, `ShellDetector`, `FreshEnvProbe`). `HELM_WIRING_SANDBOX=<dir>` selects file-backed stores rooted at that folder (`user-env.json`, `home/…`), a detector that reports all shells, and a probe that reads `user-env.json`. CLI and desktop tests use it; real stores are used otherwise.

### 9. Setup integration and frontends

- Core `ManagedConfigEdit::AddLocation` stays config-only. The CLI `config add-location --auto-configure-tools` then runs `wiring repair` and adds its report under `wiring`. `--no-wiring` skips it. With `--dry-run` nothing is saved, so no wiring runs either: a wiring preview at that point would describe the configuration without the new location. Preview it with `wiring repair --dry-run` after saving.
- Desktop wizard: when *Auto-configure tools* is on, the review step lists the wiring items from `wiring status` with a checkbox each (system temp unchecked; `helm-cli` and the session folders are not choices) and, after the location is saved, runs `repair` with `only` set to the checked items plus the session folders. If status cannot be read, the wizard says so and saves the location without wiring.
- Desktop Settings → Managed Folders: *Tool wiring* card replaces *External shell hook*.
- TUI managed settings: a *Tool wiring* row with status and repair / remove (confirmation prompt).

## Risks / Trade-offs

- [Registry write leaves stale values if Helm is deleted without remove] → values point to existing cache folders; status and remove remain available from any `helm-cli`; documented.
- [System temp on a missing drive breaks programs at sign-in] → opt-in, off by default, warning in UI and CLI.
- [Rewriting `~/.claude/settings.json` reformats it] → sorted keys match Claude Code's own output; only Helm's entry changes semantically; tests compare parsed JSON.
- [Harnesses must restart to see user-env changes] → status shows the persisted-vs-current gap and says so.
- [Claude Code PowerShell tool gets no per-session paths] → documented; status row explains.

## Migration Plan

Existing users press *Repair wiring* (or `helm-cli managed wiring repair`). Nothing changes until repair or add-location runs. Remove undoes it.

## Open Questions

None.
