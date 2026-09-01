## Why

On Linux, interactive SMB Open currently hands `smb://` to `xdg-open`. That fails in about two seconds with GVfs “The specified location is not mounted” and never shows the OS login dialog. Opening the same share through Nemo/`gio mount` does show that dialog. Users cannot authenticate, so Helm never sees a network Location.

## What Changes

- Interactive Open (`locations.open_smb_assist`, CLI `smb-assist --open`, saved `connections.connect`) spawns the planner mount argv (`gio mount <url>` on Linux) instead of the URL handler.
- Wait until the child exits or five minutes, then detach, so the OS credential dialog has time to complete.
- Skip spawn when a matching network Location is already listed. After invoke, a matching Location still counts as success even if the child exited non-zero.
- Startup auto-reconnect keeps the same argv and Location rules, but stays on the existing two-second wait and does not open a pane.
- Amend ADR-0092: interactive Open is the mount argv, not `xdg-open`. Helm still does not store an SMB password and is not an SMB client.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `assisted-network-mount`: Open sequence invokes planner argv, not the URL handler; Location-wins after invoke; interactive wait is long enough for OS auth.
- `connection-manager`: saved SMB connect uses that Open sequence; auto-reconnect shares skip/Location-wins with a short wait.
- `system-open`: SMB assistance wait/invoke is mount argv; local `file.open_system` stays detached.
- `user-docs`: document Open as OS mount/auth, not the system file manager.

## Impact

`helm-platform` opener wait budget, `helm-core` Open/connect, `helm-cli` `--open` and connections tests, desktop networking autorun judge, user/operator docs, ADR-0092. Headless e2e PATH-hijacks `gio` for both Open and auto-reconnect. No new crates, no SMB secrets, no API shape change.

## Decision record

This change is recorded as ADR-0092 (docs/adr/0092-smb-open-waits-for-location-saved-smb-uses-planner-argv.md). It amends that ADR so interactive Open uses the OS mount argv, not `xdg-open`.
