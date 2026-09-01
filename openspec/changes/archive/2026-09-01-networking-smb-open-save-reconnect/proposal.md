## Why

The Add network location SMB path asks for Preview, then “Open in system file manager,” then reports success if the OS handler started — even when GVfs failed and the pane never moved. Users need Open to mean the active pane, honest failure text, and a saved SMB place that can reconnect at startup without Helm becoming an SMB client.

## What Changes

- Remove the required Preview click. The primary SMB action is **Open**.
- `locations.open_smb_assist` waits a short bound, captures opener/GVfs stderr, and fails with that text instead of a false success.
- If a matching OS network Location already exists or appears, Open navigates the pane that invoked the dialog and closes it.
- **BREAKING** (additive wire/store): saved connections accept `kind = "smb"` with host, share, nickname, and `auto_reconnect`. No SMB password in Helm.
- Interactive Open uses the system URL handler (OS auth window). Startup auto-reconnect for flagged SMB entries spawns the planner argv (`gio mount <url>` on Linux).
- Connection manager and Locations list SMB rows and connect them without a Helm password prompt.
- CLI `connections save/connect` and `smb-assist --open` follow the same rules.
- Amend ADR-0090 / ADR-0040 after archive: Helm may spawn the planner argv; SMB is a saved kind; credentials and mount policy stay with the OS.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `system-open`: SMB URL open waits a bounded time and reports opener/GVfs failure; local `file.open_system` stays detached.
- `assisted-network-mount`: Open succeeds only when a matching network Location can be opened, or fails with the OS error / “share did not appear”; Helm may spawn planner argv for quiet remount.
- `connection-manager`: persist and connect `kind=smb`; auto-reconnect flagged SMB entries at workspace open.
- `frontend-api`: `ConnectionKind::Smb`, optional share on save/info, `locations.open_smb_assist` accepts the target pane.
- `desktop-overlays`: SMB form is nickname + host + share + connect-at-startup; Open; honest errors; pane navigation on success.
- `desktop-connections`: list/connect SMB rows without a password prompt.
- `user-docs`: document Open-in-pane, saved SMB, and connect-at-startup.

## Impact

Core, platform opener, `helm-api` snapshots, `helm-cli` connections/`smb-assist`, desktop add-location and connection-manager UI, autorun/e2e, user guide and networking docs. No new crates. No in-app SMB provider. No SMB secrets in TOML or the API.

## Leftovers (final review)

Not blocking READY; not deferred wiring.

- `connections.connect` / auto-reconnect still invoke then fail-closed on opener error *before* matching a Location. `locations.open_smb_assist` skips spawn when already listed and prefers a matching Location after invoke. `gio mount` on an already-mounted share can therefore look like auto-reconnect failure.
- `connections.connect` has no `pane`; desktop Locations `{ nickname, pane }` is dropped. Dialog Open uses `locations.open_smb_assist` pane and is fine.
- Playwright `networking-assisted-mount.spec.ts` still clicks Preview (out of this change).
- CLI `--open` help still describes the system file manager rather than a listed Location.

## Decision record

This change is recorded as ADR-0092 (docs/adr/0092-smb-open-waits-for-location-saved-smb-uses-planner-argv.md). It amends ADR-0090 (handler-start is no longer success; Helm may spawn planner argv for quiet remount) and ADR-0040 (saved `kind=smb` without a Helm password).
