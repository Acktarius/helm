## 1. Platform stores

- [x] 1.1 `helm-platform::user_env`: `UserEnvStore` trait (get with type, set, delete, broadcast); Windows `HKCU\Environment` store (REG_SZ / REG_EXPAND_SZ kept, `WM_SETTINGCHANGE` broadcast); Linux Helm-owned `~/.config/environment.d/50-helm-managed.conf`; macOS unsupported; file-backed sandbox store. Tests: sandbox round trip, Linux file rendering/parsing, Windows store against a scratch subkey under `HKCU\Software\Helm\test-*` (never `Environment`).
- [x] 1.2 `helm-platform::claude_hook`: `ClaudeSettingsStore` with install / remove / inspect of the Helm-identified `SessionStart` entry (`statusMessage == "Helm managed folders"`); refuse symlink, malformed JSON, non-object root; atomic write. Tests: other hooks and keys survive install → remove (parsed equality), replace stale entry, idempotent install.
- [x] 1.3 `helm-platform::shell_hook`: `WindowsPowerShell` kind; Documents from `SHGetKnownFolderPath(FOLDERID_Documents)`; `render_block(kind, cli_path)` with absolute path and PATH fallback for every shell; `ShellDetector` (Windows PowerShell always on Windows, `pwsh` on PATH, bash found or `~/.bashrc` present). Tests: snippets per kind with a path containing spaces and quotes, detector with a fake PATH.
- [x] 1.4 `helm-platform::fresh_env`: Windows probe via `CreateEnvironmentBlock(token, FALSE)` + `powershell.exe -NoProfile -NonInteractive -Command` returning the named variables; sandbox probe reading the sandbox user env; unsupported elsewhere. Tests: Windows probe returns `USERPROFILE` and omits an unset name; sandbox probe.

## 2. Core wiring

- [x] 2.1 `helm-api`: `ManagedWiringRequest` (`action`: `status` / `repair` / `remove`, `dryRun`, `systemTemp`, `only`), `ManagedWiringReport` / item / var types, `Query::ManagedWiring` with `QueryResult::ManagedWiring` (a query, so the guarded `ManagedFolderCommand` shape stays as is), `ManagedShellHookShell::Powershell`; snapshot updated deliberately.
- [x] 2.2 `helm-core::managed::wiring` desired state + status over injected `WiringStores`: stable-variable selection from enabled profiles, system temp, hooks per detected shell, Claude hook, folders, `helm-cli` path; persisted vs current vs fresh-probe values; restart hint. Tests with fake stores for every state (`ok`, `missing`, `stale`, `conflict`, `unsupported`, `off`) and that status writes nothing.
- [x] 2.3 Repair / remove with `wiring.local.json` (backups, written values, touched files, system-temp choice): idempotence, owned-value removal when config stops producing it, conflict on user-edited values, exact restore with type, pinned `user-temp` lease excluded from plan, `--only`, `--dry-run`. Tests with fake stores, counting store writes.
- [x] 2.4 Session reuse in `managed env`: `ManagedStore::reuse_session(shell, repo, id, dir)` (the CLI calls it first with the inherited id + dir); reuse when lease exists, id matches and not ended; re-expand for repo; otherwise new session. Tests: reuse, closed session → new, mismatched id → new, no folder created on reuse.

## 3. Frontends

- [x] 3.1 `helm-cli managed wiring status|repair|remove` (`--dry-run`, `--json`, `--system-temp on|off`, `--only`), `HELM_WIRING_SANDBOX` store selection, inherited-session env passed to `managed env`, `shell-hook --shell powershell`, `config add-location --auto-configure-tools` runs repair (`--no-wiring` skips). CLI integration tests run in a sandbox.
- [x] 3.2 Desktop Settings → Managed Folders *Tool wiring* card replacing *External shell hook* (status table, *Repair wiring* with dry-run preview, *Remove all wiring* with confirmation, *Check again*). DOM tests.
- [x] 3.3 Desktop wizard: with *Auto-configure tools* on, review step lists dry-run wiring items with checkboxes (system temp unchecked, with its warning) and applies checked items after saving. DOM tests.
- [x] 3.4 TUI managed settings *Tool wiring* row: status list, repair / remove with confirmation. TUI tests.

## 4. Docs and product loop

- [x] 4.1 Docs: `managed-session-setup.md` (automatic agent wiring, Claude PowerShell-tool limit, Codex/Cursor via user env, repair), `user-guide.md`, `running-helm.md`, `agent-settings-guide.md` (settings-ux entries for system temp and wiring), `.env.example` (`HELM_WIRING_SANDBOX`), ADR superseding the unified-root HKCU rejection, roadmap row in `managed-folders-plan.md`.
- [x] 4.2 Product loop (`helm-cli`, sandbox): add-location `--auto-configure-tools` → status all applicable `ok` → `managed env` twice with inherited session reuses one folder → Claude hook command writes plain assignments to a temp `CLAUDE_ENV_FILE` → remove restores the pre-existing values and leaves other Claude hooks equal. `e2e.json` runs it.
- [ ] 4.3 Real-machine acceptance on Windows (with the user's go-ahead): `managed wiring repair` on the user's existing location, then `wiring status` shows the fresh-environment probe receiving the cache variables; restart T3 Code and confirm `helm-cli managed wiring status` from inside an agent shows them current.
