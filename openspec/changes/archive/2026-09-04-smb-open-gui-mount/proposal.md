## Why

Desktop Open already runs `gio mount`, but that CLI only prompts on a terminal.
Helm closes stdin/stdout, so the mount fails with exit 2 and no login window.
Users cannot authenticate from the desktop. The OS dialog Nemo uses comes from
GTK `MountOperation` with GVfs, not from spawning `gio`.

## What Changes

- Linux **desktop** Open/connect mounts via GIO `mount_enclosing_volume` plus
  GTK `MountOperation`, so the session shows the OS credential dialog. Helm
  never reads or stores the SMB password.
- CLI `smb-assist --open` keeps `gio mount` and **inherits** stdio so a real
  terminal can prompt.
- Auto-reconnect stays silent (short wait, no dialog).
- Opener errors on this path name the GVfs/GIO reason, not an `xdg-open` hint.
- Amend ADR-0092: Linux desktop interactive Open is GIO + GTK MountOperation.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `assisted-network-mount`: desktop Open uses GIO+GTK mount; CLI Open still
  uses planner argv with a TTY; skip-if-listed and Location-wins unchanged.
- `system-open`: Linux desktop `invoke_wait` is GIO mount with GTK operation;
  CLI inherits stdio for `gio`; typed errors drop the xdg-open hint.
- `connection-manager`: desktop saved SMB connect uses the GUI opener;
  auto-reconnect stays non-interactive.
- `user-docs`: Open on Linux desktop shows the OS login dialog.

## Impact

`helm-desktop` (Linux GTK 0.18 already in the lockfile via WebKitGTK),
`helm-platform` CLI stdio for `invoke_wait`, error mapping, ADR-0092 and user
docs. No API shape change, no SMB password field, no GTK in helm-core.

## Decision record

This change amends ADR-0092
(`docs/adr/0092-smb-open-waits-for-location-saved-smb-uses-planner-argv.md`).
