## Why

Developers still find test output scattered across a drive, and the settings page makes them reconcile monitored folders with an older location editor. In a Windows trial, a seven-minute inventory left both drives waiting for a successful check even though free space had been measured, and opening Helm during that scan produced a false failure.

## What Changes

- Give developers one Settings page for free-space goals, an optional home for future output and permission to clean verified disposable files. Suggest existing choices. Allow monitoring alone.
- Show detected tools by name with **all selected for monitoring by default**. Remember exclusions. On later visits show a compact list of names with one action to edit. Monitor newly installed tools inside approved folders automatically. Require review before adding redirects or deletion rights.
- Organize future writes from supported tools and participating agents under one chosen folder. Preserve existing caches, files and project-local output. Flag hardcoded paths with a suggested fix. Leave global temp variables and startup hooks alone.
- Check free space every five minutes independently of a resumable inventory. Show a shortfall, progress or a real failure with a useful action. Treat overlapping checks as ordinary activity.
- **BREAKING** for UI navigation only. Remove the Advanced wizard and legacy policy controls from Developer Storage. Keep existing configuration, explicit legacy commands, protection rules, restore access and a reviewed migration path.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `developer-storage` defines installed tool discovery, remembered choices and permission boundaries.
- `managed-tool-wiring` organizes new output, offers an agent entry point and preserves reversible legacy settings.
- `managed-folders-intake` checkpoints in-place inventory and distinguishes incomplete coverage from measured space.
- `managed-folders-schedule` separates drive sampling from inventory and coordinates simultaneous callers.
- `managed-folders-view` replaces Advanced with a keyboard-first setup, named tool summary, drive controls and activity.

## Impact

Rust core, typed API and snapshots, platform discovery and scheduling, CLI, desktop and TUI, agent instructions, settings guidance and user documentation change together. Update the Advanced navigation guidance in ADR-0205 through a follow-up decision. Existing opt-ins stay scoped. No automatic relocation, new deletion category, always-on service or installation of hooks is proposed.

## Decision record

[ADR-0206](../../../../docs/adr/0206-separate-tool-monitoring-from-output-and-cleanup.md) records why monitoring, routing and cleanup require separate decisions.
