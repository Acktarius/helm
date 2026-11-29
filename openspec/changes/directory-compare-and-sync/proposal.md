## Why

Comparing folders, diffing two files side by side, and synchronizing directory trees (`Shift+F2`, Compare by Content, Synchronize Dirs) are the #1 flagship workflow experienced Total Commander users miss most in Helm (`docs/roadmap.md` R6). Without them, users have to drop out to external tools whenever they audit backups, deployments, NAS/SFTP mirrors, or config changes.

## What Changes

- **Stage 1 — In-pane Compare Directories (`Shift+F2`, `panel.compare_dirs`):** compare the currently loaded visible listings of the left and right panes without extra filesystem reads, marking entries in each pane that do not exist in the opposite pane or have a strictly newer modification timestamp (plus an optional `panel.compare_dirs_hide_same` filter mode).
- **Stage 2 — Compare by Content (`compare.files`):** open a bounded, cancellable side-by-side file diff session over any two readable VFS paths (local, archive, or SFTP; defaults to the cursor files of left and right panes, or two selected files in the active pane). Supports text line-diff (with ignore-whitespace / ignore-case options and next/prev hunk jumps) and streaming binary byte-offset diff without full-file loading of large binaries.
- **Stage 3 — Synchronize Directories (`sync.start`, `sync.apply`):**
  - Read-only recursive tree comparison between left and right pane roots with optional wildcard/subdir filters, asymmetric mode, ignore-date option, and opt-in streaming content verification.
  - Classifies every relative path explicitly as `LeftOnly`, `RightOnly`, `LeftNewer`, `RightNewer`, `ContentDiffers`, `MetadataDiffers`, `Equal`, `TypeConflict`, or `Unreadable` — clearly distinguishing content-verified equality from metadata-only similarity.
  - Exposes a bounded virtual result window (P1) with per-row direction overrides (`CopyLeftToRight`, `CopyRightToLeft`, `DeleteRight` in asymmetric mode, `Skip`) and a reviewed **operation preview** (counts, known bytes, replacements, deletions — R13) before execution.
  - Executes the approved plan as ordinary queued `helm-ops` jobs with re-validation and `ConflictPolicy`; a partial, cancelled, or errored scan MUST NEVER authorize deletions.

## Capabilities

### New Capabilities

- `directory-compare`: In-pane `Shift+F2` directory comparison marking unique and newer entries across both panes.
- `file-diff`: Bounded, streaming, VFS-generic side-by-side text and binary file comparison session.
- `directory-sync`: Staged read-only recursive tree comparison and explicit previewed one-way/selected synchronization through the operation engine.

### Modified Capabilities

- `keymap`: bind `Shift+F2` to `panel.compare_dirs`.
- `frontend-api`: additive compare/diff/sync commands, bounded window queries (`Query::DiffWindow`, `Query::SyncWindow`), and session progress events.

## Impact

- `crates/helm-core`: `panel.compare_dirs`, `DiffSession`, `SyncSession`, bounded window projections, `default.toml` binding, command registry & keymap snapshots.
- `crates/helm-ops`: sync plan execution helper translating approved sync actions into ordinary queued copy/delete jobs with pre-execution re-checks.
- `crates/helm-api`: additive `Diff*` / `Sync*` command, query, and event types with schema snapshots.
- `apps/helm-cli`: `helm-cli diff`, `helm-cli sync compare`, `helm-cli sync apply --plan-digest`, plus workspace `compare-dirs`.
- `apps/helm-desktop` & `apps/helm-tui`: side-by-side diff overlay, Synchronize Directories dialog with filter toggles and action preview, and `Shift+F2` pane marks.
- Docs: update `docs/tc-migration.md`, `docs/user-guide.md`, and `docs/roadmap.md`.
