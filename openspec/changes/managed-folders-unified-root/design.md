## Context

See `proposal.md` for motivation and scope. Managed Folders currently ships increments 1–5 (config, leases, report, sessions, plan, queued quarantine/restore/purge, desktop/TUI view, and Settings UI) with increment 6 (`managed-folders-schedule`) already proposed for OS-scheduled daily checks and opt-in unattended quarantine/purge.

Today's gaps are architectural as much as UI:
- `RootConfig` supports only an optional single `kind: Option<String>` and treats direct children of a root as flat items; there is no first-class multi-kind / all-kinds layout or automatic wiring of `sessions.*` and bundled profiles.
- Tool env injection only happens when a user manually runs `helm-cli managed env`; Helm's own terminal launcher (`shell.open_terminal`) and Command Dock do not apply managed session variables, and there is no reversible shell-hook installer for external shells/agents.
- There is no bounded discovery scanner or undoable intake relocation workflow for existing caches, build directories, or test outputs outside configured roots.
- Managed roots are not surfaced in the Locations switcher or Tools menu.

## Goals / Non-Goals

**Goals:**
- One-step unified root creation that works out of the box for one, selected, or all folder kinds (`tmp`, `scratch`, `cache`, `evidence`, `worktree`) and automatically wires session paths and bundled tool profiles.
- Per-kind and per-root retention + opt-in two-stage automatic pruning that composes cleanly with `managed-folders-schedule` without weakening any existing safety check.
- Bounded, cancellable discovery scan + explicit user review + undoable `helm-ops` relocation (`move`, `move_and_link`, `watch_in_place`).
- Automatic environment propagation for Helm-launched terminals and Command Dock runs, plus a previewable, reversible marker-block shell hook for external terminals and coding agents.
- Quick navigation from Locations, Tools, Favorites, and Keymap.

**Non-Goals:**
- Encrypted structured vault with versioning (deferred to roadmap candidate **R30** in `docs/roadmap.md`).
- Silent rewriting of third-party tool config files (`~/.cargo/config.toml`, `jest.config.*`, IDE settings) or background daemons.
- Bypassing confinement, live-process, open-file, pin, or dirty-Git-worktree safety checks.

## Decisions

### 1. Unified root layout and `managed.toml` schema (additive v1)
- **Choice:** Keep `version = 1` with additive optional fields on `[[root]]`: `kinds: Option<Vec<String>>` (where `None` or `["all"]` means all kinds; single `kind = "tmp"` stays valid and maps to a 1-element list) and `layout: "flat" | "by-kind"` (default `"by-kind"` for multi-kind `allocate` roots, `"flat"` for existing single-kind/legacy roots so existing setups never break).
- **Layout:** A `"by-kind"` unified root creates per-kind buckets (`tmp/`, `scratch/`, `cache/`, `evidence/`, `worktree/`) on demand and inventories their direct children with the bucket's kind as context, while keeping `.helm-quarantine/` at the root level on the same volume for instant renames.
- **Alternative rejected:** Requiring separate roots per kind (breaks the "one managed root folder" model and forces users to create 5 folders and map 3 session dropdowns).

