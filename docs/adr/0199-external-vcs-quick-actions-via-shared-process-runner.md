# 0199. Launch external VCS quick actions through a shared shell-free process runner

- **Status**: Accepted
- **Date**: 2026-12-14
- **Area**: `helm-platform`, `helm-vcs`, `helm-api`, `helm-core`, frontends
- **Related**: `openspec/changes/archive/2026-12-14-vcs-quick-actions/`, [ADR-0162](0162-run-optional-git-scans-in-the-workspace.md), [ADR-0167](0167-run-svn-through-the-installed-client-with-an-explicit-server-check.md), [ADR-0173](0173-context-menus-target-a-row-without-changing-marks.md)

## Context

Developers working in Git and SVN repositories (especially with TortoiseGit and TortoiseSVN on Windows) want immediate access to Commit, Pull/Update, Push, Show Log, and Diff directly from Helm without opening nested Explorer submenus. At the same time, Helm's developer-tools plan keeps interactive commits, credential prompts, and three-way conflict resolution outside Helm so Helm stays a focused file manager rather than a full VCS client.

## Decision

Expose repo-aware VCS quick actions (`vcs.git.*`, `vcs.svn.*`) in `helm-core` that validate targets in core and launch installed external GUI VCS clients detached through a shared, injectable, shell-free `ProcessRunner` in `helm-platform`:

1. **Shared launcher boundary.** `helm-platform::process_runner` executes binaries directly without a shell and supports temporary UTF-16LE/UTF-8 path-list files (plus opt-in Windows `raw_arg` quoting for Tortoise's `CCmdLineParser`, while keeping standard `Command::args` as the default for future User Commands).
2. **Independent GUI and CLI gating.** Quick actions are controlled by a dedicated `[vcs] quick_actions` boolean (default `true`, additive in settings schema v1) plus cached `.git`/`.svn` ancestor checks and GUI client install detection (registry/standard paths). They do not depend on `vcs.git` / `vcs.svn` CLI status scanning or require `git.exe` / `svn.exe` on `PATH`.
3. **Zero hot-path probes (P1).** Listing and opening a context menu never spawn `git`, `svn`, or Tortoise; tab snapshots read per-tab cached ancestry and the cached client probe.
4. **No automatic terminal fallback.** Desktop row and folder context menus show one flat group of primary actions when available and hide them otherwise; `Ctrl+P` / TUI palettes keep commands discoverable as disabled with an actionable setup hint.
5. **External tools own auth and conflicts.** Helm never prompts for, stores, or logs VCS credentials or waits on the external dialog; returning window focus (`AppFocused`) clears the ancestry cache and refreshes open Git/SVN views when CLI scanning is enabled.

## Alternatives considered

- **Native Git/SVN commit, push, and pull inside Helm** — rejected because commit message editors, credential prompts, SSH/auth agents, and merge conflict resolution duplicate a full VCS client and conflict with ADR-0167's no-credentials rule.
- **Generic `commands.toml` presets only** — rejected as the primary experience because generic presets cannot gate visibility on `.git`/`.svn` repository ancestry or validate worktree roots and mixed-repo selections.
- **Automatic fallback to interactive `git`/`svn` in a terminal when no GUI client is installed** — rejected because spawning an interactive CLI unexpectedly breaks expectations around commit editors and credential prompts; explicit terminal recipes belong in Phase 2 User Commands.
- **Nested `Git ▸` / `SVN ▸` context-menu submenu** — rejected because an extra menu hop undercuts quick access; 4–5 primary operations sit flat in the menu and secondary operations live in `Ctrl+P` / keymaps.

## Consequences

### Positive
- Instant one-click access to TortoiseGit and TortoiseSVN from Helm's own menus, `Ctrl+P`, keymaps, and `helm-cli vcs run --dry-run --json` without loading shell extensions in-process.
- Establishes the single shell-free `ProcessRunner` in `helm-platform` that Phase 2 User Commands can reuse directly.
- Works for TortoiseSVN users who did not install the optional `svn.exe` command-line tools.

### Negative
- Phase 1 ships concrete GUI client adapters for Windows (TortoiseGit / TortoiseSVN) only; macOS and Linux show setup hints until Phase 2 User Commands or platform adapters land.

### Neutral
- All 16 `vcs.git.*` and `vcs.svn.*` commands ship with no default key chords (P3); users bind any chord in `keymap.toml`.
- `vcs.quick_actions` adds one boolean to `settings.toml` v1 without bumping the schema version.

## References

- Archive: `openspec/changes/archive/2026-12-14-vcs-quick-actions/`
- Developer tools plan: `docs/developer-tools-plan.md`
- Settings contract: `docs/settings-ux.md`, `docs/agent-settings-guide.md`
