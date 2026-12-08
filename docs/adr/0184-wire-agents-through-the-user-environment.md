# 0184. Wire agents and outside terminals through the user environment, reversibly

- **Status**: Accepted
- **Date**: 2026-12-08
- **Area**: Managed folders (`helm-platform`, `helm-core`, `helm-api`, `helm-cli`, `helm-desktop`, `helm-tui`)
- **Related**: [managed-agent-wiring](../../openspec/changes/managed-agent-wiring/), [ADR-0165](0165-tool-profiles-are-data-only-environment-maps.md), [ADR-0182](0182-unify-managed-roots-shell-hooks-and-undoable-intake.md) (supersedes its rejection of `HKCU\Environment` writes)

## Context

Managed sessions reached tools only through Helm-launched terminals, the Command Dock and an opt-in shell-profile hook. Coding agents (Claude Code, T3 Code, Codex, Cursor) start their shells without a profile, usually with Windows PowerShell 5.1 rather than PowerShell 7, and `helm-cli` is rarely on PATH. Their hooks cannot set path variables for tool commands, with one exception: Claude Code's `SessionStart` hook can write `CLAUDE_ENV_FILE` for its Bash tool. So tool caches written by agents landed outside the managed folders.

The one setting every harness inherits is the environment of the process that started it. On Windows that comes from `HKCU\Environment`. ADR-0182 had rejected writing it, for three reasons: it breaks per-worktree isolation, it leaves stale state if Helm is removed, and it changes things without consent.

## Decision

1. **Stable variables go to the user environment.**
   - A profile variable is *stable* when its template uses only `{caches}` or `{scratch}`. Those variables are written to `HKCU\Environment` on Windows (`REG_SZ`, followed by a `WM_SETTINGCHANGE` broadcast) or to a Helm-owned `~/.config/environment.d/50-helm-managed.conf` on Linux. macOS reports `unsupported` and points to the shell hook.
   - Per-session and per-worktree values (`{tmp}`, `{repo}`, `{worktree_hash}`, such as `CARGO_TARGET_DIR`) are never written. This answers the isolation objection.
2. **Every write is recorded and reversible.**
   - `wiring.local.json`, beside `managed.local.toml`, records each owned name with the value Helm wrote, the previous value and its registry type, plus the system-temp choice.
   - Repair is idempotent. When a profile is turned off or its location removed, repair gives the old value back.
   - Remove restores a value only when it still equals what Helm wrote. A value the user changed is reported as `conflict` and left alone.
   - When the configuration cannot be worked out, the values Helm owns are left as they are and the item is reported `stale`. This answers the stale-state objection.
3. **Consent through setup, and one place to check it.**
   - Wiring runs with *Auto-configure tools*:
     - In the desktop wizard, as a per-item checklist.
     - From the CLI, on `add-location`, which can be skipped with `--no-wiring`.
     - On demand, through `managed wiring status|repair|remove` (`--dry-run`, `--only`), the desktop *Tool wiring* card and the TUI row.
   - Reports give each item its state before and after. A dry run predicts the after state.
   - System-wide `TEMP`/`TMP` is a separate opt-in. It points to a `user-temp` folder whose lease is pinned (producer `helm-wiring`), so cleanup never plans it.
4. **Hooks for what the user environment cannot carry.**
   - One marked Claude Code `SessionStart` entry (`statusMessage: "Helm managed folders"`) writes `managed env --shell bash` output to `CLAUDE_ENV_FILE`. It is replaced in place on repair and removed alone.
   - Shell hooks are installed for installed shells only, Windows PowerShell 5.1 included. They call `helm-cli` by absolute path, with a PATH fallback.
   - `managed env` reuses an inherited open session (`HELM_SESSION_ID`/`HELM_SESSION_DIR`) instead of creating a nested one.
5. **Status tells the truth about new programs.**
   - For each variable, status compares what Helm wants, what the user environment holds, and what the current process sees.
   - On Windows it adds a probe of a freshly built environment (`CreateEnvironmentBlock`).
   - It says when already-running programs must restart.
6. **One seam for tests.**
   - Core takes a `WiringStores` bundle of platform traits.
   - `HELM_WIRING_SANDBOX=<dir>` swaps in file-backed stores, so tests and the product loop never touch the real registry, profiles or Claude settings.

## Consequences

- Agents and outside terminals write caches to the managed folders after they restart. Claude Code's Bash tool also gets a per-session temp folder and a per-worktree build folder.
- Claude Code's PowerShell tool, Codex and Cursor get the cache folders but no per-session temp folder, because their hooks cannot deliver path values. This is documented.
- Deleting Helm without running remove leaves the cache variables pointing at existing folders. Any `helm-cli` can still run status and remove.
- Turning on system temp makes programs depend on the managed drive at sign-in. The UI and CLI warn about this.

## Alternatives considered

- **Claude Code `env` in `settings.json`**: rejected because it covers one harness only.
- **Editing third-party tool configs (`~/.cargo/config.toml`, `.npmrc`)**: still rejected, for the reasons in ADR-0182.
- **Changing PATH so hooks find `helm-cli`**: rejected. Hooks use the absolute path, and shipping `helm-cli` in the MSI is a follow-up.