### 2. Per-kind + per-root auto-pruning policy
- **Choice:** Add optional `auto_quarantine: Option<bool>` and `auto_purge: Option<bool>` to `[[kind]]` in addition to `[[root]]` (from `managed-folders-schedule`). Effective rule for a folder = root override if set, else kind override if set, else `false`. Both remain opt-in and only run via the installed OS scheduler (`managed-folders-schedule`), never from an unsolicited background loop inside the GUI.
- **Alternative rejected:** Running an in-process timer inside desktop to auto-delete files (violates Helm's no-daemon rule and surprises users when the app is left open).

### 3. Automatic tool wiring: Helm-launched shells + reversible external shell hook
- **Choice:**
  1. When a unified root is created with **"Auto-configure tools"** enabled, Helm writes `sessions.root`, `sessions.caches`, `sessions.scratch` (if unset) to the root and adds all bundled profiles to `profiles`.
  2. Add `sessions.auto_env` (default `true` for newly created unified roots, `false` for legacy configs). When true, `shell.open_terminal` (F9) and Command Dock runs resolve `managed env` for the active local repo (fast, no network) and pass the env map to the spawned child process; session end is recorded when the Command Dock run exits (or via PID liveness check for detached terminals).
  3. Add `helm-cli managed shell-hook print|install|remove --shell <pwsh|bash|zsh|fish>` behind a `helm-platform` trait. It inserts/removes a strictly delimited block (`# >>> helm managed folders >>>` … `# <<< helm managed folders <<<`) that invokes `helm-cli managed env` on shell startup when `helm-cli` is present.
  4. Profiles with no global env var (`jest` coverage, `vitest` repo-local cache) remain explicitly documented as advisory/scan targets rather than silently modifying repo config files.
- **Alternative rejected:** Mutating Windows global `HKCU\Environment` registry variables unconditionally (hard to scope per worktree, breaks `CARGO_TARGET_DIR` per-worktree isolation, and risks breaking unrelated builds if Helm is uninstalled).

### 4. Initial discovery scan and undoable intake (`managed-folders-intake`)
- **Choice:** Implement a bounded, cancellable scanner in `crates/helm-core/src/managed/intake.rs` that walks explicit user-selected local roots (skipping already-managed roots, `.git/`, `never_touch` matches, and symlinks/junctions) looking for:
  - Profile-declared advisory folders (`target/`, `.gradle/`, `node_modules/.vite`, `playwright-report/`, `test-results/`, `coverage/`, `node_modules/.pnpm`) when the parent matches the profile's `detect` marker.
  - Known standalone temp/scratch patterns when explicitly opted into in scan options.
- **Action classification:**
  - `move_and_link` when a tool expects the folder at its original path and no active env redirect replaces it (Windows NTFS directory junction via `helm-platform`, which requires **no admin privileges**; POSIX symlink on Linux/macOS).
  - `move` for standalone artifacts/scratch/reports or when the tool's env redirect is active.
  - `watch_in_place` for active/dirty Git worktrees or folders on a different volume where the user prefers not to copy gigabytes.
- **Execution:** Confirmed items compile into a typed intake plan bound to a plan digest and execute through `helm-ops` as a journaled job (copy/rename + lease write + optional junction creation), so `file.undo` restores the original folder and removes the link/lease atomically.
- **Alternative rejected:** Direct `fs::rename` outside `helm-ops` (loses progress UI, pause/cancel, conflict handling, and global Undo).

### 5. Quick access surfaces
- **Choice:** Extend the existing `Locations` query payload in `helm-api` with an optional `managed` group (active roots + Quarantine) so both Desktop's Locations menu and TUI's Locations picker render it from one source of truth (P2). Add a `Tools → Managed Folders` menu item (showing a subtle reclaimable badge from the cached last-report summary without triggering any synchronous scan on menu open) and an optional "Pin to Favorites" checkbox at the end of the Add Location wizard.

## Risks / Trade-offs

- **[Risk] Moving a live `target/` or cache while a compiler/editor holds open files** → Mitigation: Run the same pre-move open-file / live-process checks used by Quarantine; on Windows, refuse moving locked folders with a clear message naming the folder and offering `watch_in_place` or retry.
- **[Risk] Cross-volume moves during initial scan can be large (tens of GB)** → Mitigation: Show measured byte totals per item and overall before confirmation, execute via `helm-ops` with progress/cancel/free-space precheck, and default cross-volume tool caches to `watch_in_place` or explicit opt-in.
- **[Risk] Shell-profile edits could corrupt a user's PowerShell/Bash profile** → Mitigation: Always offer `print` / `--dry-run` first, write atomically via temp-file + rename, isolate edits inside unique Helm marker comments, and test round-trip `install` → `remove` byte equality.
- **[Risk] Re-introducing junction traversal hazards in managed cleanup** → Mitigation: Directory junctions created by `move_and_link` live at the *source* repo pointing *into* the managed root; the managed root itself still contains real directories, so existing no-symlink confinement checks inside the managed root stay 100% intact.

## Migration Plan

- Existing `managed.toml` v1 files with single-kind `kind = "..."` and flat roots continue to load identically with zero breaking changes (`layout` defaults to `"flat"` for existing roots, `sessions.auto_env` defaults to `false`).
- Users with existing setups can opt into unified layout, per-type auto-pruning, shell hooks, or Scan & Move at any time from Settings or `helm-cli`.
