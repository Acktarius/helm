# 0182. Unify managed roots with by-kind buckets, reversible shell hooks, and undoable intake

- **Status**: Accepted
- **Date**: 2026-12-07
- **Area**: Managed folders (`helm-core`, `helm-api`, `helm-platform`, `helm-vfs`, `helm-ops`, `helm-cli`, `helm-desktop`, `helm-tui`)
- **Related**: [2026-12-07-managed-folders-unified-root](../../openspec/changes/archive/2026-12-07-managed-folders-unified-root/), [ADR-0164](0164-managed-folders-use-an-open-location-bound-lease.md), [ADR-0165](0165-tool-profiles-are-data-only-environment-maps.md), [ADR-0170](0170-move-managed-folders-through-recoverable-quarantine.md), [ADR-0174](0174-review-managed-folders-through-shared-operations.md), [ADR-0180](0180-schedule-managed-folder-checks-via-os-schedulers.md)

## Context

Managed Folders originally required users to configure separate roots per folder kind, manually map `sessions.root` / `sessions.caches` / `sessions.scratch`, enable tool profiles one by one, and invoke `helm-cli managed env` manually in each shell. It also offered no safe way to discover and relocate gigabytes of existing build outputs or caches already scattered across drives, and managed locations were absent from the Locations and Tools menus.

We needed a one-root setup that works out of the box without weakening Helm's no-daemon rule, confinement checks, open-file / Git safety guards, or backward compatibility with existing `managed.toml` v1 files.

## Decision

1. **Additive `by-kind` unified roots in `managed.toml` v1.** Extend `[[root]]` with optional `kinds` (supporting `"all"`, a subset, or legacy single `kind`) and `layout` (`flat` | `by-kind`, defaulting to `by-kind` for multi-kind allocate roots and `flat` for existing single-kind/legacy configs). Multi-kind allocate roots place folders inside per-kind subfolders (`tmp/`, `scratch/`, `cache/`, `evidence/`, `worktree/`) while keeping `.helm-quarantine/` at the root level on the same volume, preserving sibling staging and confinement checks.
2. **Per-kind and per-root opt-in auto-pruning.** Support optional `auto_quarantine` and `auto_purge` on `[[kind]]` and `[[root]]` (root overrides kind; both default off; non-expiring `cache` is refused). Unattended execution (`run-scheduled`) runs only on explicit/scheduled invocation, skips pinned and open-session folders, moves through Quarantine first, and records `last-report.json`.
3. **Automatic shell env propagation and reversible external shell hooks.** Newly created unified roots wire unset session slots and enable `sessions.auto_env` so `shell.open_terminal` (F9) and Command Dock inject resolved tool env variables into child processes (closing Command Dock sessions on exit). External terminals opt into a strictly delimited marker-block hook (`# >>> helm managed folders >>>` … `# <<< helm managed folders <<<`) managed behind a `helm-platform` port with `--dry-run`, idempotent `install`, and byte-exact `remove`.
4. **Bounded discovery scan and undoable same-volume intake.** `managed::intake` scans user-selected local roots (skipping managed roots, `.git/`, symlinks, and `never_touch`), compiles a digest-bound plan (`move`, `move_and_link`, `watch_in_place`), and executes confirmed same-volume relocations through `helm-ops` with `.helm-lease.json` creation and global Undo (`file.undo`). `move_and_link` creates Windows NTFS directory junctions (no admin rights required) or POSIX symlinks behind `helm-platform::dir_link` at the *source* path pointing into the managed root, keeping managed roots link-free; cross-volume candidates default to `watch_in_place` rather than risking copy-then-delete data loss.
5. **Single-source quick access.** Extend `Query::Locations` with `LocationKind::Managed` (active roots + Quarantine) so Desktop and TUI share one locations list, expose `Tools → Managed Folders` with a cached reclaimable-space badge, and keep synthetic `FakeVfs` workspaces isolated from host `managed.toml`.

## Alternatives considered

- **Separate roots per folder kind** — rejected because it forces every user to create five folders and wire three session dropdowns before tools work.
- **Unconditional Windows `HKCU\Environment` mutation or silently editing third-party tool configs (`~/.cargo/config.toml`, `jest.config.*`)** — rejected (the `HKCU\Environment` part is superseded by [ADR-0184](0184-wire-agents-through-the-user-environment.md): recorded, reversible writes of stable variables only) because it breaks per-worktree isolation, leaves stale state if Helm is removed, and mutates external files without user consent.
- **Cross-volume copy-then-delete during intake** — rejected because partial delete/rollback failures risk destroying the only complete copy or disabling global Undo; cross-volume folders default to `watch_in_place` instead.
- **In-process GUI auto-prune timer** — rejected because Helm has no background daemon; pruning runs only via explicit or OS-scheduled checks.

## Consequences

### Positive
- One wizard step sets up a unified managed root, session defaults, tool profiles, and Helm terminal injection with zero breaking changes to legacy `managed.toml` v1 files.
- Existing build/cache directories can be discovered, reviewed, relocated (with optional directory junctions/symlinks), and undone via `file.undo`.
- Shell-profile hooks are previewable, idempotent, and byte-exact reversible.
- Desktop, TUI, and `helm-cli` share the same core contracts (P2).

### Negative
- Quarantine staging, recovery, and restore must account for both flat (`root/<name>`) and `by-kind` (`root/<bucket>/<name>`) layouts.
- Tools without a global environment override (such as Jest coverage or repo-local Vitest cache) remain scan/adopt targets rather than automatic env redirects.

### Neutral
- Encrypted structured vaults remain deferred to roadmap item R30 (`docs/roadmap.md`).

## References

- Archive: [openspec/changes/archive/2026-12-07-managed-folders-unified-root/](../../openspec/changes/archive/2026-12-07-managed-folders-unified-root/)
- Capability specs:
  - [openspec/specs/managed-folders/spec.md](../../openspec/specs/managed-folders/spec.md)
  - [openspec/specs/managed-sessions/spec.md](../../openspec/specs/managed-sessions/spec.md)
  - [openspec/specs/managed-folders-intake/spec.md](../../openspec/specs/managed-folders-intake/spec.md)
  - [openspec/specs/managed-folders-view/spec.md](../../openspec/specs/managed-folders-view/spec.md)
