## Why

Phase 5’s differentiator starts with “everything is a Location,” but today drive enumeration is root-only on Unix, `VolumeKind` has no Network, and `panel.drive_menu` is permanently fail-closed. Without a Locations spine and OS mount discovery, Alt+F1 and helm-cli cannot open NAS mounts that the OS already attached — and SFTP/SMB later have nowhere clean to plug in.

## What Changes

- Expand `helm-platform` drive probes: Linux `/proc/mounts` (filtered), macOS mounts, Windows letters + network/mapped; classify **System / Local / Network**.
- Add core **`Location`** registry (id, label, kind, root) mapped from DriveCache; refresh re-probes.
- Commands/queries: **`locations.list`** (+ refresh) and **`locations.open`** (navigate pane to root); Alt+F1/F2 consumers use list+open instead of permanent `CommandNotWired`.
- `helm-cli` product loop: list locations → open one → assert pane path.
- Docs: running-helm + MVP-PLAN Phase 5 Tier 1 status.

**Not in this change:** SFTP / in-app SMB, mDNS, keychain, slow-mount listing budgets / streaming first-byte gates, credentials on Location.

## Capabilities

### New Capabilities

- `locations`: Location model, registry from OS drives, list/refresh/open navigate contract, CLI acceptance.

### Modified Capabilities

- `platform-drives`: multi-mount enumeration; VolumeKind System/Local/Network; network/mapped detection on each OS.
- `command-registry`: register `locations.list` / `locations.open` (and drive-menu path no longer permanently unwired for product use).
- `workspace-session`: opening a location sets the target pane/tab path to that root.

## Impact

- **Crates:** `helm-platform`, `helm-core`, possibly `helm-api` DTOs, `helm-cli`; desktop/TUI optional thin consumers.
- **Docs / ADR:** likely Locations + VolumeKind Network; mount-table filtering policy.

## Decision record

This change is recorded as ADR-0032 (docs/adr/0032-locations-registry-from-os-drives.md).
