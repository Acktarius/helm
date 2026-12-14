## Why

Developers who use Git and SVN daily (especially with TortoiseGit and TortoiseSVN on Windows) need fast access to everyday operations — Commit, Pull/Update, Push, Show Log, Diff — without baking a full VCS client into Helm and without going through Shift+Right-click or nested Windows Explorer submenus. `docs/developer-tools-plan.md` deliberately keeps commit, push, pull, and update with external tools; giving Helm direct, repo-aware launcher commands to those external GUI clients makes that workflow instant while preserving Helm's calm file-manager scope.

## What Changes

- **Shared argv-only process/list-file launcher (`helm-platform`):** Add an injectable, shell-free external process runner with temporary path-list file support (`/pathfile:` for Tortoise multi-select) and fake-launcher test doubles, designed once so the proposed `user-commands-and-command-bar` change reuses the exact same runner in Phase 2.
- **Typed VCS quick-action commands (`helm-core`, `helm-api`):** Register repo-aware `vcs.*` commands in `catalog.rs` with no default chords (bindable in `keymap.toml`, reachable via `Ctrl+P`, TUI palette, and `helm-cli`):
  - **Primary (context menu + palette):** `vcs.git.commit`, `vcs.git.pull`, `vcs.git.push`, `vcs.git.log`, `vcs.git.diff`, `vcs.svn.commit`, `vcs.svn.update`, `vcs.svn.log`, `vcs.svn.diff`.
  - **Secondary (palette + keymap only):** `vcs.git.revert`, `vcs.git.fetch`, `vcs.git.add`, `vcs.svn.revert`, `vcs.svn.lock`, `vcs.svn.unlock`, `vcs.svn.add`.
- **Windows TortoiseGit & TortoiseSVN adapters:** Detect `TortoiseGitProc.exe` and `TortoiseProc.exe` via registry and standard install locations independently of `git.exe` / `svn.exe` CLI installation (so TortoiseSVN quick actions work even when `svn.exe` CLI tools were not installed). Cache both tool detection and cheap `.git` / `.svn` ancestor checks off the listing and context-menu hot path (P1).
- **Flat context-menu section (desktop):** Show one flat, separator-delimited group of 4–5 context-relevant Git or SVN actions directly inside Helm's row and folder context menus (no nested submenu), gated on cached repo kind, installed GUI client, and `vcs.quick_actions`. Hide unavailable items from context menus; keep commands visible in `Ctrl+P` as disabled with an actionable setup hint on macOS/Linux or when no supported GUI client is installed (no automatic terminal fallback).
- **Target validation & focus refresh:** Follow Helm's existing captured context-scope rules (marked files, else cursor row; background right-click targets the captured folder ignoring marks; Git Pull/Push resolve to the worktree root; mixed repositories or mixed Git/SVN targets are refused with a typed error). Launches are detached and non-blocking; Helm rescans local VCS badges when the window regains focus.
- **Explicit setting (`vcs.quick_actions`):** Add additive schema v1 boolean `[vcs] quick_actions` (default `true`) exposed in Settings → Version control, Settings search, and `helm-cli settings` (`--dry-run --json`), keeping external VCS GUI launching independent of `vcs.git` / `vcs.svn` CLI status scanning while giving users a single off switch.
- **Headless CLI contract (`helm-cli`):** Add `helm-cli vcs run <provider> <action> [paths...] --dry-run --json` printing the resolved executable, argv, working directory, or typed gating reason (P2 proof).
- **Docs & plan update:** Update `docs/developer-tools-plan.md`, `docs/settings-ux.md`, `docs/agent-settings-guide.md`, and `docs/user-guide.md` (and write an ADR upon archiving) to record the four-model joint decision (Astra 6.3, Fable 5.2, Muse Wonder Full 1.0, Gemini 4 Neon).

### Non-goals

- Built-in commit message editor, credential storage or prompts, SSH/auth handling, rebase/stash/branch managers, three-way merge editor, or commit graph.
- Automatic fallback to spawning interactive `git` or `svn` CLI commands in a terminal when no GUI client is installed (cross-platform/custom presets belong to Phase 2 `user-commands-and-command-bar`).
- Replacing or delaying the already-proposed native read-only views (`git-quick-view-diff`, `git-revision-browse`, `git-stage-and-worktrees`).

## Capabilities

### New Capabilities

- `vcs-quick-actions`: Repo-aware quick Git and SVN operations launched detached through installed external VCS GUI clients (TortoiseGit and TortoiseSVN on Windows in Phase 1), with flat context-menu integration, palette/keymap/CLI dispatch, target validation, and focus-return status refresh.

### Modified Capabilities

- `settings-store`: Add optional `[vcs] quick_actions` boolean (default `true`, additive in schema v1) controlling external VCS quick-action availability independently of CLI status scanning (`vcs.git` and `vcs.svn`).

## Impact

- `crates/helm-platform`: New injectable argv-only process & temp path-list runner plus Windows TortoiseGit / TortoiseSVN install probe (the sole `#[cfg(target_os)]` home).
- `crates/helm-vcs`: Cheap cached `.git` / `.svn` ancestor/root detection helpers usable without spawning `git.exe` or `svn.exe`.
- `crates/helm-api`: Additive `VcsQuickActionsAvailability`, `VcsSettingsSnapshot.quick_actions`, `VcsQuickActionPlan` / command args/results, and schema snapshot update.
- `crates/helm-core`: Command catalog entries (`vcs.*`), target/scope validation, `vcs.quick_actions` setting, dry-run plan resolution, and launch dispatch.
- `apps/helm-cli`: `helm-cli vcs run ... [--dry-run] [--json]` and `helm-cli settings get/set vcs.quick_actions`.
- `apps/helm-desktop`: Flat Git/SVN group in `contextMenuModel.ts` and `folderContextMenu.ts`, palette availability/hints, Settings → Version control toggle, Settings search index, and focus-return VCS refresh.
- `apps/helm-tui`: Palette entries (disabled with setup hint when no external GUI client is configured) and Settings → Version control toggle.
- `docs/`: `developer-tools-plan.md`, `settings-ux.md`, `agent-settings-guide.md`, `user-guide.md`, and ADR on archive.

## Decision record

This change is recorded as ADR-0199 (`docs/adr/0199-external-vcs-quick-actions-via-shared-process-runner.md`).
