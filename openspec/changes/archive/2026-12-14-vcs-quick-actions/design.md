## Context

See [proposal.md](proposal.md) for motivation and scope. Helm already ships read-only Git and SVN status scans and pane badges (`crates/helm-vcs/`, [ADR-0162](../../../../docs/adr/0162-run-optional-git-scans-in-the-workspace.md), [ADR-0167](../../../../docs/adr/0167-run-svn-through-the-installed-client-with-an-explicit-server-check.md)), plus an isolated Windows Explorer shell context menu (`ui.context_menu`). Opening Explorer's full shell menu takes 100–600 ms and nests TortoiseGit/TortoiseSVN actions behind submenus or Shift+Right-click. Meanwhile, [user-commands-and-command-bar](../2026-12-14-user-commands-and-command-bar/proposal.md) is a larger proposed change that also needs a safe, injectable argv/list-file process runner in `helm-platform`.

This design captures the four-model joint decision (Astra 6.3, Fable 5.2, Muse Wonder Full 1.0, Gemini 4 Neon) to deliver Phase 1 Windows TortoiseGit and TortoiseSVN quick actions first while laying down the exact shared runner Phase 2 (`user-commands-and-command-bar`) will reuse.

## Goals / Non-Goals

**Goals:**
- Launch everyday Git and SVN operations directly from Helm's own row and folder context menus, `Ctrl+P`, custom keybindings, and `helm-cli` with zero shell interpolation and zero blocking on listing or menu open.
- Share one injectable argv + temporary list-file runner in `helm-platform` so `user-commands-and-command-bar` introduces no duplicate launcher later.
- Decouple external GUI client availability (`TortoiseGitProc.exe`, `TortoiseProc.exe`) from `git.exe` / `svn.exe` CLI installation and CLI status scanning.
- Keep credentials, commit-message editing, confirmations, and conflict resolution strictly inside the external VCS GUI tool.

**Non-Goals:**
- Built-in commit dialog, hunk staging, credential storage, SSH prompt handling, merge/rebase UI, or automatic terminal fallback when no GUI client exists.
- Modifying `ui.context_menu = "system"` (the Windows Explorer menu stays independent).

## Decisions

### 1. Shared `helm-platform::process_runner` port (ship Phase 1 before `user-commands-and-command-bar`)
- **Choice:** Introduce `crates/helm-platform/src/process_runner.rs` defining:
  - `ProcessSpec { program: PathBuf, args: Vec<OsString>, cwd: Option<PathBuf>, temp_list_file: Option<TempListFileSpec> }`
  - `ProcessRunner` trait (`spawn_detached(&self, spec: &ProcessSpec) -> Result<LaunchReceipt, ProcessLaunchError>`) with `OsProcessRunner` (production) and `FakeProcessRunner` (tests).
  - `TempListFileSpec` writing UTF-16LE (with BOM) or UTF-8 newline-delimited native paths into a private temp file (restrictive permissions where supported), cleaning up automatically if `spawn()` fails.
- **Why:** Ships immediate Windows Git/SVN value without waiting for the much larger `commands.toml` + Settings UI + bottom command bar scope, while guaranteeing a single process-launching abstraction across both features.
- **Alternative considered:** Blocking Phase 1 on landing `user-commands-and-command-bar` first. Rejected because it inverts the dependency and delays a small, high-value feature behind an unrelated UI surface.

### 2. Separate external GUI client probe (`helm-platform::vcs_clients`) from CLI detection
- **Choice:** Add `VcsClientProbe` in `helm-platform` (only `#[cfg(target_os)]` crate) probing once (lazily cached in memory, refreshable on demand):
  - **TortoiseGit (`TortoiseGitProc.exe`):** Windows registry `HKLM\SOFTWARE\TortoiseGit\ProcPath` (and `WOW6432Node`), then `%ProgramFiles%\TortoiseGit\bin\TortoiseGitProc.exe`, then `PATH` lookup.
  - **TortoiseSVN (`TortoiseProc.exe`):** Windows registry `HKLM\SOFTWARE\TortoiseSVN\ProcPath` (and `WOW6432Node`), then `%ProgramFiles%\TortoiseSVN\bin\TortoiseProc.exe`, then `PATH` lookup.
  - **macOS / Linux:** Returns `Unavailable` in Phase 1 (until Phase 2 `user-commands-and-command-bar` adds configurable cross-platform/custom presets).
  - **Test/CLI override:** Injectable `FakeVcsClientProbe` in Rust tests (plus env/CLI test seam only where documented for `helm-cli` integration tests).
