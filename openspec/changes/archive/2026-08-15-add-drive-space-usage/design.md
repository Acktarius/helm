## Context

The existing `DriveProbe` enumerates and classifies OS volumes once behind `DriveCache`. `helm-core` maps cached `DriveEntry` values to Locations, and the Locations query feeds desktop and CLI paths. Capacity is absent at every layer. The TUI also has the shared `panel.drive_menu` binding but does not yet open a locations surface.

This change crosses the OS boundary and the public frontend API. Capacity calls must stay in `helm-platform`, remain cached with enumeration, preserve partial results, and use raw transport values so each frontend can present them for its own layout.

## Goals / Non-Goals

**Goals:**

- Report optional total and available bytes for every successfully enumerated OS volume.
- Keep a drive usable when only its capacity query fails.
- Carry raw capacity values through core and the transport-neutral API.
- Present consistent capacity meaning in CLI, desktop, and TUI clients.
- Prove the complete path with deterministic fixtures and a headless product loop.

**Non-Goals:**

- Background polling, live disk-monitor events, quota reporting, reserved-space explanation, or historical graphs.
- Capacity for in-app SFTP or other non-OS providers.
- New command ids, settings, or changes to location identity/navigation.

## Decisions

### Capacity is optional raw bytes

`DriveEntry`, core `Location`, and API `LocationInfo` gain `total_bytes: Option<u64>` and `available_bytes: Option<u64>`. Both are populated together or left `None`; `None` means unavailable or not applicable, while `Some(0)` remains a real value. The wire carries bytes, not formatted strings or percentages, so transport consumers do not inherit desktop presentation policy.

### Native one-shot calls stay in helm-platform

Unix uses `libc::statvfs`, calculating total from `f_blocks * f_frsize` and user-available space from `f_bavail * f_frsize`. Windows uses `GetDiskFreeSpaceExW` in the existing local FFI style. This keeps all target branching in `helm-platform` and avoids `sysinfo`, whose refresh/polling model duplicates Helm's existing drive enumeration.

### Capacity failure does not remove an enumerated drive

Candidate listability remains the gate for including a drive. After that gate passes, the native capacity call decorates the entry. A failure leaves both capacity fields empty and adds `PlatformError::DriveSpaceUnavailable { root, reason }` to `DriveSnapshot.errors`; it does not reuse `DriveUnavailable`, because that existing variant means the candidate itself could not be enumerated and therefore was not included.

### Presentation stays client-owned

CLI, desktop, and TUI share the meaning “available free of total,” but each formats bytes locally for its surface. A pure ratio helper clamps used space to `[0, total]` and treats zero/unknown totals as no measurable bar. Desktop reuses provider glyph geometry and progress-track tokens in the existing locations row. TUI adds a bounded locations picker behind the already registered `panel.drive_menu` command, queries `Query::Locations`, and opens a selected id through `locations.open` for the command's target pane.

### Fixtures model known and unknown capacity

The existing JSON drive fixture accepts optional `total_bytes` and `available_bytes`. Missing fields preserve old fixtures and produce unknown capacity. This allows the CLI and frontend product loops to assert exact values without depending on host disk sizes.

## Risks / Trade-offs

- **A stale network mount can delay a synchronous native capacity call** → capacity runs only during the already cached probe/refresh path; failures remain isolated. Adding deadlines would require a worker/polling design outside this change.
- **Unix block multiplication can overflow** → convert to `u64` and use saturating multiplication before exposing bytes.
- **Filesystem reserved blocks make free values differ by user** → expose `f_bavail`, the space available to the current caller, and name it “available.”
- **API additions require all consumers to update atomically** → update Rust snapshots, generated TypeScript, fixtures, desktop, TUI, and CLI in one change.
- **The TUI picker adds a missing presentation seam** → keep it local and bounded: query rows, selection index, target pane, Escape, Enter, and arrows only; core remains authoritative.

## Migration Plan

The fields are additive and optional. Existing JSON drive fixtures remain valid. Update the workspace lockfile and generated TypeScript in the same commit, then run package tests and the full workspace checks. Rollback is a single atomic revert because no persisted data changes.

## Open Questions

None.
