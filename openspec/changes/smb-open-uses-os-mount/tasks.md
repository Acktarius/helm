## 1. Open sequence uses OS mount argv

- [x] 1.1 Interactive `locations.open_smb_assist` and saved SMB connect spawn the planner mount argv (`gio mount <url>` on Linux) with a 5-minute wait, skip spawn when a matching network Location is already listed, and treat a matching Location after invoke as success even if the child failed. Auto-reconnect uses the same sequence with the 2-second bound and no pane. Core, CLI, and desktop autorun tests record mount argv, not `xdg-open`.

## 2. Product loop and docs

- [x] 2.1 Headless e2e PATH-hijacks `gio` for Open, connect, and auto-reconnect (no `xdg-open` success path). Amend ADR-0092 and user/operator docs so Open is OS mount/auth.