- **Why:** On Windows, TortoiseSVN's default installer does not install `svn.exe` CLI tools; requiring `svn.exe` would hide TortoiseSVN for most Windows users.

### 3. Cheap cached repository ancestry (`helm-vcs`) off the listing/menu path
- **Choice:** Expose lightweight pure-filesystem helpers in `crates/helm-vcs`:
  - `git_ancestor_root(dir: &Path) -> Option<PathBuf>` (reusing `has_git_ancestor`'s `.git` directory/file walk — note `.git` may be a file for linked worktrees/submodules, so check `symlink_metadata(ancestor.join(".git")).is_ok()` and exclude paths inside `.git`).
  - `svn_ancestor_root(dir: &Path) -> Option<PathBuf>` (walking ancestors for `.svn/wc.db` as an existing regular file, matching `crates/helm-vcs/src/svn.rs:77`).
- Cache the resolved `(Option<git_root>, Option<svn_root>)` per active tab path (invalidated on directory navigation / refresh) so opening a context menu reads bounded boolean flags from the tab snapshot (`git_quick_actions_available`, `svn_quick_actions_available`) and performs **zero** disk I/O or subprocess spawns on click.
- **Edge case (nested Git inside SVN or vice versa):** When both ancestors exist for a path, prefer the **nearest** (deepest) ancestor root in the context menu, while still letting `Ctrl+P` / `helm-cli` explicitly target either `vcs.git.*` or `vcs.svn.*` against its matching root.

### 4. Exact TortoiseGit & TortoiseSVN command mapping
All invocations use direct `argv` with no shell:

| Helm command ID | Menu? | Target rule | TortoiseGit (`TortoiseGitProc.exe`) | TortoiseSVN (`TortoiseProc.exe`) |
| --- | --- | --- | --- | --- |
| `vcs.git.commit` / `vcs.svn.commit` | Yes | Multi (marks, else cursor, else folder) | `/command:commit` + path(s) | `/command:commit` + path(s) |
| `vcs.git.pull` | Yes | Worktree root | `/command:pull` + `/path:<root>` | — |
| `vcs.git.push` | Yes | Worktree root | `/command:push` + `/path:<root>` | — |
| `vcs.svn.update` | Yes | Multi or folder (marks, else cursor, else folder) | — | `/command:update` + path(s) |
| `vcs.git.log` / `vcs.svn.log` | Yes | Single item or folder (marks→folder if >1? No: single cursor/marked item, else folder; refuse >1 marked items) | `/command:log` + `/path:<target>` | `/command:log` + `/path:<target>` |
| `vcs.git.diff` / `vcs.svn.diff` | Yes (single file only) | Single local file only | `/command:diff` + `/path:<file>` | `/command:diff` + `/path:<file>` |
| `vcs.git.revert` / `vcs.svn.revert` | Palette/key | Multi | `/command:revert` + path(s) | `/command:revert` + path(s) |
| `vcs.git.fetch` | Palette/key | Worktree root | `/command:fetch` + `/path:<root>` | — |
| `vcs.git.add` / `vcs.svn.add` | Palette/key | Multi | `/command:add` + path(s) | `/command:add` + path(s) |
| `vcs.svn.lock` / `vcs.svn.unlock` | Palette/key | Multi | — | `/command:lock` / `/command:unlock` + path(s) |

**Multi-path encoding:**
- Single path: `/path:<native-path>` (no manual shell quoting; Rust `Command::arg` handles Windows CreateProcess escaping cleanly).
- Multiple paths (`> 1`): Write one native path per line in UTF-16LE with BOM to a temp file in `std::env::temp_dir()` named `helm-vcs-paths-<uuid>.txt`, and pass `/pathfile:<temp-path>` plus `/deletepathfile` (Tortoise deletes the file after reading it; Helm deletes it on `spawn()` error).

### 5. Flat context-menu projection & no automatic terminal fallback
- **Row context menu (`contextMenuModel.ts`):** Add one flat separator-delimited block for `vcs.git.*` and one for `vcs.svn.*` gated via `AVAILABILITY_GATED` on `gitQuickActionsAvailable` / `svnQuickActionsAvailable` (and `vcs.git.diff` / `vcs.svn.diff` additionally gated on `singleFileTarget`). Because only the matching nearest repo kind is active (or neither), at most 4–5 items appear, with zero nested submenus.
- **Folder context menu (`folderContextMenu.ts`):** Add the same flat Git (`Commit…`, `Pull…`, `Push…`, `Show Log…`) or SVN (`Commit…`, `Update…`, `Show Log…`) block targeting the captured folder (`ContextScope.folder`), ignoring marked rows.
- **Unavailable hosts / missing Tortoise:** Context menu omits the group; `Ctrl+P` shows the commands as disabled with a concise setup hint (e.g., *"Install TortoiseGit (or enable Quick VCS actions in Settings → Version control) to run Git quick actions."*). No automatic terminal spawn.

### 6. Setting `[vcs] quick_actions` (default `true`)
- Added to `VcsSettings` (`crates/helm-core/src/settings.rs`) with `#[serde(default = "default_true")]`, mirrored in `helm-api` (`VcsSettingsSnapshot` / `SettingsUpdateExtras`), `helm-cli settings`, desktop `VcsSection.tsx`, TUI settings, `settingsSearch.ts`, and docs (`settings-ux.md`, `agent-settings-guide.md`, `settings.toml.example`).
- Keeping `quick_actions` independent of `vcs.git` and `vcs.svn` means:
  - Users who keep CLI background scanning off (or lack `svn.exe`) still get instant TortoiseGit / TortoiseSVN shortcuts.
  - Users who want zero VCS integration anywhere can turn `vcs.quick_actions = false` with one toggle.

### 7. Focus-return status refresh
- When desktop launches a `vcs.*` action for a pane whose repository has `vcs.git` or `vcs.svn` scanning enabled, record a lightweight pending-refresh marker `(provider, repo_root)` in shell state. On the next `window` `focus` event (debounced once), trigger the existing non-blocking VCS refresh query/command for that pane/worktree and clear the marker.

## Risks / Trade-offs

- **Stale Tortoise `/pathfile:` on external crash before Tortoise reads it** → Passing `/deletepathfile` lets Tortoise remove the file immediately on startup; if `spawn()` fails, Helm removes it immediately; periodic cleanup of stale `helm-vcs-paths-*.txt` files older than 24 hours on startup prevents temp-dir accumulation.
- **Windows path escaping edge cases (trailing backslash, quotes, spaces, UNC paths)** → Rust's `std::process::Command::arg` escapes arguments for Win32 `CreateProcessW`; for `/path:<p>`, strip any problematic trailing backslash on non-root directories (or use `/pathfile:` whenever a path ends in `\` or contains `*`), and verify with unit tests covering spaces, quotes, `&`, `;`, Unicode, and UNC paths.
- **Registry/install probe cost on startup** → Run lazily off the UI thread once per process (and skip entirely when `vcs.quick_actions == false`), caching the result in an `OnceLock`/atomic cache so listing and menu open stay O(1).
- **Nested Git-inside-SVN or SVN-inside-Git repos** → Context menu picks the deepest (nearest) working-copy root so the menu never shows 9 items at once; `Ctrl+P` and `helm-cli` remain explicit (`vcs.git.*` vs `vcs.svn.*`).
- **Scope creep into native VCS client** → Guarded explicitly in specs and `developer-tools-plan.md`: Phase 1 is launcher-only; Phase 2 (`user-commands-and-command-bar`) handles custom tools and cross-platform presets; Phase 3 keeps native views read-only + whole-file staging.
