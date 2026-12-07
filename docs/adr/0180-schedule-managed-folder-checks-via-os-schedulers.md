# 0180. Schedule managed folder checks via user OS schedulers

- **Status**: Accepted
- **Date**: 2026-12-07
- **Area**: Platform scheduling, managed-folders unattended runs, and settings policy
- **Related**: [Archived change](../../openspec/changes/archive/2026-12-07-managed-folders-schedule/proposal.md), [ADR-0164](0164-managed-folders-use-an-open-location-bound-lease.md), [ADR-0170](0170-move-managed-folders-through-recoverable-quarantine.md), [ADR-0174](0174-review-managed-folders-through-shared-operations.md)

## Context

Managed folders only prevent disk buildup if cleanup runs regularly without the user remembering to run it manually. Helm intentionally ships without a resident background daemon, and unattended file movement or deletion carries high blast radius if open sessions or unrelated system tasks are disturbed.

## Decision

Delegate daily checks to the operating system's own user-level scheduler behind a `TaskScheduler` / `SchedulerWriter` port in `helm-platform`, with a deterministic `FakeSchedulerWriter` for unit tests. Helm installs a task only when explicitly requested (`helm-cli managed schedule install` or **Check daily** in Settings via `Command::SetManagedSchedule`), always scoped to the current user without elevation:

- **Windows:** Task Scheduler (`HelmManagedFoldersCheck`, `LeastPrivilege`, `InteractiveToken`, `IgnoreNew`).
- **macOS:** Per-label LaunchAgent in `~/Library/LaunchAgents` bootstrapped in `gui/<uid>` with `KeepAlive = false`.
- **Linux:** User `systemd` timer (`Type=oneshot`, `Persistent=true`) with a marked user `crontab` line as fallback.

`print` renders the exact definition without installing anything, and `remove` deletes only Helm's own named task.

Each scheduled run invokes `helm-cli managed run-scheduled`, acquires a non-blocking `run-scheduled.lock` in Helm's data directory to prevent overlaps across all schedulers, and atomically writes `last-report.json`. By default, scheduled runs only report and never move or delete files. Desktop and TUI read `last-report.json` once at startup through `Query::ManagedLastReport` to show ready-to-quarantine counts, total size, and any per-root low-free-space warnings.

Unattended actions are strictly opt-in per root and reuse the existing safety-checked `apply` and `purge` paths:

- `auto_quarantine` moves only expired folders whose lease records an `ended` timestamp; open sessions stay untouched and are reported as still open.
- `auto_purge` deletes only quarantined folders past `quarantine_days` (validated to require `quarantine_days`).
- `ManagedStore::edit_config` enforces that Check daily is installed before enabling either automatic option across CLI, Desktop, and TUI, attaches the consequence sentence from `describe.rs` to both dry-run and save results, and frontends/CLI require explicit confirmation (`--yes` or confirm step) before saving.

## Alternatives considered

- **Built-in background daemon or tray agent:** Violates Helm's no-daemon architecture, adds persistent memory/battery overhead, and duplicates scheduling primitives the OS already provides.
- **UI-only enforcement of the Check-daily prerequisite:** Would let `helm-cli managed config set` persist automatic cleanup flags before a daily check exists, causing unexpected unattended moves as soon as a schedule is later installed.
- **Separate unattended move/delete code path:** Would risk drifting from `apply` and `purge` safety re-checks (symlinks, pins, active processes, folder identity, quarantine receipts).

## Consequences

### Positive

- Zero background daemon; users can inspect (`schedule print`) and audit the native OS task directly.
- Safe default: enabling Check daily only produces a calm startup notice until the user explicitly opts a root into automatic set-aside or delete with confirmation.
- Shared core gate (`ManagedStore::edit_config`) guarantees identical safety rules across `helm-cli`, Desktop, and TUI.

### Negative

- Native scheduler integration varies by OS and localized tool output (e.g. `schtasks` fallback query on non-English Windows); non-host OS backends rely on `FakeSchedulerWriter` unit tests in CI/local checks unless verified on that OS.

### Neutral

- `helm-api` adds `Query::ManagedLastReport`, `Command::SetManagedSchedule`, and additive fields on `ManagedSettingsSnapshot` and `ManagedConfigChange` (snapshot-guarded and regenerated in desktop TypeScript bindings).

## References

- [Managed Folders schedule specification](../../openspec/specs/managed-folders-schedule/spec.md)
- [Archived Managed Folders schedule change](../../openspec/changes/archive/2026-12-07-managed-folders-schedule/proposal.md)
- [Agent settings guide](../agent-settings-guide.md)
