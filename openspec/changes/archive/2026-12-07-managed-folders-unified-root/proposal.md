## Why

Today, Managed Folders requires wiring multiple settings by hand (creating roots, assigning `sessions.root`/`sessions.caches`/`sessions.scratch`, enabling individual tool profiles, and manually invoking `helm-cli managed env`), does not help gather gigabytes of existing caches/build folders already scattered across drives, and hides managed folders behind Settings and the Command Palette. Users want to point Helm at **one managed root folder**, choose which folder types live there (one, several, or all) with per-type or per-root retention and automatic pruning, have all supported tools work there automatically, run a one-time scan to review and relocate existing matching folders into the root, and jump to managed folders quickly from the main UI.

## What Changes

- **Unified single-root managed folder setup (`managed-folders`, `managed-folders-view`):**
  - Extend root configuration and the guided *Add a managed location* wizard so a root can hold **all types**, a **chosen subset of types** (`kinds = ["tmp", "cache", ...]`), or a **single type**, with `allocate` mode and automatic per-type subfolders (`tmp/`, `scratch/`, `cache/`, `evidence/`, `worktree/`) as the default unified-root path.
  - Auto-wire `sessions.root`, `sessions.caches`, and `sessions.scratch` to the unified root when they are unset, so the user does not have to configure three separate dropdowns.
- **Per-type and per-root retention + automatic pruning hookup (`managed-folders`, coordinated with `managed-folders-schedule`):**
  - Support per-type (`kind.<id>.auto_quarantine`, `kind.<id>.auto_purge`) alongside per-root retention and opt-in two-stage automatic pruning (expire → Quarantine first; purge only after `quarantine_days` grace period; never touch pinned folders, active sessions, or `never_touch` patterns).
  - Expose simple retention and auto-prune toggles right inside the unified root and folder-type cards in Settings (desktop, TUI, and `helm-cli`).
- **Zero-config automatic tool wiring (`managed-sessions`, `managed-folders-view`):**
  - Add an opt-in **"Auto-configure tools for this root"** toggle (default on when creating a unified root) that enables all bundled tool profiles (`cargo`, `sccache`, `go`, `gradle`, `npm`, `pnpm`, `pip`, `uv`, `jest`, `vitest`, `playwright`) and expands their paths into the managed root automatically.
  - Automatically inject the managed session environment into shells and commands launched by Helm (`shell.open_terminal` / F9 and the Command Dock) when a unified root is active, with an explicit opt-in toggle.
  - Add `helm-cli managed shell-hook print|install|remove` (and a Settings button with preview and one-click uninstall) to install a reversible shell-profile / user-environment hook so external terminals and coding agents automatically use the managed root for Cargo, Go, Gradle, npm, pnpm, pip, uv, Playwright, sccache, and worktrees — and clearly label tools without a global env override (such as Jest coverage or repo-local Vitest cache) as handled via scan/adopt or project rules.
- **Initial discovery scan, review, and move/adopt (`managed-folders-intake`):**
  - Add `helm-cli managed scan <ROOT>... [--json]` and a guided **Scan & Move** flow in the Managed Folders view that walks user-selected folders/drives (bounded, cancellable) to find existing build outputs, caches, test artifacts, and worktrees (`target/`, `.gradle/`, `node_modules/.vite`, `playwright-report/`, `test-results/`, `coverage/`, scratch folders).
  - Present a reviewable checklist with path, size, detected type, and proposed action per item: **Move** (standalone artifacts/scratch), **Move + link** (moves into the managed root and leaves a directory junction/symlink where the tool expects the old path, or pairs with a configured tool redirect), or **Watch in place** (adopt without moving).
  - Execute confirmed moves as journaled, **undoable** jobs through Helm's shared Operations queue (`helm-ops`), writing a valid `.helm-lease.json` for every relocated folder.
- **Quick access to managed folders (`managed-folders-view`):**
  - Add a **Managed** group to the **Locations** menu (desktop and TUI) with direct jumps to each active managed root and Quarantine.
  - Surface **Managed Folders** directly in the **Tools** menu (and optional reclaimable-space badge when a root crosses its free-space warning threshold) plus an optional *Pin to Favorites* checkbox in the root wizard and a bindable keymap command.
- **Non-goals (explicitly deferred):**
  - **Encrypted structured vault** (with encryption and optional file versioning) is recorded as roadmap candidate **R30** in `docs/roadmap.md` and is not part of this change.
  - Silent unattended deletion without explicit user opt-in or bypassing existing safety checks (confinement, live processes, open files, dirty Git worktrees).
  - Silently editing third-party tool configs (such as `~/.cargo/config.toml` or external IDE settings) without preview and explicit user confirmation.

## Capabilities

### New Capabilities
- `managed-folders-intake`: User-initiated bounded scan of existing folders to discover tool outputs and temporary data, preview sizes and move/link/adopt actions, and relocate confirmed folders into a managed root through the undoable Operations queue.

### Modified Capabilities
- `managed-folders`: Allow a root to accept one, several, or all kinds (`kinds` list) with unified per-type layout, auto-wire session locations on unified-root creation, and allow per-type opt-in auto-quarantine / auto-purge rules alongside per-root settings.
- `managed-sessions`: Automatically supply the managed environment to Helm-launched terminals and Command Dock commands when enabled, and add previewable/reversible `managed shell-hook print|install|remove` for external shells and coding agents.
- `managed-folders-view`: Update the Add Location wizard for unified-root setup with automatic tool wiring, add the Scan & Move review UI, and add quick access via the Locations menu, Tools menu, optional Favorite pin, and keybinding.

## Impact

- `crates/helm-core`: Unified root `kinds` schema (`managed.toml` v1 additive fields), discovery scanner + intake planner, automatic session-env injection for `shell.open_terminal` / Command Dock, shell-hook generator/installer behind a platform trait, and `managed_settings` / `describe` metadata.
- `crates/helm-api`: Additive managed config/scan/intake/shell-hook commands, queries, and snapshots.
- `crates/helm-platform`: Directory junction/symlink helper for Move + link (Windows junctions without admin rights, POSIX symlinks) and reversible shell-profile marker-block helper.
- `crates/helm-ops`: Intake move-and-lease job execution with full undo support.
- `apps/helm-cli`: `managed scan`, `managed intake`, `managed shell-hook print|install|remove`, and updated `managed config add-root --all-kinds`.
- `apps/helm-desktop` and `apps/helm-tui`: Updated Add Location wizard, Scan & Move dialog, Managed group in Locations menu, Tools menu entry + reclaimable indicator, and Settings controls following `docs/settings-ux.md`.
- `docs/`: `user-guide.md`, `running-helm.md`, `agent-settings-guide.md`, `managed-session-setup.md`.

## Decision record

This change is recorded as ADR-0182 (docs/adr/0182-unify-managed-roots-shell-hooks-and-undoable-intake.md).
