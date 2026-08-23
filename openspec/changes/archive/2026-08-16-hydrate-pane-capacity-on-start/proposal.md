## Why

Desktop panes incorrectly say `Space unavailable` on every cold launch because pane chrome reads only an empty drive cache. Capacity appears only after the user opens the Locations menu, while eagerly probing through that query would risk blocking the workspace on a slow mount.

## What Changes

- Hydrate the shared drive cache automatically after the desktop window starts, without holding the workspace lock during native drive probing.
- Keep cache-only pane-chrome reads immediate while a probe is in progress.
- Show `Checking space…` while startup hydration is pending, refresh both panes automatically on completion, and reserve `Space unavailable` for completed unknown-capacity results.
- Update the real-window product proof so capacity becomes known without opening the Locations menu.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `platform-drives`: allow one shared drive cache to be hydrated on a worker while cache-only readers remain non-blocking and first-read probe work remains deduplicated.
- `file-panel`: distinguish pending startup capacity from unavailable capacity and refresh both panes automatically after non-blocking hydration.

## Impact

Affected areas are `helm-platform` drive-cache synchronization, the desktop shell's startup bridge, and the SolidJS pane-capacity lifecycle and tests. The existing `helm-api` capacity shape and Locations source remain unchanged. No new dependency or high-risk surface is introduced; the concurrency choice is documented here and in the modified capability specs.

## Decision record

This change is recorded as ADR-0077 (docs/adr/0077-desktop-hydrates-drive-cache-off-workspace-lock.md).
