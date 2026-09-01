## 1. Platform opener

- [x] 1.1 Extend `FakeOpener` test-first with URL early-failure reasons and recorded mount-argv invokes, without spawning.
- [x] 1.2 Implement production SMB URL bounded wait (stderr capture, ~2s, detach on timeout) and structured mount argv (`gio mount <url>` on Linux); keep `file.open_system` detached.

## 2. API contracts

- [x] 2.1 Add `ConnectionKind::Smb`, optional `share` on `ConnectionInfo` / `connections.save`, regenerate desktop types, and update API snapshots.
- [x] 2.2 Add optional pane to `locations.open_smb_assist` arguments, regenerate types, and update command-contract snapshots.

## 3. Saved SMB connections

- [x] 3.1 Load and save `kind=smb` in `connections.toml` (share required; omit unused SFTP fields; unknown kinds still fail loud).
- [x] 3.2 `connections.connect` and `run_auto_reconnect` branch on kind: SMB uses the Open sequence (connect = URL handler; auto-reconnect = mount argv) with secret-free failures.

## 4. Open sequence

- [ ] 4.1 If a matching network Location already exists, `locations.open_smb_assist` opens the pane and does not spawn.
- [ ] 4.2 After a handler invoke, refresh Locations: matching Location + pane → navigate; opener error or missing Location → typed failure, pane unchanged.

## 5. CLI

- [ ] 5.1 `helm-cli connections save` accepts `--kind smb --share` and lists SMB rows without a password field.
- [ ] 5.2 `smb-assist --open` and `connections connect` for SMB report Location success or typed failure; no “file manager opened” success on a miss.

## 6. Add network location dialog

- [ ] 6.1 Controller: auto-query plan when host+share are valid; Open runs save (if nickname set) then `locations.open_smb_assist` with pane; opener/missing-Location errors fill the alert; drop the false success announcement.
- [ ] 6.2 Overlay: remove Preview; primary button **Open**; SMB nickname + connect-at-startup; keep Copy command; keyboard/alert structure; update overlay tests and autorun selectors.

## 7. Connection manager

- [ ] 7.1 List SMB rows with share and no credential badge; Connect dispatches `connections.connect` with no password prompt.

## 8. Product loop and docs

- [ ] 8.1 Headless e2e: fake opener + drives fixture proves SMB save, Open/connect pane-or-Location success, opener failure, and auto-reconnect mount argv; `forge e2e run` green.
- [ ] 8.2 Update user guide, running-helm, networking-plan, and MVP notes so Open/saved SMB/connect-at-startup match shipped behavior.
