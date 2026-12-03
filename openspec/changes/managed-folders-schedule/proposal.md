## Why

Cleanup only works if it happens without the user remembering it. Helm has no daemon by design, so a daily check needs the operating system's own user scheduler. Plan: [managed-folders-plan](../../../docs/managed-folders-plan.md), increment 6.

## What Changes

- `helm-cli managed schedule print|install|remove` writes, only on request, a user-level scheduled task: Windows Task Scheduler, a macOS LaunchAgent, or a systemd user timer on Linux (with a cron line as fallback). `print` shows it without installing.
- The scheduled run makes a plan, writes `last-report.json` and does nothing else by default. Desktop and TUI show a calm startup notice ("N folders ready to quarantine, X GB") from that report.
- Per root, `auto_quarantine = true` lets the scheduled run apply its own plan, but only for closed sessions (lease `ended` set) that pass every check. Per root, `auto_purge = true` lets it purge quarantine older than `quarantine_days`. Both default to off.
- A low-free-space warning threshold per root appears in the report and the startup notice.

## Capabilities

### New Capabilities

- `managed-folders-schedule`: OS scheduler integration, unattended runs and the startup notice.

## Impact

- `helm-platform`: scheduler writers per OS behind a trait, faked in tests.
- `helm-core`: unattended run policy; `helm-api` additive last-report query (snapshot update).
- `helm-cli`, desktop and TUI startup notice; docs.
