## Why

Helm can list and open OS drives and mounted partitions, but it cannot tell users how much space they have left. The missing capacity data makes the existing drive menu less useful for routine file-management decisions.

## What Changes

- Add optional total and available byte counts to cached platform drive entries, populated with native one-shot OS calls.
- Preserve drive entries when a capacity query fails and report the failed query without losing successful drives.
- Carry raw optional byte counts through core Locations and `helm-api::LocationInfo`.
- Show human-readable free/total space in `helm-cli drives`, the desktop locations overlay, and a TUI locations picker opened by the existing Alt+F1/Alt+F2 command.
- Add deterministic fixtures and product-loop coverage for known and unknown capacity values.
- Record `libc` as the Unix ABI dependency used by `helm-platform`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `platform-drives`: Native enumeration also reports optional total and available bytes, and CLI drive output presents them.
- `locations`: OS drive capacity is preserved in the product-facing Location model; remote locations have unknown capacity.
- `frontend-api`: `LocationInfo` carries optional raw byte counts as a snapshot-guarded transport contract.
- `desktop-overlays`: Location rows show provider identity and capacity text/bar without changing navigation behavior.
- `helm-tui`: Alt+F1/Alt+F2 opens a locations picker that shows capacity and opens the chosen root in the targeted pane.

## Impact

The change touches `helm-platform`, `helm-core`, `helm-api`, `helm-cli`, `helm-desktop`, `helm-tui`, API snapshots/generated TypeScript, drive fixtures, and focused product tests. `helm-platform` gains a direct Unix `libc` dependency; Windows stays on its existing hand-written system FFI pattern. There is no new command id, background poller, settings schema, or remote-capacity protocol.

## Decision record

This change is recorded as ADR-0075 (`docs/adr/0075-libc-statvfs-for-unix-drive-capacity.md`).
